// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! A linear transform applied to a surface: `utils/mrisurf_metricProperties.cpp`'s
//! `MRISltaMultiply` (lines 2046-2141, [`lta_multiply`]; relay 79 of track C, for `mris_register
//! -reg`).

use larmorx_freesurfer_core::cstd::format_double;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::Fatal;
use larmorx_freesurfer_core::matrix_ops::{matrix_determinant, matrix_inverse, matrix_print};
use larmorx_freesurfer_mri::lta::{Lta, REGISTER_DAT, lta_copy};
use larmorx_freesurfer_mri::vol_geom::vgprint;
use larmorx_freesurfer_volume::ltaops::{InvertInto, lta_change_type, lta_invert, lta_print};
use larmorx_freesurfer_volume::vgeom::{vg_is_equal, vg_is_not_equal_thresh};

use crate::coords::{Io, matrix_multiply, reverse_face_order};
use crate::mris::Mris;

/// `vg_isEqual_Threshold`, as the function sets it.
const THRESHOLD: f64 = 10e-4;

/// `MRISltaMultiply(surf, lta)`: the surface's positions moved by the transform `lta` (kept as it
/// is) in the direction its volume geometries give: as it stands when the surface's geometry is
/// its source, inverted when it is its destination; the surface then has the other geometry. 0, or
/// 1 (nothing moved) with both geometries and the transform printed when neither is the surface's.
///
/// On standard output: a warning when source and destination are the same and the transform is not
/// the identity (within 0.001), `MRISltaMultiply(): inverting LTA`, `WARNING: source surface vg is
/// not valid, ...` for a surface without a geometry, `Changing type to REGISTER_DAT`, the matrix
/// applied between `MRISltaMultiply(): applying matrix` and a line, and, for a negative
/// determinant, the reversal of the faces' order.
pub fn lta_multiply(
    g: &mut Globals,
    io: &mut Io,
    surf: &mut Mris,
    lta: &Lta,
) -> Result<i32, Fatal> {
    g.vg_is_equal_threshold = THRESHOLD;
    let mut copy = lta_copy(g, io.out, io.err, lta, None)?
        .into_new()
        .expect("a new array");
    let l = &copy.xforms[0];
    if vg_is_equal(g, &l.src, &l.dst) != 0 {
        let m = l.m_l.as_ref().expect("a transform's matrix");
        let identity = (1..=4).all(|r| {
            (1..=4).all(|c| {
                let val = f64::from(m.relt(r, c));
                let off = if r == c { val - 1.0 } else { val };
                // (a NaN counts as the identity, as in FreeSurfer's comparisons)
                off.is_nan() || off.abs() <= THRESHOLD
            })
        });
        if !identity {
            let _ = io.out.write_all(
                b"\nINFO: MRISltaMultiply(): LTA src and dst vg's are the same and reg is not identity.\n  Make sure you have the direction correct!\n\n",
            );
        }
    }
    if surf.vg.valid != 0 {
        if vg_is_equal(g, &copy.xforms[0].src, &surf.vg) == 0 {
            if vg_is_equal(g, &copy.xforms[0].dst, &surf.vg) == 0 {
                let _ = writeln!(io.out, "vg surf ------------------------");
                vgprint(io.out, &surf.vg, false);
                let _ = writeln!(io.out, "LTA ------------------------");
                let mut text: Vec<u8> = Vec::new();
                lta_print(g, io.err, &mut text, lta)?;
                let _ = io.out.write_all(&text);
                let _ = write!(
                    io.out,
                    "------------------------\nERROR: MRISltaMultiply(): LTA does not match surface vg\n   src diff no {}\n   dst diff no {}\n   vg_isEqual_Threshold = {}\n",
                    vg_is_not_equal_thresh(&copy.xforms[0].src, &surf.vg, THRESHOLD),
                    vg_is_not_equal_thresh(&copy.xforms[0].dst, &surf.vg, THRESHOLD),
                    format_double("%10.6e", THRESHOLD).unwrap_or_default()
                );
                return Ok(1);
            }
            let _ = writeln!(io.out, "MRISltaMultiply(): inverting LTA");
            lta_invert(g, io.out, io.err, InvertInto::Same(&mut copy))?;
        }
    } else {
        let _ = writeln!(
            io.out,
            "WARNING: source surface vg is not valid, assuming direction of transform is right"
        );
    }
    if copy.ltype != REGISTER_DAT {
        let _ = writeln!(io.out, "Changing type to REGISTER_DAT");
        lta_change_type(g, io.out, io.err, io.env, &mut copy, REGISTER_DAT)?;
    }
    // tkregister's matrix goes from the destination to the source
    let m = matrix_inverse(g, io.out, io.err, copy.xforms[0].m_l.as_ref(), None)?.into_new();
    let m = m.or_else(|| copy.xforms[0].m_l.take());
    let _ = writeln!(io.out, "MRISltaMultiply(): applying matrix");
    let mut text: Vec<u8> = Vec::new();
    matrix_print(g, Some(&mut text), io.out, io.err, m.as_ref(), 5);
    let _ = io.out.write_all(&text);
    let _ = writeln!(io.out, "-----------------------------------");
    matrix_multiply(g, io, surf, m.as_ref())?;
    if m.as_ref().map_or(0.0, |m| matrix_determinant(g, io.err, m)) < 0.0 {
        let _ = writeln!(
            io.out,
            "Determinant of linear transform is negative, so reversing face order"
        );
        reverse_face_order(g, io, surf)?;
    }
    surf.vg = copy.xforms[0].dst.clone();
    Ok(0)
}
