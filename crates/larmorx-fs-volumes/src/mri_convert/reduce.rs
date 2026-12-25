// SPDX-License-Identifier: Apache-2.0
//! `--reduce`: half the voxels along every axis, or within the slice of a volume that has only one
//! (`specs/freesurfer-filter.md` §12: `MRIreduce`, `MRIreduce2D`).

use larmorx_fs_core::maths::Returned;
use larmorx_fs_core::maths::matrix::{MATRIX_REAL, Matrix};
use larmorx_fs_core::mri::{Mri, types};
use larmorx_fs_core::process::codes;
use larmorx_fs_core::sse::{add32, mul32, narrow};
use larmorx_fs_core::volume::{Dst, VolOut};
use larmorx_fs_core::{Process, Stop};

use super::no_volume;
use crate::voxels::{self, Reading};

/// The axes' numbers in the library's convolutions.
const ALONG_ROWS: i32 = 0;
const ALONG_COLUMNS: i32 = 1;

/// The reduction's weights.
fn weights() -> [f32; 5] {
    let end = 0.25 - 0.4f32 / 2.0;
    [end, 0.25, 0.4, 0.25, end]
}

/// Once; `flat`: the input had one slice.
pub(super) fn reduce(p: &mut Process, m: &mut Mri, flat: bool, threads: usize) -> Result<(), Stop> {
    let g = &m.geom;
    let (w, h, d) = (g.width, g.height, g.depth);
    if w <= 1 || h <= 1 {
        let what = if flat {
            format!("MRIreduce2D: insufficient dimension ({w}, {h})")
        } else {
            format!("MRIreduce: insufficient dimension ({w}, {h}, {d})")
        };
        p.error_exit(codes::BAD_PARM, what.as_bytes())?;
    }
    let k = weights();
    let mut smooth = given(p, m, |p, m| {
        p.mri_convolve_1d(m, Dst::New, &k, ALONG_COLUMNS, 0, 0, threads)
    })?;
    if flat {
        *m = within_slices(p, m, &smooth, threads)?;
        return Ok(());
    }
    smooth = given(p, &mut smooth, |p, m| {
        p.mri_convolve_1d(m, Dst::New, &k, ALONG_ROWS, 0, 0, threads)
    })?;
    *m = through_slices(p, m, &smooth, threads)?;
    Ok(())
}

fn given(
    p: &mut Process,
    m: &mut Mri,
    make: impl FnOnce(&mut Process, &mut Mri) -> Result<VolOut, Stop>,
) -> Result<Mri, Stop> {
    match make(p, m)? {
        VolOut::New(new) => Ok(new),
        _ => Err(no_volume(p, "--reduce")),
    }
}

/// The sum of the five places around `2 c`, `step` apart, of an axis of `n`; the nearest place where
/// the axis ends.
fn sum(from: &Reading, start: usize, step: usize, c: usize, n: usize) -> f32 {
    let mut total = 0.0;
    for (i, k) in weights().into_iter().enumerate() {
        let at = (2 * c + i).saturating_sub(2).min(n - 1);
        total = add32(total, mul32(from.at(start + at * step), k));
    }
    total
}

/// The last step of `MRIreduce`: along the slices, every other row and column.
fn through_slices(p: &mut Process, m: &Mri, from: &Mri, threads: usize) -> Result<Mri, Stop> {
    let g = &m.geom;
    let [w, h, d] = [g.width, g.height, g.depth].map(|n| n as usize);
    let half = [w / 2, h / 2, d / 2];
    let [nw, nh, nd] = half.map(|n| n as i32);
    let mut out = p.mri_alloc_sequence(nw, nh, nd, types::FLOAT, 1)?;
    let read = Reading::of(p, from, 0)?;
    voxels::change(p, &mut out, 0, threads, |k, values| {
        for (i, v) in values.iter_mut().enumerate() {
            let i = k + i;
            let (x, y, z) = (i % half[0], i / half[0] % half[1], i / half[0] / half[1]);
            *v = sum(&read, 2 * y * w + 2 * x, w * h, z, d);
        }
    })?;
    p.mri_copy_header(m, Some(&mut out))?;
    let [x, y, z] = [g.xsize, g.ysize, g.zsize].map(|s| mul32(s, 2.0));
    p.mri_set_resolution(&mut out, x, y, z)?;
    (out.xstart, out.ystart, out.zstart) = (m.xstart, m.ystart, m.zstart);
    (out.xend, out.yend, out.zend) = (m.xend, m.yend, m.zend);
    let to_ras = p.vox2ras_scanner(g, 0, false)?;
    let mut twice = Matrix::zeros(4, 4, MATRIX_REAL);
    for (k, v) in [(1, 2.0), (2, 2.0), (3, 2.0), (4, 1.0)] {
        twice.set(k, k, v);
    }
    if let Returned::New(to_ras) = p.matrix_multiply(Some(&to_ras), Some(&twice), None)? {
        p.mri_set_voxel_to_ras_xform(&mut out, Some(&to_ras))?;
    }
    Ok(out)
}

/// `MRIreduce2D`'s: along the rows of each slice, every other column; bytes.
fn within_slices(p: &mut Process, m: &mut Mri, from: &Mri, threads: usize) -> Result<Mri, Stop> {
    let g = &m.geom;
    let [w, h, d] = [g.width, g.height, g.depth].map(|n| n as usize);
    let half = [w / 2, h / 2];
    let mut out =
        p.mri_alloc_sequence(half[0] as i32, half[1] as i32, d as i32, types::UCHAR, 1)?;
    let read = Reading::of(p, from, 0)?;
    voxels::change(p, &mut out, 0, threads, |k, values| {
        for (i, v) in values.iter_mut().enumerate() {
            let i = k + i;
            let (x, y, z) = (i % half[0], i / half[0] % half[1], i / half[0] / half[1]);
            *v = sum(&read, z * w * h + 2 * x, w, y, h);
        }
    })?;
    p.mri_copy_header(m, Some(&mut out))?;
    out.thick = mul32(m.thick, 2.0);
    out.ps = mul32(m.ps, 2.0);
    out.scale = m.scale.wrapping_mul(2);
    let g = &m.geom;
    (out.geom.xsize, out.geom.ysize) = (mul32(g.xsize, 2.0), mul32(g.ysize, 2.0));
    out.geom.zsize = mul32(g.zsize, 2.0);
    let centre = p.mri_calc_cras_for_sampled_volume(m, &out)?;
    out.geom.c = centre.map(narrow);
    p.reinit_cache(&mut out.geom)?;
    Ok(out)
}
