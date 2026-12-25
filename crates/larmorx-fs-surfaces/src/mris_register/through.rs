// SPDX-License-Identifier: Apache-2.0
//! `-reg` (`specs/mris_register.md` §2 item 1b): the surface turned by the rotation of a linear transform.

use larmorx_fs_core::maths::matrix::Matrix;
use larmorx_fs_core::mri::VolGeom;
use larmorx_fs_core::mri::lta::{Lta, lta_type};
use larmorx_fs_core::volume::ltachain::LtaInto;
use larmorx_fs_core::volume::ltaread::FileSystem;
use larmorx_fs_core::volume::talairach::transform_with_matrix;
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::Surface;

use crate::mris_inflate::text;

/// How near two geometries' numbers lie to be the same.
const NEAR: f64 = 1e-3;

/// The surface turned; false after a message.
pub(super) fn turn(p: &mut Process, surface: &mut Surface, name: &[u8]) -> Result<bool, Stop> {
    p.put_out(&[b"Reading in reg file ", name, b"\n"].concat());
    let Some(mut lta) = p.lta_read_ex(name, &mut FileSystem)? else {
        return Ok(false);
    };
    if lta.kind != lta_type::REGISTER_DAT {
        p.put_out(b"Changing LTA to TKR\n");
        p.lta_change_type(&mut lta, lta_type::REGISTER_DAT)?;
    }
    p.put_out(b"Extracting rotational components\n");
    p.lta_mat2_rot_mat(&mut lta)?;
    if lta.xforms.first().is_none_or(|t| t.m_l.is_none()) {
        return Ok(false);
    }
    p.put_out(b"Applying rotation matrix to surface\n");
    move_through(p, surface, &mut lta)
}

/// `MRISltaMultiply`: every vertex through the transform from the surface's own volume to the other one, whose geometry the surface has then.
fn move_through(p: &mut Process, surface: &mut Surface, lta: &mut Lta) -> Result<bool, Stop> {
    let ends = |lta: &Lta| [lta.xforms[0].src.clone(), lta.xforms[0].dst.clone()];
    let own = surface.geometry.clone();
    let [source, destination] = ends(lta);
    let differs = |p: &mut Process, a: &VolGeom| p.vg_is_not_equal_thresh(&own, a, NEAR);
    if own.valid == 0 {
        p.put_out(
            b"WARNING: source surface vg is not valid, assuming direction of transform is right\n",
        );
    } else {
        let [from, to] = [differs(p, &source), differs(p, &destination)];
        if from != 0 && to != 0 {
            p.put_out(b"vg surf ------------------------\n");
            p.vg_print(&own, false);
            p.put_out(b"LTA ------------------------\n");
            p.lta_print(lta)?;
            let bound = text("%le", NEAR);
            p.put_out(
                format!("------------------------\nERROR: MRISltaMultiply(): LTA does not match surface vg\n   src diff no {from}\n   dst diff no {to}\n   vg_isEqual_Threshold = {bound}\n")
                    .as_bytes(),
            );
            return Ok(false);
        }
        if from != 0 {
            p.put_out(b"MRISltaMultiply(): inverting LTA\n");
            p.lta_invert(lta, LtaInto::Itself)?;
        } else if p.vg_is_not_equal_thresh(&source, &destination, NEAR) == 0
            && lta.xforms[0].m_l.as_ref().is_some_and(|m| !is_identity(m))
        {
            p.put_out(b"\nINFO: MRISltaMultiply(): LTA src and dst vg's are the same and reg is not identity.\n  Make sure you have the direction correct!\n\n");
        }
    }
    // (tkregister's matrix leads from the destination to the source; a rotation's determinant is never negative)
    let m = p
        .matrix_inverse(lta.xforms[0].m_l.as_ref(), None)?
        .new_object();
    let Some(m) = m else {
        return Ok(false);
    };
    p.put_out(b"MRISltaMultiply(): applying matrix\n");
    p.matrix_print(Some(false), Some(&m), 5);
    p.put_out(b"-----------------------------------\n");
    for v in 0..surface.mesh.vertices() {
        let [x, y, z] = surface.position.at(v).map(f64::from);
        if let Some(to) = transform_with_matrix(&m, x, y, z) {
            surface.position.set(v, to.map(|c| c as f32));
        }
    }
    [_, surface.geometry] = ends(lta);
    Ok(true)
}

fn is_identity(m: &Matrix) -> bool {
    (1..=4).all(|r| {
        (1..=4).all(|c| (f64::from(m.at(r, c)) - f64::from(u8::from(r == c))).abs() <= NEAR)
    })
}
