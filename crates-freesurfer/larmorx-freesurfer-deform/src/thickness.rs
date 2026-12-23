// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The thickness functional (relay 6 of track G, for `mris_expand -thickness`; queue item 3.5-24):
//! where on the pial surface each white vertex's line ends (`utils/mrisurf_integrate.cpp` lines
//! 2139-2271, `MRISminimizeThicknessFunctional`), found by moving the vertices over the sphere until
//! neighbouring lines run parallel (`utils/mrisurf_sseTerms.cpp` 588-647,
//! `ThicknessParallelEnergy`; `utils/mrisurf_compute_dxyz.cpp` 4260-4357,
//! `mrisComputeThicknessParallelTerm`; `utils/mrisurf_metricProperties_slow.h` 846-1027,
//! `mrisSampleParallelEnergy`, `mrisSampleParallelEnergyAtVertex`, `MRISsampleFaceCoordsCanonical`)
//! while the faces keep their areas: [`minimize_thickness_functional`].
//!
//! The sphere is searched for the face a point falls in through FreeSurfer's hash table; the pial
//! position there is the face's corners' weighted by the point's barycentric coordinates. A vertex's
//! line runs from its white position to that point; its energy is the mean, over itself and its
//! neighbours, of how far each one's line is from being parallel to those around it.
//!
//! Speed (larmorx's arrangement, the same bits): FreeSurfer works every line around a vertex out
//! again for each place it tries the vertex at (about 49 of them); only the vertex's own line
//! changes, so here every line is made once and that one replaced; the vertices are evaluated on the
//! run's threads and summed in the order of their numbers.
//!
//! The weights a caller may set are the ones FreeSurfer's callers of version 8.2.0's `mris_expand`
//! set: the lines' parallelism and the nonlinear area term.

use std::io::Write;
use std::path::Path;

use larmorx_core::defects::{FS_2058, FS_2066, FS_2067, Notices};
use larmorx_freesurfer_core::cstd::{fmt_f, format_double};
use larmorx_freesurfer_core::diag::{self, DIAG_SHOW, DIAG_WRITE};
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::{self, ERROR_BADPARM, Fatal};
use larmorx_freesurfer_core::matrix::{Matrix, matrix_multiply};
use larmorx_freesurfer_core::matrix_ops::{fzero, matrix_inverse, matrix_transpose};
use larmorx_freesurfer_core::sse::{add64, div64, mul64, sqrt64, sub64};
use larmorx_freesurfer_surf::aaa::SurfGlobals;
use larmorx_freesurfer_surf::base::project_point_onto_sphere;
use larmorx_freesurfer_surf::basemisc::restore_rip_flags;
use larmorx_freesurfer_surf::coords::Io;
use larmorx_freesurfer_surf::mht::Mht;
use larmorx_freesurfer_surf::mris::Mris;
use larmorx_freesurfer_surf::props2::face_barycentric_coords_raw;
use larmorx_freesurfer_surf::props3::compute_surface_normals;
use larmorx_freesurfer_surf::views::{CANONICAL_VERTICES, PIAL_VERTICES, WHITE_VERTICES};
use larmorx_freesurfer_surf::{metric, mp, par, positions, props, props6, valmarks};

use crate::areaterms::{angle_area_terms, nonlinear_area_sse};
use crate::integrate::{IPFLAG_NOSCALE_TOL, ensure_log, log_parms_fp};
use crate::layout::Layout;
use crate::linemin::apply_gradient;
use crate::parms::{IntegrationParms, log_integration_parms};
use crate::project::project_surface;
use crate::spherefaces::Finder;
use crate::sse::{energy_area_scale, log_sse};
use crate::timestep::remove_overlap_with_smoothing;

/// `D_DIST` (`include/mrisurf_base.h`): the step of the derivatives, in mean distances between
/// neighbours.
const D_DIST: f64 = 0.1;
/// `navgs` of `MRISminimizeThicknessFunctional`: the averages of the two surfaces' normals.
const NORMAL_AVERAGES: i32 = 5;
/// `PROJECT_ELLIPSOID`.
const PROJECT_ELLIPSOID: i32 = 1;
/// `MAX_MM`, `MIN_MM` (`include/mrisurf_base.h`): the longest and shortest mean step tried.
const MAX_MM: f32 = 122.0 / 10.0;
const MIN_MM: f64 = 0.001;
/// The status of a process ended by `SIGSEGV`, as a shell reports it.
const SEGFAULT: i32 = 139;
/// `MAX_SMALL`, `TOTAL_SMALL`.
const MAX_SMALL: i32 = 50000;
const TOTAL_SMALL: f64 = 15000.0;

type P = [f32; 3];

fn f(x: f64, p: usize) -> String {
    fmt_f(x, 2, p)
}

/// `%f`.
fn ff(x: f64) -> String {
    format_double("%f", x).unwrap_or_default()
}

/// What one thread evaluates with: its own globals (their notices joined afterwards) and messages.
struct Worker {
    g: Globals,
    err: Vec<u8>,
}

impl Worker {
    fn new(g: &Globals) -> Worker {
        let mut g = g.clone();
        g.notices = Notices::new(g.notices.mode());
        Worker { g, err: Vec::new() }
    }
}

/// The parts' answers, their notices and messages joined in order; the first part's end that ended.
fn join<R>(
    g: &mut Globals,
    io: &mut Io,
    parts: Vec<(Worker, Result<R, Fatal>)>,
) -> Result<Vec<R>, Fatal> {
    let mut out = Vec::with_capacity(parts.len());
    for (w, r) in parts {
        g.notices.extend(w.g.notices.into_vec());
        let _ = io.err.write_all(&w.err);
        out.push(r?);
    }
    Ok(out)
}

/// How far two unit vectors are from parallel: `sqrt((1 - a.b)^2)`, in `float`.
#[inline]
fn apart(a: P, b: P) -> f32 {
    let e = 1.0 - (a[0] * b[0] + a[1] * b[1] + a[2] * b[2]);
    (e * e).sqrt()
}

/// The lines from the white to the pial surface, by the vertices' places ([`Layout`]).
struct Lines {
    lay: Layout,
    mht: Mht,
    /// Its searches made fast.
    finder: Option<Finder>,
    white: Vec<P>,
    /// The sphere's (canonical) and the pial positions.
    sphere: Vec<P>,
    pial: Vec<P>,
    rip: Vec<bool>,
    /// The axes of each vertex's tangent plane.
    e1: Vec<P>,
    e2: Vec<P>,
    /// Where each vertex is on the sphere now, its face there, and its line's direction (`None`
    /// for one without length).
    pos: Vec<P>,
    fno: Vec<i32>,
    line: Vec<Option<P>>,
}

/// One evaluation of the gradient, for the diagnostic vertex's line.
#[derive(Clone, Copy, Default)]
struct Term {
    d: P,
    e0: f32,
    e1: f32,
    de: [f32; 2],
}

impl Lines {
    fn of(mris: &Mris, mht: Mht, finder: Option<Finder>) -> Option<Lines> {
        let lay = Layout::of(mris)?;
        let vs = || lay.vno.iter().map(|&v| mris.vertex(v as usize));
        let n = lay.len();
        Some(Lines {
            white: vs().map(|v| [v.whitex, v.whitey, v.whitez]).collect(),
            sphere: vs().map(|v| [v.cx, v.cy, v.cz]).collect(),
            pial: vs().map(|v| [v.pialx, v.pialy, v.pialz]).collect(),
            rip: vs().map(|v| v.ripflag != 0).collect(),
            e1: vs().map(|v| [v.e1x, v.e1y, v.e1z]).collect(),
            e2: vs().map(|v| [v.e2x, v.e2y, v.e2z]).collect(),
            pos: vec![[0.0; 3]; n],
            fno: vec![-1; n],
            line: vec![None; n],
            lay,
            mht,
            finder,
        })
    }

    /// The face of the point `p` of the sphere: the closest one it falls in within `mm` and as many
    /// shells of the table, else the closest of all, with `false`. `hint`: a face it may well be
    /// (-1: none known).
    fn face(
        &self,
        w: &mut Worker,
        mris: &Mris,
        p: P,
        mm: i32,
        hint: i32,
    ) -> Result<(i32, bool), Fatal> {
        if let Some(fno) = self.finder.as_ref().and_then(|f| f.find(p, hint)) {
            return Ok((fno, true));
        }
        let q = p.map(f64::from);
        let near = f64::from(mm);
        let (fno, _) = self
            .mht
            .find_closest_face_generic(&mut w.g, &mut w.err, mris, q, near, mm, 1)?;
        if fno >= 0 {
            return Ok((fno, true));
        }
        let (fno, _) = self
            .mht
            .find_closest_face_generic(&mut w.g, &mut w.err, mris, q, 1000.0, -1, -1)?;
        if fno < 0 {
            // (FreeSurfer reads the face before the first one)
            w.g.notices.add(
                &FS_2066,
                "the thickness functional: no face of the sphere within a metre of a vertex: FreeSurfer reads memory before the faces and crashes",
            );
            if w.g.notices.reproduce() {
                return Err(Fatal::Exit(SEGFAULT));
            }
            let _ = w
                .err
                .write_all(b"the thickness functional: no face of the sphere near a vertex\n");
            return Err(Fatal::Exit(1));
        }
        Ok((fno, false))
    }

    /// The barycentric coordinates of `p` in the face `fno` of the sphere, and what
    /// `face_barycentric_coords` returns.
    fn weights(&self, w: &mut Worker, fno: i32, p: P) -> (i32, [f64; 3]) {
        if let Some((inside, l)) = self.finder.as_ref().and_then(|f| f.weights(fno, p)) {
            return (if inside { 0 } else { -1 }, l);
        }
        let [a, b, c] = self.corners(fno).map(|u| self.sphere[u].map(f64::from));
        face_barycentric_coords_raw(&mut w.g, a, b, c, p.map(f64::from))
    }

    fn corners(&self, fno: i32) -> [usize; 3] {
        self.lay.corners[self.lay.face_at[fno as usize] as usize].map(|u| u as usize)
    }

    /// The direction of the line from the white position of the vertex at place `v` to the pial
    /// position of the point `p` of the face `fno` of the sphere (`MRISsampleFaceCoords`).
    fn direction(&self, w: &mut Worker, v: usize, p: P, fno: i32) -> Option<P> {
        let (ret, mut l) = self.weights(w, fno, p);
        if ret < 0 {
            l = [1.0 / 3.0; 3];
        }
        let end = blend(self.corners(fno).map(|u| self.pial[u]), l);
        let o = self.white[v];
        let d = [end[0] - o[0], end[1] - o[1], end[2] - o[2]];
        let len = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
        if len.abs() < f32::EPSILON {
            return None;
        }
        Some(d.map(|x| x / len))
    }

    /// `mrisAssignFaces`: every unripped vertex put on the sphere, its face found, its line made.
    fn assign(&mut self, g: &mut Globals, io: &mut Io, mris: &mut Mris) -> Result<(), Fatal> {
        let radius = mris.radius as f32;
        let n = self.lay.len();
        let ps = par::parts(g.threads, n);
        let mut pos = std::mem::take(&mut self.pos);
        let mut fno = std::mem::take(&mut self.fno);
        let mut line = std::mem::take(&mut self.line);
        let items: Vec<_> = par::cut(&mut pos, &ps)
            .into_iter()
            .zip(par::cut(&mut fno, &ps))
            .zip(par::cut(&mut line, &ps))
            .map(|x| (x, Worker::new(g)))
            .collect();
        let (me, m) = (&*self, &*mris);
        let done = par::run_parts(&ps, items, |lo, _, (((pos, fno), line), mut w)| {
            let mut all = || {
                for i in 0..pos.len() {
                    let v = m.vertex(me.lay.vno[lo + i] as usize);
                    pos[i] = [v.x, v.y, v.z];
                    if me.rip[lo + i] {
                        continue;
                    }
                    let (x, y, z) = project_point_onto_sphere(v.x, v.y, v.z, radius);
                    pos[i] = [x, y, z];
                    fno[i] = me.face(&mut w, m, pos[i], 8, fno[i])?.0;
                    line[i] = me.direction(&mut w, lo + i, pos[i], fno[i]);
                }
                Ok(())
            };
            let r = all();
            (w, r)
        });
        (self.pos, self.fno, self.line) = (pos, fno, line);
        join(g, io, done)?;
        for (i, &v) in self.lay.vno.iter().enumerate() {
            if !self.rip[i] {
                let v = mris.vertex_mut(v as usize);
                [v.x, v.y, v.z] = self.pos[i];
                v.fno = self.fno[i];
            }
        }
        Ok(())
    }

    /// `mrisSampleParallelEnergyAtVertex`: the mean of how far the lines of `u`'s unripped
    /// neighbours are from parallel to its own, with the line of `v` being `moved`.
    #[inline]
    fn at_vertex(&self, u: usize, v: usize, moved: Option<P>) -> f32 {
        let own = if u == v { moved } else { self.line[u] };
        let Some(own) = own else {
            return 0.0;
        };
        let mut sum = 0.0f64;
        let mut num = 0i32;
        for &k in self.lay.ring.list(u) {
            let k = k as usize;
            if self.rip[k] {
                continue;
            }
            if let Some(d) = if k == v { moved } else { self.line[k] } {
                sum += f64::from(apart(own, d));
                num += 1;
            }
        }
        if num > 0 {
            sum /= f64::from(num);
        }
        sum as f32
    }

    /// `mrisSampleParallelEnergy`: the mean energy of `v` and its unripped neighbours with `v` at
    /// the point `c` put on the sphere.
    fn energy(
        &self,
        w: &mut Worker,
        mris: &Mris,
        v: usize,
        c: P,
        radius: f32,
    ) -> Result<f32, Fatal> {
        let (x, y, z) = project_point_onto_sphere(c[0], c[1], c[2], radius);
        let c = [x, y, z];
        let (fno, _) = self.face(w, mris, c, 4, self.fno[v])?;
        let moved = self.direction(w, v, c, fno);
        let mut sum = f64::from(self.at_vertex(v, v, moved));
        let mut num = 1i32;
        for &u in self.lay.ring.list(v) {
            let u = u as usize;
            if self.rip[u] {
                continue;
            }
            sum += f64::from(self.at_vertex(u, v, moved));
            num += 1;
        }
        Ok((sum / f64::from(num)) as f32)
    }

    /// `f` of every unripped vertex by place, on the run's threads.
    fn each<T: Clone + Default + Send>(
        &self,
        g: &mut Globals,
        io: &mut Io,
        f: impl Fn(&mut Worker, usize) -> Result<T, Fatal> + Sync,
    ) -> Result<Vec<T>, Fatal> {
        let n = self.lay.len();
        let mut out = vec![T::default(); n];
        let ps = par::parts(g.threads, n);
        let items: Vec<_> = par::cut(&mut out, &ps)
            .into_iter()
            .map(|o| (o, Worker::new(g)))
            .collect();
        let done = par::run_parts(&ps, items, |lo, _, (out, mut w)| {
            let mut all = || {
                for (i, o) in out.iter_mut().enumerate() {
                    if !self.rip[lo + i] {
                        *o = f(&mut w, lo + i)?;
                    }
                }
                Ok(())
            };
            let r = all();
            (w, r)
        });
        join(g, io, done)?;
        Ok(out)
    }

    /// `SseTerms_MRIS::ThicknessParallelEnergy`: half the sum of the vertices' energies.
    fn parallel_energy(
        &mut self,
        g: &mut Globals,
        io: &mut Io,
        mris: &mut Mris,
    ) -> Result<f64, Fatal> {
        self.assign(g, io, mris)?;
        let radius = mris.radius as f32;
        let (me, m) = (&*self, &*mris);
        let e = me.each(g, io, |w, i| me.energy(w, m, i, me.pos[i], radius))?;
        let mut sum = 0.0f64;
        for (vno, &i) in self.lay.at.iter().enumerate() {
            let i = i as usize;
            if self.rip[i] {
                continue;
            }
            sum += f64::from(e[i]);
            if vno as i32 == g.gdiag_no {
                let _ = writeln!(
                    io.out,
                    "E_parallel: vno = {vno}, E = {}",
                    ff(f64::from(e[i]))
                );
            }
        }
        Ok(sum / 2.0)
    }

    /// `mrisComputeThicknessParallelTerm`: down the energy's slope in each vertex's tangent plane
    /// (its derivatives along the two axes over a tenth of the mean distance between neighbours, at
    /// most 1 long), the other way when that lowers the energy instead, nowhere when neither does.
    fn parallel_term(
        &mut self,
        g: &mut Globals,
        io: &mut Io,
        mris: &mut Mris,
        weight: f64,
        dt: f64,
    ) -> Result<(), Fatal> {
        if fzero(weight) {
            return Ok(());
        }
        self.assign(g, io, mris)?;
        let radius = mris.radius as f32;
        let d_dist = D_DIST * mris.avg_vertex_dist;
        let (me, m) = (&*self, &*mris);
        let terms = me.each(g, io, |w, i| {
            let x = me.pos[i];
            let (a, b) = (me.e1[i], me.e2[i]);
            // (`v->x + d_dist * e1x` in double, passed as `float`)
            let along = |e: P, d: f64| -> P {
                std::array::from_fn(|k| (f64::from(x[k]) + d * f64::from(e[k])) as f32)
            };
            let less = |e: P, d: f64| -> P {
                std::array::from_fn(|k| (f64::from(x[k]) - d * f64::from(e[k])) as f32)
            };
            let mut at = |c: P| me.energy(w, m, i, c, radius);
            let e1p = at(along(a, d_dist))?;
            let e1m = at(less(a, d_dist))?;
            let e2p = at(along(b, d_dist))?;
            let e2m = at(less(b, d_dist))?;
            let mut de = [
                (f64::from(e1p - e1m) / (2.0 * d_dist)) as f32,
                (f64::from(e2p - e2m) / (2.0 * d_dist)) as f32,
            ];
            let norm = (de[0] * de[0] + de[1] * de[1]).sqrt();
            if norm > 1.0 {
                de = de.map(|x| x / norm);
            }
            let mut d: P =
                std::array::from_fn(|k| (-weight * f64::from(de[0] * a[k] + de[1] * b[k])) as f32);
            let e0 = at(x)?;
            let e1 = at(along(d, dt))?;
            if e1 > e0 {
                let e2 = f64::from(at(less(d, dt))?);
                d = if e2 < f64::from(e0) {
                    d.map(|x| -x)
                } else {
                    [0.0; 3]
                };
            }
            Ok(Term { d, e0, e1, de })
        })?;
        for (i, &v) in self.lay.vno.iter().enumerate() {
            if self.rip[i] {
                continue;
            }
            let t = &terms[i];
            let u = mris.vertex_mut(v as usize);
            u.dx += t.d[0];
            u.dy += t.d[1];
            u.dz += t.d[2];
            if v as i32 == g.gdiag_no {
                let three = |p: P, n: usize| {
                    let s = p.map(|x| f(f64::from(x), n));
                    format!("({}, {}, {})", s[0], s[1], s[2])
                };
                let step = t.d.map(|x| f(dt * f64::from(x), 3));
                let _ = writeln!(
                    io.out,
                    "l_thick_parallel: v {v}: E0={}, E1={}, dE = ({}, {}), e1 = {}, e2 = {}, DX = ({}, {}, {})",
                    ff(f64::from(t.e0)),
                    ff(f64::from(t.e1)),
                    f(f64::from(t.de[0]), 3),
                    f(f64::from(t.de[1]), 3),
                    three(self.e1[i], 1),
                    three(self.e2[i], 1),
                    step[0],
                    step[1],
                    step[2]
                );
            }
        }
        Ok(())
    }

    /// `MRIScomputeSSE` with the parallelism and the nonlinear area: its line on standard output,
    /// the weighted sum.
    fn sse(
        &mut self,
        g: &mut Globals,
        sg: &SurfGlobals,
        io: &mut Io,
        mris: &mut Mris,
        parms: &mut IntegrationParms,
    ) -> Result<f64, Fatal> {
        let parallel = if fzero(f64::from(parms.l_thick_parallel)) {
            0.0
        } else {
            self.parallel_energy(g, io, mris)?
        };
        let area = if fzero(f64::from(parms.l_nlarea)) {
            0.0
        } else {
            nonlinear_area_sse(
                mris,
                energy_area_scale(mris),
                sg.neg_area_k,
                g.threads,
                &g.libm_original(),
            )
        };
        let _ = writeln!(
            io.out,
            "min=0.000, parallel={}, normal=0.0000, spring=0.0000, ashburner=0.000, tsmooth=0.000",
            f(div64(parallel, f64::from(mris.nvertices as f32)), 4)
        );
        let terms = [
            (
                "sse_thick_parallel",
                mul64(f64::from(parms.l_thick_parallel), parallel),
            ),
            ("sse_nl_area", mul64(f64::from(parms.l_nlarea), area)),
        ];
        let sse = add64(add64(0.0, terms[0].1), terms[1].1);
        if parms.log_sse_count == 0 {
            parms.log_sse = io.env.get("FREESURFER_logSSE").is_some();
        }
        parms.log_sse_count += 1;
        if parms.log_sse {
            log_sse(io.out, mris, parms, &terms, sse);
        }
        Ok(sse)
    }

    /// `MRIScomputeSSE_asThoughGradientApplied`.
    fn sse_after(
        &mut self,
        g: &mut Globals,
        sg: &mut SurfGlobals,
        io: &mut Io,
        mris: &mut Mris,
        parms: &mut IntegrationParms,
        dt: f64,
    ) -> Result<f64, Fatal> {
        apply_gradient(g, io, mris, dt)?;
        project_surface(g, sg, io, mris)?;
        mp::compute_metric_properties(g, sg, io, mris)?;
        let sse = self.sse(g, sg, io, mris, parms)?;
        metric::restore_old_positions(g, io, mris)?;
        Ok(sse)
    }

    /// `mrisLineMinimize` for an ellipsoid's projection ([`crate::linemin::line_minimize`], whose
    /// text describes it, with this module's error).
    fn line_minimize(
        &mut self,
        g: &mut Globals,
        sg: &mut SurfGlobals,
        io: &mut Io,
        mris: &mut Mris,
        parms: &mut IntegrationParms,
    ) -> Result<f64, Fatal> {
        let (mut max_delta, mut sum_delta) = (0.0f64, 0.0f64);
        let mut n = 0i32;
        for vno in 0..usize::try_from(mris.nvertices).unwrap_or(0) {
            let v = mris.vertex(vno);
            if v.ripflag != 0 {
                continue;
            }
            let delta = sqrt64(f64::from(v.dx * v.dx + v.dy * v.dy + v.dz * v.dz));
            sum_delta = add64(sum_delta, delta);
            n += 1;
            if max_delta < delta {
                max_delta = delta;
            }
        }
        let mean_delta = div64(sum_delta, f64::from(n));
        if fzero(max_delta) {
            return Ok(0.0);
        }
        let max_dt = div64(f64::from(MAX_MM), mean_delta);
        let min_dt = div64(MIN_MM, mean_delta);
        let starting_sse = self.sse(g, sg, io, mris, parms)?;
        let (mut min_sse, mut min_delta) = (starting_sse, 0.0f64);
        let mut delta_t = min_dt;
        while delta_t < max_dt {
            let sse = self.sse_after(g, sg, io, mris, parms, delta_t)?;
            if sse <= min_sse {
                (min_sse, min_delta) = (sse, delta_t);
            }
            delta_t = mul64(delta_t, 10.0);
        }
        if fzero(min_delta) {
            min_delta = div64(min_dt, 10.0);
            min_sse = self.sse_after(g, sg, io, mris, parms, min_delta)?;
        }
        let half = div64(min_delta, 2.0);
        let (dt0, dt2) = (sub64(min_delta, half), add64(min_delta, half));
        let sse0 = self.sse_after(g, sg, io, mris, parms, dt0)?;
        let sse2 = self.sse_after(g, sg, io, mris, parms, dt2)?;
        let mut tried = vec![(dt0, sse0), (min_delta, min_sse), (dt2, sse2)];
        match quadratic(g, io, &tried)? {
            None => {
                let _ = writeln!(io.err, "singular matrix in quadratic form");
            }
            Some((a, b)) => {
                tried.push((0.0, starting_sse));
                if a.is_finite() && !fzero(a) {
                    let t = f64::from(div64(-b, a) as f32);
                    if t < mul64(10.0, min_delta) && t > div64(min_delta, 10.0) {
                        let sse = self.sse_after(g, sg, io, mris, parms, t)?;
                        tried.push((t, sse));
                    }
                }
            }
        }
        let mut best = tried[0];
        for &t in &tried[1..] {
            if best.1 > t.1 {
                best = t;
            }
        }
        apply_gradient(g, io, mris, best.0)?;
        Ok(best.0)
    }

    /// `MRISintegrate` with the line minimization and no averages, as `mrisIntegrationEpoch` runs it
    /// once: the steps taken.
    fn integrate(
        &mut self,
        g: &mut Globals,
        sg: &mut SurfGlobals,
        io: &mut Io,
        dir: Option<&Path>,
        mris: &mut Mris,
        parms: &mut IntegrationParms,
    ) -> Result<i32, Fatal> {
        let show = g.gdiag & DIAG_SHOW != 0;
        let tol = parms.tol;
        if show {
            let e = format_double("%2.3e", tol).unwrap_or_default();
            let _ = writeln!(io.out, "integrating with navgs=0 and tol={e}");
        }
        project_surface(g, sg, io, mris)?;
        mp::compute_metric_properties(g, sg, io, mris)?;
        let mut sse = self.sse(g, sg, io, mris, parms)?;
        parms.starting_sse = sse;
        let mut old_sse = sse;
        let niterations = parms.niterations.wrapping_add(parms.start_t);
        parms.t = parms.start_t;
        if parms.start_t == 0 {
            self.status(g, sg, io, mris, parms, 0.0, -1.0)?;
        }
        if let Ok(d) = usize::try_from(g.gdiag_no)
            && d < self.lay.len()
        {
            self.show_line(g, io, mris, d)?;
        }
        let (mut total_small, mut nsmall) = (0.0f64, 0i32);
        let mut t = parms.start_t;
        while t < niterations {
            valmarks::clear_gradient(mris);
            angle_area_terms(g, io.out, mris, parms, sg.neg_area_k);
            let weight = f64::from(parms.l_thick_parallel);
            self.parallel_term(g, io, mris, weight, parms.dt)?;
            let delta_t = self.line_minimize(g, sg, io, mris, parms)?;
            project_surface(g, sg, io, mris)?;
            mp::compute_metric_properties(g, sg, io, mris)?;
            if parms.remove_neg != 0 && mris.neg_area > 0.0 {
                let mut p = IntegrationParms {
                    niterations: 150,
                    ..Default::default()
                };
                remove_overlap_with_smoothing(g, sg, io, dir, mris, &mut p)?;
            }
            if g.gdiag_no >= 0 && diag::verbose_on(g) && g.gdiag_no < mris.nvertices {
                let h = f64::from(mris.vertex(g.gdiag_no as usize).H);
                let _ = writeln!(io.out, "v {} curvature = {}", g.gdiag_no, f(h, 3));
            }
            sse = self.sse(g, sg, io, mris, parms)?;
            if !fzero(old_sse) && div64(sub64(old_sse, sse), old_sse) < tol {
                nsmall += 1;
                if nsmall > MAX_SMALL {
                    break;
                }
                total_small += 1.0;
                if total_small > TOTAL_SMALL {
                    break;
                }
            } else {
                if total_small > 0.0 {
                    total_small -= 0.25;
                }
                nsmall = 0;
            }
            parms.t += 1;
            self.status(g, sg, io, mris, parms, delta_t as f32, old_sse as f32)?;
            if show && (t + 1) % 10 == 0 && diag::verbose_on(g) {
                let mut e: Vec<u8> = Vec::new();
                props::print_tessellation_stats(g, sg, io, mris, &mut e)?;
                let _ = io.err.write_all(&e);
            }
            if fzero(sse) || div64(mul64(100.0, sub64(old_sse, sse)), sse) < tol {
                break;
            }
            old_sse = sse;
            if fzero(delta_t) {
                break;
            }
            t += 1;
        }
        parms.ending_sse = self.sse(g, sg, io, mris, parms)?;
        Ok(parms.t - parms.start_t)
    }

    /// `mrisLogStatus` with a thickness term set, on standard error, then into the log: nothing
    /// without `DIAG_SHOW`.
    #[allow(clippy::too_many_arguments)]
    fn status(
        &mut self,
        g: &mut Globals,
        sg: &SurfGlobals,
        io: &mut Io,
        mris: &mut Mris,
        parms: &mut IntegrationParms,
        dt: f32,
        old_sse: f32,
    ) -> Result<(), Fatal> {
        if g.gdiag & DIAG_SHOW == 0 {
            return Ok(());
        }
        let line = |me: &mut Self,
                    g: &mut Globals,
                    io: &mut Io,
                    mris: &mut Mris,
                    parms: &mut IntegrationParms,
                    old_sse: f32| {
            let negative = props::count_negative_faces(mris);
            let share = |a: f32, b: f32| div64(mul64(100.0, f64::from(a)), f64::from(b));
            let pct = share(mris.neg_area, mris.neg_area + mris.total_area);
            let orig_pct = share(mris.neg_orig_area, mris.orig_area);
            let sse = if mris.dist_alloced_flags == 3 {
                me.sse(g, sg, io, mris, parms)? as f32
            } else {
                0.0
            };
            let change = if old_sse > 0.0 {
                (100.0 * (old_sse - sse)) / old_sse
            } else {
                0.0
            };
            Ok::<_, Fatal>(format!(
                "{:03}: dt: {}, sse: {}  neg: {negative} (%{}:%{}), avgs: {}, {}%\n",
                parms.t,
                f(f64::from(dt), 4),
                f(f64::from(sse), 1),
                f(pct, 3),
                f(orig_pct, 2),
                parms.n_averages,
                f(f64::from(change), 2)
            ))
        };
        let s = line(self, g, io, mris, parms, old_sse)?;
        let _ = io.err.write_all(s.as_bytes());
        if g.gdiag & DIAG_WRITE != 0 {
            let s = line(self, g, io, mris, parms, -1.0)?;
            if let Some(fp) = parms.fp.as_mut() {
                let _ = fp.write_all(s.as_bytes());
            }
        }
        Ok(())
    }

    /// The lines of the vertex `Gdiag_no` at an integration's start.
    fn show_line(
        &self,
        g: &mut Globals,
        io: &mut Io,
        mris: &Mris,
        vno: usize,
    ) -> Result<(), Fatal> {
        let v = mris.vertex(vno);
        let _ = writeln!(
            io.out,
            "v {vno} curvature = {}, position = ({},{},{})",
            f(f64::from(v.H), 5),
            f(f64::from(v.x), 3),
            f(f64::from(v.y), 3),
            f(f64::from(v.z), 3)
        );
        let mut w = Worker::new(g);
        let end = self.end(&mut w, mris, [v.x, v.y, v.z]);
        let end = join(g, io, vec![(w, end)])?[0].0;
        let o = self.white[self.lay.at[vno] as usize];
        let three = |p: P, n: usize| {
            let s = p.map(|x| f(f64::from(x), n));
            format!("({} {} {})", s[0], s[1], s[2])
        };
        let _ = writeln!(
            io.out,
            "v {vno}: C={}, W={}, P={}, DX={}",
            three([v.x, v.y, v.z], 1),
            three(o, 1),
            three(end, 1),
            three([end[0] - o[0], end[1] - o[1], end[2] - o[2]], 2)
        );
        Ok(())
    }

    /// `MRISsampleFaceCoordsCanonical(..., PIAL_VERTICES)`: the pial position under the point `p`,
    /// put on the sphere when it is not there; its face's corners and weights.
    fn end(&self, w: &mut Worker, mris: &Mris, p: P) -> Result<(P, i32, [f64; 3]), Fatal> {
        let p = self.on_sphere(p, mris.radius);
        let (fno, inside) = self.face(w, mris, p, 8, -1)?;
        let l = if inside {
            self.weights(w, fno, p).1
        } else {
            [1.0 / 3.0; 3]
        };
        Ok((blend(self.corners(fno).map(|u| self.pial[u]), l), fno, l))
    }

    fn on_sphere(&self, p: P, radius: f64) -> P {
        let norm = f64::from((p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt());
        if fzero(norm - radius) {
            return p;
        }
        let (x, y, z) = project_point_onto_sphere(p[0], p[1], p[2], radius as f32);
        [x, y, z]
    }
}

/// The corners' positions weighted: `px += l * x`, corner by corner, each sum rounded to `float`.
#[inline]
fn blend(corners: [P; 3], l: [f64; 3]) -> P {
    let mut out = [0.0f32; 3];
    for (c, l) in corners.iter().zip(l) {
        for (o, &x) in out.iter_mut().zip(c) {
            *o = (f64::from(*o) + l * f64::from(x)) as f32;
        }
    }
    out
}

/// `a` and `b` of the parabola `a t^2 + 2 b t + c` through the points `(t, error)`, by FreeSurfer's
/// `float` matrices; `None` for a singular one.
fn quadratic(
    g: &mut Globals,
    io: &mut Io,
    points: &[(f64, f64)],
) -> Result<Option<(f64, f64)>, Fatal> {
    let n = points.len() as i32;
    let (mut x, mut y) = (Matrix::real(n, 3), Matrix::real(n, 1));
    for (i, &(t, sse)) in (1..).zip(points) {
        x.set_relt(i, 1, mul64(t, t) as f32);
        x.set_relt(i, 2, mul64(2.0, t) as f32);
        x.set_relt(i, 3, 1.0);
        y.set_relt(i, 1, sse as f32);
    }
    let xt = matrix_transpose(g, io.out, io.err, &x, None)?.unwrap_new();
    let xtx = matrix_multiply(g, io.out, io.err, Some(&xt), Some(&x), None)?.unwrap_new();
    let Some(inv) = matrix_inverse(g, io.out, io.err, Some(&xtx), None)?.into_new() else {
        return Ok(None);
    };
    let xty = matrix_multiply(g, io.out, io.err, Some(&xt), Some(&y), None)?.unwrap_new();
    let p = matrix_multiply(g, io.out, io.err, Some(&inv), Some(&xty), None)?.unwrap_new();
    Ok(Some((f64::from(p.relt(1, 1)), f64::from(p.relt(1, 2)))))
}

/// `MRISminimizeThicknessFunctional(mris, parms, max_thick)` (`max_thick` is not used): from the
/// white, pial and canonical positions, each unripped vertex's pial position replaced by the one its
/// place on the sphere has once the functional is at its lowest (`pial`, `t`), and its distance from
/// the white one kept in `curv`; the vertices stay on the sphere.
///
/// The normals of both surfaces averaged 5 times; the metric properties stored as the original
/// ones; the sphere's faces in a hash table as wide as the surface's voxels; the second fundamental
/// form at the canonical positions; then EVERY vertex and face takes part, those the caller had
/// ripped too (`MRISrestoreRipFlags` with flags nobody stored: FS-2059, the caller's). One integration without
/// averages ([`Lines::integrate`]); the negative faces smoothed away with `remove_neg`; `ending sse =
/// <%f>`.
///
/// The pial positions are replaced one after the other while the later vertices still read their
/// neighbours' (FreeSurfer's loop does it in place): FS-2067, kept in both modes.
pub fn minimize_thickness_functional(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    dir: Option<&Path>,
    mris: &mut Mris,
    parms: &mut IntegrationParms,
) -> Result<(), Fatal> {
    parms.flags |= IPFLAG_NOSCALE_TOL;
    parms.niterations = 10000;
    parms.projection = PROJECT_ELLIPSOID;
    compute_surface_normals(g, sg, io, mris, WHITE_VERTICES, NORMAL_AVERAGES)?;
    compute_surface_normals(g, sg, io, mris, PIAL_VERTICES, NORMAL_AVERAGES)?;
    metric::store_metric_properties(mris);
    let mut vsize = (mris.vg.xsize + mris.vg.ysize + mris.vg.zsize) / 3.0;
    if fzero(f64::from(vsize)) {
        g.notices.add(
            &FS_2058,
            "a surface without volume information: FreeSurfer makes the table of the sphere's faces with voxels of 0 mm, finds no face and crashes; larmorx takes 1 mm",
        );
        if g.notices.fix() {
            vsize = 1.0;
        }
    }
    let mht = Mht::create_face_table_resolution(g, io.err, mris, CANONICAL_VERTICES, vsize)?;
    let finder = Finder::of(g, mris, &mht, &|v| {
        let v = mris.vertex(v);
        [v.cx, v.cy, v.cz]
    });
    if g.gdiag & DIAG_WRITE != 0 {
        ensure_log(
            io,
            dir,
            mris,
            parms,
            "MRISminimizeThicknessFunctional",
            2181,
        )?;
        log_parms_fp(g, io, mris, parms);
    }
    positions::restore_vertex_positions(g, io, mris, CANONICAL_VERTICES)?;
    props6::compute_second_fundamental_form(g, sg, io, dir, mris)?;
    restore_rip_flags(mris);
    valmarks::clear_momentum(mris);
    let Some(mut lines) = Lines::of(mris, mht, finder) else {
        log::error_exit(
            g,
            io.err,
            ERROR_BADPARM,
            "the thickness functional: a surface with incomplete lists",
        )?;
        return Ok(());
    };
    sg.mp_retain();
    if parms.l_thick_parallel > 0.0 {
        // `mrisIntegrationEpoch(mris, parms, 0)`: one round
        if g.gdiag & DIAG_SHOW != 0 {
            let first = !parms.log_first_done;
            parms.log_first_done = true;
            log_integration_parms(g, io.env, &mut *io.err, mris, parms, first);
        }
        if g.gdiag & DIAG_WRITE != 0 {
            log_parms_fp(g, io, mris, parms);
        }
        let old = parms.n_averages;
        parms.n_averages = 0;
        let steps = lines.integrate(g, sg, io, dir, mris, parms)?;
        parms.start_t += steps;
        parms.n_averages = old;
    }
    parms.niterations = 150;
    if parms.remove_neg != 0 {
        remove_overlap_with_smoothing(g, sg, io, dir, mris, parms)?;
    }
    let ending = lines.sse(g, sg, io, mris, parms)?;
    sg.mp_release();
    let _ = writeln!(io.out, "ending sse = {}", ff(ending));

    // each vertex's place on the pial surface: the face and the weights first
    let (me, m) = (&lines, &*mris);
    let ends = me.each(g, io, |w, i| {
        let v = m.vertex(me.lay.vno[i] as usize);
        me.end(w, m, [v.x, v.y, v.z]).map(|(_, fno, l)| (fno, l))
    })?;
    let first = lines.pial.clone();
    let (mut other, mut farthest) = (0usize, 0.0f32);
    for vno in 0..lines.lay.len() {
        let i = lines.lay.at[vno] as usize;
        if lines.rip[i] {
            let v = mris.vertex_mut(vno);
            [v.tx, v.ty, v.tz] = [v.whitex, v.whitey, v.whitez];
            continue;
        }
        let (fno, l) = ends[i];
        let p = blend(lines.corners(fno).map(|u| lines.pial[u]), l);
        let q = blend(lines.corners(fno).map(|u| first[u]), l);
        if p != q {
            let d = [p[0] - q[0], p[1] - q[1], p[2] - q[2]];
            other += 1;
            farthest = farthest.max((d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt());
        }
        lines.pial[i] = p;
        let o = lines.white[i];
        let d = [p[0] - o[0], p[1] - o[1], p[2] - o[2]];
        let v = mris.vertex_mut(vno);
        v.curv = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
        [v.tx, v.ty, v.tz] = p;
        [v.pialx, v.pialy, v.pialz] = p;
    }
    if other > 0 {
        g.notices.add(
            &FS_2067,
            format!("the thickness functional: the pial points of {other} vertices made from neighbours' positions already replaced, at most {} mm from where they would be", f(f64::from(farthest), 3)),
        );
    }
    Ok(())
}
