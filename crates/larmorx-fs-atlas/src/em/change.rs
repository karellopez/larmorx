// SPDX-License-Identifier: Apache-2.0
//! The options that change the atlas before the search (`specs/mri_em_register.md` §2, §2b, §3): a
//! tissue class's intensities rescaled (`-baby`, `-exvivo`), the labels' intensities taken from a file
//! (`-renorm`), from an example head (`-example`) or from tissue parameters (`-flash_parms`), and
//! structures put in by hand (`-insert`).

use std::io::{BufReader, Cursor};

use larmorx_core::cscan::{is_c_space, strtof, strtol10};
use larmorx_core::defects::{
    Defect, FS_333, FS_336, FS_1377, FS_1378, FS_1384, FS_1386, FS_1390, FS_1391, FS_1392, FS_1447,
    FS_2325,
};
use larmorx_fs_core::mri::volume::Mri;
use larmorx_fs_core::process::codes;
use larmorx_fs_core::strings::fgetl;
use larmorx_fs_core::volume::cma;
use larmorx_fs_core::{Process, Stop};

use super::cli::{Insertion, Rows, f};
use super::program::{End, line, named};
use super::{flash, intensity};
use crate::gca::{Atlas, Neighbours};
use crate::mgh::Place;
use crate::names::label_name;

/// The labels an example or a file may name.
const LABELS: usize = 5308;
/// The characters of a line read at once from a list of labels.
const PIECE: usize = 199;

/// A tissue class: the labels its mode is taken from, and those its scale is given to.
#[derive(Clone, Copy)]
pub struct Tissue {
    counted: fn(f64) -> bool,
    scaled: fn(f64) -> bool,
}

pub const FLUID: Tissue = Tissue {
    counted: cma::is_csf_class,
    scaled: cma::is_fluid,
};
pub const GRAY: Tissue = Tissue {
    counted: cma::is_gray_class,
    scaled: cma::is_gray_matter,
};

/// The mode of the classes of some labels: 256 bins of whole intensities, each node's first class of
/// each label counted with its prior at the node's own prior point; the first bin of the largest count.
pub(crate) fn mode(p: &mut Process, atlas: &Atlas, counted: &dyn Fn(u16) -> bool) -> i32 {
    let mut bins = [0f32; 256];
    let (mut far, [nx, ny, nz]) = (false, atlas.node_dims);
    for z in 0..nz {
        let pz = atlas.prior_of_node(z, 2);
        for y in 0..ny {
            let py = atlas.prior_of_node(y, 1);
            for x in 0..nx {
                let n = atlas.node_index(x, y, z);
                let range = atlas.class_start[n] as usize..atlas.class_start[n + 1] as usize;
                for c in range.clone() {
                    let label = atlas.class_label[c];
                    if !counted(label) || atlas.class_label[range.start..c].contains(&label) {
                        continue;
                    }
                    let point = atlas.prior_index(atlas.prior_of_node(x, 0), py, pz);
                    let prior = atlas.prior_weight(point, label);
                    for v in &atlas.class_mean[c * atlas.ninputs..(c + 1) * atlas.ninputs] {
                        let bin = v.round();
                        if (0.0..256.0).contains(&bin) {
                            bins[bin as usize] += prior;
                        } else {
                            far = true;
                        }
                    }
                }
            }
        }
    }
    if far {
        p.note(
            &FS_1377,
            "class means outside 0 to 255 left out of a label's mode",
        );
    }
    let (mut most, mut at) = (0f32, None);
    for (b, &v) in bins.iter().enumerate() {
        if v > most {
            (most, at) = (v, Some(b as i32));
        }
    }
    at.unwrap_or_else(|| {
        p.note(&FS_1378, "the mode of a label no class counts is 0");
        0
    })
}

/// A tissue class's intensities made `to_white` times what the white matter's are to it.
pub fn rescale(
    p: &mut Process,
    atlas: &mut Atlas,
    tissue: Tissue,
    to_white: f32,
) -> Result<(), End> {
    if atlas.ninputs > 1 {
        p.note(
            &FS_336,
            "a tissue's intensities rescaled in an atlas of several inputs",
        );
        if p.mode().reproduce() {
            p.flush();
            p.put_err(b"*** stack smashing detected ***: terminated\n");
            return Err(End::Status(134));
        }
    }
    let white = mode(p, atlas, &|l| cma::is_white_class(f64::from(l)));
    let own = mode(p, atlas, &|l| (tissue.counted)(f64::from(l)));
    let (white, own) = (white as f32, own as f32);
    let scale = to_white * white / own;
    line(
        p,
        format!(
            "current wm/csf ratio = {} ({}/{}), scaling by {}",
            f("%2.2f", f64::from(white / own)),
            f("%2.0f", f64::from(white)),
            f("%2.0f", f64::from(own)),
            f("%2.3f", f64::from(scale))
        ),
    );
    let n = atlas.ninputs;
    for (&l, means) in atlas.class_label.iter().zip(atlas.class_mean.chunks_mut(n)) {
        if (tissue.scaled)(f64::from(l)) {
            means.iter_mut().for_each(|v| *v *= scale);
        }
    }
    Ok(())
}

/// The lines of a list: comments from `#` on and blank lines left out.
fn lines_of(bytes: &[u8]) -> Vec<Vec<u8>> {
    let mut r = BufReader::new(Cursor::new(bytes));
    let mut out = Vec::new();
    while let Some(text) = fgetl(&mut r, PIECE) {
        out.push(text);
    }
    out
}

/// The numbers a line begins with, as `%e %e ...` reads them.
fn numbers<const N: usize>(text: &[u8]) -> [Option<f32>; N] {
    let mut out = [None; N];
    let mut at = 0;
    for v in &mut out {
        while text.get(at).is_some_and(|&c| is_c_space(c)) {
            at += 1;
        }
        let (n, used) = strtof(&text[at..]);
        if used == 0 {
            break;
        }
        *v = Some(n);
        at += used;
    }
    out
}

/// `-renorm`'s file: labels and the intensities the atlas shall have there.
/// (`dots`: what the program says after the file's name.)
pub fn renorm_file(
    p: &mut Process,
    atlas: &mut Atlas,
    name: &[u8],
    dots: &str,
    place: &Place,
) -> Result<(), End> {
    renorm_file_as(p, atlas, name, dots, place, &BAD_LINE)
}

/// What a program says of a line of the list that does not hold a label and an intensity.
pub struct BadLine {
    /// The defect of the first line, and of a later one.
    pub first: &'static Defect,
    pub later: &'static Defect,
    /// The message after the program's name, for line `n` (from 1) of the file.
    pub text: fn(usize, &[u8]) -> Vec<u8>,
}

const BAD_LINE: BadLine = BadLine {
    first: &FS_1386,
    later: &FS_1384,
    text: |n, name| {
        [
            format!(": could not read a label and an intensity from line {n} of ").as_bytes(),
            name,
        ]
        .concat()
    },
};

/// [`renorm_file`] with a program's own words for a bad line.
pub fn renorm_file_as(
    p: &mut Process,
    atlas: &mut Atlas,
    name: &[u8],
    dots: &str,
    place: &Place,
    bad: &BadLine,
) -> Result<(), End> {
    let bytes = match std::fs::read(place.path(name)) {
        Ok(b) => b,
        Err(e) => {
            p.errno = e.raw_os_error().unwrap_or(2);
            let text = [p.progname.as_slice(), b": could not read ", name].concat();
            return Err(super::program::fatal(p, codes::NO_FILE, &text));
        }
    };
    let rows = lines_of(&bytes);
    named(
        p,
        &format!("reading {} labels from ", rows.len()),
        name,
        dots,
    );
    let mut wanted = Vec::new();
    let mut before: Option<(f32, f32)> = None;
    for (k, row) in rows.iter().enumerate() {
        let [label, value] = numbers::<2>(row);
        if label.is_none() || value.is_none() {
            let defect = if before.is_some() {
                bad.later
            } else {
                bad.first
            };
            p.note(
                defect,
                "a line without a label and an intensity in the list of -renorm",
            );
            if !p.mode().reproduce() {
                p.errno = 0;
                let text = [p.progname.as_slice(), &(bad.text)(k + 1, name), b"\n"].concat();
                p.flush();
                p.put_err(&text);
                return Err(End::Status(1));
            }
        }
        let (l, v) = before.unwrap_or((0.0, 0.0));
        let now = (label.unwrap_or(l), value.unwrap_or(v));
        before = Some(now);
        wanted.push((now.0 as i32, now.1));
    }
    renormalize(p, atlas, &wanted)
}

/// The atlas renormalised so that each label has the intensity given for it.
fn renormalize(p: &mut Process, atlas: &mut Atlas, wanted: &[(i32, f32)]) -> Result<(), End> {
    if atlas.ninputs > 1 {
        p.errno = 0;
        return Err(super::program::fatal(
            p,
            codes::UNSUPPORTED,
            b"GCArenormalizeIntensities: can only renormalize scalars",
        ));
    }
    let mut scales = Vec::with_capacity(wanted.len());
    for &(label, value) in wanted {
        let mut scale = 1f32;
        let own = u16::try_from(label).ok();
        if value > 0.0 {
            let mut now = own.map_or(0, |l| mode(p, atlas, &|k| k == l)) as f32;
            if now <= 0.0 {
                // (a label the atlas lacks takes the left lateral ventricle's mean)
                now = mean_of(atlas, 4);
            }
            if now > 0.0 {
                line(
                    p,
                    format!(
                        "rescaling {} from {} --> {}",
                        label_name(label),
                        f("%2.0f", f64::from(now)),
                        f("%2.0f", f64::from(value / now * now))
                    ),
                );
                scale = value / now;
            }
        }
        scales.push(scale);
    }
    for (l, mean) in atlas.class_label.iter().zip(&mut atlas.class_mean) {
        let label = i32::from(*l);
        if let Some(k) = wanted.iter().position(|w| w.0 == label) {
            if label == 0 && *mean < 1.0 {
                *mean = wanted[k].1 / 3.0;
            } else {
                *mean *= scales[k];
            }
        }
    }
    Ok(())
}

/// The mean of `label`'s classes, each weighted by the label's prior at its node's prior point (`0.1 / t` where that
/// point does not list it): the weighted means summed in single precision, z outermost and x innermost, the weights in
/// double.
fn mean_of(atlas: &Atlas, label: u16) -> f32 {
    let [nx, ny, nz] = atlas.node_dims;
    let (mut sum, mut weights) = (0f32, 0f64);
    for z in 0..nz {
        for y in 0..ny {
            for x in 0..nx {
                let Some(c) = atlas.class_of(atlas.node_index(x, y, z), label) else {
                    continue;
                };
                let of = |v: usize, a: usize| atlas.prior_of_node(v, a);
                let w = atlas.prior_weight(atlas.prior_index(of(x, 0), of(y, 1), of(z, 2)), label);
                sum += w * atlas.class_mean[c * atlas.ninputs];
                weights += f64::from(w);
            }
        }
    }
    if weights > 0.0 {
        (f64::from(sum) / weights) as f32
    } else {
        0.0
    }
}

/// `-example`: the labels' intensities in an example head with its segmentation.
pub fn example(
    p: &mut Process,
    atlas: &mut Atlas,
    (t1, seg): (&[u8], &[u8]),
    place: &Place,
) -> Result<(), End> {
    let mut read = |name: &[u8], what: &str| -> Result<Mri, End> {
        let there = super::program::file_name(name, place);
        match p.mri_read(&there, larmorx_fs_core::io::ftype::UNKNOWN, true)? {
            Some(m) => Ok(m),
            None => {
                p.errno = 0;
                let mut text = p.progname.clone();
                text.extend_from_slice(format!(": could not read example {what} from ").as_bytes());
                text.extend_from_slice(name);
                Err(super::program::fatal(p, codes::NO_FILE, &text))
            }
        }
    };
    let mut seg = read(seg, "segmentation")?;
    let t1 = read(t1, "T1")?;
    line(p, "scaling atlas intensities using specified examples...");
    p.mri_erase_border_planes(&mut seg, 1)?;
    let (labels, values) = (intensity::values(&seg), intensity::values(&t1));
    let [w, h, d] = [seg.geom.width, seg.geom.height, seg.geom.depth].map(|v| v.max(0) as usize);
    let mut slices = d;
    if h != d {
        p.note(
            &FS_1390,
            "the slices of -example's segmentation (FreeSurfer reads as many as it has rows)",
        );
        if p.mode().reproduce() {
            slices = d.min(h);
        }
    }
    let same = [t1.geom.width, t1.geom.height, t1.geom.depth]
        == [seg.geom.width, seg.geom.height, seg.geom.depth];
    let (mut count, mut sum) = (vec![0f32; LABELS], vec![0f32; LABELS]);
    for x in 0..w {
        for y in 0..h {
            for z in 0..slices {
                let o = (z * h + y) * w + x;
                let l = labels[o] as i32;
                if l < 0 {
                    p.note(&FS_1391, "a negative label in -example's segmentation");
                }
                let Some(l) = usize::try_from(l).ok().filter(|&l| l < LABELS) else {
                    line(p, format!("GCArenormalizeToExample: bad label {l}"));
                    continue;
                };
                count[l] += 1.0;
                sum[l] += if same {
                    values[o]
                } else {
                    p.mri_get_vox_val(&t1, x as i32, y as i32, z as i32, 0, 0)?
                };
            }
        }
    }
    let apart = same
        .then(|| Apart::new(&t1, &seg, &labels, &count))
        .flatten();
    let mut wanted = Vec::new();
    for l in 0..LABELS as i32 {
        let (n, total) = (count[l as usize], sum[l as usize]);
        let value = if l == 0 || n == 0.0 {
            0.0
        } else if n <= 10.0 {
            p.note(
                &FS_333,
                "a label of at most 10 voxels in -example's segmentation leaves the atlas's intensity as it is (FreeSurfer takes the voxels' sum)",
            );
            if p.mode().reproduce() { total } else { 0.0 }
        } else if n > 20.0 {
            let hist = match &apart {
                Some(apart) => {
                    let (t1, seg) = apart.of(p, &t1, &seg, l as usize)?;
                    p.mri_histogram_label(&t1, &seg, l, 256)?
                }
                None => p.mri_histogram_label(&t1, &seg, l, 256)?,
            };
            let peak = p.histo_find_highest_peak_in_region(&hist, 0, hist.nbins);
            if peak >= 0 { hist.bin(peak) } else { 0.0 }
        } else {
            total / n
        };
        wanted.push((l, value));
    }
    renormalize(p, atlas, &wanted)
}

/// The voxels of each label of a segmentation taken apart in one pass over the volume: a label's histogram then looks
/// at its own voxels alone.
struct Apart {
    /// Per label its voxels in both volumes, as the volumes hold them.
    voxels: Vec<(Vec<u8>, Vec<u8>)>,
}

impl Apart {
    /// Of one image and one segmentation on one grid; `labels`: the segmentation's values, `count`: how many voxels
    /// each label has. None where another volume's layout asks for the way over the whole of it.
    fn new(t1: &Mri, seg: &Mri, labels: &[f32], count: &[f32]) -> Option<Apart> {
        let bytes = |m: &Mri| -> Option<(usize, usize)> {
            let size = m.bytes_per_vox as usize;
            let whole =
                m.nframes == 1 && size > 0 && labels.len() * size == m.voxels.as_ref()?.len();
            whole.then_some((size, m.voxels.as_ref()?.len()))
        };
        let ((a, _), (b, _)) = (bytes(t1)?, bytes(seg)?);
        // (a label that is no whole number counts in the range of the nearest one: the way over the whole volume)
        if labels.iter().any(|l| l.fract() != 0.0) {
            return None;
        }
        let (from, of) = (t1.voxels.as_ref()?, seg.voxels.as_ref()?);
        let mut voxels: Vec<(Vec<u8>, Vec<u8>)> = count
            .iter()
            .map(|&n| {
                let n = if n > 20.0 { n as usize } else { 0 };
                (Vec::with_capacity(n * a), Vec::with_capacity(n * b))
            })
            .collect();
        for (o, &l) in labels.iter().enumerate() {
            // (the unknown label's are asked for by nobody)
            if l > 0.0
                && let Some(to) = voxels.get_mut(l as usize)
                && count[l as usize] > 20.0
            {
                to.0.extend_from_slice(&from[o * a..(o + 1) * a]);
                to.1.extend_from_slice(&of[o * b..(o + 1) * b]);
            }
        }
        Some(Apart { voxels })
    }

    /// The voxels of label `l` as a row of the image and a row of the segmentation.
    fn of(&self, p: &mut Process, t1: &Mri, seg: &Mri, l: usize) -> Result<(Mri, Mri), End> {
        let mut row = |like: &Mri, bytes: &[u8]| -> Result<Mri, End> {
            let n = (bytes.len() / like.bytes_per_vox as usize) as i32;
            let mut m = p.mri_alloc_sequence(n, 1, 1, like.kind, 1)?;
            m.voxels = Some(bytes.to_vec());
            Ok(m)
        };
        let (a, b) = &self.voxels[l];
        Ok((row(t1, a)?, row(seg, b)?))
    }
}

/// `-flash_parms`' file: labels with their T1 and PD, whose FLASH signals for the input's sequence
/// become the atlas's intensities. A file that does not read leaves the atlas as it is.
pub fn tissue_file(
    p: &mut Process,
    atlas: &mut Atlas,
    name: &[u8],
    (tr, angle): (f32, f64),
    place: &Place,
) -> Result<(), End> {
    let bytes = match std::fs::read(place.path(name)) {
        Ok(b) => b,
        Err(e) => {
            p.errno = e.raw_os_error().unwrap_or(2);
            let text = b"GCArenormalizeToFlash: could not open tissue parms file ";
            p.error_printf(codes::NO_FILE, &[text.as_slice(), name].concat());
            return Ok(());
        }
    };
    let rows = lines_of(&bytes);
    if rows.len() > 1000 {
        p.note(
            &FS_1447,
            "more than 1000 lines in -flash_parms' file, all kept",
        );
    }
    let mut wanted = Vec::with_capacity(rows.len());
    for (k, row) in rows.iter().enumerate() {
        let (label, used) = strtol10(row);
        let values = numbers::<2>(&row[used..]);
        let (true, [Some(t1), Some(pd)]) = (used > 0, values) else {
            p.errno = 0;
            let mut text =
                format!("GCArenormalizeToFlash: could not parse {}th line ", k + 1).into_bytes();
            text.extend_from_slice(row);
            text.extend_from_slice(b" in ");
            text.extend_from_slice(name);
            p.error_printf(codes::BAD_FILE, &text);
            return Ok(());
        };
        let v = flash::signal(f64::from(t1), f64::from(pd), f64::from(tr), angle);
        wanted.push((label as i32, v as f32));
    }
    renormalize(p, atlas, &wanted)
}

/// `-insert`'s structures put into the atlas, and with several inputs their classes' other means and variances: the
/// structure's inputs vary by themselves, where FreeSurfer fills the first input's mean and variance alone and leaves
/// everything else 0 (FS-2325).
pub fn insert_all(
    p: &mut Process,
    atlas: &mut Atlas,
    all: &[Insertion],
    l: &Rows,
    extent: [usize; 3],
) {
    let classes = atlas.class_label.len();
    for one in all {
        insert(p, atlas, one, l, extent);
    }
    let (n, k) = (atlas.ninputs, atlas.ncov());
    if n == 1 || atlas.class_label.len() == classes {
        return;
    }
    p.note(
        &FS_2325,
        "-INSERT with several inputs: the structure's covariance",
    );
    let exact = p.mode().reproduce();
    // (a class of 25 everywhere is an inserted one)
    let classes = (atlas.class_cov.chunks_mut(k)).zip(atlas.class_mean.chunks_mut(n));
    for (of, mean) in classes.filter(|(of, _)| of.iter().all(|&v| v == 25.0)) {
        if exact {
            of[1..].fill(0.0);
            mean[1..].fill(0.0);
            continue;
        }
        let mut at = 0;
        for i in 0..n {
            of[at + 1..at + n - i].fill(0.0);
            at += n - i;
        }
    }
}

/// `-insert`: a structure put into the atlas around a voxel of the input, which `l` (input voxels to
/// atlas voxels) maps there.
fn insert(p: &mut Process, atlas: &mut Atlas, one: &Insertion, l: &Rows, extent: [usize; 3]) {
    line(p, one.text());
    let label = one.label as u16;
    if (0..3).any(|a| {
        let (lo, hi) = (
            i64::from(one.at[a]) - i64::from(one.half),
            i64::from(one.at[a]) + i64::from(one.half),
        );
        lo < -500 || hi > extent[a] as i64 + 499
    }) {
        p.note(
            &FS_1392,
            "an insertion reaching far outside the volume clamped to it",
        );
    }
    let clamped = |a: usize, o: i32| (one.at[a].saturating_add(o)).clamp(0, extent[a] as i32 - 1);
    // the changed grid points keep their new entries here until all are known
    for xk in -one.half..=one.half {
        for yk in -one.half..=one.half {
            for zk in -one.half..=one.half {
                let at = [clamped(0, xk), clamped(1, yk), clamped(2, zk)].map(|v| v as f32);
                let place = super::affine::single::place(l, at);
                let point = grid_point(place, atlas.prior_spacing, atlas.prior_dims);
                let Some(point) = point else { continue };
                let node = [0, 1, 2].map(|a| atlas.node_of_prior(point[a], a));
                add_class(p, atlas, node, label, one.intensity as f32);
                add_prior(p, atlas, point, label);
            }
        }
    }
}

/// The grid point an atlas place belongs to.
fn grid_point(place: [f32; 3], spacing: f32, dims: [usize; 3]) -> Option<[usize; 3]> {
    let v = place.map(|v| (f64::from(v) / f64::from(spacing)).round());
    (0..3)
        .all(|a| v[a] >= 0.0 && v[a] < dims[a] as f64)
        .then(|| v.map(|v| v as usize))
}

/// A class of `label` added to a node that has none.
fn add_class(p: &mut Process, atlas: &mut Atlas, at: [usize; 3], label: u16, mean: f32) {
    let n = atlas.node_index(at[0], at[1], at[2]);
    if atlas.class_of(n, label).is_some() {
        return;
    }
    line(
        p,
        format!(
            "inserting label {} at node ({}, {}, {})",
            label_name(i32::from(label)),
            at[0],
            at[1],
            at[2]
        ),
    );
    let (inputs, ncov) = (atlas.ninputs, atlas.ncov());
    let c = atlas.class_start[n + 1] as usize;
    let total = atlas.node_total[n];
    atlas.class_label.insert(c, label);
    splice(&mut atlas.class_mean, c * inputs, inputs, mean);
    splice(&mut atlas.class_cov, c * ncov, ncov, 25.0);
    atlas.class_ntrain.insert(c, total);
    atlas.node_total[n] = total.saturating_mul(2);
    atlas.class_start[n + 1..].iter_mut().for_each(|v| *v += 1);
    if let Some(old) = atlas.neighbours.take() {
        // the new class's neighbours: the node's labels and its own, equally likely
        let of = atlas.class_start[n] as usize..atlas.class_start[n + 1] as usize;
        let labels = atlas.class_label[of].to_vec();
        let share = (1.0 / labels.len() as f64) as f32;
        let mut new = Neighbours {
            start: vec![0],
            ..Default::default()
        };
        let old_classes = (old.start.len() - 1) / 6;
        for k in 0..old_classes + 1 {
            for s in 0..6 {
                if k == c {
                    new.label.extend_from_slice(&labels);
                    new.prior.extend(std::iter::repeat_n(share, labels.len()));
                } else {
                    let from = 6 * (if k < c { k } else { k - 1 }) + s;
                    let of = old.start[from] as usize..old.start[from + 1] as usize;
                    new.label.extend_from_slice(&old.label[of.clone()]);
                    new.prior.extend_from_slice(&old.prior[of]);
                }
                new.start.push(new.label.len() as u32);
            }
        }
        atlas.neighbours = Some(new);
    }
}

fn splice(v: &mut Vec<f32>, at: usize, n: usize, with: f32) {
    v.splice(at..at, std::iter::repeat_n(with, n));
}

/// `label` the only one of a prior point that has not seen it.
fn add_prior(p: &mut Process, atlas: &mut Atlas, at: [usize; 3], label: u16) {
    let point = atlas.prior_index(at[0], at[1], at[2]);
    let of = atlas.prior_start[point] as usize..atlas.prior_start[point + 1] as usize;
    if atlas.prior_label[of.clone()].contains(&label) {
        return;
    }
    line(
        p,
        format!(
            "inserting label {} at prior ({}, {}, {})",
            label_name(i32::from(label)),
            at[0],
            at[1],
            at[2]
        ),
    );
    let (had, start) = (of.len() as i64, of.start);
    atlas.prior_label.splice(of.clone(), [label]);
    atlas.prior_value.splice(of, [1.0]);
    atlas.prior_start[point + 1..]
        .iter_mut()
        .for_each(|v| *v = (i64::from(*v) + 1 - had) as u32);
    debug_assert_eq!(atlas.prior_start[point] as usize, start);
}

/// The errors of [`larmorx_fs_core`] as this program's.
impl From<Stop> for End {
    fn from(s: Stop) -> End {
        End::Stop(s)
    }
}
