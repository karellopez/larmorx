// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The labelling of a volume by an atlas (`utils/gca.cpp` of FreeSurfer 8.2.0; queue items 3.6-09
//! and 3.6-10, track A's relay 79, for `mri_ca_label`): each source voxel's prior point and node
//! through the transform ([`VoxelMap`]), the inputs' values ([`Values`]), the labels ([`Labels`]),
//! and what the program's steps ask of them ([`Labeler`]): `GCAlabel` (3142-3316), `getGCAP`,
//! `getPrior`, `GCAisPossible` (553-600), `GCAmarkImpossible` (18739-18760),
//! `GCAgetMaxPriorLabelAtVoxel` (20440-20486), `GCAlabelProbability` (8745-8777),
//! `GCAvoxelGibbsLogPosterior` (6695-6831), `GCArelabel_cortical_gray_and_white` (10016-10183).
//!
//! FreeSurfer maps a voxel through the transform at every call (`GCAsourceVoxelToPrior`,
//! `GCAsourceVoxelToNode`, `getGCAP`: the morph's three index volumes sampled each time); the map
//! depends on the transform and the atlas's grids only, so it is taken once per voxel here. A
//! voxel outside the prior grid has no prior (`getGCAP` gives `NULL`) but has a node: its prior
//! point clamped into the grid (`GCAsourceVoxelToNode`'s code is always `NO_ERROR`).
//!
//! FreeSurfer runs these loops on one thread (their OpenMP pragmas are commented out). Where the
//! voxels do not depend on each other the port runs them on the run's threads, with the answer of
//! one thread; a voxel that prints (a singular covariance of a several-input atlas, a value that
//! is not finite) sends its part of the volume back to one thread, in FreeSurfer's order.

use std::collections::HashMap;
use std::io::Write;

use larmorx_core::math::Libm;
use larmorx_freesurfer_core::diag::check_finite;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::{Fatal, NO_ERROR};
use larmorx_freesurfer_core::run::Environment;
use larmorx_freesurfer_core::sse;
use larmorx_freesurfer_core::team;
use larmorx_freesurfer_core::utils::nint;
use larmorx_freesurfer_mri::mri::{MRI_FLOAT, MRI_INT, MRI_SHORT, MRI_UCHAR, MRI_USHRT, Mri};
use larmorx_freesurfer_mri::voxel::{mri_get_vox_val, mri_set_vox_val};
use larmorx_freesurfer_volume::cma::{
    Left_Cerebral_Cortex, Left_Cerebral_White_Matter, MAX_CMA_LABEL, Right_Cerebral_Cortex,
    Right_Cerebral_White_Matter, Unknown,
};
use larmorx_freesurfer_volume::sample::sample_volume_frame;

use crate::covar::covariance_determinant;
use crate::flat::Flat;
use crate::gca::{
    GIBBS_NEIGHBORS, Gc1d, Gca, GcaNode, GcaPrior, gca_prior_to_node, gca_source_voxel_to_prior,
    gca_template_point_to_prior, get_prior,
};
use crate::gcam_energy::gca_mah_dist;
use crate::samples::{gca_find_closest_valid_gc, template_to_prior_matrix};
use crate::transform::{Transform, transform_sample_gcam};

/// `BIG_AND_NEGATIVE` (gca.cpp).
pub const BIG_AND_NEGATIVE: f64 = -10000000.0;
/// The arrays of offsets of the six neighbours (`xnbr_offset`, `ynbr_offset`, `znbr_offset`).
pub const NBR_OFFSETS: [(i32, i32, i32); GIBBS_NEIGHBORS] = [
    (1, 0, 0),
    (-1, 0, 0),
    (0, 1, 0),
    (0, -1, 0),
    (0, 0, 1),
    (0, 0, -1),
];
/// Linux's `ERANGE` (an underflow of `exp`, `log` of 0).
pub const ERANGE: i32 = 34;

/// `FZERO(f)`.
pub fn fzero(f: f64) -> bool {
    f.abs() < f64::from(f32::EPSILON)
}

/// gca.cpp's debugging globals `Ggca_x`, `Ggca_y`, `Ggca_z` and `Ggca_label` (-1: none).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ggca {
    pub x: i32,
    pub y: i32,
    pub z: i32,
    pub label: i32,
}

impl Default for Ggca {
    fn default() -> Ggca {
        Ggca {
            x: -1,
            y: -1,
            z: -1,
            label: -1,
        }
    }
}

impl Ggca {
    /// Whether `(x, y, z)` is the voxel to report on.
    pub fn at(&self, x: i32, y: i32, z: i32) -> bool {
        x == self.x && y == self.y && z == self.z
    }
}

/// The run's state and streams.
pub struct Io<'a> {
    pub g: &'a mut Globals,
    pub out: &'a mut dyn Write,
    pub err: &'a mut dyn Write,
}

impl Io<'_> {
    /// The same state and streams, for a callee.
    pub fn reborrow(&mut self) -> Io<'_> {
        Io {
            g: self.g,
            out: self.out,
            err: self.err,
        }
    }
}

/// A volume's extent and its voxels' linear index (x fastest, then y, then z).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Extent {
    pub w: i32,
    pub h: i32,
    pub d: i32,
}

impl Extent {
    pub fn of(mri: &Mri) -> Extent {
        Extent {
            w: mri.vg.width.max(0),
            h: mri.vg.height.max(0),
            d: mri.vg.depth.max(0),
        }
    }

    /// The number of voxels.
    pub fn n(&self) -> usize {
        self.w as usize * self.h as usize * self.d as usize
    }

    #[inline(always)]
    pub fn at(&self, x: i32, y: i32, z: i32) -> usize {
        x as usize + self.w as usize * (y as usize + self.h as usize * z as usize)
    }

    /// The voxel of a linear index.
    #[inline(always)]
    pub fn xyz(&self, v: usize) -> [i32; 3] {
        let (w, h) = (self.w as usize, self.h as usize);
        [(v % w) as i32, (v / w % h) as i32, (v / (w * h)) as i32]
    }

    /// Whether the voxel lies at a face of the volume.
    #[inline(always)]
    pub fn at_face(&self, v: usize) -> bool {
        let [x, y, z] = self.xyz(v);
        x == 0 || y == 0 || z == 0 || x + 1 == self.w || y + 1 == self.h || z + 1 == self.d
    }

    /// `mri->xi[x]`, `yi[y]`, `zi[z]`: the voxel clamped into the volume.
    #[inline(always)]
    pub fn clamped(&self, x: i32, y: i32, z: i32) -> usize {
        self.at(
            x.clamp(0, self.w - 1),
            y.clamp(0, self.h - 1),
            z.clamp(0, self.d - 1),
        )
    }
}

/// Each source voxel's point of the atlas's prior grid and each prior point's node.
pub struct VoxelMap {
    pub ext: Extent,
    /// The prior point (its index in `gca.priors`), clamped into the grid; `!index` where the
    /// voxel falls outside it (`GCAsourceVoxelToPrior`'s `ERROR_BADPARM`).
    prior: Vec<i32>,
    /// `GCApriorToNode` of every prior point (the index in `gca.nodes`).
    node: Vec<u32>,
    /// The atlas laid out for the posteriors' lookups (one input).
    pub(crate) flat: Option<Flat>,
    /// The voxel the steps report on (`-debug_voxel`; none by default).
    pub ggca: Ggca,
    /// `USE_PARTIAL_VOLUME_STUFF` in the environment: [`Labeler::label`] tries mixtures of labels.
    pub partial_volume: bool,
}

impl VoxelMap {
    /// The map of `mri`'s voxels through `transform` (inverted) to `gca`'s grids.
    pub fn new(
        io: &mut Io,
        env: &Environment,
        gca: &Gca,
        transform: &mut Transform,
        mri: &Mri,
    ) -> Result<VoxelMap, Fatal> {
        let ext = Extent::of(mri);
        let ggca = Ggca::default();
        let partial_volume = env.get("USE_PARTIAL_VOLUME_STUFF").is_some();
        let tal = template_to_prior_matrix(gca);
        let (ph, pd) = (gca.prior_height, gca.prior_depth);
        let mut node = Vec::with_capacity(gca.priors.len());
        for x in 0..gca.prior_width {
            for y in 0..ph {
                for z in 0..pd {
                    let n = gca_prior_to_node(io.g, gca, [x, y, z]);
                    let i = (i64::from(n[0]) * i64::from(gca.node_height) + i64::from(n[1]))
                        * i64::from(gca.node_depth)
                        + i64::from(n[2]);
                    node.push(u32::try_from(i).unwrap_or(u32::MAX));
                }
            }
        }
        let flat = Flat::new(gca, &Libm::quiet(io.g.mode()));
        let plane = ext.w as usize * ext.h as usize;
        let mut prior = vec![0i32; ext.n()];
        if plane == 0 {
            return Ok(VoxelMap {
                ext,
                prior,
                node,
                flat,
                ggca,
                partial_volume,
            });
        }
        if !transform.is_morph() {
            for (z, part) in prior.chunks_mut(plane).enumerate() {
                let mut k = 0;
                for y in 0..ext.h {
                    for x in 0..ext.w {
                        let v = [x, y, z as i32];
                        let (code, p) = gca_source_voxel_to_prior(
                            io.g, io.out, io.err, env, gca, &tal, transform, v,
                        )?;
                        let i = (p[0] * ph + p[1]) * pd + p[2];
                        part[k] = if code == NO_ERROR { i } else { !i };
                        k += 1;
                    }
                }
            }
            return Ok(VoxelMap {
                ext,
                prior,
                node,
                flat,
                ggca,
                partial_volume,
            });
        }
        let gcam = transform.gcam();
        let fill = |g: &mut Globals, err: &mut dyn Write, z0: usize, part: &mut [i32]| {
            let mut k = 0;
            for z in z0..z0 + part.len() / plane {
                for y in 0..ext.h {
                    for x in 0..ext.w {
                        let (_, t) =
                            transform_sample_gcam(g, err, gcam, x as f32, y as f32, z as f32)?;
                        let (code, p) = gca_template_point_to_prior(g, gca, &tal, t);
                        let i = (p[0] * ph + p[1]) * pd + p[2];
                        part[k] = if code == NO_ERROR { i } else { !i };
                        k += 1;
                    }
                }
            }
            Ok::<(), Fatal>(())
        };
        let nt = io.g.threads.max(1);
        let per = (ext.d as usize).div_ceil(nt * 4).max(1);
        if nt <= 1 {
            fill(io.g, io.err, 0, &mut prior)?;
            return Ok(VoxelMap {
                ext,
                prior,
                node,
                flat,
                ggca,
                partial_volume,
            });
        }
        let jobs: Vec<(usize, Globals, &mut [i32])> = prior
            .chunks_mut(per * plane)
            .enumerate()
            .map(|(k, p)| (k * per, io.g.clone(), p))
            .collect();
        let redo: Vec<Option<usize>> = team::map(nt, jobs, |(z0, mut tg, part)| {
            let before = tg.notices.clone();
            let errno = tg.errno;
            let mut e = Vec::new();
            let ok = fill(&mut tg, &mut e, z0, part).is_ok();
            (!(ok && e.is_empty() && tg.notices == before && tg.errno == errno)).then_some(z0)
        });
        for z0 in redo.into_iter().flatten() {
            let end = prior.len().min((z0 + per) * plane);
            fill(io.g, io.err, z0, &mut prior[z0 * plane..end])?;
        }
        Ok(VoxelMap {
            ext,
            prior,
            node,
            flat,
            ggca,
            partial_volume,
        })
    }

    /// [`Flat`]'s layout of the atlas, for [`Labeler::quick_posterior`].
    pub fn flat(&self) -> Option<&Flat> {
        self.flat.as_ref()
    }

    /// `getGCAP(gca, mri, transform, x, y, z)`: the voxel's prior; `None` outside the grid.
    #[inline(always)]
    pub fn gcap<'a>(&self, gca: &'a Gca, v: usize) -> Option<&'a GcaPrior> {
        let p = self.prior[v];
        if p < 0 {
            return None;
        }
        gca.priors.get(p as usize)
    }

    /// The voxel's prior point clamped into the grid (its index in `gca.priors`).
    #[inline(always)]
    pub fn prior_index(&self, v: usize) -> usize {
        let p = self.prior[v];
        (if p < 0 { !p } else { p }) as usize
    }

    /// `GCAsourceVoxelToNode`: the voxel's node (its index in `gca.nodes`).
    #[inline(always)]
    pub fn node_index(&self, v: usize) -> usize {
        self.node[self.prior_index(v)] as usize
    }
}

/// Every input's value at every voxel as `load_vals` gives it (`MRIsampleVolumeFrame` at the whole
/// coordinates, narrowed to `float`): `ninputs` values a voxel.
pub struct Values {
    ninputs: usize,
    pub(crate) v: Vec<f32>,
}

impl Values {
    pub fn new(io: &mut Io, mri: &Mri, ninputs: i32) -> Result<Values, Fatal> {
        let ext = Extent::of(mri);
        let ni = ninputs.max(1) as usize;
        let mut v = vec![0f32; ext.n() * ni];
        for f in 0..ninputs {
            let rd = mri
                .frame_reader(f)
                .filter(|_| matches!(mri.mtype, MRI_UCHAR | MRI_SHORT | MRI_FLOAT));
            let mut k = f as usize;
            for z in 0..ext.d {
                for y in 0..ext.h {
                    for x in 0..ext.w {
                        v[k] = match rd.as_ref().and_then(|r| r.get(x, y, z)) {
                            Some(x) => x,
                            None => {
                                let mut s = 0.0f64;
                                sample_volume_frame(
                                    io.g,
                                    io.err,
                                    mri,
                                    f64::from(x),
                                    f64::from(y),
                                    f64::from(z),
                                    f,
                                    &mut s,
                                );
                                s as f32
                            }
                        };
                        k += ni;
                    }
                }
            }
        }
        Ok(Values { ninputs: ni, v })
    }

    /// Whether every value is finite.
    pub fn finite(&self) -> bool {
        self.v.iter().all(|x| x.is_finite())
    }

    /// The largest magnitude.
    pub fn largest(&self) -> f64 {
        self.v.iter().fold(0.0f32, |m, x| m.max(x.abs())).into()
    }

    #[inline(always)]
    pub fn at(&self, v: usize) -> &[f32] {
        &self.v[v * self.ninputs..(v + 1) * self.ninputs]
    }
}

/// A labels volume's first frame as whole numbers (`nint(MRIgetVoxVal(..))`), for the loops; the
/// voxels a step changes are written back to the volume by [`Labels::store`].
#[derive(Clone)]
pub struct Labels {
    pub ext: Extent,
    pub v: Vec<i32>,
    mtype: i32,
}

impl Labels {
    pub fn load(io: &mut Io, mri: &Mri) -> Result<Labels, Fatal> {
        let ext = Extent::of(mri);
        let rd = mri.frame_reader(0);
        let mut v = Vec::with_capacity(ext.n());
        for z in 0..ext.d {
            for y in 0..ext.h {
                for x in 0..ext.w {
                    let f = match rd.as_ref().and_then(|r| r.get(x, y, z)) {
                        Some(f) => f,
                        None => mri_get_vox_val(io.g, io.err, mri, x, y, z, 0, 0)?,
                    };
                    v.push(nint(io.g, f64::from(f)));
                }
            }
        }
        Ok(Labels {
            ext,
            v,
            mtype: mri.mtype,
        })
    }

    /// What `MRIsetVoxVal` keeps of `label` in the volume's type.
    #[inline(always)]
    pub fn kept(&self, label: i32) -> i32 {
        match self.mtype {
            MRI_UCHAR => label.clamp(0, 255),
            MRI_SHORT => label.clamp(-32768, 32767),
            MRI_USHRT => label.clamp(0, 65535),
            _ => label,
        }
    }

    /// `MRIsetVoxVal(mri, x, y, z, 0, label)`.
    #[inline(always)]
    pub fn set(&mut self, v: usize, label: i32) {
        self.v[v] = self.kept(label);
    }

    /// The voxels whose label is not the volume's written into it.
    pub fn store(&self, io: &mut Io, mri: &mut Mri) -> Result<(), Fatal> {
        let mut k = 0;
        for z in 0..self.ext.d {
            for y in 0..self.ext.h {
                for x in 0..self.ext.w {
                    let l = self.v[k];
                    k += 1;
                    let old = mri_get_vox_val(io.g, io.err, mri, x, y, z, 0, 0)?;
                    if nint(io.g, f64::from(old)) != l {
                        mri_set_vox_val(io.g, io.err, mri, x, y, z, 0, l as f32, 0)?;
                    }
                }
            }
        }
        Ok(())
    }

    /// `MRIcountNbhdLabels(mri, x, y, z, label)` (mri_ca_label.cpp): the voxels of `label` in the 3
    /// x 3 x 3 neighbourhood (the index tables clamp it at the faces).
    pub fn count_nbhd(&self, x: i32, y: i32, z: i32, label: i32) -> i32 {
        let mut n = 0;
        for zk in -1..=1 {
            for yk in -1..=1 {
                for xk in -1..=1 {
                    if self.v[self.ext.clamped(x + xk, y + yk, z + zk)] == label {
                        n += 1;
                    }
                }
            }
        }
        n
    }
}

/// A part of a volume to run again on one thread: its first slice, and the part as it was.
type Redo<T> = (usize, Vec<T>);

/// An atlas class and what its densities need of its covariance.
#[derive(Clone, Copy)]
pub(crate) struct Class<'a> {
    pub(crate) gc: &'a Gc1d,
    /// `-log(sqrt(det))`.
    neg_log_sqrt_det: f64,
}

/// The nearest valid classes already looked for (`GCAfindClosestValidGC` of a node and a label:
/// the atlas does not change while a [`Labeler`] holds it).
#[derive(Default)]
pub struct Nearest<'a>(HashMap<u64, Option<Class<'a>>>);

/// [`Nearest`] for [`Labeler::quick_posterior`]: the class's index, node after node.
#[derive(Clone, Default)]
pub struct NearestIndex(HashMap<u64, Option<u32>>);

/// What a one-input class's log density needs.
#[derive(Clone, Copy)]
struct Gauss {
    mean: f32,
    var: f32,
    neg_log_sqrt_det: f64,
}

/// The atlas, the voxels' map and the inputs' values, for the steps that label.
pub struct Labeler<'a> {
    pub gca: &'a Gca,
    pub map: &'a VoxelMap,
    pub vals: &'a Values,
    pub libm: Libm,
    /// Each node's first class in `neg_log_sqrt_det`.
    first: Vec<u32>,
    /// `-log(sqrt(det))` of every node's classes.
    pub(crate) neg_log_sqrt_det: Vec<f64>,
    /// The classes of a one-input atlas, node after node (empty for another).
    gauss: Vec<Gauss>,
}

impl<'a> Labeler<'a> {
    pub fn new(
        io: &mut Io,
        gca: &'a Gca,
        map: &'a VoxelMap,
        vals: &'a Values,
    ) -> Result<Labeler<'a>, Fatal> {
        let libm = Libm::quiet(io.g.mode());
        let mut first = Vec::with_capacity(gca.nodes.len());
        let mut nl = Vec::new();
        for n in &gca.nodes {
            first.push(nl.len() as u32);
            for gc in n.gcs.iter() {
                let det = covariance_determinant(io.g, io.out, io.err, &gc.covars, gca.ninputs)?;
                nl.push(-libm.log(sse::sqrt64(det)));
            }
        }
        let gauss = if map.flat.is_some() {
            gca.nodes
                .iter()
                .flat_map(|n| n.gcs.iter())
                .zip(&nl)
                .map(|(gc, &l)| Gauss {
                    mean: gc.means[0],
                    var: gc.covars[0],
                    neg_log_sqrt_det: l,
                })
                .collect()
        } else {
            Vec::new()
        };
        Ok(Labeler {
            gca,
            map,
            vals,
            libm,
            first,
            neg_log_sqrt_det: nl,
            gauss,
        })
    }

    /// The labels of the six neighbours of voxel `v` (clamped at the faces), in FreeSurfer's order.
    #[inline(always)]
    pub fn neighbours(&self, labs: &[i32], v: usize) -> [i32; GIBBS_NEIGHBORS] {
        let e = self.map.ext;
        let (w, h, d) = (e.w as usize, e.h as usize, e.d as usize);
        let (r, x) = (v / w, v % w);
        let (z, y) = (r / h, r % h);
        let p = w * h;
        [
            labs[if x + 1 < w { v + 1 } else { v }],
            labs[if x > 0 { v - 1 } else { v }],
            labs[if y + 1 < h { v + w } else { v }],
            labs[if y > 0 { v - w } else { v }],
            labs[if z + 1 < d { v + p } else { v }],
            labs[if z > 0 { v - p } else { v }],
        ]
    }

    /// [`Self::voxel_log_posterior`] of voxel `v` as `label` among neighbours of labels `nbrs`,
    /// for an atlas and inputs that cannot print ([`Labeler::quiet`]): the same operations, on
    /// [`Flat`]'s tables.
    #[inline(always)]
    pub fn quick_posterior(
        &self,
        flat: &Flat,
        near: &mut NearestIndex,
        v: usize,
        label: i32,
        nbrs: &[i32; GIBBS_NEIGHBORS],
        gibbs_coef: f64,
    ) -> f64 {
        let p = self.map.prior[v];
        if p < 0 || flat.labels_at(p as usize).is_empty() {
            return if label == Unknown {
                0.0
            } else {
                10.0 * BIG_AND_NEGATIVE
            };
        }
        let p = p as usize;
        let node = self.map.node[p] as usize;
        let c = match flat.class(node, label) {
            Some(c) => c,
            None => match self.closest_index(flat, near, node, label) {
                Some(c) => c as usize,
                None => return 10.0 * BIG_AND_NEGATIVE,
            },
        };
        let g = &self.gauss[c];
        let x = self.vals.v[v] - g.mean;
        let lp = g.neg_log_sqrt_det - 0.5 * f64::from(x * x / g.var);
        lp + (gibbs_coef * flat.neighbours_log(c, node, nbrs) + f64::from(flat.prior_log(p, label)))
    }

    /// `GCAfindClosestValidGC(gca, xn, yn, zn, label, 0)` of a one-input atlas
    /// ([`gca_find_closest_valid_gc`]'s search: nothing of it prints then), as the class's index.
    fn closest_index(
        &self,
        flat: &Flat,
        near: &mut NearestIndex,
        node: usize,
        label: i32,
    ) -> Option<u32> {
        let key = ((node as u64) << 32) | u64::from(label as u32);
        if let Some(c) = near.0.get(&key) {
            return *c;
        }
        let gca = self.gca;
        let dims = [gca.node_width, gca.node_height, gca.node_depth];
        let (nh, nd) = (dims[1].max(1) as usize, dims[2].max(1) as usize);
        let at = [
            (node / (nh * nd)) as i32,
            (node / nd % nh) as i32,
            (node % nd) as i32,
        ];
        let sq = |a: i32, b: i32| (a - b) * (a - b);
        let dist_of =
            |x: i32, y: i32, z: i32| f64::from(sq(x, at[0]) + sq(y, at[1]) + sq(z, at[2])).sqrt();
        let mut min_dist = f64::from(dims[0] + dims[1] + dims[2]);
        let mut best: Option<u32> = None;
        let mut wsize = 1;
        // a class of the label at each node visited, trained
        let class = |x: i32, y: i32, z: i32| -> Option<usize> {
            let n = (x as usize * nh + y as usize) * nd + z as usize;
            let (a, nl) = (flat.first(n), gca.nodes[n].labels.len());
            (0..nl).find_map(|k| {
                (i32::from(gca.nodes[n].labels[k]) == label && gca.nodes[n].gcs[k].ntraining != 0)
                    .then_some(a + k)
            })
        };
        'rings: loop {
            for x in (at[0] - wsize).max(0)..=(at[0] + wsize).min(dims[0] - 1) {
                for y in (at[1] - wsize).max(0)..=(at[1] + wsize).min(dims[1] - 1) {
                    for z in (at[2] - wsize).max(0)..=(at[2] + wsize).min(dims[2] - 1) {
                        let dist = dist_of(x, y, z);
                        if dist < f64::from(wsize - 2) || dist >= min_dist {
                            continue;
                        }
                        if let Some(c) = class(x, y, z) {
                            best = Some(c as u32);
                            min_dist = dist;
                            if fzero(dist - 1.0) {
                                break 'rings;
                            }
                        }
                    }
                }
            }
            wsize += 2;
            if wsize > dims[0].max(dims[1]).max(dims[2]) || best.is_some() {
                break;
            }
        }
        if best.is_none() {
            // the whole grid, until a class within 1
            'grid: for x in 0..dims[0] {
                for y in 0..dims[1] {
                    for z in 0..dims[2] {
                        if min_dist <= 1.0 {
                            break 'grid;
                        }
                        let dist = dist_of(x, y, z);
                        if dist < min_dist
                            && let Some(c) = class(x, y, z)
                        {
                            best = Some(c as u32);
                            min_dist = dist;
                        }
                    }
                }
            }
        }
        near.0.insert(key, best);
        best
    }

    #[inline(always)]
    pub fn ext(&self) -> Extent {
        self.map.ext
    }

    /// The node of index `ni` (an empty one outside the grid).
    #[inline(always)]
    pub(crate) fn node(&self, ni: usize) -> Option<&'a GcaNode> {
        self.gca.nodes.get(ni)
    }

    /// `GCAfindGC` of the node of index `ni`.
    #[inline(always)]
    pub(crate) fn find_class(&self, ni: usize, label: i32) -> Option<Class<'a>> {
        let node = self.node(ni)?;
        let nl = (node.nlabels.max(0) as usize)
            .min(node.labels.len())
            .min(node.gcs.len());
        (0..nl)
            .find(|&n| i32::from(node.labels[n]) == label)
            .map(|n| Class {
                gc: &node.gcs[n],
                neg_log_sqrt_det: self.neg_log_sqrt_det[self.first[ni] as usize + n],
            })
    }

    /// `GCAfindClosestValidGC(gca, xn, yn, zn, label, 0)`, kept in `near` unless it printed.
    fn closest(
        &self,
        io: &mut Io,
        near: &mut Nearest<'a>,
        ni: usize,
        label: i32,
    ) -> Result<Option<Class<'a>>, Fatal> {
        let key = ((ni as u64) << 32) | u64::from(label as u32);
        if let Some(c) = near.0.get(&key) {
            return Ok(*c);
        }
        let (nh, nd) = (
            self.gca.node_height.max(1) as usize,
            self.gca.node_depth.max(1) as usize,
        );
        let (x, y, z) = (ni / (nh * nd), ni / nd % nh, ni % nd);
        let (mut o, mut e) = (Vec::new(), Vec::new());
        let gc = gca_find_closest_valid_gc(
            io.g, &mut o, &mut e, self.gca, x as i32, y as i32, z as i32, label, false,
        );
        let quiet = o.is_empty() && e.is_empty();
        let _ = io.out.write_all(&o);
        let _ = io.err.write_all(&e);
        let c = match gc? {
            Some(gc) => {
                let det =
                    covariance_determinant(io.g, io.out, io.err, &gc.covars, self.gca.ninputs)?;
                Some(Class {
                    gc,
                    neg_log_sqrt_det: -self.libm.log(sse::sqrt64(det)),
                })
            }
            None => None,
        };
        if quiet {
            near.0.insert(key, c);
        }
        Ok(c)
    }

    /// `GCAcomputeConditionalLogDensity(gc, vals, ninputs, label)`.
    #[inline(always)]
    pub(crate) fn log_density(&self, io: &mut Io, c: &Class, vals: &[f32]) -> Result<f64, Fatal> {
        let dist = gca_mah_dist(io.g, io.out, io.err, c.gc, vals, self.gca.ninputs)?;
        Ok(sse::sub64(c.neg_log_sqrt_det, sse::mul64(0.5, dist)))
    }

    /// `GCAcomputeConditionalDensity(gc, vals, ninputs, label)` (its `exp`'s underflow sets
    /// `errno`).
    pub(crate) fn density(&self, io: &mut Io, gc: &Gc1d, vals: &[f32]) -> Result<f64, Fatal> {
        let ni = self.gca.ninputs;
        let dist = gca_mah_dist(io.g, io.out, io.err, gc, vals, ni)?;
        let det = covariance_determinant(io.g, io.out, io.err, &gc.covars, ni)?;
        let c = self
            .libm
            .pow(2.0 * std::f64::consts::PI, f64::from(ni) / 2.0);
        let a = sse::div64(1.0, sse::mul64(c, sse::sqrt64(det)));
        let x = sse::mul64(-0.5, dist);
        let e = self.libm.exp(x);
        if x.is_finite() && (e == 0.0 || e.is_infinite()) {
            io.g.errno = ERANGE;
        }
        Ok(sse::mul64(a, e))
    }

    /// The density of `vals` in class `n` of the node of index `ni`.
    pub fn class_density(
        &self,
        io: &mut Io,
        ni: usize,
        n: usize,
        vals: &[f32],
    ) -> Result<f64, Fatal> {
        match self.gca.nodes.get(ni).and_then(|x| x.gcs.get(n)) {
            Some(gc) => self.density(io, gc, vals),
            None => Ok(0.0),
        }
    }

    /// The label of `GCAcomputeVoxelLikelihoods`' largest density (above 0; the first of equal ones):
    /// the voxel's values in every class of its node; -1 where every density is 0.
    pub fn likeliest_label(&self, io: &mut Io, v: usize) -> Result<i32, Fatal> {
        let ni = self.map.node_index(v);
        let Some(node) = self.node(ni) else {
            return Ok(-1);
        };
        let nl = (node.nlabels.max(0) as usize)
            .min(node.labels.len())
            .min(node.gcs.len());
        let (mut best, mut max_p) = (-1, 0.0f64);
        for n in 0..nl {
            let p = self.density(io, &node.gcs[n], self.vals.at(v))?;
            if p > max_p {
                (best, max_p) = (i32::from(node.labels[n]), p);
            }
        }
        Ok(best)
    }

    /// `GCAlabelProbability(mri_inputs, gca, transform, x, y, z, label)`: the density of the
    /// voxel's values in the node's class of `label` (the nearest valid one where the node has
    /// none or an untrained one), as a `float`; 0 without a class.
    pub fn label_probability(
        &self,
        io: &mut Io,
        near: &mut Nearest<'a>,
        v: usize,
        label: i32,
    ) -> Result<f32, Fatal> {
        let ni = self.map.node_index(v);
        let c = match self.find_class(ni, label) {
            Some(c) if c.gc.ntraining != 0 => Some(c),
            _ => self.closest(io, near, ni, label)?,
        };
        Ok(match c {
            None => 0.0,
            Some(c) => self.density(io, c.gc, self.vals.at(v))? as f32,
        })
    }

    /// `GCAfindGC(gca, xn, yn, zn, label)` at the voxel's node: whether it has a class of `label`.
    #[inline(always)]
    pub fn node_has(&self, v: usize, label: i32) -> bool {
        self.find_class(self.map.node_index(v), label).is_some()
    }

    /// `GCAfindSourceGC(gca, mri, transform, x, y, z, label)`: the class of `label` at the voxel's
    /// node.
    #[inline(always)]
    pub fn source_class(&self, v: usize, label: i32) -> Option<&'a Gc1d> {
        self.find_class(self.map.node_index(v), label).map(|c| c.gc)
    }

    /// The first input's mean of that class.
    pub fn class_mean(&self, v: usize, label: i32) -> Option<f32> {
        self.source_class(v, label).map(|gc| gc.means[0])
    }

    /// `GCAlabelExists` (`GCAisPossible` without the neighbours): whether the voxel's prior has
    /// `label`.
    #[inline(always)]
    pub fn label_exists(&self, v: usize, label: i32) -> bool {
        self.map.gcap(self.gca, v).is_some_and(|p| {
            let nl = (p.nlabels.max(0) as usize).min(p.labels.len());
            p.labels[..nl].iter().any(|&l| i32::from(l) == label)
        })
    }

    /// `GCAisPossible(gca, mri, label, transform, x, y, z, 1)`: [`Self::label_exists`], and each of
    /// the six neighbours' labels among those the node's class of `label` has seen there (possible
    /// when the node has no such class).
    pub fn is_possible_mrf(&self, labs: &Labels, v: usize, label: i32) -> bool {
        if !self.label_exists(v, label) {
            return false;
        }
        let Some(c) = self.find_class(self.map.node_index(v), label) else {
            return true;
        };
        let e = labs.ext;
        let [x, y, z] = e.xyz(v);
        for (i, (dx, dy, dz)) in NBR_OFFSETS.into_iter().enumerate() {
            let nbr = labs.v[e.clamped(x + dx, y + dy, z + dz)];
            let found =
                c.gc.nbrs
                    .as_ref()
                    .is_some_and(|b| b.of(i).0.iter().any(|&l| i32::from(l) == nbr));
            if !found {
                return false;
            }
        }
        true
    }

    /// Whether `GCAisPossible(.., 1)` of some voxel's label reads the neighbour statistics of a class
    /// that has none (FS-1425: a null pointer).
    pub fn marks_read_no_statistics(&self, labs: &Labels) -> bool {
        self.gca
            .nodes
            .iter()
            .any(|n| n.gcs.iter().any(|gc| gc.nbrs.is_none()))
            && (0..labs.v.len()).any(|v| {
                let l = labs.v[v];
                self.label_exists(v, l)
                    && self
                        .find_class(self.map.node_index(v), l)
                        .is_some_and(|c| c.gc.nbrs.is_none())
            })
    }

    /// `GCAmarkImpossible(gca, mri_labeled, NULL, transform)`: which voxels' labels
    /// [`Self::is_possible_mrf`] refuses.
    pub fn mark_impossible(&self, labs: &Labels) -> Vec<bool> {
        (0..labs.v.len())
            .map(|v| !self.is_possible_mrf(labs, v, labs.v[v]))
            .collect()
    }

    /// `GCAgetMaxPriorLabelAtVoxel(gca, mri, x, y, z, transform, &prior)`: the label of the voxel's
    /// largest prior (the first of equal ones; 0 for a prior without labels); -1 outside the grid.
    pub fn max_prior_label(&self, v: usize) -> i32 {
        let Some(p) = self.map.gcap(self.gca, v) else {
            return -1;
        };
        let nl = (p.nlabels.max(0) as usize)
            .min(p.labels.len())
            .min(p.priors.len());
        let (mut best, mut max_p) = (0, -1.0f32);
        for n in 0..nl {
            if p.priors[n] > max_p {
                max_p = p.priors[n];
                best = i32::from(p.labels[n]);
            }
        }
        best
    }

    /// `getPrior(getGCAP(..), label)`.
    #[inline(always)]
    pub fn prior_of(&self, v: usize, label: i32) -> f32 {
        match self.map.gcap(self.gca, v) {
            Some(p) => get_prior(p, label),
            None => crate::gca::VERY_UNLIKELY,
        }
    }

    /// `GCAvoxelGibbsLogPosterior(gca, mri_labels, mri_inputs, x, y, z, transform, gibbs_coef)`: 0
    /// for an unknown voxel without a prior, `10 * BIG_AND_NEGATIVE` for another label there or a
    /// label without any class; else the log density of the voxel's values in the node's class of
    /// its label (the nearest valid class where the node has none), plus `gibbs_coef` times the
    /// logs of the class's priors of the six neighbours' labels (`log(0.1 / total_training)` for a
    /// label never seen there), plus the log of its prior. Values that are not finite print
    /// `check_finite`'s messages.
    pub fn voxel_log_posterior(
        &self,
        io: &mut Io,
        near: &mut Nearest<'a>,
        labs: &Labels,
        v: usize,
        gibbs_coef: f64,
    ) -> Result<f64, Fatal> {
        let label = labs.v[v];
        let ni = self.map.node_index(v);
        let gcap = match self.map.gcap(self.gca, v) {
            Some(p) if p.nlabels > 0 => p,
            _ => {
                return Ok(if label == Unknown {
                    0.0
                } else {
                    10.0 * BIG_AND_NEGATIVE
                });
            }
        };
        if label > MAX_CMA_LABEL {
            self.report_label(io, labs, v, label);
        }
        let c = match self.find_class(ni, label) {
            Some(c) => c,
            None => match self.closest(io, near, ni, label)? {
                Some(c) => c,
                None => return Ok(10.0 * BIG_AND_NEGATIVE),
            },
        };
        let mut lp = self.log_density(io, &c, self.vals.at(v))?;
        if !lp.is_finite() {
            check_finite(
                io.g,
                io.err,
                "GCAvoxelGibbsLogPosterior: conditional log density",
                lp,
            );
        }
        let total = self.node(ni).map_or(0, |n| n.total_training);
        let mut nbr_prior = 0.0f64;
        match &c.gc.nbrs {
            None => {
                nbr_prior = sse::add64(nbr_prior, f64::from(self.unseen(io, total)));
            }
            Some(b) => {
                let e = labs.ext;
                let [x, y, z] = e.xyz(v);
                for (i, (dx, dy, dz)) in NBR_OFFSETS.into_iter().enumerate() {
                    let nbr = labs.v[e.clamped(x + dx, y + dy, z + dz)];
                    let (ls, ps) = b.of(i);
                    match ls.iter().position(|&l| i32::from(l) == nbr) {
                        Some(j) => {
                            let p = ps[j];
                            let l = if fzero(f64::from(p)) {
                                self.unseen(io, total)
                            } else {
                                self.libm.logf(p)
                            };
                            nbr_prior = sse::add64(nbr_prior, f64::from(l));
                            if !nbr_prior.is_finite() {
                                check_finite(
                                    io.g,
                                    io.err,
                                    "GCAvoxelGibbsLogPosterior: label_priors",
                                    nbr_prior,
                                );
                            }
                        }
                        None => {
                            nbr_prior = sse::add64(nbr_prior, f64::from(self.unseen(io, total)));
                        }
                    }
                }
            }
        }
        let prior = self.libm.logf(get_prior(gcap, label));
        lp = sse::add64(
            lp,
            sse::add64(sse::mul64(gibbs_coef, nbr_prior), f64::from(prior)),
        );
        if !lp.is_finite() {
            check_finite(io.g, io.err, "GCAvoxelGibbsLogPosterior: final", lp);
        }
        Ok(lp)
    }

    /// `log(0.1f / (float)gcan->total_training)`.
    #[inline(always)]
    pub(crate) fn unseen(&self, _io: &mut Io, total_training: i32) -> f32 {
        self.libm.logf(sse::div(0.1, total_training as f32))
    }

    /// `GCAvoxelGibbsLogPosterior`'s report of a label above `MAX_CMA_LABEL` (its two addresses
    /// are memory's: `(nil)` here).
    fn report_label(&self, io: &mut Io, labs: &Labels, v: usize, label: i32) {
        let [x, y, z] = labs.ext.xyz(v);
        let _ = write!(
            io.out,
            "\nGCAvoxelGibbsLogPosterior() is called with label {label} at ({x}, {y}, {z})\n"
        );
    }

    /// `GCAlabel(mri_inputs, gca, mri_dst, transform)` into `labs`: each voxel the label of its
    /// prior with the largest log density plus log prior (`float`; the first of equal ones; a
    /// label whose node has no class takes the nearest valid class's; 0 when none is above
    /// `2 * GIBBS_NEIGHBORS * BIG_AND_NEGATIVE`). A voxel outside the prior grid keeps its value.
    pub fn label(&self, io: &mut Io, labs: &mut Labels) -> Result<(), Fatal> {
        let plane = self.ext().w as usize * self.ext().h as usize;
        let kept = labs.clone_type();
        if self.map.partial_volume {
            let _ = writeln!(io.out, "using partial volume calculations in labeling...");
        }
        let debug = self.debug_voxel();
        self.slabs(io, plane, &mut labs.v, |s, io, z0, part| {
            let mut near = Nearest::default();
            for (k, dst) in part.iter_mut().enumerate() {
                let v = z0 * plane + k;
                let Some(gcap) = s.map.gcap(s.gca, v) else {
                    continue;
                };
                let ni = s.map.node_index(v);
                let vals = s.vals.at(v);
                let mut label = 0;
                let mut max_p = (2.0 * GIBBS_NEIGHBORS as f64 * BIG_AND_NEGATIVE) as f32;
                let nl = (gcap.nlabels.max(0) as usize)
                    .min(gcap.labels.len())
                    .min(gcap.priors.len());
                for n in 0..nl {
                    let l = i32::from(gcap.labels[n]);
                    let c = match s.find_class(ni, l) {
                        Some(c) => c,
                        None => match s.closest(io, &mut near, ni, l)? {
                            Some(c) => c,
                            None => continue,
                        },
                    };
                    let lp = s.log_density(io, &c, vals)?;
                    if gcap.priors[n] == 0.0 {
                        io.g.errno = ERANGE;
                    }
                    let p = sse::add64(lp, f64::from(s.libm.logf(gcap.priors[n]))) as f32;
                    if p > max_p {
                        max_p = p;
                        label = l;
                    }
                }
                if s.map.partial_volume {
                    label = s.partial_volume_label(io, v, label, max_p)?;
                }
                if debug == Some(v) {
                    s.report_labelled(io, v, label, max_p)?;
                }
                *dst = kept.kept(label);
            }
            Ok(())
        })
    }

    /// `f(self, io, first slice, part)` over the slices of `v` (`plane` voxels each) on the run's
    /// threads, each part with its own copy of the globals; a part that printed or noticed (or
    /// changed `errno` to another value than the maths' `ERANGE`) is run again on this thread, the
    /// parts in order (`v`'s part as it was).
    pub fn slabs<T: Send + Clone>(
        &self,
        io: &mut Io,
        plane: usize,
        v: &mut [T],
        f: impl Fn(&Self, &mut Io, usize, &mut [T]) -> Result<(), Fatal> + Sync,
    ) -> Result<(), Fatal> {
        if plane == 0 || v.is_empty() {
            return Ok(());
        }
        let nt = io.g.threads.max(1);
        if nt <= 1 {
            return f(self, io, 0, v);
        }
        let nz = v.len() / plane;
        // a few parts per thread: the head is not spread evenly over the slices
        let per = nz.div_ceil(nt * 4).max(1);
        let jobs: Vec<(usize, Globals, &mut [T])> = v
            .chunks_mut(per * plane)
            .enumerate()
            .map(|(k, p)| (k * per, io.g.clone(), p))
            .collect();
        let done: Vec<(bool, Option<Redo<T>>)> = team::map(nt, jobs, |(z0, mut tg, part)| {
            let before = tg.notices.clone();
            let errno = tg.errno;
            let old = part.to_vec();
            let (mut o, mut e) = (Vec::new(), Vec::new());
            let r = {
                let mut tio = Io {
                    g: &mut tg,
                    out: &mut o,
                    err: &mut e,
                };
                f(self, &mut tio, z0, part)
            };
            let quiet = r.is_ok()
                && o.is_empty()
                && e.is_empty()
                && tg.notices == before
                && (tg.errno == errno || tg.errno == ERANGE);
            (tg.errno == ERANGE, (!quiet).then_some((z0, old)))
        });
        for (erange, redo) in done {
            if erange {
                io.g.errno = ERANGE;
            }
            let Some((z0, old)) = redo else {
                continue;
            };
            let o = z0 * plane;
            let part = &mut v[o..o + old.len()];
            part.clone_from_slice(&old);
            f(self, io, z0, part)?;
        }
        Ok(())
    }

    /// `GCArelabel_cortical_gray_and_white(gca, mri_inputs, mri, mri, transform)`: each voxel of
    /// a hemisphere's cortex or white matter whose node has both classes becomes the nearer one (by
    /// the distance of its values to the classes' means, covariances left out) where both priors
    /// are above 0 and the other's prior is below 0.9 and the voxel's prior has it; again until no
    /// voxel changes; then `<n> gm and wm labels changed (%<p> to gray, %<q> to white out of all
    /// changed labels)`.
    pub fn relabel_cortical_gray_and_white(
        &self,
        io: &mut Io,
        labs: &mut Labels,
    ) -> Result<(), Fatal> {
        let (mut total, mut new_gray, mut new_wm) = (0i32, 0i32, 0i32);
        loop {
            let nchanged = self.cortical_pass(io, labs, &mut new_gray, &mut new_wm)?;
            total += nchanged;
            if nchanged == 0 {
                break;
            }
        }
        let pct = |n: i32| {
            larmorx_freesurfer_core::cstd::fmt_f(
                f64::from(sse::div(sse::mul(100.0, n as f32), total as f32)),
                2,
                0,
            )
        };
        let _ = writeln!(
            io.out,
            "{total} gm and wm labels changed (%{} to gray, %{} to white out of all changed labels)",
            pct(new_gray),
            pct(new_wm)
        );
        Ok(())
    }

    /// One pass of [`Self::relabel_cortical_gray_and_white`] (each voxel on its own).
    fn cortical_pass(
        &self,
        io: &mut Io,
        labs: &mut Labels,
        new_gray: &mut i32,
        new_wm: &mut i32,
    ) -> Result<i32, Fatal> {
        let debug = self.debug_voxel();
        let ninputs = self.gca.ninputs.max(0) as usize;
        // the square root as a `float`
        let dist = |gc: &Gc1d, vals: &[f32]| -> f32 {
            sse::sqrt64(f64::from(mah_dist_identity(gc, vals, ninputs))) as f32
        };
        let mut nchanged = 0;
        for v in 0..labs.v.len() {
            let mut label = labs.v[v];
            let (gray, wm) = if label == Left_Cerebral_Cortex || label == Left_Cerebral_White_Matter
            {
                (Left_Cerebral_Cortex, Left_Cerebral_White_Matter)
            } else if label == Right_Cerebral_Cortex || label == Right_Cerebral_White_Matter {
                (Right_Cerebral_Cortex, Right_Cerebral_White_Matter)
            } else {
                continue;
            };
            let ni = self.map.node_index(v);
            let (Some(g), Some(w)) = (self.find_class(ni, gray), self.find_class(ni, wm)) else {
                continue;
            };
            let vals = self.vals.at(v);
            let (gray_dist, wm_dist) = (dist(g.gc, vals), dist(w.gc, vals));
            let (gp, wp) = match self.map.gcap(self.gca, v) {
                Some(p) => (get_prior(p, gray), get_prior(p, wm)),
                None => (-1.0, -1.0),
            };
            if gray_dist < wm_dist && gp > 0.0 && wp > 0.0 {
                if f64::from(wp) < 0.9 {
                    label = gray;
                }
            } else if f64::from(gp) < 0.9 && gp > 0.0 && wp > 0.0 {
                label = wm;
            }
            if label != labs.v[v] && self.label_exists(v, label) {
                let asked = self.map.ggca.label;
                if debug == Some(v) && (asked < 0 || label == asked) {
                    self.report_cortical(io, v, label, [gray_dist, wm_dist], [g.gc, w.gc])?;
                }
                if label == gray {
                    *new_gray += 1;
                } else {
                    *new_wm += 1;
                }
                nchanged += 1;
                labs.set(v, label);
            }
        }
        Ok(nchanged)
    }

    /// The lines of `GCArelabel_cortical_gray_and_white` about the voxel to report on.
    fn report_cortical(
        &self,
        io: &mut Io,
        v: usize,
        label: i32,
        dists: [f32; 2],
        classes: [&Gc1d; 2],
    ) -> Result<(), Fatal> {
        let cf = |f: &str, x: f32| {
            larmorx_freesurfer_core::cstd::format_double(f, f64::from(x)).unwrap_or_default()
        };
        let [x, y, z] = self.ext().xyz(v);
        let _ = write!(
            io.out,
            "relabel_cortical_gray_and_white: voxel({x},{y},{z}), inputs="
        );
        for &x in self.vals.at(v) {
            let _ = write!(io.out, "{} ", cf("%2.1f", x));
        }
        let _ = write!(
            io.out,
            "label={} ({label})\n gray_dist = {}, wm_dist = {}\n",
            crate::gcam::cma_label_to_name(label),
            cf("%.2f", dists[0]),
            cf("%.2f", dists[1])
        );
        for (gc, name) in classes.into_iter().zip(["gray", "wm"]) {
            let m = crate::covar::load_mean_vector(io.g, io.out, io.err, gc, self.gca.ninputs)?;
            let _ = write!(io.out, "v_means for {name} = ");
            if let Some(m) = &m {
                crate::label_debug::print_matrix(io, m);
            }
        }
        Ok(())
    }
}

/// `GCAmahDistIdentityCovariance(gc, vals, ninputs)`: the squared distance of `vals` from the
/// class's means (`VectorDot`'s `float` sum).
#[inline(always)]
pub fn mah_dist_identity(gc: &Gc1d, vals: &[f32], ninputs: usize) -> f32 {
    let mut t = 0.0f32;
    for (&m, &x) in gc.means.iter().zip(vals).take(ninputs) {
        let d = sse::sub(m, x);
        t = sse::add(t, sse::mul(d, d));
    }
    t
}

impl Labels {
    /// An empty copy that keeps the type (for [`Labels::kept`] beside a borrow of the voxels).
    pub fn clone_type(&self) -> Labels {
        Labels {
            ext: self.ext,
            v: Vec::new(),
            mtype: self.mtype,
        }
    }

    /// An `int` volume of zeros of the extent `ext`.
    pub fn zeros(ext: Extent) -> Labels {
        Labels {
            ext,
            v: vec![0; ext.n()],
            mtype: MRI_INT,
        }
    }
}
