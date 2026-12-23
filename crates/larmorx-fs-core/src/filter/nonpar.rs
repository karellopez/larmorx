// SPDX-License-Identifier: Apache-2.0
//! The non-parametric white matter and cortex classification (`specs/freesurfer-filter.md` §20):
//! `MRIreclassifyWMCtxNonPar` and `MRIclassifyAmbiguousNonPar`; with it §39's class statistics by labels
//! (`MRIcomputeClassStatisticsSeg`).

use larmorx_core::defects::{FS_52, FS_53, FS_573, FS_575, FS_1231};

use super::border::join_neighbours;
use super::{each, extents, plain, values};
use crate::clib::printf::sprintf_f64;
use crate::maths::histo::Histogram;
use crate::mri::{Mri, types};
use crate::process::{Process, Stop};
use crate::volume::dilate::SegStats;
use crate::volume::{Dst, VolOut, Vols};

/// White matter's labels.
pub const WHITE_LABELS: [i32; 7] = [2, 41, 251, 252, 253, 254, 255];
/// The cortex's labels.
pub const CORTEX_LABELS: [i32; 2] = [3, 42];

const WM: u8 = 1;
const CTX: u8 = 2;

fn g(v: f64) -> String {
    String::from_utf8_lossy(&sprintf_f64(b"%g", v)).into_owned()
}

fn class(label: i32) -> u8 {
    if WHITE_LABELS.contains(&label) {
        WM
    } else if CORTEX_LABELS.contains(&label) {
        CTX
    } else {
        0
    }
}

/// The two classes' threshold: the crossing's bin and the PDFs.
struct Crossing {
    wm: Histogram,
    ctx: Histogram,
    bin: usize,
}

impl Process {
    /// A segmentation's labels, in memory order.
    fn labels_of(&mut self, seg: &Mri) -> Result<Vec<i32>, Stop> {
        let v = match values(seg, 0) {
            Some(v) => v,
            None => self.values_slowly(seg, 0)?,
        };
        Ok(v.into_iter().map(|v| self.int_fs12(f64::from(v))).collect())
    }

    /// The statistics of `norm` over a class of `seg`, printed; `None` after the message of a class without a voxel.
    fn class_stats(
        &mut self,
        seg: &mut Mri,
        norm: &Mri,
        wm: bool,
    ) -> Result<Option<(Mri, SegStats)>, Stop> {
        let (labels, line, name): (&[i32], _, _) = if wm {
            (&WHITE_LABELS, "wmstats  n", "WM")
        } else {
            (&CORTEX_LABELS, "ctxstats n", "CTX")
        };
        let VolOut::New(mask) = self.mri_match_segs(seg, labels, 1, Dst::New)? else {
            return Ok(None);
        };
        let (n, s) = self.mri_seg_stats(&mask, 1, norm, 0)?;
        if n == 0 {
            self.put_out(format!("ERROR: could not find any {name} voxels\n").as_bytes());
            return Ok(None);
        }
        let [mean, std, min, max] = [s.mean, s.std, s.min, s.max].map(|v| g(f64::from(v)));
        self.put_out(
            format!("{line}={n:6}, mean={mean}, std={std}, min={min}, max={max}\n").as_bytes(),
        );
        Ok(Some((mask, s)))
    }

    /// The classes' histograms as PDFs and the bin where they cross; `None` when a class has no voxel.
    fn class_crossing(&mut self, seg: &mut Mri, norm: &Mri) -> Result<Option<Crossing>, Stop> {
        let Some((wm, w)) = self.class_stats(seg, norm, true)? else {
            return Ok(None);
        };
        let Some((ctx, c)) = self.class_stats(seg, norm, false)? else {
            return Ok(None);
        };
        let least = |a: f32, b: f32| if a < b { a } else { b };
        let (lo, hi) = (least(w.min, c.min), least(w.max, c.max));
        self.put_out(
            format!(
                "hbminmin = {}, hbinmax = {}\n",
                g(f64::from(lo)),
                g(f64::from(hi))
            )
            .as_bytes(),
        );
        let pdf = |p: &mut Process, mask: &Mri| -> Result<Histogram, Stop> {
            let mut h = p.histo_seg(mask, 1, norm, f64::from(lo), f64::from(hi), 1.0)?;
            p.histo_sum_norm(&mut h);
            Ok(h)
        };
        let wm = pdf(self, &wm)?;
        let ctx = pdf(self, &ctx)?;
        let cdf = |h: &Histogram| {
            let mut sum = 0f64;
            h.counts[..h.nbins.max(0) as usize]
                .iter()
                .map(|&c| {
                    sum += f64::from(c);
                    sum as f32
                })
                .collect::<Vec<f32>>()
        };
        let (mut bin, mut least) = (0, f64::INFINITY);
        for (i, (w, c)) in cdf(&wm).into_iter().zip(cdf(&ctx)).enumerate() {
            let d = ((1.0 - f64::from(c)) - f64::from(w)).abs();
            if d < least {
                least = d;
                bin = i;
            }
        }
        Ok(Some(Crossing { wm, ctx, bin }))
    }

    /// `MRIreclassifyWMCtxNonPar(norm, seg, nitersmax, newseg)`: `seg` is the first volume of the call (a
    /// destination [`Dst::Src`] is `seg` itself, which FreeSurfer refuses).
    pub fn mri_reclassify_wm_ctx_nonpar(
        &mut self,
        norm: &Mri,
        seg: &mut Mri,
        passes: i32,
        dst: Dst,
        threads: usize,
    ) -> Result<VolOut, Stop> {
        self.put_out(format!("MRIreclassifyWMCtxNonPar(): nitersmax = {passes} \n").as_bytes());
        if matches!(dst, Dst::Src) {
            self.put_out(b"ERROR: cannot be done in-place\n");
            return Ok(VolOut::Nothing);
        }
        let Some(c) = self.class_crossing(seg, norm)? else {
            return Ok(VolOut::Nothing);
        };
        let thresh = c.wm.bins.get(c.bin).copied().unwrap_or(0.0);
        self.put_out(format!("thresh = {}\n", g(f64::from(thresh))).as_bytes());
        let mut v = Vols::new(seg, None, dst);
        let [w, h, d] = extents(v.a());
        let mut labels = self.labels_of(v.a())?;
        let mut intensity: Option<Vec<f32>> = None;
        let reproduce = self.mode().reproduce();
        for pass in 0..passes {
            if pass == 0 {
                if v.has_dst() {
                    let (a, d) = v.a_and_d();
                    self.mri_copy(a, Some(d))?;
                } else {
                    let Some(c) = self.mri_copy(v.a(), None)?.new_object() else {
                        return Ok(VolOut::Nothing);
                    };
                    v.set_dst(c);
                }
            }
            if intensity.is_none() {
                intensity = Some(if extents(norm) == [w, h, d] && plain(norm, 0) {
                    match values(norm, 0) {
                        Some(v) => v,
                        None => self.values_slowly(norm, 0)?,
                    }
                } else {
                    let mut out = larmorx_core::pages::room(w * h * d);
                    for z in 0..d as i32 {
                        for y in 0..h as i32 {
                            for x in 0..w as i32 {
                                let i = out.len();
                                out.push(if class(labels[i]) == 0 {
                                    0.0
                                } else {
                                    self.mri_get_vox_val(norm, x, y, z, 0, 0)?
                                });
                            }
                        }
                    }
                    out
                });
            }
            let norm = intensity.as_deref().unwrap_or(&[]);
            let classes: Vec<u8> = labels.iter().map(|&l| class(l)).collect();
            // each slice's border voxels, and whether one looked past the volume's far sides
            let mut slices: Vec<(Vec<u32>, bool, bool)> = vec![Default::default(); d];
            each(
                threads,
                slices.iter_mut().enumerate().collect(),
                |(z, out): (usize, &mut (Vec<u32>, bool, bool))| {
                    for y in 0..h {
                        for x in 0..w {
                            let i = (z * h + y) * w + x;
                            let k = classes[i];
                            if k == 0 {
                                continue;
                            }
                            let other = WM + CTX - k;
                            // a neighbour before the first voxel of an axis is the masks' outside value (0); one past
                            // the last is the next voxel of the memory for FreeSurfer
                            let after =
                                |inside: bool, step: usize, out: &mut (Vec<u32>, bool, bool)| {
                                    let j = i + step;
                                    if inside {
                                        return classes[j] == other;
                                    }
                                    if j < classes.len() {
                                        out.1 = true;
                                        return reproduce && classes[j] == other;
                                    }
                                    out.2 = true;
                                    false
                                };
                            let border = (x > 0 && classes[i - 1] == other)
                                | (y > 0 && classes[i - w] == other)
                                | (z > 0 && classes[i - w * h] == other)
                                | after(x + 1 < w, 1, out)
                                | after(y + 1 < h, w, out)
                                | after(z + 1 < d, w * h, out);
                            if border {
                                out.0.push(i as u32);
                            }
                        }
                    }
                },
            );
            if slices.iter().any(|s| s.1) {
                self.note(&FS_52, "a class voxel on the volume's side: its neighbour outside read as another voxel (`reproduce`) or as no class");
            }
            if slices.iter().any(|s| s.2) {
                self.note(&FS_53, "a class voxel on the volume's side: its neighbour outside the volume's memory read as no class");
            }
            let (mut border, mut recoded) = (0, 0);
            for i in slices.into_iter().flat_map(|s| s.0) {
                let i = i as usize;
                border += 1;
                let above = norm[i] > thresh;
                let new = match labels[i] {
                    3 if above => 2,
                    42 if above => 41,
                    2 if !above => 3,
                    41 if !above => 42,
                    _ => continue,
                };
                recoded += 1;
                labels[i] = new;
                let (x, y, z) = (i % w, i / w % h, i / w / h);
                self.mri_set_vox_val(v.d_mut(), x as i32, y as i32, z as i32, 0, new as f32, 0)?;
            }
            self.put_out(
                format!("iter {pass:2}/{passes:2} nborder = {border}, nrecode = {recoded}\n")
                    .as_bytes(),
            );
            if recoded == 0 {
                break;
            }
        }
        Ok(v.out())
    }

    /// `MRIclassifyAmbiguousNonPar(norm, seg, statseg, Qwm, Qctx, NdilWM, NdilCtx)`; `statseg` none: `seg` itself. It
    /// writes the classes' PDFs to `wm.pdf.dat` and `ctx.pdf.dat` in the working directory.
    #[allow(clippy::too_many_arguments)]
    pub fn mri_classify_ambiguous_nonpar(
        &mut self,
        norm: &Mri,
        seg: &mut Mri,
        statseg: Option<&mut Mri>,
        [q_wm, q_ctx]: [f64; 2],
        dilations: [i32; 2],
        threads: usize,
    ) -> Result<Option<Mri>, Stop> {
        self.put_out(
            format!(
                "MRIclassifyAmbiguousNonPar(): Qwm={}, Qctx={}, NdilWM={}, NdilCtx={} \n",
                g(q_wm),
                g(q_ctx),
                dilations[0],
                dilations[1]
            )
            .as_bytes(),
        );
        let c = match statseg {
            Some(s) => self.class_crossing(s, norm)?,
            None => self.class_crossing(seg, norm)?,
        };
        let Some(c) = c else {
            return Ok(None);
        };
        self.histo_write_txt(&c.wm, b"wm.pdf.dat");
        self.histo_write_txt(&c.ctx, b"ctx.pdf.dat");
        let n = c.wm.nbins.max(0) as usize;
        let ratio = |a: &Histogram, b: &Histogram, i: usize| {
            f64::from(a.counts[i]) / (f64::from(b.counts[i]) + 1e-6)
        };
        let low = (0..=c.bin.min(n.saturating_sub(1)))
            .rev()
            .find(|&i| ratio(&c.ctx, &c.wm, i) >= q_ctx);
        let high = (0..n).find(|&i| ratio(&c.wm, &c.ctx, i) >= q_wm);
        if low.is_none() || high.is_none() {
            self.note(&FS_573, "a threshold of the ambiguous class that no bin reaches: the histogram's edge bin (FreeSurfer reads one bin outside)");
        }
        let at = |i: usize| c.wm.bins.get(i).copied().unwrap_or(0.0);
        let (thresh, low, high) = (
            at(c.bin),
            at(low.unwrap_or(0)),
            at(high.unwrap_or(n.saturating_sub(1))),
        );
        self.put_out(
            format!(
                "thresh = ({},{},{})\n",
                g(f64::from(thresh)),
                g(f64::from(low)),
                g(f64::from(high))
            )
            .as_bytes(),
        );
        if dilations.iter().any(|&n| n <= 0) {
            self.note(
                &FS_575,
                "a class mask dilated 0 times or fewer: refused (FreeSurfer crashes)",
            );
            return Ok(None);
        }
        let labels = self.labels_of(seg)?;
        let e = extents(seg);
        let mut out = self.new_with_header(seg, types::UCHAR, 1)?;
        if labels.is_empty() {
            self.put_out(b"nhits = 0, nrecode = 0\n");
            return Ok(Some(out));
        }
        // either class within a voxel (each of FreeSurfer's further dilations starts again from the mask: FS-574)
        let classes: Vec<u8> = labels.iter().map(|&l| class(l)).collect();
        let near = join_neighbours(&classes, e, threads);
        let (mut hits, mut recoded) = (0, 0);
        let mut voxels = larmorx_core::pages::zeros::<u8>(classes.len());
        for (i, (&k, &near)) in classes.iter().zip(&near).enumerate() {
            voxels[i] = if k == WM { 255 } else { 1 };
            if near == 0 {
                continue;
            }
            hits += 1;
            let (x, y, z) = (i % e[0], i / e[0] % e[1], i / e[0] / e[1]);
            let v = self.mri_get_vox_val(norm, x as i32, y as i32, z as i32, 0, 0)?;
            if v > low && v < high {
                recoded += 1;
                voxels[i] = 128;
            }
        }
        out.voxels = Some(voxels);
        self.put_out(format!("nhits = {hits}, nrecode = {recoded}\n").as_bytes());
        Ok(Some(out))
    }

    /// `MRIcomputeClassStatisticsSeg(norm, seg, ...)` (§39): the mean and deviation of the white matter, then of the
    /// cortex, `None` for what FreeSurfer never sets (FS-1231); before them its value: 0, or 1 for a class without a
    /// voxel.
    pub fn mri_compute_class_statistics_seg(
        &mut self,
        norm: &Mri,
        seg: &mut Mri,
    ) -> Result<(i32, [Option<f32>; 4]), Stop> {
        let Some((_, w)) = self.class_stats(seg, norm, true)? else {
            self.note(
                &FS_1231,
                "no white matter: the cortex's statistics are not computed",
            );
            return Ok((1, [Some(0.0), Some(0.0), None, None]));
        };
        let c = self.class_stats(seg, norm, false)?.map(|(_, c)| c);
        let missing = i32::from(c.is_none());
        let (mean, std) = c.map_or((0.0, 0.0), |c| (c.mean, c.std));
        Ok((missing, [Some(w.mean), Some(w.std), Some(mean), Some(std)]))
    }
}
