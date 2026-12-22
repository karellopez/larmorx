// SPDX-License-Identifier: Apache-2.0
//! `mri_info`'s reports of a volume (`specs/mri_info.md` §3.4) and of a warp field (§3.5).

use std::f64::consts::PI;

use larmorx_fs_core::io::format::extension;
use larmorx_fs_core::mri::geom::{DIAG_INFO, VolGeom};
use larmorx_fs_core::mri::volume::intent_name;
use larmorx_fs_core::mri::{Mri, types};
use larmorx_fs_core::process::codes;
use larmorx_fs_core::{Process, Stop};

use super::Answers;
use crate::labels::label_name;
use crate::text::{doubles, floats, four_rows};

/// `DEGREES` of an angle in radians.
pub(super) fn degrees(angle: f64) -> f64 {
    (360.0 * angle) / (2.0 * PI)
}

/// The three letters of a volume's orientation.
pub(super) fn orientation(p: &mut Process, g: &VolGeom) -> [u8; 3] {
    let mut letters = [0; 4];
    p.dircos_to_orientation_string(g, &mut letters);
    [letters[0], letters[1], letters[2]]
}

fn type_name(kind: i32) -> &'static str {
    match kind {
        types::UCHAR => "UCHAR",
        types::SHORT => "SHORT",
        types::USHRT => "USHRT",
        types::INT => "INT",
        types::LONG => "LONG",
        types::BITMAP => "BITMAP",
        types::TENSOR => "TENSOR",
        types::FLOAT => "FLOAT",
        types::FLOAT_COMPLEX => "FLOAT COMPLEX",
        types::RGB => "RGB",
        _ => "UNKNOWN",
    }
}

/// The lines of the RAS transform, `digits` decimals.
fn ras_lines(m: &Mri, digits: usize) -> Vec<u8> {
    let g = &m.geom;
    let state = if g.ras_good_flag != 0 { "" } else { "not " };
    let mut text = format!("ras xform {state}present\n").into_bytes();
    for (k, letter) in ["r", "a", "s"].iter().enumerate() {
        let head = if k == 0 {
            "    xform info: "
        } else {
            "              : "
        };
        let format = format!(
            "{head}x_{letter} = %8.{digits}f, y_{letter} = %8.{digits}f, z_{letter} = %8.{digits}f, c_{letter} = %10.{digits}f\n"
        );
        text.extend(floats(&format, &[g.x[k], g.y[k], g.z[k], g.c[k]]));
    }
    text
}

fn orientation_lines(p: &mut Process, m: &Mri) -> Vec<u8> {
    let letters = orientation(p, &m.geom);
    let mut text = [b"Orientation   : ", &letters[..], b"\n"].concat();
    let slices = p.slice_direction_name(&m.geom);
    text.extend(format!("Primary Slice Direction: {slices}\n").bytes());
    text
}

/// §3.4: the report of a volume, its first line with the answers.
pub(super) fn volume(
    p: &mut Process,
    m: &Mri,
    name: &[u8],
    format: &[u8],
    to: &mut Answers,
) -> Result<(), Stop> {
    let g = &m.geom;
    to.put(p, &[b"Volume information for ", name, b"\n"].concat());
    let mut text = [b"          type: ", format, b"\n"].concat();
    let more = |n: i32| {
        if n > 1 {
            format!(" x {n}")
        } else {
            String::new()
        }
    };
    let (w, h, d, n) = (g.width, g.height, g.depth, m.nframes);
    text.extend(format!("        intent: {} ({})\n", intent_name(m.intent), m.intent).bytes());
    text.extend(format!("    dimensions: {w} x {h} x {d}{}\n", more(n)).bytes());
    text.extend(floats(
        "   voxel sizes: %6.6f, %6.6f, %6.6f\n",
        &[g.xsize, g.ysize, g.zsize],
    ));
    text.extend(format!("          type: {} ({})\n", type_name(m.kind), m.kind).bytes());
    text.extend(floats("           fov: %2.3f\n", &[m.fov]));
    text.extend(format!("           dof: {}\n", m.dof).bytes());
    for (axis, from, till) in [
        ("x", m.xstart, m.xend),
        ("y", m.ystart, m.yend),
        ("z", m.zstart, m.zend),
    ] {
        let format = format!("        {axis}start: %2.1f, {axis}end: %2.1f\n");
        text.extend(floats(&format, &[from, till]));
    }
    let times = "            TR: %2.2f msec, TE: %2.2f msec, TI: %2.2f msec, ";
    text.extend(floats(times, &[m.tr, m.te, m.ti]));
    text.extend(doubles(
        "flip angle: %2.2f degrees\n",
        &[degrees(m.flip_angle)],
    ));
    text.extend(format!("       nframes: {n}\n").bytes());
    let direction = m.pedir.as_deref().unwrap_or(b"UNKNOWN");
    text.extend([b"       PhEncDir: ", direction, b"\n"].concat());
    text.extend(floats("       FieldStrength: %f\n", &[m.field_strength]));
    let digits = if p.gdiag & DIAG_INFO != 0 { 10 } else { 4 };
    text.extend(ras_lines(m, digits));
    if std::fs::metadata(larmorx_fs_core::files::path_of(name)).is_ok_and(|f| f.is_dir())
        || matches!(extension(name), Some(b"mgz" | b"mgh"))
    {
        text.extend([b"\ntalairach xfm : ", &m.transform_fname[..], b"\n"].concat());
    }
    text.extend(orientation_lines(p, m));
    p.put_out(&text);
    let rows = format!("              %8.{digits}f %8.{digits}f %8.{digits}f %10.{digits}f\n");
    let matrix = p.extract_i_to_r(g)?;
    let mut text = b"\nvoxel to ras transform:\n".to_vec();
    text.extend(four_rows(&rows, &matrix));
    let determinant = p.matrix_determinant(&matrix);
    text.extend(floats("\nvoxel-to-ras determinant %g\n", &[determinant]));
    text.extend(b"\nras to voxel transform:\n");
    p.put_out(&text);
    match p.extract_r_to_i(g)? {
        Some(inverse) => p.put_out(&four_rows(&rows, &inverse)),
        None => p.error_printf(codes::BAD_PARM, b"mat = NULL!"),
    }
    let mut text = Vec::new();
    for (i, f) in m.frames.iter().flatten().enumerate() {
        // (one that is not a number counts)
        let thresholded = f.thresh.is_nan() || f.thresh.abs() >= f32::EPSILON;
        if f.label == 0 && !thresholded {
            continue;
        }
        text.extend(format!("frame {i} info:\n").bytes());
        if f.label != 0 {
            text.extend(format!("\tlabel = {} ({})\n", label_name(f.label), f.label).bytes());
        }
        if thresholded {
            text.extend(floats("\tthresh = %2.1f\n", &[f.thresh]));
        }
    }
    p.put_out(&text);
    Ok(())
}

/// §3.5: the report of a volume that holds a warp field.
pub(super) fn warp(p: &mut Process, m: &Mri, name: &[u8], format: &[u8]) -> Result<(), Stop> {
    let g = &m.geom;
    let mut text = b"Input file is a 3D morph.\nVolume information for ".to_vec();
    text.extend([name, b"\n          type: ", format, b"\n"].concat());
    text.extend(format!("        intent: {} ({})\n", intent_name(m.intent), m.intent).bytes());
    let coordinates = ["ABS_CRS", "DISP_CRS", "ABS_RAS", "DISP_RAS"];
    let field = m.warp_field_format;
    let field_name = usize::try_from(field).ok().and_then(|k| coordinates.get(k));
    let field_name = field_name.unwrap_or(&"UNKNOWN");
    text.extend(format!("        format: {field_name} ({field})\n").bytes());
    text.extend(format!("       spacing: {}\n", m.gcamorph_spacing).bytes());
    text.extend(doubles("       exp_k  : %.6f\n", &[m.gcamorph_exp_k]));
    let (w, h, d, n) = (g.width, g.height, g.depth, m.nframes);
    text.extend(format!("    dimensions: {w} x {h} x {d} x {n}\n").bytes());
    text.extend(floats(
        "   voxel sizes: %6.6f, %6.6f, %6.6f\n",
        &[g.xsize, g.ysize, g.zsize],
    ));
    let kind = match m.kind {
        types::FLOAT_COMPLEX | types::RGB => "UNKNOWN",
        kind => type_name(kind),
    };
    text.extend(format!("     data type: {kind} ({})\n\n", m.kind).bytes());
    text.extend(ras_lines(m, 4));
    text.extend(orientation_lines(p, m));
    p.put_out(&text);
    let parts = m.morph.as_deref();
    for (which, geometry) in [
        ("source", parts.map(|p| &p.image)),
        ("target", parts.map(|p| &p.atlas)),
    ] {
        p.put_out(format!("\n3D morph {which} geometry:\n").as_bytes());
        p.vg_print(
            &geometry.map_or_else(VolGeom::default, |g| g.to_vol_geom()),
            false,
        );
    }
    Ok(())
}
