// SPDX-License-Identifier: Apache-2.0 AND BSD-3-Clause
//! NRRD: a text header with the image's place, the scan's values and the gradients as 3D Slicer
//! reads them, and the voxels behind it or in a file of their own (`nii_saveNRRD`, `nii_dicom_batch.cpp`).

use std::fmt::Write as _;
use std::io;
use std::path::Path;

use larmorx_core::cfmt;

use super::super::folder::last_part;
use super::super::output::with;
use super::super::sidecar::VERSION;
use super::{Picture, store};
use crate::code::{Manufacturer, Modality};
use crate::matrix::{Mat33, determinant, inverse, mul33, nearly, rotation_part, same};
use crate::{NiftiHeader, nifti};

fn g(v: f32) -> String {
    cfmt::g(f64::from(v), 6)
}

fn vector(v: [f32; 3]) -> String {
    format!("({})", v.map(g).join(","))
}

/// The columns of a matrix as NRRD lists vectors.
fn columns(m: &Mat33) -> String {
    [0, 1, 2]
        .map(|j| vector([m[0][j], m[1][j], m[2][j]]))
        .join(" ")
}

/// The name of a voxel's type, and the least and the largest value it holds.
fn kind(datatype: i16) -> (&'static str, Option<[f64; 2]>) {
    match datatype {
        nifti::UINT8 | nifti::RGB24 => ("uint8", Some([0.0, 255.0])),
        nifti::INT16 => ("int16", Some([-32768.0, 32767.0])),
        nifti::UINT16 => ("uint16", Some([0.0, 65535.0])),
        nifti::INT32 => ("int32", Some([-2147483648.0, 2147483647.0])),
        nifti::FLOAT64 => ("double", None),
        _ => ("float", None),
    }
}

/// `path`: without ending; `at`: the file with the header.
pub(super) fn write(path: &Path, at: &Path, image: &Picture) -> io::Result<()> {
    let voxels = image.voxels(false);
    if let Some(level) = image.options.gzip {
        let raw = with(path, ".raw.gz");
        let name = last_part(raw.as_os_str());
        store(
            at,
            &[header(image, Some(name))[..].into()],
            None,
            image.options,
        )?;
        return store(&raw, &[voxels], Some(level), image.options);
    }
    store(
        at,
        &[header(image, None)[..].into(), voxels],
        None,
        image.options,
    )
}

/// `apart`: the name of the file with the voxels.
fn header(image: &Picture, apart: Option<&[u8]>) -> Vec<u8> {
    let (h, fix) = (image.header, image.fix());
    let colour = h.datatype == nifti::RGB24;
    let dims = usize::try_from(h.dim[0]).unwrap_or(0).min(7);
    let (kind, range) = kind(h.datatype);
    let made_by = if fix {
        let own = env!("CARGO_PKG_VERSION");
        format!("larmorx {own} (dcm2niix {VERSION})")
    } else {
        format!("dcm2niix {VERSION}")
    };
    // (Writing to a `String` cannot fail.)
    let mut out = String::new();
    let _ = write!(
        out,
        "NRRD0005\n# Complete NRRD file format specification at:\n# http://teem.sourceforge.net/nrrd/format.html\n\
         # {made_by} NRRD export transforms by Tashrif Billah\n\
         type: {kind}\ndimension: {}\nspace: right-anterior-superior\nsizes:{}",
        dims + usize::from(colour),
        if colour { " 3" } else { "" },
    );
    for n in &h.dim[1..=dims] {
        let _ = write!(out, " {n}");
    }
    out += "\n";
    let thick = image.dicom.z_thick;
    if thick > 0.0 && dims >= 3 {
        // (One for each axis: the original forgets the colours'.)
        let first = if colour && fix { " NaN" } else { "" };
        let rest = " NaN".repeat(dims - 3);
        let _ = writeln!(out, "thicknesses:{first} NaN NaN {}{rest}", g(thick));
    }
    out += "endian: little\n";
    let mut text = out.into_bytes();
    if let Some(name) = apart {
        text.extend(b"encoding: gzip\ndata file: ");
        text.extend(name);
        text.push(b'\n');
    } else {
        text.extend(b"encoding: raw\n");
    }
    let mut out = String::new();
    let m = [h.srow_x, h.srow_y, h.srow_z];
    let turn = m.map(|row| [row[0], row[1], row[2]]);
    let first = if colour { " none" } else { "" };
    let more = dims.saturating_sub(3);
    let _ = writeln!(
        out,
        "space units: \"mm\" \"mm\" \"mm\"\nspace origin: {}\nspace directions:{first} {}{}\n\
         centerings:{first} cell cell cell{}\nkinds:{}{}{}",
        vector(m.map(|row| row[3])),
        columns(&turn),
        " none".repeat(more),
        if more > 0 { " ???" } else { "" },
        if colour { " RGB-color" } else { "" },
        " space".repeat(dims.min(3)),
        " list".repeat(more),
    );
    if let Some(range) = range.filter(|_| !same(h.scl_inter, 0.0) || !same(h.scl_slope, 1.0)) {
        let ends = range.map(|v| v * f64::from(h.scl_slope) + f64::from(h.scl_inter));
        let [least, most] = ends.map(|v| cfmt::pad(&cfmt::f(v, 8), 8));
        let _ = writeln!(out, "oldmin: {least}\noldmax: {most}");
    }
    text.extend(out.bytes());
    scan(image, &mut text);
    if dims > 3 && !image.directions.is_empty() {
        text.extend(gradients(image).bytes());
    }
    text.push(b'\n');
    text
}

/// What the scan was, as 3D Slicer's own converter tells it.
fn scan(image: &Picture, out: &mut Vec<u8>) {
    let d = image.dicom;
    let mut tell = |key: &str, value: &[u8]| {
        for part in [b"DICOM_", key.as_bytes(), b":=", value, b"\n"] {
            out.extend(part);
        }
    };
    match d.modality {
        Modality::Mr => tell("0008_0060_Modality", b"MR"),
        Modality::Ct => tell("0008_0060_Modality", b"CT"),
        _ => {}
    }
    let maker = match d.manufacturer {
        Manufacturer::Siemens => "SIEMENS",
        Manufacturer::Philips => "Philips Medical Systems",
        Manufacturer::Ge => "GE MEDICAL SYSTEMS",
        _ => "",
    };
    let above = |v: f32| if v > 0.0 { g(v) } else { String::new() };
    let te = above(d.te);
    let (echo, exposure) = if d.is_x_ray { ("", &*te) } else { (&*te, "") };
    for (key, value) in [
        ("0008_0070_Manufacturer", maker.as_bytes()),
        (
            "0008_1090_ManufacturerModelName",
            d.manufacturers_model_name.as_bytes(),
        ),
        ("0018_0022_ScanOptions", d.scan_options.as_bytes()),
        (
            "0018_0023_MRAcquisitionType",
            if d.is_2d_acq { b"2D" } else { b"" },
        ),
        (
            "0018_0023_MRAcquisitionType",
            if d.is_3d_acq { b"3D" } else { b"" },
        ),
        ("0018_0080_RepetitionTime", above(d.tr).as_bytes()),
        ("0018_0081_EchoTime", echo.as_bytes()),
        ("0018_1152_XRayExposure", exposure.as_bytes()),
        (
            "0018_0083_NumberOfAverages",
            above(d.number_of_averages).as_bytes(),
        ),
        (
            "0018_0087_MagneticFieldStrength",
            above(d.field_strength).as_bytes(),
        ),
        ("0018_1020_SoftwareVersions", d.software_versions.as_bytes()),
        ("0018_1314_FlipAngle", above(d.flip_angle).as_bytes()),
    ] {
        if !value.is_empty() {
            tell(key, value);
        }
    }
}

/// The frame the gradients are measured in as the original writes it: the rows of the matrix over the
/// voxel's size.
fn frame_by_rows(h: &NiftiHeader) -> Mat33 {
    let scale = [0, 1, 2].map(|i| [0, 1, 2].map(|j| if i == j { h.pixdim[i + 1] } else { 0.0 }));
    mul33(&inverse(&scale), &rotation_part(&h.sform()))
}

/// The directions of the image's axes in the scanner. FSL's first axis runs the other way in an image of
/// right-handed axes, and the gradients are FSL's.
fn frame(h: &NiftiHeader) -> Mat33 {
    let m = rotation_part(&h.sform());
    let mut size = [0, 1, 2].map(|j| (m[0][j].powi(2) + m[1][j].powi(2) + m[2][j].powi(2)).sqrt());
    size.iter_mut()
        .filter(|s| **s <= 0.0)
        .for_each(|s| *s = 1.0);
    if determinant(&m) > 0.0 {
        size[0] = -size[0];
    }
    m.map(|row| [0, 1, 2].map(|j| row[j] / size[j]))
}

/// Whether the original's frame is the right one.
pub(in crate::series) fn frame_holds(h: &NiftiHeader) -> bool {
    let (a, b) = (frame_by_rows(h), frame(h));
    let pairs = a.iter().flatten().zip(b.iter().flatten());
    pairs.into_iter().all(|(a, b)| nearly(*a, *b))
}

/// The frame the gradients are measured in, the largest b-value and each volume's direction, its length
/// the root of its share of it.
fn gradients(image: &Picture) -> String {
    let frame = if image.fix() && !frame_holds(image.header) {
        frame(image.header)
    } else {
        frame_by_rows(image.header)
    };
    let mut out = format!("measurement frame: {}\nmodality:=DWMRI\n", columns(&frame));
    let most = image
        .directions
        .iter()
        .fold(0.0, |m, v| if v[0] > m { v[0] } else { m });
    let _ = writeln!(out, "DWMRI_b-value:={}", g(most));
    let least = if image.dicom.manufacturer == Manufacturer::Siemens {
        50.0
    } else {
        6.0
    };
    for (i, v) in image.directions.iter().enumerate() {
        let _ = write!(out, "DWMRI_gradient_{i:04}:=");
        let _ = if v[0] > least && v[1..].iter().all(|&x| nearly(0.0, x)) {
            if nearly(most, v[0]) {
                writeln!(out, "isotropic")
            } else {
                writeln!(out, "isotropic b={}", g(v[0]))
            }
        } else {
            let share = if most > 0.0 {
                (v[0] / most).sqrt()
            } else {
                0.0
            };
            let line = [1, 2, 3].map(|k| cfmt::g(f64::from(share * v[k]), 17));
            writeln!(out, "{}", line.join(" "))
        };
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The frame's columns are the image's axes in the scanner, whatever the voxels' sizes; the first one is
    /// turned round where they are right-handed, as FSL's gradients are.
    #[test]
    fn the_frame_of_an_oblique_image() {
        let turn = [[0.8, -0.6, 0.0], [0.6, 0.8, 0.0], [0.0, 0.0, 1.0]];
        let size = [2.0, 3.0, 4.0];
        for (first, holds) in [(-1.0, false), (1.0, false)] {
            let row = |i: usize| {
                let m: [f32; 3] = turn[i];
                [m[0] * size[0] * first, m[1] * size[1], m[2] * size[2], 7.0]
            };
            let h = NiftiHeader {
                pixdim: [1.0, size[0], size[1], size[2], 1.0, 0.0, 0.0, 0.0],
                srow_x: row(0),
                srow_y: row(1),
                srow_z: row(2),
                ..NiftiHeader::default()
            };
            assert_eq!(frame_holds(&h), holds);
            let found = frame(&h);
            for i in 0..3 {
                // (Left-handed: the axes themselves; right-handed: the first one turned back.)
                let want = [-turn[i][0], turn[i][1], turn[i][2]];
                for j in 0..3 {
                    assert!((found[i][j] - want[j]).abs() < 1e-6, "{found:?}");
                }
            }
        }
        let straight = NiftiHeader {
            pixdim: [1.0, 2.0, 3.0, 4.0, 1.0, 0.0, 0.0, 0.0],
            srow_x: [-2.0, 0.0, 0.0, 0.0],
            srow_y: [0.0, 3.0, 0.0, 0.0],
            srow_z: [0.0, 0.0, 4.0, 0.0],
            ..NiftiHeader::default()
        };
        assert!(frame_holds(&straight));
    }
}
