// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! A surface's expansion outwards, whole (relay 6 of track G, for `mris_expand`; queue item 3.5-24):
//! `utils/mrisurf_timeStep.cpp` lines 2056-2410, `MRISexpandSurface`, by a distance along the
//! normals, by a share of the thickness ([`crate::thickness`]) or by a map of shares, into one or
//! several surfaces: [`grow_surface`]. (`mris_sphere`'s call, which takes no step, stays with
//! [`crate::expand`].) With `utils/mrisurf_mri.cpp` 4513-4560 (`mrisUpdateTargetLocations`) and
//! `utils/mrisurf_compute_dxyz.cpp` 1769-1818, 4073-4140
//! (`mrisComputeSurfaceNormalIntersectionTerm`, `mrisComputeMaxSpringTerm`).
//!
//! Every step: each vertex drawn towards its target (at most a quarter of a millimetre), the pull
//! averaged over the neighbours, then a step of at most a tenth of a millimetre that no face may make
//! through another ([`crate::asynch`]).
//!
//! Speed (larmorx's arrangement, the same bits): the vertices' columns in the order of a
//! space-filling curve ([`Layout`]); of the metric properties FreeSurfer computes before every step
//! only what the step reads (the normals tell whether a vertex must be moved by the surface's own
//! function first); the surface itself filled in when a term asks for it.

use std::path::Path;

use larmorx_core::defects::{FS_1536, FS_2057, FS_2059, FS_2060, FS_2068};
use larmorx_core::math::Libm;
use larmorx_freesurfer_core::cstd::{double_to_int_x86, fmt_f};
use larmorx_freesurfer_core::diag::{DIAG_SHOW, DIAG_WRITE};
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::{self, ERROR_BADPARM, ERROR_NOFILE, Fatal};
use larmorx_freesurfer_core::matrix_ops::fzero;
use larmorx_freesurfer_core::sse;
use larmorx_freesurfer_core::utils::{nint, resolve};
use larmorx_freesurfer_mri::mri::Mri;
use larmorx_freesurfer_mri::voxel::mri_get_vox_val;
use larmorx_freesurfer_surf::aaa::{MrisStatus, SurfGlobals};
use larmorx_freesurfer_surf::basemisc::unrip;
use larmorx_freesurfer_surf::cols::Ring;
use larmorx_freesurfer_surf::coords::Io;
use larmorx_freesurfer_surf::curvfile::write_d;
use larmorx_freesurfer_surf::metric::average_vertex_positions;
use larmorx_freesurfer_surf::mht::Mht;
use larmorx_freesurfer_surf::mp::compute_metric_properties;
use larmorx_freesurfer_surf::mris::Mris;
use larmorx_freesurfer_surf::overlap::direction_triangle_intersection;
use larmorx_freesurfer_surf::par;
use larmorx_freesurfer_surf::positions::{restore_vertex_positions, save_vertex_positions};
use larmorx_freesurfer_surf::readwrite;
use larmorx_freesurfer_surf::sras::mris_surface_ras_to_voxel_cached;
use larmorx_freesurfer_surf::valcopy::copy_marked3_to_marked;
use larmorx_freesurfer_surf::valmarks::{clear_momentum, rip_zero_thickness_regions};
use larmorx_freesurfer_surf::views::{
    CANONICAL_VERTICES, CURRENT_VERTICES, ORIGINAL_VERTICES, PIAL_VERTICES, TARGET_VERTICES,
    TMP_VERTICES, WHITE_VERTICES,
};
use larmorx_freesurfer_volume::coords::index_not_in_volume;
use larmorx_freesurfer_volume::sample::sample_volume;

use crate::areaterms::{angle_area_terms, convexity_term};
use crate::asynch::{Motion, Stepper};
use crate::curv::quadratic_curvature_term;
use crate::dxyz;
use crate::inflate::{bounded, write_snapshot};
use crate::integrate::{log_parms_fp, log_status};
use crate::layout::Layout;
use crate::parms::{IntegrationParms, log_integration_parms};
use crate::placeterms::{Cols, location, offsets};
use crate::position::LOCATION_MOVE_LEN;
use crate::shape::{normals, total_area};
use crate::spacing;
use crate::thickness::minimize_thickness_functional;

/// `MAX_EXP_MM`: the longest step.
const MAX_EXP_MM: f64 = 0.1;
/// `max_dist` of the intersection term (mm), its `MAX_SCALE`.
const NORMAL_REACH: f64 = 0.1;
const MAX_SCALE: f64 = 3.0;
/// The function's name in its messages.
const F: &str = "MRISexpandSurface";

type P = [f32; 3];
type Lane = [f32; 4];

fn f(x: f64, p: usize) -> String {
    fmt_f(x, 2, p)
}

/// What an expansion takes beside its parameters.
#[derive(Clone, Copy, Debug)]
pub struct Growth<'a> {
    /// `use_thick`: 0 a distance in mm, 1 a share of the thickness, -1 each vertex's own share.
    pub use_thick: i32,
    pub nsurfaces: i32,
    /// `parms->mri_dtrans`: the shares, one value per vertex.
    pub shares: Option<&'a Mri>,
    /// `parms->mri_brain`, `parms->target_intensity`: a vertex that crosses the intensity stays there.
    pub brain: Option<&'a Mri>,
    pub target_intensity: f64,
    /// `parms->l_norm`, `parms->l_max_spring`.
    pub l_norm: f32,
    pub l_max_spring: f32,
    /// The vertices a label leaves out (FS-2059).
    pub outside: Option<&'a [bool]>,
}

/// The averaging of a gradient over the neighbours (`MRISaverageGradients`): the unripped
/// neighbours of each unripped vertex that has some, by place, and the reciprocal of their count
/// and one.
#[derive(Debug)]
struct Averages {
    ring: Ring,
    share: Vec<f32>,
    a: Vec<Lane>,
    b: Vec<Lane>,
}

impl Averages {
    fn of(lay: &Layout, rip: &[bool]) -> Averages {
        let mut ring = Ring {
            off: vec![0],
            nbr: Vec::with_capacity(lay.ring.nbr.len()),
        };
        let mut share = Vec::with_capacity(lay.len());
        for i in 0..lay.len() {
            let from = ring.nbr.len();
            if !rip[i] {
                ring.nbr
                    .extend(lay.ring.list(i).iter().filter(|&&u| !rip[u as usize]));
            }
            share.push(1.0 / (ring.nbr.len() - from + 1) as f32);
            ring.off.push(ring.nbr.len() as u32);
        }
        Averages {
            ring,
            share,
            a: Vec::new(),
            b: Vec::new(),
        }
    }

    /// `passes` passes over `d`.
    fn run(&mut self, d: &mut [P], passes: i32, threads: usize) {
        if passes <= 0 {
            return;
        }
        self.a.clear();
        self.a.extend(d.iter().map(|d| [d[0], d[1], d[2], 0.0]));
        self.b.resize(self.a.len(), [0.0; 4]);
        let ps = par::parts(threads, d.len());
        for _ in 0..passes {
            let (ring, share, from) = (&self.ring, &self.share, &self.a);
            par::run_parts(&ps, par::cut(&mut self.b, &ps), |lo, _, to| {
                for (i, t) in to.iter_mut().enumerate() {
                    let i = lo + i;
                    let l = ring.list(i);
                    let mut s = from[i];
                    if !l.is_empty() {
                        for &u in l {
                            let e = from[u as usize];
                            for k in 0..4 {
                                s[k] += e[k];
                            }
                        }
                        let r = share[i];
                        s = s.map(|x| x * r);
                    }
                    *t = s;
                }
            });
            std::mem::swap(&mut self.a, &mut self.b);
        }
        for (d, a) in d.iter_mut().zip(&self.a) {
            *d = [a[0], a[1], a[2]];
        }
    }
}

/// The surface in motion.
struct Growing<'a> {
    a: Growth<'a>,
    lay: Layout,
    m: Motion,
    nrm: Vec<P>,
    /// The vertices the spring leaves out.
    rim: Vec<bool>,
    target: Vec<P>,
    averages: Averages,
    /// Every step needs the surface's own metric properties and gradient.
    whole: bool,
    libm: Libm,
}

impl Growing<'_> {
    /// The metric properties at the columns' positions, as far as the step reads them (`area`: the
    /// surface's area too), or the surface's own with `whole`.
    fn metric(
        &mut self,
        g: &mut Globals,
        sg: &mut SurfGlobals,
        io: &mut Io,
        mris: &mut Mris,
        (area, whole): (bool, bool),
    ) -> Result<(), Fatal> {
        if !whole {
            let (lay, pos, rip) = (&self.lay, &self.m.pos, &self.m.rip);
            let unit = sg.unitize_normal_face != 0;
            if normals(lay, pos, rip, unit, &mut self.nrm, g.threads) {
                if !area {
                    return Ok(());
                }
                if let Some(a) = total_area(lay, pos, g.threads) {
                    mris.total_area = a;
                    return Ok(());
                }
            }
        }
        self.m.put_positions(mris, &self.lay, g.threads);
        compute_metric_properties(g, sg, io, mris)?;
        self.m.take_positions(mris, &self.lay, g.threads);
        self.read_normals(mris);
        Ok(())
    }

    fn read_normals(&mut self, mris: &Mris) {
        for (i, &v) in self.lay.vno.iter().enumerate() {
            let v = mris.vertex(v as usize);
            self.nrm[i] = [v.nx, v.ny, v.nz];
            self.rim[i] = v.border != 0 && v.neg == 0;
        }
    }

    fn cols(&self) -> Cols<'_> {
        Cols {
            pos: &self.m.pos,
            nrm: &self.nrm,
            rip: &self.m.rip,
            rim: &self.rim,
        }
    }

    /// The vertices whose step is too short to change their coordinates (in the last rounds nearly
    /// all: they are where they are drawn to) are left out of the step for speed: refused or not, a
    /// vertex that stays changes nothing (the program gives no momentum, so its step is not read
    /// again). Returns the vertices left out as they were.
    fn rest(&mut self, momentum: f32, dt: f32, threads: usize) -> Vec<bool> {
        let was = self.m.rip.clone();
        if momentum != 0.0 {
            return was;
        }
        let ps = par::parts(threads, was.len());
        let (pos, grad) = (&self.m.pos, &self.m.grad);
        par::run_parts(&ps, par::cut(&mut self.m.rip, &ps), |lo, _, rs| {
            for (i, r) in rs.iter_mut().enumerate() {
                let (x, d) = (pos[lo + i], grad[lo + i]);
                *r |= (0..3).all(|k| (x[k] + dt * d[k]).to_bits() == x[k].to_bits());
            }
        });
        was
    }

    /// The gradient into the surface, or back from it.
    fn put_gradient(&self, mris: &mut Mris) {
        for (&v, d) in self.lay.vno.iter().zip(&self.m.grad) {
            let v = mris.vertex_mut(v as usize);
            [v.dx, v.dy, v.dz] = *d;
        }
    }

    fn take_gradient(&mut self, mris: &Mris) {
        for (&v, d) in self.lay.vno.iter().zip(&mut self.m.grad) {
            let v = mris.vertex(v as usize);
            *d = [v.dx, v.dy, v.dz];
        }
    }

    /// The gradient before its averages: towards the target, then the other terms.
    #[allow(clippy::too_many_arguments)]
    fn gradient(
        &mut self,
        g: &mut Globals,
        sg: &mut SurfGlobals,
        io: &mut Io,
        dir: Option<&Path>,
        mris: &mut Mris,
        parms: &IntegrationParms,
        spacing: f32,
    ) -> Result<(), Fatal> {
        let l_loc = f64::from(parms.l_location);
        let l_spring = f64::from(parms.l_spring);
        let n = self.lay.len();
        let ps = par::parts(g.threads, n);
        let mut grad = std::mem::take(&mut self.m.grad);
        let columns_spring = !self.whole && !fzero(l_spring);
        let scale = if columns_spring {
            dxyz::spring_scale(mris)
        } else {
            1.0
        };
        let (c, target, ring) = (self.cols(), &self.target, &self.lay.ring);
        par::run_parts(&ps, par::cut(&mut grad, &ps), |lo, _, ds| {
            for (i, d) in ds.iter_mut().enumerate() {
                let i = lo + i;
                *d = [0.0; 3];
                if c.rip[i] {
                    continue;
                }
                if !fzero(l_loc) {
                    location(d, c.pos[i], target[i], l_loc, LOCATION_MOVE_LEN);
                }
                if columns_spring && !c.rim[i] {
                    let (mut s, k) = offsets(&c, ring.list(i), i);
                    if k > 0 {
                        s = s.map(|x| scale * x / k as f32);
                    }
                    for k in 0..3 {
                        d[k] += (f64::from(s[k]) * l_spring) as f32;
                    }
                }
            }
        });
        self.m.grad = grad;
        if self.whole {
            self.put_gradient(mris);
            self.other_terms(g, sg, io, dir, mris, parms, spacing)?;
            self.take_gradient(mris);
        }
        Ok(())
    }

    /// The terms after the target's, on the surface, in FreeSurfer's order (those whose weight
    /// `mris_expand` never sets are not called).
    #[allow(clippy::too_many_arguments)]
    fn other_terms(
        &mut self,
        g: &mut Globals,
        sg: &mut SurfGlobals,
        io: &mut Io,
        dir: Option<&Path>,
        mris: &mut Mris,
        parms: &IntegrationParms,
        spacing: f32,
    ) -> Result<(), Fatal> {
        let w = f64::from;
        if let Ok(d) = usize::try_from(g.gdiag_no)
            && d < self.lay.len()
        {
            self.location_line(io, mris, d, w(parms.l_location));
        }
        // (a vertex held at the target intensity: its pull stronger the farther from it)
        for vno in 0..self.lay.len() {
            let v = mris.vertex_mut(vno);
            if v.marked == 0 || v.ripflag != 0 {
                continue;
            }
            let mut k = (w(v.val) - self.a.target_intensity).abs() / 10.0;
            if k > 1.0 {
                k = if k < 10.0 { k } else { 10.0 };
                if vno as i32 == g.gdiag_no {
                    let _ = writeln!(
                        io.out,
                        "v {vno}, increasing weight of intensity term by {} (val={})",
                        f(k, 1),
                        f(w(v.val), 1)
                    );
                }
                v.dx = (w(v.dx) * k) as f32;
                v.dy = (w(v.dy) * k) as f32;
                v.dz = (w(v.dz) * k) as f32;
            }
        }
        dxyz::spring_term(g, io.out, mris, w(parms.l_spring));
        convexity_term(g, io.out, mris, w(parms.l_convex));
        dxyz::normalized_spring_term(g, io.out, mris, w(parms.l_spring_norm));
        dxyz::normal_spring_term(mris, w(parms.l_nspring));
        self.intersection_term(g, io, mris, spacing)?;
        quadratic_curvature_term(g, io, dir, mris, w(parms.l_curv))?;
        max_spring_term(g, io, mris, w(self.a.l_max_spring));
        dxyz::tangential_spring_term(mris, w(parms.l_tspring));
        angle_area_terms(g, io.out, mris, parms, sg.neg_area_k);
        Ok(())
    }

    /// The line of `Gdiag_no`'s target term.
    fn location_line(&self, io: &mut Io, mris: &Mris, vno: usize, l_loc: f64) {
        let v = mris.vertex(vno);
        if fzero(l_loc) || v.ripflag != 0 {
            return;
        }
        let (x, t) = ([v.x, v.y, v.z], [v.targx, v.targy, v.targz]);
        let (s, norm) = location(&mut [0.0; 3], x, t, l_loc, LOCATION_MOVE_LEN);
        let n = [v.nx, v.ny, v.nz].map(f64::from);
        let one = |x: f32| f(f64::from(x), 1);
        let _ = writeln!(
            io.out,
            "l_location: targ ({}, {}, {}), current ({}, {}, {}), del ({}, {}, {}), norm={}, dot={}",
            one(t[0]),
            one(t[1]),
            f(f64::from(t[2]), 0),
            one(x[0]),
            one(x[1]),
            one(x[2]),
            f(l_loc * s[0], 1),
            f(l_loc * s[1], 1),
            f(l_loc * s[2], 1),
            f(norm, 1),
            f(s[0] * n[0] + s[1] * n[1] + s[2] * n[2], 3)
        );
    }

    /// `mrisComputeSurfaceNormalIntersectionTerm(mris, mht, l_norm, 0.1)`: a vertex whose normal
    /// meets another face within a tenth of a millimetre pushed back along it, the harder the
    /// farther the face (its exponential grows with the distance).
    fn intersection_term(
        &self,
        g: &mut Globals,
        io: &mut Io,
        mris: &mut Mris,
        spacing: f32,
    ) -> Result<(), Fatal> {
        let l_norm = f64::from(self.a.l_norm);
        if fzero(l_norm) {
            return Ok(());
        }
        let mht = Mht::create_face_table_resolution(g, io.err, mris, CURRENT_VERTICES, spacing)?;
        let step = f64::from(mht.vres() / 2.0);
        for vno in 0..self.lay.len() {
            let v = mris.vertex(vno);
            if v.ripflag != 0 {
                continue;
            }
            let (x, n) = ([v.x, v.y, v.z], [v.nx, v.ny, v.nz]);
            let mut dist = 0.0f64;
            while dist < 2.0 * NORMAL_REACH {
                let mut d = dist;
                let hit =
                    direction_triangle_intersection(g, io, mris, x, n, &mht, &mut d, vno as i32)?;
                if hit != 0 && d < NORMAL_REACH {
                    let near = (NORMAL_REACH - d) / NORMAL_REACH;
                    let push = l_norm * self.libm.exp(1.0 / (20.0 * (1.0 - near)));
                    let scale = if MAX_SCALE < push { MAX_SCALE } else { push };
                    let s = n.map(|x| -scale * f64::from(x));
                    if vno as i32 == g.gdiag_no {
                        let _ = writeln!(
                            io.out,
                            "v {vno} surface self intersection at distance {}\n\t intersection scale {}, vector ({}, {}, {})",
                            f(d, 3),
                            f(scale, 2),
                            f(s[0], 2),
                            f(s[1], 2),
                            f(s[2], 2)
                        );
                    }
                    let v = mris.vertex_mut(vno);
                    v.dx = (f64::from(v.dx) + s[0]) as f32;
                    v.dy = (f64::from(v.dy) + s[1]) as f32;
                    v.dz = (f64::from(v.dz) + s[2]) as f32;
                    break;
                }
                dist += step;
            }
        }
        Ok(())
    }

    /// The vertices' targets for surface `surf_no`; a vertex without thickness is left out from
    /// here on.
    fn aim(
        &mut self,
        g: &mut Globals,
        io: &mut Io,
        mris: &mut Mris,
        pial: &[[f64; 3]],
        distance: f32,
        surf_no: i32,
    ) -> Result<(), Fatal> {
        let nsurf = self.a.nsurfaces as f32;
        for vno in 0..self.lay.len() {
            if mris.vertex(vno).ripflag != 0 {
                continue;
            }
            let mut distance = distance;
            if self.a.use_thick < 0
                && let Some(map) = self.a.shares
            {
                distance = mri_get_vox_val(g, io.err, map, vno as i32, 0, 0, 0, 0)?;
            }
            let v = mris.vertex_mut(vno);
            let o = [v.origx, v.origy, v.origz];
            let t: P = if self.a.use_thick != 0 {
                let p = pial.get(vno).copied().unwrap_or_default();
                let mut d: [f64; 3] = std::array::from_fn(|k| p[k] - f64::from(o[k]));
                let total = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
                if fzero(total) {
                    v.ripflag = 1;
                }
                let dist = f64::from((surf_no + 1) as f32 * distance) * total / f64::from(nsurf);
                d = d.map(|x| x / total);
                std::array::from_fn(|k| (f64::from(o[k]) + d[k] * dist) as f32)
            } else {
                // (the normals of the last step's start, for the surfaces after the first)
                let n = self.nrm[self.lay.at[vno] as usize];
                std::array::from_fn(|k| o[k] + n[k] * distance)
            };
            [v.targx, v.targy, v.targz] = t;
        }
        self.take_targets(mris);
        Ok(())
    }

    fn take_targets(&mut self, mris: &Mris) {
        self.target.clear();
        for (i, &v) in self.lay.vno.iter().enumerate() {
            let v = mris.vertex(v as usize);
            self.target.push([v.targx, v.targy, v.targz]);
            self.m.rip[i] = v.ripflag != 0;
        }
    }

    /// `mrisUpdateTargetLocations(mris, mri, target_intensity)`: a vertex that has crossed the
    /// intensity (its original position's value and its own on two sides of it, or its own below
    /// it), or left the volume, is marked and has its present place for its target; `val` its own
    /// value.
    fn hold(
        &mut self,
        g: &mut Globals,
        sg: &mut SurfGlobals,
        io: &mut Io,
        mris: &mut Mris,
        mri: &Mri,
    ) -> Result<(), Fatal> {
        let target = self.a.target_intensity;
        for vno in 0..self.lay.len() {
            let v = mris.vertex(vno);
            if v.ripflag != 0 {
                continue;
            }
            let (o, x) = ([v.origx, v.origy, v.origz], [v.x, v.y, v.z]);
            let mut read = |p: P| -> Result<([f64; 3], f64), Fatal> {
                let [r, a, s] = p.map(f64::from);
                let at = mris_surface_ras_to_voxel_cached(g, sg, io, mris, mri, r, a, s)?;
                let mut val = 0.0;
                sample_volume(g, io.err, mri, at[0], at[1], at[2], &mut val);
                Ok((at, val))
            };
            let (at0, val0) = read(o)?;
            let (at, val) = read(x)?;
            let v = mris.vertex_mut(vno);
            let diag = vno as i32 == g.gdiag_no;
            let three = |p: [f64; 3]| {
                let s = p.map(|x| f(x, 1));
                format!("({}, {}, {})", s[0], s[1], s[2])
            };
            if diag {
                let _ = writeln!(
                    io.out,
                    "v {vno}: orig {} = {}, current {} = {}, marked {}, ripped {}",
                    three(at0),
                    f(val0, 1),
                    three(at),
                    f(val, 1),
                    v.marked,
                    v.ripflag
                );
            }
            if (val0 > target && val < target)
                || (val0 < target && val > target)
                || val < target
                || index_not_in_volume(mri, at[0], at[1], at[2]) != 0
            {
                if v.marked == 0 {
                    if diag {
                        let _ = writeln!(
                            io.out,
                            "resetting target location from {} to {}",
                            three([v.targx, v.targy, v.targz].map(f64::from)),
                            three(x.map(f64::from))
                        );
                    }
                    [v.targx, v.targy, v.targz] = x;
                    v.marked = 1;
                    v.val2 = val0 as f32;
                }
                v.val = val as f32;
            }
        }
        self.take_targets(mris);
        Ok(())
    }
}

/// `mrisComputeMaxSpringTerm(mris, l_max_spring)`: each vertex drawn towards its farthest 1-hop
/// neighbour (ripped ones too, the last of equals) by `l_max_spring` times the whole way, scaled as
/// the spring term; the marks replaced by the third ones (`MRIScopyMarked3ToMarked`, FreeSurfer's
/// own side effect).
fn max_spring_term(g: &Globals, io: &mut Io, mris: &mut Mris, weight: f64) {
    if fzero(weight) {
        return;
    }
    let scale = if mris.patch != 0 {
        weight as f32
    } else {
        (weight * f64::from((mris.orig_area / mris.total_area).sqrt())) as f32
    };
    for vno in 0..usize::try_from(mris.nvertices).unwrap_or(0) {
        let v = mris.vertex(vno);
        if v.ripflag != 0 {
            continue;
        }
        let x = [v.x, v.y, v.z];
        let vt = mris.topology(vno);
        let list = &vt.v.as_deref().unwrap_or(&[])[..usize::try_from(vt.vnum).unwrap_or(0)];
        let (mut far, mut longest) = ([0.0f32; 3], 0.0f32);
        for &u in list {
            let u = mris.vertex(u as usize);
            let d = [u.x - x[0], u.y - x[1], u.z - x[2]];
            let dist = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
            if dist >= longest {
                (far, longest) = (d, dist);
            }
        }
        let d = far.map(|x| x * scale);
        let v = mris.vertex_mut(vno);
        v.dx += d[0];
        v.dy += d[1];
        v.dz += d[2];
        if vno as i32 == g.gdiag_no {
            let s = d.map(|x| f(f64::from(x), 3));
            let _ = writeln!(
                io.out,
                "v {vno} spring max term:     ({}, {}, {})",
                s[0], s[1], s[2]
            );
        }
    }
    copy_marked3_to_marked(mris);
}

/// The environment's words and the diagnostics that make every step need the surface's own metric
/// properties.
fn plain(g: &Globals, io: &Io, mris: &Mris) -> bool {
    let words = [
        "FS_FASTER_MP",
        "FREESURFER_OLD_MRIScomputeMetricProperties",
        "FREESURFER_NEW_MRIScomputeMetricProperties",
    ];
    mris.status == MrisStatus::SURFACE
        && g.gdiag_no < 0
        && words.iter().all(|v| io.env.get(v).is_none())
}

/// The count of rounds of averages and the steps of each, with what FreeSurfer makes of no averages
/// or no target weight.
fn schedule(
    g: &mut Globals,
    io: &mut Io,
    distance: f32,
    parms: &IntegrationParms,
    a: &Growth,
) -> (i32, i32) {
    let lg = |x: i32| larmorx_core::math::log2(f64::from(x));
    let rounds = lg(parms.n_averages) - lg(parms.min_averages.wrapping_add(1)) + 2.0;
    let fix = g.notices.fix();
    let mut nrounds = double_to_int_x86(rounds);
    if !rounds.is_finite() {
        g.notices.add(
            &FS_2060,
            "MRISexpandSurface: no averages: FreeSurfer's count of rounds is the logarithm of 0 (-2147483648)",
        );
        if fix {
            nrounds = 1;
        }
    }
    let _ = writeln!(io.out, "nrounds = {nrounds}");
    let num = f64::from(distance.abs() * 2.0);
    let ratio = if a.use_thick != 0 {
        num / (f64::from(a.nsurfaces) * parms.dt * MAX_EXP_MM)
    } else {
        num / (f64::from(parms.l_location * nrounds as f32 * a.nsurfaces as f32)
            * parms.dt
            * MAX_EXP_MM)
    };
    if ratio.is_finite() {
        return (nrounds, nint(g, ratio));
    }
    if a.nsurfaces != 0 {
        g.notices.add(
            &FS_1536,
            "MRISexpandSurface: no target weight or no time step: its step count is not a number; no expansion step (FreeSurfer: -2147483648)",
        );
    }
    (nrounds, if fix { 0 } else { nint(g, ratio) })
}

/// `MRISexpandSurface(mris, distance, parms, use_thick, nsurfaces)`: the surface expanded by
/// `distance` mm along its normals, or by that share of its thickness (or `shares`' at each vertex)
/// towards the pial position the thickness functional gives each vertex, in `nsurfaces` equal parts
/// (each written as `<lh|rh>.<base name><number %03d>` when there are several, the start as 000).
///
/// Rounds of averages from `n_averages` halved down to `min_averages`, each of the same count of
/// steps (`2 distance / (nsurfaces dt 0.1)`, over the rounds and the target's weight too for a
/// distance in mm); the spring's weight times `sqrt(min_averages / n_averages)`, so 0 with the
/// program's own 16 and 0. After each surface `smooth_averages` passes of the positions'
/// smoothing.
#[allow(clippy::too_many_arguments)]
pub fn grow_surface(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    dir: Option<&Path>,
    mris: &mut Mris,
    distance: f32,
    parms: &mut IntegrationParms,
    a: &Growth,
) -> Result<(), Fatal> {
    let orig_start_t = parms.start_t;
    // (FreeSurfer prints the map's address in memory)
    let _ = writeln!(
        io.out,
        "MRISexpandSurface, use_thick {}, mri_dtrans {}",
        a.use_thick,
        i32::from(a.shares.is_some())
    );
    let l_spring_orig = f64::from(parms.l_spring);
    let dwrite = g.gdiag & DIAG_WRITE != 0;
    if g.gdiag & DIAG_SHOW != 0 {
        let first = !parms.log_first_done;
        parms.log_first_done = true;
        log_integration_parms(g, io.env, &mut *io.err, mris, parms, first);
    }
    if dwrite {
        log_parms_fp(g, io, mris, parms);
        log_status(g, sg, io, mris, parms, true, 0.0, -1.0)?;
    }
    if g.gdiag & DIAG_SHOW != 0 {
        let mut sink = std::io::sink();
        let mut to_out = Io {
            out: &mut sink,
            err: &mut *io.out,
            env: io.env,
        };
        log_status(g, sg, &mut to_out, mris, parms, false, 0.0, -1.0)?;
    }
    // `mris->hemisphere == LEFT_HEMISPHERE ? "lh" : "rh"`
    let hemi = if mris.hemisphere == 0 { "lh" } else { "rh" };
    let base = parms.base_name.clone();
    let name =
        |io: &mut Io, n: i32, line: i32| bounded(io.err, format!("{hemi}.{base}{n:03}"), F, line);
    if a.nsurfaces > 1 {
        let bare = parms.smooth_averages > 0 && a.use_thick == 0;
        if bare {
            g.notices.add(
                &FS_2068,
                "several surfaces smoothed without a share of the thickness: FreeSurfer smooths white and pial positions it never read, all 0, and starts from them",
            );
        }
        if bare && g.notices.fix() {
            let _ = writeln!(
                io.out,
                "smoothing vertex locations {} times",
                parms.smooth_averages
            );
            average_vertex_positions(g, io, mris, parms.smooth_averages)?;
        } else if parms.smooth_averages > 0 {
            restore_vertex_positions(g, io, mris, PIAL_VERTICES)?;
            average_vertex_positions(g, io, mris, parms.smooth_averages)?;
            save_vertex_positions(g, io, mris, PIAL_VERTICES)?;
            let _ = writeln!(
                io.out,
                "smoothing vertex locations {} times",
                parms.smooth_averages
            );
            restore_vertex_positions(g, io, mris, WHITE_VERTICES)?;
            average_vertex_positions(g, io, mris, parms.smooth_averages)?;
            save_vertex_positions(g, io, mris, ORIGINAL_VERTICES)?;
            save_vertex_positions(g, io, mris, WHITE_VERTICES)?;
        }
        let fname = name(io, 0, 2100);
        let _ = writeln!(io.out, "writing expanded surface to {fname}...");
        readwrite::write(g, io, dir, mris, &fname)?;
    }
    if a.use_thick != 0 {
        rip_zero_thickness_regions(mris);
    }
    save_vertex_positions(g, io, mris, ORIGINAL_VERTICES)?;
    let mut pial: Vec<[f64; 3]> = Vec::new();
    if a.use_thick != 0 {
        let mut thick = IntegrationParms {
            dt: 0.2,
            momentum: 0.5,
            l_nlarea: 1.0,
            tol: 1e-1,
            l_thick_parallel: 1.0,
            remove_neg: 1,
            ..Default::default()
        };
        look_for_icosahedron(g, sg, io, dir)?;
        if a.outside.is_some() && g.notices.fix() {
            // (FS-2059: the lines are made on the whole surface, as without a label; the label's marks
            // come back after them)
            unrip(mris);
        }
        restore_vertex_positions(g, io, mris, CANONICAL_VERTICES)?;
        thick.log_first_done = parms.log_first_done;
        minimize_thickness_functional(g, sg, io, dir, mris, &mut thick)?;
        parms.log_first_done = thick.log_first_done;
        pial = (0..usize::try_from(mris.nvertices).unwrap_or(0))
            .map(|v| {
                let v = mris.vertex(v);
                // (a vertex left out keeps the 0 its place was made with)
                if v.ripflag != 0 {
                    [0.0; 3]
                } else {
                    [v.tx, v.ty, v.tz].map(f64::from)
                }
            })
            .collect();
        restore_vertex_positions(g, io, mris, WHITE_VERTICES)?;
        save_vertex_positions(g, io, mris, ORIGINAL_VERTICES)?;
        if let Some(outside) = a.outside {
            g.notices.add(
                &FS_2059,
                "a label with -thickness (or -tmap): FreeSurfer's thickness functional takes the marks outside the label back, and the whole surface is expanded",
            );
            if g.notices.fix() {
                for (vno, &o) in outside.iter().enumerate() {
                    if o {
                        mris.vertex_mut(vno).ripflag = 1;
                    }
                }
            }
        }
    }
    if parms.write_iterations > 0 && dwrite && parms.start_t == 0 {
        write_snapshot(g, io, dir, mris, parms, 0)?;
    }
    clear_momentum(mris);
    let (nrounds, niter) = schedule(g, io, distance, parms, a);
    let diag = usize::try_from(g.gdiag_no)
        .ok()
        .filter(|&d| d < usize::try_from(mris.nvertices).unwrap_or(0));
    if let Some(d) = diag {
        let _ = if a.use_thick != 0 {
            let t = mris.vertex(d).curv;
            writeln!(
                io.out,
                "v {d}: thickness={}, moving outwards {}mm",
                f(f64::from(t), 2),
                f(f64::from(t * distance), 2)
            )
        } else {
            writeln!(
                io.out,
                "v {d}: moving outwards {}mm",
                f(f64::from(distance), 2)
            )
        };
    }
    let Some(lay) = Layout::of(mris) else {
        log::error_exit(
            g,
            io.err,
            ERROR_BADPARM,
            "MRISexpandSurface: a surface with incomplete lists",
        )?;
        return Ok(());
    };
    let w = |x: f32| !fzero(f64::from(x));
    let hold = a.brain.filter(|_| a.target_intensity >= 0.0);
    let m = Motion::of(mris, &lay);
    let mut s = Growing {
        a: *a,
        nrm: vec![[0.0; 3]; lay.len()],
        rim: vec![false; lay.len()],
        target: Vec::new(),
        averages: Averages::of(&lay, &m.rip),
        whole: !plain(g, io, mris)
            || hold.is_some()
            || w(parms.l_convex)
            || w(parms.l_spring_norm)
            || w(parms.l_nspring)
            || w(a.l_norm)
            || w(parms.l_curv)
            || w(a.l_max_spring)
            || w(parms.l_tspring)
            || w(parms.l_angle),
        libm: Libm::quiet(g.mode()),
        m,
        lay,
    };
    s.read_normals(mris);
    let mut stepper = Stepper::new(false);
    sg.mp_retain();
    for surf_no in 0..a.nsurfaces {
        s.aim(g, io, mris, &pial, distance, surf_no)?;
        s.averages = Averages::of(&s.lay, &s.m.rip);
        if let Some(d) = diag {
            let v = mris.vertex(d);
            let one = |x: f32| f(f64::from(x), 1);
            let _ = writeln!(
                io.out,
                "v{d}, target - {} {} {}",
                one(v.targx),
                one(v.targy),
                one(v.targz)
            );
        }
        if dwrite {
            write_targets(g, io, dir, mris, &parms.base_name, surf_no)?;
        }
        let mut avgs = parms.n_averages;
        while avgs >= parms.min_averages {
            // (x86-64's NaN for 0 / 0 and for a negative root: its sign is printed)
            let q = sse::div(parms.min_averages as f32, parms.n_averages as f32);
            let factor = if q.is_nan() && g.notices.fix() {
                1.0
            } else {
                sse::sqrt(q)
            };
            parms.l_spring = sse::mul64(l_spring_orig, f64::from(factor)) as f32;
            let _ = writeln!(
                io.out,
                "***************** integrating with averages = {avgs}, niter = {niter}, l_spring = {} ***********************",
                f(f64::from(parms.l_spring), 3)
            );
            let end = parms.start_t.wrapping_add(niter);
            if niter < 0 && end > parms.start_t {
                let msg = format!(
                    "MRISexpandSurface: FreeSurfer 8.2.0 runs {} steps here (its start time wrapped to {}); not reproduced (larmorx)",
                    i64::from(end) - i64::from(parms.start_t),
                    parms.start_t
                );
                log::error_exit(g, io.err, ERROR_BADPARM, &msg)?;
            }
            let area = w(parms.l_spring);
            // (the last step of a surface: what is written with it, its centre in a GIFTI file, is the
            // metric properties')
            let last_round = avgs == 0 || avgs / 2 < parms.min_averages;
            for n in parms.start_t..end.max(parms.start_t) {
                let _ = write!(
                    io.out,
                    "\rstep {} of {}     ",
                    n.wrapping_add(1)
                        .wrapping_sub(surf_no.wrapping_mul(niter).wrapping_mul(nrounds)),
                    orig_start_t.wrapping_add(nrounds.wrapping_mul(niter))
                );
                if g.gdiag_no >= 0 {
                    let _ = writeln!(io.out);
                }
                let _ = io.out.flush();
                let whole = s.whole || (last_round && n + 1 == end);
                s.metric(g, sg, io, mris, (area, whole))?;
                let spacing = spacing::mean(&s.cols(), &s.lay, g.threads) as f32;
                stepper.set_resolution(spacing);
                stepper.begin();
                if let Some(mri) = hold {
                    s.hold(g, sg, io, mris, mri)?;
                }
                s.gradient(g, sg, io, dir, mris, parms, spacing)?;
                average(g, sg, io, mris, &mut s, avgs);
                let (momentum, dt) = (parms.momentum as f32, parms.dt as f32);
                let moving = s.rest(momentum, dt, g.threads);
                stepper.step(
                    g,
                    io,
                    mris,
                    &s.lay,
                    &mut s.m,
                    momentum,
                    dt,
                    MAX_EXP_MM as f32,
                )?;
                s.m.rip = moving;
                if parms.write_iterations > 0 && (n + 1) % parms.write_iterations == 0 && dwrite {
                    s.m.write(mris, &s.lay, g.threads);
                    write_snapshot(g, io, dir, mris, parms, n + 1)?;
                }
            }
            parms.start_t = end;
            if avgs == 0 {
                break;
            }
            avgs /= 2;
        }
        s.m.write(mris, &s.lay, g.threads);
        if parms.smooth_averages > 0 {
            let _ = writeln!(
                io.out,
                "\nsmoothing vertex locations {} times",
                parms.smooth_averages
            );
            average_vertex_positions(g, io, mris, parms.smooth_averages)?;
            s.m.take_positions(mris, &s.lay, g.threads);
        } else {
            let _ = writeln!(io.out);
        }
        let fname = name(io, surf_no.wrapping_add(1), 2394);
        if a.nsurfaces > 1 {
            let _ = writeln!(io.out, "writing expanded surface to {fname}...");
            readwrite::write(g, io, dir, mris, &fname)?;
        }
    }
    sg.mp_release();
    Ok(())
}

/// `$FREESURFER_HOME/lib/bem/ic7.tri`, which FreeSurfer reads here, scales and never uses: with
/// `reproduce` the end its absence gives; by default it is not asked for (FS-2057).
fn look_for_icosahedron(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    dir: Option<&Path>,
) -> Result<(), Fatal> {
    let home = io
        .env
        .get("FREESURFER_HOME")
        .map(|h| h.to_string_lossy().into_owned());
    let name = home.map(|h| bounded(io.err, format!("{h}/lib/bem/ic7.tri"), F, 2145));
    if name
        .as_ref()
        .is_some_and(|n| std::fs::File::open(resolve(dir, n)).is_ok())
    {
        return Ok(());
    }
    if g.notices.fix() {
        return Ok(());
    }
    g.notices.add(
        &FS_2057,
        "MRISexpandSurface: FreeSurfer's icosahedron (lib/bem/ic7.tri), which nothing uses, is not there",
    );
    let Some(name) = name else {
        log::error_exit(
            g,
            io.err,
            ERROR_BADPARM,
            "(null): FREESURFER_HOME not defined in environment",
        )?;
        return Ok(());
    };
    if readwrite::read(g, sg, io, dir, &name, true)?.is_none() {
        let msg = format!("{}: could not open surface file {name}", g.progname);
        log::error_exit(g, io.err, ERROR_NOFILE, &msg)?;
    }
    Ok(())
}

/// `MRISaverageGradients(mris, avgs)` on the columns, with `Gdiag_no`'s line.
fn average(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    mris: &mut Mris,
    s: &mut Growing,
    avgs: i32,
) {
    if g.gdiag_no >= 0 {
        s.put_gradient(mris);
        larmorx_freesurfer_surf::props7::average_gradients(g, sg, io, mris, avgs);
        s.take_gradient(mris);
        return;
    }
    let mut grad = std::mem::take(&mut s.m.grad);
    s.averages.run(&mut grad, avgs, g.threads);
    s.m.grad = grad;
}

/// With `DIAG_WRITE`: how far each vertex is from its target (`<base>.target_dist.<n>.mgz`), and
/// the targets as a surface (`<base>.targets.<n>`).
fn write_targets(
    g: &mut Globals,
    io: &mut Io,
    dir: Option<&Path>,
    mris: &mut Mris,
    base: &str,
    surf_no: i32,
) -> Result<(), Fatal> {
    for vno in 0..usize::try_from(mris.nvertices).unwrap_or(0) {
        let v = mris.vertex_mut(vno);
        let d = [v.x - v.targx, v.y - v.targy, v.z - v.targz];
        v.d = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
    }
    let fname = bounded(io.err, format!("{base}.target_dist.{surf_no}.mgz"), F, 2297);
    let _ = writeln!(io.out, "writing target surface distances to {fname}");
    write_d(g, io, dir, mris, &fname)?;
    let fname = bounded(io.err, format!("{base}.targets.{surf_no}"), F, 2303);
    let _ = writeln!(io.out, "writing target surface to {fname}");
    save_vertex_positions(g, io, mris, TMP_VERTICES)?;
    restore_vertex_positions(g, io, mris, TARGET_VERTICES)?;
    readwrite::write(g, io, dir, mris, &fname)?;
    restore_vertex_positions(g, io, mris, TMP_VERTICES)?;
    Ok(())
}
