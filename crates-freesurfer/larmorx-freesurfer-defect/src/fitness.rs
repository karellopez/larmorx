// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! A patch's fitness in the genetic search (`utils/mrisurf_defect.cpp`): `mrisDefectPatchFitness`
//! (7414-7512) and what it calls: `computeDisplacement` (7395), `defectMatch` (5832),
//! `defectSmooth` (5843-6158), `defectMaximizeLikelihood(_new)` (6281-6374),
//! `computeDefectFaceNormals` (6652-6690, with `DefectFacesCache` 440-458),
//! `computeDefectVertexNormals` (6692-6734), `mrisComputeDefectLogLikelihood` (1432-1496),
//! `mrisComputeDefectMRILogLikelihood` (1421), `computeDefectTangentPlaneAtVertex` (851),
//! `computeDefectSecondFundamentalForm` (902-1068), `mrisCheckDefectFaces` (1259) and
//! `updateVertexStatistics` (5139-5204). The volume term is [`crate::unlikelihood`].
//!
//! Arithmetic in the C expressions' types and order through fs.core's `sse` operations (a NaN's
//! bits as x86-64's); `tanh` of a `float` is C++'s `tanhf` (glibc's with `reproduce`, the correctly
//! rounded one by default, `larmorx_core::math`).

use larmorx_core::math;
use larmorx_freesurfer_core::diag::BUILD_ROOT;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::Fatal;
use larmorx_freesurfer_core::matrix::{
    MATRIX_REAL, Matrix, matrix_alloc, matrix_alloc2, matrix_multiply,
};
use larmorx_freesurfer_core::matrix_decomp::{
    matrix_condition_number, matrix_eigen_system, matrix_svd_eigen_values, matrix_svd_inverse,
};
use larmorx_freesurfer_core::matrix_ops::matrix_transpose;
use larmorx_freesurfer_core::sse::{add, add64, div, div64, mul, mul64, sqrt, sub, sub64};
use larmorx_freesurfer_mri::mri::Mri;
use larmorx_freesurfer_surf::aaa::SurfGlobals;
use larmorx_freesurfer_surf::coords::{self, Io};
use larmorx_freesurfer_surf::facenorm::{compute_defect_face_normal, get_face_norm};
use larmorx_freesurfer_surf::mris::Mris;
use larmorx_freesurfer_surf::toprest::vertex_in_face;
use larmorx_freesurfer_volume::sample::sample_volume;

use crate::optimal::{PatchVolumes, Setup};
use crate::patch::{DefectPatch, EdgeTable, RandomPatch};
use crate::retess::{
    IntersectStatics, compute_patch_euler_number, detect_defect_faces, orient_defect_faces,
    restore_after_patch, retessellate_defect,
};
use crate::stats::{
    curvature_log_likelihood, face_mri_log_likelihood, normal_dot_log_likelihood, to_voxel,
    vertex_mri_log_likelihood,
};
use crate::tessellate::Inputs;
use crate::types::{DISCARD_VERTEX, Defect, TopologyParms, Tp};
use crate::unlikelihood::{DefectContext, UnlikelihoodStatics, defect_mri_log_unlikelihood};

/// `TEMPORARY_RIPPED_FACE`: a face's rip flag while its normal is computed once.
const TEMPORARY_RIPPED_FACE: i8 = 2;
/// `FINAL_VERTEX` (`mrisurf_defect.h`).
pub(crate) const FINAL_VERTEX: i16 = 2;
/// `ILL_CONDITIONED` (`mrisurf_base.h`).
const ILL_CONDITIONED: f32 = 500000.0;

/// `FZERO` of a `float`.
fn fzero(x: f32) -> bool {
    x.abs() < f32::EPSILON
}

/// `FZERO` of a `double`.
fn fzero64(x: f64) -> bool {
    x.abs() < f64::from(f32::EPSILON)
}

/// The likelihood's process statics (`mrisComputeDefectLogLikelihood`'s `first_time` and the
/// file's weights `l_mri`, `l_unmri`, `l_curv`, `l_qcurv`, 1 until the first call copies the
/// search's parameters; `l_unmri` is the parameters' again after every call).
#[derive(Clone, Copy, Debug)]
pub struct LikelihoodStatics {
    pub first_time: bool,
    pub l_mri: f64,
    pub l_unmri: f64,
    pub l_curv: f64,
    pub l_qcurv: f64,
    pub unlikelihood: UnlikelihoodStatics,
}

impl Default for LikelihoodStatics {
    fn default() -> Self {
        LikelihoodStatics {
            first_time: true,
            l_mri: 1.0,
            l_unmri: 1.0,
            l_curv: 1.0,
            l_qcurv: 1.0,
            unlikelihood: UnlikelihoodStatics::default(),
        }
    }
}

fn faces_of(mris: &Mris, vno: usize) -> Vec<i32> {
    let vt = mris.topology(vno);
    let num = usize::from(vt.num);
    vt.f.as_deref()
        .map_or_else(Vec::new, |f| f[..num.min(f.len())].to_vec())
}

fn nbrs(mris: &Mris, vno: usize, count: usize) -> Vec<i32> {
    let vt = mris.topology(vno);
    let v = vt.v.as_deref().unwrap_or(&[]);
    v[..count.min(v.len())].to_vec()
}

/// `computeDisplacement(mris, dp)`: each kept defect vertex's `curvbak` its distance from `f`
/// (the position before the patch was smoothed) to its original position (`float`).
pub fn compute_displacement(mris: &mut Mris, defect: &Defect, vertex_trans: &[i32]) {
    for (p, &dv) in defect.vertices.iter().enumerate() {
        if defect.status[p] == DISCARD_VERTEX {
            continue;
        }
        let v = mris.vertex_mut(vertex_trans[dv as usize] as usize);
        let dx = sub(v.fx, v.origx);
        let dy = sub(v.fy, v.origy);
        let dz = sub(v.fz, v.origz);
        let val = add(add(mul(dx, dx), mul(dy, dy)), mul(dz, dz));
        v.curvbak = sqrt(val);
    }
}

/// `computeDefectFaceNormals(mris, dp, dfc)`: with a filled cache, each of its faces' normal
/// computed (`computeDefectFaceNormal`); otherwise each face of the patch's vertices not ripped,
/// once (marked `TEMPORARY_RIPPED_FACE` meanwhile, then unmarked), appended to `cache` when one is
/// given.
pub fn compute_defect_face_normals(mris: &mut Mris, tp: &Tp, cache: Option<&mut Vec<i32>>) {
    if let Some(c) = cache.as_deref()
        && !c.is_empty()
    {
        for &f in c {
            compute_defect_face_normal(mris, f as usize);
        }
        return;
    }
    let mut cache = cache;
    let nv = usize::try_from(tp.nvertices).unwrap_or(0);
    for &vno in &tp.vertices[..nv] {
        for f in faces_of(mris, vno as usize) {
            if mris.face(f as usize).ripflag != 0 {
                continue;
            }
            compute_defect_face_normal(mris, f as usize);
            if let Some(c) = cache.as_deref_mut() {
                c.push(f);
            }
            mris.face_mut(f as usize).ripflag = TEMPORARY_RIPPED_FACE;
        }
    }
    for &vno in &tp.vertices[..nv] {
        for f in faces_of(mris, vno as usize) {
            let face = mris.face_mut(f as usize);
            if face.ripflag == TEMPORARY_RIPPED_FACE {
                face.ripflag = 0;
            }
        }
    }
}

/// `computeDefectVertexNormals(mris, dp)`: each patch vertex's normal the `float` sum of its
/// faces' cached normals over its `sqrtf` length (`normal vector of length zero at vertex <v> with
/// <n> faces` on standard error, and length 1, when the length is below `FLT_EPSILON` and the
/// vertex has faces).
pub fn compute_defect_vertex_normals(io: &mut Io, mris: &mut Mris, tp: &Tp) {
    let nv = usize::try_from(tp.nvertices).unwrap_or(0);
    for &vno in &tp.vertices[..nv] {
        let vno = vno as usize;
        let (mut nx, mut ny, mut nz) = (0f32, 0f32, 0f32);
        let f = faces_of(mris, vno);
        for &fno in &f {
            let n = get_face_norm(mris, fno as usize);
            nx = add(nx, n.nx);
            ny = add(ny, n.ny);
            nz = add(nz, n.nz);
        }
        let mut len = sqrt(add(add(mul(nx, nx), mul(ny, ny)), mul(nz, nz)));
        if fzero(len) {
            if !f.is_empty() {
                let _ = writeln!(
                    io.err,
                    "normal vector of length zero at vertex {vno} with {} faces",
                    f.len()
                );
            }
            len = 1.0;
        }
        let v = mris.vertex_mut(vno);
        v.nx = div(nx, len);
        v.ny = div(ny, len);
        v.nz = div(nz, len);
    }
}

fn set_orig(
    g: &mut Globals,
    io: &mut Io,
    mris: &mut Mris,
    vno: i32,
    line: i32,
) -> Result<(), Fatal> {
    let file = format!("{BUILD_ROOT}/utils/mrisurf_defect.cpp");
    let v = mris.vertex(vno as usize);
    let (x, y, z) = (v.tx, v.ty, v.tz);
    coords::set_original_xyz(g, io, mris, vno, x, y, z, &file, line)
}

/// The neighbours' offset sums of `defectSmooth`'s types 2 and 4 or more (lines 5928-5937): the
/// loop steps by two (its counter is incremented twice, FS-1563), so every other 1-hop neighbour
/// is summed (`dx`, `sqrtf` lengths in `sd`) and the count is the loop's last counter (the number
/// of neighbours rounded up to even).
fn half_neighbour_sums(mris: &Mris, vno: usize, p: [f32; 3]) -> ([f32; 4], i32) {
    let vnum = i32::from(mris.topology(vno).vnum);
    let nb = nbrs(mris, vno, vnum.max(0) as usize);
    let (mut sx, mut sy, mut sz, mut sd) = (0f32, 0f32, 0f32, 0f32);
    let mut n = 0i32;
    while n < vnum {
        let vn = mris.vertex(nb[n as usize] as usize);
        let dx = sub(vn.origx, p[0]);
        let dy = sub(vn.origy, p[1]);
        let dz = sub(vn.origz, p[2]);
        sx = add(sx, dx);
        sy = add(sy, dy);
        sz = add(sz, dz);
        sd = add(sd, sqrt(add(add(mul(dx, dx), mul(dy, dy)), mul(dz, dz))));
        n += 2;
    }
    ([sx, sy, sz, sd], n)
}

/// The 1-hop neighbours' mean original position (`float` sums over the count; the sums alone with
/// no neighbours), types 1 and 3 and the default's.
fn neighbour_mean(mris: &Mris, vno: usize) -> [f32; 3] {
    let vnum = usize::try_from(mris.topology(vno).vnum).unwrap_or(0);
    let (mut x, mut y, mut z) = (0f32, 0f32, 0f32);
    for &m in &nbrs(mris, vno, vnum) {
        let vn = mris.vertex(m as usize);
        x = add(x, vn.origx);
        y = add(y, vn.origy);
        z = add(z, vn.origz);
    }
    if vnum != 0 {
        let n = vnum as f32;
        x = div(x, n);
        y = div(y, n);
        z = div(z, n);
    }
    [x, y, z]
}

/// `v->t = v->orig + alpha * (m - v->orig)` (the product and sum in `double`).
fn toward(mris: &mut Mris, vno: usize, m: [f32; 3], alpha: f64) {
    let v = mris.vertex_mut(vno);
    v.tx = add64(
        f64::from(v.origx),
        mul64(alpha, f64::from(sub(m[0], v.origx))),
    ) as f32;
    v.ty = add64(
        f64::from(v.origy),
        mul64(alpha, f64::from(sub(m[1], v.origy))),
    ) as f32;
    v.tz = add64(
        f64::from(v.origz),
        mul64(alpha, f64::from(sub(m[2], v.origz))),
    ) as f32;
}

/// `defectSmooth(mris, dp, niter, alpha, type)`: nothing without inside vertices or with type 0.
/// Type 1: `niter` rounds moving each inside vertex `alpha` of the way to its neighbours' mean.
/// Type 2: from the defect's mean curvatures (`rmin = -1 / k1_mean`, `rmax = -1 / k2_mean`, `E =
/// (1/rmin + 1/rmax) / 2`, `F = 6 / (1/rmin - 1/rmax)`), `niter` rounds of: the patch's face and
/// vertex normals, then each inside vertex moved by `alpha` times the tangential part of its
/// neighbours' mean offset plus `f` times the normal part, `f = (1 + tanhf(F (1/r - E))) / 2`
/// with `r = sd² / (2 |nc|)` (the half-neighbour sums, FS-1563). Type 3: the inside vertices whose
/// neighbours not yet chosen all have an `undefval` at least theirs are chosen, repeatedly; more
/// than half chosen: type 2 instead (and nothing after it); else 20 rounds of type 1's move (alpha
/// 0.5) on the chosen ones and then type 2 for 20 rounds (alpha 0.1). Other types: the curvature
/// `2 nc / sd²` of each inside vertex (in `curv`), their mean and variance over all the patch's
/// vertices, and `niter` rounds of type 1's move on those more than one deviation from the mean.
/// Every type but 0 ends with the patch's face and vertex normals.
#[allow(clippy::too_many_arguments)]
pub fn defect_smooth(
    g: &mut Globals,
    io: &mut Io,
    mris: &mut Mris,
    tp: &Tp,
    defect: &Defect,
    mut niter: i32,
    mut alpha: f64,
    kind: i32,
) -> Result<(), Fatal> {
    let ninside = usize::try_from(tp.ninside).unwrap_or(0);
    if ninside == 0 || kind == 0 {
        return Ok(());
    }
    let inside: Vec<i32> = tp.vertices[..ninside].to_vec();
    let ef = || {
        let rmin = div(-1.0, defect.k1_mean);
        let rmax = div(-1.0, defect.k2_mean);
        let e = div(add(div(1.0, rmin), div(1.0, rmax)), 2.0);
        let f = div(6.0, sub(div(1.0, rmin), div(1.0, rmax)));
        (e, f)
    };
    match kind {
        1 => {
            while niter > 0 {
                niter -= 1;
                for &vno in &inside {
                    let m = neighbour_mean(mris, vno as usize);
                    toward(mris, vno as usize, m, alpha);
                }
                for &vno in &inside {
                    set_orig(g, io, mris, vno, 5896)?;
                }
            }
        }
        2 => {
            let (e, f_) = ef();
            while niter > 0 {
                niter -= 1;
                compute_defect_face_normals(mris, tp, None);
                compute_defect_vertex_normals(io, mris, tp);
                for &vno in &inside {
                    let vno = vno as usize;
                    let v = mris.vertex(vno);
                    let p = [v.origx, v.origy, v.origz];
                    let (nx, ny, nz) = (v.nx, v.ny, v.nz);
                    let ([sx, sy, sz, sd], n) = half_neighbour_sums(mris, vno, p);
                    let nf = n as f32;
                    let (sx, sy, sz, sd) = (div(sx, nf), div(sy, nf), div(sz, nf), div(sd, nf));
                    let nc = add(add(mul(sx, nx), mul(sy, ny)), mul(sz, nz));
                    let (sxn, syn, szn) = (mul(nc, nx), mul(nc, ny), mul(nc, nz));
                    let (sxt, syt, szt) = (sub(sx, sxn), sub(sy, syn), sub(sz, szn));
                    let r = if nc > 0.0 { nc } else { -nc };
                    let r = div(mul(sd, sd), mul(2.0, r));
                    let t = mul(f_, sub(div(1.0, r), e));
                    let th = if g.notices.reproduce() {
                        math::tanhf_glibc(t)
                    } else {
                        math::tanhf(t)
                    };
                    let f = div(add(1.0, th), 2.0);
                    let v = mris.vertex_mut(vno);
                    v.tx = add64(
                        f64::from(p[0]),
                        mul64(alpha, f64::from(add(sxt, mul(f, sxn)))),
                    ) as f32;
                    v.ty = add64(
                        f64::from(p[1]),
                        mul64(alpha, f64::from(add(syt, mul(f, syn)))),
                    ) as f32;
                    v.tz = add64(
                        f64::from(p[2]),
                        mul64(alpha, f64::from(add(szt, mul(f, szn)))),
                    ) as f32;
                }
                for &vno in &inside {
                    set_orig(g, io, mris, vno, 5962)?;
                }
            }
        }
        3 => {
            let nstrictly = ninside;
            for &vno in &inside {
                mris.vertex_mut(vno as usize).old_undefval = 0;
            }
            let mut changed = true;
            let mut percentage = 0f32;
            while changed {
                changed = false;
                for &vno in &inside {
                    let vno = vno as usize;
                    if mris.vertex(vno).old_undefval != 0 {
                        continue;
                    }
                    let u = mris.vertex(vno).undefval;
                    let vnum = usize::try_from(mris.topology(vno).vnum).unwrap_or(0);
                    let should = nbrs(mris, vno, vnum).iter().all(|&m| {
                        let vn = mris.vertex(m as usize);
                        !(vn.old_undefval == 0 && vn.undefval < u)
                    });
                    if should {
                        changed = true;
                        mris.vertex_mut(vno).old_undefval = 1;
                        percentage = add(percentage, 1.0);
                    }
                }
            }
            percentage = div(mul(100.0, percentage), nstrictly as f32);
            if percentage > 50.0 {
                return defect_smooth(g, io, mris, tp, defect, niter, alpha, 2);
            }
            niter = 20;
            alpha = 0.5;
            while niter > 0 {
                niter -= 1;
                for &vno in &inside {
                    if mris.vertex(vno as usize).old_undefval == 0 {
                        continue;
                    }
                    let m = neighbour_mean(mris, vno as usize);
                    toward(mris, vno as usize, m, alpha);
                }
                for &vno in &inside {
                    if mris.vertex(vno as usize).old_undefval == 0 {
                        continue;
                    }
                    set_orig(g, io, mris, vno, 6040)?;
                }
            }
            defect_smooth(g, io, mris, tp, defect, 20, 0.1, 2)?;
        }
        _ => {
            let _ = ef();
            compute_defect_face_normals(mris, tp, None);
            compute_defect_vertex_normals(io, mris, tp);
            let (mut mean, mut var) = (0f32, 0f32);
            for &vno in &inside {
                let vno = vno as usize;
                let v = mris.vertex(vno);
                let p = [v.origx, v.origy, v.origz];
                let (nx, ny, nz) = (v.nx, v.ny, v.nz);
                let ([sx, sy, sz, sd], n) = half_neighbour_sums(mris, vno, p);
                let nf = n as f32;
                let (sx, sy, sz, sd) = (div(sx, nf), div(sy, nf), div(sz, nf), div(sd, nf));
                let nc = add(add(mul(sx, nx), mul(sy, ny)), mul(sz, nz));
                let r = div(mul(2.0, nc), mul(sd, sd));
                mean = add(mean, r);
                var = add(var, mul(r, r));
                mris.vertex_mut(vno).curv = r;
            }
            let nv = tp.nvertices as f32;
            mean = div(mean, nv);
            var = sub(div(var, nv), mul(mean, mean));
            if var < 0.0 {
                var = 0.0;
            }
            let sd = sqrt(var);
            let chosen: Vec<i32> = inside
                .iter()
                .copied()
                .filter(|&vno| {
                    let c = mris.vertex(vno as usize).curv;
                    c < sub(mean, sd) || c > add(mean, sd)
                })
                .collect();
            while niter > 0 {
                niter -= 1;
                for &vno in &chosen {
                    let m = neighbour_mean(mris, vno as usize);
                    toward(mris, vno as usize, m, alpha);
                }
                for &vno in &chosen {
                    set_orig(g, io, mris, vno, 6150)?;
                }
            }
        }
    }
    compute_defect_face_normals(mris, tp, None);
    compute_defect_vertex_normals(io, mris, tp);
    Ok(())
}

/// `defectMaximizeLikelihood(mri, mris, dp, niter, alpha)` (its `_new` form): `niter` rounds of:
/// each inside vertex `v` moved to `v + alpha d`, `d = (m - v) / 2 + g n` (`double`), `m` its
/// neighbours' mean original position, `n` its normal and `g = (white - gray) (mid - mean)`
/// clamped to ±0.2, with the volume sampled half a millimetre inside, at and outside the vertex
/// and `mean` the defect's white and gray means' average (`float`); then the new positions set
/// and the patch's face normals (the faces found at the first round, `DefectFacesCache`) and
/// vertex normals computed.
#[allow(clippy::too_many_arguments)]
pub fn defect_maximize_likelihood(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    mri: &Mri,
    mris: &mut Mris,
    tp: &Tp,
    defect: &Defect,
    mut niter: i32,
    alpha: f64,
) -> Result<(), Fatal> {
    let mean = f64::from(mul(add(defect.white_mean, defect.gray_mean), 0.5));
    let ninside = usize::try_from(tp.ninside).unwrap_or(0);
    let inside: Vec<i32> = tp.vertices[..ninside].to_vec();
    let mut cache: Vec<i32> = Vec::new();
    while niter > 0 {
        niter -= 1;
        for &vno in &inside {
            let vno = vno as usize;
            let v = mris.vertex(vno);
            let (x, y, z) = (f64::from(v.origx), f64::from(v.origy), f64::from(v.origz));
            let (nx, ny, nz) = (f64::from(v.nx), f64::from(v.ny), f64::from(v.nz));
            let vnum = usize::try_from(mris.topology(vno).vnum).unwrap_or(0);
            let (mut xm, mut ym, mut zm) = (0f64, 0f64, 0f64);
            if vnum > 0 {
                for &m in &nbrs(mris, vno, vnum) {
                    let vn = mris.vertex(m as usize);
                    xm = add64(xm, f64::from(vn.origx));
                    ym = add64(ym, f64::from(vn.origy));
                    zm = add64(zm, f64::from(vn.origz));
                }
                let inv = div64(1.0, vnum as f64);
                xm = mul64(xm, inv);
                ym = mul64(ym, inv);
                zm = mul64(zm, inv);
            }
            let lo = to_voxel(
                g,
                sg,
                io,
                sub64(x, mul64(0.5, nx)),
                sub64(y, mul64(0.5, ny)),
                sub64(z, mul64(0.5, nz)),
            )?;
            let mid = to_voxel(g, sg, io, x, y, z)?;
            let hi = to_voxel(
                g,
                sg,
                io,
                add64(x, mul64(0.5, nx)),
                add64(y, mul64(0.5, ny)),
                add64(z, mul64(0.5, nz)),
            )?;
            let (mut white_val, mut val, mut gray_val) = (0f64, 0f64, 0f64);
            sample_volume(g, io.err, mri, lo.0, lo.1, lo.2, &mut white_val);
            sample_volume(g, io.err, mri, mid.0, mid.1, mid.2, &mut val);
            sample_volume(g, io.err, mri, hi.0, hi.1, hi.2, &mut gray_val);
            let mut gg = mul64(sub64(white_val, gray_val), sub64(val, mean));
            if gg.abs() > 0.2 {
                gg = mul64(if gg > 0.0 { 1.0 } else { -1.0 }, 0.2);
            }
            let dx = add64(mul64(0.5, sub64(xm, x)), mul64(gg, nx));
            let dy = add64(mul64(0.5, sub64(ym, y)), mul64(gg, ny));
            let dz = add64(mul64(0.5, sub64(zm, z)), mul64(gg, nz));
            let v = mris.vertex_mut(vno);
            v.tx = add64(x, mul64(alpha, dx)) as f32;
            v.ty = add64(y, mul64(alpha, dy)) as f32;
            v.tz = add64(z, mul64(alpha, dz)) as f32;
        }
        for &vno in &inside {
            set_orig(g, io, mris, vno, 6365)?;
        }
        compute_defect_face_normals(mris, tp, Some(&mut cache));
        compute_defect_vertex_normals(io, mris, tp);
    }
    Ok(())
}

/// `defectMatch(mri, mris, dp, smooth, match)`: [`defect_smooth`] (25 rounds, alpha 0.1, type
/// `smooth`) when `smooth` is set, then [`defect_maximize_likelihood`] (40 rounds, alpha 0.5) when
/// `match` is.
#[allow(clippy::too_many_arguments)]
pub fn defect_match(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    mri: &Mri,
    mris: &mut Mris,
    tp: &Tp,
    defect: &Defect,
    smooth: i32,
    do_match: i32,
) -> Result<(), Fatal> {
    if smooth != 0 {
        defect_smooth(g, io, mris, tp, defect, 25, 0.1, smooth)?;
    }
    if do_match != 0 {
        defect_maximize_likelihood(g, sg, io, mri, mris, tp, defect, 40, 0.5)?;
    }
    Ok(())
}

fn fcross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        sub(mul(a[1], b[2]), mul(b[1], a[2])),
        sub(mul(a[2], b[0]), mul(b[2], a[0])),
        sub(mul(a[0], b[1]), mul(b[0], a[1])),
    ]
}

fn sqr3(a: [f32; 3]) -> f32 {
    add(add(mul(a[0], a[0]), mul(a[1], a[1])), mul(a[2], a[2]))
}

fn dot3(a: [f32; 3], b: [f32; 3]) -> f32 {
    add(add(mul(a[0], b[0]), mul(a[1], b[1])), mul(a[2], b[2]))
}

/// `computeDefectTangentPlaneAtVertex(mris, vno)`: `e1` the normal crossed with x (or with y when
/// that is shorter than `FLT_EPSILON` squared), normalized; `e2` the normal crossed with `e1`,
/// normalized (`first tangent vector of length zero at vertex <v>` or `second ...` on standard
/// error, and length 1, when a length is below `FLT_EPSILON`).
pub fn tangent_plane_at_vertex(io: &mut Io, mris: &mut Mris, vno: usize) {
    let v = mris.vertex(vno);
    let a = [v.nx, v.ny, v.nz];
    let mut c = fcross(a, [1.0, 0.0, 0.0]);
    let mut len = sqr3(c);
    if fzero(len) {
        c = fcross(a, [0.0, 1.0, 0.0]);
        len = sqr3(c);
    }
    len = sqrt(len);
    if fzero(len) {
        let _ = writeln!(
            io.err,
            "first tangent vector of length zero at vertex {vno}"
        );
        len = 1.0;
    }
    let e1 = [div(c[0], len), div(c[1], len), div(c[2], len)];
    let b = fcross(a, c);
    let mut len = sqrt(sqr3(b));
    if fzero(len) {
        let _ = writeln!(
            io.err,
            "second tangent vector of length zero at vertex {vno}"
        );
        len = 1.0;
    }
    let v = mris.vertex_mut(vno);
    (v.e1x, v.e1y, v.e1z) = (e1[0], e1[1], e1[2]);
    (v.e2x, v.e2y, v.e2z) = (div(b[0], len), div(b[1], len), div(b[2], len));
}

fn alloc(g: &mut Globals, io: &mut Io, rows: i32, cols: i32) -> Result<Matrix, Fatal> {
    Ok(matrix_alloc(g, io.out, io.err, rows, cols, MATRIX_REAL)?.expect("a matrix"))
}

fn alloc2(g: &mut Globals, io: &mut Io, rows: i32, cols: i32) -> Result<Matrix, Fatal> {
    Ok(matrix_alloc2(g, io.out, io.err, rows, cols, MATRIX_REAL)?.expect("a matrix"))
}

fn set_k(mris: &mut Mris, vno: usize, k1: f32, k2: f32) {
    let v = mris.vertex_mut(vno);
    v.k1 = k1;
    v.k2 = k2;
    v.K = mul(k1, k2);
    v.H = div(add(k1, k2), 2.0);
}

/// `computeDefectSecondFundamentalForm(mris, tp)`: for each patch vertex its tangent plane
/// ([`tangent_plane_at_vertex`]); with neighbours (`vtotal`), each neighbour's original offset `y`
/// gives `u = e1 . y`, `v = e2 . y` (`float`, then `double`), the row `u², 2 u v, v²` (as `float`)
/// and the height `n . y`; `height / (u² + v²)` (when that is `FLT_EPSILON` or more) kept for the
/// extremes. The fit `c = (Uᵀ U)⁻¹ Uᵀ z` (fs.maths' `float` matrices) gives the Hessian `[[2 c1,
/// 2 c2], [2 c2, 2 c3]]`; a condition number of 500000 or more gives `k1 = kmax`, `k2 = kmin`; else
/// its eigenvalues (`MatrixEigenSystem`, or `MatrixSVDEigenValues` when that fails) are `k1`, `k2`
/// with `K` and `H`, and, when the eigen system was found, the tangent plane turned to its
/// eigenvectors. A singular `Uᵀ U` gives curvatures 0 and turns the plane by the last eigenvectors
/// found in this call (none yet: zeros).
pub fn defect_second_fundamental_form(
    g: &mut Globals,
    io: &mut Io,
    mris: &mut Mris,
    tp: &Tp,
) -> Result<(), Fatal> {
    let mut v_c = alloc(g, io, 3, 1)?;
    let mut m_q = alloc(g, io, 2, 2)?;
    let mut m_eigen = alloc(g, io, 2, 2)?;
    let nv = usize::try_from(tp.nvertices).unwrap_or(0);
    for &vno in &tp.vertices[..nv] {
        let vno = vno as usize;
        tangent_plane_at_vertex(io, mris, vno);
        let v = mris.vertex(vno);
        let nrm = [v.nx, v.ny, v.nz];
        let e1 = [v.e1x, v.e1y, v.e1z];
        let e2 = [v.e2x, v.e2y, v.e2z];
        let p = [v.origx, v.origy, v.origz];
        let vtotal = i32::from(mris.topology(vno).vtotal);
        if vtotal <= 0 {
            continue;
        }
        let nb = nbrs(mris, vno, vtotal as usize);
        let mut m_u = alloc(g, io, vtotal, 3)?;
        let mut v_z = alloc(g, io, vtotal, 1)?;
        let mut kmin = 10000.0f32;
        let mut kmax = -kmin;
        for (n, &m) in nb.iter().enumerate() {
            let vn = mris.vertex(m as usize);
            let y = [
                sub(vn.origx, p[0]),
                sub(vn.origy, p[1]),
                sub(vn.origz, p[2]),
            ];
            let ui = f64::from(dot3(y, e1));
            let vi = f64::from(dot3(y, e2));
            let r = n as i32 + 1;
            m_u.set_relt(r, 1, mul64(ui, ui) as f32);
            m_u.set_relt(r, 2, mul64(mul64(2.0, ui), vi) as f32);
            m_u.set_relt(r, 3, mul64(vi, vi) as f32);
            let z = dot3(nrm, y);
            v_z.set_relt(r, 1, z);
            let rsq = add64(mul64(ui, ui), mul64(vi, vi)) as f32;
            if !fzero(rsq) {
                let k = div(z, rsq);
                if k > kmax {
                    kmax = k;
                }
                if k < kmin {
                    kmin = k;
                }
            }
        }
        let mut m_ut = alloc2(g, io, 3, vtotal)?;
        matrix_transpose(g, io.out, io.err, &m_u, Some(&mut m_ut))?;
        let mut m_tmp2 = alloc2(g, io, 3, 3)?;
        matrix_multiply(
            g,
            io.out,
            io.err,
            Some(&m_ut),
            Some(&m_u),
            Some(&mut m_tmp2),
        )?;
        let cond_no = matrix_condition_number(g, io.out, io.err, &m_tmp2)?;
        let mut m_inverse = alloc2(g, io, 3, 3)?;
        let inv = matrix_svd_inverse(g, io.out, io.err, &m_tmp2, Some(&mut m_inverse))?;
        let mut evalues = [0f32; 3];
        if !inv.is_null() {
            let mut m_tmp1 = alloc2(g, io, 3, 1)?;
            matrix_multiply(
                g,
                io.out,
                io.err,
                Some(&m_ut),
                Some(&v_z),
                Some(&mut m_tmp1),
            )?;
            matrix_multiply(
                g,
                io.out,
                io.err,
                Some(&m_inverse),
                Some(&m_tmp1),
                Some(&mut v_c),
            )?;
            let (c1, c2, c3) = (v_c.relt(1, 1), v_c.relt(2, 1), v_c.relt(3, 1));
            m_q.set_relt(1, 1, mul(2.0, c1));
            m_q.set_relt(1, 2, mul(2.0, c2));
            m_q.set_relt(2, 1, mul(2.0, c2));
            m_q.set_relt(2, 2, mul(2.0, c3));
            if cond_no >= ILL_CONDITIONED {
                set_k(mris, vno, kmax, kmin);
                continue;
            }
            let r = matrix_eigen_system(g, io.out, io.err, &m_q, &mut evalues, Some(&mut m_eigen))?;
            if r.is_null() {
                matrix_svd_eigen_values(g, io.out, io.err, &m_q, &mut evalues)?;
                set_k(mris, vno, evalues[0], evalues[1]);
                continue;
            }
        }
        set_k(mris, vno, evalues[0], evalues[1]);
        let (a11, a12) = (m_eigen.relt(1, 1), m_eigen.relt(1, 2));
        let (a21, a22) = (m_eigen.relt(2, 1), m_eigen.relt(2, 2));
        let v = mris.vertex_mut(vno);
        v.e1x = add(mul(e1[0], a11), mul(e2[0], a21));
        v.e1y = add(mul(e1[1], a11), mul(e2[1], a21));
        v.e1z = add(mul(e1[2], a11), mul(e2[2], a21));
        v.e2x = add(mul(e1[0], a12), mul(e2[0], a22));
        v.e2y = add(mul(e1[1], a12), mul(e2[1], a22));
        v.e2z = add(mul(e1[2], a12), mul(e2[2], a22));
    }
    Ok(())
}

/// `mrisCheckDefectFaces(mris, dp)`: -1 when some patch vertex shares with one of its 1-hop
/// neighbours a number of faces other than 2 (its faces that the neighbour's list holds), else 1.
pub fn check_defect_faces(mris: &Mris, tp: &Tp) -> i32 {
    let nv = usize::try_from(tp.nvertices).unwrap_or(0);
    for &vno1 in &tp.vertices[..nv] {
        let vno1 = vno1 as usize;
        let vnum = usize::try_from(mris.topology(vno1).vnum).unwrap_or(0);
        let f = faces_of(mris, vno1);
        for &vno2 in &nbrs(mris, vno1, vnum) {
            let shared = f
                .iter()
                .filter(|&&fno| vertex_in_face(mris, vno2 as usize, fno) != 0)
                .count();
            if shared != 2 {
                return -1;
            }
        }
    }
    1
}

/// `mrisComputeDefectLogLikelihood(context, mris, mri, dp, ...)`: the terms cleared; at the first
/// call the weights copied from the parameters; the volume term's weight 0 for this call when the
/// defect volume is 5 voxels or fewer in some direction. The weighted sum of the image term (the
/// vertex then the face terms), the volume term ([`defect_mri_log_unlikelihood`]), the curvature
/// term (after the patch's second fundamental form) and the normal term, each only with its weight
/// above `FLT_EPSILON`; less 10,000,000 when the patch's faces do not close
/// ([`check_defect_faces`]).
#[allow(clippy::too_many_arguments)]
pub fn defect_log_likelihood(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    st: &mut LikelihoodStatics,
    ctx: &mut DefectContext,
    mris: &mut Mris,
    inp: &Inputs,
    dp: &mut DefectPatch,
    defect: &Defect,
    vertex_trans: &[i32],
    vols: Option<&mut PatchVolumes>,
    parms: &TopologyParms,
    n_threads: usize,
) -> Result<f64, Fatal> {
    let tp = &mut dp.tp;
    tp.face_ll = 0.0;
    tp.vertex_ll = 0.0;
    tp.curv_ll = 0.0;
    tp.qcurv_ll = 0.0;
    tp.unmri_ll = 0.0;
    if st.first_time {
        st.l_mri = parms.l_mri;
        st.l_unmri = parms.l_unmri;
        st.l_curv = parms.l_curv;
        st.l_qcurv = parms.l_qcurv;
        st.first_time = false;
    }
    if !fzero64(st.l_unmri)
        && let Some(v) = vols.as_deref()
        && (v.defect.width <= 5 || v.defect.height <= 5 || v.defect.depth <= 5)
    {
        st.l_unmri = 0.0;
    }
    let mut ll = 0.0f64;
    if !fzero64(st.l_mri) {
        let mut mll = f64::from(vertex_mri_log_likelihood(
            g,
            sg,
            io,
            mris,
            inp.mri,
            tp,
            inp.mri_gray_white,
        )?);
        mll = add64(
            mll,
            f64::from(face_mri_log_likelihood(
                g,
                sg,
                io,
                mris,
                inp.mri,
                tp,
                inp.mri_gray_white,
            )?),
        );
        ll = add64(ll, mul64(st.l_mri, mll));
    }
    if !fzero64(st.l_unmri) {
        let vols = vols.expect("the defect volumes (the volume term's weight is set)");
        let u = defect_mri_log_unlikelihood(
            g,
            io,
            &mut st.unlikelihood,
            ctx,
            mris,
            tp,
            defect,
            vertex_trans,
            vols,
            parms.verbose,
            n_threads,
        )?;
        ll = add64(ll, mul64(st.l_unmri, u));
    }
    if !fzero64(st.l_qcurv) {
        defect_second_fundamental_form(g, io, mris, tp)?;
        let c = curvature_log_likelihood(g, io, mris, tp, inp.h_k1, inp.h_k2, inp.mri_k1_k2)?;
        ll = add64(ll, mul64(st.l_qcurv, c));
    }
    if !fzero64(st.l_curv) {
        let c = normal_dot_log_likelihood(g, mris, tp, inp.h_dot);
        ll = add64(ll, mul64(st.l_curv, c));
    }
    st.l_unmri = parms.l_unmri;
    if check_defect_faces(mris, tp) < 0 {
        ll = sub64(ll, 10000000.0);
    }
    Ok(ll)
}

/// `updateVertexStatistics(mris, mris_corrected, dvs, rp, dp, vertex_trans, fitness)`: the ends of
/// the edges the patch uses marked final, the border's marks cleared; each kept defect vertex
/// marked final has its mean `curvbak` over the patches that used it updated (`float`, the fitness
/// and the total taken as 1, as FreeSurfer does) and its use counted; every kept defect vertex's
/// mark cleared.
pub fn update_vertex_statistics(
    mris: &mut Mris,
    defect: &Defect,
    vertex_trans: &[i32],
    rp: &mut RandomPatch,
    etable: &EdgeTable,
) {
    use crate::retess::USED_IN_BOTH_TESSELLATION;
    use crate::tessellate::USED_IN_NEW_TESSELLATION;
    let fitness = 1.0f32;
    for e in &etable.edges {
        if e.used == USED_IN_NEW_TESSELLATION || e.used == USED_IN_BOTH_TESSELLATION {
            mris.vertex_mut(e.vno1 as usize).marked = FINAL_VERTEX;
            mris.vertex_mut(e.vno2 as usize).marked = FINAL_VERTEX;
        }
    }
    for &b in &defect.border {
        mris.vertex_mut(vertex_trans[b as usize] as usize).marked = 0;
    }
    let total = 1.0f32;
    for (i, &dv) in defect.vertices.iter().enumerate() {
        if defect.status[i] == DISCARD_VERTEX {
            continue;
        }
        let v = mris.vertex_mut(vertex_trans[dv as usize] as usize);
        if v.marked == FINAL_VERTEX {
            let nused = rp.nused[i] as f32;
            let new_fitness = add(
                div(mul(v.curvbak, fitness), total),
                mul(nused, rp.vertex_fitness[i]),
            );
            rp.vertex_fitness[i] = div(new_fitness, add(nused, 1.0));
            rp.nused[i] += 1;
        }
        v.marked = 0;
    }
}

/// Where [`defect_patch_fitness`] tells its caller of the patch: after the faces are oriented (with
/// the patch's Euler number) and before the state is put back.
pub enum Stage {
    Oriented(i32),
    Scored,
}

/// A caller's look at the patch while [`defect_patch_fitness`] works (the probes' records).
pub type Watch<'a> = &'a mut dyn FnMut(Stage, &Mris, &DefectPatch, &RandomPatch);

/// `mrisDefectPatchFitness(context, mris, mris_corrected, mri, dp, vertex_trans, dvs, rp, ...)`:
/// the patch retessellated ([`retessellate_defect`]), its faces found, its Euler number, its faces
/// oriented; each kept defect vertex's original position kept in `f`; the patch smoothed and
/// matched ([`defect_match`]); the displacements in `curvbak`; the patch's face normals; the
/// fitness ([`defect_log_likelihood`]) in `dp.fitness`; the vertex statistics updated; the
/// surface's state put back and the edges' uses reset.
#[allow(clippy::too_many_arguments)]
pub fn defect_patch_fitness(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    ist: &mut IntersectStatics,
    st: &mut LikelihoodStatics,
    ctx: &mut DefectContext,
    mris_corrected: &mut Mris,
    inp: &Inputs,
    defect: &Defect,
    vertex_trans: &[i32],
    dp: &mut DefectPatch,
    setup: &mut Setup,
    parms: &TopologyParms,
    n_threads: usize,
    mut watch: Option<Watch>,
) -> Result<f64, Fatal> {
    retessellate_defect(
        g,
        sg,
        io,
        ist,
        mris_corrected,
        defect,
        vertex_trans,
        dp,
        &mut setup.etable,
        &setup.dvs,
    )?;
    detect_defect_faces(g, sg, io, mris_corrected, defect, dp)?;
    let euler = compute_patch_euler_number(dp);
    orient_defect_faces(mris_corrected, dp);
    if let Some(w) = watch.as_deref_mut() {
        w(Stage::Oriented(euler), mris_corrected, dp, &setup.rp);
    }
    for (i, &dv) in defect.vertices.iter().enumerate() {
        if defect.status[i] == DISCARD_VERTEX {
            continue;
        }
        let v = mris_corrected.vertex_mut(vertex_trans[dv as usize] as usize);
        (v.fx, v.fy, v.fz) = (v.origx, v.origy, v.origz);
    }
    defect_match(
        g,
        sg,
        io,
        inp.mri,
        mris_corrected,
        &dp.tp,
        defect,
        parms.smooth,
        parms.r#match,
    )?;
    compute_displacement(mris_corrected, defect, vertex_trans);
    compute_defect_face_normals(mris_corrected, &dp.tp, None);
    // the face count before the patch (the volume term's cache of the faces no patch moves)
    ctx.base_faces = setup.dvs.nfaces;
    dp.fitness = defect_log_likelihood(
        g,
        sg,
        io,
        st,
        ctx,
        mris_corrected,
        inp,
        dp,
        defect,
        vertex_trans,
        setup.vols.as_mut(),
        parms,
        n_threads,
    )?;
    update_vertex_statistics(
        mris_corrected,
        defect,
        vertex_trans,
        &mut setup.rp,
        &setup.etable,
    );
    if let Some(w) = watch {
        w(Stage::Scored, mris_corrected, dp, &setup.rp);
    }
    restore_after_patch(g, sg, io, mris_corrected, &setup.dvs, &mut setup.etable)?;
    dp.tp.vertices.clear();
    dp.tp.faces.clear();
    dp.tp.edges.clear();
    Ok(dp.fitness)
}

/// `destructComputeDefectContext`'s normals: every face normal still deferred computed when the
/// defect's search deferred them.
pub fn end_defect_context(mris: &mut Mris, ctx: &mut DefectContext) {
    if ctx.deferred_norms {
        larmorx_freesurfer_surf::facenorm::undefer_set_face_norms(mris);
        ctx.deferred_norms = false;
    }
}
