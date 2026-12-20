// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The topology fixer's intensity and curvature statistics (`utils/mrisurf_defect.cpp`):
//! `mrisComputeJointGrayWhiteBorderDistributions` (3471-3537), `mrisComputeSurfaceStatistics`
//! (15370-15426), the face and vertex MRI log-likelihoods (1276-1419), the normal-dot and
//! curvature log-likelihoods (1502-1623) and `mrisComputeGrayWhiteBorderDistributions`
//! (15211-15368).
//!
//! The C library's `log` of a `double` and the C++ `float` overload (`logf`) of a `float`: the
//! correctly rounded functions by default, glibc's in `reproduce` (`docs/findings/freesurfer-libm.md`
//! measured that the correctly rounded ones give `mris_fix_topology`'s recorded results).

use std::io::Write;
use std::path::Path;

use larmorx_core::defects::FS_1528;
use larmorx_core::math;
use larmorx_freesurfer_core::diag::{DIAG_VERBOSE, DIAG_WRITE};
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::histo::{
    Histogram, histo_clear_in_place, histo_copy, histo_plot, histo_smooth,
};
use larmorx_freesurfer_core::log::{self, ERROR_UNSUPPORTED, Fatal};
use larmorx_freesurfer_core::sse::{add, add64, div, div64, mul64, sub, sub64};
use larmorx_freesurfer_core::utils::nint;
use larmorx_freesurfer_mri::mri::{Mri, SAMPLE_NEAREST};
use larmorx_freesurfer_mri::voxel::{mri_get_vox_val, mri_set_vox_val};
use larmorx_freesurfer_surf::aaa::SurfGlobals;
use larmorx_freesurfer_surf::coords::Io;
use larmorx_freesurfer_surf::facenorm::get_face_norm;
use larmorx_freesurfer_surf::mris::Mris;
use larmorx_freesurfer_surf::views::{CANONICAL_VERTICES, ORIGINAL_VERTICES, TMP_VERTICES};
use larmorx_freesurfer_surf::{mp, positions, props6, props9, valmarks};
use larmorx_freesurfer_volume::sample::{sample_volume, sample_volume_type};

use crate::segment::{mark_defect, neighbours};
use crate::types::{Defect, Tp};

fn nverts(mris: &Mris) -> usize {
    usize::try_from(mris.nvertices).unwrap_or(0)
}

/// The C library's `log(x)` of a `double`.
pub fn log_d(g: &Globals, x: f64) -> f64 {
    if g.notices.reproduce() {
        math::log_glibc(x)
    } else {
        math::log(x)
    }
}

/// C++'s `log(x)` of a `float` (`logf`).
pub fn log_f(g: &Globals, x: f32) -> f32 {
    if g.notices.reproduce() {
        math::logf_glibc(x)
    } else {
        math::logf(x)
    }
}

/// x86-64's `cvttss2si`: a `float` to `int` toward zero; NaN and values outside the range give
/// `INT_MIN` (every use here is clamped to its table after).
pub(crate) fn cvtt(x: f32) -> i32 {
    if x.is_nan() || !(-2_147_483_648.0..2_147_483_648.0).contains(&x) {
        i32::MIN
    } else {
        x as i32
    }
}

/// x86-64's `cvttsd2si` (as [`cvtt`], for a `double`).
pub(crate) fn cvtt64(x: f64) -> i32 {
    if x.is_nan() || !(-2_147_483_648.0..2_147_483_648.0).contains(&x) {
        i32::MIN
    } else {
        x as i32
    }
}

/// `MRIFvox(mri, x, y, 0)` of a `float` volume.
fn fvox(g: &mut Globals, err: &mut dyn Write, mri: &Mri, x: i32, y: i32) -> Result<f32, Fatal> {
    mri_get_vox_val(g, err, mri, x, y, 0, 0, 0)
}

/// `mriSurfaceRASToVoxel(x, y, z)` (the voxel, 0s when the conversion gave none).
fn to_voxel(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    x: f64,
    y: f64,
    z: f64,
) -> Result<(f64, f64, f64), Fatal> {
    let (_, vox) = props9::mri_surface_ras_to_voxel(g, sg, io, x, y, z)?;
    Ok(vox.unwrap_or((0.0, 0.0, 0.0)))
}

/// `mrisComputeJointGrayWhiteBorderDistributions(mris, mri, mri_gray_white, mri_wm)`: metric
/// properties computed; for each vertex neither marked nor ripped, the volume sampled (nearest
/// voxel) half a millimetre outside and inside along its normal (values FreeSurfer does not use),
/// then the voxel (`nint(val2)`, `nint(val2bak)`) of the 256 x 256 joint histogram counted (a
/// `val2` whose `nint` is negative or past the width, a negative `val2bak` (FreeSurfer tests
/// `nint(val2bak < 0)`) or a `val2bak` whose `nint` is past the height ends the program: `gray/white
/// vals out of [0 255] range (<nint(val2)>, <nint(val)>)`, `ERROR_UNSUPPORTED`); then every bin
/// below `FLT_EPSILON` set to 0.1 and all divided by their `float` sum (columns outer, rows inner).
/// With `DIAG_WRITE` and verbose the histogram is written to `gw.mgh`.
pub fn compute_joint_gray_white_border_distributions(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    dir: Option<&Path>,
    mris: &mut Mris,
    mri: &Mri,
    mri_gray_white: &mut Mri,
) -> Result<(), Fatal> {
    mp::compute_metric_properties(g, sg, io, mris)?;
    let (w, h) = (mri_gray_white.width, mri_gray_white.height);
    for vno in 0..nverts(mris) {
        let v = mris.vertex(vno);
        if v.marked != 0 || v.ripflag != 0 {
            continue;
        }
        let (nx, ny, nz) = (f64::from(v.nx), f64::from(v.ny), f64::from(v.nz));
        let (xw, yw, zw) = (f64::from(v.x), f64::from(v.y), f64::from(v.z));
        let (val2, val2bak, val) = (v.val2, v.val2bak, v.val);
        let (xv, yv, zv) = to_voxel(g, sg, io, xw + 0.5 * nx, yw + 0.5 * ny, zw + 0.5 * nz)?;
        let mut gray_val = 0.0;
        sample_volume_type(g, io.err, mri, xv, yv, zv, &mut gray_val, SAMPLE_NEAREST)?;
        let (xv, yv, zv) = to_voxel(g, sg, io, xw - 0.5 * nx, yw - 0.5 * ny, zw - 0.5 * nz)?;
        let mut white_val = 0.0;
        sample_volume_type(g, io.err, mri, xv, yv, zv, &mut white_val, SAMPLE_NEAREST)?;
        let x = nint(g, f64::from(val2));
        let y = nint(g, f64::from(val2bak));
        if x < 0 || val2bak < 0.0 || x >= w || y >= h {
            let m = format!(
                "gray/white vals out of [0 255] range ({x}, {})\n",
                nint(g, f64::from(val))
            );
            log::error_exit(g, io.err, ERROR_UNSUPPORTED, &m)?;
        }
        let c = fvox(g, io.err, mri_gray_white, x, y)?;
        mri_set_vox_val(g, io.err, mri_gray_white, x, y, 0, 0, add(c, 1.0), 0)?;
    }
    for x in 0..256 {
        for y in 0..256 {
            let c = fvox(g, io.err, mri_gray_white, x, y)?;
            if c.abs() < f32::EPSILON {
                mri_set_vox_val(g, io.err, mri_gray_white, x, y, 0, 0, 0.1, 0)?;
            }
        }
    }
    let mut norm = 0.0f32;
    for x in 0..256 {
        for y in 0..256 {
            norm = add(norm, fvox(g, io.err, mri_gray_white, x, y)?);
        }
    }
    for x in 0..256 {
        for y in 0..256 {
            let c = fvox(g, io.err, mri_gray_white, x, y)?;
            mri_set_vox_val(g, io.err, mri_gray_white, x, y, 0, 0, div(c, norm), 0)?;
        }
    }
    if g.gdiag & DIAG_WRITE != 0 && g.gdiag & DIAG_VERBOSE != 0 {
        larmorx_freesurfer_io::mriio::mri_write(
            g,
            io.out,
            io.err,
            io.env,
            dir,
            mri_gray_white,
            "gw.mgh",
            None,
            0,
        )?;
    }
    Ok(())
}

/// `mrisComputeSurfaceStatistics(mris, mri, h_k1, h_k2, mri_k1_k2, mri_gray_white, h_dot)`:
/// `Computing Initial Surface Statistics`; on the original positions (metric properties and the
/// second fundamental form computed) a patch of every unmarked vertex and every face without a
/// marked vertex; its curvature, normal-dot, face and vertex log-likelihoods; the canonical
/// positions current; the four terms and their total (in `float`) printed (`%2.4f`, the face,
/// vertex and quadratic-curvature terms also halved); the temporary positions back and their
/// metric properties.
#[allow(clippy::too_many_arguments)]
pub fn compute_surface_statistics(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    dir: Option<&Path>,
    mris: &mut Mris,
    mri: &Mri,
    h_k1: &Histogram,
    h_k2: &Histogram,
    mri_k1_k2: &Mri,
    mri_gray_white: &Mri,
    h_dot: &Histogram,
) -> Result<Tp, Fatal> {
    let mut tp = Tp::default();
    let _ = writeln!(io.err, "Computing Initial Surface Statistics");
    positions::save_vertex_positions(g, io, mris, TMP_VERTICES)?;
    positions::restore_vertex_positions(g, io, mris, ORIGINAL_VERTICES)?;
    mp::compute_metric_properties(g, sg, io, mris)?;
    props6::compute_second_fundamental_form(g, sg, io, dir, mris)?;
    tp.vertices = (0..nverts(mris))
        .filter(|&n| mris.vertex(n).marked == 0)
        .map(|n| n as i32)
        .collect();
    tp.nvertices = tp.vertices.len() as i32;
    let nf = usize::try_from(mris.nfaces).unwrap_or(0);
    tp.faces = (0..nf)
        .filter(|&n| !valmarks::triangle_marked(mris, n))
        .map(|n| n as i32)
        .collect();
    tp.nfaces = tp.faces.len() as i32;
    curvature_log_likelihood(g, io, mris, &mut tp, h_k1, h_k2, mri_k1_k2)?;
    normal_dot_log_likelihood(g, mris, &mut tp, h_dot);
    face_mri_log_likelihood(g, sg, io, mris, mri, &mut tp, mri_gray_white)?;
    vertex_mri_log_likelihood(g, sg, io, mris, mri, &mut tp, mri_gray_white)?;
    positions::restore_vertex_positions(g, io, mris, CANONICAL_VERTICES)?;
    let total_ll = add(add(add(tp.face_ll, tp.vertex_ll), tp.curv_ll), tp.qcurv_ll);
    let f4 = |x: f64| larmorx_freesurfer_core::cstd::fmt_f(x, 2, 4);
    let (fl, vl, cl, ql) = (
        f64::from(tp.face_ll),
        f64::from(tp.vertex_ll),
        f64::from(tp.curv_ll),
        f64::from(tp.qcurv_ll),
    );
    let e = &mut *io.err;
    let _ = writeln!(
        e,
        "      -face       loglikelihood: {}  ({})",
        f4(fl),
        f4(fl / 2.0)
    );
    let _ = writeln!(
        e,
        "      -vertex     loglikelihood: {}  ({})",
        f4(vl),
        f4(vl / 2.0)
    );
    let _ = writeln!(
        e,
        "      -normal dot loglikelihood: {}  ({})",
        f4(cl),
        f4(cl)
    );
    let _ = writeln!(
        e,
        "      -quad curv  loglikelihood: {}  ({})",
        f4(ql),
        f4(ql / 2.0)
    );
    let _ = writeln!(e, "      Total Loglikelihood : {}", f4(f64::from(total_ll)));
    positions::restore_vertex_positions(g, io, mris, TMP_VERTICES)?;
    mp::compute_metric_properties(g, sg, io, mris)?;
    Ok(tp)
}

/// `mrisDefectFaceMRILogLikelihood(mris, mri, tp, ...)`: for each face of the patch, its centroid
/// over the original positions (in `float`) moved half a millimetre in and out along its normal
/// (the face-normal cache), the volume sampled at both, the joint gray/white histogram sampled at
/// (white, gray) and its log summed (also weighted by the face's area); `face_ll` the sum over the
/// count (in `float`), `fll` the area-weighted mean; both 0 without faces.
pub fn face_mri_log_likelihood(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    mris: &mut Mris,
    mri: &Mri,
    tp: &mut Tp,
    mri_gray_white: &Mri,
) -> Result<f32, Fatal> {
    let (mut t_area, mut tf_area, mut fll) = (0.0f64, 0.0f64, 0.0f64);
    for n in 0..usize::try_from(tp.nfaces).unwrap_or(0) {
        let fno = tp.faces[n] as usize;
        let norm = get_face_norm(mris, fno);
        let face = mris.face(fno);
        let farea = face.area;
        let [a, b, c] = face.v;
        let (v0, v1, v2) = (
            mris.vertex(a as usize),
            mris.vertex(b as usize),
            mris.vertex(c as usize),
        );
        let x = f64::from(div(add(add(v0.origx, v1.origx), v2.origx), 3.0));
        let y = f64::from(div(add(add(v0.origy, v1.origy), v2.origy), 3.0));
        let z = f64::from(div(add(add(v0.origz, v1.origz), v2.origz), 3.0));
        let (nx, ny, nz) = (f64::from(norm.nx), f64::from(norm.ny), f64::from(norm.nz));
        let val = gray_white_sample(g, sg, io, mri, mri_gray_white, (x, y, z), (nx, ny, nz))?;
        let l = log_d(g, val);
        fll = add64(fll, l);
        t_area = add64(t_area, f64::from(farea));
        tf_area = add64(tf_area, mul64(l, f64::from(farea)));
    }
    if tp.nfaces != 0 {
        tp.face_ll = div(fll as f32, tp.nfaces as f32);
        tp.fll = div64(tf_area, t_area) as f32;
    } else {
        tp.fll = 0.0;
        tp.face_ll = 0.0;
    }
    Ok(tp.face_ll)
}

/// The white value at `p - n / 2` and the gray value at `p + n / 2` (`mriSurfaceRASToVoxel`,
/// `MRIsampleVolume`), then the joint histogram sampled at (white, gray, 0).
fn gray_white_sample(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    mri: &Mri,
    mri_gray_white: &Mri,
    (x, y, z): (f64, f64, f64),
    (nx, ny, nz): (f64, f64, f64),
) -> Result<f64, Fatal> {
    let (xv, yv, zv) = to_voxel(g, sg, io, x - 0.5 * nx, y - 0.5 * ny, z - 0.5 * nz)?;
    let mut white_val = 0.0;
    sample_volume(g, io.err, mri, xv, yv, zv, &mut white_val);
    let (xv, yv, zv) = to_voxel(g, sg, io, x + 0.5 * nx, y + 0.5 * ny, z + 0.5 * nz)?;
    let mut gray_val = 0.0;
    sample_volume(g, io.err, mri, xv, yv, zv, &mut gray_val);
    let mut val = 0.0;
    sample_volume(
        g,
        io.err,
        mri_gray_white,
        white_val,
        gray_val,
        0.0,
        &mut val,
    );
    Ok(val)
}

/// `mrisDefectVertexMRILogLikelihood(mris, mri, tp, ...)`: as
/// [`face_mri_log_likelihood`] for each vertex of the patch (its original position and its
/// normal): `vertex_ll` the mean log (in `double`, stored as `float`), `vll` the area-weighted
/// mean; both 0 without vertices.
pub fn vertex_mri_log_likelihood(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    mris: &Mris,
    mri: &Mri,
    tp: &mut Tp,
    mri_gray_white: &Mri,
) -> Result<f32, Fatal> {
    let (mut total_ll, mut t_area, mut tv_area) = (0.0f64, 0.0f64, 0.0f64);
    for n in 0..usize::try_from(tp.nvertices).unwrap_or(0) {
        let v = mris.vertex(tp.vertices[n] as usize);
        let p = (f64::from(v.origx), f64::from(v.origy), f64::from(v.origz));
        let nrm = (f64::from(v.nx), f64::from(v.ny), f64::from(v.nz));
        let area = f64::from(v.area);
        let val = gray_white_sample(g, sg, io, mri, mri_gray_white, p, nrm)?;
        let v_ll = log_d(g, val);
        total_ll = add64(total_ll, v_ll);
        tv_area = add64(tv_area, mul64(v_ll, area));
        t_area = add64(t_area, area);
    }
    if tp.nvertices != 0 {
        tp.vertex_ll = div64(total_ll, f64::from(tp.nvertices)) as f32;
        tp.vll = div64(tv_area, t_area) as f32;
    } else {
        tp.vll = 0.0;
        tp.vertex_ll = 0.0;
    }
    Ok(tp.vertex_ll)
}

/// `mrisComputeDefectNormalDotLogLikelihood(mris, tp, h_dot)`: for each vertex of the patch, each
/// 1-hop neighbour's original offset projected on the vertex's normal (in `double`), binned
/// (`nint((dot - bins[0]) / bin_size)`, clamped to the histogram) and the `float` log of its count
/// summed; `curv_ll` the mean over the vertices of each vertex's mean, `cll` the area-weighted
/// mean (0 without vertices).
pub fn normal_dot_log_likelihood(
    g: &mut Globals,
    mris: &Mris,
    tp: &mut Tp,
    h_dot: &Histogram,
) -> f64 {
    let (mut total_ll, mut t_area, mut tc_area) = (0.0f64, 0.0f64, 0.0f64);
    let (b0, bs) = (f64::from(h_dot.bins[0]), f64::from(h_dot.bin_size));
    for i in 0..usize::try_from(tp.nvertices).unwrap_or(0) {
        let vno = tp.vertices[i] as usize;
        let v = mris.vertex(vno);
        let (x, y, z) = (f64::from(v.origx), f64::from(v.origy), f64::from(v.origz));
        let (nx, ny, nz) = (f64::from(v.nx), f64::from(v.ny), f64::from(v.nz));
        let mut v_ll = 0.0f64;
        let nb = neighbours(mris, vno);
        for &m in nb {
            let vn = mris.vertex(m as usize);
            let dx = sub64(f64::from(vn.origx), x);
            let dy = sub64(f64::from(vn.origy), y);
            let dz = sub64(f64::from(vn.origz), z);
            let dot = add64(add64(mul64(dx, nx), mul64(dy, ny)), mul64(dz, nz));
            let mut bin = nint(g, div64(sub64(dot, b0), bs));
            if bin < 0 {
                bin = 0;
            } else if bin >= h_dot.nbins {
                bin = h_dot.nbins - 1;
            }
            v_ll = add64(v_ll, f64::from(log_f(g, h_dot.counts[bin as usize])));
        }
        let vnum = f64::from(i32::from(mris.topology(vno).vnum));
        let area = f64::from(v.area);
        total_ll = add64(total_ll, div64(v_ll, vnum));
        t_area = add64(t_area, area);
        tc_area = add64(tc_area, div64(mul64(area, v_ll), vnum));
    }
    if tp.nvertices != 0 {
        tp.cll = div64(tc_area, t_area) as f32;
        tp.curv_ll = div64(total_ll, f64::from(tp.nvertices)) as f32;
    } else {
        tp.cll = 0.0;
        tp.curv_ll = 0.0;
    }
    f64::from(tp.curv_ll)
}

/// `mrisComputeDefectCurvatureLogLikelihood(mris, tp, h_k1, h_k2, mri_k1_k2)`: for each vertex of
/// the patch, its principal curvatures binned (in `float`: `nint((k - bins[0]) / bin_size)`,
/// clamped) in the two histograms and in the joint image (`(int)((k - start) / size)`, clamped);
/// `qcurv_ll` the mean of the `float` logs of the joint image's values (the histograms' sums,
/// `qcll` from them, are computed and replaced, as FreeSurfer does).
pub fn curvature_log_likelihood(
    g: &mut Globals,
    io: &mut Io,
    mris: &Mris,
    tp: &mut Tp,
    h_k1: &Histogram,
    h_k2: &Histogram,
    mri_k1_k2: &Mri,
) -> Result<f64, Fatal> {
    let (mut total_ll, mut new_total, mut t_area, mut tc_area) = (0.0f64, 0.0f64, 0.0f64, 0.0f64);
    let clamp_bin = |bin: i32, n: i32| {
        if bin < 0 {
            0
        } else if bin >= n {
            n - 1
        } else {
            bin
        }
    };
    let (w, h) = (mri_k1_k2.width as i32, mri_k1_k2.height as i32);
    let (xs, ys) = (mri_k1_k2.xstart, mri_k1_k2.ystart);
    let (xz, yz) = (mri_k1_k2.vg.xsize, mri_k1_k2.vg.ysize);
    for i in 0..usize::try_from(tp.nvertices).unwrap_or(0) {
        let v = mris.vertex(tp.vertices[i] as usize);
        let (k1, k2, area) = (v.k1, v.k2, f64::from(v.area));
        let bin = nint(g, f64::from(div(sub(k1, h_k1.bins[0]), h_k1.bin_size)));
        let bin = clamp_bin(bin, h_k1.nbins);
        let mut v_ll = f64::from(log_f(g, h_k1.counts[bin as usize]));
        total_ll = add64(total_ll, v_ll);
        let bin = nint(g, f64::from(div(sub(k2, h_k2.bins[0]), h_k2.bin_size)));
        let bin = clamp_bin(bin, h_k2.nbins);
        v_ll = add64(v_ll, f64::from(log_f(g, h_k2.counts[bin as usize])));
        total_ll = add64(total_ll, v_ll);
        let bink1 = (w - 1).min(0.max(cvtt(div(sub(k1, xs), xz))));
        let bink2 = (h - 1).min(0.max(cvtt(div(sub(k2, ys), yz))));
        let c = fvox(g, io.err, mri_k1_k2, bink1, bink2)?;
        let q = f64::from(log_f(g, c));
        new_total = add64(new_total, q);
        t_area = add64(t_area, area);
        tc_area = add64(tc_area, mul64(area, q));
    }
    if tp.nvertices != 0 {
        new_total = div64(new_total, f64::from(tp.nvertices));
        tp.qcurv_ll = div64(total_ll, f64::from(tp.nvertices)) as f32;
        tp.qcll = div64(tc_area, t_area) as f32;
    } else {
        tp.qcll = 0.0;
        tp.qcurv_ll = 0.0;
    }
    tp.qcurv_ll = new_total as f32;
    Ok(f64::from(tp.qcurv_ll))
}

/// `mrisComputeGrayWhiteBorderDistributions(mris, mri, defect, h_white, h_gray, h_border, h_grad)`:
/// the four histograms cleared, the defect's vertices marked (left out); the bins of the white,
/// gray and border histograms their indices; over the neighbourhoods (`vtotal`) of the
/// neighbourhoods of the convex hull's vertices, the unmarked vertices' gradient `val2 - val2bak`
/// (in `double`) sets the gradient histogram's range (one bin added at each end:
/// `bin_size = (max - min) / (nbins - 2)`, the bins from `min - bin_size`); then each such vertex
/// once (marked as it is counted): its `val2`, `val2bak` and `val` (`nint`, clamped to 0 and
/// `nbins`) counted in the white, gray and border histograms, its gradient (`(int)((grad -
/// bins[0]) / bin_size)`, clamped) in the gradient one; the marks cleared again; each empty bin
/// 0.1, every count divided by the vertices counted (a `float`); each histogram smoothed
/// (`HISTOsmooth`, sigma 2) from a copy; the defect's marks cleared. A value whose bin is
/// `nbins` (past the histogram: FS-1528) goes to the last bin by default (`reproduce`: dropped,
/// FreeSurfer writes past its counts). With `DIAG_WRITE` and verbose the histograms are plotted.
#[allow(clippy::too_many_arguments)]
pub fn compute_gray_white_border_distributions(
    g: &mut Globals,
    dir: Option<&Path>,
    mris: &mut Mris,
    defect: &Defect,
    h_white: &mut Histogram,
    h_gray: &mut Histogram,
    h_border: &mut Histogram,
    h_grad: &mut Histogram,
) {
    histo_clear_in_place(h_gray);
    histo_clear_in_place(h_white);
    histo_clear_in_place(h_border);
    histo_clear_in_place(h_grad);
    mark_defect(mris, defect, 1);
    for bin in 0..usize::try_from(h_gray.nbins).unwrap_or(0) {
        let b = bin as f32;
        h_gray.bins[bin] = b;
        h_white.bins[bin] = b;
        h_border.bins[bin] = b;
    }
    // the vertices two neighbourhoods from each hull vertex, in FreeSurfer's loop order
    let second_ring = |mris: &Mris, vno: usize| -> Vec<i32> {
        let mut out = Vec::new();
        let vt = mris.topology(vno);
        let vtotal = usize::try_from(vt.vtotal).unwrap_or(0);
        let vl = vt.v.as_deref().unwrap_or(&[]);
        for &n in &vl[..vtotal.min(vl.len())] {
            let vnt = mris.topology(n as usize);
            let vt2 = usize::try_from(vnt.vtotal).unwrap_or(0);
            let vl2 = vnt.v.as_deref().unwrap_or(&[]);
            out.extend_from_slice(&vl2[..vt2.min(vl2.len())]);
        }
        out
    };
    let mut min_grad = 100000.0f64;
    let mut max_grad = -min_grad;
    for &vno in &defect.chull {
        for n2 in second_ring(mris, vno as usize) {
            let vn2 = mris.vertex(n2 as usize);
            if vn2.marked != 0 {
                continue;
            }
            let grad = f64::from(sub(vn2.val2, vn2.val2bak));
            if grad < min_grad {
                min_grad = grad;
            }
            if grad > max_grad {
                max_grad = grad;
            }
        }
    }
    let bin_size = div64(sub64(max_grad, min_grad), f64::from(h_grad.nbins - 2));
    h_grad.bin_size = bin_size as f32;
    let mut bin_val = sub64(min_grad, bin_size);
    for bin in 0..usize::try_from(h_grad.nbins).unwrap_or(0) {
        h_grad.bins[bin] = bin_val as f32;
        bin_val = add64(bin_val, bin_size);
    }
    let min_grad = f64::from(h_grad.bins[0]);
    let mut nvertices = 0i32;
    let count = |g: &mut Globals, h: &mut Histogram, bin: i32, what: &str| {
        let bin = h.nbins.min(0.max(bin));
        if bin >= h.nbins {
            g.notices.add(
                &FS_1528,
                format!(
                    "mris_fix_topology: a {what} value counted at bin {bin} of a {}-bin histogram (past its counts)",
                    h.nbins
                ),
            );
            if g.notices.reproduce() {
                return;
            }
            let last = (h.nbins - 1).max(0) as usize;
            h.counts[last] = add(h.counts[last], 1.0);
            return;
        }
        let b = bin as usize;
        h.counts[b] = add(h.counts[b], 1.0);
    };
    for &vno in &defect.chull {
        for n2 in second_ring(mris, vno as usize) {
            let vn2 = mris.vertex(n2 as usize);
            if vn2.marked != 0 {
                continue;
            }
            nvertices += 1;
            let (val2, val2bak, val) = (vn2.val2, vn2.val2bak, vn2.val);
            let b = nint(g, f64::from(val2));
            count(g, h_white, b, "white");
            let b = nint(g, f64::from(val2bak));
            count(g, h_gray, b, "gray");
            let b = nint(g, f64::from(val));
            count(g, h_border, b, "border");
            let grad = f64::from(sub(val2, val2bak));
            let b = cvtt64(div64(sub64(grad, min_grad), bin_size));
            count(g, h_grad, b, "gradient");
            mris.vertex_mut(n2 as usize).marked = 1;
        }
    }
    for &vno in &defect.chull {
        for n2 in second_ring(mris, vno as usize) {
            mris.vertex_mut(n2 as usize).marked = 0;
        }
    }
    let nv = nvertices as f32;
    for bin in 0..usize::try_from(h_gray.nbins).unwrap_or(0) {
        for h in [&mut *h_gray, &mut *h_white, &mut *h_border, &mut *h_grad] {
            if h.counts[bin] == 0.0 {
                h.counts[bin] = 0.1;
            }
        }
        h_grad.counts[bin] = div(h_grad.counts[bin], nv);
        h_gray.counts[bin] = div(h_gray.counts[bin], nv);
        h_white.counts[bin] = div(h_white.counts[bin], nv);
        h_border.counts[bin] = div(h_border.counts[bin], nv);
    }
    // the raw copies (their bin size set again: "to correct the bug in HISTOsmooth"), then each
    // histogram smoothed from its copy
    let mut raws = Vec::with_capacity(4);
    for h in [&*h_grad, &*h_gray, &*h_white, &*h_border] {
        let mut raw = histo_copy(g, h, None).unwrap_new();
        raw.bin_size = h.bin_size;
        raws.push(raw);
    }
    for (h, raw) in [&mut *h_grad, &mut *h_gray, &mut *h_white, &mut *h_border]
        .into_iter()
        .zip(&raws)
    {
        histo_smooth(g, raw, Some(h), 2.0);
    }
    if g.gdiag & DIAG_WRITE != 0 && g.gdiag & DIAG_VERBOSE != 0 {
        histo_plot(h_gray, dir, "g.plt");
        histo_plot(h_white, dir, "w.plt");
        histo_plot(h_border, dir, "b.plt");
        histo_plot(&raws[1], dir, "gr.plt");
        histo_plot(&raws[2], dir, "wr.plt");
        histo_plot(&raws[3], dir, "br.plt");
        histo_plot(h_grad, dir, "d.plt");
        histo_plot(&raws[0], dir, "dr.plt");
    }
    mark_defect(mris, defect, 0);
}

/// One histogram's mean and variance over its bins holding at least 1 % of its largest count
/// (each bin's value its lower edge, `bins[n] - bin_size / 2` in `double` made `float`; the sums in
/// `float`); the variance `max(0, E[x²] - mean²)`.
fn histo_mean_var(h: &Histogram) -> (f32, f32) {
    let n = usize::try_from(h.nbins).unwrap_or(0);
    let mut max = 0.0f32;
    for &c in &h.counts[..n] {
        if c > max {
            max = c;
        }
    }
    let (mut total, mut mean, mut var) = (0.0f32, 0.0f32, 0.0f32);
    for k in 0..n {
        let val = sub64(f64::from(h.bins[k]), f64::from(h.bin_size) / 2.0) as f32;
        if f64::from(h.counts[k]) < f64::from(max) / 100.0 {
            continue;
        }
        mean = add(mean, larmorx_freesurfer_core::sse::mul(val, h.counts[k]));
        var = add(
            var,
            larmorx_freesurfer_core::sse::mul(
                larmorx_freesurfer_core::sse::mul(val, val),
                h.counts[k],
            ),
        );
        total = add(total, h.counts[k]);
    }
    mean = div(mean, total);
    var = div(var, total);
    var = sub(var, larmorx_freesurfer_core::sse::mul(mean, mean));
    if var < 0.0 {
        var = 0.0;
    }
    (mean, var)
}

/// `computeDefectStatistics(mri, mris, defect, h_white, h_gray, mri_gw, h_k1, h_k2, mri_k1_k2,
/// verbose)`: the defect's mean voxel position and intensity over its vertices' original positions
/// (`float` sums); the white and gray histograms' means and variances ([`histo_mean_var`]): the
/// defect's `white_mean` and `gray_mean`, and their logs (`float`) of the histograms' counts at
/// `nint(mean)` (clamped) as `white_mean_ll`, `gray_mean_ll`; the principal-curvature histograms'
/// means as `k1_mean`, `k2_mean`. With `verbose` the location, the intensities (also from the
/// joint histogram) and the curvatures (also from the joint image) are printed on standard error.
#[allow(clippy::too_many_arguments)]
pub fn compute_defect_statistics(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    mri: &Mri,
    mris: &Mris,
    defect: &mut Defect,
    h_white: &Histogram,
    h_gray: &Histogram,
    mri_gw: &Mri,
    h_k1: &Histogram,
    h_k2: &Histogram,
    mri_k1_k2: &Mri,
    verbose: bool,
) -> Result<(), Fatal> {
    use larmorx_freesurfer_core::cstd::fmt_f;
    use larmorx_freesurfer_core::sse::mul;
    let (mut cx, mut cy, mut cz, mut ival) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
    for &vno in &defect.vertices {
        let v = mris.vertex(vno as usize);
        let (x, y, z) = (v.origx, v.origy, v.origz);
        let (xv, yv, zv) = to_voxel(g, sg, io, f64::from(x), f64::from(y), f64::from(z))?;
        cx = add(cx, xv as f32);
        cy = add(cy, yv as f32);
        cz = add(cz, zv as f32);
        let mut int_val = 0.0;
        sample_volume(g, io.err, mri, xv, yv, zv, &mut int_val);
        ival = add(ival, int_val as f32);
    }
    let nv = defect.vertices.len() as f32;
    cx = div(cx, nv);
    cy = div(cy, nv);
    cz = div(cz, nv);
    ival = div(ival, nv);
    if verbose {
        let _ = write!(
            io.err,
            "   computing statistics for defect {}: {} vertices\n   location: [ ({},{},{}) - average intensity = {} ]\n",
            defect.defect_number,
            defect.vertices.len(),
            cvtt(cx),
            cvtt(cy),
            cvtt(cz),
            fmt_f(f64::from(ival), 3, 3)
        );
    }
    let (white_val, wv) = histo_mean_var(h_white);
    let (gray_val, gv) = histo_mean_var(h_gray);
    if verbose {
        let f2 = |x: f64| fmt_f(x, 2, 2);
        let _ = writeln!(
            io.err,
            "      -gray ( {} , {} )  -white ( {} , {} )",
            f2(f64::from(gray_val)),
            f2(f64::from(larmorx_freesurfer_core::sse::sqrt(gv))),
            f2(f64::from(white_val)),
            f2(f64::from(larmorx_freesurfer_core::sse::sqrt(wv)))
        );
        let (mut mw, mut mg, mut vw, mut vg) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
        for i in 0..256 {
            for j in 0..256 {
                let c = fvox(g, io.err, mri_gw, i, j)?;
                let val = i as f32;
                mw = add(mw, mul(val, c));
                vw = add(vw, mul(mul(val, val), c));
                let val = j as f32;
                mg = add(mg, mul(val, c));
                vg = add(vg, mul(mul(val, val), c));
            }
        }
        vw = sub(vw, mul(mw, mw));
        vg = sub(vg, mul(mg, mg));
        let _ = writeln!(
            io.err,
            "      -gray ( {} , {} )  -white ( {} , {} ) ",
            f2(f64::from(mg)),
            f2(f64::from(larmorx_freesurfer_core::sse::sqrt(vg))),
            f2(f64::from(mw)),
            f2(f64::from(larmorx_freesurfer_core::sse::sqrt(vw)))
        );
    }
    let (mw, mg) = (white_val, gray_val);
    defect.white_mean = mw;
    defect.gray_mean = mg;
    let bw = 0.max((h_white.nbins - 1).min(nint(g, f64::from(mw))));
    defect.white_mean_ll = log_f(g, h_white.counts[bw as usize]);
    let bg = 0.max((h_gray.nbins - 1).min(nint(g, f64::from(mg))));
    defect.gray_mean_ll = log_f(g, h_gray.counts[bg as usize]);
    if verbose {
        let _ = writeln!(
            io.err,
            "      -intensity ({} [log = {} ]- {} [log = {} ])",
            fmt_f(f64::from(mg), 0, 6),
            fmt_f(f64::from(defect.gray_mean_ll), 0, 6),
            fmt_f(f64::from(mw), 0, 6),
            fmt_f(f64::from(defect.white_mean_ll), 0, 6)
        );
    }
    let (k1m, vk1) = histo_mean_var(h_k1);
    defect.k1_mean = k1m;
    let (k2m, vk2) = histo_mean_var(h_k2);
    defect.k2_mean = k2m;
    if verbose {
        let f3 = |x: f64| fmt_f(x, 3, 3);
        let _ = writeln!(
            io.err,
            "      -curv (k1={} ({}) , r1 = {} | k2={} ({}), r2 = {} )",
            f3(f64::from(k1m)),
            f3(f64::from(larmorx_freesurfer_core::sse::sqrt(vk1))),
            f3(-1.0 / f64::from(k1m)),
            f3(f64::from(k2m)),
            f3(f64::from(larmorx_freesurfer_core::sse::sqrt(vk2))),
            f3(-1.0 / f64::from(k2m))
        );
        let (mut k1, mut vk1, mut k2, mut vk2) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
        for i in 0..mri_k1_k2.width as i32 {
            for j in 0..mri_k1_k2.height as i32 {
                let c = fvox(g, io.err, mri_k1_k2, i, j)?;
                let val = add(mri_k1_k2.xstart, mul(i as f32, mri_k1_k2.vg.xsize));
                k1 = add(k1, mul(val, c));
                vk1 = add(vk1, mul(mul(val, val), c));
                let val = add(mri_k1_k2.ystart, mul(j as f32, mri_k1_k2.vg.ysize));
                k2 = add(k2, mul(val, c));
                vk2 = add(vk2, mul(mul(val, val), c));
            }
        }
        vk1 = sub(vk1, mul(k1, k1));
        vk2 = sub(vk2, mul(k2, k2));
        let _ = writeln!(
            io.err,
            "      -curv (k1={} ({}) , r1 = {} | k2={} ({}), r2 = {} )",
            f3(f64::from(k1)),
            f3(f64::from(larmorx_freesurfer_core::sse::sqrt(vk1))),
            f3(-1.0 / f64::from(k1)),
            f3(f64::from(k2)),
            f3(f64::from(larmorx_freesurfer_core::sse::sqrt(vk2))),
            f3(-1.0 / f64::from(k2))
        );
    }
    Ok(())
}
