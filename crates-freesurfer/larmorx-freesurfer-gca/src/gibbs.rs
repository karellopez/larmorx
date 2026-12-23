// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The labels made consistent with their neighbours: `GCAreclassifyUsingGibbsPriors`
//! (`utils/gca.cpp` 6170-6571 of FreeSurfer 8.2.0; queue items 3.6-09, track A's relay 79, for
//! `mri_ca_label`) and what it calls: `GCAlabelProbabilities` (3318-3388), `GCAgibbsImageLogPosterior`
//! (6573-6604), `MRIorderIndices` and `MRIcomputeVoxelPermutation` as linear indices.
//!
//! The voxels are visited one after the other (each decision reads the labels the ones before it
//! left), so that loop stays on one thread, as FreeSurfer's; the probabilities and the image's
//! posterior run on the run's threads, the posterior's terms summed in FreeSurfer's order (x, then
//! y, then z).
//!
//! `restart` (`GCA_RESTART`: only the voxels around fixed ones) and the update function are given
//! by no program of the port, and the block that relabels impossible segments is switched off in
//! FreeSurfer's source (`if (0)`): not here.

use std::path::Path;

use larmorx_freesurfer_core::cstd::fmt_f;
use larmorx_freesurfer_core::log::Fatal;
use larmorx_freesurfer_core::random::random_number;
use larmorx_freesurfer_core::run::Environment;
use larmorx_freesurfer_core::sse;
use larmorx_freesurfer_core::team;
use larmorx_freesurfer_io::mriio::mri_write;
use larmorx_freesurfer_mri::mri::{
    MGZ_INTENT_UNKNOWN, MRI_FLOAT, MRI_UCHAR, Mri, mri_alloc, mri_copy_header,
};
use larmorx_freesurfer_mri::voxel::mri_set_vox_val;
use larmorx_freesurfer_volume::cma::MAX_CMA_LABEL;
use larmorx_freesurfer_volume::order::mri_order_indices;

use crate::flat::Flat;
use crate::gca::{GIBBS_NEIGHBORS, get_prior};
use crate::gcalabel::{
    BIG_AND_NEGATIVE, Extent, Io, Labeler, Labels, NBR_OFFSETS, Nearest, NearestIndex,
};
use crate::gcam::cma_label_to_name;

/// `MIN_CHANGED`: a pass that changes this many voxels or fewer ends the passes.
const MIN_CHANGED: i32 = 5000;

/// Where the volumes of a run go: the environment and the folder relative names start in.
#[derive(Clone, Copy)]
pub struct Place<'a> {
    pub env: &'a Environment,
    pub dir: Option<&'a Path>,
}

/// The library's globals that write snapshots: `gca_write_iterations` and `gca_write_fname`
/// (`mri_ca_label -W`), `G_write_probs` (`-write_probs`).
#[derive(Clone, Debug, Default)]
pub struct Snapshots {
    pub write_iterations: i32,
    pub write_fname: Option<String>,
    pub write_probs: Option<String>,
}

impl Snapshots {
    /// `gca_write_fname` as `%s` prints it.
    pub fn name(&self) -> &str {
        self.write_fname.as_deref().unwrap_or("(null)")
    }
}

/// `printf("writing snapshot to %s\n", fname); MRIwrite(mri_labels, fname)`, the labels stored
/// into their volume first.
pub fn write_snapshot(
    io: &mut Io,
    place: Place,
    labs: &Labels,
    mri: &mut Mri,
    fname: &str,
) -> Result<(), Fatal> {
    let _ = writeln!(io.out, "writing snapshot to {fname}");
    labs.store(io, mri)?;
    mri_write(
        io.g,
        io.out,
        io.err,
        place.env,
        place.dir,
        mri,
        fname,
        None,
        MGZ_INTENT_UNKNOWN,
    )?;
    Ok(())
}

/// The largest (or smallest) of each voxel and its 3 x 3 x 3 neighbourhood, clamped at the faces,
/// of a volume of 0s and 1s: `MRIdilate` and `MRIerode` of such a volume (each axis in turn: the
/// largest of a box is the largest of its rows' largest).
fn box3(v: &mut Vec<u8>, ext: Extent, or: bool) {
    let (w, h, d) = (ext.w as usize, ext.h as usize, ext.d as usize);
    if v.is_empty() {
        return;
    }
    let op = |a: u8, b: u8| if or { a | b } else { a & b };
    let mut t = vec![0u8; v.len()];
    for (src, dst) in v.chunks_exact(w).zip(t.chunks_exact_mut(w)) {
        dst.copy_from_slice(src);
        for x in 1..w {
            dst[x] = op(dst[x], src[x - 1]);
            dst[x - 1] = op(dst[x - 1], src[x]);
        }
    }
    let rows = |step: usize, n: usize, of: &dyn Fn(usize) -> usize, a: &[u8], b: &mut [u8]| {
        for i in 0..h * d {
            let k = of(i);
            let o = i * w;
            let (row, src) = (&mut b[o..o + w], &a[o..o + w]);
            row.copy_from_slice(src);
            if k > 0 {
                for (r, &p) in row.iter_mut().zip(&a[o - step..o - step + w]) {
                    *r = op(*r, p);
                }
            }
            if k + 1 < n {
                for (r, &p) in row.iter_mut().zip(&a[o + step..o + step + w]) {
                    *r = op(*r, p);
                }
            }
        }
    };
    rows(w, h, &|i| i % h, &t, v);
    rows(w * h, d, &|i| i / h, v, &mut t);
    std::mem::swap(v, &mut t);
}

/// `MRIdilate(mri, mri)` of a volume of 0s and 1s.
pub fn dilate_marks(v: &mut Vec<u8>, ext: Extent) {
    box3(v, ext, true);
}

/// `MRIerode(mri, mri)` of a volume of 0s and 1s.
pub fn erode_marks(v: &mut Vec<u8>, ext: Extent) {
    box3(v, ext, false);
}

/// `MRIcomputeVoxelPermutation(mri, ..)` as linear indices (x fastest, then y, then z: the order
/// it starts from): each voxel in turn swapped with the one of index `(int)randomNumber(0, n -
/// 0.0001)`.
pub fn voxel_permutation(
    io: &mut Io,
    env: &Environment,
    ext: Extent,
    p: &mut Vec<u32>,
) -> Result<(), Fatal> {
    let n = ext.n();
    p.clear();
    p.extend(0..n as u32);
    let hi = n as i32 as f64 - 0.0001;
    // the partners of a run of voxels drawn first, then their entries read (so that the memory's
    // answers overlap), then the swaps, one after the other
    const RUN: usize = 512;
    let mut ks = [0u32; RUN];
    for i0 in (0..n).step_by(RUN) {
        let m = RUN.min(n - i0);
        for k in ks[..m].iter_mut() {
            let r = random_number(io.g, env, io.out, io.err, 0.0, hi)?;
            *k = usize::try_from(r as i32)
                .ok()
                .filter(|&k| k < n)
                .map_or(u32::MAX, |k| k as u32);
        }
        let seen = ks[..m]
            .iter()
            .fold(0u32, |s, &k| s ^ p.get(k as usize).copied().unwrap_or(0));
        std::hint::black_box(seen);
        for (j, &k) in ks[..m].iter().enumerate() {
            if k != u32::MAX {
                p.swap(k as usize, i0 + j);
            }
        }
    }
    Ok(())
}

/// A set of voxels, one bit each.
pub struct Marks(Vec<u64>);

impl Marks {
    pub fn new(n: usize) -> Marks {
        Marks(vec![0; n.div_ceil(64)])
    }

    /// The voxels `f` takes, looked at on `threads` threads.
    pub fn of(threads: usize, n: usize, f: impl Fn(usize) -> bool + Sync) -> Marks {
        let mut m = Marks::new(n);
        let per = m.0.len().div_ceil(threads.max(1) * 4).max(1);
        let parts: Vec<(usize, &mut [u64])> = m.0.chunks_mut(per).enumerate().collect();
        team::run(threads, parts, |(k, part)| {
            for (j, w) in part.iter_mut().enumerate() {
                let o = (k * per + j) * 64;
                for b in 0..64.min(n - o) {
                    *w |= u64::from(f(o + b)) << b;
                }
            }
        });
        m
    }

    #[inline(always)]
    pub fn has(&self, v: usize) -> bool {
        self.0[v / 64] >> (v % 64) & 1 != 0
    }

    #[inline(always)]
    pub fn set(&mut self, v: usize) {
        self.0[v / 64] |= 1 << (v % 64);
    }
}

/// `MRIorderIndices(mri, ..)` of the byte volume `v` as linear indices: the voxels (x outermost,
/// then y, then z) by value, equal ones in that order.
pub fn order_by_value(io: &mut Io, v: &[u8], ext: Extent, p: &mut Vec<u32>) -> Result<(), Fatal> {
    let n = ext.n();
    p.clear();
    p.resize(n, 0);
    if ext.w > 256 || ext.h > 256 || ext.d > 256 {
        // coordinates past a byte (FS-474): the library's function
        let mut m = mri_alloc(io.g, io.out, io.err, ext.w, ext.h, ext.d, MRI_UCHAR)?;
        for z in 0..ext.d {
            for y in 0..ext.h {
                for x in 0..ext.w {
                    let b = f32::from(v[ext.at(x, y, z)]);
                    mri_set_vox_val(io.g, io.err, &mut m, x, y, z, 0, b, 0)?;
                }
            }
        }
        let (mut xs, mut ys, mut zs) = (vec![0i16; n], vec![0i16; n], vec![0i16; n]);
        mri_order_indices(io.g, io.err, &m, &mut xs, &mut ys, &mut zs)?;
        for (k, p) in p.iter_mut().enumerate() {
            *p = ext.at(i32::from(xs[k]), i32::from(ys[k]), i32::from(zs[k])) as u32;
        }
        return Ok(());
    }
    let mut start = [0usize; 257];
    for &b in v {
        start[usize::from(b) + 1] += 1;
    }
    for i in 0..256 {
        start[i + 1] += start[i];
    }
    for x in 0..ext.w {
        for y in 0..ext.h {
            for z in 0..ext.d {
                let i = ext.at(x, y, z);
                let s = &mut start[usize::from(v[i])];
                p[*s] = i as u32;
                *s += 1;
            }
        }
    }
    Ok(())
}

impl<'a> Labeler<'a> {
    /// Whether no voxel's posterior can print, whatever labels `labs` takes from the atlas: every
    /// class's log density term, mean and covariance finite, the covariance (one input) above 0,
    /// the neighbours' priors and the priors finite and not negative, every node with a voxel
    /// trained, the inputs finite, no label above `MAX_CMA_LABEL`. (With several inputs the
    /// covariances' inverses may print: `false`.)
    pub fn quiet(&self, labs: &Labels) -> bool {
        let ok = |p: &f32| p.is_finite() && *p >= 0.0;
        self.gca.ninputs == 1
            && self.gca.nodes.iter().all(|n| {
                n.gcs.iter().all(|gc| {
                    gc.means[0].is_finite()
                        && gc.covars[0].is_finite()
                        && gc.covars[0] > 0.0
                        && gc
                            .nbrs
                            .as_ref()
                            .is_none_or(|b| b.label_priors.iter().all(ok))
                })
            })
            && (0..labs.v.len()).all(|v| {
                self.map.gcap(self.gca, v).is_none_or(|p| p.nlabels <= 0)
                    || self
                        .gca
                        .nodes
                        .get(self.map.node_index(v))
                        .is_some_and(|n| n.total_training > 0)
            })
            && self.gca.priors.iter().all(|p| p.priors.iter().all(ok))
            && self.vals.finite()
            && labs.v.iter().all(|&l| l <= MAX_CMA_LABEL)
    }

    /// A bound on the magnitude of every voxel's posterior (with a coefficient of 1) for labels as
    /// [`Self::quiet`] wants them; `None` when it does not hold: `10 * BIG_AND_NEGATIVE`, or the
    /// largest log density term, squared distance, six neighbours' logs and prior's log together.
    pub fn largest_posterior(&self, labs: &Labels) -> Option<f64> {
        if !self.quiet(labs) {
            return None;
        }
        let (mut mean, mut var, mut det) = (0.0f64, f64::INFINITY, 0.0f64);
        for (gc, l) in self
            .gca
            .nodes
            .iter()
            .flat_map(|n| n.gcs.iter())
            .zip(&self.neg_log_sqrt_det)
        {
            mean = mean.max(f64::from(gc.means[0]).abs());
            var = var.min(f64::from(gc.covars[0]));
            det = det.max(l.abs());
        }
        let d = self.vals.largest() + mean;
        // a prior is at least 1e-15 (DZERO) or 0.1 over a count below 2^31, a neighbour's at
        // least FLT_EPSILON or the same: their logs are between -40 and a float's largest, 89
        let p = det + 0.5 * d * d / var + 7.0 * 100.0;
        p.is_finite()
            .then(|| (2.0 * p).max(-10.0 * BIG_AND_NEGATIVE))
    }

    /// `GCAgibbsImageLogPosterior(gca, mri_labels, mri_inputs, transform, prior_factor)`: the
    /// voxels' log posteriors added up, x outermost, then y, then z.
    pub fn image_log_posterior(
        &self,
        io: &mut Io,
        labs: &Labels,
        prior_factor: f64,
    ) -> Result<f64, Fatal> {
        let e = labs.ext;
        let plane = e.h as usize * e.d as usize;
        let nt = io.g.threads.max(1);
        let mut total = 0.0f64;
        let mut buf = vec![0.0f64; plane * nt.min(e.w.max(1) as usize) * 4];
        let block = (buf.len() / plane.max(1)).max(1);
        for x0 in (0..e.w as usize).step_by(block) {
            let n = block.min(e.w as usize - x0);
            self.slabs(io, plane, &mut buf[..n * plane], |s, io, first, part| {
                let mut near = Nearest::default();
                for (k, dst) in part.iter_mut().enumerate() {
                    let (x, r) = (x0 + first + k / plane, k % plane);
                    let (y, z) = (r / e.d as usize, r % e.d as usize);
                    let v = e.at(x as i32, y as i32, z as i32);
                    let p = s.voxel_log_posterior(io, &mut near, labs, v, prior_factor)?;
                    if !p.is_finite() {
                        larmorx_freesurfer_core::diag::check_finite(
                            io.g,
                            io.err,
                            "gcaGibbsImageLogposterior",
                            p,
                        );
                    }
                    *dst = p;
                }
                Ok(())
            })?;
            for &p in &buf[..n * plane] {
                total = sse::add64(total, p);
            }
        }
        Ok(total)
    }

    /// `GCAlabelProbabilities(mri_inputs, gca, NULL, transform)`: for each voxel the largest
    /// posterior density of its node's classes (the density times the class's prior at the voxel)
    /// over their sum, times 255, as a byte; 255 is never exceeded, and 0 where the voxel has no
    /// prior, its prior no labels, or the sum is 0.
    pub fn label_probabilities(&self, io: &mut Io) -> Result<Vec<u8>, Fatal> {
        let e = self.ext();
        let mut dst = vec![0u8; e.n()];
        let plane = e.w as usize * e.h as usize;
        self.slabs(io, plane, &mut dst, |s, io, z0, part| {
            for (k, dst) in part.iter_mut().enumerate() {
                let v = z0 * plane + k;
                let Some(gcap) = s.map.gcap(s.gca, v) else {
                    continue;
                };
                if gcap.nlabels <= 0 {
                    continue;
                }
                let ni = s.map.node_index(v);
                let Some(node) = s.gca.nodes.get(ni) else {
                    continue;
                };
                let vals = s.vals.at(v);
                let mut max_p = 2.0 * GIBBS_NEIGHBORS as f64 * BIG_AND_NEGATIVE;
                let mut total = 0.0f64;
                let nl = (node.nlabels.max(0) as usize)
                    .min(node.labels.len())
                    .min(node.gcs.len());
                for n in 0..nl {
                    let d = s.class_density(io, ni, n, vals)?;
                    let p = sse::mul64(d, f64::from(get_prior(gcap, i32::from(node.labels[n]))));
                    if p > max_p {
                        max_p = p;
                    }
                    total = sse::add64(total, p);
                }
                let mut p = sse::div64(sse::mul64(255.0, max_p), total);
                if p > 255.0 {
                    p = 255.0;
                }
                // `(BUFTYPE)max_p`: the low byte of the 32-bit conversion (0 for a NaN or an infinity)
                *dst = if p > -2147483649.0 && p < 2147483648.0 {
                    p as i32 as u8
                } else {
                    0
                };
            }
            Ok(())
        })?;
        Ok(dst)
    }

    /// One pass of [`Self::reclassify_using_gibbs_priors`] with FreeSurfer's own steps; the voxels
    /// changed. `probs`: the volume `-write_probs` keeps each visited voxel's posterior in.
    #[allow(clippy::too_many_arguments)]
    fn pass(
        &self,
        io: &mut Io,
        near: &mut Nearest<'a>,
        labs: &mut Labels,
        order: &[u32],
        changed: &mut [u8],
        fixed: Option<&[bool]>,
        prior_factor: f64,
        mut probs: Option<&mut Mri>,
    ) -> Result<i32, Fatal> {
        let mut nchanged = 0i32;
        let debug = self.debug_voxel();
        let ggca = self.map.ggca.label;
        let asked = |a: i32, b: i32| ggca < 0 || a == ggca || b == ggca;
        for &v in order {
            let v = v as usize;
            if fixed.is_some_and(|f| f[v]) || changed[v] == 0 {
                continue;
            }
            let Some(gcap) = self.map.gcap(self.gca, v) else {
                continue;
            };
            if gcap.nlabels == 1 {
                continue;
            }
            let old_label = labs.v[v];
            let mut label = old_label;
            let mut max_posterior = self.voxel_log_posterior(io, near, labs, v, prior_factor)?;
            let nl = (gcap.nlabels.max(0) as usize).min(gcap.labels.len());
            for &l in &gcap.labels[..nl] {
                let l = i32::from(l);
                if l == old_label {
                    continue;
                }
                labs.set(v, l);
                let p = self.voxel_log_posterior(io, near, labs, v, prior_factor)?;
                if p > max_posterior {
                    if debug == Some(v) && asked(label, old_label) {
                        let [x, y, z] = labs.ext.xyz(v);
                        let _ = writeln!(
                            io.out,
                            "NbhdGibbsLogLikelihood at ({x}, {y}, {z}): old = {old_label} (ll={}) new = {l} (ll={})",
                            fmt_f(max_posterior, 0, 2),
                            fmt_f(p, 0, 2)
                        );
                    }
                    max_posterior = p;
                    label = l;
                }
            }
            if debug == Some(v) && asked(label, old_label) {
                let [x, y, z] = labs.ext.xyz(v);
                let _ = writeln!(
                    io.out,
                    "({x}, {y}, {z}): old label {} ({old_label}), new label {} ({label}) (log(p)={})",
                    cma_label_to_name(old_label),
                    cma_label_to_name(label),
                    fmt_f(max_posterior, 2, 3)
                );
                self.dump_voxel(io, v, false)?;
            }
            if label != old_label {
                nchanged += 1;
                changed[v] = 1;
            } else {
                changed[v] = 0;
            }
            labs.set(v, label);
            if let Some(m) = probs.as_deref_mut() {
                let [x, y, z] = labs.ext.xyz(v);
                let p = -max_posterior as f32;
                mri_set_vox_val(io.g, io.err, m, x, y, z, 0, p, 0)?;
            }
        }
        Ok(nchanged)
    }

    /// The label of voxel `v` with the largest posterior of its prior's (its own first, then a
    /// larger one), as [`Self::pass`] finds it.
    #[inline(always)]
    fn best_label(
        &self,
        flat: &Flat,
        near: &mut NearestIndex,
        labs: &Labels,
        v: usize,
        prior_factor: f64,
    ) -> i32 {
        let nbrs = self.neighbours(&labs.v, v);
        let own = labs.v[v];
        let mut label = own;
        let mut max_p = self.quick_posterior(flat, near, v, own, &nbrs, prior_factor);
        for &l in flat.labels_at(self.map.prior_index(v)) {
            let l = i32::from(l);
            if l == own {
                continue;
            }
            let p = self.quick_posterior(flat, near, v, labs.kept(l), &nbrs, prior_factor);
            if p > max_p {
                max_p = p;
                label = l;
            }
        }
        labs.kept(label)
    }

    /// [`Self::pass`] on [`Self::quick_posterior`]. A voxel at a face is its own neighbour there
    /// (FreeSurfer's index tables): those take [`Self::face_label`]. Every voxel to visit is first
    /// looked at with the labels at the pass's start, in memory order, on the run's threads; then
    /// they are taken in FreeSurfer's order: a voxel with a neighbour that changed before its turn is
    /// looked at again, so each decision reads the labels FreeSurfer's reads.
    #[allow(clippy::too_many_arguments)]
    fn quick_pass(
        &self,
        threads: usize,
        flat: &Flat,
        nears: &mut [NearestIndex],
        labs: &mut Labels,
        order: &[u32],
        changed: &mut [u8],
        fixed: Option<&[bool]>,
        prior_factor: f64,
    ) -> i32 {
        let e = labs.ext;
        let decide = |near: &mut NearestIndex, labs: &Labels, v: usize| {
            if e.at_face(v) {
                self.face_label(flat, near, labs, v, prior_factor)
            } else {
                self.best_label(flat, near, labs, v, prior_factor)
            }
        };
        // the voxels to visit, what each would become (its own label where it would keep it)
        let mut ahead = vec![0i32; e.n()];
        let visit = {
            let changed = &*changed;
            Marks::of(threads, e.n(), |v| {
                changed[v] != 0
                    && !fixed.is_some_and(|f| f[v])
                    && self.map.gcap(self.gca, v).is_some_and(|p| p.nlabels != 1)
            })
        };
        {
            let (labs, visit) = (&*labs, &visit);
            let per = e.n().div_ceil(threads * 8).max(1);
            let nt = nears.len().max(1);
            // the parts dealt out in turn: the head is not spread evenly over the volume
            let mut hands: Vec<Vec<(usize, &mut [i32])>> = (0..nt).map(|_| Vec::new()).collect();
            for (k, part) in ahead.chunks_mut(per).enumerate() {
                hands[k % nt].push((k * per, part));
            }
            let jobs: Vec<_> = hands.into_iter().zip(nears.iter_mut()).collect();
            team::run(threads, jobs, |(parts, near)| {
                for (o, part) in parts {
                    for (j, a) in part.iter_mut().enumerate() {
                        let v = o + j;
                        *a = if visit.has(v) {
                            decide(near, labs, v)
                        } else {
                            labs.v[v]
                        };
                    }
                }
            });
        }
        // the voxels whose turn needs a look: those that would change, and (added as labels change)
        // the neighbours of a changed one
        let mut look = {
            let (labs, ahead) = (&*labs, &ahead);
            Marks::of(threads, e.n(), |v| ahead[v] != labs.v[v])
        };
        let mut again = Marks::new(e.n());
        for (v, c) in changed.iter_mut().enumerate() {
            if visit.has(v) {
                *c = 0;
            }
        }
        let mut nchanged = 0i32;
        for &v in order {
            let v = v as usize;
            if !look.has(v) || !visit.has(v) {
                continue;
            }
            let label = if again.has(v) {
                decide(&mut nears[0], labs, v)
            } else {
                ahead[v]
            };
            if label == labs.v[v] {
                continue;
            }
            nchanged += 1;
            changed[v] = 1;
            labs.v[v] = label;
            let [x, y, z] = e.xyz(v);
            for (dx, dy, dz) in NBR_OFFSETS {
                let u = e.clamped(x + dx, y + dy, z + dz);
                look.set(u);
                again.set(u);
            }
        }
        nchanged
    }

    /// [`Self::best_label`] of a voxel at a face of the volume: its clamped neighbours are the
    /// voxel itself, whose label is the one tried.
    fn face_label(
        &self,
        flat: &Flat,
        near: &mut NearestIndex,
        labs: &Labels,
        v: usize,
        prior_factor: f64,
    ) -> i32 {
        let e = labs.ext;
        let [x, y, z] = e.xyz(v);
        let own = labs.v[v];
        let at = NBR_OFFSETS.map(|(dx, dy, dz)| e.clamped(x + dx, y + dy, z + dz));
        let with = |l: i32| at.map(|u| if u == v { l } else { labs.v[u] });
        let mut label = own;
        let mut max_p = self.quick_posterior(flat, near, v, own, &with(own), prior_factor);
        for &l in flat.labels_at(self.map.prior_index(v)) {
            let l = i32::from(l);
            if l == own {
                continue;
            }
            let k = labs.kept(l);
            let p = self.quick_posterior(flat, near, v, k, &with(k), prior_factor);
            if p > max_p {
                max_p = p;
                label = l;
            }
        }
        labs.kept(label)
    }

    /// `GCAreclassifyUsingGibbsPriors(mri_inputs, gca, mri_dst, transform, max_iter, mri_fixed, 0,
    /// NULL, prior_factor, max_prior_factor)`: passes over the voxels (the first in the order of
    /// their label probabilities, the least sure first; the others in a random order), each voxel
    /// that is not fixed and lies within one voxel of a change of the pass before given the label
    /// of its prior with the largest Gibbs log posterior; `pass <n>: <k> changed.`, with the
    /// image's mean log posterior while more than 10,000 change in the first two passes; until a
    /// pass changes 5,000 or fewer and the prior factor (doubled then) reaches its largest, or
    /// after `max_iter` passes. `mri`: the labels' volume, for the snapshots; `fixed`: the voxels
    /// that keep their labels (cleared when the passes first settle: `removing fixed flag...`).
    #[allow(clippy::too_many_arguments)]
    pub fn reclassify_using_gibbs_priors(
        &self,
        io: &mut Io,
        place: Place,
        mri_inputs: &Mri,
        mri: &mut Mri,
        labs: &mut Labels,
        max_iter: i32,
        mut fixed: Option<&mut Vec<bool>>,
        min_prior_factor: f64,
        max_prior_factor: f64,
        snap: &Snapshots,
    ) -> Result<(), Fatal> {
        let e = labs.ext;
        let nvox = f64::from(e.w.wrapping_mul(e.d).wrapping_mul(e.h));
        let mut prior_factor = min_prior_factor;
        let mut fixed_flag = fixed.is_some();
        let mut changed = vec![1u8; e.n()];
        // the posterior at the start is used by nothing; its messages are kept
        let quick = if self.quiet(labs) {
            self.map.flat()
        } else {
            self.image_log_posterior(io, labs, prior_factor)?;
            None
        };
        let mut nears = vec![NearestIndex::default(); io.g.threads.max(1)];
        let mut order: Vec<u32> = Vec::new();
        let mut near = Nearest::default();
        let mut iter = 0i32;
        loop {
            if iter == 0 {
                if snap.write_iterations != 0 {
                    let fname = format!("{}{iter:03}.mgz", snap.name());
                    write_snapshot(io, place, labs, mri, &fname)?;
                }
                let probs = self.label_probabilities(io)?;
                order_by_value(io, &probs, e, &mut order)?;
            } else {
                voxel_permutation(io, place.env, e, &mut order)?;
            }
            let mut mri_probs = match &snap.write_probs {
                Some(_) => {
                    let mut m = mri_alloc(io.g, io.out, io.err, e.w, e.h, e.d, MRI_FLOAT)?;
                    mri_copy_header(io.g, io.out, io.err, mri_inputs, Some(&mut m))?;
                    Some(m)
                }
                None => None,
            };
            let nchanged = match quick {
                Some(flat) if mri_probs.is_none() && self.debug_voxel().is_none() => self
                    .quick_pass(
                        io.g.threads.max(1),
                        flat,
                        &mut nears,
                        labs,
                        &order,
                        &mut changed,
                        fixed.as_deref().map(|f| f.as_slice()),
                        prior_factor,
                    ),
                _ => self.pass(
                    io,
                    &mut near,
                    labs,
                    &order,
                    &mut changed,
                    fixed.as_deref().map(|f| f.as_slice()),
                    prior_factor,
                    mri_probs.as_mut(),
                )?,
            };
            if let (Some(mut m), Some(name)) = (mri_probs, &snap.write_probs) {
                let fname = format!("{name}{iter:03}.mgz");
                let _ = writeln!(io.out, "writing probabilities to {fname}");
                mri_write(
                    io.g,
                    io.out,
                    io.err,
                    place.env,
                    place.dir,
                    &mut m,
                    &fname,
                    None,
                    MGZ_INTENT_UNKNOWN,
                )?;
            }
            if nchanged > 10000 && iter < 2 {
                let ll = sse::div64(self.image_log_posterior(io, labs, prior_factor)?, nvox);
                let _ = writeln!(
                    io.out,
                    "pass {}: {nchanged} changed. image ll: {}, PF={}",
                    iter + 1,
                    fmt_f(ll, 2, 3),
                    fmt_f(prior_factor, 2, 3)
                );
            } else {
                let _ = writeln!(io.out, "pass {}: {nchanged} changed.", iter + 1);
            }
            dilate_marks(&mut changed, e);
            if nchanged <= MIN_CHANGED {
                // the whole volume examined next time
                changed.fill(1);
                if fixed_flag {
                    let _ = writeln!(io.out, "removing fixed flag...");
                    if let Some(f) = fixed.as_mut() {
                        f.fill(false);
                    }
                    fixed_flag = false;
                } else {
                    prior_factor *= 2.0;
                    if prior_factor < max_prior_factor {
                        let _ = writeln!(
                            io.out,
                            "setting PRIOR_FACTOR to {}",
                            fmt_f(prior_factor, 2, 4)
                        );
                    }
                }
                if snap.write_iterations > 0 {
                    let fname = format!("{}_iter{}.mgz", snap.name(), iter + 1);
                    write_snapshot(io, place, labs, mri, &fname)?;
                }
            }
            if snap.write_iterations > 0 && iter % snap.write_iterations == 0 {
                let fname = format!("{}{:03}.mgz", snap.name(), iter + 1);
                write_snapshot(io, place, labs, mri, &fname)?;
            }
            let more = nchanged > MIN_CHANGED || prior_factor < max_prior_factor;
            if !more {
                break;
            }
            let again = iter < max_iter;
            iter += 1;
            if !again {
                break;
            }
        }
        labs.store(io, mri)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn slow(v: &[u8], e: Extent, or: bool) -> Vec<u8> {
        let mut out = vec![0; v.len()];
        for z in 0..e.d {
            for y in 0..e.h {
                for x in 0..e.w {
                    let mut m = v[e.at(x, y, z)];
                    for dz in -1..=1 {
                        for dy in -1..=1 {
                            for dx in -1..=1 {
                                let b = v[e.clamped(x + dx, y + dy, z + dz)];
                                m = if or { m.max(b) } else { m.min(b) };
                            }
                        }
                    }
                    out[e.at(x, y, z)] = m;
                }
            }
        }
        out
    }

    #[test]
    fn marks_grow_and_shrink_as_the_neighbourhoods_largest_and_smallest() {
        let mut s = 12345u32;
        for (w, h, d) in [(7, 5, 4), (1, 6, 3), (4, 1, 1), (3, 4, 1), (5, 5, 5)] {
            let e = Extent { w, h, d };
            for every in [3, 11] {
                let v: Vec<u8> = (0..e.n())
                    .map(|_| {
                        s = s.wrapping_mul(1664525).wrapping_add(1013904223);
                        u8::from((s >> 16).is_multiple_of(every))
                    })
                    .collect();
                for or in [true, false] {
                    let mut a = v.clone();
                    box3(&mut a, e, or);
                    assert_eq!(a, slow(&v, e, or), "{w} {h} {d} {or}");
                }
            }
        }
    }
}
