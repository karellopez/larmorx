// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The genetic search's volume term (`utils/mrisurf_defect.cpp` 1632-3136):
//! `mrisComputeDefectMRILogUnlikelihood` and its worker, with the distance helpers of
//! `utils/mrisurf_metricProperties.cpp` 11079-11170 (`makePerThreadMRIDistance`,
//! `updateDistanceElt`, `updateDistanceEltFromSignArgAndSquareNoLockNeeded`).
//!
//! The corrected surface's signed distance at each voxel of the defect volume (the nearest face
//! within a window of `2 * scale` voxels around each face's box), then the mean white and gray
//! log-likelihoods of the voxels inside and outside the surface, and each defect vertex's
//! displacement scaled by its voxel's distance.
//!
//! FreeSurfer finds the faces near the defect volume with a spatial tree it keeps on the surface
//! (`realm.cpp`'s `RealmTree`, told of every vertex move); the tree only narrows the faces looked
//! at (the candidates are sorted by number, then each passes FreeSurfer's exact box test), and a
//! voxel's distance is the least over the faces that reach it (positive preferred on a tie), so the
//! result depends on the set of faces alone. The port tests every face in number order with the
//! same exact test (relay 74 of track C: identical to FreeSurfer with its tree on all 36 recorded
//! steps; `docs/findings/freesurfer-mris-fix-topology.md`).
//!
//! Threads (FreeSurfer runs the face loop in parallel, one distance array per thread, merged at the
//! end): the port splits the volume's columns (`i`) between threads, each thread taking every face
//! in number order over its own columns, so each voxel sees the faces in the one-thread order and
//! the answer is the same for any thread count (the order matters only through FreeSurfer's
//! shortcuts, which skip a face whose distance cannot be smaller).

use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::Fatal;
use larmorx_freesurfer_core::team;
use larmorx_freesurfer_surf::binarize::find_other_edge_face;
use larmorx_freesurfer_surf::coords::Io;
use larmorx_freesurfer_surf::discrete::compute_vertex_pseudo_normal;
use larmorx_freesurfer_surf::facenorm::{
    defer_set_face_norms, get_face_norm, recompute_face_norms,
};
use larmorx_freesurfer_surf::mris::Mris;

use crate::optimal::PatchVolumes;
use crate::types::{DISCARD_VERTEX, Defect, Tp};
use crate::volume::DefectVolume;

/// `NOT_PROCESSED_YET` (`NPY`): a voxel no face has reached.
pub const NPY: f32 = 1000.0;

/// The volume term's process statics: whether `FREESURFER_SUPPRESS_using_computeDefectContext`
/// was looked at (the first call) and found.
#[derive(Clone, Copy, Debug, Default)]
pub struct UnlikelihoodStatics {
    pub looked: bool,
    pub suppress: bool,
}

/// `ComputeDefectContext`: one per defect's search; whether its face normals were deferred (the
/// end of the search computes every deferred one: `destructComputeDefectContext`).
///
/// The port also keeps here, for the defect's search, the box test's answer for every face no
/// patch can move (relay 75): during a defect's search only the defect's vertices move (a patch
/// smooths and matches its inside vertices; the saved state puts them back) and only the patch's
/// faces, numbered from the surface's face count before the patch (`base_faces`), come and go. A
/// face of none of the defect's or its convex hull's vertices, numbered below that count, keeps
/// its box test answer for the whole search; the others are tested at every patch, and the two
/// lists merged in face order give the same candidates as testing every face.
#[derive(Clone, Debug, Default)]
pub struct DefectContext {
    pub deferred_norms: bool,
    /// The surface's face count before the patch (set by the patch's fitness).
    pub base_faces: i32,
    cache: Option<CandidateCache>,
    /// The pseudo-normals' room, one per vertex, cleared after each patch.
    pn: Vec<Option<[f32; 3]>>,
}

/// The faces' box test answers kept for a defect's search.
#[derive(Clone, Debug, Default)]
struct CandidateCache {
    base_faces: i32,
    delta: i32,
    /// The volume's extent and its first voxel's place (the box test's inputs).
    extent: [i32; 3],
    origin: [u32; 6],
    /// The faces no patch moves that pass the box test, in face order.
    fixed: Vec<(usize, [i32; 6])>,
    /// The faces below `base_faces` with a vertex the search may move, in face order.
    movable: Vec<usize>,
    /// The fixed candidates' corners.
    corner: Vec<bool>,
    /// Whether no face below `base_faces` holds a defect vertex.
    reusable: bool,
    /// The fixed candidates' distances (`NPY` where none reaches), made at the first patch that
    /// may reuse them.
    fixed_dist: Option<Vec<f32>>,
}

/// `updateDistanceElt(f, distance, false)`: the smaller magnitude, the positive one on a tie.
#[inline(always)]
fn update_elt(f: &mut f32, distance: f32) {
    if distance.abs() < f.abs() || (distance.abs() == f.abs() && distance > 0.0) {
        *f = distance;
    }
}

/// `updateDistanceEltFromSignArgAndSquareNoLockNeeded(f, sign_arg, sq, sqrtf(sq))`.
#[inline(always)]
fn update_elt_sq(f: &mut f32, sign_arg: f32, sq: f32) {
    if *f * *f * 1.01f32 < sq {
        return;
    }
    let pos = sq.sqrt();
    if pos > f.abs() {
        return;
    }
    let distance = if sign_arg > 0.0 { pos } else { -pos };
    if pos < f.abs() || (pos == f.abs() && distance > 0.0) {
        *f = distance;
    }
}

#[inline(always)]
fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

#[inline(always)]
fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - b[1] * a[2],
        a[2] * b[0] - b[2] * a[0],
        a[0] * b[1] - b[0] * a[1],
    ]
}

#[inline(always)]
fn sqr3(a: [f32; 3]) -> f32 {
    a[0] * a[0] + a[1] * a[1] + a[2] * a[2]
}

/// `MIN(a, MIN(b, c))` with `macros.h`'s `MIN` (`a < b ? a : b`).
#[inline(always)]
fn min3(a: f32, b: f32, c: f32) -> f32 {
    let m = if b < c { b } else { c };
    if a < m { a } else { m }
}

/// `MAX(a, MAX(b, c))` with `macros.h`'s `MAX` (`a >= b ? a : b`).
#[inline(always)]
fn max3(a: f32, b: f32, c: f32) -> f32 {
    let m = if b >= c { b } else { c };
    if a >= m { a } else { m }
}

/// One face that reaches the defect volume: its box (clamped to the volume), corners, normals.
struct Task {
    imin: i32,
    imax: i32,
    jmin: i32,
    jmax: i32,
    kmin: i32,
    kmax: i32,
    p0: [f32; 3],
    p1: [f32; 3],
    p2: [f32; 3],
    n_f: [f32; 3],
    n: [[f32; 3]; 3],
    e: [[f32; 3]; 3],
    n_e: [[f32; 3]; 3],
    n_v: [[f32; 3]; 3],
    sqr3_e: [f32; 3],
    c: [f32; 3],
    reach: f32,
}

/// The faces' box test (lines 1999-2079): each face's box in voxels widened by `delta`, kept when
/// it overlaps the volume; in face order.
fn candidate_faces(mris: &Mris, md: &DefectVolume<u8>, delta: i32) -> Vec<(usize, [i32; 6])> {
    let nfaces = usize::try_from(mris.nfaces).unwrap_or(0);
    let mut out = Vec::new();
    for fno in 0..nfaces {
        if let Some(b) = box_test(mris, md, delta, fno) {
            out.push((fno, b));
        }
    }
    out
}

/// One face's box test: its box in voxels widened by `delta` when it overlaps the volume.
#[inline]
fn box_test(mris: &Mris, md: &DefectVolume<u8>, delta: i32, fno: usize) -> Option<[i32; 6]> {
    {
        let f = mris.face(fno).v;
        let (v0, v1, v2) = (
            mris.vertex(f[0] as usize),
            mris.vertex(f[1] as usize),
            mris.vertex(f[2] as usize),
        );
        let (y0, y1, y2) = (v0.origy, v1.origy, v2.origy);
        let jmin_nobnd = md.jvol(min3(y0, y1, y2)).wrapping_sub(delta);
        if jmin_nobnd > md.height - 1 {
            return None;
        }
        let (z0, z1, z2) = (v0.origz, v1.origz, v2.origz);
        let kmin_nobnd = md.kvol(min3(z0, z1, z2)).wrapping_sub(delta);
        if kmin_nobnd > md.depth - 1 {
            return None;
        }
        let (x0, x1, x2) = (v0.origx, v1.origx, v2.origx);
        let imax_nobnd = md.ivol(max3(x0, x1, x2)).wrapping_add(delta);
        if imax_nobnd < 0 {
            return None;
        }
        let jmax_nobnd = md.jvol(max3(y0, y1, y2)).wrapping_add(delta);
        let kmax_nobnd = md.kvol(max3(z0, z1, z2)).wrapping_add(delta);
        let imin_nobnd = md.ivol(min3(x0, x1, x2)).wrapping_sub(delta);
        if imin_nobnd > md.width - 1 || jmax_nobnd < 0 || kmax_nobnd < 0 {
            return None;
        }
        Some([
            imin_nobnd, imax_nobnd, jmin_nobnd, jmax_nobnd, kmin_nobnd, kmax_nobnd,
        ])
    }
}

/// `mrisComputeDefectMRILogUnlikelihood(context, mris, dp, h_border)` for the patch `tp` of
/// `defect` on the corrected surface, with the search's volumes: the first call looks at
/// `FREESURFER_SUPPRESS_using_computeDefectContext` (found: `Suppressing using
/// computeDefectContext` on standard error, and every later call works without the context). With
/// the context every face normal is deferred (and the context remembers it); without, every face
/// normal is computed now. The signed distances (the module's text) go to `vols.sign` (every
/// voxel; `NPY`, 1000, where no face reaches); then over the voxels 3 or more from the volume's
/// faces (slices outer, columns inner) that the defect volume marks and a face reached, the
/// largest magnitude, and the white (distance below -0.5) and gray (above 0.5) log-likelihoods
/// summed in `float` from the defect's mean log-likelihoods with counts from 1, each divided by
/// its count; each kept defect vertex's `curvbak` multiplied by its voxel's distance magnitude
/// over the largest one (clamped to 1 to 2), at most 1 (1 where no face reached; nothing for a
/// vertex whose voxel, from `fx`, is outside the volume). `tp.unmri_ll` and the result: the white
/// plus the gray mean.
#[allow(clippy::too_many_arguments)]
pub fn defect_mri_log_unlikelihood(
    g: &mut Globals,
    io: &mut Io,
    st: &mut UnlikelihoodStatics,
    ctx: &mut DefectContext,
    mris: &mut Mris,
    tp: &mut Tp,
    defect: &Defect,
    vertex_trans: &[i32],
    vols: &mut PatchVolumes,
    verbose: i32,
    n_threads: usize,
) -> Result<f64, Fatal> {
    if !st.looked {
        st.looked = true;
        if io
            .env
            .get("FREESURFER_SUPPRESS_using_computeDefectContext")
            .is_some()
        {
            let _ = writeln!(io.err, "Suppressing using computeDefectContext");
            st.suppress = true;
        }
    }
    let with_context = !st.suppress;
    if with_context {
        ctx.deferred_norms = true;
        defer_set_face_norms(mris);
    } else {
        recompute_face_norms(mris);
    }
    let md = &vols.defect;
    let delta = (2.0 * f64::from(md.xsize)) as i32;
    let (w, h, d) = (md.width, md.height, md.depth);
    let (wu, hu, du) = (w.max(0) as usize, h.max(0) as usize, d.max(0) as usize);
    let plan = plan_candidates(ctx, mris, md, delta, defect, vertex_trans, verbose);
    let mut pn = std::mem::take(&mut ctx.pn);
    let dist = match plan {
        Plan::Full(cands) => {
            let tasks = build_tasks(g, io, mris, md, &cands, &mut pn, verbose)?;
            let mut dist = vec![NPY; wu * hu * du];
            run_distances(&tasks, md, &mut dist, hu, du, n_threads);
            dist
        }
        Plan::Cached(dynamic) => {
            let c = ctx.cache.as_mut().expect("the cache");
            if c.fixed_dist.is_none() {
                let tasks = build_tasks(g, io, mris, md, &c.fixed, &mut pn, verbose)?;
                let mut fd = vec![NPY; wu * hu * du];
                run_distances(&tasks, md, &mut fd, hu, du, n_threads);
                c.fixed_dist = Some(fd);
            }
            let mut dist = c.fixed_dist.clone().unwrap_or_default();
            let tasks = build_tasks(g, io, mris, md, &dynamic, &mut pn, verbose)?;
            run_distances(&tasks, md, &mut dist, hu, du, n_threads);
            dist
        }
    };
    ctx.pn = pn;
    // FreeSurfer's merge of its one thread's array into the volume
    let sign = &mut vols.sign;
    for i in 0..wu {
        for j in 0..hu {
            for k in 0..du {
                let mut v = NPY;
                update_elt(&mut v, dist[(i * hu + j) * du + k]);
                sign.set(i as i32, j as i32, k as i32, v);
            }
        }
    }
    let md = &vols.defect;
    let (mri_white, mri_gray) = (&vols.white, &vols.gray);
    let mut white_ll = defect.white_mean_ll;
    let mut gray_ll = defect.gray_mean_ll;
    let (mut nwhite, mut ngray) = (1i32, 1i32);
    let mut int_g = defect.gray_mean;
    let mut int_w = defect.white_mean;
    let mut max_distance = 0f32;
    for k in 3..d - 3 {
        for j in 3..h - 3 {
            for i in 3..w - 3 {
                let m = md.at(i, j, k);
                if m == 0 {
                    continue;
                }
                let val = sign.at(i, j, k);
                if val == NPY {
                    continue;
                }
                if val.abs() > max_distance {
                    max_distance = val.abs();
                }
                if f64::from(val) > 0.5 {
                    gray_ll += mri_gray.at(i, j, k);
                    int_g += f32::from(m);
                    ngray += 1;
                }
                if f64::from(val) < -0.5 {
                    white_ll += mri_white.at(i, j, k);
                    int_w += f32::from(m);
                    nwhite += 1;
                }
            }
        }
    }
    white_ll /= nwhite as f32;
    gray_ll /= ngray as f32;
    let _ = (int_w / nwhite as f32, int_g / ngray as f32);
    let mut max_distance = if 1.0f32 >= max_distance {
        1.0f32
    } else {
        max_distance
    };
    max_distance = if 2.0f32 < max_distance {
        2.0f32
    } else {
        max_distance
    };
    for (p, &dv) in defect.vertices.iter().enumerate() {
        if defect.status[p] == DISCARD_VERTEX {
            continue;
        }
        let vno = vertex_trans[dv as usize] as usize;
        let v = mris.vertex(vno);
        let (i, j, k) = (md.ivol(v.fx), md.jvol(v.fy), md.kvol(v.fz));
        if !md.inside(i, j, k) {
            continue;
        }
        let mut val = sign.at(i, j, k);
        if val == NPY {
            val = 1.0;
        } else {
            val = val.abs() / max_distance;
        }
        val = if 1.0f32 < val { 1.0 } else { val };
        mris.vertex_mut(vno).curvbak *= val;
    }
    tp.unmri_ll = white_ll + gray_ll;
    Ok(f64::from(white_ll + gray_ll))
}

/// The faces to score at a patch: all of them tested now, or (the defect's cache valid for this
/// patch) the movable and the patch's faces tested now on top of the fixed faces' distances.
enum Plan {
    Full(Vec<(usize, [i32; 6])>),
    Cached(Vec<(usize, [i32; 6])>),
}

/// [`Plan`] for this patch. The fixed faces' distances are reused when nothing they read can have
/// changed: the cache built for this face count and volume; no face below that count holding a
/// defect vertex (so every face there keeps its corners); no patch face touching a fixed
/// candidate's corner (so their pseudo-normals and the faces across their edges stay); `verbose`
/// below 3 (the pseudo-normals' messages are then never printed). The distance of a voxel is the
/// least over the faces that reach it whatever their order (a face is skipped only when it is
/// farther; only a zero distance's sign could follow the order, and no output reads that sign),
/// so the fixed faces' distances then the others' give the same result as every face in order.
fn plan_candidates(
    ctx: &mut DefectContext,
    mris: &Mris,
    md: &DefectVolume<u8>,
    delta: i32,
    defect: &Defect,
    vertex_trans: &[i32],
    verbose: i32,
) -> Plan {
    let nfaces = usize::try_from(mris.nfaces).unwrap_or(0);
    let base = ctx.base_faces;
    if base <= 0 || base as usize > nfaces || verbose >= 3 {
        return Plan::Full(candidate_faces(mris, md, delta));
    }
    let extent = [md.width, md.height, md.depth];
    let origin = [
        md.xstart.to_bits(),
        md.ystart.to_bits(),
        md.zstart.to_bits(),
        md.xsize.to_bits(),
        md.ysize.to_bits(),
        md.zsize.to_bits(),
    ];
    let fits = |c: &CandidateCache| {
        c.base_faces == base && c.delta == delta && c.extent == extent && c.origin == origin
    };
    if !ctx.cache.as_ref().is_some_and(fits) {
        let nverts = usize::try_from(mris.nvertices).unwrap_or(0);
        // 1: a vertex the search may move or connect (the defect's, its border's, its hull's);
        // 2: a defect vertex (moved by the patches)
        let mut moves = vec![0u8; nverts];
        for &v in defect.border.iter().chain(defect.chull.iter()) {
            let t = vertex_trans[v as usize];
            if t >= 0 {
                moves[t as usize] = 1;
            }
        }
        for &v in &defect.vertices {
            let t = vertex_trans[v as usize];
            if t >= 0 {
                moves[t as usize] = 2;
            }
        }
        let mut c = CandidateCache {
            base_faces: base,
            delta,
            extent,
            origin,
            corner: vec![false; nverts],
            reusable: true,
            ..CandidateCache::default()
        };
        for fno in 0..base as usize {
            let fv = mris.face(fno).v;
            if fv.iter().any(|&v| moves[v as usize] == 2) {
                c.reusable = false;
            }
            if fv.iter().any(|&v| moves[v as usize] != 0) {
                c.movable.push(fno);
            } else if let Some(b) = box_test(mris, md, delta, fno) {
                c.fixed.push((fno, b));
                for v in fv {
                    c.corner[v as usize] = true;
                }
            }
        }
        ctx.cache = Some(c);
    }
    let c = ctx.cache.as_ref().expect("the cache");
    let tested: Vec<(usize, [i32; 6])> = c
        .movable
        .iter()
        .copied()
        .chain(base as usize..nfaces)
        .filter_map(|fno| box_test(mris, md, delta, fno).map(|b| (fno, b)))
        .collect();
    let reuse = c.reusable
        && (base as usize..nfaces).all(|fno| {
            mris.face(fno)
                .v
                .iter()
                .all(|&v| !c.corner.get(v as usize).copied().unwrap_or(true))
        });
    if reuse {
        return Plan::Cached(tested);
    }
    // every candidate in face order: the fixed faces' answers merged with those tested now
    let mut out = Vec::with_capacity(c.fixed.len() + tested.len());
    let mut fixed = c.fixed.iter().peekable();
    for t in tested {
        while let Some(&&f) = fixed.peek() {
            if f.0 < t.0 {
                out.push(f);
                fixed.next();
            } else {
                break;
            }
        }
        out.push(t);
    }
    out.extend(fixed.copied());
    Plan::Full(out)
}

/// Each candidate face's distance task (lines 2085-2270): the pseudo-normals of its corners (each
/// vertex once, in the faces' order, as FreeSurfer's shared cache), its corners, edges, normals
/// and reach; the pseudo-normals' room cleared after.
fn build_tasks(
    g: &mut Globals,
    io: &mut Io,
    mris: &mut Mris,
    md: &DefectVolume<u8>,
    cands: &[(usize, [i32; 6])],
    pn: &mut Vec<Option<[f32; 3]>>,
    verbose: i32,
) -> Result<Vec<Task>, Fatal> {
    let nverts = usize::try_from(mris.nvertices).unwrap_or(0);
    pn.resize(nverts, None);
    let (w, h, d) = (md.width, md.height, md.depth);
    for &(fno, _) in cands {
        for vno in mris.face(fno).v {
            let vno = vno as usize;
            if pn[vno].is_none() {
                pn[vno] = Some(compute_vertex_pseudo_normal(g, io, mris, vno, verbose)?);
            }
        }
    }
    let mut tasks = Vec::with_capacity(cands.len());
    for &(fno, b) in cands {
        let f = mris.face(fno).v;
        let pos = |vno: i32| {
            let v = mris.vertex(vno as usize);
            [v.origx, v.origy, v.origz]
        };
        let (p0, p1, p2) = (pos(f[0]), pos(f[1]), pos(f[2]));
        let fno_i = fno as i32;
        let o01 = find_other_edge_face(mris, fno_i, f[0], f[1]);
        let o12 = find_other_edge_face(mris, fno_i, f[1], f[2]);
        let o20 = find_other_edge_face(mris, fno_i, f[2], f[0]);
        let nf = get_face_norm(mris, fno);
        let nf0 = get_face_norm(mris, o01 as usize);
        let nf1 = get_face_norm(mris, o12 as usize);
        let nf2 = get_face_norm(mris, o20 as usize);
        let n_f = [nf.nx, nf.ny, nf.nz];
        let e0 = [p1[0] - p0[0], p1[1] - p0[1], p1[2] - p0[2]];
        let e1 = [p2[0] - p1[0], p2[1] - p1[1], p2[2] - p1[2]];
        let e2 = [p0[0] - p2[0], p0[1] - p2[1], p0[2] - p2[2]];
        let n_e = |o: &larmorx_freesurfer_surf::aaa::FaceNormCacheEntry| {
            [nf.nx + o.nx, nf.ny + o.ny, nf.nz + o.nz]
        };
        // the centre (`0.33f` times the sum) and the farthest corner's distance, 1 % wider
        let mut c = [0f32; 3];
        for p in [p0, p1, p2] {
            c[0] += p[0];
            c[1] += p[1];
            c[2] += p[2];
        }
        c = [c[0] * 0.33f32, c[1] * 0.33f32, c[2] * 0.33f32];
        let mut far2 = 0f32;
        for p in [p0, p1, p2] {
            let (x, y, z) = (c[0] - p[0], c[1] - p[1], c[2] - p[2]);
            let s = x * x + y * y + z * z;
            far2 = if far2 >= s { far2 } else { s };
        }
        let reach = far2.sqrt() * 1.01f32;
        let nv = |vno: i32| pn[vno as usize].unwrap_or([0.0; 3]);
        tasks.push(Task {
            imin: b[0].max(0),
            imax: b[1].min(w - 1),
            jmin: b[2].max(0),
            jmax: b[3].min(h - 1),
            kmin: b[4].max(0),
            kmax: b[5].min(d - 1),
            p0,
            p1,
            p2,
            n_f,
            n: [cross(n_f, e0), cross(n_f, e1), cross(n_f, e2)],
            e: [e0, e1, e2],
            n_e: [n_e(&nf0), n_e(&nf1), n_e(&nf2)],
            n_v: [nv(f[0]), nv(f[1]), nv(f[2])],
            sqr3_e: [sqr3(e0), sqr3(e1), sqr3(e2)],
            c,
            reach,
        });
    }
    for &(fno, _) in cands {
        for vno in mris.face(fno).v {
            pn[vno as usize] = None;
        }
    }
    Ok(tasks)
}

/// The distances of `tasks` into `dist` (`i`-major: column, row, slice), the columns split between
/// threads.
fn run_distances(
    tasks: &[Task],
    md: &DefectVolume<u8>,
    dist: &mut [f32],
    hu: usize,
    du: usize,
    n_threads: usize,
) {
    let col = hu * du;
    let wu = if col > 0 { dist.len() / col } else { 0 };
    if col == 0 || wu == 0 || tasks.is_empty() {
        return;
    }
    let threads = n_threads.max(1).min(wu);
    let per = wu.div_ceil(threads);
    let parts: Vec<(usize, &mut [f32])> = dist.chunks_mut(per * col).enumerate().collect();
    team::run(threads, parts, |(k, part)| {
        let i0 = (k * per) as i32;
        let i1 = i0 + (part.len() / col) as i32;
        distances(tasks, md, part, i0, i1, hu, du);
    });
}

/// The distances of every task over the columns `i0..i1` (`part`, `i`-major), each task in turn
/// (lines 2271-2964 for one thread's array).
fn distances(
    tasks: &[Task],
    md: &DefectVolume<u8>,
    part: &mut [f32],
    i0: i32,
    i1: i32,
    hu: usize,
    du: usize,
) {
    let mut jmap: Vec<f32> = Vec::new();
    let mut kmap: Vec<f32> = Vec::new();
    let mut todo: Vec<i32> = Vec::new();
    for t in tasks {
        let ia = t.imin.max(i0);
        let ib = t.imax.min(i1 - 1);
        if ia > ib {
            continue;
        }
        jmap.clear();
        jmap.extend((t.jmin..=t.jmax).map(|j| md.ysurf(j)));
        kmap.clear();
        kmap.extend((t.kmin..=t.kmax).map(|k| md.zsurf(k)));
        let (p0, p1, p2) = (t.p0, t.p1, t.p2);
        let [cx, cy, cz] = t.c;
        for i in ia..=ib {
            let x = md.xsurf(i);
            let v0x = x - p0[0];
            let v1x = x - p1[0];
            let v2x = x - p2[0];
            let vx = (v0x + v1x + v2x) * 0.333_333_3_f32;
            let base = (i - i0) as usize * hu;
            for j in t.jmin..=t.jmax {
                let y = jmap[(j - t.jmin) as usize];
                let v0y = y - p0[1];
                let v1y = y - p1[1];
                let v2y = y - p2[1];
                let vy = (v0y + v1y + v2y) * 0.333_333_3_f32;
                let pps = (x - cx) * (x - cx) + (y - cy) * (y - cy);
                let row = &mut part[(base + j as usize) * du..(base + j as usize + 1) * du];
                todo.clear();
                for k in t.kmin..=t.kmax {
                    let zt = kmap[(k - t.kmin) as usize];
                    let dk = row[k as usize];
                    let dc = pps + (zt - cz) * (zt - cz);
                    let r = dk.abs() + t.reach;
                    if dc * 0.98f32 <= r * r {
                        todo.push(k);
                    }
                }
                for &k in &todo {
                    let z = kmap[(k - t.kmin) as usize];
                    let vec0 = [v0x, v0y, z - p0[2]];
                    let vec1 = [v1x, v1y, z - p1[2]];
                    let vec2 = [v2x, v2y, z - p2[2]];
                    let vec = [vx, vy, (vec0[2] + vec1[2] + vec2[2]) * 0.333_333_3_f32];
                    let val0 = dot(vec0, t.n[0]);
                    let val1 = dot(vec1, t.n[1]);
                    let val2 = dot(vec2, t.n[2]);
                    let elt = &mut row[k as usize];
                    if val0 >= 0.0 && val1 >= 0.0 && val2 >= 0.0 {
                        update_elt(elt, dot(t.n_f, vec));
                        continue;
                    }
                    let mut least = NPY * NPY;
                    let mut sign = 0f32;
                    let mut set = false;
                    let vecs = [vec0, vec1, vec2];
                    for (s, val_s) in [val0, val1, val2].into_iter().enumerate() {
                        if val_s > 0.0 || val_s.is_nan() {
                            continue;
                        }
                        let (vs, es) = (vecs[s], t.e[s]);
                        let next = (s + 1) % 3;
                        let val = dot(vs, es);
                        let (ds, sg) = if val < 0.0 {
                            (sqr3(vs), dot(t.n_v[s], vs))
                        } else if val < sqr3(es) {
                            let q = sqr3(vs) - val * val / t.sqr3_e[s];
                            let q = if 0.0 >= q { 0.0 } else { q };
                            (q, dot(t.n_e[s], vs))
                        } else {
                            (sqr3(vecs[next]), dot(t.n_v[next], vecs[next]))
                        };
                        if !set || least > ds {
                            least = ds;
                            sign = sg;
                            set = true;
                        }
                    }
                    update_elt_sq(elt, sign, least);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tie_keeps_the_positive_distance_and_a_nan_is_never_stored() {
        let mut f = -2.0f32;
        update_elt(&mut f, 2.0);
        assert_eq!(f, 2.0);
        update_elt(&mut f, -2.0);
        assert_eq!(f, 2.0);
        update_elt(&mut f, f32::from_bits(0x7fc0_0001));
        assert_eq!(f, 2.0);
        update_elt(&mut f, -1.5);
        assert_eq!(f, -1.5);
        let mut npy = NPY;
        update_elt(&mut npy, -NPY);
        assert_eq!(npy, NPY);
    }

    #[test]
    fn the_squared_form_skips_far_faces_and_signs_by_its_argument() {
        let mut f = 1.0f32;
        update_elt_sq(&mut f, 1.0, 1.02);
        assert_eq!(f, 1.0);
        update_elt_sq(&mut f, -1.0, 0.25);
        assert_eq!(f, -0.5);
        update_elt_sq(&mut f, 0.5, 0.25);
        assert_eq!(f, 0.5);
        let mut z = 1.0f32;
        update_elt_sq(&mut z, 0.0, 0.0);
        assert_eq!(z.to_bits(), (-0.0f32).to_bits());
    }

    #[test]
    fn min3_and_max3_follow_the_macros() {
        assert_eq!(min3(3.0, 1.0, 2.0), 1.0);
        assert_eq!(max3(3.0, 1.0, 2.0), 3.0);
        assert_eq!(min3(0.0, -0.0, 1.0).to_bits(), (-0.0f32).to_bits());
        assert_eq!(max3(-0.0, 0.0, -1.0).to_bits(), (-0.0f32).to_bits());
    }
}
