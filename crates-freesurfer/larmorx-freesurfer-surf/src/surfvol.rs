// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! Volumes of a surface and values smoothed over it (track F, relay 2; `utils/mrisutils.cpp`:
//! `MRISvolumeInSurf`, 1341-1395, `MRISvolumeTH3`, 1396-1530; `utils/mrisurf_mri.cpp`:
//! `MRISsmoothMRI`, `MRISsmoothMRIFast`, 5281-5573).

use larmorx_core::cfmt;
use larmorx_core::defects::FS_1639;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::Fatal;
use larmorx_freesurfer_core::matrix_ops::matrix_determinant;
use larmorx_freesurfer_core::sse::{add, add64, div, div64, mul, mul64, sqrt, sub};
use larmorx_freesurfer_mri::mri::{MRI_FLOAT, Mri, mri_alloc};
use larmorx_freesurfer_mri::vol_geom::extract_i_to_r;
use larmorx_freesurfer_mri::voxel::{mri_get_vox_val, mri_set_vox_val};

use crate::coords::Io;
use crate::mris::Mris;

fn nverts(mris: &Mris) -> usize {
    usize::try_from(mris.nvertices).unwrap_or(0)
}

fn position(mris: &Mris, vno: i32) -> [f32; 3] {
    let v = mris.vertex(vno as usize);
    [v.x, v.y, v.z]
}

fn minus(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [sub(a[0], b[0]), sub(a[1], b[1]), sub(a[2], b[2])]
}

/// `V3_CROSS_PRODUCT(a, b, c)`, `VectorCrossProduct(a, b)`: the products in `float`.
fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        sub(mul(a[1], b[2]), mul(a[2], b[1])),
        sub(mul(a[2], b[0]), mul(a[0], b[2])),
        sub(mul(a[0], b[1]), mul(a[1], b[0])),
    ]
}

/// `V3_DOT(a, b)` in `float`.
fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    add(add(mul(a[0], b[0]), mul(a[1], b[1])), mul(a[2], b[2]))
}

/// `MRISvolumeInSurf(mris)`: the volume inside the surface: over the unripped faces, the `double`
/// sum of (centroid · unit normal, in `float`) times the face's area (half the normal's length, in
/// `float`), a third of it, its sign turned when the surface's volume geometry has a voxel-to-RAS
/// matrix with a positive determinant.
pub fn volume_in_surf(g: &mut Globals, io: &mut Io, mris: &Mris) -> Result<f64, Fatal> {
    let mut total = 0.0f64;
    for fno in 0..usize::try_from(mris.nfaces).unwrap_or(0) {
        let f = mris.face(fno);
        if f.ripflag != 0 {
            continue;
        }
        let [v0, v1, v2] = f.v.map(|v| position(mris, v));
        let n = cross(minus(v1, v0), minus(v2, v0));
        let len = sqrt(dot(n, n));
        let area = f64::from(mul(len, 0.5));
        let s = if len.abs() < f32::EPSILON {
            1.0
        } else {
            div(1.0, len)
        };
        let n = n.map(|x| mul(x, s));
        let third = |k: usize| {
            let sum = add(add(v0[k], v1[k]), v2[k]);
            div64(f64::from(sum), 3.0) as f32
        };
        let centre = [third(0), third(1), third(2)];
        total = add64(total, mul64(f64::from(dot(centre, n)), area));
    }
    total = div64(total, 3.0);
    let m = extract_i_to_r(g, io.out, io.err, &mris.vg)?;
    if matrix_determinant(g, io.err, &m) > 0.0 {
        total = mul64(total, -1.0);
    }
    Ok(total)
}

/// `MRISvolumeTH3(w, p, NULL, mask, &totvol)`: the volume between the white surface `w` and the
/// pial surface `p` at each vertex, in a volume of `nvertices` columns, and their sum: each face's
/// truncated pyramid cut into three tetrahedra (`|Aw · (Bw x Cw)|`, `|Bp · (Cp x Bw)|`, `|Cp · (Cw x
/// Bw)|` from the pial corner `Ap`, in `float`; their `double` sum over 6, kept as `float`), a third
/// of each face to each of its vertices (in `double`, kept as `float`). A vertex ripped or where
/// `mask` is below 0.5 stays 0. Prints the two totals. FS-1639: a pial surface with fewer
/// vertices, which FreeSurfer reads past its end: `Ok(None)` after a message by default;
/// `reproduce` takes the origin for them, noted.
pub fn volume_th3(
    g: &mut Globals,
    io: &mut Io,
    w: &Mris,
    p: &Mris,
    mask: Option<&Mri>,
) -> Result<Option<(Mri, f64)>, Fatal> {
    if p.nvertices < w.nvertices {
        g.notices.add(
            &FS_1639,
            format!(
                "MRISvolumeTH3: the pial surface has {} vertices, the white one {}: FreeSurfer reads past its end",
                p.nvertices, w.nvertices
            ),
        );
        if !g.notices.reproduce() {
            let _ = writeln!(
                io.err,
                "MRISvolumeTH3: the white and pial surfaces have {} and {} vertices",
                w.nvertices, p.nvertices
            );
            return Ok(None);
        }
    }
    let pial_at = |v: i32| {
        if v < p.nvertices {
            position(p, v)
        } else {
            [0.0; 3]
        }
    };
    let mut vol = mri_alloc(g, io.out, io.err, w.nvertices, 1, 1, MRI_FLOAT)?;
    let nfaces = usize::try_from(w.nfaces).unwrap_or(0);
    let mut face_volume = vec![0.0f32; nfaces];
    let mut sum = 0.0f64;
    for (fno, volume) in face_volume.iter_mut().enumerate() {
        let f = w.face(fno);
        if f.ripflag != 0 {
            continue;
        }
        let [ap, bp, cp] = f.v.map(pial_at);
        let [aw, bw, cw] = f.v.map(|v| minus(position(w, v), ap));
        let (bp, cp) = (minus(bp, ap), minus(cp, ap));
        let part = |a: [f32; 3], b: [f32; 3], c: [f32; 3]| f64::from(dot(a, cross(b, c)).abs());
        let (t1, t2, t3) = (part(aw, bw, cw), part(bp, cp, bw), part(cp, cw, bw));
        let v = div64(add64(add64(t1, t2), t3), 6.0);
        *volume = v as f32;
        sum = add64(sum, v);
    }
    let _ = writeln!(io.out, "Total face volume {}", cfmt::g(sum, 6));
    let mut total = 0.0f64;
    for vno in 0..nverts(w) {
        if w.vertex(vno).ripflag != 0 {
            continue;
        }
        if let Some(m) = mask
            && mri_get_vox_val(g, io.err, m, vno as i32, 0, 0, 0, 0)? < 0.5
        {
            continue;
        }
        let t = w.topology(vno);
        let n = usize::from(t.num);
        let mut v = 0.0f64;
        for &f in t.f.as_deref().unwrap_or(&[]).iter().take(n) {
            v = add64(v, div64(f64::from(face_volume[f as usize]), 3.0));
        }
        mri_set_vox_val(g, io.err, &mut vol, vno as i32, 0, 0, 0, v as f32, 0)?;
        total = add64(total, v);
    }
    let _ = writeln!(
        io.out,
        "Total vertex volume {} (mask={})",
        cfmt::g(total, 6),
        i32::from(mask.is_none())
    );
    Ok(Some((vol, total)))
}

/// `MRISsmoothMRI(mris, src, steps, NULL, src)` on one value per vertex (`MRISsmoothMRIFast`; the
/// slower code `USE_FAST_SURF_SMOOTHER=0` asks for gives the same): `steps` times, each value
/// replaced by the mean of its own and its first neighbours' (those ripped left out), summed in
/// `float` in the neighbours' order.
pub fn smooth_values(mris: &Mris, values: &mut Vec<f32>, steps: i32) {
    let n = nverts(mris);
    let mut start = Vec::with_capacity(n + 1);
    let mut near: Vec<u32> = Vec::with_capacity(6 * n);
    for vno in 0..n {
        start.push(near.len());
        let t = mris.topology(vno);
        let k = usize::try_from(t.vnum).unwrap_or(0);
        near.extend(
            t.v.as_deref()
                .unwrap_or(&[])
                .iter()
                .take(k)
                .filter(|&&v| mris.vertex(v as usize).ripflag == 0)
                .map(|&v| v as u32),
        );
    }
    start.push(near.len());
    let mut next = vec![0.0f32; n];
    for _ in 0..steps.max(0) {
        for vno in 0..n {
            let around = &near[start[vno]..start[vno + 1]];
            let sum = around
                .iter()
                .fold(values[vno], |s, &v| add(s, values[v as usize]));
            next[vno] = div(sum, (around.len() + 1) as f32);
        }
        std::mem::swap(values, &mut next);
    }
}
