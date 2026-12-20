// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! Farid's linear alignment of two volumes (track A's relay 76; wave 3.3, for `mri_ca_register
//! -align`'s structure-by-structure renormalization), from FreeSurfer 8.2.0's
//! `utils/mrimorph.cpp`: `MRIfaridAlignImages` (6753-6787), `ComputeStepTransform` (6789-6939)
//! and `farid_align` (6941-7049).
//!
//! The source's voxels in `[1, max(target) + 1]` are the samples. Each of at most 30 iterations
//! resamples the target through the current voxel transform over the samples' bounding box (one
//! voxel more on each side inside the volume; trilinear, 0 outside `[0, size - 1)`), stored into a
//! copy of the target (its voxel type), then solves the 13-parameter least-squares step (an affine
//! of the coordinates and a contrast scale) from the source's central differences, in `float`
//! sums of `double` products as FreeSurfer's matrices hold them, and composes it on the right of
//! the transform. A step that moves the point (128, 128, 128) by less than 0.1 voxel (squared
//! distance below 0.01, in `float`) ends the iterations with `final contrast scaling = %2.2f`.

use std::io::Write;

use larmorx_freesurfer_core::cstd::{fmt_f, format_double};
use larmorx_freesurfer_core::diag::{DIAG_SHOW, verbose_on};
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::Fatal;
use larmorx_freesurfer_core::matrix::{
    MATRIX_REAL, Matrix, matrix_alloc, matrix_copy, matrix_multiply,
};
use larmorx_freesurfer_core::matrix_ops::matrix_inverse;
use larmorx_freesurfer_core::ret::Ret;
use larmorx_freesurfer_core::sse;
use larmorx_freesurfer_mri::copy::mri_copy;
use larmorx_freesurfer_mri::mri::Mri;
use larmorx_freesurfer_mri::voxel::{mri_get_vox_val, mri_set_vox_val};
use larmorx_freesurfer_volume::arith::mri_val_range;
use larmorx_freesurfer_volume::orient::mri_get_voxel_to_voxel_xform;
use larmorx_freesurfer_volume::sample::sample_volume;
use larmorx_freesurfer_volume::voxlist::{vlst_compute_stats, vlst_create};

/// The step's parameters (`NPARMS`): nine of the affine's matrix, three of its translation, the
/// contrast scale.
const NPARMS: i32 = 13;

/// A matrix FreeSurfer's allocator gives (`MatrixAlloc` cannot fail at these sizes).
fn alloc(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    rows: i32,
    cols: i32,
) -> Result<Matrix, Fatal> {
    Ok(matrix_alloc(g, out, err, rows, cols, MATRIX_REAL)?
        .unwrap_or_else(|| Matrix::real(rows, cols)))
}

/// `MRIfaridAlignImages(mri_source, mri_target, m_L)`: `m_l` (the voxel transform from the
/// source to the target; `None`: `MRIgetVoxelToVoxelXform(source, target)`) refined by
/// [`farid_align`] and returned. `source mean =%g, std = %g` on standard output under `DIAG_SHOW`
/// with `DIAG_VERBOSE`.
pub fn mri_farid_align_images(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    source: &Mri,
    target: &Mri,
    m_l: Option<Matrix>,
) -> Result<Matrix, Fatal> {
    let m_l = match m_l {
        Some(m) => m,
        None => match mri_get_voxel_to_voxel_xform(g, out, err, source, target)? {
            Some(m) => m,
            None => Matrix::real(4, 4),
        },
    };
    let (_, _, fmax) = mri_val_range(g, err, target)?;
    // the target's own list: FreeSurfer makes it and reads only its volumes
    let _vl_target = vlst_create(
        g,
        out,
        err,
        target,
        1.0,
        sse::add(fmax, 1.0),
        None,
        0,
        false,
    )?;
    let mut tmp = match mri_copy(g, out, err, target, None)? {
        Ret::New(m) => m,
        _ => {
            let _ = writeln!(out, "Unable to allocate memory for linear alignment. Exit.");
            return Err(Fatal::Exit(0));
        }
    };
    let (_, _, fmax) = mri_val_range(g, err, target)?;
    let mut vl_source = vlst_create(
        g,
        out,
        err,
        source,
        1.0,
        sse::add(fmax, 1.0),
        None,
        0,
        false,
    )?;
    vlst_compute_stats(g, err, &mut vl_source)?;
    if g.gdiag & DIAG_SHOW != 0 && verbose_on(g) {
        let g_of = |v: f64| format_double("%g", v).unwrap_or_default();
        let _ = writeln!(
            out,
            "source mean ={}, std = {}",
            g_of(vl_source.mean),
            g_of(vl_source.std)
        );
    }
    let _ = out.flush();
    let pts: Vec<(i32, i32, i32)> = (0..vl_source.nvox.max(0) as usize)
        .map(|i| (vl_source.xi[i], vl_source.yi[i], vl_source.zi[i]))
        .collect();
    let nvox = vl_source.nvox;
    drop(vl_source);
    farid_align(g, out, err, source, target, &mut tmp, &pts, nvox, m_l)
}

/// `farid_align(vl_source, vl_target, m_L)`: at most 30 iterations of resampling the target
/// (`target`, into `moved`) through `m_l` over the samples' bounding box and composing
/// [`compute_step_transform`]'s step on its right; `m_l` as it ends.
#[allow(clippy::too_many_arguments)]
fn farid_align(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    source: &Mri,
    target: &Mri,
    moved: &mut Mri,
    pts: &[(i32, i32, i32)],
    nvox: i32,
    mut m_l: Matrix,
) -> Result<Matrix, Fatal> {
    let mut minc = alloc(g, out, err, 4, 4)?;
    let (width, height, depth) = (source.vg.width, source.vg.height, source.vg.depth);
    let (mut min_x, mut max_x, mut min_y, mut max_y, mut min_z, mut max_z) =
        (width, 0, height, 0, depth, 0);
    let (mut cx, mut cy, mut cz) = (0.0f32, 0.0f32, 0.0f32);
    for &(x, y, z) in pts {
        cx = sse::add(cx, x as f32);
        cy = sse::add(cy, y as f32);
        cz = sse::add(cz, z as f32);
        min_x = min_x.min(x);
        max_x = max_x.max(x);
        min_y = min_y.min(y);
        max_y = max_y.max(y);
        min_z = min_z.min(z);
        max_z = max_z.max(z);
    }
    // the centroid (FreeSurfer passes it to the step, which does not use it)
    let _centroid = (
        sse::div(cx, nvox as f32),
        sse::div(cy, nvox as f32),
        sse::div(cz, nvox as f32),
    );
    if min_x > 0 {
        min_x -= 1;
    }
    if max_x < width - 1 {
        max_x += 1;
    }
    if min_y > 0 {
        min_y -= 1;
    }
    if max_y < height - 1 {
        max_y += 1;
    }
    if min_z > 0 {
        min_z -= 1;
    }
    if max_z < depth - 1 {
        max_z += 1;
    }
    if g.gdiag & DIAG_SHOW != 0 && verbose_on(g) {
        let _ = writeln!(
            out,
            "X:{min_x}-{max_x}; Y:{min_y}-{max_y}; Z:{min_z}-{max_z}"
        );
    }
    let mut v1 = alloc(g, out, err, 4, 1)?;
    let mut v2 = alloc(g, out, err, 4, 1)?;
    v1.set_relt(4, 1, 1.0);
    v2.set_relt(4, 1, 1.0);
    for _iteration in 1..=30 {
        for z in min_z..=max_z {
            for y in min_y..=max_y {
                for x in min_x..=max_x {
                    v1.set_relt(1, 1, x as f32);
                    v1.set_relt(2, 1, y as f32);
                    v1.set_relt(3, 1, z as f32);
                    matrix_multiply(g, out, err, Some(&m_l), Some(&v1), Some(&mut v2))?;
                    let xd = f64::from(v2.relt(1, 1));
                    let yd = f64::from(v2.relt(2, 1));
                    let zd = f64::from(v2.relt(3, 1));
                    let mut d2 = 0.0f64;
                    if !(xd < 0.0
                        || xd >= f64::from(width - 1)
                        || yd < 0.0
                        || yd >= f64::from(height - 1)
                        || zd < 0.0
                        || zd >= f64::from(depth - 1))
                    {
                        sample_volume(g, err, target, xd, yd, zd, &mut d2);
                    }
                    mri_set_vox_val(g, err, moved, x, y, z, 0, d2 as f32, 0)?;
                }
            }
        }
        let converged = compute_step_transform(g, out, err, source, moved, pts, nvox, &mut minc)?;
        let tmp = match matrix_copy(g, out, err, Some(&m_l), None)? {
            Ret::New(m) => m,
            _ => m_l.clone(),
        };
        matrix_multiply(g, out, err, Some(&tmp), Some(&minc), Some(&mut m_l))?;
        if converged {
            break;
        }
    }
    Ok(m_l)
}

/// `ComputeStepTransform(vl_source, vl_target, cx, cy, cz, Minc)`: the least-squares step between
/// the source (`source`) and the resampled target (`moved`) at the samples into `minc`; `true`
/// (with `final contrast scaling = %2.2f` on standard output) when it moves the point (128, 128,
/// 128) by a squared distance below 0.01.
#[allow(clippy::too_many_arguments)]
fn compute_step_transform(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    source: &Mri,
    moved: &Mri,
    pts: &[(i32, i32, i32)],
    nvox: i32,
    minc: &mut Matrix,
) -> Result<bool, Fatal> {
    let mut sum_cc = alloc(g, out, err, NPARMS, NPARMS)?;
    let mut sum_ck = alloc(g, out, err, NPARMS, 1)?;
    let mut c = [0.0f64; NPARMS as usize];
    for &(x, y, z) in pts {
        let d1 = f64::from(mri_get_vox_val(g, err, source, x, y, z, 0, 0)?);
        let d2 = f64::from(mri_get_vox_val(g, err, moved, x, y, z, 0, 0)?);
        let ft = d1 - d2;
        let diff =
            |g: &mut Globals, err: &mut dyn Write, a: (i32, i32, i32), b: (i32, i32, i32)| {
                let va = mri_get_vox_val(g, err, source, a.0, a.1, a.2, 0, 0)?;
                let vb = mri_get_vox_val(g, err, source, b.0, b.1, b.2, 0, 0)?;
                Ok::<f64, Fatal>(f64::from(sse::sub(va, vb)) * 0.5)
            };
        let fx = diff(g, err, (x + 1, y, z), (x - 1, y, z))?;
        let fy = diff(g, err, (x, y + 1, z), (x, y - 1, z))?;
        let fz = diff(g, err, (x, y, z + 1), (x, y, z - 1))?;
        let (x1, y1, z1) = (
            f64::from(x as f32),
            f64::from(y as f32),
            f64::from(z as f32),
        );
        c[0] = x1 * fx;
        c[1] = y1 * fx;
        c[2] = z1 * fx;
        c[3] = x1 * fy;
        c[4] = y1 * fy;
        c[5] = z1 * fy;
        c[6] = x1 * fz;
        c[7] = y1 * fz;
        c[8] = z1 * fz;
        c[9] = fx;
        c[10] = fy;
        c[11] = fz;
        c[12] = -d1;
        let ck = ft - d1 + x1 * fx + y1 * fy + z1 * fz;
        for j in 1..=NPARMS {
            let cj = c[(j - 1) as usize];
            let e = sum_ck.relt_mut(j, 1);
            *e = (f64::from(*e) + cj * ck) as f32;
            for k in 1..=NPARMS {
                let e = sum_cc.relt_mut(j, k);
                *e = (f64::from(*e) + cj * c[(k - 1) as usize]) as f32;
            }
        }
    }
    let n = nvox as f32;
    for j in 1..=NPARMS {
        let e = sum_ck.relt_mut(j, 1);
        *e = sse::div(*e, n);
        for k in 1..=NPARMS {
            let e = sum_cc.relt_mut(j, k);
            *e = sse::div(*e, n);
        }
    }
    let inv = matrix_inverse(g, out, err, Some(&sum_cc), None)?;
    let mut mvec = [0.0f32; NPARMS as usize];
    match inv {
        Ret::New(inv) => {
            for i in 1..=NPARMS {
                for j in 1..=NPARMS {
                    let p = sse::mul(inv.relt(i, j), sum_ck.relt(j, 1));
                    mvec[(i - 1) as usize] = sse::add(mvec[(i - 1) as usize], p);
                }
            }
        }
        _ => {
            mvec[0] = 1.0;
            mvec[4] = 1.0;
            mvec[8] = 1.0;
            mvec[12] = 1.0;
        }
    }
    let rows = [
        [mvec[0], mvec[1], mvec[2], mvec[9]],
        [mvec[3], mvec[4], mvec[5], mvec[10]],
        [mvec[6], mvec[7], mvec[8], mvec[11]],
        [0.0, 0.0, 0.0, 1.0],
    ];
    for (r, row) in rows.iter().enumerate() {
        for (cc, &v) in row.iter().enumerate() {
            minc.set_relt(r as i32 + 1, cc as i32 + 1, v);
        }
    }
    // the point (128, 128, 128) through the step, in float
    let s = 128.0f32;
    let moved_axis = |a: f32, b: f32, cc: f32, t: f32| {
        sse::add(
            sse::add(sse::add(sse::mul(a, s), sse::mul(b, s)), sse::mul(cc, s)),
            t,
        )
    };
    let x1 = moved_axis(mvec[0], mvec[1], mvec[2], mvec[9]);
    let y1 = moved_axis(mvec[3], mvec[4], mvec[5], mvec[10]);
    let z1 = moved_axis(mvec[6], mvec[7], mvec[8], mvec[11]);
    let sq = |v: f32| {
        let d = sse::sub(v, s);
        sse::mul(d, d)
    };
    let d2 = f64::from(sse::add(sse::add(sq(x1), sq(y1)), sq(z1)));
    if d2 < 0.01 {
        let _ = writeln!(
            out,
            "final contrast scaling = {}",
            fmt_f(f64::from(mvec[12]), 2, 2)
        );
        return Ok(true);
    }
    Ok(false)
}
