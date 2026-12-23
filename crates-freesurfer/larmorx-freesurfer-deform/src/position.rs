// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The positioning of a surface at its target intensities or locations
//! (`utils/mrisurf_mri.cpp` lines 448-882, `MRISpositionSurface`; queue item 3.5-10; relay 79 of track
//! D, for `mris_place_surface`): [`position_surface`].
//!
//! Each iteration: the gradient (the pull towards the target intensity or location, the push from
//! the original surface, averaged over the neighbours; then the springs, the push between near
//! vertices, the smoothness; [`crate::placeterms`], [`crate::curv`]), a step that no face may
//! make through another ([`crate::asynch`]), the metric properties, the root mean square error of
//! the target and the weighted sum of squared errors. An error that falls too little halves the
//! step; one that rises takes the step back and tries again with half of it; after the third
//! halving the positioning ends.
//!
//! Speed (larmorx's arrangement, the same bits): the forces of a vertex in one pass; the error and
//! the root mean square from the same samples; the curvature fits FreeSurfer makes for the error
//! (whose sum it drops: FS-1306) kept for the next gradient, which makes the same ones at the
//! same place; the vertices' columns and tables made once per position.

use std::io::Write;
use std::path::Path;

use larmorx_core::defects::{FS_1862, FS_1863, FS_1864, FS_1867};
use larmorx_core::math::Libm;
use larmorx_freesurfer_core::cstd::{fmt_f, format_double};
use larmorx_freesurfer_core::diag::{DIAG_SHOW, DIAG_WRITE};
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::{self, ERROR_BADPARM, Fatal};
use larmorx_freesurfer_core::matrix_ops::fzero;
use larmorx_freesurfer_core::sse;
use larmorx_freesurfer_mri::mri::Mri;
use larmorx_freesurfer_surf::aaa::{MrisStatus, SurfGlobals};
use larmorx_freesurfer_surf::coords::Io;
use larmorx_freesurfer_surf::metric::{clear_curvature, store_metric_properties};
use larmorx_freesurfer_surf::mp::compute_metric_properties;
use larmorx_freesurfer_surf::mp_slow::compute_normals;
use larmorx_freesurfer_surf::mris::Mris;
use larmorx_freesurfer_surf::par;
use larmorx_freesurfer_surf::props10::{mris_edges, stuff_vertex_coords, surf_grad_unit_vector};
use larmorx_freesurfer_surf::props11::vertex_to_voxel;
use larmorx_freesurfer_surf::sras::mris_surface_ras_to_voxel_cached;
use larmorx_freesurfer_surf::valmarks::{clear_d, clear_momentum};

use crate::areaterms::max_neg_ratio;
use crate::asynch::{Counts, Motion, Stepper};
use crate::curv;
use crate::edgeterms::EdgeTerms;
use crate::inflate::write_snapshot;
use crate::integrate::{ensure_log, log_parms_fp};
use crate::layout::Layout;
use crate::parms::{IntegrationParms, log_integration_parms};
use crate::placeterms::{
    Buckets, Cells, Cols, P, Pull, Reader, Repeller, Weights, average_signed, current_cells,
    intensity, intensity_lines, location, location_error, mean_spacing, offsets, read_general,
    repulsion, repulsion_energy, triple,
};
use crate::shape::{normals, total_area};
use crate::sse::{energy_area_scale, log_sse, spring_energy};
use crate::tps::SurfacePointSet;

/// `MAX_ASYNCH_MM` (`include/mrisurf_base.h`).
const MAX_ASYNCH_MM: f64 = 0.3;
/// `MAX_REDUCTIONS`, `REDUCTION_PCT`.
const MAX_REDUCTIONS: i32 = 2;
const REDUCTION_PCT: f64 = 0.5;
/// `LOCATION_MOVE_LEN` as `mrisComputeTargetLocationTerm` defines it (FS-1863).
pub const LOCATION_MOVE_LEN: f64 = 0.25;
/// `TargetLocationError`'s `last_error[500000]` (FS-1864).
const LAST_ERRORS: i32 = 500_000;

/// The parameters only a placement uses.
#[derive(Clone, Copy, Debug)]
pub struct PlaceArgs {
    /// `parms->check_tol`.
    pub check_tol: i32,
    /// `--location-mov-len`'s length ([`LOCATION_MOVE_LEN`] unless given).
    pub location_move_len: f64,
    /// `parms->l_hinge`: the weight of the hinges' angles ([`crate::edgeterms`]).
    pub l_hinge: f32,
    /// `parms->l_spring_nzr` and `l_spring_nzr_len`: the weight of the springs with a resting
    /// length, and that length.
    pub l_spring_nzr: f32,
    pub l_spring_nzr_len: f32,
}

impl Default for PlaceArgs {
    fn default() -> Self {
        PlaceArgs {
            check_tol: 0,
            location_move_len: LOCATION_MOVE_LEN,
            l_hinge: 0.0,
            l_spring_nzr: 0.0,
            l_spring_nzr_len: 0.0,
        }
    }
}

/// A probe's view of the surface at a named point of a positioning.
pub type See<'a> = &'a mut dyn FnMut(&str, &Mris, f64);

/// What the probes see of a positioning.
#[derive(Default)]
pub struct Trace<'a> {
    /// Called with a name and the surface: `start` after the first error, `grad` after each
    /// gradient, `step` after each step, `metric` after its metric properties.
    pub see: Option<See<'a>>,
    /// Every step one vertex after the other ([`Stepper::slow`]).
    pub slow: bool,
    /// FS-1862 corrected, to measure it ([`Stepper::where_they_are`]).
    pub where_they_are: bool,
    /// FS-1879 corrected, to measure it (`mris_place_surface --mm-refine`'s search).
    pub refine_sees_all: bool,
    /// The steps' counts, added up over the calls.
    pub counts: Counts,
}

/// The error of a surface against its targets.
#[derive(Debug, Default)]
struct Errors {
    rms: f64,
    sse: f64,
    /// The curvature fits at these positions, when they can serve the next gradient.
    fits: Option<Vec<Option<f32>>>,
}

/// What a positioning keeps from step to step.
struct Placement<'a> {
    a: PlaceArgs,
    brain: &'a Mri,
    smooth: &'a Mri,
    libm: Libm,
    lay: Layout,
    repeller: Option<Repeller>,
    /// Each vertex's target location, when one is used.
    targets: Vec<P>,
    /// Each vertex's target intensity and scale.
    vals: Vec<(f32, f32)>,
    /// The surface in motion, its normals, and the vertices the springs leave out.
    m: Motion,
    nrm: Vec<P>,
    rim: Vec<bool>,
    /// The positions before the step in hand.
    back: Vec<P>,
    /// The way moved along the normal (`curv`).
    way: Vec<f32>,
    /// The loop reads only the normals and the area of the metric properties.
    light: bool,
    /// The forces from the edges, made at the first gradient.
    edges: Option<EdgeTerms>,
}

/// `100 (last - now) / last` and the like, printed.
fn f(x: f64, w: usize, p: usize) -> String {
    fmt_f(x, w, p)
}

/// `showDtSSeRms`: one line of an iteration, on standard output with `DIAG_SHOW` and into the log
/// with `DIAG_WRITE`.
fn show(
    g: &Globals,
    io: &mut Io,
    parms: &mut IntegrationParms,
    n: i32,
    dt: f64,
    e: &Errors,
    last_rms: f64,
) {
    let mut s = format!(
        "{:03}: dt: {}, sse={}, rms={}",
        n + 1,
        f(dt, 2, 4),
        f(f64::from(e.sse as f32), 2, 1),
        f(f64::from(e.rms as f32), 2, 3)
    );
    if last_rms >= 0.0 {
        s.push_str(&format!(
            " ({}%)",
            f(
                sse::div64(sse::mul64(100.0, sse::sub64(last_rms, e.rms)), last_rms),
                2,
                3
            )
        ));
    }
    s.push('\n');
    if g.gdiag & DIAG_SHOW != 0 {
        let _ = io.out.write_all(s.as_bytes());
        let _ = io.out.flush();
    }
    if g.gdiag & DIAG_WRITE != 0
        && let Some(fp) = parms.fp.as_mut()
    {
        let _ = fp.write_all(s.as_bytes());
    }
}

impl<'a> Placement<'a> {
    fn new(
        g: &mut Globals,
        io: &mut Io,
        mris: &Mris,
        parms: &IntegrationParms,
        brain: &'a Mri,
        smooth: &'a Mri,
        a: PlaceArgs,
    ) -> Result<Placement<'a>, Fatal> {
        let lay = Layout::of(mris).expect("the surface's lists");
        let repeller = if fzero(f64::from(parms.l_surf_repulse)) {
            None
        } else {
            Some(Repeller::new(g, io, mris, &lay)?)
        };
        let vertices = || lay.vno.iter().map(|&v| mris.vertex(v as usize));
        let targets = if fzero(f64::from(parms.l_location)) {
            Vec::new()
        } else {
            vertices().map(|v| [v.targx, v.targy, v.targz]).collect()
        };
        let mut p = Placement {
            a,
            brain,
            smooth,
            libm: Libm::quiet(g.mode()),
            repeller,
            targets,
            vals: vertices().map(|v| (v.val, v.val2)).collect(),
            m: Motion::of(mris, &lay),
            nrm: Vec::new(),
            rim: Vec::new(),
            back: Vec::new(),
            way: vertices().map(|v| v.curv).collect(),
            light: is_light(g, io, mris, parms),
            edges: None,
            lay,
        };
        p.read_normals(mris, g.threads);
        Ok(p)
    }

    /// The surface's normals (and border) read after its metric properties.
    fn read_normals(&mut self, mris: &Mris, threads: usize) {
        let n = self.lay.len();
        self.nrm.resize(n, [0.0; 3]);
        self.rim.resize(n, false);
        let ps = par::parts(threads, n);
        let items: Vec<_> = par::cut(&mut self.nrm, &ps)
            .into_iter()
            .zip(par::cut(&mut self.rim, &ps))
            .collect();
        let vno = &self.lay.vno;
        par::run_parts(&ps, items, |lo, hi, (ns, rs)| {
            for ((&v, n), r) in vno[lo..hi].iter().zip(ns).zip(rs) {
                let v = mris.vertex(v as usize);
                *n = [v.nx, v.ny, v.nz];
                *r = v.border != 0 && v.neg == 0;
            }
        });
    }

    /// The metric properties at the columns' positions: only the normals and the surface's area
    /// ([`crate::shape`]) where the loop reads nothing else, else the surface's own.
    fn metric(
        &mut self,
        g: &mut Globals,
        sg: &mut SurfGlobals,
        io: &mut Io,
        mris: &mut Mris,
    ) -> Result<(), Fatal> {
        if self.light {
            let (lay, pos, rip) = (&self.lay, &self.m.pos, &self.m.rip);
            let unit = sg.unitize_normal_face != 0;
            if normals(lay, pos, rip, unit, &mut self.nrm, g.threads)
                && let Some(a) = total_area(lay, pos, g.threads)
            {
                mris.total_area = a;
                return Ok(());
            }
        }
        self.m.put_positions(mris, &self.lay, g.threads);
        compute_metric_properties(g, sg, io, mris)?;
        self.read_normals(mris, g.threads);
        // (a vertex whose normal cannot be computed is moved a little)
        self.m.take_positions(mris, &self.lay, g.threads);
        Ok(())
    }

    fn cols(&self) -> Cols<'_> {
        Cols {
            pos: &self.m.pos,
            nrm: &self.nrm,
            rip: &self.m.rip,
            rim: &self.rim,
        }
    }

    /// The gradient at the surface's positions, in the columns. `fits`: the curvature fits already
    /// made there.
    #[allow(clippy::too_many_arguments)]
    fn gradient(
        &mut self,
        g: &mut Globals,
        sg: &mut SurfGlobals,
        io: &mut Io,
        dir: Option<&Path>,
        mris: &mut Mris,
        parms: &IntegrationParms,
        fits: Option<&Vec<Option<f32>>>,
        tps: Option<&mut SurfacePointSet>,
    ) -> Result<(), Fatal> {
        let threads = g.threads;
        let n = self.lay.len();
        let mut edges = self.edges.take();
        let diag_vno = usize::try_from(g.gdiag_no).ok().filter(|&d| d < n);
        let diag = diag_vno.map(|d| self.lay.at[d] as usize);
        let ps = par::parts(threads, n);
        let w = |x: f32| f64::from(x);
        let (l_loc, l_int, l_surf) = (
            w(parms.l_location),
            w(parms.l_intensity),
            w(parms.l_surf_repulse),
        );

        // the pull and the push from the original surface
        let reader = Reader::new(g, sg, io, mris, self.brain)?;
        let voxel = {
            let m = |a: f64, b: f64| if a <= b { a } else { b };
            m(
                w(self.brain.xsize),
                m(w(self.brain.ysize), w(self.brain.zsize)),
            )
        };
        let max_ratio = max_neg_ratio(sg.neg_area_k);
        let mut grad = std::mem::take(&mut self.m.grad);
        let lay = &self.lay;
        let c = &self.cols();
        let cropped = &self.m.cropped;
        let mut asked = None;
        if let Some(r) = &self.repeller {
            asked = r.cells().asked(g, io, lay, c.pos, c.rip)?;
        }
        let (libm, vals, targets, repeller) =
            (&self.libm, &self.vals, &self.targets, &self.repeller);
        let longest = self.a.location_move_len;
        let sigma = w(parms.sigma);
        let mrs = &*mris;
        // one vertex's gradient, the volume read by `read`
        let pull = |vno: usize, ws: &mut Weights| -> Option<Option<Pull>> {
            let (val, val2) = vals[vno];
            if fzero(l_int) || val < 0.0 {
                return Some(None);
            }
            intensity(
                libm,
                ws,
                c.pos[vno],
                c.nrm[vno],
                val,
                val2,
                sigma,
                voxel,
                l_int,
                |p| reader.at(p).ok_or(()),
            )
            .ok()
            .map(Some)
        };
        let push = |vno: usize| {
            let r = repeller.as_ref()?;
            if cropped[vno] != 0 {
                return None;
            }
            let b = bucket(r.cells(), &asked, vno, c.pos[vno])?;
            Some(r.push(libm, c, vno, b, l_surf, max_ratio))
        };
        let late = par::run_parts(&ps, par::cut(&mut grad, &ps), |lo, _, ds| {
            let mut ws = Weights::default();
            let mut late = Vec::new();
            for (i, d) in ds.iter_mut().enumerate() {
                let vno = lo + i;
                if c.rip[vno] {
                    continue;
                }
                *d = [0.0; 3];
                if !fzero(l_loc) {
                    location(d, c.pos[vno], targets[vno], l_loc, longest);
                }
                match pull(vno, &mut ws) {
                    Some(Some(p)) => add(d, p.d),
                    Some(None) => {}
                    None => {
                        late.push(vno);
                        continue;
                    }
                }
                if let Some((s, _)) = push(vno) {
                    add(d, s);
                }
            }
            late
        });
        let mut ws = Weights::default();
        for vno in late.into_iter().flatten() {
            // (a sample only the general functions read)
            let (val, val2) = vals[vno];
            let p = intensity(
                libm,
                &mut ws,
                c.pos[vno],
                c.nrm[vno],
                val,
                val2,
                sigma,
                voxel,
                l_int,
                |p| read_general(g, sg, io, mrs, self.brain, p),
            )?;
            add(&mut grad[vno], p.d);
            if let Some((s, _)) = push(vno) {
                add(&mut grad[vno], s);
            }
        }
        if let Some(d) = diag.filter(|&d| !c.rip[d]) {
            if !fzero(l_loc) {
                let (s, norm) = location(&mut [0.0; 3], c.pos[d], targets[d], l_loc, longest);
                let (t, x, m) = (targets[d], c.pos[d], c.nrm[d]);
                let f1 = |v: f64| f(v, 2, 1);
                let _ = writeln!(
                    io.out,
                    "l_location: targ ({}, {}, {}), current ({}, {}, {}), del ({}, {}, {}), norm={}, dot={}",
                    f1(w(t[0])),
                    f1(w(t[1])),
                    f(w(t[2]), 2, 0),
                    f1(w(x[0])),
                    f1(w(x[1])),
                    f1(w(x[2])),
                    f1(l_loc * s[0]),
                    f1(l_loc * s[1]),
                    f1(l_loc * s[2]),
                    f1(norm),
                    f(s[0] * w(m[0]) + s[1] * w(m[1]) + s[2] * w(m[2]), 2, 3)
                );
            }
            let (val, val2) = vals[d];
            if !fzero(l_int) && val >= 0.0 {
                let p = intensity(
                    libm,
                    &mut ws,
                    c.pos[d],
                    c.nrm[d],
                    val,
                    val2,
                    sigma,
                    voxel,
                    l_int,
                    |p| read_general(g, sg, io, mrs, self.brain, p),
                )?;
                let mut text = Vec::new();
                let smooth = self.smooth;
                let size = [smooth.xsize, smooth.ysize, smooth.zsize];
                intensity_lines(
                    &mut text,
                    lay.vno[d] as usize,
                    (c.pos[d], c.nrm[d], val),
                    &p,
                    size,
                    |p| mris_surface_ras_to_voxel_cached(g, sg, io, mrs, smooth, p[0], p[1], p[2]),
                )?;
                let _ = io.out.write_all(&text);
            }
            if let Some((s, (top, scale, dot))) = push(d) {
                let _ = writeln!(
                    io.out,
                    "v {} inside repulse term:  {}\nmax_scale @ {} = {}, max dot = {}",
                    lay.vno[d],
                    triple(s),
                    lay.vno[top as usize],
                    f(w(scale), 2, 2),
                    f(w(dot), 2, 2)
                );
            }
        }

        if let Some(t) = tps {
            // the points the user set
            let mut pull = |vno: i32, s: [f64; 3]| {
                let d = &mut grad[lay.at[vno as usize] as usize];
                for k in 0..3 {
                    d[k] = (w(d[k]) + s[k]) as f32;
                }
            };
            let l_tps = w(parms.l_targetpointset);
            t.cost_and_grad(g, io, mris, l_tps, Some(&mut pull))?;
        }

        if parms.n_averages > 0 {
            let dot = |d: P, m: P| d[0] * m[0] + d[1] * m[1] + d[2] * m[2];
            if let Some(d) = diag {
                let x = dot(grad[d], c.nrm[d]);
                let _ = write!(io.out, "before averaging dot = {} ", f(w(x), 2, 2));
            }
            average_signed(&mut grad, c, &lay.ring, parms.n_averages, threads);
            if let Some(d) = diag {
                let x = dot(grad[d], c.nrm[d]);
                let _ = writeln!(io.out, " after dot = {} {}", f(w(x), 2, 2), triple(grad[d]));
            }
        }

        // the edges' forces: springs with a resting length, hinges
        let mut lines = String::new();
        if self.a.l_hinge > 0.0 || self.a.l_spring_nzr > 0.0 {
            if mris.edges.is_none() {
                lines.push_str("First pass, creating edges\n");
                mris_edges(io, mris);
            }
            let (rest, bend) = (self.a.l_spring_nzr_len, self.a.l_hinge);
            if edges.is_none() {
                edges = EdgeTerms::new(mris, lay, self.a.l_spring_nzr, rest, bend);
            }
            let costs = edges
                .as_mut()
                .map_or((None, None), |e| e.compute(lay, c, threads));
            let t = parms.t;
            let show = |x: f64| format_double("%14.12lf", x).unwrap_or_default();
            if let Some(x) = costs.0 {
                lines.push_str(&format!(
                    "#@% {t:2} spring_nzr cost L0={}, weight={}, cost = {}\n",
                    g32(rest),
                    g32(self.a.l_spring_nzr),
                    show(x)
                ));
            }
            if let Some(x) = costs.1 {
                lines.push_str(&format!(
                    "#@% {t:2} hinge cost weight={}, cost = {}\n",
                    g32(bend),
                    show(x)
                ));
            }
            if EdgeTerms::broken(costs) {
                g.notices.add(
                    &FS_1867,
                    "the edges' forces (--hinge, --spring_nzr): an edge without length or a face without area gives its vertices no gradient, and they stay where they are",
                );
            }
        }
        let bonds = edges.as_ref();

        // the smoothness: springs, the push between near vertices, the curvature
        let l_spring = w(parms.l_spring);
        let (l_rep, l_nsp, l_curv, l_tsp) = (
            w(parms.l_repulse),
            w(parms.l_nspring),
            w(parms.l_curv),
            w(parms.l_tspring),
        );
        let spring_scale = if fzero(l_spring) {
            1.0
        } else {
            crate::dxyz::spring_scale(mris)
        };
        let (mut cells, mut near) = (None, None);
        if !fzero(l_rep) {
            let t = current_cells(g, io, mris, lay, c, 1.0)?;
            near = t.asked(g, io, lay, c.pos, c.rip)?;
            cells = Some(t);
        }
        // (the diagnostic vertex's fit prints, writes its data: FreeSurfer's own loop)
        let own_curv = diag.is_some() && !fzero(l_curv);
        let made;
        let fits = match fits {
            _ if own_curv || fzero(l_curv) => None,
            Some(e) => Some(e),
            None => {
                made = fits_by_place(g, io, mris, lay, c)?;
                Some(&made)
            }
        };
        let (ring, all) = (&lay.ring, &lay.all);
        let before = |vno: usize, d: &mut P| {
            if !fzero(l_spring) && !c.rip[vno] && !c.rim[vno] {
                let (mut s, k) = offsets(c, ring.list(vno), vno);
                if k > 0 {
                    s = s.map(|x| spring_scale * x / k as f32);
                }
                add(d, s.map(|x| (f64::from(x) * l_spring) as f32));
            }
            if let Some(e) = bonds
                && !c.rip[vno]
            {
                e.add(vno, d);
            }
            if let Some(t) = &cells
                && !c.rip[vno]
                && let Some(b) = bucket(t, &near, vno, c.pos[vno])
            {
                add(d, repulsion(c, all.list(vno), vno, b, l_rep, None));
            }
        };
        // the mean offset to the neighbours and its component along the normal
        let mean = |vno: usize| {
            let (mut s, k) = offsets(c, ring.list(vno), vno);
            if k > 0 {
                s = s.map(|x| x / k as f32);
            }
            let m = c.nrm[vno];
            (s, s[0] * m[0] + s[1] * m[1] + s[2] * m[2], m)
        };
        let nspring = |vno: usize, m: Option<(P, f32, P)>, d: &mut P| {
            if !fzero(l_nsp) {
                add(
                    d,
                    m.map_or([0.0; 3], |(_, nc, m)| {
                        m.map(|x| (l_nsp * f64::from(nc) * f64::from(x)) as f32)
                    }),
                );
            }
            if let Some(e) = fits
                && let Some(e) = e[vno]
            {
                let e = (f64::from(e) * l_curv) as f32;
                add(d, c.nrm[vno].map(|x| e * x));
            }
        };
        let tspring = |vno: usize, m: Option<(P, f32, P)>, d: &mut P| {
            if !fzero(l_tsp) {
                add(
                    d,
                    m.filter(|_| !c.rim[vno]).map_or([0.0; 3], |(s, nc, m)| {
                        std::array::from_fn(|k| (l_tsp * f64::from(s[k] - nc * m[k])) as f32)
                    }),
                );
            }
        };
        let springs = !fzero(l_nsp) || !fzero(l_tsp);
        let both = !own_curv;
        par::run_parts(&ps, par::cut(&mut grad, &ps), |lo, _, ds| {
            for (i, d) in ds.iter_mut().enumerate() {
                let vno = lo + i;
                before(vno, d);
                let m = (springs && !c.rip[vno]).then(|| mean(vno));
                nspring(vno, m, d);
                if both {
                    tspring(vno, m, d);
                }
            }
        });
        if let Some(d) = diag
            && !c.rip[d]
        {
            if !fzero(l_spring) && !c.rim[d] {
                let (mut s, k) = offsets(c, ring.list(d), d);
                if k > 0 {
                    s = s.map(|x| spring_scale * x / k as f32);
                }
                let s = s.map(|x| (f64::from(x) * l_spring) as f32);
                let _ = writeln!(
                    io.out,
                    "v {} spring term:         {}",
                    lay.vno[d],
                    triple(s)
                );
            }
            let _ = io.out.write_all(std::mem::take(&mut lines).as_bytes());
            let mut near_v = (0u32, 100_000.0f32, 1.0f32);
            if let Some(t) = &cells
                && let Some(b) = bucket(t, &near, d, c.pos[d])
            {
                let s = repulsion(c, all.list(d), d, b, l_rep, Some(&mut near_v));
                if near_v.1 < 1.0 {
                    let _ = writeln!(
                        io.out,
                        "v {} self repulse term:   {}\nmin_dist @ {} = {}, scale = {}",
                        lay.vno[d],
                        triple(s),
                        lay.vno[near_v.0 as usize],
                        f(w(near_v.1), 2, 2),
                        f(w(near_v.2), 2, 1)
                    );
                }
            }
        }
        let _ = io.out.write_all(lines.as_bytes());
        if own_curv {
            for (&v, d) in lay.vno.iter().zip(&grad) {
                let v = mris.vertex_mut(v as usize);
                [v.dx, v.dy, v.dz] = *d;
            }
            curv::quadratic_curvature_term(g, io, dir, mris, l_curv)?;
            for (i, d) in grad.iter_mut().enumerate() {
                let v = mris.vertex(lay.vno[i] as usize);
                *d = [v.dx, v.dy, v.dz];
                let m = (!fzero(l_tsp) && !c.rip[i]).then(|| mean(i));
                tspring(i, m, d);
            }
        }
        if let (Some(d), Some(i)) = (diag_vno.filter(|&d| d > 0), diag) {
            let v = mris.vertex(d);
            let t = |a: f32, b: f32, c: f32| format!("[{},{},{}]", g32(a), g32(b), g32(c));
            let [dx, dy, dz] = grad[i];
            let _ = writeln!(
                io.out,
                "vno={d}  xyz={}; nxyz={}; dxyz={};",
                t(v.x, v.y, v.z),
                t(v.nx, v.ny, v.nz),
                t(dx, dy, dz)
            );
            let _ = io.out.flush();
        }
        self.m.grad = grad;
        self.edges = edges;
        Ok(())
    }

    /// The errors at the surface's positions: the root mean square of the target's
    /// (`mrisRmsValError`, or `mrisComputeRmsDistanceError` with a location's weight) and the
    /// weighted sum of squares (`MRIScomputeSSE`).
    #[allow(clippy::too_many_arguments)]
    fn errors(
        &mut self,
        g: &mut Globals,
        sg: &mut SurfGlobals,
        io: &mut Io,
        mris: &mut Mris,
        parms: &mut IntegrationParms,
        n_iter: Option<i32>,
        tps: Option<&mut SurfacePointSet>,
    ) -> Result<Errors, Fatal> {
        let n = self.lay.len();
        let w = |x: f32| f64::from(x);
        let (l_rep, l_int, l_loc, l_tsp, l_curv) = (
            w(parms.l_repulse),
            w(parms.l_intensity),
            w(parms.l_location),
            w(parms.l_tspring),
            w(parms.l_curv),
        );
        let by_location = !fzero(l_loc);
        let diag = usize::try_from(g.gdiag_no).ok().filter(|&d| d < n);
        let diag = diag.map(|d| self.lay.at[d] as usize);
        let reader = Reader::new(g, sg, io, mris, self.brain)?;
        let (lay, c) = (&self.lay, &self.cols());
        // the push between near vertices is summed over buckets as wide as the mean distance
        // between neighbours (FreeSurfer computes the metric properties once more for it: the
        // same values at the same positions)
        let (mut cells, mut near) = (None, None);
        if !fzero(l_rep) {
            let res = mean_spacing(c, lay, g.threads) as f32;
            let t = current_cells(g, io, mris, lay, c, res)?;
            near = t.asked(g, io, lay, c.pos, c.rip)?;
            cells = Some(t);
        }
        let (ring, all, vals, targets) = (&lay.ring, &lay.all, &self.vals, &self.targets);
        let tsp = l_tsp.abs() >= 1e-15;
        let area_scale = energy_area_scale(mris);
        /// One vertex's parts; `None` where the general functions must read the volume.
        #[derive(Clone, Copy, Default)]
        struct Part {
            val: Option<f64>,
            late: bool,
            loc: Option<f64>,
            repulse: Option<f64>,
            tspring: Option<f64>,
        }
        let part = |vno: usize| -> Part {
            let mut p = Part::default();
            if c.rip[vno] {
                return p;
            }
            let x = c.pos[vno];
            let val = vals[vno].0;
            // (`v->val < 0` skipped: a NaN is not)
            let below = val < 0.0;
            if !below {
                match reader.at(x.map(f64::from)) {
                    Some(s) => {
                        let d = s - f64::from(val);
                        p.val = Some(d * d);
                    }
                    None => p.late = true,
                }
            }
            if by_location {
                p.loc = Some(location_error(x, targets[vno]));
            }
            if let Some(t) = &cells
                && l_rep > 0.0
                && let Some(b) = bucket(t, &near, vno, x)
            {
                p.repulse = Some(repulsion_energy(c, all.list(vno), vno, b));
            }
            if tsp {
                let m = c.nrm[vno];
                let mut e = 0.0f64;
                for &u in ring.list(vno) {
                    let y = c.pos[u as usize];
                    let d = [y[0] - x[0], y[1] - x[1], y[2] - x[2]];
                    let nc = d[0] * m[0] + d[1] * m[1] + d[2] * m[2];
                    let d = [d[0] - nc * m[0], d[1] - nc * m[1], d[2] - nc * m[2]];
                    e += f64::from(d[0] * d[0] + d[1] * d[1] + d[2] * d[2]);
                }
                p.tspring = Some(area_scale * e);
            }
            p
        };
        let (mut val, mut hits, mut loc, mut valid) = (0.0f64, 0i32, 0.0f64, 0i32);
        let (mut repulse, mut tspring) = (0.0f64, 0.0f64);
        let mut late = false;
        // every vertex's parts by place, then the sums in the order of their numbers
        let mut parts = vec![Part::default(); n];
        let ps = par::parts(g.threads, n);
        par::run_parts(&ps, par::cut(&mut parts, &ps), |lo, _, out| {
            for (i, p) in out.iter_mut().enumerate() {
                *p = part(lo + i);
            }
        });
        for &i in &lay.at {
            let p = &parts[i as usize];
            late |= p.late;
            if let Some(v) = p.val {
                val += v;
                hits += 1;
            }
            if let Some(v) = p.loc {
                loc += v;
                valid += 1;
            }
            if let Some(v) = p.repulse {
                repulse += v;
            }
            if let Some(v) = p.tspring {
                tspring += v;
            }
        }
        if late {
            (val, hits) = (0.0, 0);
            for &vno in &lay.at {
                let vno = vno as usize;
                let target = vals[vno].0;
                if c.rip[vno] || target < 0.0 {
                    continue;
                }
                let s = read_general(g, sg, io, mris, self.brain, c.pos[vno].map(f64::from))?;
                let d = s - f64::from(target);
                val += d * d;
                hits += 1;
            }
        }
        let rms = if by_location {
            if mris.nvertices > LAST_ERRORS {
                g.notices.add(
                    &FS_1864,
                    format!("the target locations' error of {} vertices: FreeSurfer keeps each vertex's last error in a list of {LAST_ERRORS} and writes past it", mris.nvertices),
                );
            }
            sse::sqrt64(sse::div64(loc, f64::from(valid)))
        } else {
            // (no vertex with a target: x86-64's NaN, which the lines show as -nan)
            sse::sqrt64(sse::div64(val, f64::from(hits)))
        };
        if by_location && let Some(n) = n_iter {
            let _ = writeln!(
                io.out,
                "#@% {n:2} loc cost weight={}, cost = {}",
                g32(parms.l_location),
                format_double("%14.12lf", rms).unwrap_or_default()
            );
        }
        if let (Some(d), Some(t)) = (diag, &cells)
            && !c.rip[d]
            && l_rep > 0.0
            && let Some(b) = bucket(t, &near, d, c.pos[d])
        {
            let e = repulsion_energy(c, all.list(d), d, b);
            if !fzero(e) {
                let mut gap = (0u32, 1000.0f32, 0.0f32);
                repulsion(c, all.list(d), d, b, 1.0, Some(&mut gap));
                let _ = writeln!(
                    io.out,
                    "v {}: repulse sse:    min_dist={}, v_sse {}",
                    lay.vno[d],
                    f(w(gap.1), 2, 4),
                    f(e, 2, 4)
                );
            }
        }
        let some = |x: f64| x.abs() >= 1e-15;
        let spring = if some(w(parms.l_spring)) {
            spring_energy(mris)
        } else {
            0.0
        };
        let l_tps = w(parms.l_targetpointset);
        let sse_tps = match tps {
            Some(t) if some(l_tps) => t.cost_and_grad(g, io, mris, l_tps, None)?,
            _ => 0.0,
        };
        // the curvature's error: its fits made (they print for the diagnostic vertex), its sum
        // dropped (FS-1306)
        let mut fits = None;
        if some(l_curv) {
            if diag.is_some() {
                curv::quadratic_curvature_sse(g, io, mris, l_curv)?;
            } else {
                fits = Some(fits_by_place(g, io, mris, lay, c)?);
            }
        }
        let terms: [(&str, f64); 7] = [
            ("sse_repulse", l_rep * repulse),
            ("sse_spring", w(parms.l_spring) * spring),
            ("sse_tspring", l_tsp * tspring),
            ("sse_curv", 0.0),
            (
                "sse_val",
                if some(l_int) && !fzero(l_int) {
                    l_int * val
                } else {
                    0.0
                },
            ),
            (
                "sse_loc",
                if some(l_loc) && by_location {
                    l_loc * loc
                } else {
                    0.0
                },
            ),
            ("sse_tps", l_tps * sse_tps),
        ];
        let sse = terms.iter().fold(0.0f64, |s, t| s + t.1);
        if parms.log_sse_count == 0 {
            parms.log_sse = io.env.get("FREESURFER_logSSE").is_some();
        }
        parms.log_sse_count += 1;
        if parms.log_sse {
            log_sse(io.out, mris, parms, &terms, sse);
        }
        Ok(Errors { rms, sse, fits })
    }
}

impl Placement<'_> {
    /// `mrisTrackTotalDistanceNew`: each unripped vertex's step along its normal added to its way.
    fn track(&mut self) {
        for (i, w) in self.way.iter_mut().enumerate() {
            if !self.m.rip[i] {
                let (d, n) = (self.m.od[i], self.nrm[i]);
                *w += d[0] * n[0] + d[1] * n[1] + d[2] * n[2];
            }
        }
    }

    /// The columns put into the surface: positions, gradient, step, crops, the way moved, the
    /// positions before the last step (`t2x`, ...); the marks cleared.
    fn put(&self, mris: &mut Mris, threads: usize) {
        self.m.write(mris, &self.lay, threads);
        for (&v, n) in self.lay.vno.iter().zip(&self.nrm) {
            let v = mris.vertex_mut(v as usize);
            [v.nx, v.ny, v.nz] = *n;
        }
        for (&v, (&w, b)) in self.lay.vno.iter().zip(self.way.iter().zip(&self.back)) {
            let v = mris.vertex_mut(v as usize);
            v.curv = w;
            v.marked = 0;
            [v.t2x, v.t2y, v.t2z] = *b;
        }
    }

    /// The edges' lengths and unit vectors as the last gradient left them (where the vertices were
    /// before the last step): a later look at the corners' angles can read them (FS-537).
    fn last_edges(&self, mris: &mut Mris) {
        for (&v, b) in self.lay.vno.iter().zip(&self.back) {
            let v = mris.vertex_mut(v as usize);
            [v.x, v.y, v.z] = *b;
        }
        let mut edges = mris.edges.take();
        for e in edges.iter_mut().flat_map(|e| e.iter_mut()) {
            let [a, b] = [0, 1].map(|k| stuff_vertex_coords(mris, e.vtxno[k]));
            e.len = surf_grad_unit_vector(&a, &b, &mut e.u).to_f64();
        }
        mris.edges = edges;
    }

    fn show_to(&self, trace: &mut Trace, name: &str, mris: &mut Mris, x: f64) {
        if let Some(see) = trace.see.as_mut() {
            self.put(mris, 1);
            see(name, mris, x);
        }
    }
}

#[inline]
fn add(d: &mut P, s: P) {
    for k in 0..3 {
        d[k] += s[k];
    }
}

/// The bucket of vertex `vno` at `p`: read straight, or the one asked for before.
#[inline]
fn bucket<'b>(cells: &'b Cells, asked: &'b Option<Buckets>, vno: usize, p: P) -> Option<&'b [u32]> {
    match asked {
        Some(a) => a[vno].as_deref(),
        None => cells.bucket(p),
    }
}

/// Whether the loop reads only the normals and the area of the metric properties: no spring energy
/// (it reads the distances), no points of the user's (their mapping reads the vertices' areas), a surface that is not oriented as a sphere or a plane, no diagnostic
/// vertex, and `MRIScomputeMetricProperties` not told otherwise.
fn is_light(g: &Globals, io: &Io, mris: &Mris, parms: &IntegrationParms) -> bool {
    let other = [
        "FS_FASTER_MP",
        "FREESURFER_OLD_MRIScomputeMetricProperties",
        "FREESURFER_NEW_MRIScomputeMetricProperties",
    ];
    fzero(f64::from(parms.l_spring))
        && parms.l_targetpointset == 0.0
        && mris.status == MrisStatus::SURFACE
        && g.gdiag_no < 0
        && other.iter().all(|v| io.env.get(v).is_none())
}

/// The curvature fits' constant terms by place ([`curv::constant`], and [`curv::constant_general`]
/// where that leaves one); all of them by FreeSurfer's own matrices ([`curv::constants`]), which
/// print and note, when a fit fails.
fn fits_by_place(
    g: &mut Globals,
    io: &mut Io,
    mris: &mut Mris,
    lay: &Layout,
    c: &Cols<'_>,
) -> Result<Vec<Option<f32>>, Fatal> {
    let n = lay.len();
    let mut out = vec![None; n];
    let ps = par::parts(g.threads, n);
    let rest = par::run_parts(&ps, par::cut(&mut out, &ps), |lo, _, out| {
        let mut rest = Vec::new();
        for (i, e) in out.iter_mut().enumerate() {
            let i = lo + i;
            if c.rip[i] {
                continue;
            }
            let near = lay.all.list(i).iter().map(|&u| c.pos[u as usize]);
            *e = curv::constant(c.pos[i], c.nrm[i], near);
            if e.is_none() {
                rest.push(i);
            }
        }
        rest
    });
    // the few whose numbers are out of the ordinary, through the general factorization
    let mut quiet = true;
    let rest: Vec<usize> = rest.into_iter().flatten().collect();
    if !rest.is_empty() {
        // (the surface may not have followed the columns)
        for (i, &v) in lay.vno.iter().enumerate() {
            let v = mris.vertex_mut(v as usize);
            [v.x, v.y, v.z] = c.pos[i];
            [v.nx, v.ny, v.nz] = c.nrm[i];
        }
    }
    for i in rest {
        out[i] = curv::constant_general(mris, lay.vno[i] as usize);
        quiet &= out[i].is_some();
    }
    if quiet {
        return Ok(out);
    }
    let e = curv::constants(g, io, mris)?;
    Ok(lay.vno.iter().map(|&v| e[v as usize]).collect())
}

/// `MRISpositionSurface(mris, mri_brain, mri_smooth, parms)`: the surface moved towards its
/// vertices' target intensities (`val` in `mri_brain`, the gradient's scale `val2`) or locations
/// (`targx`, ...), smooth and through none of its own faces, in at most `parms->niterations`
/// iterations (the module's text); `parms->start_t` becomes the count of iterations so far and
/// `parms->dt` its value at the start. `tps`: the points the user set, which `parms->l_targetpointset`
/// weighs. Its lines on standard output: the parameters, one line per
/// iteration (`<n>: dt: <step>, sse=<error>, rms=<root mean square> (<fall>%)`), one per halving of
/// the step, the minutes. `trace` is the probes' view.
///
/// The weights the ported caller can set: intensity, location, the original surface's repulsion,
/// repulsion, the springs, curvature. The others end the program with an error naming them.
#[allow(clippy::too_many_arguments)]
pub fn position_surface(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    dir: Option<&Path>,
    mris: &mut Mris,
    mri_brain: &Mri,
    mri_smooth: &Mri,
    parms: &mut IntegrationParms,
    args: PlaceArgs,
    mut tps: Option<&mut SurfacePointSet>,
    trace: &mut Trace,
) -> Result<(), Fatal> {
    refuse(g, io, parms)?;
    let start = std::time::Instant::now();
    let _ = writeln!(io.out, "Entering MRISpositionSurface()");
    let min = |a: f64, b: f64| if a <= b { a } else { b };
    let max_mm = min(
        MAX_ASYNCH_MM,
        f64::from({
            let m = |a: f32, b: f32| if a <= b { a } else { b };
            m(mri_smooth.xsize, m(mri_smooth.ysize, mri_smooth.zsize)) / 2.0
        }),
    );
    let _ = writeln!(io.out, "  max_mm = {}", g64(max_mm));
    let _ = writeln!(
        io.out,
        "  MAX_REDUCTIONS = {MAX_REDUCTIONS}, REDUCTION_PCT = {}",
        g64(REDUCTION_PCT)
    );
    let _ = writeln!(
        io.out,
        "  parms->check_tol = {}, niterations = {}",
        args.check_tol, parms.niterations
    );
    let nv = usize::try_from(mris.nvertices).unwrap_or(0);
    let diag = usize::try_from(g.gdiag_no).ok().filter(|&d| d < nv);
    if let Some(d) = diag.filter(|&d| d > 0) {
        let v = mris.vertex(d);
        let t = |a: f32, b: f32, c: f32| format!("[{},{},{}]", g32(a), g32(b), g32(c));
        let _ = writeln!(
            io.out,
            "vno={d}  v->val={} v->d={} v->marked={}, v->ripflag={}, xyz={}; txyz={}; nxyz={};",
            g32(v.val),
            g32(v.d),
            v.marked,
            v.ripflag,
            t(v.x, v.y, v.z),
            t(v.targx, v.targy, v.targz),
            t(v.nx, v.ny, v.nz)
        );
    }
    let _ = io.out.flush();
    let mut args = args;
    if args.location_move_len != LOCATION_MOVE_LEN && !fzero(f64::from(parms.l_location)) {
        // FS-1863
        g.notices.add(
            &FS_1863,
            format!(
                "--location-mov-len {}: FreeSurfer's force towards the target locations keeps its own length, {LOCATION_MOVE_LEN} mm",
                g64(args.location_move_len)
            ),
        );
        if g.notices.reproduce() {
            args.location_move_len = LOCATION_MOVE_LEN;
        }
    }
    let base_dt = parms.dt;
    if g.gdiag & DIAG_WRITE != 0 {
        ensure_log(io, dir, mris, parms, "MRISpositionSurface", 495)?;
        log_parms_fp(g, io, mris, parms);
    }
    if g.gdiag & DIAG_SHOW != 0 {
        let first = !parms.log_first_done;
        parms.log_first_done = true;
        log_integration_parms(g, io.env, &mut *io.out, mris, parms, first);
    }

    // the arrays of the metric properties kept from step to step
    sg.mp_retain();
    clear_momentum(mris);
    compute_metric_properties(g, sg, io, mris)?;
    store_metric_properties(mris);
    compute_normals(g, sg, io, mris);
    clear_d(mris);
    clear_curvature(mris);
    if parms.write_iterations > 0 && g.gdiag & DIAG_WRITE != 0 && parms.start_t == 0 {
        write_snapshot(g, io, dir, mris, parms, 0)?;
    }

    let mut p = Placement::new(g, io, mris, parms, mri_brain, mri_smooth, args)?;
    let mut stepper = Stepper::new(trace.slow);
    stepper.where_they_are = trace.where_they_are;
    let mut here = p.errors(g, sg, io, mris, parms, None, tps.as_deref_mut())?;
    show(g, io, parms, -1, 0.0, &here, -1.0);
    p.show_to(trace, "start", mris, here.sse);

    let by_location = !fzero(f64::from(parms.l_location));
    let mut dt = parms.dt;
    let mut reductions = 0;
    let mut n = parms.start_t;
    let end = parms.start_t.wrapping_add(parms.niterations);
    while n < end {
        parms.t = n;
        stepper.begin();
        let t = tps.as_deref_mut();
        p.gradient(g, sg, io, dir, mris, parms, here.fits.as_ref(), t)?;
        p.show_to(trace, "grad", mris, 0.0);
        let (mut now, mut delta_t);
        loop {
            p.back.clone_from(&p.m.pos);
            let (momentum, step) = (parms.momentum as f32, dt as f32);
            delta_t = stepper.step(g, io, mris, &p.lay, &mut p.m, momentum, step, max_mm as f32)?;
            parms.t = n + 1;
            p.show_to(trace, "step", mris, delta_t);
            p.metric(g, sg, io, mris)?;
            p.show_to(trace, "metric", mris, 0.0);
            now = p.errors(g, sg, io, mris, parms, Some(n), tps.as_deref_mut())?;
            let by_tol = args.check_tol != 0 && (here.rms - now.rms) / here.rms < parms.tol;
            let by_sse = !by_location && 100.0 * (here.sse - now.sse) / here.sse < parms.tol;
            let by_rms = args.check_tol == 0 && !by_location && now.rms > here.rms - 0.05;
            let mut done = true;
            if by_tol || by_sse || by_rms {
                reductions += 1;
                parms.dt *= REDUCTION_PCT;
                dt = parms.dt;
                for (o, &r) in p.m.od.iter_mut().zip(&p.m.rip) {
                    if !r {
                        *o = [0.0; 3];
                    }
                }
                let _ = writeln!(
                    io.out,
                    "rms = {}/{}, sse={}/{}, time step reduction {reductions} of {} to {}  {} {} {}",
                    f(now.rms, 5, 4),
                    f(here.rms, 5, 4),
                    f(now.sse, 2, 1),
                    f(here.sse, 2, 1),
                    MAX_REDUCTIONS + 1,
                    f(dt, 2, 3),
                    i32::from(by_tol),
                    i32::from(by_sse),
                    i32::from(by_rms)
                );
                if !by_location && now.rms > here.rms {
                    let _ = writeln!(io.out, "   RMS increased, rejecting step");
                    mris.dist_nsize = 0;
                    p.m.pos.clone_from(&p.back);
                    p.metric(g, sg, io, mris)?;
                    done = reductions > MAX_REDUCTIONS;
                }
            }
            if done {
                break;
            }
        }
        p.track();
        show(g, io, parms, n, delta_t, &now, here.rms);
        if parms.write_iterations > 0
            && (n + 1) % parms.write_iterations == 0
            && g.gdiag & DIAG_WRITE != 0
        {
            p.put(mris, g.threads);
            write_snapshot(g, io, dir, mris, parms, n + 1)?;
        }
        if let Some(d) = diag {
            let [x, y, z] = vertex_to_voxel(g, sg, io, mris, mris.vertex(d), mri_brain)?;
            let v = mris.vertex(d);
            let (f1, f0) = (|x: f32| f(f64::from(x), 2, 1), |x: f64| f(x, 2, 0));
            let _ = writeln!(
                io.out,
                "v {d}: ({}, {}, {}), vox = ({}, {} {})",
                f1(v.x),
                f1(v.y),
                f1(v.z),
                f0(x),
                f0(y),
                f0(z)
            );
        }
        n += 1;
        if reductions > MAX_REDUCTIONS {
            let _ = writeln!(
                io.out,
                "  maximum number of reductions reached, breaking from loop"
            );
            let _ = io.out.flush();
            break;
        }
        here = now;
    }
    if p.edges.is_some() {
        p.last_edges(mris);
    }
    p.put(mris, g.threads);
    if p.light {
        compute_metric_properties(g, sg, io, mris)?;
    }
    parms.start_t = n;
    parms.dt = base_dt;
    if g.gdiag & DIAG_SHOW != 0 {
        let ms = start.elapsed().as_millis() as f32;
        let _ = writeln!(
            io.out,
            "positioning took {} minutes",
            f(f64::from(ms / (60.0 * 1000.0)), 2, 1)
        );
    }
    if g.gdiag & DIAG_WRITE != 0 {
        parms.fp = None;
    }
    sg.mp_release();
    let c = stepper.counts;
    if c.missed + c.extra > 0 {
        g.notices.add(
            &FS_1862,
            format!(
                "a placement step tried again after its error rose: the faces are looked for where the rejected try put them, as FreeSurfer does: {} pairs that meet not seen, {} seen by that alone",
                c.missed, c.extra
            ),
        );
    }
    trace.counts = add_counts(trace.counts, stepper.counts);
    Ok(())
}

fn add_counts(a: Counts, b: Counts) -> Counts {
    Counts {
        steps: a.steps + b.steps,
        one_by_one: a.one_by_one + b.one_by_one,
        filled: a.filled + b.filled,
        again: a.again + b.again,
        left: a.left + b.left,
        missed: a.missed + b.missed,
        extra: a.extra + b.extra,
    }
}

/// `%g` of a `double`, of a `float`.
fn g64(x: f64) -> String {
    larmorx_core::cfmt::g(x, 6)
}

fn g32(x: f32) -> String {
    g64(f64::from(x))
}

/// The weights of the terms no ported caller can set.
fn refuse(g: &mut Globals, io: &mut Io, p: &IntegrationParms) -> Result<(), Fatal> {
    let w = |x: f32| f64::from(x);
    for (name, x) in [
        ("l_angle", w(p.l_angle)),
        ("l_area", w(p.l_area)),
        ("l_parea", w(p.l_parea)),
        ("l_nlarea", w(p.l_nlarea)),
        ("l_nldist", w(p.l_nldist)),
        ("l_dist", w(p.l_dist)),
        ("l_corr", w(p.l_corr)),
        ("l_pcorr", w(p.l_pcorr)),
        ("l_lap", w(p.l_lap)),
        ("l_nlspring", w(p.l_nlspring)),
        ("l_spring_norm", w(p.l_spring_norm)),
        ("l_nltspring", w(p.l_nltspring)),
        ("l_repulse_ratio", w(p.l_repulse_ratio)),
        ("l_sphere", w(p.l_sphere)),
        ("l_external", w(p.l_external)),
        ("l_grad", w(p.l_grad)),
        ("l_shrinkwrap", w(p.l_shrinkwrap)),
        ("l_expandwrap", w(p.l_expandwrap)),
        ("l_tsmooth", w(p.l_tsmooth)),
        ("l_thick_min", w(p.l_thick_min)),
        ("l_thick_parallel", w(p.l_thick_parallel)),
        ("l_thick_normal", w(p.l_thick_normal)),
        ("l_thick_spring", w(p.l_thick_spring)),
        ("l_dura", w(p.l_dura)),
        ("l_histo", w(p.l_histo)),
        ("l_map", p.l_map),
        ("l_map2d", p.l_map2d),
    ] {
        if !fzero(x) {
            let msg = format!("MRISpositionSurface: the {name} term is not ported yet (larmorx)");
            log::error_exit(g, io.err, ERROR_BADPARM, &msg)?;
        }
    }
    Ok(())
}
