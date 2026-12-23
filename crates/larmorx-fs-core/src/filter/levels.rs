// SPDX-License-Identifier: Apache-2.0
//! The normalisation's histogram steps (`specs/freesurfer-filter.md` §28): the one-dimensional normalisation, the tissue
//! levels, the control-point search that uses them, the three-dimensional normalisation and its pruning.
//!
//! The control points grow from voxel to voxel until a pass adds none. FreeSurfer passes over the volume each time; only a
//! voxel beside a point added in the pass before can change its answer, so only those are asked again.

use larmorx_core::defects::{FS_588, FS_591, FS_595, FS_597, FS_598, FS_599};

use super::normalize::{FILED, FOUND, NormInfo, WHITE_MATTER, spread as spread_bits, text};
use super::{Values, extents, plain, set_plain};
use crate::maths::histo::{DIAG_WRITE, Histogram};
use crate::maths::{Output, Returned};
use crate::mri::geom::DIAG_SHOW;
use crate::mri::{Mri, types};
use crate::process::{DIAG_VERBOSE, Process, Stop, codes};
use crate::sse;
use crate::volume::{Dst, VolOut, Vols};

/// The least number of new control points a pass of the searches is content with.
const ENOUGH: i32 = 10;
/// The mm within which a voxel of cerebrospinal fluid takes a control point away: at once, and beside a brighter one.
const CSF_NEAR: f32 = 4.5;
const CSF_FAR: f32 = 7.0;

/// The tissue levels: the fluid's threshold and the values of white matter, gray matter and fluid.
#[derive(Clone, Copy, Debug)]
pub struct Levels {
    pub csf_threshold: f32,
    pub wm: f32,
    pub gm: f32,
    pub csf: f32,
}

/// What a growing step asks of a candidate.
#[derive(Clone, Copy, PartialEq)]
enum Grow {
    /// A control point beside it (by a face) and a window strictly within the limits.
    Faces,
    /// Four control points around it and its face neighbours within the limits.
    Around,
}

/// The volume the control points grow in.
struct Field<'a> {
    v: &'a Values<'a>,
    n: [usize; 3],
    low: f32,
    hi: f32,
    wm: f32,
    q: f32,
}

impl Field<'_> {
    /// The place of a voxel moved by `d`, the nearest one past an edge.
    #[inline(always)]
    fn moved(&self, i: usize, d: [i32; 3]) -> usize {
        let [w, h, _] = self.n;
        let at = [i % w, i / w % h, i / w / h];
        let c: [usize; 3] =
            std::array::from_fn(|k| (at[k] as i32 + d[k]).clamp(0, self.n[k] as i32 - 1) as usize);
        (c[2] * h + c[1]) * w + c[0]
    }

    /// Whether a voxel that may become a control point does.
    fn takes(&self, i: usize, control: &[u8], how: Grow) -> bool {
        let v0 = self.v.get(i);
        let (mut sum, mut n) = (0f32, 0);
        for dz in -1..=1i32 {
            for dy in -1..=1i32 {
                for dx in -1..=1i32 {
                    let face = dx.abs() + dy.abs() + dz.abs() <= 1;
                    if how == Grow::Faces && !face {
                        continue;
                    }
                    let k = self.moved(i, [dx, dy, dz]);
                    let v = self.v.get(k);
                    if how == Grow::Around && face && (v > self.hi || v < self.low) {
                        return false;
                    }
                    if control[k] > 0 {
                        sum = sse::add32(sum, v);
                        n += 1;
                    }
                }
            }
        }
        let least = if how == Grow::Around { 4 } else { 1 };
        n >= least && (v0 >= self.wm || sse::sub32(sum / n as f32, v0) < self.q / 2.0)
    }

    /// The passes: `open` tells the voxels that may become control points. The number added.
    fn grow(
        &self,
        control: &mut [u8],
        open: impl Fn(usize) -> bool,
        how: Grow,
        mut pass: impl FnMut(i32),
    ) -> i32 {
        let steps: Vec<[i32; 3]> = (0..27)
            .map(|k: i32| [k % 3 - 1, k / 3 % 3 - 1, k / 9 - 1])
            .filter(|d| {
                *d != [0; 3] && (how == Grow::Around || d[0].abs() + d[1].abs() + d[2].abs() == 1)
            })
            .collect();
        let mut asked = vec![false; control.len()];
        let mut from: Vec<usize> = control
            .iter()
            .enumerate()
            .filter(|(_, c)| **c > 0)
            .map(|(i, _)| i)
            .collect();
        let mut total = 0;
        loop {
            let mut list = Vec::new();
            for &i in &from {
                for &d in &steps {
                    let k = self.moved(i, d);
                    if control[k] == 0 && !asked[k] {
                        asked[k] = true;
                        list.push(k);
                    }
                }
            }
            for &i in &list {
                asked[i] = false;
            }
            list.retain(|&i| open(i) && self.takes(i, control, how));
            for &i in &list {
                control[i] = FOUND;
            }
            let n = list.len() as i32;
            pass(n);
            total += n;
            if n == 0 {
                return total;
            }
            from = list;
        }
    }
}

impl Process {
    /// `MRInormFillHistograms(mri, mni)`: each window's histogram, the darkest and the brightest bins emptied.
    pub fn mri_norm_fill_histograms(&mut self, m: &Mri, mni: &mut NormInfo) -> Result<i32, Stop> {
        if mni.windows_above.saturating_add(mni.windows_below) > 80 {
            self.note(
                &FS_591,
                "more than 80 windows: refused (FreeSurfer writes outside its arrays)",
            );
            self.error_exit(
                codes::BAD_PARM,
                b"MRInormFillHistograms: more than 80 windows",
            )?;
            return Ok(codes::BAD_PARM);
        }
        let old = std::mem::take(&mut mni.histograms);
        let mut old = old.into_iter();
        for r in &mni.regions {
            let mut given = old.next();
            let made = self.mri_histogram_region(m, 0, given.as_mut(), r)?;
            let mut h = match made {
                Returned::New(h) => h,
                _ => given.unwrap_or_else(|| Histogram::new(0)),
            };
            for i in 0..h.nbins.max(0) as usize {
                let b = h.bins[i];
                if (0.0..=30.0).contains(&b) || (225.0..=255.0).contains(&b) {
                    h.counts[i] = 0.0;
                }
            }
            mni.histograms.push(h);
        }
        Ok(codes::NONE)
    }

    /// `MRInormalize(src, dst, mni)`: the one-dimensional normalisation, along the rows.
    pub fn mri_normalize_1d(
        &mut self,
        src: &mut Mri,
        dst: Dst,
        mni: Option<&mut NormInfo>,
    ) -> Result<VolOut, Stop> {
        let mut own = NormInfo::default();
        let mni = match mni {
            Some(m) => m,
            None => {
                self.mri_norm_init(src, &mut own, 0, 0, 0, 0, 0.0)?;
                &mut own
            }
        };
        self.mri_norm_fill_histograms(src, mni)?;
        let (mut inputs, mut outputs) = (Vec::new(), Vec::new());
        let n = self.mri_norm_find_peaks(mni, &mut inputs, &mut outputs)?;
        if n == 0 {
            self.put_out(
                b"ERROR: MRInormalize(): could not find any valid peaks.\nMake sure the Talairach alignment is correct. See \nhttp://surfer.nmr.mgh.harvard.edu/fswiki/FsTutorial/Talairach_freeview\n",
            );
            self.error_printf(codes::BAD_PARM, b"");
            return Ok(VolOut::Nothing);
        }
        self.put_out(format!("MRIsplineNormalize(): npeaks = {n}\n").as_bytes());
        if n == 1 {
            self.put_out(b"ERROR: number of peaks must be > 1 for spline\n");
            return Ok(VolOut::Nothing);
        }
        if self.gdiag & DIAG_SHOW != 0 {
            self.put_err(format!("normalization found {n} peaks:\n").as_bytes());
            for i in 0..n as usize {
                self.put_err(
                    format!(
                        "{i}: {} --> {}\n",
                        text("%2.1f", inputs[i].into()),
                        text("%2.3f", outputs[i].into())
                    )
                    .as_bytes(),
                );
            }
        }
        self.mri_spline_normalize(src, dst, None, &inputs, &outputs, n)
    }

    /// Bin `i`'s value of a histogram, 0 outside it (FS-597).
    fn bin_value(&mut self, h: &Histogram, i: i32) -> f32 {
        match usize::try_from(i).ok().and_then(|i| h.bins.get(i)) {
            Some(v) => *v,
            None => {
                self.note(&FS_597, "a tissue level's bin outside the smoothed histogram: 0 (FreeSurfer reads memory it does not own)");
                0.0
            }
        }
    }

    /// The tissue levels of `src` under the control points `control` (above 0).
    fn tissue_levels(&mut self, src: &Mri, control: &[u8]) -> Result<Levels, Stop> {
        let mut c = self.new_with_header(src, types::UCHAR, 1)?;
        c.voxels = Some(control.iter().map(|&b| u8::from(b >= 1)).collect());
        let h = self.mri_histogram_label(src, &c, 1, 0)?;
        drop(c);
        let mut best = -1;
        let mut most = 0f32;
        for (i, &n) in h.counts.iter().take(h.nbins.max(0) as usize).enumerate() {
            if n > most {
                (best, most) = (i as i32, n);
            }
        }
        let mut wm = self.bin_value(&h, best);
        self.put_out(
            format!("white matter peak found at {}\n", text("%2.0f", wm.into())).as_bytes(),
        );
        let mut h = self.mri_histogram(src, 0)?;
        let plots = self.gdiag & (DIAG_WRITE | DIAG_VERBOSE) == DIAG_WRITE | DIAG_VERBOSE;
        if plots {
            self.histo_plot(&h, b"h0.plt");
        }
        self.histo_clear_zero_bin(&mut h);
        for i in 0..h.nbins.max(0) as usize {
            if (0.0..=5.0).contains(&h.bins[i]) {
                h.counts[i] = 0.0;
            }
        }
        let Returned::New(hs) = self.histo_smooth(&mut h, Output::New, 2.0)? else {
            return Ok(Levels {
                csf_threshold: 0.0,
                wm,
                gm: 0.0,
                csf: 0.0,
            });
        };
        if plots {
            self.histo_plot(&h, b"h.plt");
            self.histo_plot(&hs, b"hs.plt");
        }
        let bs = hs.bin_size;
        let (from, to) = (
            self.to_int(sse::widen(sse::sub32(wm, 20.0))),
            self.to_int(sse::widen(sse::add32(wm, 20.0))),
        );
        let wp = self.histo_find_highest_peak_in_region(&hs, from, to);
        wm = self.bin_value(&hs, wp);
        self.put_out(
            format!("white matter peak found at {}\n", text("%2.0f", wm.into())).as_bytes(),
        );
        let below = |b: i32, k: f32| sse::widen(sse::sub32(b as f32, sse::mul32(k, bs)));
        let at = self.nint(below(wp, 5.0));
        self.histo_find_previous_valley(&hs, at);
        let peak_from = |p: &mut Process, v: f64| {
            let b = p.to_int(v);
            if b == i32::MIN {
                p.note(
                    &FS_597,
                    "a peak search from below the int range: none (FreeSurfer crashes)",
                );
                return -1;
            }
            p.histo_find_previous_peak(&hs, b, 10)
        };
        let mut gp = peak_from(self, below(wp, 10.0));
        if gp < 0 {
            gp = self.histo_find_bin(&hs, sse::mul32(0.75, wm));
        }
        let start = self.to_int(below(gp, 10.0));
        let gv = self.histo_find_previous_valley(&hs, start);
        let mut cp = peak_from(self, below(gv, 10.0));
        if cp < 0 {
            cp = self.histo_find_bin(&hs, (f64::from(gp) * 0.5) as f32);
        }
        if f64::from(gp) > 0.8 * f64::from(wp) {
            gp = (0.8 * f64::from(wp)) as i32;
        }
        if f64::from(cp) > 0.75 * f64::from(gp) {
            cp = (0.75 * f64::from(gp)) as i32;
        }
        if self.bin_value(&hs, gp) < 40.0 {
            gp = (0.7 * f64::from(wp)) as i32;
        }
        if cp <= 0 || gv <= 0 {
            cp = (0.5 * f64::from(gp)) as i32;
        }
        let (gm, valley) = (self.bin_value(&hs, gp), self.bin_value(&hs, gv));
        self.put_out(
            format!(
                "gm peak at {} ({gp}), valley at {} ({gv})\n",
                text("%2.0f", gm.into()),
                text("%2.0f", valley.into())
            )
            .as_bytes(),
        );
        let t = gp.wrapping_mul(2).wrapping_add(cp) / 3;
        let (csf, csf_threshold) = (self.bin_value(&hs, cp), self.bin_value(&hs, t));
        self.put_out(
            format!(
                "csf peak at {}, setting threshold to {}\n",
                text("%2.0f", csf.into()),
                text("%2.0f", csf_threshold.into())
            )
            .as_bytes(),
        );
        Ok(Levels {
            csf_threshold,
            wm,
            gm,
            csf,
        })
    }

    /// The window search on bytes in the units of the program's calls: the new points' number.
    #[allow(clippy::too_many_arguments)]
    fn window_search(
        &mut self,
        src: &Mri,
        wm: f32,
        above: f32,
        below: f32,
        half_mm: f32,
        control: &mut [u8],
        left_out: Option<&[bool]>,
        threads: usize,
    ) -> Result<i32, Stop> {
        let half = self.nint(sse::widen(sse::div32(half_mm, src.geom.xsize)));
        let limits = [sse::sub32(wm, below).floor(), sse::add32(wm, above).floor()];
        Ok(self
            .window_points(src, limits, half.into(), control, left_out, threads)?
            .unwrap_or(0))
    }

    /// The line about the diagnostic voxel after a step.
    fn told_after(&mut self, step: &str, control: &[u8], n: [usize; 3]) {
        let [x, y, z] = self.gvoxel;
        if x < 0 {
            return;
        }
        if let Some(on) = at_voxel(control, n, self.gvoxel) {
            let not = if on > 0 { "" } else { "NOT " };
            self.put_out(
                format!("after {step} - ({x}, {y}, {z}) is {not}a control point\n").as_bytes(),
            );
        }
    }

    /// `MRInormFindControlPoints(src, wm_target, above, below, ctrl, which, scan_type, not_control)`: into `ctrl` (then `Some(None)`) or a new
    /// volume; `None` after its error.
    #[allow(clippy::too_many_arguments)]
    pub fn mri_norm_find_control_points(
        &mut self,
        src: &mut Mri,
        wm_target: f32,
        above: f32,
        below: f32,
        ctrl: Option<&mut Mri>,
        which: i32,
        left_out: Option<&Mri>,
        threads: usize,
    ) -> Result<Option<Option<Mri>>, Stop> {
        let target = if wm_target == 0.0 {
            WHITE_MATTER
        } else {
            wm_target
        };
        let n = extents(src);
        let mut made = None;
        let c = match ctrl {
            Some(c) => c,
            None => made.insert(self.new_with_header(src, types::UCHAR, 1)?),
        };
        self.mri_norm_add_file_points(c, FILED, Some(src))?;
        let marks = self.marks_above_0(left_out, n)?;
        let marks = marks.as_deref();
        let mut v = self.take_control(c, n)?;
        let (a, b) = (f64::from(above), f64::from(below));
        // the first search
        for p in 0..=10 {
            let wider = 5.0 * f64::from(p);
            let found = self.window_search(
                src,
                target,
                (1.5 * a - wider) as f32,
                (1.5 * b + wider) as f32,
                3.0,
                &mut v,
                marks,
                threads,
            )?;
            let last = p == 10;
            if found >= ENOUGH && !last {
                break;
            }
            if last {
                let reproduce = self.mode().reproduce();
                if found >= ENOUGH {
                    let how = if reproduce {
                        "given up, as FreeSurfer does"
                    } else {
                        "kept"
                    };
                    self.note(&FS_599, format!("the eleventh pass of the first control-point search found enough: {how}"));
                }
                if found < ENOUGH || reproduce {
                    self.error_printf(
                        codes::UNSUPPORTED,
                        b"MRInormFindControlPoints: could not find enough control points",
                    );
                    return Ok(None);
                }
            }
        }
        self.window_search(src, target, above, below, 2.0, &mut v, marks, threads)?;
        let l = self.tissue_levels(src, &v)?;
        v.fill(0);
        // the second search
        let mut count;
        let mut p = 0;
        loop {
            let wider = 5.0 * f64::from(p);
            let (up, down) = (
                (1.5 * a + wider).ceil() as f32,
                (1.5 * b + wider).ceil() as f32,
            );
            count = self.window_search(src, target, up, down, 3.0, &mut v, marks, threads)?;
            if count >= ENOUGH {
                break;
            }
            let (mut lo, mut hi) = (0f32, 0f32);
            self.mri_val_range(src, &mut lo, &mut hi)?;
            let covers = !(target - down > lo.max(-1e9)) && !(target + up < hi.min(1e9));
            if covers || p > 100_000 {
                self.note(&FS_598, "fewer than 10 voxels can become control points: an error (FreeSurfer's search never ends)");
                self.error_exit(
                    codes::BAD_PARM,
                    b"MRInormFindControlPoints: fewer than 10 voxels can become control points",
                )?;
                return Ok(None);
            }
            p += 1;
        }
        self.told_after("7x7x7", &v, n);
        let low = (f64::from(target) - (f64::from(sse::sub32(l.wm, l.gm)) / 3.0).floor()) as f32;
        let widest = f64::from(target) - 1.5 * b;
        let low = if widest >= f64::from(low) {
            widest as f32
        } else {
            low
        };
        count += self.window_search(
            src,
            target,
            above.ceil(),
            sse::sub32(target, low).ceil(),
            2.0,
            &mut v,
            marks,
            threads,
        )?;
        self.told_after("5x5x5", &v, n);
        // the points grow where the intensities go on slowly
        let q = sse::div32(sse::sub32(l.wm, l.gm), 4.0);
        let (mut low, hi) = (sse::sub32(target, q), sse::add32(above, target));
        let Some(half) = self.half_width(f64::from(sse::div32(1.0, src.geom.xsize).ceil()))? else {
            return Ok(None);
        };
        let shown = self.gdiag & DIAG_SHOW != 0;
        let values = Values::of(self, src, 0)?;
        let mut lines = Vec::new();
        if which >= 1 {
            // a window strictly within the limits: none outside them near
            let all = n[0] * n[1] * n[2];
            let mut bad: Vec<u8> = (0..all)
                .map(|i| {
                    let v = values.get(i);
                    u8::from(v >= hi || v <= low)
                })
                .collect();
            spread_bits(&mut bad, n, half, threads);
            let f = Field {
                v: &values,
                n,
                low,
                hi,
                wm: target,
                q,
            };
            let open = |i: usize| {
                let v0 = values.get(i);
                v0 >= low && v0 <= hi && bad[i] == 0 && !marks.is_some_and(|m| m[i])
            };
            let side = 2 * half + 1;
            count += f.grow(&mut v, open, Grow::Faces, |k| {
                lines.push(format!(
                    "{k} contiguous {side}x{side}x{side} control points added above {}\n",
                    text("%2.0f", low.into())
                ));
            });
        }
        if shown {
            self.put_err(lines.concat().as_bytes());
        }
        self.told_after("3x3x3", &v, n);
        let other = sse::sub32(target, below);
        low = if low >= other { low } else { other };
        lines.clear();
        if which >= 2 {
            let f = Field {
                v: &values,
                n,
                low,
                hi,
                wm: target,
                q,
            };
            let open = |i: usize| {
                let v0 = values.get(i);
                v0 >= low && v0 <= hi && !marks.is_some_and(|m| m[i])
            };
            count += f.grow(&mut v, open, Grow::Around, |k| {
                lines.push(format!(
                    "{k} contiguous 6-connected control points added above threshold {}\n",
                    text("%2.0f", low.into())
                ));
            });
        }
        drop(values);
        if shown {
            self.put_err(lines.concat().as_bytes());
        }
        self.told_after("6-connected", &v, n);
        Process::remove_outliers(&mut v, n, 2);
        self.put_control(c, n, v)?;
        count += self.mri_norm_add_file_points(c, FILED, Some(src))?;
        if shown {
            self.put_err(format!("{count} control points found.\n").as_bytes());
        }
        let g = self.gvoxel;
        if g[0] >= 0 {
            let on = self.mri_get_vox_val(c, g[0], g[1], g[2], 0, 0)? > 0.0;
            let t1 = self.mri_get_vox_val(src, g[0], g[1], g[2], 0, 0)?;
            let not = if on { "" } else { " NOT" };
            self.put_out(
                format!(
                    "({}, {}, {}) is{not} a control point (T1={})\n",
                    g[0],
                    g[1],
                    g[2],
                    text("%2.0f", t1.into())
                )
                .as_bytes(),
            );
        }
        Ok(Some(made))
    }

    /// `MRI3dNormalize(orig, src, wm_target, norm, above, below, only_file, prune, bias_sigma, scan_type, not_control)`: `orig` none is `src`
    /// itself; `norm` a new volume, the source ([`Dst::Src`]), `orig` ([`Dst::Other`]) or the caller's.
    #[allow(clippy::too_many_arguments)]
    pub fn mri_3d_normalize(
        &mut self,
        orig: Option<&mut Mri>,
        src: &mut Mri,
        wm_target: f32,
        norm: Dst,
        above: f32,
        below: f32,
        only_file: bool,
        prune: bool,
        bias_sigma: f32,
        left_out: Option<&Mri>,
        threads: usize,
    ) -> Result<VolOut, Stop> {
        let target = if wm_target == 0.0 {
            WHITE_MATTER
        } else {
            wm_target
        };
        let mut v = Vols::new(src, orig, norm);
        let Some(mut copy) = self.mri_change_type(v.a(), types::FLOAT, 0.0, 255.0, 1)? else {
            return Ok(VolOut::Nothing);
        };
        if !v.has_dst() {
            let Some(d) = self.mri_copy(&copy, None)?.new_object() else {
                return Ok(VolOut::Nothing);
            };
            v.set_dst(d);
        }
        let mut c = if only_file {
            let mut c = self.new_with_header(&copy, types::UCHAR, 1)?;
            let n = self.mri_norm_add_file_points(&mut c, FILED, Some(&copy))?;
            self.put_err(format!("only using {n} unique control points from file...\n").as_bytes());
            if self.env.is_set("WRITE_CONTROL_POINTS") {
                self.put_out(b"writing control point volume to cp.mgz\n");
                self.mri_write(&mut c, b"cp.mgz", -1)?;
            }
            c
        } else {
            match self.mri_norm_find_control_points(
                &mut copy, target, above, below, None, 2, left_out, threads,
            )? {
                Some(Some(c)) => c,
                _ => {
                    self.error_exit(codes::UNSUPPORTED, b"MRInormFindControlPoints failed")?;
                    return Ok(VolOut::Nothing);
                }
            }
        };
        self.write_control(&mut c, Some(&copy))?;
        for b in c.voxels.as_deref_mut().unwrap_or(&mut []) {
            *b = u8::from(*b >= 1);
        }
        if prune {
            let orig = if v.has_b() {
                v.vol_mut(1)
            } else {
                v.vol_mut(0)
            };
            self.remove_gray_matter_points(&mut c, orig, target, above, below, threads)?;
        }
        let Some(mut bias) = self.mri_build_bias_image(&mut copy, &mut c, bias_sigma, threads)?
        else {
            return Ok(VolOut::Nothing);
        };
        self.write_bias(&mut bias)?;
        let calls = self.norm.calls;
        if self.gdiag & (DIAG_WRITE | DIAG_VERBOSE) == DIAG_WRITE | DIAG_VERBOSE {
            self.put_err(b"writing out control and bias volumes...\n");
            for (m, name) in [(&mut copy, "src"), (&mut c, "ctrl"), (&mut bias, "bias")] {
                self.mri_write(m, format!("{name}{calls}.mgh").as_bytes(), -1)?;
            }
        }
        self.norm.calls += 1;
        drop(c);
        let n = extents(&copy);
        let bytes = v.d().kind == types::UCHAR;
        let whole = plain(v.d(), 0) && extents(v.d()) == n;
        let (from, by) = (Values::of(self, &copy, 0)?, Values::of(self, &bias, 0)?);
        for i in 0..n[0] * n[1] * n[2] {
            let at = [i % n[0], i / n[0] % n[1], i / n[0] / n[1]].map(|c| c as i32);
            let (s, b) = (from.get(i), by.get(i));
            let mut new = if b.abs() < f32::EPSILON {
                s
            } else {
                sse::div32(sse::mul32(target, s), b)
            };
            if bytes && new > 255.0 {
                new = 255.0;
            }
            if at == self.gvoxel {
                let to = self.nint(sse::widen(new));
                let [x, y, z] = at;
                self.put_out(
                    format!(
                        "bias at ({x}, {y}, {z}) = {}, T1 {} --> {to}\n",
                        text("%2.1f", b.into()),
                        text("%2.0f", s.into())
                    )
                    .as_bytes(),
                );
            }
            if !(whole && set_plain(v.d_mut(), i, new)) {
                self.mri_set_vox_val(v.d_mut(), at[0], at[1], at[2], 0, new, 0)?;
            }
        }
        if !only_file && (extents(v.d()) != n || v.d().nframes != copy.nframes) {
            // (the copy back is discarded: only its messages are left of it)
            self.mri_copy(v.d(), Some(&mut copy))?;
        }
        Ok(v.out())
    }

    /// The grey matter pruning of [`Process::mri_3d_normalize`]: `c` holds 0 and 1.
    fn remove_gray_matter_points(
        &mut self,
        c: &mut Mri,
        src: &mut Mri,
        target: f32,
        above: f32,
        below: f32,
        threads: usize,
    ) -> Result<(), Stop> {
        let n = extents(src);
        let [w, h, d] = n;
        let place = |p: [i32; 3]| (p[2] as usize * h + p[1] as usize) * w + p[0] as usize;
        let mut control = self.take_control(c, n)?;
        let l = self.tissue_levels(src, &control)?;
        self.put_out(
            format!(
                "using csf threshold {} for control point removal\n",
                text("%2.0f", l.csf_threshold.into())
            )
            .as_bytes(),
        );
        // the points two erosions in
        let mut inside = self.new_with_header(src, types::UCHAR, 1)?;
        inside.voxels = Some(control.clone());
        let ones = |m: &Mri| {
            m.voxels
                .as_deref()
                .unwrap_or(&[])
                .iter()
                .filter(|&&b| b == 1)
                .count()
        };
        for k in 0..2 {
            let left = ones(&inside);
            self.put_out(format!("after {k} erosions, {left} voxels remaining\n").as_bytes());
            let VolOut::New(eroded) = self.mri_erode(&mut inside, Dst::New)? else {
                break;
            };
            if ones(&eroded) <= 100 {
                break;
            }
            inside = eroded;
        }
        let outside: Vec<usize> = control
            .iter()
            .zip(inside.voxels.as_deref().unwrap_or(&[]))
            .enumerate()
            .filter(|(_, (c, i))| **c != **i)
            .map(|(i, _)| i)
            .collect();
        // white matter anew, for its spread
        let mut points = larmorx_core::pages::zeros::<u8>(control.len());
        self.window_search(src, target, above, below, 3.0, &mut points, None, threads)?;
        for b in &mut points {
            *b = u8::from(*b >= 1);
        }
        inside.voxels = Some(points);
        let mut points = match self.mri_erode(&mut inside, Dst::New)? {
            VolOut::New(m) => m,
            _ => inside,
        };
        if ones(&points) < 100 {
            self.mri_norm_gently_find_points(
                src,
                target,
                above,
                below,
                Some(&mut points),
                None,
                threads,
            )?;
        }
        let Some(half) = self.half_width(f64::from(sse::div32(4.0, src.geom.xsize).ceil()))? else {
            return Ok(());
        };
        let half = half as i32;
        self.norm.prunings += 1;
        let k = self.norm.prunings;
        let writes = self.gdiag & (DIAG_WRITE | DIAG_VERBOSE) == DIAG_WRITE | DIAG_VERBOSE;
        if writes {
            self.put_out(
                format!("writing control point and src files for call {k}...\n").as_bytes(),
            );
            let mut m = self.new_with_header(src, types::UCHAR, 1)?;
            let mut o = larmorx_core::pages::zeros::<u8>(control.len());
            for &i in &outside {
                o[i] = 1;
            }
            m.voxels = Some(o);
            self.mri_write(&mut m, format!("co{k}.mgz").as_bytes(), -1)?;
            self.mri_write(&mut points, format!("ci{k}.mgz").as_bytes(), -1)?;
            m.voxels = Some(control.clone());
            self.mri_write(&mut m, format!("cb{k}.mgz").as_bytes(), -1)?;
            self.mri_write(src, format!("orig{k}.mgz").as_bytes(), -1)?;
        }
        let g = self.gvoxel;
        if g[0] >= 0
            && let Some(on) = at_voxel(&control, n, g)
        {
            let at = format!("({}, {}, {})", g[0], g[1], g[2]);
            if on == 0 {
                self.put_out(format!("{at} is NOT a control point\n").as_bytes());
            } else {
                let i = place(g);
                let not = |b: bool| if b { "" } else { "NOT " };
                let within = points.voxels.as_deref().is_some_and(|p| p[i] > 0);
                self.put_out(
                    format!(
                        "{at} is a control point, is {}inside, is {}outside\n",
                        not(within),
                        not(outside.contains(&i))
                    )
                    .as_bytes(),
                );
            }
        }
        // how often a brighter voxel lies near one, in white matter
        let mut pairs = 0i32;
        {
            let v = Values::of(self, src, 0)?;
            let marks = points.voxels.as_deref().unwrap_or(&[]);
            let whole = plain(&points, 0) && points.kind == types::UCHAR;
            for (i, _) in marks.iter().enumerate().filter(|(_, m)| whole && **m > 0) {
                let v0 = v.get(i);
                let at = [i % w, i / w % h, i / w / h];
                for z in clamped(at[2], half, d) {
                    for y in clamped(at[1], half, h) {
                        for x in clamped(at[0], half, w) {
                            let k = (z * h + y) * w + x;
                            if marks[k] > 0 {
                                let v = v.get(k);
                                pairs = pairs.wrapping_add(i32::from(v > v0 && v < target));
                            }
                        }
                    }
                }
            }
        }
        drop(points);
        let spread = f64::from(sse::div32(sse::sub32(l.wm, l.gm), 10.0));
        let low = sse::add32(sse::div32(sse::add32(l.wm, l.gm), 2.0), 10.0);
        self.put_out(
            format!(
                "wm standard deviation = {} ({pairs} DOFs), low wm thresh={}\n",
                text("%2.1f", spread),
                text("%2.3f", low.into())
            )
            .as_bytes(),
        );
        // which voxels have fluid in the box of each distance: only those are searched
        let fluid = {
            let v = Values::of(self, src, 0)?;
            let csf: Vec<u8> = (0..w * h * d)
                .map(|i| u8::from(v.get(i) <= l.csf_threshold))
                .collect();
            let boxes: [Vec<u8>; 2] = [CSF_NEAR, CSF_FAR].map(|most| {
                let half = self.nint(sse::widen(sse::div32(most, src.geom.xsize)));
                let mut b = csf.clone();
                spread_bits(&mut b, n, half.clamp(0, i32::MAX) as usize, threads);
                b
            });
            boxes
        };
        // the outer points one by one, columns outermost
        let mut outside = outside;
        outside.sort_unstable_by_key(|&i| (i % w, i / w % h, i / w / h));
        let (mut near, mut removed, mut retained) = (0i32, 0i32, 0i32);
        for i in outside {
            let at = [i % w, i / w % h, i / w / h].map(|c| c as i32);
            let v0 = self.mri_get_vox_val(src, at[0], at[1], at[2], 0, 0)?;
            let hi = (f64::from(v0) + 2.0 * spread) as f32;
            let told = at == self.gvoxel;
            let name = format!("({}, {}, {})", at[0], at[1], at[2]);
            if told {
                self.put_out(
                    format!(
                        "{name}={}, is ctrl - checking for nbhd vals > {}\n",
                        text("%2.0f", v0.into()),
                        text("%2.0f", hi.into())
                    )
                    .as_bytes(),
                );
            }
            if fluid[0][i] != 0 && self.csf_in_window(src, at, CSF_NEAR, l.csf_threshold)? {
                if told {
                    self.put_out(
                        format!(
                            "removing voxel {name} due to csf proximity (< {} mm)\n",
                            text("%2.0f", CSF_NEAR.into())
                        )
                        .as_bytes(),
                    );
                }
                control[i] = 0;
                near += 1;
                continue;
            }
            let mut examined = 0;
            if v0 > low {
                continue;
            }
            let mut gone = false;
            'window: for dx in -half..=half {
                for dy in -half..=half {
                    for dz in -half..=half {
                        let q = [
                            (at[0] + dx).clamp(0, w as i32 - 1),
                            (at[1] + dy).clamp(0, h as i32 - 1),
                            (at[2] + dz).clamp(0, d as i32 - 1),
                        ];
                        if control[place(q)] == 0 {
                            continue;
                        }
                        examined += 1;
                        let v = self.mri_get_vox_val(src, q[0], q[1], q[2], 0, 0)?;
                        if v <= hi {
                            continue;
                        }
                        gone = fluid[1][i] != 0
                            && self.csf_in_window(src, at, CSF_FAR, l.csf_threshold)?;
                        if told {
                            let how = if gone {
                                "removing"
                            } else {
                                "retaining due to lack of CSF proximity"
                            };
                            self.put_out(
                                format!(
                                    "found nbhd val {} at ({}, {}, {}) -> {how}\n",
                                    text("%2.0f", v.into()),
                                    q[0],
                                    q[1],
                                    q[2]
                                )
                                .as_bytes(),
                            );
                        }
                        if gone {
                            control[i] = 0;
                            removed += 1;
                        } else {
                            retained += 1;
                        }
                        break 'window;
                    }
                }
            }
            if told {
                let not = if gone { "" } else { "NOT " };
                self.put_out(
                    format!("{examined} voxels examined, {name} {not}removed\n").as_bytes(),
                );
            }
        }
        // the file's points stay
        for p in self.norm.points.clone() {
            let inside = (0..3).all(|k| p[k] >= 0 && (p[k] as usize) < n[k]);
            if !inside {
                self.note(&FS_588, "a control point of the file outside the control volume: read as 0 (FreeSurfer reads and writes outside it)");
                removed -= 1;
            } else if control[place(p)] == 0 {
                control[place(p)] = 1;
                removed -= 1;
            }
        }
        self.put_control(c, n, control)?;
        if writes {
            self.mri_write(c, format!("ca{k}.mgz").as_bytes(), -1)?;
        }
        self.put_out(
            format!(
                "{} potential gm control points removed ({retained} >7 mm from csf retained, {near} < 4.5 mm removed)\n",
                near.wrapping_add(removed)
            )
            .as_bytes(),
        );
        let _ = &FS_595;
        Ok(())
    }
}

/// The places from `c - half` to `c + half` of an axis of `n`, the nearest one standing for one past its ends.
fn clamped(c: usize, half: i32, n: usize) -> impl Iterator<Item = usize> {
    (-half..=half).map(move |k| (c as i32 + k).clamp(0, n as i32 - 1) as usize)
}

/// The byte at a voxel, when it lies in the volume.
fn at_voxel(v: &[u8], n: [usize; 3], p: [i32; 3]) -> Option<u8> {
    let inside = (0..3).all(|k| p[k] >= 0 && (p[k] as usize) < n[k]);
    inside.then(|| v[(p[2] as usize * n[1] + p[1] as usize) * n[0] + p[0] as usize])
}
