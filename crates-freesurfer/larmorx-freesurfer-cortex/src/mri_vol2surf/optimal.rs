// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `--projopt` (`build_sample_array`): the grey matter's intensity at each vertex, by least squares:
//! the volume at ten points from 1 mm inside the surface to 0.1 mm beyond the cortex, at the vertex
//! and its neighbours of one and two (then three) links, against the parts of grey matter, white
//! matter and fluid in each voxel (three volumes, `mri_compute_volume_fractions`').
//!
//! FreeSurfer's defects, corrected by default: FS-1990 (the voxels already taken are noted in bytes:
//! from the 255th vertex on, a voxel is taken again at every point that falls in it), FS-1991 (the
//! intensities cut to whole numbers), FS-1992 (a point outside the volume read all the same).

use larmorx_core::defects::{FS_1990, FS_1991, FS_1992};
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::{self, ERROR_UNSUPPORTED, Fatal};
use larmorx_freesurfer_core::matrix::{Matrix, matrix_multiply, mul_rows4, rows4x4};
use larmorx_freesurfer_core::matrix_decomp::matrix_svd_pseudo_inverse;
use larmorx_freesurfer_core::sse::{add, div, mul};
use larmorx_freesurfer_core::utils::nint;
use larmorx_freesurfer_mri::mri::{MRI_FLOAT, MRI_INT, MRI_UCHAR, Mri, mri_alloc};
use larmorx_freesurfer_mri::voxel::{mri_get_vox_val, mri_set_vox_val};
use larmorx_freesurfer_surf::mris::Mris;
use larmorx_freesurfer_volume::frames::mri_clone_different_type;

use super::main::NAME;
use crate::program::Run;

const MAX_SAMPLES: usize = 1000;
const SAMPLES: usize = 10;
/// `3 * 2`: three parameters, twice as many samples.
const NEEDED: usize = 6;

/// `FZERO(f)`.
fn is_zero(f: f32) -> bool {
    f64::from(f).abs() < f64::from(0.000_000_1_f32)
}

/// The voxel of every sample of every vertex (`mri_voxels_c`, `_r`, `_s`: integer volumes read back
/// through a `float`).
fn voxels(g: &mut Globals, surf: &Mris, m: &[[f32; 4]; 4]) -> Vec<[i32; 3]> {
    let (din, dout) = (1.0f32, 0.1f32);
    let mut all = Vec::with_capacity(surf.nvertices as usize * SAMPLES);
    for vno in 0..surf.nvertices as usize {
        let v = surf.vertex(vno);
        let step = div(add(add(din, v.curv), dout), (SAMPLES - 1) as f32);
        let mut dist = -din;
        for _ in 0..SAMPLES {
            let t = [
                add(v.x, mul(dist, v.nx)),
                add(v.y, mul(dist, v.ny)),
                add(v.z, mul(dist, v.nz)),
                1.0,
            ];
            let p = mul_rows4(m, t);
            all.push(std::array::from_fn(|k| {
                nint(g, f64::from(p[k])) as f32 as i32
            }));
            dist = add(dist, step);
        }
    }
    all
}

/// `build_sample_array(surf, src, m, 1, 0.1, 10, wm, gm, csf)`: a value per vertex, -1 (after `GM
/// estimation at vno <n> couldn't find enough samples`) where there are too few voxels.
pub fn sample_array(
    g: &mut Globals,
    r: &mut Run,
    surf: &Mris,
    src: &Mri,
    m: &Matrix,
    [wm, gm, csf]: [&Mri; 3],
) -> Result<Mri, Fatal> {
    let mut out = mri_alloc(g, r.out, r.err, surf.nvertices, 1, 1, MRI_FLOAT)?;
    let Some(m) = rows4x4(m) else {
        return Ok(out);
    };
    let places = voxels(g, surf, &m);
    let exact = !g.notices.reproduce();
    let kind = if exact { MRI_INT } else { MRI_UCHAR };
    let mut taken = mri_clone_different_type(g, r.out, r.err, src, kind)?;
    let within = |v: [i32; 3]| {
        let e = [src.vg.width, src.vg.height, src.vg.depth];
        v.iter().zip(e).all(|(&x, n)| (0..n).contains(&x))
    };
    let mut a = vec![[0f32; 3]; MAX_SAMPLES + 1];
    let mut s = vec![0f32; MAX_SAMPLES + 1];
    let (mut again, mut cut, mut beyond) = (false, false, false);
    for vno in 0..surf.nvertices as usize {
        let t = surf.topology(vno);
        let around = t.v.as_deref().unwrap_or(&[]);
        let (mut with_gm, mut n) = (0usize, 0usize);
        let (mut found_gm, mut found_wm, mut found_csf) = (false, false, false);
        let mut failed = false;
        for links in 1.. {
            let count = match links {
                1 => t.vnum,
                2 => t.v2num,
                _ => t.v3num,
            };
            let count = usize::try_from(count).unwrap_or(0).min(around.len());
            let near = std::iter::once(vno).chain(around[..count].iter().map(|&v| v as usize));
            for nb in near {
                for k in 0..SAMPLES {
                    let v = places[nb * SAMPLES + k];
                    let [c, rr, sl] = v;
                    if !within(v) {
                        beyond = true;
                        if exact {
                            continue;
                        }
                    }
                    let mark = (vno + 1) as f32;
                    if mri_get_vox_val(g, r.err, &taken, c, rr, sl, 0, 0)? == mark {
                        continue;
                    }
                    again |= vno >= 255;
                    mri_set_vox_val(g, r.err, &mut taken, c, rr, sl, 0, mark, 0)?;
                    let mut val = mri_get_vox_val(g, r.err, src, c, rr, sl, 0, 0)?;
                    let whole = (val as i32) as f32;
                    cut |= whole != val;
                    if !exact {
                        val = whole;
                    }
                    let mut part = |m: &Mri| mri_get_vox_val(g, r.err, m, c, rr, sl, 0, 0);
                    let (w, gr, f) = (part(wm)?, part(gm)?, part(csf)?);
                    if n >= MAX_SAMPLES {
                        break;
                    }
                    n += 1;
                    if !is_zero(gr) {
                        with_gm += 1;
                        found_gm = true;
                    }
                    found_wm |= !is_zero(w);
                    found_csf |= !is_zero(f);
                    a[n] = [gr, w, f];
                    s[n] = val;
                }
            }
            if with_gm >= NEEDED / 2 && found_gm && n >= NEEDED && links >= 2 {
                break;
            }
            if links >= 3 {
                log::error_printf(
                    g,
                    r.err,
                    ERROR_UNSUPPORTED,
                    &format!("GM estimation at vno {vno} couldn't find enough samples"),
                );
                failed = true;
                break;
            }
        }
        let v = if failed {
            -1.0
        } else {
            let cols = if !found_wm {
                1
            } else if !found_csf {
                2
            } else {
                3
            };
            solve(g, r, &a[1..=n], &s[1..=n], cols)?
        };
        mri_set_vox_val(g, r.err, &mut out, vno as i32, 0, 0, 0, v, 0)?;
    }
    notes(g, again, cut, beyond);
    Ok(out)
}

/// The first parameter of the least-squares fit of `s` to the first `cols` columns of `a`.
fn solve(g: &mut Globals, r: &mut Run, a: &[[f32; 3]], s: &[f32], cols: i32) -> Result<f32, Fatal> {
    let n = a.len() as i32;
    let (mut ma, mut ms) = (Matrix::real(n, cols), Matrix::real(n, 1));
    for (i, (row, v)) in a.iter().zip(s).enumerate() {
        for c in 0..cols {
            ma.set_relt(i as i32 + 1, c + 1, row[c as usize]);
        }
        ms.set_relt(i as i32 + 1, 1, *v);
    }
    let inv = matrix_svd_pseudo_inverse(g, r.out, r.err, &ma, None)?.into_new();
    let p = matrix_multiply(g, r.out, r.err, inv.as_ref(), Some(&ms), None)?.into_new();
    Ok(p.map_or(0.0, |p| p.relt(1, 1)))
}

fn notes(g: &mut Globals, again: bool, cut: bool, beyond: bool) {
    let rep = g.notices.reproduce();
    let say = |a: &str, b: &str| format!("{NAME} --projopt: {}", if rep { a } else { b });
    if again {
        g.notices.add(
            &FS_1990,
            say(
                "from the 255th vertex on a voxel counts once per point in it, as in FreeSurfer",
                "each voxel counts once per vertex (FreeSurfer: once per point in it from the 255th vertex on)",
            ),
        );
    }
    if cut {
        g.notices.add(
            &FS_1991,
            say(
                "the volume's values cut to whole numbers, as in FreeSurfer",
                "the volume's values as they are (FreeSurfer cuts them to whole numbers)",
            ),
        );
    }
    if beyond {
        g.notices.add(
            &FS_1992,
            say(
                "points outside the volume read all the same, as in FreeSurfer",
                "points outside the volume left out (FreeSurfer reads there)",
            ),
        );
    }
}
