// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! An integration in compact arrays (relay 79 of track C; speed, for `mris_register`).
//!
//! `MRISintegrate` with a line minimization asks for the surface's error at about eight steps along
//! the gradient, each time moving the surface, projecting it onto its sphere, computing every
//! metric property and putting it back; then it takes the best step, computes the properties
//! again and the error twice. [`Mesh`] keeps what does not change during an integration
//! (the faces, the neighbours with their original distances, the curvatures) in compact arrays,
//! and computes from the positions only what the step reads: along the line the faces' areas,
//! the distances and the error ([`Mesh::sse_at`]); after the step also the faces' and vertices'
//! normals ([`settle`]); the gradient's terms and their averaging
//! ([`gradient`]). The operations and their order are those of the functions they stand for, so
//! every number is the same, bit for bit; the surface's own properties are computed when the
//! integration ends or something else asks for them ([`refresh`]).
//!
//! It serves a parameterized sphere (since relay 82 of track D also `mris_sphere`'s sphere, whose
//! vertices keep their distances to the sampled neighbours of 7 rings) whose error has the area,
//! distance, spring and correlation terms of one field only ([`Mesh::of`] gives none otherwise), and it gives no answer (the
//! surface's own functions then run) where these would do more than compute: a face without an
//! area, a vertex whose normal vanishes (FreeSurfer moves it at random), a position at the
//! origin, a value that is not a number.
//!
//! Threads: every array is computed on the run's threads; every sum is made in FreeSurfer's order
//! (its reproducible ranges, or one after the other), so the result is the same at any thread
//! count.

use std::sync::Arc;

use larmorx_core::math::{Libm, acos};
use larmorx_core::thinlist::ThinList;
use larmorx_freesurfer_core::diag::{self, DIAG_SHOW, DIAG_WRITE};
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::Fatal;
use larmorx_freesurfer_core::matrix_ops::fzero;
use larmorx_freesurfer_core::utils::fast_approx_atan2f_choice;
use larmorx_freesurfer_surf::aaa::{MrisStatus, SurfGlobals};
use larmorx_freesurfer_surf::coords::Io;
use larmorx_freesurfer_surf::mp::{romp_partials, romp_total};
use larmorx_freesurfer_surf::mris::{Mris, Vertex, VertexTopology};
use larmorx_freesurfer_surf::mrisp_make::{PairSampler, Sampler};
use larmorx_freesurfer_surf::{dist, facenorm, mp, par, valmarks};

use crate::averages::{Averager, Lane};
use crate::corr::{D_DIST, DEFAULT_STD};
use crate::far;
use crate::parms::{INTEGRATE_LINE_MINIMIZE, IntegrationParms};

/// A mesh's lists of neighbours, its own or the surface's.
#[derive(Clone, Copy)]
struct Lists<'a> {
    off: &'a [u32],
    nbr: &'a [i32],
    orig: &'a [f32],
    theirs: Option<(&'a [VertexTopology], &'a [Vertex])>,
}

impl<'a> Lists<'a> {
    fn new(m: (&'a [u32], &'a [i32], &'a [f32], bool), mris: &'a Mris) -> Lists<'a> {
        let (off, nbr, orig, yes) = m;
        let theirs = theirs(yes, mris);
        Lists {
            off,
            nbr,
            orig,
            theirs,
        }
    }

    /// A vertex's neighbours and its original distances to them.
    #[inline]
    fn of(&self, vno: usize) -> (&'a [i32], &'a [f32]) {
        let (a, b) = (self.off[vno] as usize, self.off[vno + 1] as usize);
        match self.theirs {
            None => (&self.nbr[a..b], &self.orig[a..b]),
            Some((t, v)) => (first(&t[vno].v, b - a), first(&v[vno].dist_orig, b - a)),
        }
    }
}

/// The surface's records, where a mesh reads its lists there.
fn theirs(yes: bool, mris: &Mris) -> Option<(&[VertexTopology], &[Vertex])> {
    if !yes {
        return None;
    }
    let (t, v) = (&mris.vertices_topology, &mris.vertices);
    Some((t.as_deref()?, v.as_deref()?))
}

/// The distances of vertex `vno` to its neighbours `list`, at `pos`.
#[inline]
fn distances_into(pos: &[[f32; 4]], vno: usize, list: &[i32], out: &mut [f32]) {
    if list.len() >= far::MANY {
        far::fill(pos, pos[vno], list, out);
        return;
    }
    if list.is_empty() {
        return;
    }
    let v = Sphere::of(pos[vno]);
    for (o, &j) in out.iter_mut().zip(list) {
        *o = v.distance(pos[j as usize]);
    }
}

/// The first `n` of a surface's list ([`Mesh::of`] has seen that it has them).
#[inline]
fn first<T: Copy>(list: &Option<ThinList<T>>, n: usize) -> &[T] {
    &list.as_deref().unwrap_or(&[])[..n]
}

/// The room the surface keeps for a vertex's distances.
type Room = Option<ThinList<f32>>;

/// The distances [`Mesh::properties`] computed: in the steps' own array, or in the room each vertex of the
/// surface has for its own: its list, or while it has none (`MRISfreeDistsButNotOrig`) the one
/// kept for it. The surface's own distances are made anew before anything else reads them ([`refresh`]).
#[derive(Clone, Copy)]
struct Dists<'a> {
    off: &'a [u32],
    dist: &'a [f32],
    theirs: Option<(&'a [Vertex], &'a [Room])>,
}

impl<'a> Dists<'a> {
    fn new(m: (&'a [u32], &'a [f32], bool), mris: &'a Mris) -> Dists<'a> {
        let (off, dist, yes) = m;
        let kept = mris.dist_storage.as_deref().unwrap_or(&[]);
        let theirs = theirs(yes, mris).map(|(_, v)| (v, kept));
        Dists { off, dist, theirs }
    }

    #[inline]
    fn of(&self, vno: usize) -> &'a [f32] {
        let (a, b) = (self.off[vno] as usize, self.off[vno + 1] as usize);
        match self.theirs {
            None => &self.dist[a..b],
            Some((v, kept)) => match &v[vno].dist {
                None => first(&kept[vno], b - a),
                list => first(list, b - a),
            },
        }
    }
}

/// An area (square millimetres) below which a face's corners are looked at one by one.
pub(crate) const SMALL_AREA: f32 = 1e-6;

/// Three values (x, y, z) at each corner of a face.
type Corners = [[f32; 3]; 3];

/// What an integration's errors are computed from.
pub struct Mesh {
    /// Each unripped face's corners and number, in the faces' order; the original areas.
    faces: Vec<[u32; 3]>,
    orig_area: Vec<f32>,
    /// The ranges of [`Mesh::faces`] that are FreeSurfer's ranges of the faces.
    face_ranges: Vec<(i32, i32)>,
    /// Each vertex's unripped neighbours (none for a ripped vertex) with their original distances;
    /// with `theirs` the last two are empty: the surface's own lists serve ([`Lists`]).
    off: Vec<u32>,
    nbr: Vec<i32>,
    orig: Vec<f32>,
    /// The lists are long and no vertex is ripped: they stay where they are (a copy of `mris_sphere`'s
    /// is 70 MB), and the distances go where the surface keeps its own ([`Dists`]).
    theirs: bool,
    /// How many of them, the first ones, are within 1 hop; empty: all.
    near: Vec<u32>,
    /// The surface's status is a sphere's, not a parameterized one's: its distance error's scale
    /// leaves the negative area out.
    sphere: bool,
    /// The original distances may be asked for: `false` where the weights left them unlooked at.
    apart: bool,
    rip: Vec<bool>,
    curv: Vec<f32>,
    sampler: Option<Arc<PairSampler>>,
    /// The room of a computation: the positions with their lengths, the faces' areas, a value per
    /// vertex.
    pos: Vec<[f32; 4]>,
    area: Vec<f32>,
    value: Vec<f64>,
    /// The positions and the gradients a line begins with, once `line` is set.
    from: Vec<[f32; 4]>,
    along: Vec<[f32; 4]>,
    line: bool,
    /// The error of the surface as it stands (`MRIScomputeSSE`); `None` when it has changed
    /// since.
    pub known: Option<f64>,
    /// The rest is for whole steps ([`settle`], [`gradient`]): `None` where a vertex's list of
    /// faces is not in the faces' order.
    steps: Option<Steps>,
}

/// The arrays of whole steps, all of the surface as it stands while `fresh`.
struct Steps {
    /// Each vertex's unripped faces (4 times the face, plus the corner), in order.
    off: Vec<u32>,
    face: Vec<u32>,
    /// The faces' unit normals, turned outwards or not as the area's sign says; the vertices'.
    face_norm: Vec<[f32; 3]>,
    norm: Vec<[f32; 3]>,
    /// The distances, as [`Mesh::nbr`] (see [`Dists`]).
    dist: Vec<f32>,
    /// Room for one vector per corner ([`Steps::corners`]; given back before the averaging, whose
    /// own room it then is) and for the gradient.
    corner: Vec<Corners>,
    grad: Vec<Lane>,
    avg_dist: f64,
    /// These arrays hold for [`Mesh::pos`], and [`Mesh::pos`] is the surface's.
    fresh: bool,
    /// The surface's own metric properties are older than its positions.
    stale: bool,
}

impl std::fmt::Debug for Mesh {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Mesh({} faces)", self.faces.len())
    }
}

/// The surface has moved: its known errors are gone.
pub fn forget(parms: &mut IntegrationParms) {
    if let Some(m) = parms.mesh.as_mut() {
        m.known = None;
        if let Some(s) = m.steps.as_mut() {
            s.fresh = false;
        }
    }
}

/// A line begins: the surface's positions and gradient are read anew.
pub fn new_line(parms: &mut IntegrationParms) {
    if let Some(m) = parms.mesh.as_mut() {
        m.new_line();
    }
}

/// The surface's metric properties computed (`MRIScomputeMetricProperties`) when [`settle`] left
/// them behind its positions.
pub fn refresh(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    mris: &mut Mris,
    parms: &mut IntegrationParms,
) -> Result<(), Fatal> {
    let steps = parms.mesh.as_mut().and_then(|m| m.steps.as_mut());
    if let Some(s) = steps
        && std::mem::replace(&mut s.stale, false)
    {
        // (the surface's own computation has more need of the corners' room)
        s.corner = Vec::new();
        behind(g, sg, io, mris)?;
    }
    Ok(())
}

/// The metric properties [`settle`] left behind (counted when the step was taken).
fn behind(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    mris: &mut Mris,
) -> Result<(), Fatal> {
    sg.mp_calls = sg.mp_calls.wrapping_sub(1);
    mp::compute_metric_properties(g, sg, io, mris)?;
    Ok(())
}

/// After a step: the surface projected onto its sphere (`mrisProjectSurface`) and its metric
/// properties computed, in the mesh where it serves (the surface keeps its old ones but for the
/// areas' sums and the mean distance, until [`refresh`]), else in the surface.
pub fn settle(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    mris: &mut Mris,
    parms: &mut IntegrationParms,
) -> Result<(), Fatal> {
    forget(parms);
    if let Some(mesh) = parms.mesh.as_mut()
        && mesh.steps.is_some()
    {
        mesh.line_over();
        mesh.project(mris);
        parms.mesh = hold(g, sg, io, mris, parms)?;
        if parms.mesh.as_ref().is_some_and(|m| m.known.is_some()) {
            sg.mp_calls = sg.mp_calls.wrapping_add(1);
            return Ok(());
        }
        mp::compute_metric_properties(g, sg, io, mris)?;
        return Ok(());
    }
    crate::project::project_surface(g, sg, io, mris)?;
    mp::compute_metric_properties(g, sg, io, mris)?;
    Ok(())
}

/// The mesh made to hold for the surface as it stands (its arrays, its errors: `known`), or
/// left without where it does not serve.
fn hold(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    mris: &mut Mris,
    parms: &mut IntegrationParms,
) -> Result<Option<Box<Mesh>>, Fatal> {
    let Some(mut mesh) = parms.mesh.take() else {
        return Ok(None);
    };
    let ok = mesh.properties(g.threads.max(1), sg, mris);
    if ok {
        mesh.known = mesh.errors_here(g, sg, io, mris, parms)?;
    }
    let ok = ok && mesh.known.is_some();
    if ok {
        // (the copy the surface's own computation keeps for its next call: not needed now)
        sg.mp_spare = None;
    }
    if let Some(s) = mesh.steps.as_mut() {
        (s.fresh, s.stale) = (ok, ok);
    }
    Ok(Some(mesh))
}

/// An integration begins: the surface's mesh and the numbering of its vertices, where they
/// serve; its metric properties are those of its positions.
pub fn begin(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    mris: &mut Mris,
    parms: &mut IntegrationParms,
) -> Result<(), Fatal> {
    parms.averager = Averager::of(mris).map(Box::new);
    if parms.averager.is_none() {
        // relay 73 of track D: the 1-hop lists in one array for the averaging
        sg.ring_retain(mris);
    }
    parms.mesh = Mesh::of(g, io, mris, parms).map(Box::new);
    if parms.mesh.as_ref().is_some_and(|m| m.steps.is_some()) {
        parms.mesh = hold(g, sg, io, mris, parms)?;
        if let Some(s) = parms.mesh.as_mut().and_then(|m| m.steps.as_mut()) {
            s.stale = false;
        }
    }
    Ok(())
}

/// An integration ends: the mesh and the numbering dropped, then the surface's metric properties
/// made those of its positions (in this order, or both would be in memory at once).
pub fn end(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    mris: &mut Mris,
    parms: &mut IntegrationParms,
) -> Result<(), Fatal> {
    let steps = parms.mesh.as_ref().and_then(|m| m.steps.as_ref());
    let stale = steps.is_some_and(|s| s.stale);
    (parms.mesh, parms.averager) = (None, None);
    sg.ring_release();
    if stale {
        behind(g, sg, io, mris)?;
    }
    Ok(())
}

/// The gradient of one step (the distance, nonlinear area, area and correlation terms, then
/// `averages` passes of averaging), from the mesh; `false` where it does not serve: the
/// surface's own terms are then to be computed (its properties made anew here).
pub fn gradient(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    mris: &mut Mris,
    parms: &mut IntegrationParms,
    averages: i32,
) -> Result<bool, Fatal> {
    let Some(mut mesh) = parms.mesh.take() else {
        return Ok(false);
    };
    let done = mesh.gradient(g, sg, io, mris, parms, averages)?;
    parms.mesh = Some(mesh);
    if !done {
        refresh(g, sg, io, mris, parms)?;
    }
    Ok(done)
}

/// `DZERO(d)`.
fn dzero(d: f64) -> bool {
    d.abs() < 1e-15
}

impl Mesh {
    /// See [`new_line`].
    pub fn new_line(&mut self) {
        self.line = false;
        if let Some(s) = self.steps.as_mut() {
            s.corner = Vec::new();
        }
    }

    /// A line is over: the room of its positions and gradients given back (the corners' is made next).
    fn line_over(&mut self) {
        self.line = false;
        (self.from, self.along) = (Vec::new(), Vec::new());
    }

    /// The mesh of a surface about to be integrated with `parms`; `None` where the errors need
    /// more than it holds.
    pub fn of(g: &mut Globals, io: &Io, mris: &mut Mris, parms: &IntegrationParms) -> Option<Mesh> {
        // every term of the error or the gradient that the mesh does not compute
        let others = [
            parms.l_nldist,
            parms.l_tspring,
            parms.l_curv,
            parms.l_sphere,
            parms.l_lap,
            parms.l_pcorr,
            parms.l_nlspring,
            parms.l_repulse,
            parms.l_repulse_ratio,
            parms.l_tsmooth,
            parms.l_thick_min,
            parms.l_thick_parallel,
            parms.l_thick_normal,
            parms.l_thick_spring,
            parms.l_intensity,
            parms.l_location,
            parms.l_targetpointset,
            parms.l_dura,
            parms.l_histo,
            parms.l_grad,
            parms.l_shrinkwrap,
            parms.l_expandwrap,
        ];
        let sphere = mris.status == MrisStatus::SPHERE;
        if !(sphere || mris.status == MrisStatus::PARAMETERIZED_SPHERE)
            || mris.patch != 0
            || mris.noscale != 0
            // (the surface's status says onto what it is projected, not these: an ellipsoid's is
            // `mris_sphere`'s, whose surface is a sphere; the line's longest step is the same)
            || !(parms.projection == 3 || (sphere && parms.projection == 1))
            || parms.integration_type != INTEGRATE_LINE_MINIMIZE
            || others.iter().any(|&w| w != 0.0)
            || parms.flags & crate::corr::IP_USE_MULTIFRAMES != 0
            || parms.vsmoothness.is_some()
            || parms.geometry_error.is_some()
            || parms.external_sse.is_some()
            || parms.abs_norm != 0
            || (!fzero(f64::from(parms.l_corr)) && parms.mrisp_template.is_none())
            || io.env.get("FREESURFER_logSSE").is_some()
            || io.env.get("FS_FASTER_MP").is_some()
            || io
                .env
                .get("FREESURFER_OLD_MRIScomputeMetricProperties")
                .is_some()
            || (g.gdiag & DIAG_SHOW != 0 && diag::verbose_on(g))
            // (`mris_sphere -debug`: its status lines show the RMS of the angles, whose signs every
            // projection of a trial can turn, and the mesh leaves the faces' angles alone)
            || (sphere && g.gdiag & DIAG_SHOW != 0)
        {
            return None;
        }
        let nv = usize::try_from(mris.nvertices).ok()?;
        let nf = usize::try_from(mris.nfaces).ok()?;
        let rip: Vec<bool> = (0..nv).map(|v| mris.vertex(v).ripflag != 0).collect();
        let mut faces = Vec::with_capacity(nf);
        let mut orig_area = Vec::with_capacity(nf);
        let mut face_ranges = Vec::new();
        for (lo, hi) in romp_partials(0, mris.nfaces) {
            let first = faces.len() as i32;
            for fno in lo as usize..hi as usize {
                if mris.face(fno).ripflag != 0 {
                    continue;
                }
                orig_area.push(facenorm::get_face_norm(mris, fno).orig_area);
                let v = mris.face(fno).v;
                faces.push([
                    u32::try_from(v[0]).ok()?,
                    u32::try_from(v[1]).ok()?,
                    u32::try_from(v[2]).ok()?,
                ]);
            }
            face_ranges.push((first, faces.len() as i32));
        }
        let mut off = Vec::with_capacity(nv + 1);
        let (mut nbr, mut origs) = (Vec::new(), Vec::new());
        off.push(0u32);
        let far = (0..nv).any(|v| mris.topology(v).vtotal != mris.topology(v).vnum);
        // (the spring's energy and pull are of the nearest neighbours only)
        if far && !(sphere && dzero(f64::from(parms.l_spring))) {
            return None;
        }
        let theirs = far && !rip.contains(&true);
        let mut near = Vec::with_capacity(if far { nv } else { 0 });
        if !theirs {
            nbr.reserve_exact(6 * nv + 12);
            origs.reserve_exact(6 * nv + 12);
        }
        // (without a distance term no original distance is asked for: `mris_sphere -q`'s are all 0)
        let apart = !dzero(f64::from(parms.l_dist));
        for vno in 0..nv {
            let (v, vt) = (mris.vertex(vno), mris.topology(vno));
            let (mut count, mut within) = (0u32, 0u32);
            if !rip[vno] {
                let n = usize::try_from(vt.vtotal).ok()?;
                let list = vt.v.as_deref().unwrap_or(&[]).get(..n)?;
                let orig = v.dist_orig.as_deref();
                for (k, &j) in list.iter().enumerate() {
                    if rip[usize::try_from(j).ok()?] {
                        continue;
                    }
                    let o = *orig?.get(k)?;
                    // (a distance never found is left out, one of 0 tells of itself)
                    if apart && (o.is_nan() || o >= 1_000_000.0 || dzero(f64::from(o))) {
                        return None;
                    }
                    if !theirs {
                        nbr.push(j);
                        origs.push(o);
                    }
                    count += 1;
                    if k < usize::try_from(vt.vnum).unwrap_or(0) {
                        within = count;
                    }
                }
            }
            if far {
                near.push(within);
            }
            off.push(off[vno].checked_add(count)?);
        }
        let curv = (0..nv).map(|v| mris.vertex(v).curv).collect();
        Some(Mesh {
            area: vec![0.0; faces.len()],
            pos: vec![[0.0; 4]; nv],
            value: vec![0.0; nv],
            from: Vec::new(),
            along: Vec::new(),
            line: false,
            faces,
            orig_area,
            face_ranges,
            off,
            nbr,
            orig: origs,
            theirs,
            near,
            sphere,
            apart,
            rip,
            curv,
            sampler: None,
            known: None,
            steps: None,
        })
        .map(|mut m| {
            m.steps = Steps::of(g, mris, &m);
            m
        })
    }

    /// The error with every vertex moved by `dt` times its gradient and projected
    /// (`MRIScomputeSSE_asThoughGradientApplied`); `None` where the surface must be moved.
    pub fn sse_at(
        &mut self,
        g: &mut Globals,
        sg: &SurfGlobals,
        io: &mut Io,
        mris: &Mris,
        parms: &IntegrationParms,
        dt: f64,
    ) -> Result<Option<f64>, Fatal> {
        let (r, threads) = (mris.radius, g.threads.max(1));
        if let Some(s) = self.steps.as_mut() {
            s.fresh = false;
        }
        if !self.line {
            let n = self.rip.len();
            self.from.resize(n, [0.0; 4]);
            self.along.resize(n, [0.0; 4]);
            let ps = par::parts(threads, n);
            let views: Vec<_> = par::cut(&mut self.from, &ps)
                .into_iter()
                .zip(par::cut(&mut self.along, &ps))
                .collect();
            par::run_parts(&ps, views, |lo, _, (from, along)| {
                for (k, (p, d)) in from.iter_mut().zip(along).enumerate() {
                    let v = mris.vertex(lo + k);
                    *p = [v.x, v.y, v.z, 0.0];
                    *d = [v.dx, v.dy, v.dz, 0.0];
                }
            });
            self.line = true;
        }
        let ps = par::parts(threads, self.pos.len());
        let (from, along, rip) = (&self.from, &self.along, &self.rip);
        let ok = par::run_parts(&ps, par::cut(&mut self.pos, &ps), |lo, _, out| {
            let mut ok = true;
            for (k, o) in out.iter_mut().enumerate() {
                let (x, d, rip) = (&from[lo + k], &along[lo + k], rip[lo + k]);
                let at = |k: usize| (f64::from(d[k]) * dt + f64::from(x[k])) as f32;
                let p = if rip {
                    [x[0], x[1], x[2]]
                } else {
                    onto([at(0), at(1), at(2)].map(f64::from), r)
                };
                *o = with_length(p);
                ok &= rip || o[3] >= f32::EPSILON;
            }
            ok
        })
        .into_iter()
        .all(|ok| ok);
        if !ok {
            return Ok(None);
        }
        self.sse(g, sg, io, mris, parms)
    }

    /// The error of the surface as it stands, its metric properties computed since it moved.
    pub fn sse_here(
        &mut self,
        g: &mut Globals,
        sg: &SurfGlobals,
        io: &mut Io,
        mris: &Mris,
        parms: &IntegrationParms,
    ) -> Result<Option<f64>, Fatal> {
        if self.steps.as_ref().is_some_and(|s| s.fresh) {
            return self.errors_here(g, sg, io, mris, parms);
        }
        if !self.place(g.threads, mris) {
            return Ok(None);
        }
        self.sse(g, sg, io, mris, parms)
    }

    /// The surface's positions with their lengths; `false` when an unripped vertex's has
    /// no length or is not a number.
    fn place(&mut self, threads: usize, mris: &Mris) -> bool {
        let n = self.pos.len();
        let ps = par::parts(threads.max(1), n);
        let verts = &mris.vertices.as_deref().unwrap_or(&[])[..n];
        let rip = &self.rip;
        par::run_parts(&ps, par::cut(&mut self.pos, &ps), |lo, hi, out| {
            let mut ok = true;
            for ((o, v), &rip) in out.iter_mut().zip(&verts[lo..hi]).zip(&rip[lo..hi]) {
                *o = with_length([v.x, v.y, v.z]);
                ok &= rip || o[3] >= f32::EPSILON;
            }
            ok
        })
        .into_iter()
        .all(|ok| ok)
    }

    /// The errors at [`Mesh::pos`].
    fn sse(
        &mut self,
        g: &mut Globals,
        sg: &SurfGlobals,
        io: &mut Io,
        mris: &Mris,
        parms: &IntegrationParms,
    ) -> Result<Option<f64>, Fatal> {
        let threads = g.threads.max(1);
        if !self.serves(parms) || !self.areas(threads, sg, mris) {
            return Ok(None);
        }
        let spring = !dzero(f64::from(parms.l_spring));
        let dist = if dzero(f64::from(parms.l_dist)) && !spring {
            0.0
        } else {
            let neg = if self.sphere {
                self.negative_areas(threads).0
            } else {
                0.0
            };
            self.distances(threads, mris, self.dist_scale(mris, neg), spring)
        };
        self.errors(g, sg, io, mris, parms, dist)
    }

    /// `orig_area / total_area` in `float`: a parameterized sphere's total is the sphere's.
    fn scale(&self, mris: &Mris) -> f32 {
        mris.orig_area / sphere_area(mris.radius)
    }

    /// Whether the mesh holds what `parms`' distance term asks for.
    fn serves(&self, parms: &IntegrationParms) -> bool {
        self.apart || dzero(f64::from(parms.l_dist))
    }

    /// `mrisComputeDistanceError`'s scale of the distances, for a surface of the negative area `neg`.
    fn dist_scale(&self, mris: &Mris, neg: f32) -> f64 {
        let total = sphere_area(mris.radius);
        let scale = if self.sphere && neg < total {
            mris.orig_area / (total - neg)
        } else {
            mris.orig_area / total
        };
        f64::from(scale.sqrt())
    }

    /// The areas in [`Mesh::area`] below 0: their sum, negated, and their faces' original areas'
    /// (`mrisOrientEllipsoid`'s, over FreeSurfer's ranges).
    fn negative_areas(&self, threads: usize) -> (f32, f32) {
        let orig = &self.orig_area;
        let sums = par::map_ranges(threads, &self.face_ranges, &self.area, |area, lo, hi| {
            let (mut n, mut o) = (0.0f64, 0.0f64);
            for (&a, &og) in area[lo..hi].iter().zip(&orig[lo..hi]) {
                // (an area here is never 0)
                if a < 0.0 {
                    n += f64::from(-a);
                    o += f64::from(og);
                }
            }
            (n, o)
        });
        let neg: Vec<f64> = sums.iter().map(|s| s.0).collect();
        let neg_orig: Vec<f64> = sums.iter().map(|s| s.1).collect();
        (
            romp_total(0.0, &neg) as f32,
            romp_total(0.0, &neg_orig) as f32,
        )
    }

    /// The error of the areas in [`Mesh::area`], the distances' sum `dist` (with a spring weight
    /// the squares of each vertex's distances in [`Mesh::value`]) and the correlation at the
    /// positions.
    fn errors(
        &mut self,
        g: &mut Globals,
        sg: &SurfGlobals,
        io: &mut Io,
        mris: &Mris,
        parms: &IntegrationParms,
        dist: f64,
    ) -> Result<Option<f64>, Fatal> {
        let threads = g.threads.max(1);
        let scale = f64::from(self.scale(mris));
        let w = |x: f32| f64::from(x);
        let (mut area, mut neg) = (0.0f64, 0.0f64);
        if !fzero(w(parms.l_angle)) || !fzero(w(parms.l_area)) || !fzero(w(parms.l_parea)) {
            for (&a, &o) in self.area.iter().zip(&self.orig_area) {
                let delta = scale * f64::from(a) - f64::from(o);
                let sq = delta * delta;
                if a < 0.0 {
                    neg += sq;
                }
                area += sq;
            }
        }
        let nonlinear = if fzero(w(parms.l_nlarea)) {
            0.0
        } else {
            self.nonlinear_area(threads, scale, sg.neg_area_k, &g.libm_original())
        };
        let mut springs = 0.0f64;
        if !dzero(w(parms.l_spring)) {
            for (&v, &rip) in self.value.iter().zip(&self.rip) {
                if !rip {
                    springs += scale * v;
                }
            }
        }
        let dist = if dzero(w(parms.l_dist)) { 0.0 } else { dist };
        let corr = if fzero(w(parms.l_corr)) {
            0.0
        } else {
            match self.correlation(g, io, mris, parms)? {
                Some(c) => c,
                None => return Ok(None),
            }
        };
        // `SSE_TERMS`' order; the terms left out are 0
        let mut sse = 0.0f64;
        for t in [
            w(parms.l_parea) * area,
            w(parms.l_area) * neg,
            w(parms.l_nlarea) * nonlinear,
            w(parms.l_dist) * dist,
            w(parms.l_spring) * springs,
            w(parms.l_corr) * corr,
        ] {
            sse += t;
        }
        Ok((area.is_finite() && !sse.is_nan()).then_some(sse))
    }

    /// Each face's area, negative where it points inwards; `false` where the full computation
    /// would do more: a face without an area, a vertex whose normal vanishes.
    fn areas(&mut self, threads: usize, sg: &SurfGlobals, mris: &Mris) -> bool {
        let ps = par::parts(threads, self.faces.len());
        let (faces, pos) = (&self.faces, &self.pos);
        let found = par::run_parts(&ps, par::cut(&mut self.area, &ps), |lo, hi, out| {
            let mut ok = true;
            let mut look: Vec<u32> = Vec::new();
            for (o, f) in out.iter_mut().zip(&faces[lo..hi]) {
                let (area, dot) = face_area(f.map(|v| pos[v as usize]));
                *o = if dot < 0.0 { -area } else { area };
                // (false for a NaN too)
                ok &= area > 0.0;
                if !(dot > 0.0 && area >= SMALL_AREA) {
                    look.extend(f);
                }
            }
            (ok, look)
        });
        if found.iter().any(|f| !f.0) {
            return false;
        }
        let mut marked = vec![false; self.pos.len()];
        for v in found.iter().flat_map(|f| &f.1) {
            marked[*v as usize] = true;
        }
        // (a long step turns many triangles over: a quick look settles nearly every vertex)
        let steps = self.steps.as_ref().filter(|_| sg.unitize_normal_face != 0);
        let ps = par::parts(threads, marked.len());
        let (marked, mesh) = (&marked, &*self);
        par::run_parts(&ps, vec![(); ps.len()], |lo, hi, ()| {
            (lo..hi).all(|v| {
                !marked[v]
                    || mesh.rip[v]
                    || steps.is_some_and(|st| mesh.surely_has_normal(st, v))
                    || has_normal(sg, mris, v, &mesh.pos)
            })
        })
        .into_iter()
        .all(|ok| ok)
    }

    /// Whether the sum of the unit normals of a vertex's triangles is so far from 0 that no
    /// rounding could make it vanish: each normal from the edges' plain product, its error (some
    /// 1e-7 over the sine of the triangle's smallest angle) below 1e-3 for a triangle that is no
    /// sliver, and the sum's length above 0.1. `false` when that does not settle it.
    fn surely_has_normal(&self, st: &Steps, vno: usize) -> bool {
        let list = &st.face[st.off[vno] as usize..st.off[vno + 1] as usize];
        let mut sum = [0.0f32; 3];
        for &e in list {
            let [p0, p1, p2] = self.faces[(e / 4) as usize].map(|v| self.pos[v as usize]);
            let (a, b, c) = (minus(p1, p0), minus(p2, p0), minus(p2, p1));
            let sq = |v: [f32; 3]| v[0] * v[0] + v[1] * v[1] + v[2] * v[2];
            let n = cross(a, b);
            let (len, longest) = (sq(n), sq(a).max(sq(b)).max(sq(c)));
            if len.is_nan() || longest.is_nan() || len <= 1e-6 * longest * longest {
                return false;
            }
            let k = 1.0 / len.sqrt();
            for (s, n) in sum.iter_mut().zip(n) {
                *s += n * k;
            }
        }
        list.len() < 64 && sum[0] * sum[0] + sum[1] * sum[1] + sum[2] * sum[2] > 0.01
    }

    /// `mrisComputeNonlinearAreaSSE` ([`crate::areaterms::nonlinear_area_sse`]) of the areas.
    fn nonlinear_area(&self, threads: usize, scale: f64, k: f64, libm: &Libm) -> f64 {
        let m = crate::areaterms::max_neg_ratio(k);
        let partials = par::map_ranges(threads, &self.face_ranges, &self.area, |area, lo, hi| {
            let mut sse = 0.0f64;
            for &a in &area[lo..hi] {
                let x = scale * f64::from(a);
                let x = if -m < x { x } else { -m };
                let ratio = if m < x { m } else { x };
                let e = libm.exp(k * ratio);
                sse += libm.log(1.0 + e) / k - ratio;
            }
            sse
        });
        romp_total(0.0, &partials)
    }

    /// `mrisComputeDistanceError` of the distances at the positions (the sphere's: the angle
    /// between two vertices times the first's radius); with `spring` each vertex's sum of the
    /// squares of its distances (`float`) in [`Mesh::value`].
    fn distances(&mut self, threads: usize, mris: &Mris, dist_scale: f64, spring: bool) -> f64 {
        let n = self.pos.len();
        let ranges = romp_partials(0, n as i32);
        let (pos, rip) = (&self.pos, &self.rip);
        let lists = Lists::new((&self.off, &self.nbr, &self.orig, self.theirs), mris);
        let one = |vno: usize, squares: &mut f64| -> f64 {
            let (list, orig) = lists.of(vno);
            if list.len() >= far::MANY && !spring {
                return far::error(pos, pos[vno], (list, orig), dist_scale);
            }
            let v = Sphere::of(pos[vno]);
            let mut v_sse = 0.0f64;
            for (&j, &orig) in list.iter().zip(orig) {
                let d = v.distance(pos[j as usize]);
                let delta = dist_scale * f64::from(d) - f64::from(orig);
                v_sse += delta * delta;
                if spring {
                    *squares += f64::from(d * d);
                }
            }
            v_sse
        };
        // each range's own part of the vertices' values
        let ps: Vec<(usize, usize)> = ranges
            .iter()
            .map(|&(lo, hi)| (lo as usize, hi as usize))
            .collect();
        let nt = if n < par::MIN_PARALLEL { 1 } else { threads };
        let groups: Vec<(usize, usize)> = (0..nt.min(ps.len()).max(1))
            .map(|k| {
                let t = nt.min(ps.len()).max(1);
                (k * ps.len() / t, (k + 1) * ps.len() / t)
            })
            .collect();
        let bounds: Vec<(usize, usize)> = groups
            .iter()
            .map(|&(a, b)| {
                if a < b {
                    (ps[a].0, ps[b - 1].1)
                } else {
                    (0, 0)
                }
            })
            .collect();
        let views = par::cut(&mut self.value, &bounds);
        let items: Vec<_> = groups.iter().copied().zip(views).collect();
        let sums = par::run_parts(&bounds, items, |lo, _, ((a, b), value)| {
            let mut sums = Vec::with_capacity(b - a);
            for &(from, to) in &ps[a..b] {
                let mut sum = 0.0f64;
                for vno in from..to {
                    if rip[vno] {
                        continue;
                    }
                    let mut squares = 0.0f64;
                    sum += one(vno, &mut squares);
                    if spring {
                        value[vno - lo] = squares;
                    }
                }
                sums.push(sum);
            }
            sums
        });
        let sums: Vec<f64> = sums.into_iter().flatten().collect();
        romp_total(0.0, &sums)
    }

    /// The sampler of the template's mean and variance, made at its first use (the template does
    /// not change during an integration).
    fn sampler(
        &mut self,
        g: &mut Globals,
        io: &mut Io,
        radius: f64,
        parms: &IntegrationParms,
    ) -> Result<Option<Arc<PairSampler>>, Fatal> {
        if self.sampler.is_none() {
            let atan2f = fast_approx_atan2f_choice(g, io.env, io.out);
            let Some(map) = &parms.mrisp_template else {
                return Ok(None);
            };
            let what = "mrisComputeCorrelationError";
            let s = Sampler::new(g, io, what, &map.0, parms.frame_no, true, atan2f)?;
            self.sampler = PairSampler::of(s, radius as f32).map(Arc::new);
        }
        Ok(self.sampler.clone())
    }

    /// `mrisComputeCorrelationError` ([`crate::corr::correlation_error`]) at the positions; `None`
    /// for a vertex without an angle.
    fn correlation(
        &mut self,
        g: &mut Globals,
        io: &mut Io,
        mris: &Mris,
        parms: &IntegrationParms,
    ) -> Result<Option<f64>, Fatal> {
        let Some(s) = self.sampler(g, io, mris.radius, parms)? else {
            return Ok(None);
        };
        let ps = par::parts(g.threads.max(1), self.pos.len());
        let (pos, rip, curv) = (&self.pos, &self.rip, &self.curv);
        let ok = par::run_parts(&ps, par::cut(&mut self.value, &ps), |lo, hi, out| {
            for (o, vno) in out.iter_mut().zip(lo..hi) {
                if rip[vno] {
                    continue;
                }
                let [x, y, z, _] = pos[vno];
                let Ok((target, var)) = s.function_vals([x, y, z]) else {
                    return false;
                };
                let mut std = var.sqrt();
                if fzero(std) {
                    std = DEFAULT_STD;
                }
                let delta = (f64::from(curv[vno]) - target) / std;
                *o = delta * delta;
            }
            true
        });
        if ok.contains(&false) {
            return Ok(None);
        }
        let mut sse = 0.0f64;
        for (&v, &rip) in self.value.iter().zip(&self.rip) {
            if !rip {
                sse += v;
            }
        }
        Ok(Some(sse))
    }
}

/// `4 pi radius^2` in `double`, as `float` (a parameterized sphere's `total_area`).
fn sphere_area(radius: f64) -> f32 {
    (((std::f64::consts::PI * radius) * radius) * 4.0) as f32
}

/// Whether a vertex's normal (`MRIScomputeNormals`: the sum over its unripped faces of the cross
/// products of the two edges at it, each made unit length, the product too with
/// `UnitizeNormalFace`) has a length; `false` for a NaN too.
pub(crate) fn has_normal(sg: &SurfGlobals, mris: &Mris, vno: usize, pos: &[[f32; 4]]) -> bool {
    let unit = |v: [f32; 3]| {
        let d = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
        if d > 0.0 { v.map(|c| c / d) } else { v }
    };
    let vt = mris.topology(vno);
    let (Some(fl), Some(nl)) = (vt.f.as_deref(), vt.n.as_deref()) else {
        return vt.num == 0;
    };
    let mut sum = [0.0f32; 3];
    let mut count = 0;
    for (&f, &corner) in fl.iter().zip(nl).take(usize::from(vt.num)) {
        let face = mris.face(usize::try_from(f).expect("a face number"));
        if face.ripflag != 0 {
            continue;
        }
        count += 1;
        let c = usize::from(corner);
        let at = |k: usize| pos[usize::try_from(face.v[k]).expect("a face's vertex")];
        let (p0, p1, p2) = (at((c + 2) % 3), at((c + 1) % 3), at(c));
        let a = unit([p2[0] - p0[0], p2[1] - p0[1], p2[2] - p0[2]]);
        let b = unit([p1[0] - p2[0], p1[1] - p2[1], p1[2] - p2[2]]);
        let mut n = [
            a[1] * b[2] - b[1] * a[2],
            b[0] * a[2] - a[0] * b[2],
            a[0] * b[1] - b[0] * a[1],
        ];
        if sg.unitize_normal_face != 0 {
            n = unit(n);
        }
        for (s, n) in sum.iter_mut().zip(n) {
            *s += n;
        }
    }
    count == 0 || (sum[0] * sum[0] + sum[1] * sum[1] + sum[2] * sum[2]).sqrt() > 0.0
}

/// `V3_CROSS_PRODUCT`-like products in plain `float`.
#[inline(always)]
fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

#[inline(always)]
fn minus(a: [f32; 4], b: [f32; 4]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

/// `mrisNormalize`: a vector of a length above 0 divided by it.
#[inline(always)]
fn unit(v: [f32; 3]) -> [f32; 3] {
    let d = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    if d > 0.0 {
        [v[0] / d, v[1] / d, v[2] / d]
    } else {
        v
    }
}

/// `V3_NORMALIZE`: a vector times one over its length (1 for a length of 0, `FZERO`).
#[inline(always)]
fn normalized(v: [f32; 3]) -> [f32; 3] {
    let len = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    let s = if len < f32::EPSILON { 1.0 } else { 1.0 / len };
    [v[0] * s, v[1] * s, v[2] * s]
}

/// A vertex's tangent plane (`mrisComputeTangentPlanes`: its two axes) from its normal.
#[inline(always)]
fn tangent_plane(n: [f32; 3]) -> ([f32; 3], [f32; 3]) {
    let mut e1 = cross(n, [n[1], n[2], n[0]]);
    let len = (e1[0] * e1[0] + e1[1] * e1[1] + e1[2] * e1[2]).sqrt();
    if len < 0.001 {
        e1 = cross(n, [n[1], -n[2], n[0]]);
    }
    (normalized(e1), normalized(cross(n, e1)))
}

impl Steps {
    fn of(g: &Globals, mris: &Mris, m: &Mesh) -> Option<Steps> {
        // (what is written or printed in between reads the surface)
        if g.gdiag & (DIAG_SHOW | DIAG_WRITE) != 0 || g.gdiag_no >= 0 {
            return None;
        }
        // the unripped faces' numbers among them all
        let nf = usize::try_from(mris.nfaces).ok()?;
        let mut number = vec![u32::MAX; nf];
        let mut faces = 0u32;
        for (fno, n) in number.iter_mut().enumerate() {
            if mris.face(fno).ripflag == 0 {
                *n = faces;
                faces += 1;
            }
        }
        let nv = m.rip.len();
        let mut off = Vec::with_capacity(nv + 1);
        let mut face = Vec::with_capacity(3 * m.faces.len());
        off.push(0u32);
        for vno in 0..nv {
            let vt = mris.topology(vno);
            let first = face.len();
            let num = usize::from(vt.num);
            let (fl, nl) = (vt.f.as_deref(), vt.n.as_deref());
            for k in 0..num {
                let f = usize::try_from(*fl?.get(k)?).ok()?;
                let c = u32::from(*nl?.get(k)?);
                let f = *number.get(f)?;
                if f == u32::MAX {
                    continue;
                }
                // each face once, in order, at its own corner
                let entry = 4 * f + c;
                if c > 2
                    || m.faces[f as usize][c as usize] != vno as u32
                    || face[first..].last().is_some_and(|&l| l / 4 >= f)
                {
                    return None;
                }
                face.push(entry);
            }
            off.push(face.len() as u32);
        }
        if face.len() != 3 * m.faces.len() {
            return None;
        }
        Some(Steps {
            off,
            face,
            face_norm: vec![[0.0; 3]; m.faces.len()],
            norm: vec![[0.0; 3]; nv],
            dist: vec![0.0; m.nbr.len()],
            corner: Vec::new(),
            grad: vec![Lane::default(); nv],
            avg_dist: 0.0,
            fresh: false,
            stale: false,
        })
    }

    /// The room for the corners' vectors, made where there is none.
    fn corners(&mut self) {
        if self.corner.is_empty() {
            self.corner = vec![[[0.0; 3]; 3]; self.face_norm.len()];
        }
    }

    /// Each vertex's gradient with the vectors of its corners added, face after face.
    fn gather(&mut self, threads: usize) {
        let ps = par::parts(threads, self.grad.len());
        let (off, face, corner) = (&self.off, &self.face, &self.corner);
        par::run_parts(&ps, par::cut(&mut self.grad, &ps), |lo, hi, out| {
            for (o, vno) in out.iter_mut().zip(lo..hi) {
                let mut s = o.0;
                for &e in &face[off[vno] as usize..off[vno + 1] as usize] {
                    let c = corner[(e / 4) as usize][(e % 4) as usize];
                    s[0] += c[0];
                    s[1] += c[1];
                    s[2] += c[2];
                }
                *o = Lane(s);
            }
        });
    }
}

impl Mesh {
    /// `mrisProjectSurface` of a parameterized sphere, its positions only
    /// (`MRISprojectOntoSphere`; the areas' orientation that goes with it is part of the
    /// properties computed next).
    fn project(&self, mris: &mut Mris) {
        let r = mris.radius;
        dist::free_dists_but_not_orig(mris);
        for (vno, &rip) in self.rip.iter().enumerate() {
            if rip {
                continue;
            }
            let v = mris.vertex_mut(vno);
            let p = [v.x, v.y, v.z].map(f64::from);
            [v.x, v.y, v.z] = onto(p, r);
        }
    }

    /// The properties of the surface as it stands (see [`settle`]); `false` where the full
    /// computation would do more.
    fn properties(&mut self, threads: usize, sg: &SurfGlobals, mris: &mut Mris) -> bool {
        if !self.place(threads, mris) {
            return false;
        }
        let Some(mut st) = self.steps.take() else {
            return false;
        };
        st.fresh = self.properties_in(threads, sg, mris, &mut st);
        let ok = st.fresh;
        self.steps = Some(st);
        ok
    }

    fn properties_in(
        &mut self,
        threads: usize,
        sg: &SurfGlobals,
        mris: &mut Mris,
        st: &mut Steps,
    ) -> bool {
        // the faces: area, normal, the unit edges' products at each corner
        st.corners();
        let unitize = sg.unitize_normal_face != 0;
        let (faces, pos) = (&self.faces, &self.pos);
        let ps = par::parts(threads, faces.len());
        let views: Vec<_> = par::cut(&mut self.area, &ps)
            .into_iter()
            .zip(par::cut(&mut st.face_norm, &ps))
            .zip(par::cut(&mut st.corner, &ps))
            .collect();
        let ok = par::run_parts(&ps, views, |lo, hi, ((area, norm), corner)| {
            let mut ok = true;
            for (k, f) in faces[lo..hi].iter().enumerate() {
                let [p0, p1, p2] = f.map(|v| pos[v as usize]);
                let (a, b) = (minus(p1, p0), minus(p2, p0));
                let n = cross(a, b);
                let len = (n[2] * n[2] + (n[0] * n[0] + n[1] * n[1])).sqrt();
                let s = if len < f32::EPSILON { 1.0 } else { 1.0 / len };
                let nn = [n[0] * s, n[1] * s, n[2] * s];
                let c = |k: usize| (p0[k] + p1[k]) + p2[k];
                let dot = c(0) * nn[0] + c(1) * nn[1] + c(2) * nn[2];
                let own = len * 0.5;
                ok &= own > 0.0;
                if dot < 0.0 {
                    area[k] = -own;
                    norm[k] = nn.map(|c| -c);
                } else {
                    area[k] = own;
                    norm[k] = nn;
                }
                // the edges around the face, each made unit length, and their products at the
                // corner between them
                let e = [unit(a), unit(minus(p2, p1)), unit(minus(p0, p2))];
                let at = |a: [f32; 3], b: [f32; 3]| {
                    let n = [
                        a[1] * b[2] - b[1] * a[2],
                        b[0] * a[2] - a[0] * b[2],
                        a[0] * b[1] - b[0] * a[1],
                    ];
                    if unitize { unit(n) } else { n }
                };
                corner[k] = [at(e[2], e[0]), at(e[0], e[1]), at(e[1], e[2])];
            }
            ok
        });
        if ok.contains(&false) {
            return false;
        }
        // the vertices' normals
        let vs = par::parts(threads, pos.len());
        let (off, face, corner, rip) = (&st.off, &st.face, &st.corner, &self.rip);
        let ok = par::run_parts(&vs, par::cut(&mut st.norm, &vs), |lo, hi, out| {
            for (o, vno) in out.iter_mut().zip(lo..hi) {
                if rip[vno] {
                    continue;
                }
                let list = &face[off[vno] as usize..off[vno + 1] as usize];
                let mut s = [0.0f32; 3];
                for &e in list {
                    let c = corner[(e / 4) as usize][(e % 4) as usize];
                    s[0] += c[0];
                    s[1] += c[1];
                    s[2] += c[2];
                }
                let d = (s[0] * s[0] + s[1] * s[1] + s[2] * s[2]).sqrt();
                if list.is_empty() {
                    *o = s;
                } else if d > 0.0 {
                    *o = [s[0] / d, s[1] / d, s[2] / d];
                } else {
                    return false;
                }
            }
            true
        });
        if ok.contains(&false) {
            return false;
        }
        let (neg, neg_orig) = self.negative_areas(threads);
        // the distances, and their mean
        if self.theirs {
            if !self.fill_theirs(threads, mris) {
                return false;
            }
        } else {
            self.fill(threads, &mut st.dist);
        }
        let dists = Dists::new((&self.off, &st.dist, self.theirs), mris);
        let near = &self.near;
        let ranges = romp_partials(0, pos.len() as i32);
        let sums = par::map_ranges(threads, &ranges, &dists, |dists, lo, hi| {
            let (mut sum, mut count) = (0.0f64, 0usize);
            for vno in lo..hi {
                let d = dists.of(vno);
                let d = near.get(vno).map_or(d, |&n| &d[..n as usize]);
                sum = d.iter().fold(sum, |s, &d| s + f64::from(d));
                count += d.len();
            }
            (sum, count)
        });
        let total: Vec<f64> = sums.iter().map(|s| s.0).collect();
        let count: Vec<f64> = sums.iter().map(|s| s.1 as f64).collect();
        let avg = romp_total(0.0, &total) / romp_total(0.0, &count);
        if avg.is_nan() {
            return false;
        }
        st.avg_dist = avg;
        (mris.neg_area, mris.neg_orig_area) = (neg, neg_orig);
        mris.total_area = sphere_area(mris.radius);
        mris.avg_vertex_dist = avg;
        true
    }

    /// The distances at [`Mesh::pos`] into `dist`, as [`Mesh::nbr`].
    fn fill(&self, threads: usize, dist: &mut [f32]) {
        let (pos, nbr, off) = (&self.pos, &self.nbr, &self.off);
        let vs = par::parts(threads, pos.len());
        let ends: Vec<(usize, usize)> = vs
            .iter()
            .map(|&(lo, hi)| (off[lo] as usize, off[hi] as usize))
            .collect();
        par::run_parts(&vs, par::cut(dist, &ends), |lo, hi, out| {
            let first = off[lo] as usize;
            for vno in lo..hi {
                let (a, b) = (off[vno] as usize, off[vno + 1] as usize);
                distances_into(pos, vno, &nbr[a..b], &mut out[a - first..b - first]);
            }
        });
    }

    /// The same into the surface's own room; `false` where a vertex has none.
    fn fill_theirs(&self, threads: usize, mris: &mut Mris) -> bool {
        let (pos, off, n) = (&self.pos, &self.off, self.pos.len());
        let (Some(topology), Some(verts)) = (&mris.vertices_topology, &mut mris.vertices) else {
            return false;
        };
        let mut no_room = Vec::new();
        let kept = match mris.dist_storage.as_mut() {
            Some(kept) if kept.len() >= n => kept,
            _ => {
                no_room.resize_with(n, || None);
                &mut no_room
            }
        };
        let ps = par::parts(threads, n);
        let views: Vec<_> = par::cut(&mut verts[..n], &ps)
            .into_iter()
            .zip(par::cut(&mut kept[..n], &ps))
            .collect();
        par::run_parts(&ps, views, |lo, _, (verts, kept)| {
            verts
                .iter_mut()
                .zip(kept)
                .enumerate()
                .all(|(k, (v, kept))| {
                    let count = (off[lo + k + 1] - off[lo + k]) as usize;
                    let room = v.dist.as_mut().or(kept.as_mut());
                    let Some(out) = room.and_then(|d| d.get_mut(..count)) else {
                        return count == 0;
                    };
                    distances_into(pos, lo + k, first(&topology[lo + k].v, count), out);
                    true
                })
        })
        .into_iter()
        .all(|ok| ok)
    }

    /// The errors from the arrays of the surface as it stands; `None` when they do not hold.
    fn errors_here(
        &mut self,
        g: &mut Globals,
        sg: &SurfGlobals,
        io: &mut Io,
        mris: &Mris,
        parms: &IntegrationParms,
    ) -> Result<Option<f64>, Fatal> {
        let Some(st) = self.steps.as_ref().filter(|s| s.fresh) else {
            return Ok(None);
        };
        if !self.serves(parms) {
            return Ok(None);
        }
        // (the surface's negative area is of these arrays: [`Mesh::properties`] left it there)
        let scale = self.dist_scale(mris, mris.neg_area);
        let dists = Dists::new((&self.off, &st.dist, self.theirs), mris);
        let lists = Lists::new((&self.off, &self.nbr, &self.orig, self.theirs), mris);
        let ranges = romp_partials(0, self.pos.len() as i32);
        let sums = par::map_ranges(g.threads.max(1), &ranges, &dists, |dists, lo, hi| {
            let mut sum = 0.0f64;
            for vno in lo..hi {
                let mut v_sse = 0.0f64;
                for (&d, &orig) in dists.of(vno).iter().zip(lists.of(vno).1) {
                    let delta = scale * f64::from(d) - f64::from(orig);
                    v_sse += delta * delta;
                }
                sum += v_sse;
            }
            sum
        });
        let sum = romp_total(0.0, &sums);
        if !dzero(f64::from(parms.l_spring)) {
            for (vno, value) in self.value.iter_mut().enumerate() {
                let d = dists.of(vno);
                *value = d.iter().fold(0.0f64, |s, &d| s + f64::from(d * d));
            }
        }
        self.errors(g, sg, io, mris, parms, sum)
    }

    /// See [`gradient`].
    fn gradient(
        &mut self,
        g: &mut Globals,
        sg: &mut SurfGlobals,
        io: &mut Io,
        mris: &mut Mris,
        parms: &IntegrationParms,
        averages: i32,
    ) -> Result<bool, Fatal> {
        let Some(mut st) = self.steps.take() else {
            return Ok(false);
        };
        let done = st.fresh && self.serves(parms) && fzero(f64::from(parms.l_angle)) && {
            let threads = g.threads.max(1);
            self.distance_pull(threads, mris, parms, &mut st);
            let libm = g.libm_original();
            self.area_pulls(threads, mris, parms, (sg.neg_area_k, &libm), &mut st);
            self.correlation_pull(g, io, mris, parms, &mut st)?
                && !st
                    .grad
                    .iter()
                    .zip(&self.rip)
                    .any(|(d, &rip)| !rip && !(d.0[0] + d.0[1] + d.0[2]).is_finite())
        };
        if done {
            st.corner = Vec::new();
            let averaged = match parms.averager.as_deref() {
                Some(a) => a.average(g, sg, io, &mut st.grad, averages),
                None => false,
            };
            valmarks::clear_gradient(mris);
            for (vno, (d, &rip)) in st.grad.iter().zip(&self.rip).enumerate() {
                if !rip {
                    let v = mris.vertex_mut(vno);
                    [v.dx, v.dy, v.dz, _] = d.0;
                }
            }
            if !averaged {
                let a = parms.averager.as_deref();
                crate::averages::average_gradients(g, sg, io, mris, a, averages);
            }
        }
        self.steps = Some(st);
        Ok(done)
    }

    /// `mrisComputeDistanceTerm` ([`crate::dxyz::distance_term`]) into a gradient of 0.
    fn distance_pull(&self, threads: usize, mris: &Mris, parms: &IntegrationParms, st: &mut Steps) {
        let l_dist = parms.l_dist;
        let none = f64::from(l_dist).abs() < 1e-15;
        let norm = 1.0 / mris.avg_nbrs;
        let scale = self.scale(mris).sqrt();
        let pos = &self.pos;
        let lists = Lists::new((&self.off, &self.nbr, &self.orig, self.theirs), mris);
        let dists = Dists::new((&self.off, &st.dist, self.theirs), mris);
        let norms = &st.norm;
        let ps = par::parts(threads, pos.len());
        par::run_parts(&ps, par::cut(&mut st.grad, &ps), |lo, hi, out| {
            for (o, vno) in out.iter_mut().zip(lo..hi) {
                *o = Lane::default();
                let (mut list, orig) = lists.of(vno);
                if none || list.is_empty() {
                    continue;
                }
                let (p, dist) = (pos[vno], dists.of(vno));
                let mut d = [0.0f32; 3];
                if list.len() >= far::MANY {
                    d = far::pull(pos, [p[0], p[1], p[2]], list, (orig, dist), scale);
                    list = &[];
                }
                for ((&j, &orig), &dt) in list.iter().zip(orig).zip(dist) {
                    let delta = dt - orig / scale;
                    let y = minus(pos[j as usize], p);
                    let sq = y[0] * y[0] + y[1] * y[1] + y[2] * y[2];
                    if f64::from(sq) < 1e-15 {
                        continue;
                    }
                    let len = sq.sqrt();
                    let s = if len < f32::EPSILON { 1.0 } else { 1.0 / len };
                    d[0] += y[0] * s * delta;
                    d[1] += y[1] * s * delta;
                    d[2] += y[2] * s * delta;
                }
                let d = [d[0] * norm, d[1] * norm, d[2] * norm];
                let n = norms[vno];
                let nc = -(n[0] * d[0] + n[1] * d[1] + n[2] * d[2]);
                for k in 0..3 {
                    o.0[k] = 0.0 + l_dist * (d[k] + n[k] * nc);
                }
            }
        });
    }

    /// `mrisComputeNonlinearAreaTerm`, then `mrisComputeAngleAreaTerms`' areas
    /// ([`crate::areaterms::angle_area_terms`]), added to the gradient.
    fn area_pulls(
        &self,
        threads: usize,
        mris: &Mris,
        parms: &IntegrationParms,
        (k, libm): (f64, &Libm),
        st: &mut Steps,
    ) {
        st.corners();
        let scale = self.scale(mris);
        let (faces, pos) = (&self.faces, &self.pos);
        let (areas, origs) = (&self.area, &self.orig_area);
        let ps = par::parts(threads, faces.len());
        let l_nlarea = f64::from(parms.l_nlarea);
        if !fzero(l_nlarea) {
            let m = crate::areaterms::max_neg_ratio(k);
            let scale = f64::from(scale);
            let norms = &st.face_norm;
            par::run_parts(&ps, par::cut(&mut st.corner, &ps), |lo, hi, out| {
                for (o, f) in out.iter_mut().zip(lo..hi) {
                    let area = scale * f64::from(areas[f]);
                    let ratio = if area > m {
                        m
                    } else if area < -m {
                        -m
                    } else {
                        area
                    };
                    let w = l_nlarea / (1.0 + libm.exp(k * ratio));
                    let delta = w * (area - f64::from(origs[f]));
                    let [p0, p1, p2] = faces[f].map(|v| pos[v as usize]);
                    let axn = cross(minus(p1, p0), norms[f]);
                    let bxn = cross(minus(p2, p0), norms[f]);
                    for c in 0..3 {
                        o[0][c] = (f64::from(-axn[c] + bxn[c]) * delta) as f32;
                        o[1][c] = (f64::from(bxn[c]) * -delta) as f32;
                        o[2][c] = (f64::from(axn[c]) * delta) as f32;
                    }
                }
            });
            st.gather(threads);
        }
        let (l_area, l_parea) = (parms.l_area, parms.l_parea);
        if !fzero(f64::from(l_area)) || !fzero(f64::from(l_parea)) {
            let (pull, own) = (!fzero(f64::from(l_parea)), !fzero(f64::from(l_area)));
            let norms = &st.face_norm;
            par::run_parts(&ps, par::cut(&mut st.corner, &ps), |lo, hi, out| {
                for (o, f) in out.iter_mut().zip(lo..hi) {
                    let area = scale * areas[f];
                    let mut delta = 0.0f32;
                    if pull {
                        delta += l_parea * (area - origs[f]);
                    }
                    if own && area <= 0.0 {
                        delta += l_area * (area - origs[f]);
                    }
                    let [p0, p1, p2] = faces[f].map(|v| pos[v as usize]);
                    let axn = cross(minus(p1, p0), norms[f]);
                    let bxn = cross(minus(p2, p0), norms[f]);
                    for c in 0..3 {
                        o[0][c] = (-axn[c] + bxn[c]) * delta;
                        o[1][c] = bxn[c] * -delta;
                        o[2][c] = axn[c] * delta;
                    }
                }
            });
            st.gather(threads);
        }
    }

    /// `mrisComputeCorrelationTerm` ([`crate::corr::correlation_term`]) taken from the gradient;
    /// `false` for a vertex without an angle.
    fn correlation_pull(
        &mut self,
        g: &mut Globals,
        io: &mut Io,
        mris: &Mris,
        parms: &IntegrationParms,
        st: &mut Steps,
    ) -> Result<bool, Fatal> {
        let l_corr = f64::from(parms.l_corr);
        if fzero(l_corr) {
            return Ok(true);
        }
        let Some(s) = self.sampler(g, io, mris.radius, parms)? else {
            return Ok(false);
        };
        let d_dist = D_DIST * st.avg_dist;
        let (pos, rip, curv, norms) = (&self.pos, &self.rip, &self.curv, &st.norm);
        let ps = par::parts(g.threads.max(1), pos.len());
        let ok = par::run_parts(&ps, par::cut(&mut st.grad, &ps), |lo, hi, out| {
            for (o, vno) in out.iter_mut().zip(lo..hi) {
                if rip[vno] {
                    continue;
                }
                let [x, y, z, _] = pos[vno];
                let (e1, e2) = tangent_plane(norms[vno]);
                let step = |e: [f32; 3]| e.map(|c| (f64::from(c) * d_dist) as f32);
                let (u, w) = (step(e1), step(e2));
                let at = |d: [f32; 3], sign: f32| {
                    s.function_val([x + sign * d[0], y + sign * d[1], z + sign * d[2]])
                };
                let Ok((target, var)) = s.function_vals([x, y, z]) else {
                    return false;
                };
                let (Ok(up), Ok(um), Ok(vp), Ok(vm)) =
                    (at(u, 1.0), at(u, -1.0), at(w, 1.0), at(w, -1.0))
                else {
                    return false;
                };
                let mut std = (var as f32).sqrt();
                if fzero(f64::from(std)) {
                    std = DEFAULT_STD as f32;
                }
                let delta = target - f64::from(curv[vno]);
                let coef = f64::from((delta * l_corr / f64::from(std)) as f32);
                let du = (up - um) / (2.0 * d_dist);
                let dv = (vp - vm) / (2.0 * d_dist);
                for k in 0..3 {
                    let t = coef * (du * f64::from(e1[k]) + dv * f64::from(e2[k]));
                    o.0[k] = (f64::from(o.0[k]) - t) as f32;
                }
            }
            true
        });
        Ok(!ok.contains(&false))
    }
}

/// A face's area (`MRIScomputeTriangleProperties`) and the number whose sign says whether it points
/// outwards (`mrisOrientEllipsoid`: below 0 it does not).
#[inline(always)]
pub(crate) fn face_area([p0, p1, p2]: [[f32; 4]; 3]) -> (f32, f32) {
    let n = cross(minus(p1, p0), minus(p2, p0));
    let len = (n[2] * n[2] + (n[0] * n[0] + n[1] * n[1])).sqrt();
    let s = if len < f32::EPSILON { 1.0 } else { 1.0 / len };
    let c = |k: usize| (p0[k] + p1[k]) + p2[k];
    let dot = c(0) * (n[0] * s) + c(1) * (n[1] * s) + c(2) * (n[2] * s);
    (len * 0.5, dot)
}

/// A position with its length (`XYZ_NORMALIZED_LOAD`: in `double`, stored as `float`).
#[inline(always)]
pub(crate) fn with_length([x, y, z]: [f32; 3]) -> [f32; 4] {
    let p = [x, y, z].map(f64::from);
    [
        x,
        y,
        z,
        (p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt() as f32,
    ]
}

/// A position projected onto the sphere of radius `r` about the origin
/// (`MRISprojectOntoSphere`, in `double`).
#[inline(always)]
pub(crate) fn onto(p: [f64; 3], r: f64) -> [f32; 3] {
    let dist = (p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt();
    let d = if dist.abs() < f64::from(f32::EPSILON) {
        0.0
    } else {
        1.0 - r / dist
    };
    p.map(|c| (c - c * d) as f32)
}

/// A vertex as the sphere's distances see it: its unit vector and its length.
pub(crate) struct Sphere {
    unit: [f64; 3],
    len: f32,
}

impl Sphere {
    #[inline(always)]
    pub(crate) fn of([x, y, z, len]: [f32; 4]) -> Sphere {
        let inv = 1.0 / len;
        Sphere {
            unit: [x * inv, y * inv, z * inv].map(f64::from),
            len,
        }
    }

    /// The distance to another vertex: the angle between the two (`XYZApproxAngle_knownLength`)
    /// times this one's length.
    #[inline(always)]
    pub(crate) fn distance(&self, [x, y, z, len]: [f32; 4]) -> f32 {
        let u = &self.unit;
        let dot = ((u[0] * f64::from(x) + u[1] * f64::from(y)) + f64::from(z) * u[2]) as f32;
        let norm = if dot.abs() > len { dot.abs() } else { len };
        let c = f64::from(dot / norm);
        let angle = if c < f64::from(0.99f32) {
            acos(c) as f32
        } else {
            (2.0 * (1.0 - c)).sqrt() as f32
        };
        angle.abs() * self.len
    }
}
