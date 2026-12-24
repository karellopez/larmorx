// SPDX-License-Identifier: Apache-2.0
//! The Talairach transform beside a surface read (`specs/freesurfer-surfio.md` §92, §64).

use larmorx_core::defects::FS_356;
use larmorx_fs_core::clib::printf::sprintf_f64;
use larmorx_fs_core::io::ftype;
use larmorx_fs_core::maths::matrix::{MATRIX_REAL, Matrix};
use larmorx_fs_core::mri::lta::lta_type;
use larmorx_fs_core::mri::{Lta, VolGeom};
use larmorx_fs_core::process::{Process, Stop, codes};
use larmorx_fs_core::sse;
use larmorx_fs_core::volume::ltaread::FileSystem;

use crate::names::{folder, opens, text};
use crate::surface::{Surface, Talairach};
use crate::triangle::verbose;

/// The transform of the surface's subject read and completed, when its file is there.
pub(crate) fn read(p: &mut Process, s: &mut Surface) -> Result<(), Stop> {
    if s.name.len() >= 300 {
        p.note(
            &FS_356,
            "a surface's name of 300 bytes or more taken whole to find its transform (FreeSurfer writes past its buffer)",
        );
    }
    let dir = folder(&s.name).to_vec();
    let xfm = text(&[&dir, b"/../mri/transforms/talairach.xfm"]);
    if !opens(p, &xfm) {
        return Ok(());
    }
    let Some(mut lta) = p.lta_read_ex(&xfm, &mut FileSystem)? else {
        let msg = text(&[
            b"mrisReadTransform: could not read xform file '",
            &xfm,
            b"'",
        ]);
        p.error_printf(codes::NO_FILE, &msg);
        return Ok(());
    };
    if lta.kind != lta_type::LINEAR_RAS_TO_RAS {
        p.error_exit(
            codes::BAD_PARM,
            b"the transform is not RAS-TO-RAS.  not supported.",
        )?;
        return Ok(());
    }
    let show = verbose(p);
    if let Some(first) = lta.xforms.first_mut() {
        source(p, s, &mut first.src, &dir, show)?;
        destination(p, &mut first.dst, show);
    }
    let to = to_talairach(p, &lta)?;
    let from = match &to {
        Some(m) => p.inverse_of(m)?,
        None => None,
    };
    s.talairach = Some(Talairach {
        transform: lta,
        to,
        from,
    });
    Ok(())
}

/// The transform's source completed from the surface's geometry, or from the head's old folder of slices.
fn source(
    p: &mut Process,
    s: &mut Surface,
    src: &mut VolGeom,
    dir: &[u8],
    show: bool,
) -> Result<(), Stop> {
    if src.valid == 0 {
        if s.geometry.valid != 0 {
            src.c = s.geometry.c;
            if show {
                p.put_err(&text(&[
                    b"INFO: found the orig volume info on ",
                    &s.geometry.fname,
                    b" in the surface data.\n",
                ]));
            }
            return Ok(());
        }
        let orig = text(&[dir, b"/../mri/orig"]);
        let regular =
            std::fs::metadata(larmorx_fs_core::files::path_of(&orig)).is_ok_and(|m| m.is_file());
        let head = if regular {
            p.mri_read_header(&orig, ftype::UNKNOWN)?
        } else {
            None
        };
        if let Some(head) = head {
            let g = VolGeom {
                valid: 1,
                i_to_r: None,
                r_to_i: None,
                register_mat: None,
                ..head.geom
            };
            if show {
                p.put_err(b"INFO: found the orig volume (mri/orig) to get c_(ras) information for src\nINFO: added info to the surface.\n");
            }
            *src = g.clone();
            s.geometry = g;
            return Ok(());
        }
        src.c = [0.0; 3];
        if show {
            p.put_err(b"INFO: cannot find mri/orig volume to get c_(ras) information.\nINFO: transform src volume information cannot be found. assume c_(ras) = 0\nINFO: destination surface points may be shifted in the volume.\nINFO: you should put the src info in the transform.\n");
        }
        return Ok(());
    }
    let near = |a: f32, b: f32| sse::widen(sse::sub32(a, b)).abs() < f64::from(f32::EPSILON);
    let (a, b) = (s.geometry.c, src.c);
    if s.geometry.valid != 0 && !(near(a[0], b[0]) && near(a[1], b[1]) && near(a[2], b[2])) {
        let three = |c: [f32; 3]| {
            let f = c.map(|v| sprintf_f64(b"%f", sse::widen(v)));
            text(&[&f[0], b",", &f[1], b",", &f[2]])
        };
        p.put_err(&text(&[
            b"WARNING: the source volume info is not consistent between the info contained\nWARNING: in the surface data (",
            &three(a),
            b") and that of the transform (",
            &three(b),
            b").\n",
        ]));
    }
    Ok(())
}

/// The transform's destination: the average brain's centre when the environment says so.
fn destination(p: &mut Process, dst: &mut VolGeom, show: bool) {
    if dst.valid != 0 {
        return;
    }
    if show {
        p.put_err(b"INFO: transform dst volume information cannot be found.\nINFO: if the target is MNI average_305, then you can do 'setenv USE_AVERAGE305 true'\nINFO: otherwise c_(ras) is set to 0. destination surface points may be shifted.\n");
    }
    if p.env.is_set("USE_AVERAGE305") {
        dst.c = [-0.0950, -16.5100, 9.7500];
    }
}

/// `getSRASToTalSRAS` (§64): from the surface's coordinates to the source's, through the transform, to the destination's.
fn to_talairach(p: &mut Process, lta: &Lta) -> Result<Option<Matrix>, Stop> {
    let Some(first) = lta.xforms.first() else {
        return Ok(None);
    };
    let moved = |c: [f32; 3]| {
        let mut m = Matrix::zeros(4, 4, MATRIX_REAL);
        for k in 1..=4 {
            m.set(k, k, 1.0);
        }
        for (r, v) in c.into_iter().enumerate() {
            m.set(r as i32 + 1, 4, v);
        }
        m
    };
    let to_source = moved(first.src.c);
    let from_destination = moved(first.dst.c.map(|v| -v));
    let half = p
        .matrix_multiply(first.m_l.as_ref(), Some(&to_source), None)?
        .new_object();
    Ok(
        p.matrix_multiply(Some(&from_destination), half.as_ref(), None)?
            .new_object(),
    )
}
