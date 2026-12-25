// SPDX-License-Identifier: Apache-2.0
//! A surface moved through a transform, without a volume of either side (`specs/freesurfer-io.md` §162,
//! `MRIStransform(surface, NULL, transform, NULL)`: `mri_normalize -surface <surface> <transform>`).

use larmorx_core::defects::{FS_858, FS_859, FS_939, FS_940, FS_942};
use larmorx_fs_core::io::transform::{Map, Transform};
use larmorx_fs_core::maths::matrix::Matrix;
use larmorx_fs_core::mri::lta::{Lta, lta_type};
use larmorx_fs_core::mri::{Mri, VolGeom, types};
use larmorx_fs_core::process::codes;
use larmorx_fs_core::volume::talairach::transform_with_matrix;
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::Columns;
use larmorx_fs_surf::surface::Surface;

/// The type of a morph whose positions are scanner coordinates (`GCAM_RAS`).
const BETWEEN_RAS: i32 = 1;

fn refuse<T>(p: &mut Process, text: &str) -> Result<T, Stop> {
    p.error_exit(codes::BAD_PARM, text.as_bytes())?;
    Err(Stop::Exit(codes::BAD_PARM & 0xff))
}

/// A header (no voxels) of a geometry.
fn header(p: &mut Process, g: &VolGeom) -> Result<Mri, Stop> {
    let mut m = p.mri_alloc_header(g.width, g.height, g.depth, types::UCHAR, 1)?;
    p.use_vol_geom(g, &mut m)?;
    Ok(m)
}

/// Every vertex moved; the surface's geometry becomes that of the side it is moved to.
pub fn move_surface(p: &mut Process, s: &mut Surface, t: &mut Transform) -> Result<(), Stop> {
    let destination = match &t.map {
        Map::Morph(_) => by_morph(p, s, t)?,
        Map::Array(a) => {
            let (m, to) = matrix(p, s, a)?;
            let moved = s.position.triples().map(|q| {
                let [x, y, z] = q.map(f64::from);
                transform_with_matrix(&m, x, y, z).map_or(q, |t| t.map(|v| v as f32))
            });
            s.position = Columns::from_triples(moved.collect::<Vec<_>>().into_iter());
            to
        }
    };
    s.geometry = destination;
    s.geometry.valid = 1;
    Ok(())
}

/// The matrix from the surface's coordinates to the moved surface's, and the destination's geometry.
fn matrix(p: &mut Process, s: &Surface, a: &Lta) -> Result<(Matrix, VolGeom), Stop> {
    if a.kind == lta_type::MORPH_3D_TYPE {
        p.note(&FS_858, "an error (FreeSurfer reads a morph there)");
        return refuse(
            p,
            "MRIStransform: a linear transform with the morph's type 11 (FreeSurfer reads it as a morph here)",
        );
    }
    let one = match &a.xforms[..] {
        [one] => one,
        [] => {
            p.note(&FS_859, "an error");
            return refuse(p, "transform does not have transform ;-) \n");
        }
        _ => return refuse(p, "we cannot handle multiple transforms\n"),
    };
    let mut from = if one.src.valid == 1 {
        p.put_err(b"INFO:try to get src info from transform.\n");
        header(p, &one.src)?
    } else if s.geometry.valid == 1 {
        p.put_err(b"INFO:try to get src info from the surface.\n");
        header(p, &s.geometry)?
    } else {
        return refuse(
            p,
            "When mri == NULL, the transform must have the valid src info.\n",
        );
    };
    p.reinit_cache(&mut from.geom)?;
    let mut to = if one.dst.valid == 1 {
        header(p, &one.dst)?
    } else {
        let stars = "*".repeat(57);
        let text = format!(
            "WARNING:{stars}\nWARNING: transform does not have valid destination volume.       \n\
             WARNING: The standard CORONAL volume with c_(ras) = 0 is assumed.\nWARNING:{stars}\n"
        );
        p.put_err(text.as_bytes());
        let mut m = header(p, &one.dst)?;
        m.geom.c = [0.0; 3];
        m
    };
    // (of a destination that is not given only the centre stays)
    let g = &mut to.geom;
    (g.width, g.height, g.depth) = (from.geom.width, from.geom.height, from.geom.depth);
    (g.xsize, g.ysize, g.zsize) = (from.geom.xsize, from.geom.ysize, from.geom.zsize);
    (g.x, g.y, g.z) = ([-1.0, 0.0, 0.0], [0.0, 0.0, -1.0], [0.0, 1.0, 0.0]);
    g.ras_good_flag = 1;
    p.reinit_cache(g)?;
    let m = one.m_l.as_ref();
    let product = |p: &mut Process, a: Option<&Matrix>, b: Option<&Matrix>| {
        Ok::<_, Stop>(p.matrix_multiply(a, b, None)?.new_object())
    };
    let made = match a.kind {
        lta_type::LINEAR_RAS_TO_RAS if s.real_ras != 0 => m.cloned(),
        lta_type::LINEAR_RAS_TO_RAS => {
            let back = p.surface_ras_from_ras(&to.geom)?;
            let ahead = p.vg_tkreg_to_ras(&from.geom)?;
            let inner = product(p, m, ahead.as_ref())?;
            product(p, back.as_ref(), inner.as_ref())?
        }
        lta_type::LINEAR_VOX_TO_VOX => {
            let [a, b] = [&from.geom, &to.geom].map(|g| [g.width, g.height, g.depth]);
            if a != b {
                let stars = "*".repeat(56);
                let [[w, h, d], [x, y, z]] = [a, b];
                let text = format!(
                    "WARNING:{stars}\nWARNING:voxel-to-voxel transform must have the same volume sizes.\n\
                     WARNING:You gave src ({w}, {h}m, {d}) vs. dst ({x}, {y}, {z}).\n\
                     WARNING:The result of this transform is most likely wrong.\nWARNING:{stars}\n"
                );
                p.put_err(text.as_bytes());
            }
            let back = p.surface_ras_from_voxel(&mut to.geom)?;
            let ahead = p.voxel_from_surface_ras(&mut from.geom)?;
            let inner = product(p, m, ahead.as_ref())?;
            product(p, Some(&back), inner.as_ref())?
        }
        kind => {
            if p.mode().reproduce() {
                p.note(&FS_942, "FreeSurfer's crash");
                return Err(Stop::Exit(139));
            }
            p.note(&FS_942, "an error (FreeSurfer crashes)");
            return refuse(
                p,
                &format!(
                    "MRIStransform: a linear transform of type {kind} (only voxel-to-voxel and RAS-to-RAS are applied; FreeSurfer crashes here)"
                ),
            );
        }
    };
    match made {
        Some(made) => Ok((made, to.geom)),
        None => Err(Stop::Exit(codes::BAD_PARM & 0xff)),
    }
}

/// Through a morph, from its atlas's side to its image's.
fn by_morph(p: &mut Process, s: &mut Surface, t: &mut Transform) -> Result<VolGeom, Stop> {
    let mut from = p.transform_dst_geometry(t)?;
    let mut to = p.transform_src_geometry(t)?;
    for g in [&mut from, &mut to] {
        g.ras_good_flag = 1;
        p.reinit_cache(g)?;
    }
    // (a morph between scanner coordinates is taken to voxels first)
    if matches!(&t.map, Map::Morph(g) if g.kind == BETWEEN_RAS) {
        let image = header(p, &to)?;
        p.transform_ras_to_vox(t, Some(&image), None)?;
    }
    let ahead = p.voxel_from_surface_ras(&mut from)?;
    let back = p.surface_ras_from_voxel(&mut to)?;
    let mut last = None;
    let mut moved = Vec::with_capacity(s.position.len());
    for (v, q) in s.position.triples().enumerate() {
        let voxel = point(p, ahead.as_ref(), q)?;
        let (status, sample) = p.transform_sample_inverse_float(t, voxel)?;
        let there = match sample.filter(|_| status == codes::NONE) {
            Some(there) => there,
            None => {
                let (defect, what) = match last {
                    Some(_) => (&FS_939, "the last vertex's"),
                    None => (&FS_940, "the voxel (0, 0, 0)"),
                };
                if !p.mode().reproduce() {
                    p.note(defect, "an error");
                    let [x, y, z] = voxel;
                    return refuse(
                        p,
                        &format!(
                            "MRIStransform: vertex {v} (voxel ({x}, {y}, {z})) is outside the morph or next to an invalid node: the morph does not move it"
                        ),
                    );
                }
                p.note(defect, what);
                last.unwrap_or_default()
            }
        };
        last = Some(there);
        moved.push(point(p, Some(&back), there)?);
    }
    s.position = Columns::from_triples(moved.into_iter());
    Ok(to)
}

/// A point through a matrix by FreeSurfer's product.
fn point(p: &mut Process, m: Option<&Matrix>, q: [f32; 3]) -> Result<[f32; 3], Stop> {
    let mut column = Matrix::zeros(4, 1, larmorx_fs_core::maths::matrix::MATRIX_REAL);
    for (r, v) in (1..).zip([q[0], q[1], q[2], 1.0]) {
        column.set(r, 1, v);
    }
    let made = p.matrix_multiply_d(m, Some(&column), None)?.new_object();
    let made = made.ok_or(Stop::Exit(codes::BAD_PARM & 0xff))?;
    Ok([1, 2, 3].map(|r| made.at(r, 1)))
}
