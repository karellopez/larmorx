// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mri_diff`'s comparisons of voxels (`mri_diff.cpp`'s `main`): the values' differences
//! ([`compare`]: their number, the largest, the sums, the difference and suspicious-label volumes)
//! and the labels' ([`segmentation`]). Columns outermost, then rows, slices and frames, as
//! FreeSurfer goes: its sums are of `double`s, whose last digits depend on the order, and the
//! largest difference reported is the first one met. The two volumes are read a few columns at a
//! time ([`Slab`]), which goes through each volume's memory forwards.

use larmorx_core::defects::{FS_2097, FS_2098, FS_2099, FS_2100};
use larmorx_freesurfer_core::cstd::{double_to_int_x86, fmt_f, format_double};
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::Fatal;
use larmorx_freesurfer_mri::mri::{
    MRI_FLOAT, MRI_FLOAT_COMPLEX, MRI_INT, Mri, mri_alloc_sequence, mri_copy_header,
};
use larmorx_freesurfer_mri::voxel::{MRI_COMPLEX_IMAG, MRI_COMPLEX_REAL, mri_set_vox_val};
use larmorx_freesurfer_volume::cma::SUSPICIOUS;

use super::main::{NAME, output};
use super::options::Options;
use crate::program::Run;
use crate::values::Rows;

/// Values kept at once for each volume, at most (or one column's).
const HELD: usize = 1 << 19;

/// Some columns of a volume in FreeSurfer's order: column, row, slice, frame (the last fastest).
struct Slab {
    values: Vec<f32>,
    /// One value's step for a frame, a slice, a row, a column.
    step: [usize; 4],
    row: Vec<f32>,
}

/// The extents and how many columns a slab holds.
#[derive(Clone, Copy)]
struct Extent {
    n: [i32; 4],
    columns: usize,
}

impl Extent {
    fn of(m: &Mri) -> Extent {
        let n = [m.vg.width, m.vg.height, m.vg.depth, m.nframes].map(|k| k.max(0));
        let column = n[1] as usize * n[2] as usize * n[3] as usize;
        let columns = (HELD / column.max(1)).clamp(1, 32).min(n[0].max(1) as usize);
        Extent { n, columns }
    }

    /// The first column and the number of columns of each slab.
    fn slabs(self) -> impl Iterator<Item = (i32, usize)> {
        let w = self.n[0];
        (0..w)
            .step_by(self.columns)
            .map(move |c| (c, self.columns.min((w - c) as usize)))
    }
}

impl Slab {
    fn new(e: Extent) -> Slab {
        let [_, h, d, f] = e.n.map(|k| k as usize);
        Slab {
            values: vec![0.0; e.columns * h * d * f],
            step: [1, f, f * d, f * d * h],
            row: vec![0.0; e.columns],
        }
    }

    fn read(
        &mut self,
        g: &mut Globals,
        r: &mut Run,
        from: &Rows,
        e: Extent,
        first: i32,
        columns: usize,
    ) -> Result<(), Fatal> {
        for f in 0..e.n[3] {
            for s in 0..e.n[2] {
                for y in 0..e.n[1] {
                    let row = &mut self.row[..columns];
                    from.row(g, r.err, [first, y, s, f], row)?;
                    let at = f as usize + s as usize * self.step[1] + y as usize * self.step[2];
                    for (c, &v) in row.iter().enumerate() {
                        self.values[at + c * self.step[3]] = v;
                    }
                }
            }
        }
        Ok(())
    }
}

/// The largest difference met first, and where.
#[derive(Clone, Copy, PartialEq)]
struct Largest {
    value: f64,
    at: [i32; 4],
}

impl Largest {
    fn meet(&mut self, value: f64, at: [i32; 4]) {
        if self.value < value {
            *self = Largest { value, at };
        }
    }

    fn text(&self) -> String {
        let [c, r, s, f] = self.at;
        format!("{} at {c} {r} {s} {f}", fmt_f(self.value, 12, 8))
    }
}

/// What [`compare`] found.
pub struct Found {
    /// `maxdiff <value> at <c> <r> <s> <f>` without its first word.
    pub largest: String,
    /// `maxdiff > pixthresh`.
    pub differ: bool,
    /// Voxels past the threshold.
    pub count: i32,
}

/// `100*(v1-v2)/((v1+v2)/2.0)`.
fn percent(a: f64, b: f64) -> f64 {
    100.0 * (a - b) / ((a + b) / 2.0)
}

fn pg(x: f64) -> String {
    format_double("%g", x).unwrap_or_default()
}

/// The comparison of the voxels' values.
///
/// FS-2097: `--rms` divides the squares of all voxels by the number of those that are 0 in neither
/// volume. FS-2098: the largest difference, which decides, is of the signed differences with
/// `--no-absdiff` and `--diffpct`, and starts at the first voxel's plain one. FS-2099: a value
/// that is no number in one volume only is no difference. FS-2100: the number of values
/// `--avg-diff` divides by is an `int`.
pub fn compare(
    g: &mut Globals,
    r: &mut Run,
    o: &Options,
    a: &Mri,
    b: &Mri,
) -> Result<Found, Fatal> {
    let e = Extent::of(a);
    let mut volume = |g: &mut Globals, r: &mut Run, frames: i32| -> Result<Mri, Fatal> {
        let (w, h, d) = (a.vg.width, a.vg.height, a.vg.depth);
        let mut m = mri_alloc_sequence(g, r.out, r.err, w, h, d, MRI_FLOAT, frames)?;
        mri_copy_header(g, r.out, r.err, a, Some(&mut m))?;
        Ok(m)
    };
    let mut diffs = match &o.diff_vol {
        Some(_) => Some(volume(g, r, if o.rss { 1 } else { a.nframes })?),
        None => None,
    };
    let mut labels = match &o.label_vol {
        Some(_) => Some(volume(g, r, a.nframes)?),
        None => None,
    };
    let mut mode = MRI_COMPLEX_REAL;
    if a.mtype == MRI_FLOAT_COMPLEX && o.imaginary {
        mode = MRI_COMPLEX_IMAG;
        let _ = r.out.write_all(b"Compare imaginary units ...\n");
    }
    let (ra, rb) = (Rows::new(a, mode), Rows::new(b, mode));
    let mut first = ([0f32], [0f32]);
    ra.row(g, r.err, [0; 4], &mut first.0)?;
    rb.row(g, r.err, [0; 4], &mut first.1)?;
    let start = (f64::from(first.0[0]) - f64::from(first.1[0])).abs();
    // FreeSurfer's largest difference, and the largest of the differences without their signs
    let mut theirs = Largest { value: start, at: [0; 4] };
    let mut ours = Largest { value: 0.0, at: [0; 4] };
    let mut no_number: Option<[i32; 4]> = None;
    let (mut nans, mut count, mut nonzero) = (0i32, 0i32, 0i32);
    let (mut sum, mut squares, mut squares_nonzero) = (0f64, 0f64, 0f64);
    let wanted_sum = o.avg.is_some();
    let (mut sa, mut sb) = (Slab::new(e), Slab::new(e));
    for (from, columns) in e.slabs() {
        sa.read(g, r, &ra, e, from, columns)?;
        sb.read(g, r, &rb, e, from, columns)?;
        let mut i = 0;
        for c in from..from + columns as i32 {
            for y in 0..e.n[1] {
                for s in 0..e.n[2] {
                    let mut error = 0f64;
                    for f in 0..e.n[3] {
                        let (v1, v2) = (f64::from(sa.values[i]), f64::from(sb.values[i]));
                        i += 1;
                        let at = [c, y, s, f];
                        let mut diff = v1 - v2;
                        let square = diff * diff;
                        if v1 != 0.0 && v2 != 0.0 {
                            nonzero = nonzero.wrapping_add(1);
                            squares_nonzero += square;
                        }
                        let past = diff.abs() > o.pixthresh;
                        if past {
                            count = count.wrapping_add(1);
                        } else if v1.is_nan() != v2.is_nan() {
                            nans += 1;
                            no_number.get_or_insert(at);
                        }
                        if o.verbose && past {
                            let _ = writeln!(
                                r.out,
                                "diff {count:6} {} at {c} {y} {s} {f}  {} {}",
                                fmt_f(diff, 12, 8),
                                pg(v1),
                                pg(v2)
                            );
                        }
                        squares += square;
                        error += square;
                        if o.abs_diff {
                            diff = diff.abs();
                        }
                        if o.diff_abs {
                            diff = (v1.abs() - v2.abs()).abs();
                        }
                        if o.diff_pct {
                            diff = percent(v1, v2);
                        }
                        if let Some(m) = diffs.as_mut().filter(|_| !o.rss) {
                            put(g, r, m, at, diff, mode)?;
                        }
                        if wanted_sum && !o.rss {
                            sum += diff;
                        }
                        if let Some(m) = labels.as_mut() {
                            let v = if diff == 0.0 { v1 } else { f64::from(SUSPICIOUS) };
                            put(g, r, m, at, v, mode)?;
                        }
                        theirs.meet(diff, at);
                        ours.meet(diff.abs(), at);
                    }
                    if o.rss {
                        if let Some(m) = diffs.as_mut() {
                            put(g, r, m, [c, y, s, 0], error.sqrt(), mode)?;
                        }
                        if wanted_sum {
                            sum += error.sqrt();
                        }
                    }
                }
            }
        }
    }
    drop((sa, sb));
    let fix = g.notices.fix();
    if theirs != ours {
        g.notices.add(
            &FS_2098,
            if fix {
                format!("{NAME}: the largest difference is taken without the differences' signs: {} (FreeSurfer: {})", ours.text(), theirs.text())
            } else {
                format!("{NAME}: the largest difference is the largest signed one, as in FreeSurfer: {} (without the signs: {})", theirs.text(), ours.text())
            },
        );
    }
    let mut largest = if fix { ours } else { theirs };
    let mut differ = largest.value > o.pixthresh;
    if let Some(at) = no_number {
        g.notices.add(
            &FS_2099,
            if fix {
                format!("{NAME}: {nans} voxels hold a number in one volume only: they count as different (FreeSurfer passes over them)")
            } else {
                format!("{NAME}: {nans} voxels hold a number in one volume only: passed over, as in FreeSurfer")
            },
        );
        if fix {
            count = count.wrapping_add(nans);
            if !differ {
                largest = Largest { value: f64::NAN, at };
                differ = true;
            }
        }
    }
    if o.debug {
        let [c, y, s, f] = largest.at;
        let _ = writeln!(
            r.out,
            "maxdiff {} at {c} {y} {s} {f}",
            fmt_f(largest.value, 0, 6)
        );
    }
    if o.ssd {
        let _ = writeln!(r.out, "{} sum of squared differences", fmt_f(squares, 0, 6));
    }
    if o.rms {
        let [all, own] =
            [squares, squares_nonzero].map(|s| fmt_f((s / f64::from(nonzero)).sqrt(), 0, 6));
        if all != own {
            g.notices.add(
                &FS_2097,
                if fix {
                    format!("{NAME}: --rms over the voxels that are 0 in neither volume: {own} (FreeSurfer adds the squares of all voxels to it: {all})")
                } else {
                    format!("{NAME}: --rms of all voxels' squares over the number of voxels that are 0 in neither volume, as in FreeSurfer: {all} (of those voxels: {own})")
                },
            );
        }
        let rms = if fix { own } else { all };
        let _ = writeln!(r.out, "{rms} root mean squared differences");
    }
    let _ = writeln!(r.out, "diffcount {count}");
    if let (Some(m), Some(name)) = (diffs.as_mut(), &o.diff_vol) {
        output(g, r, m, name)?;
    }
    if let (Some(m), Some(name)) = (labels.as_mut(), &o.label_vol) {
        output(g, r, m, name)?;
    }
    if let Some(name) = &o.avg {
        average(g, r, o, e, sum, name)?;
    }
    Ok(Found {
        largest: largest.text(),
        differ,
        count,
    })
}

/// `MRIsetVoxVal(m, c, r, s, f, v, mode)`.
fn put(
    g: &mut Globals,
    r: &mut Run,
    m: &mut Mri,
    [c, y, s, f]: [i32; 4],
    v: f64,
    mode: i32,
) -> Result<(), Fatal> {
    #[allow(clippy::cast_possible_truncation)]
    mri_set_vox_val(g, r.err, m, c, y, s, f, v as f32, mode)?;
    Ok(())
}

/// `--avg-diff`: the mean difference over all voxels (and frames), in its file.
fn average(
    g: &mut Globals,
    r: &mut Run,
    o: &Options,
    e: Extent,
    sum: f64,
    name: &str,
) -> Result<(), Fatal> {
    let k = if o.rss { 3 } else { 4 };
    let theirs = e.n[..k].iter().fold(1i32, |n, &m| n.wrapping_mul(m));
    let ours = e.n[..k].iter().fold(1i64, |n, &m| n * i64::from(m));
    if i64::from(theirs) != ours {
        g.notices.add(
            &FS_2100,
            if g.notices.reproduce() {
                format!("{NAME}: --avg-diff divides by {theirs}, the number of values ({ours}) as an int, as in FreeSurfer")
            } else {
                format!("{NAME}: --avg-diff divides by the number of values, {ours} (FreeSurfer: {theirs}, the same as an int)")
            },
        );
    }
    #[allow(clippy::cast_precision_loss)]
    let n = if g.notices.reproduce() {
        f64::from(theirs)
    } else {
        ours as f64
    };
    let mean = sum / n;
    if o.debug {
        let shown = if g.notices.reproduce() {
            i64::from(theirs)
        } else {
            ours
        };
        let _ = writeln!(
            r.out,
            "AvgStats {shown} {} {}",
            fmt_f(sum, 0, 6),
            fmt_f(mean, 0, 6)
        );
    }
    super::main::text_file(g, r, name, &format!("{}\n", fmt_f(mean, 0, 6)))
}

/// `--segdiff <label> <volume>`: where the label is in both volumes (3), in the first (1) or in the
/// second only (2), and the counts; label -1: every label, the first volume's where they differ.
/// Not of the exit status.
pub fn segmentation(
    g: &mut Globals,
    r: &mut Run,
    o: &Options,
    a: &Mri,
    b: &Mri,
) -> Result<(), Fatal> {
    let (w, h, d) = (a.vg.width, a.vg.height, a.vg.depth);
    let mut to = mri_alloc_sequence(g, r.out, r.err, w, h, d, MRI_INT, a.nframes)?;
    mri_copy_header(g, r.out, r.err, a, Some(&mut to))?;
    let all = o.seg == -1;
    let what = if all {
        "all labels".to_owned()
    } else {
        format!("label {}", o.seg)
    };
    let _ = writeln!(r.out, "\nComputing difference for {what} ...");
    // [in neither or the same, the first only, the second only, both]
    let mut counts = [0i32; 4];
    let (ra, rb) = (
        Rows::new(a, MRI_COMPLEX_REAL),
        Rows::new(b, MRI_COMPLEX_REAL),
    );
    let n = w.max(0) as usize;
    let (mut va, mut vb) = (vec![0f32; n], vec![0f32; n]);
    for f in 0..a.nframes {
        for s in 0..d {
            for y in 0..h {
                ra.row(g, r.err, [0, y, s, f], &mut va)?;
                rb.row(g, r.err, [0, y, s, f], &mut vb)?;
                for (c, (&p, &q)) in (0i32..).zip(va.iter().zip(&vb)) {
                    let (kind, v) = if all {
                        if p == q { (0, 0.0) } else { (1, f64::from(p)) }
                    } else {
                        let has = |v: f32| double_to_int_x86(f64::from(v)) == o.seg;
                        let k = usize::from(has(p)) + 2 * usize::from(has(q));
                        (k, k as f64)
                    };
                    counts[kind] = counts[kind].wrapping_add(1);
                    if v != 0.0 {
                        put(g, r, &mut to, [c, y, s, f], v, MRI_COMPLEX_REAL)?;
                    }
                }
            }
        }
    }
    if let Some(name) = &o.seg_vol {
        output(g, r, &mut to, name)?;
    }
    let [same, first, second, both] = counts;
    let _ = if all {
        write!(
            r.out,
            "\nDiff:\n{same}  identical\n{first}  different\n"
        )
    } else {
        let (l1, l2) = (first.wrapping_add(both), second.wrapping_add(both));
        write!(
            r.out,
            "\nDiff on label {}\n{both}  identical\n{first}  only in first\n{second}  only in second\n{l2} - {l1} = {} difference (second-first)\n",
            o.seg,
            l2.wrapping_sub(l1)
        )
    };
    Ok(())
}
