// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! Labels grown into their neighbours, and an atlas or a proton density image matched to an atlas
//! (`utils/gca.cpp` of FreeSurfer 8.2.0; queue item 3.6-10, track A's relay 80, for
//! `mri_ca_label`): `GCAcomputeLabelStats` (8982-9023), `GCAexpandVentricle` (7376-7564,
//! `-expand`), `GCAexpandCortex` (7566-7777) and `GCAexpandLabelIntoWM` (7779-7914, `-e`),
//! `GCAnormalizePD` (13255-13302, `-normpd`), `GCArenormalizeFromAtlas` (12790-12826, `-tl`).
//!
//! The labels are changed voxel by voxel in FreeSurfer's order (z, y, x), on one thread as
//! FreeSurfer's: what a voxel becomes depends on the ones before it (the ventricle) or goes into a
//! copy (the other two).

use larmorx_core::defects::{FS_1431, FS_1432, FS_1433};
use larmorx_freesurfer_core::cstd::format_double;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::{self, ERROR_BADPARM, Fatal, NO_ERROR};
use larmorx_freesurfer_core::sse;
use larmorx_freesurfer_mri::mri::Mri;
use larmorx_freesurfer_volume::arith::{Pair, mri_scalar_mul_frame};
use larmorx_freesurfer_volume::cma::{
    Left_Cerebral_Cortex, Left_Cerebral_White_Matter, Right_Cerebral_Cortex,
    Right_Cerebral_White_Matter, Unknown, is_wm,
};

use crate::covar::covariance_determinant;
use crate::gca::{Gc1d, Gca};
use crate::gcalabel::{Extent, Ggca, Io, Labeler, Labels, VoxelMap, mah_dist_identity};
use crate::gcam::cma_label_to_name;
use crate::gcam_energy::gca_mah_dist;
use crate::samples::{gca_find_gc, get_node_prior};

/// `MAX_VENTRICLE_ITERATIONS`, `MAX_CORTICAL_ITERATIONS`: one more pass than this at most.
const MAX_VENTRICLE_ITERATIONS: i32 = 30;
const MAX_CORTICAL_ITERATIONS: i32 = 10;
/// `V_WHALF` and `V_THRESH`: the plane beside a voxel looked at, and how many of its 25 voxels make
/// a wall of ventricle.
const V_WHALF: i32 = 2;
const V_THRESH: i32 = 12;

/// C's `printf` of one number with `fmt`.
fn cf(fmt: &str, x: f64) -> String {
    format_double(fmt, x).unwrap_or_default()
}

/// `GCAcomputeLabelStats(gca, target_label, &var, means)`: the means of a label's classes over the
/// atlas, each weighted by its prior at the node times the node's training count, and the weighted
/// mean of their variances (the covariances' determinants for several inputs); zeros without one.
pub fn gca_compute_label_stats(
    io: &mut Io,
    gca: &Gca,
    target: i32,
) -> Result<(f32, Vec<f32>), Fatal> {
    let ni = gca.ninputs.max(0) as usize;
    let mut means = vec![0f32; ni.max(1)];
    let (mut var, mut total) = (0.0f64, 0.0f64);
    for x in 0..gca.node_width {
        for y in 0..gca.node_height {
            for z in 0..gca.node_depth {
                let gcan = gca.node(x, y, z);
                let nl = (gcan.nlabels.max(0) as usize)
                    .min(gcan.labels.len())
                    .min(gcan.gcs.len());
                for n in 0..nl {
                    if i32::from(gcan.labels[n]) != target {
                        continue;
                    }
                    let gc = &gcan.gcs[n];
                    let prior = get_node_prior(io.g, gca, target, x, y, z);
                    if prior == 0.0 {
                        continue;
                    }
                    let dof = f64::from(sse::mul(prior, gcan.total_training as f32));
                    for (m, &c) in means.iter_mut().zip(gc.means.iter()).take(ni) {
                        *m = sse::add64(f64::from(*m), sse::mul64(dof, f64::from(c))) as f32;
                    }
                    let det =
                        covariance_determinant(io.g, io.out, io.err, &gc.covars, gca.ninputs)?;
                    var = sse::add64(var, sse::mul64(dof, det));
                    total = sse::add64(total, dof);
                }
            }
        }
    }
    if total > 0.0 {
        for m in &mut means {
            *m = sse::div64(f64::from(*m), total) as f32;
        }
        var = sse::div64(var, total);
    }
    Ok((var as f32, means))
}

/// `MRIlabelsInPlanarNbhd(mri, x, y, z, V_WHALF, label, which)`: the voxels of `label` among the
/// 25 of the plane through `(x, y, z)` across `axis` (0: sagittal, 1: horizontal, 2: coronal;
/// clamped at the faces), up to `V_THRESH` (the callers' question).
fn wall(labs: &Labels, p: [i32; 3], label: i32, axis: usize) -> bool {
    let (a, b) = [(1, 2), (0, 2), (0, 1)][axis];
    let mut n = 0;
    for i in -V_WHALF..=V_WHALF {
        for j in -V_WHALF..=V_WHALF {
            let mut q = p;
            q[a] += i;
            q[b] += j;
            n += i32::from(labs.v[labs.ext.clamped(q[0], q[1], q[2])] == label);
            if n >= V_THRESH {
                return true;
            }
        }
    }
    false
}

impl Labeler<'_> {
    /// `GCAexpandVentricle(gca, mri_inputs, mri, mri, transform, target_label)`: a voxel beside a
    /// wall of the ventricle (12 of the 25 voxels of the plane above, below, left, right, before or
    /// behind it) whose values are more than twice nearer (squared) to the ventricle's mean over the
    /// atlas than to its own label's class at its node (10,000 without one) becomes ventricle; passes
    /// over the ventricle's box, which grows with it, until none changes, 31 at most.
    /// Prints `ventricle intensity = <means>  +- <sd>` and `<n> labels changed to <name>`.
    pub fn expand_ventricle(
        &self,
        io: &mut Io,
        labs: &mut Labels,
        target: i32,
        ggca: Ggca,
    ) -> Result<(), Fatal> {
        let gca = self.gca;
        let ni = gca.ninputs.max(0) as usize;
        let (var, means) = gca_compute_label_stats(io, gca, target)?;
        let _ = write!(io.out, "ventricle intensity = ");
        for &m in &means[..ni] {
            let _ = write!(io.out, "{} ", cf("%2.1f", f64::from(m)));
        }
        let _ = writeln!(io.out, " +- {}", cf("%2.1f", sse::sqrt64(f64::from(var))));
        let e = labs.ext;
        let dims = [e.w, e.h, e.d];
        let mut lo = dims;
        let mut hi = [-1; 3];
        for (v, _) in labs.v.iter().enumerate().filter(|&(_, &l)| l == target) {
            let p = e.xyz(v);
            for a in 0..3 {
                lo[a] = lo[a].min(p[a]);
                hi[a] = hi[a].max(p[a]);
            }
        }
        let clamp = |i: i32, a: usize| i.clamp(0, dims[a] - 1);
        for a in 0..3 {
            lo[a] = clamp(lo[a] - 1, a);
            hi[a] = clamp(hi[a] + 1, a);
        }
        let (mut total, mut i) = (0, 0);
        loop {
            let mut nchanged = 0;
            // the box's bounds are read as they grow
            let mut z = lo[2];
            while z <= hi[2] {
                let mut y = lo[1];
                while y <= hi[1] {
                    let mut x = lo[0];
                    while x <= hi[0] {
                        let p = [x, y, z];
                        x += 1;
                        let v = e.at(p[0], p[1], p[2]);
                        let label = labs.v[v];
                        if label == target {
                            continue;
                        }
                        // superior and inferior, then the sides, then anterior and posterior
                        let beside = [1usize, 0, 2].into_iter().any(|a| {
                            [-1, 1].into_iter().any(|k| {
                                let mut q = p;
                                q[a] = clamp(q[a] + k, a);
                                wall(labs, q, target, a)
                            })
                        });
                        if !beside {
                            continue;
                        }
                        let vals = self.vals.at(v);
                        let mut dist_ven = 0.0f32;
                        for (&a, &m) in vals.iter().zip(&means).take(ni) {
                            let d = sse::sub(a, m);
                            dist_ven = sse::add(dist_ven, sse::mul(d, d));
                        }
                        let dist_label = self
                            .source_class(v, label)
                            .map_or(10000.0, |gc| mah_dist_identity(gc, vals, ni));
                        let closer = sse::mul(2.0, dist_ven) < dist_label;
                        if !closer {
                            continue;
                        }
                        if ggca.at(p[0], p[1], p[2]) {
                            let _ = writeln!(
                                io.out,
                                "GCAexpandVentricle:voxel({}, {}, {}) changed from {} ({label}) to {} ({target}), because current label d = {} and new lable d = {}",
                                p[0],
                                p[1],
                                p[2],
                                cma_label_to_name(label),
                                cma_label_to_name(target),
                                cf("%2.0f", f64::from(dist_label)),
                                cf("%2.0f", f64::from(dist_ven))
                            );
                        }
                        nchanged += 1;
                        labs.set(v, target);
                        for a in 0..3 {
                            if p[a] <= lo[a] {
                                lo[a] = clamp(p[a] - 1, a);
                            }
                            if p[a] >= hi[a] {
                                hi[a] = clamp(p[a] + 1, a);
                            }
                        }
                    }
                    y += 1;
                }
                z += 1;
            }
            total += nchanged;
            i += 1;
            if i > MAX_VENTRICLE_ITERATIONS || nchanged == 0 {
                break;
            }
        }
        let _ = writeln!(
            io.out,
            "{total} labels changed to {}",
            cma_label_to_name(target)
        );
        Ok(())
    }

    /// `GCAexpandCortex(gca, mri_inputs, mri, mri, transform)`: an unknown, cortex or white matter
    /// voxel becomes the cortex or the white matter of its side (an unknown voxel's: that of the
    /// first labelled voxel around it), whichever class's mean is nearer to its values, where that
    /// class is within 1.5 (its Mahalanobis distance), nearer than 3/4 of its own label's class's
    /// distance, and possible there; a class the voxel's node has not is taken from the last face
    /// neighbour with that tissue. Passes (each from the labels of the pass before) until none
    /// changes, 11 at most. Prints the left side's means and `<n> labels changed to cortex...`.
    ///
    /// FS-1431: the voxel's own label is overwritten by a neighbour's while its neighbours are
    /// looked at, and its own class's distance is then the neighbour's label's. FS-1432: a voxel
    /// with no cortex nor white matter around it counts as the left side.
    pub fn expand_cortex(&self, io: &mut Io, labs: &mut Labels, ggca: Ggca) -> Result<(), Fatal> {
        let gca = self.gca;
        let ni = gca.ninputs.max(0) as usize;
        let reproduce = io.g.notices.reproduce();
        let (wm_var, wm_means) = gca_compute_label_stats(io, gca, Left_Cerebral_White_Matter)?;
        let (gray_var, gray_means) = gca_compute_label_stats(io, gca, Left_Cerebral_Cortex)?;
        let list = |m: &[f32]| -> String {
            m[..ni]
                .iter()
                .map(|&m| format!("{} ", cf("%2.1f", f64::from(m))))
                .collect()
        };
        let _ = writeln!(
            io.out,
            "cortex mean - gray {}+- {}, white {}+- {}",
            list(&gray_means),
            cf("%2.1f", sse::sqrt64(f64::from(gray_var))),
            list(&wm_means),
            cf("%2.1f", sse::sqrt64(f64::from(wm_var)))
        );
        let gray_label = |l: i32| l == Left_Cerebral_Cortex || l == Right_Cerebral_Cortex;
        let wm_label = |l: i32| l == Left_Cerebral_White_Matter || l == Right_Cerebral_White_Matter;
        let is_left = |l: i32| l == Left_Cerebral_Cortex || l == Left_Cerebral_White_Matter;
        let dist = |gc: &Gc1d, vals: &[f32]| -> f32 {
            sse::sqrt64(f64::from(mah_dist_identity(gc, vals, ni))) as f32
        };
        let e = labs.ext;
        let mut tmp = labs.clone();
        let (mut total, mut i) = (0, 0);
        let (mut reused, mut sideless) = (false, false);
        loop {
            let mut nchanged = 0;
            for v in 0..labs.v.len() {
                let own = labs.v[v];
                if own != Unknown && !gray_label(own) && !wm_label(own) {
                    continue;
                }
                let [x, y, z] = e.xyz(v);
                let mut label = own;
                // -1: no side found
                let mut left = i32::from(is_left(own));
                if own == Unknown {
                    left = -1;
                    'around: for zk in -1..=1 {
                        for yk in -1..=1 {
                            for xk in -1..=1 {
                                label = labs.v[e.clamped(x + xk, y + yk, z + zk)];
                                if gray_label(label) || wm_label(label) {
                                    left = i32::from(is_left(label));
                                    break 'around;
                                }
                            }
                        }
                    }
                    if left < 0 {
                        sideless |= self.source_class(v, Left_Cerebral_White_Matter).is_some()
                            || self.source_class(v, Left_Cerebral_Cortex).is_some();
                        if !reproduce {
                            continue;
                        }
                    }
                }
                let (gray_side, wm_side) = if left != 0 {
                    (Left_Cerebral_Cortex, Left_Cerebral_White_Matter)
                } else {
                    (Right_Cerebral_Cortex, Right_Cerebral_White_Matter)
                };
                let mut gc_wm = self.source_class(v, wm_side);
                let mut gc_gm = self.source_class(v, gray_side);
                let mut gray_nbr = if gc_gm.is_some() { gray_side } else { 0 };
                let mut wm_nbr = if gc_wm.is_some() { wm_side } else { 0 };
                if gc_gm.is_none() || gc_wm.is_none() {
                    for (xk, yk, zk) in FACES {
                        let u = e.clamped(x + xk, y + yk, z + zk);
                        label = labs.v[u];
                        if gray_label(label) && gc_gm.is_none() {
                            gc_gm = self.source_class(u, label);
                            gray_nbr = if gc_gm.is_some() { label } else { 0 };
                        } else if wm_label(label) && gc_wm.is_none() {
                            gc_wm = self.source_class(u, label);
                            wm_nbr = if gc_wm.is_some() { label } else { 0 };
                        }
                    }
                }
                if wm_nbr == 0 && gray_nbr == 0 {
                    continue;
                }
                let vals = self.vals.at(v);
                let mut far = |gc: Option<&Gc1d>| -> Result<bool, Fatal> {
                    Ok(match gc {
                        None => true,
                        Some(gc) => {
                            sse::sqrt64(gca_mah_dist(io.g, io.out, io.err, gc, vals, gca.ninputs)?)
                                > 1.5
                        }
                    })
                };
                let mut wdist = gc_wm.map_or(1e10, |gc| dist(gc, vals));
                let mut gdist = gc_gm.map_or(1e10, |gc| dist(gc, vals));
                if far(gc_wm)? {
                    wdist = 1e10;
                }
                if far(gc_gm)? {
                    gdist = 1e10;
                }
                let own_dist = |l: i32| {
                    let d = self.source_class(v, l).map_or(1e10, |gc| dist(gc, vals));
                    // biased towards the label it has
                    sse::mul64(f64::from(d), 0.75) as f32
                };
                let (theirs, right) = (own_dist(label), own_dist(own));
                let (to, d, white) = if wdist < gdist && gc_wm.is_some() {
                    (wm_nbr, wdist, true)
                } else if gc_gm.is_some() {
                    (gray_nbr, gdist, false)
                } else {
                    continue;
                };
                if (d < theirs) != (d < right) {
                    reused |= self.label_exists(v, to);
                }
                let ldist = if reproduce { theirs } else { right };
                if d < ldist && self.label_exists(v, to) {
                    let old = tmp.v[v];
                    if ggca.at(x, y, z) && old != to {
                        let _ = writeln!(
                            io.out,
                            "GCAexpandCortex:voxel ({x}, {y}, {z}) changed from {} ({old}) to {} ({to}), wdist={}, gdist={}, ldist={}",
                            cma_label_to_name(old),
                            cma_label_to_name(to),
                            cf("%.2f", f64::from(wdist)),
                            cf("%.2f", f64::from(gdist)),
                            cf("%.2f", f64::from(ldist))
                        );
                    }
                    if white || old != to {
                        nchanged += 1;
                    }
                    tmp.set(v, to);
                }
            }
            labs.v.copy_from_slice(&tmp.v);
            total += nchanged;
            i += 1;
            if i > MAX_CORTICAL_ITERATIONS || nchanged == 0 {
                break;
            }
        }
        if reused {
            io.g.notices.add(
                &FS_1431,
                "GCAexpandCortex: voxels compared with a neighbour's label's class in place of their own",
            );
        }
        if sideless {
            io.g.notices.add(
                &FS_1432,
                "GCAexpandCortex: unknown voxels without cortex or white matter around them, where the atlas has the left side's",
            );
        }
        let _ = writeln!(io.out, "{total} labels changed to cortex...");
        Ok(())
    }

    /// `GCAexpandLabelIntoWM(gca, mri_inputs, mri, mri, transform, mri_fixed, target_label)`: one
    /// pass: a cerebral white matter voxel that touches a voxel of the target by a face becomes the
    /// target where its node has both classes, its values are nearer to the target's mean and the
    /// target's prior at the node is 0.01 or more. A voxel counts once for each voxel of the target it
    /// touches. Prints `<n> labels changed to <name>`.
    pub fn expand_label_into_wm(
        &self,
        io: &mut Io,
        labs: &mut Labels,
        target: i32,
        ggca: Ggca,
    ) -> Result<(), Fatal> {
        let gca = self.gca;
        let ni = gca.ninputs.max(0) as usize;
        let e = labs.ext;
        let mut tmp = labs.v.clone();
        let mut nchanged = 0;
        for v in (0..labs.v.len()).filter(|&v| labs.v[v] == target) {
            let [x, y, z] = e.xyz(v);
            for (xk, yk, zk) in FACES {
                let u = e.clamped(x + xk, y + yk, z + zk);
                let nbr = labs.v[u];
                if nbr != Right_Cerebral_White_Matter && nbr != Left_Cerebral_White_Matter {
                    continue;
                }
                let (Some(wm), Some(gc)) =
                    (self.source_class(u, nbr), self.source_class(u, target))
                else {
                    continue;
                };
                let vals = self.vals.at(u);
                let closer = mah_dist_identity(wm, vals, ni) > mah_dist_identity(gc, vals, ni);
                if !closer {
                    continue;
                }
                let [xn, yn, zn] = self.node_place(u);
                let prior = f64::from(get_node_prior(io.g, gca, target, xn, yn, zn));
                if prior < 0.01 {
                    continue;
                }
                if ggca.at(x, y, z) {
                    let [xi, yi, zi] = e.xyz(u);
                    let _ = writeln!(
                        io.out,
                        "GCAexpandLabelIntoWM:voxel ({xi}, {yi}, {zi}) changed from {} ({nbr}) to {} ({target}), prior={}",
                        cma_label_to_name(nbr),
                        cma_label_to_name(target),
                        cf("%.2f", prior)
                    );
                }
                nchanged += 1;
                tmp[u] = labs.kept(target);
            }
        }
        labs.v = tmp;
        let _ = writeln!(
            io.out,
            "{nchanged} labels changed to {}",
            cma_label_to_name(target)
        );
        Ok(())
    }

    /// The node of a voxel (`GCAsourceVoxelToNode`).
    pub fn node_place(&self, v: usize) -> [i32; 3] {
        let ni = self.map.node_index(v);
        let (nh, nd) = (
            self.gca.node_height.max(1) as usize,
            self.gca.node_depth.max(1) as usize,
        );
        [
            (ni / (nh * nd)) as i32,
            (ni / nd % nh) as i32,
            (ni % nd) as i32,
        ]
    }
}

/// The voxels at most one step away (`|xk| + |yk| + |zk| <= 1`), z outermost.
const FACES: [(i32, i32, i32); 7] = [
    (0, 0, -1),
    (0, -1, 0),
    (-1, 0, 0),
    (0, 0, 0),
    (1, 0, 0),
    (0, 1, 0),
    (0, 0, 1),
];

/// `GCAnormalizePD(gca, mri_inputs, transform)` (two inputs, a two-input atlas: else
/// `ERROR_BADPARM` and its message): the second input scaled so that its mean over the voxels
/// whose prior gives some white matter label more than 0.5 and whose node has that class is the
/// mean of those classes' second means. Prints both means and the scale.
pub fn gca_normalize_pd(
    io: &mut Io,
    gca: &Gca,
    map: &VoxelMap,
    mri_inputs: &mut Mri,
) -> Result<i32, Fatal> {
    if mri_inputs.nframes != 2 || gca.ninputs != 2 {
        let m = format!(
            "GCAnormalizePD: invalid input size ({}) or gca size ({})",
            mri_inputs.nframes, gca.ninputs
        );
        log::error_printf(io.g, io.err, ERROR_BADPARM, &m);
        return Ok(ERROR_BADPARM);
    }
    let e = Extent::of(mri_inputs);
    let (mut mri_pd, mut gca_pd, mut nvals) = (0.0f64, 0.0f64, 0i32);
    for x in 0..e.w {
        for y in 0..e.h {
            for z in 0..e.d {
                let v = e.at(x, y, z);
                let Some(gcap) = map.gcap(gca, v) else {
                    continue;
                };
                let nl = (gcap.nlabels.max(0) as usize)
                    .min(gcap.labels.len())
                    .min(gcap.priors.len());
                let Some(n) =
                    (0..nl).find(|&n| is_wm(i32::from(gcap.labels[n])) && gcap.priors[n] > 0.5)
                else {
                    continue;
                };
                let ni = map.node_index(v);
                let (nh, nd) = (gca.node_height as usize, gca.node_depth as usize);
                let at = [ni / (nh * nd), ni / nd % nh, ni % nd].map(|i| i as i32);
                let Some(gc) = gca_find_gc(gca, at[0], at[1], at[2], i32::from(gcap.labels[n]))
                else {
                    continue;
                };
                let val = larmorx_freesurfer_mri::voxel::mri_get_vox_val(
                    io.g, io.err, mri_inputs, x, y, z, 1, 0,
                )?;
                nvals += 1;
                mri_pd = sse::add64(mri_pd, f64::from(val));
                gca_pd = sse::add64(gca_pd, f64::from(gc.means[1]));
            }
        }
    }
    mri_pd = sse::div64(mri_pd, f64::from(nvals));
    gca_pd = sse::div64(gca_pd, f64::from(nvals));
    let scale = sse::div64(gca_pd, mri_pd);
    let _ = writeln!(
        io.out,
        "mean PD in volume {}, mean GCA PD {} - scaling by {}",
        cf("%2.1f", mri_pd),
        cf("%2.1f", gca_pd),
        cf("%2.3f", scale)
    );
    mri_scalar_mul_frame(
        io.g,
        io.out,
        io.err,
        Pair::Same(mri_inputs),
        scale as f32,
        1,
    )?;
    Ok(NO_ERROR)
}

/// `GCArenormalizeFromAtlas(gca, gca_template)`: each class takes the means of the template's class
/// of its label at the node at the same place (`(int)(scale * node)`, `scale` the ratio of the two
/// grids' widths), where the template has one.
///
/// FS-1433: FreeSurfer goes to the grid's width along all three axes: nodes past a smaller width
/// keep their means, and past a smaller height or depth it reads outside the grid.
pub fn gca_renormalize_from_atlas(
    g: &mut Globals,
    gca: &mut Gca,
    template: &Gca,
) -> Result<(), Fatal> {
    let scale = sse::div(template.node_width as f32, gca.node_width as f32);
    let (w, h, d) = (gca.node_width, gca.node_height, gca.node_depth);
    let (mut eh, mut ed) = (h, d);
    if h != w || d != w {
        g.notices.add(
            &FS_1433,
            format!("GCArenormalizeFromAtlas on a node grid of {w} x {h} x {d}"),
        );
        if g.notices.reproduce() {
            if w > h || w > d {
                return Err(Fatal::Exit(139));
            }
            (eh, ed) = (w, w);
        }
    }
    let to = |i: i32| sse::mul(scale, i as f32) as i32;
    let ni = gca.ninputs.max(0) as usize;
    for x in 0..w {
        for y in 0..eh {
            for z in 0..ed {
                let i = ((x * h + y) * d + z) as usize;
                let node = &mut gca.nodes[i];
                let nl = (node.nlabels.max(0) as usize)
                    .min(node.labels.len())
                    .min(node.gcs.len());
                for n in 0..nl {
                    let label = i32::from(node.labels[n]);
                    let Some(gct) = gca_find_gc(template, to(x), to(y), to(z), label) else {
                        continue;
                    };
                    let k = ni.min(node.gcs[n].means.len()).min(gct.means.len());
                    node.gcs[n].means[..k].copy_from_slice(&gct.means[..k]);
                }
            }
        }
    }
    Ok(())
}
