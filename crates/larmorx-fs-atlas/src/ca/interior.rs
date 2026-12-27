// SPDX-License-Identifier: Apache-2.0
//! `-wmsa -surf` (`specs/mri_ca_label.md` §5.9): cortex that lies well inside the white matter's surface and is as dark
//! as the hypointensities becomes one of them.
//!
//! The distances from a surface: its interior drawn into the labels' grid (`specs/freesurfer-filter.md` §33), then the
//! signed distance from that (`specs/freesurfer-surfio.md` §154.7).

use larmorx_core::defects::{FS_606, FS_608};
use larmorx_fs_core::maths::Returned;
use larmorx_fs_core::mri::types;
use larmorx_fs_core::mri::volume::Mri;
use larmorx_fs_core::process::codes;
use larmorx_fs_core::volume::{Dst, VolOut};
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::read::mris_read;
use larmorx_fs_surf::surface::Surface;
use rayon::prelude::*;

use super::field::Field;
use super::moved::rows;
use super::program::{fatal, file_name};
use crate::em::affine::single;
use crate::em::cli::Rows;
use crate::em::program::{End, line};
use crate::mgh::Place;

/// How far inside a surface a voxel must lie (mm).
const DEEP: f32 = -1.5;

/// `nint`: the nearest whole number, a half away from 0; nothing beyond an `int`.
fn whole(v: f32) -> Option<i32> {
    let v = f64::from(v);
    let r = if v < 0.0 { v - 0.5 } else { v + 0.5 };
    (r > -2_147_483_649.0 && r < 2_147_483_648.0).then_some(r as i32)
}

/// How many steps of half a voxel cover `d` voxels; `None` for none that is a number.
fn steps(d: f64) -> Option<i32> {
    let n = (2.0 * d).ceil();
    (0.0..2_147_483_648.0).contains(&n).then_some(n as i32)
}

/// The surface's coordinates to `like`'s voxels, and back.
pub(crate) fn to_voxels(
    p: &mut Process,
    s: &Surface,
    like: &Mri,
) -> Result<Option<[Rows; 2]>, Stop> {
    let own = if s.geometry.valid != 0 {
        p.vg_tkreg_to_ras(&s.geometry)?
    } else {
        match p.tkreg_to_scanner(&like.geom, None)? {
            Returned::New(m) => Some(m),
            _ => None,
        }
    };
    let there = p.vg_r_to_i(&like.geom)?;
    let Returned::New(m) = p.matrix_multiply(there.as_ref(), own.as_ref(), None)? else {
        return Ok(None);
    };
    let Returned::New(back) = p.matrix_inverse(Some(&m), None)? else {
        return Ok(None);
    };
    Ok(Some([rows(&m), rows(&back)]))
}

/// The surface's interior on the grid of `like`: 1 inside and on the inner half of its shell.
fn interior(p: &mut Process, s: &Surface, like: &Mri) -> Result<Vec<bool>, End> {
    let g = &like.geom;
    let dims = [g.width, g.height, g.depth].map(|v| v as usize);
    let size = [g.xsize, g.ysize, g.zsize].map(f64::from);
    let count = dims.iter().product::<usize>();
    let mut filled = vec![false; count];
    let Some([to, back]) = to_voxels(p, s, like)? else {
        return Ok(filled);
    };
    // (the normals of the positions as they are)
    let normals = Surface::new(s.mesh.clone(), s.position.clone()).face_normals();
    let (mut cosine, mut near) = (vec![0f32; count], vec![10f32; count]);
    let mut shell = vec![false; count];
    let (mut lo, mut hi) = ([usize::MAX; 3], [0usize; 3]);
    let mut without = false;
    for (face, normal) in s.mesh.faces().iter().zip(&normals) {
        let corner = face.map(|v| s.position.at(v as usize).map(f64::from));
        let side = |a: [f64; 3], b: [f64; 3]| {
            let d = [0, 1, 2].map(|k| ((b[k] - a[k]) / size[k]).powi(2));
            (d[0] + d[1] + d[2]).sqrt()
        };
        let d = [
            side(corner[0], corner[1]),
            side(corner[1], corner[2]),
            side(corner[2], corner[0]),
        ];
        let most = if d[0] >= d[1] && d[0] >= d[2] {
            d[0]
        } else if d[1] >= d[0] && d[1] >= d[2] {
            d[1]
        } else {
            d[2]
        };
        let (Some(across), Some(along)) = (steps(d[0]), steps(most)) else {
            continue;
        };
        if across == 0 || along == 0 {
            // (every sample is 0 / 0)
            without = true;
            continue;
        }
        let normal = normal.map(f64::from);
        let toward = |a: [f64; 3], b: [f64; 3], k: i32, n: i32| {
            [0, 1, 2].map(|c| a[c] + (b[c] - a[c]) * f64::from(k) / f64::from(n))
        };
        for v in 0..=along {
            let ends = [
                toward(corner[0], corner[2], v, along),
                toward(corner[1], corner[2], v, along),
            ];
            for u in 0..=across {
                let at = toward(ends[0], ends[1], u, across);
                let q = single::place(&to, at.map(|v| v as f32)).map(whole);
                let [Some(x), Some(y), Some(z)] = q else {
                    continue;
                };
                let inside = (0..3).all(|a| {
                    let v = [x, y, z][a];
                    v >= 0 && (v as usize) < dims[a]
                });
                if !inside {
                    continue;
                }
                let voxel = [x, y, z].map(|v| v as usize);
                let o = (voxel[2] * dims[1] + voxel[1]) * dims[0] + voxel[0];
                shell[o] = true;
                lo = [0, 1, 2].map(|a| lo[a].min(voxel[a]));
                hi = [0, 1, 2].map(|a| hi[a].max(voxel[a]));
                let centre = single::place(&back, [x, y, z].map(|v| v as f32)).map(f64::from);
                let off = [0, 1, 2].map(|a| at[a] - centre[a]);
                let far = (off[0] * off[0] + off[1] * off[1] + off[2] * off[2]).sqrt();
                if far <= f64::from(near[o]) {
                    let unit = off.map(|v| v / far);
                    let c = unit[0] * normal[0] + unit[1] * normal[1] + unit[2] * normal[2];
                    (cosine[o], near[o]) = (c as f32, far as f32);
                }
            }
        }
    }
    if without {
        p.note(
            &FS_606,
            "a face whose first two corners are at one point draws nothing",
        );
    }
    if lo[0] == usize::MAX {
        p.note(&FS_608, "a surface outside the volume");
        if p.mode().reproduce() {
            for _ in 0..3 {
                p.put_out(
                    b"MRI::Shape::Shape(): volume size must be greater than 0 in every dimension\n",
                );
            }
            p.errno = 0;
            p.error_printf(
                codes::BAD_PARM,
                b"could not allocate memory for -999996 slices",
            );
        } else {
            p.errno = 0;
            p.error_printf(
                codes::BAD_PARM,
                b"MRISfillInterior: the surface does not cross the volume (no voxel of its shell is inside it)",
            );
        }
        p.flush();
        return Err(End::Status(1));
    }
    // the box of the shell, two voxels wider, flooded from its corners
    let lo = lo.map(|v| v.saturating_sub(2));
    let n = [0, 1, 2].map(|a| (hi[a] + 2).min(dims[a] - 1) + 1 - lo[a]);
    let place = |q: [usize; 3]| ((q[2] + lo[2]) * dims[1] + q[1] + lo[1]) * dims[0] + q[0] + lo[0];
    let mut out = vec![false; n[0] * n[1] * n[2]];
    let of = |q: [usize; 3]| (q[2] * n[1] + q[1]) * n[0] + q[0];
    let mut todo = Vec::new();
    for k in 0..8usize {
        let q = [0, 1, 2].map(|a| if k >> a & 1 == 1 { n[a] - 1 } else { 0 });
        if !std::mem::replace(&mut out[of(q)], true) {
            todo.push(q);
        }
    }
    while let Some(q) = todo.pop() {
        for a in 0..3 {
            for up in [false, true] {
                let mut to = q;
                if up {
                    if q[a] + 1 == n[a] {
                        continue;
                    }
                    to[a] += 1;
                } else {
                    if q[a] == 0 {
                        continue;
                    }
                    to[a] -= 1;
                }
                if !shell[place(to)] && !std::mem::replace(&mut out[of(to)], true) {
                    todo.push(to);
                }
            }
        }
    }
    for z in 0..n[2] {
        for y in 0..n[1] {
            for x in 0..n[0] {
                let o = place([x, y, z]);
                if (shell[o] || !out[of([x, y, z])]) && cosine[o] >= 0.0 {
                    filled[o] = true;
                }
            }
        }
    }
    Ok(filled)
}

/// Each voxel's distance from a surface (mm, below 0 inside), up to 10.
fn distances(p: &mut Process, s: &Surface, like: &Mri) -> Result<Vec<f32>, End> {
    let filled = interior(p, s, like)?;
    let g = &like.geom;
    let mut m = p.mri_alloc_sequence(g.width, g.height, g.depth, types::UCHAR, 1)?;
    p.mri_copy_header(like, Some(&mut m))?;
    m.nframes = 1;
    m.voxels = Some(filled.iter().map(|&b| u8::from(b)).collect());
    let most = whole(10.0 / g.xsize).unwrap_or(i32::MAX) as f32;
    let VolOut::New(d) = p.mri_distance_transform(&mut m, Dst::New, 1, most, 1, None)? else {
        return Ok(vec![0.0; filled.len()]);
    };
    let bytes = d.voxels.unwrap_or_default();
    Ok(bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|&b| f32::from_le_bytes(b))
        .collect())
}

/// The step before the search for hypointensities: `folder` holds `lh.<name>` and `rh.<name>`.
pub fn cortex_inside(
    p: &mut Process,
    f: &Field<'_>,
    labels: &mut [u16],
    like: &Mri,
    [folder, name]: [&[u8]; 2],
    place: &Place,
) -> Result<(), End> {
    let mut far = Vec::new();
    for side in [b"lh", b"rh"] {
        let file = [folder, b"/", side, b".", name].concat();
        let Some(s) = mris_read(p, &file_name(&file, place), true)? else {
            let text = format!("could not read {} from ", String::from_utf8_lossy(side));
            return Err(fatal(p, codes::NO_FILE, &text, &file));
        };
        far.push(distances(p, &s, like)?);
    }
    let every = f.point.len();
    let mean = |l: u16, k: usize| -> f64 {
        let (sum, n) = labels
            .iter()
            .zip(&f.image[k * every..])
            .filter(|(k, _)| **k == l)
            .fold((0f64, 0u32), |(s, n), (_, &v)| (s + f64::from(v), n + 1));
        if n == 0 { 0.0 } else { sum / f64::from(n) }
    };
    let [cortex, white, dark] = [[3, 42], [2, 41], [78, 79]].map(|[a, b]| {
        (0..f.inputs())
            .map(|k| (mean(a, k) + mean(b, k)) / 2.0)
            .collect::<Vec<f64>>()
    });
    let changed: Vec<usize> = (0..labels.len())
        .into_par_iter()
        .filter(|&o| {
            let off = |m: &[f64]| -> f64 {
                let each = m.iter().enumerate();
                each.map(|(k, m)| (f64::from(f.image[o + k * every]) - m).powi(2))
                    .sum()
            };
            matches!(labels[o], 3 | 42)
                && far.iter().any(|d| d[o] < DEEP)
                && off(&dark) < off(&cortex)
                && off(&dark) < off(&white)
        })
        .collect();
    for &o in &changed {
        labels[o] = if labels[o] == 3 { 78 } else { 79 };
    }
    line(
        p,
        format!(
            "{} voxels interior to surface changed from cortex to WMSA",
            changed.len()
        ),
    );
    Ok(())
}
