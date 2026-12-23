// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The segmentations' vote (`MRIfuseSegmentations`, `mri_fuse_segmentations.cpp`): at each voxel
//! every time point votes for its own label with the weight `exp(-d^2 / 2 sigma^2)`, `d` the
//! difference between its intensity and the volume's; the label of the largest sum wins, the
//! smallest one among equals. A label of the corpus callosum is first put back to the white matter
//! of the segmentation without it; one that is still there after the vote takes the side of the
//! white matter around it.

use larmorx_core::defects::{FS_2094, FS_2095, FS_2096};
use larmorx_core::math::Libm;
use larmorx_freesurfer_core::cstd::{double_to_int_x86, fmt_f};
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::Fatal;
use larmorx_freesurfer_mri::mri::{MRI_INT, MRI_UCHAR, Mri};
use larmorx_freesurfer_mri::voxel::{mri_get_vox_val, mri_set_vox_val};
use larmorx_freesurfer_volume::arith::mri_clone;
use larmorx_freesurfer_volume::cma::{
    CC_Anterior, CC_Posterior, Left_Cerebral_White_Matter, MAX_CMA_LABELS,
    Right_Cerebral_White_Matter,
};
use larmorx_freesurfer_volume::frames::mri_clone_different_type;

use super::main::NAME;
use crate::program::Run;
use crate::values::Rows;

/// One time point: its segmentation, the one without the corpus callosum's labels, its intensities.
pub struct TimePoint {
    pub aseg: Mri,
    pub nocc: Mri,
    pub norm: Mri,
}

fn is_cc(label: i32) -> bool {
    (CC_Posterior..=CC_Anterior).contains(&label)
}

fn is_wm(label: i32) -> bool {
    label == Left_Cerebral_White_Matter || label == Right_Cerebral_White_Matter
}

/// Below this exponent `exp` may be 0 (its smallest positive value is at about -745.13).
const SMALL: f64 = -700.0;

/// A vote at one voxel: each time point's label and intensity difference.
struct Vote {
    labels: Vec<i32>,
    difs: Vec<f64>,
    /// The sum of each label's weights (`label_pvals`).
    sums: Vec<f64>,
}

impl Vote {
    /// The label of the largest sum (`None`: every weight is 0, and FreeSurfer leaves the voxel 0).
    fn winner(&mut self, sigma: f64, s: f64, libm: &Libm) -> Option<i32> {
        const THRESHOLD: f64 = 0.000_000_1;
        let zero = sigma.abs() < THRESHOLD;
        let first = self.labels[0];
        if !zero
            && self.labels.iter().all(|&l| l == first)
            && self.difs.iter().any(|&d| (d * d) * s > SMALL)
        {
            return Some(first);
        }
        let (mut low, mut high) = (i32::MAX, 0);
        for (&label, &dif) in self.labels.iter().zip(&self.difs) {
            low = low.min(label);
            high = high.max(label);
            let p = if zero {
                if dif.abs() < THRESHOLD { 1.0 } else { 0.0 }
            } else {
                libm.exp((dif * dif) * s)
            };
            self.sums[label as usize] += p;
        }
        let (mut best, mut p) = (None, 0.0);
        for label in low..=high {
            let sum = &mut self.sums[label as usize];
            if *sum > p {
                p = *sum;
                best = Some(label);
            }
            *sum = 0.0;
        }
        best
    }

    /// FS-2096's correction, where every weight is 0 in a `double`: the same comparison in
    /// logarithms, which the nearest intensity decides (the smallest label among equals).
    fn nearest(&self) -> Option<i32> {
        let mut best: Option<(f64, i32)> = None;
        for (&label, &dif) in self.labels.iter().zip(&self.difs) {
            let d = dif.abs();
            if best.is_none_or(|(b, l)| d < b || (d == b && label < l)) {
                best = Some((d, label));
            }
        }
        best.filter(|b| b.0.is_finite()).map(|b| b.1)
    }
}

/// `MRIfuseSegmentations(mri_in, asegs, nocc_asegs, norms, sigma)`.
pub fn fuse(
    g: &mut Globals,
    r: &mut Run,
    input: &Mri,
    points: &[TimePoint],
    sigma: f64,
) -> Result<Mri, Fatal> {
    let s = -0.5 / (sigma * sigma);
    let mut fused = mri_clone(g, r.out, r.err, input, None)?.unwrap_new();
    let _ = writeln!(
        r.out,
        "Smoothing temporal bias field with sigma = {}",
        fmt_f(sigma, 2, 1)
    );
    let libm = Libm::quiet(g.mode());
    let (w, h, d) = (input.vg.width, input.vg.height, input.vg.depth);
    let n = w.max(0) as usize;
    let mut relabelled = 0i32;
    let base = Rows::new(input, 0);
    let sources: Vec<[Rows; 3]> = points
        .iter()
        .map(|t| [&t.aseg, &t.nocc, &t.norm].map(|m| Rows::new(m, 0)))
        .collect();
    let mut value = vec![0f32; n];
    let mut rows = vec![[vec![0f32; n], vec![0f32; n], vec![0f32; n]]; points.len()];
    let mut vote = Vote {
        labels: vec![0; points.len()],
        difs: vec![0.0; points.len()],
        sums: vec![0.0; MAX_CMA_LABELS as usize],
    };
    let mut winners = vec![0i32; n];
    let mut far = 0usize;
    for z in 0..d {
        for y in 0..h {
            base.row(g, r.err, [0, y, z, 0], &mut value)?;
            for (from, to) in sources.iter().zip(&mut rows) {
                for (k, (from, to)) in from.iter().zip(to).enumerate() {
                    // (the segmentation without the corpus callosum is read at its labels only)
                    if k != 1 {
                        from.row(g, r.err, [0, y, z, 0], to)?;
                    }
                }
            }
            for x in 0..n {
                for (i, to) in rows.iter().enumerate() {
                    let mut label = double_to_int_x86(f64::from(to[0][x]));
                    if is_cc(label) {
                        let nocc = &points[i].nocc;
                        let at = x as i32;
                        let v = mri_get_vox_val(g, r.err, nocc, at, y, z, 0, 0)?;
                        let v = double_to_int_x86(f64::from(v));
                        if is_wm(v) {
                            label = v;
                            relabelled += 1;
                        }
                    }
                    if !(0..MAX_CMA_LABELS).contains(&label) {
                        g.notices.add(
                            &FS_2094,
                            format!("{NAME}: label {label} at voxel {x} {y} {z}: FreeSurfer's table ends at {}, and it writes past it", MAX_CMA_LABELS - 1),
                        );
                        let _ = writeln!(
                            r.err,
                            "{NAME}: label {label} at voxel {x} {y} {z} is outside the labels this program knows (0 to {})",
                            MAX_CMA_LABELS - 1
                        );
                        return Err(Fatal::Exit(1));
                    }
                    vote.labels[i] = label;
                    vote.difs[i] = f64::from(to[2][x]) - f64::from(value[x]);
                }
                let mut won = vote.winner(sigma, s, &libm);
                if won.is_none() && sigma.abs() >= 0.000_000_1 {
                    let nearest = vote.nearest().filter(|&l| l != 0);
                    if nearest.is_some() {
                        far += 1;
                        if g.notices.fix() {
                            won = nearest;
                        }
                    }
                }
                winners[x] = won.unwrap_or(0);
            }
            if fused.mtype == MRI_UCHAR && winners.iter().any(|&l| l > 255) {
                g.notices.add(
                    &FS_2095,
                    if g.notices.reproduce() {
                        format!("{NAME}: labels above 255 become 255 in an output of bytes (the input volume's type), as in FreeSurfer")
                    } else {
                        format!("{NAME}: labels above 255: the output is written as integers (FreeSurfer writes the input volume's type, bytes, where they become 255)")
                    },
                );
                if g.notices.fix() {
                    fused = widened(g, r, input, &fused)?;
                }
            }
            for (x, &l) in winners.iter().enumerate() {
                if l != 0 {
                    #[allow(clippy::cast_precision_loss)]
                    mri_set_vox_val(g, r.err, &mut fused, x as i32, y, z, 0, l as f32, 0)?;
                }
            }
        }
    }
    if far > 0 {
        g.notices.add(
            &FS_2096,
            if g.notices.reproduce() {
                format!("{NAME}: {far} voxels are left without a label, their intensities too far from the volume's for a weight above 0, as in FreeSurfer")
            } else {
                format!("{NAME}: {far} voxels whose intensities are far from the volume's take the nearest time point's label (FreeSurfer's weights are all 0 there and it leaves them without a label)")
            },
        );
    }
    relabelled += callosum_to_white(g, r, &mut fused)?;
    let _ = writeln!(r.out, "Relabeled {relabelled} CC labels");
    Ok(fused)
}

/// The volume so far as integers (FS-2095's correction).
fn widened(g: &mut Globals, r: &mut Run, input: &Mri, from: &Mri) -> Result<Mri, Fatal> {
    let mut to = mri_clone_different_type(g, r.out, r.err, input, MRI_INT)?;
    let rows = Rows::new(from, 0);
    let mut row = vec![0f32; from.vg.width.max(0) as usize];
    for z in 0..from.vg.depth {
        for y in 0..from.vg.height {
            rows.row(g, r.err, [0, y, z, 0], &mut row)?;
            for (x, &v) in row.iter().enumerate().filter(|(_, v)| **v != 0.0) {
                mri_set_vox_val(g, r.err, &mut to, x as i32, y, z, 0, v, 0)?;
            }
        }
    }
    Ok(to)
}

/// Every label of the corpus callosum left in the volume given the side of the white matter around
/// it (3 x 3 x 3 voxels, the volume's edges repeated; the right side when neither has more), column
/// by column, each change seen by the next; how many changed. One without white matter around it
/// stays, with two lines that say so.
fn callosum_to_white(g: &mut Globals, r: &mut Run, fused: &mut Mri) -> Result<i32, Fatal> {
    let (w, h, d) = (fused.vg.width, fused.vg.height, fused.vg.depth);
    let mut found = Vec::new();
    {
        let rows = Rows::new(fused, 0);
        let mut row = vec![0f32; w.max(0) as usize];
        for z in 0..d {
            for y in 0..h {
                rows.row(g, r.err, [0, y, z, 0], &mut row)?;
                for (x, &v) in (0i32..).zip(&row) {
                    let label = double_to_int_x86(f64::from(v));
                    if is_cc(label) {
                        found.push((x, y, z, label));
                    }
                }
            }
        }
    }
    found.sort_unstable();
    let mut changed = 0;
    for (x, y, z, label) in found {
        let (mut left, mut right) = (0, 0);
        for dz in -1..=1 {
            for dy in -1..=1 {
                for dx in -1..=1 {
                    if (dx, dy, dz) == (0, 0, 0) {
                        continue;
                    }
                    let near = |k: i32, n: i32| k.clamp(0, n - 1);
                    let v = mri_get_vox_val(
                        g,
                        r.err,
                        fused,
                        near(x + dx, w),
                        near(y + dy, h),
                        near(z + dz, d),
                        0,
                        0,
                    )?;
                    match double_to_int_x86(f64::from(v)) {
                        Left_Cerebral_White_Matter => left += 1,
                        Right_Cerebral_White_Matter => right += 1,
                        _ => {}
                    }
                }
            }
        }
        let side = if left > right {
            Left_Cerebral_White_Matter
        } else if right > 0 {
            Right_Cerebral_White_Matter
        } else {
            let _ = write!(
                r.out,
                "ERROR: could not determine a label for relabeling\nCC label ({label}) at xyz {x} {y} {z}\n"
            );
            continue;
        };
        #[allow(clippy::cast_precision_loss)]
        mri_set_vox_val(g, r.err, fused, x, y, z, 0, side as f32, 0)?;
        changed += 1;
    }
    Ok(changed)
}
