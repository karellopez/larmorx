// SPDX-License-Identifier: Apache-2.0
//! `-T` (`specs/mris_sphere.md` §2, step 5a; `specs/freesurfer-io.md` §162): the surface moved through a linear transform, a volume its
//! source and its destination.

use larmorx_core::defects::{FS_858, FS_859, FS_941, FS_942, FS_1537};
use larmorx_fs_core::io::ftype;
use larmorx_fs_core::maths::matrix::Matrix;
use larmorx_fs_core::mri::VolGeom;
use larmorx_fs_core::mri::lta::{Lta, lta_type};
use larmorx_fs_core::process::codes;
use larmorx_fs_core::volume::ltaread::FileSystem;
use larmorx_fs_core::volume::talairach::transform_with_matrix;
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::Surface;
use larmorx_fs_surf::shape::Shape;

/// The transform's and the volume's files read, the surface moved, its geometry the volume's.
pub(super) fn move_through(
    p: &mut Process,
    surface: &mut Surface,
    s: &mut Shape,
    [transform, volume]: &[Vec<u8>; 2],
) -> Result<(), Stop> {
    let Some(lta) = p.lta_read_ex(transform, &mut FileSystem)? else {
        return missing(p, transform);
    };
    let Some(v) = p.mri_read(volume, ftype::UNKNOWN, true)? else {
        return missing(p, volume);
    };
    let Some(m) = matrix(p, surface, &lta, &v.geom)? else {
        return Ok(());
    };
    let at = (0..s.vertices())
        .map(|i| {
            let q = s.at[i];
            if s.is_ripped(i) {
                return q;
            }
            let [x, y, z] = [q[0], q[1], q[2]].map(f64::from);
            transform_with_matrix(&m, x, y, z)
                .map_or(q, |t| [t[0] as f32, t[1] as f32, t[2] as f32, 0.0])
        })
        .collect();
    s.place(at);
    s.measure_bounds();
    surface.geometry = v.geom.clone();
    surface.geometry.valid = 1;
    Ok(())
}

fn missing(p: &mut Process, name: &[u8]) -> Result<(), Stop> {
    let t = if p.mode().reproduce() {
        p.note(&FS_1537, "FreeSurfer's message, which prints no name");
        [name, b": could not load (null)"].concat()
    } else {
        p.note(&FS_1537, "the program named (FreeSurfer: (null))");
        [b"mris_sphere: could not load ", name].concat()
    };
    p.error_exit(codes::NO_FILE, &t)
}

fn refuse(p: &mut Process, t: &str) -> Result<Option<Matrix>, Stop> {
    p.error_exit(codes::BAD_PARM, t.as_bytes())?;
    Ok(None)
}

/// The matrix from the surface's coordinates to the moved surface's.
fn matrix(
    p: &mut Process,
    surface: &Surface,
    lta: &Lta,
    volume: &VolGeom,
) -> Result<Option<Matrix>, Stop> {
    if lta.kind == lta_type::MORPH_3D_TYPE {
        p.note(&FS_858, "an error (FreeSurfer reads a morph there)");
        return refuse(
            p,
            "MRIStransform: a linear transform with the morph's type 11 (FreeSurfer reads it as a morph here)",
        );
    }
    let one = match &lta.xforms[..] {
        [one] => one,
        [] => {
            p.note(&FS_859, "an error");
            return refuse(p, "transform does not have transform ;-) \n");
        }
        _ => return refuse(p, "we cannot handle multiple transforms\n"),
    };
    let Some(m) = one.m_l.as_ref() else {
        return refuse(p, "transform does not have transform ;-) \n");
    };
    let through = |p: &mut Process, a: Option<Matrix>, b: Option<Matrix>| {
        let inner = p.matrix_multiply(Some(m), b.as_ref(), None)?.new_object();
        Ok::<_, Stop>(
            p.matrix_multiply(a.as_ref(), inner.as_ref(), None)?
                .new_object(),
        )
    };
    match lta.kind {
        lta_type::LINEAR_RAS_TO_RAS => {
            tell_centres(
                p,
                one.src.valid != 0,
                &volume.c,
                &volume.c,
                "transform src.",
                52,
                51,
            );
            if surface.geometry.valid != 0 {
                compare_centres(p, surface, volume);
            }
            if surface.real_ras != 0 {
                return Ok(Some(m.clone()));
            }
            let to = p.surface_ras_from_ras(volume)?;
            let from = p.vg_tkreg_to_ras(volume)?;
            through(p, to, from)
        }
        lta_type::LINEAR_VOX_TO_VOX => {
            let mut g = volume.clone();
            let to = p.surface_ras_from_voxel(&mut g)?;
            let from = p.voxel_from_surface_ras(&mut g)?;
            through(p, Some(to), from)
        }
        kind => {
            if p.mode().reproduce() {
                p.note(&FS_942, "FreeSurfer's crash");
                return Err(Stop::Exit(139));
            }
            p.note(&FS_942, "an error (FreeSurfer crashes)");
            refuse(
                p,
                &format!(
                    "MRIStransform: a linear transform of type {kind} (only voxel-to-voxel and RAS-to-RAS are applied; FreeSurfer crashes here)"
                ),
            )
        }
    }
}

/// The warning about two centres that are not the same.
fn tell_centres(
    p: &mut Process,
    on: bool,
    a: &[f32; 3],
    b: &[f32; 3],
    what: &str,
    before: usize,
    after: usize,
) -> bool {
    let near = |(a, b): (&f32, &f32)| (a - b).abs() < f32::EPSILON;
    let differ = !a.iter().zip(b).all(near);
    if on && differ {
        let stars = |n: usize| "*".repeat(n);
        let t = format!(
            "WARNING:{}\nWARNING: c_(ras) values are not equal for the input volume and the {what}\nWARNING: The transformed surface position may be shifted.\nWARNING:{}\n",
            stars(before),
            stars(after)
        );
        p.put_err(t.as_bytes());
    }
    differ
}

/// FS-941: FreeSurfer compares the volume's centre with itself.
fn compare_centres(p: &mut Process, surface: &Surface, volume: &VolGeom) {
    let what = "surface stored volume.";
    let (own, there) = (&volume.c, &surface.geometry.c);
    if p.mode().reproduce() {
        if tell_centres(p, false, own, there, what, 57, 57) && own.iter().all(|c| c.is_finite()) {
            p.note(
                &FS_941,
                "no warning about the surface's other centre, as in FreeSurfer",
            );
        }
        tell_centres(p, true, own, own, what, 57, 57);
    } else if tell_centres(p, true, own, there, what, 57, 57) {
        p.note(
            &FS_941,
            "the warning about the surface's other centre (FreeSurfer gives none)",
        );
    }
}
