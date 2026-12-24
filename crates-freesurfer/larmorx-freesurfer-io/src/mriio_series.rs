// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! Volumes from the images of a DICOM series (`utils/mriio.cpp`): `niiReadFromMriFsStruct`
//! ([`volume`]) and the part of `mri_read` that calls it ([`read_series`]).
//!
//! A series can give several images (the echoes, phases or scales of one enhanced file, or files
//! that `m=n` keeps apart): a program that reads "the" volume gets the last one; `mri_convert`
//! alone takes them all ([`crate::mriio::mri_read_several`]).
//!
//! Defects (`docs/findings/freesurfer-dicom-series.md`): FS-2105 (the last of several images), FS-2116 (an
//! image FreeSurfer cannot hold among several), FS-2118 (an inversion time of -1), FS-2119 (the
//! axes of Philips' gradients), FS-2120 (`--no-rescale-dicom`), FS-2121 (`--bvec-scanner`).

use std::io::Write;
use std::path::Path;

use larmorx_core::cfmt;
use larmorx_core::defects::{FS_2105, FS_2116, FS_2118, FS_2119, FS_2120, FS_2121};
use larmorx_dcm2niix::Manufacturer;
use larmorx_freesurfer_core::fsenv::{BVEC_SPACE_SCANNER, BVEC_SPACE_VOXEL};
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::{self, ERROR_BADFILE, ERROR_UNSUPPORTED, Fatal, NO_ERROR};
use larmorx_freesurfer_core::matrix::{MATRIX_REAL, matrix_alloc};
use larmorx_freesurfer_core::run::Environment;
use larmorx_freesurfer_core::sse;
use larmorx_freesurfer_mri::mri::{self, MRI_FLOAT, MRI_INT, MRI_SHORT, MRI_UCHAR, MRI_USHRT, Mri};

use crate::dicomread::niix::Given;
use crate::dicomread::object::Reader;
use crate::dti::dti_bvec_change_space;
use crate::mriio_nifti::{
    DT_DOUBLE, DT_FLOAT, DT_INT8, DT_SIGNED_INT, DT_SIGNED_SHORT, DT_UINT16, DT_UINT32,
    DT_UNSIGNED_CHAR, NiftiHdr, apply_units, extents, ico7, nifti_qform_to_mri, nifti_sform_to_mri,
    nii_print_hdr, no_form_guess, scaled_size, scaled_values, slice_code_refused, units,
};

/// The images of the series of the DICOM file `fname`, in the order dcm2niix makes them; an image
/// FreeSurfer has no volume for is `None`. `siemens`: the file is Siemens' own
/// (`SIEMENS_DICOM_FILE`).
#[allow(clippy::too_many_arguments)]
pub fn read_series(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    env: &Environment,
    dir: Option<&Path>,
    fname: &str,
    siemens: bool,
) -> Result<Vec<Option<Mri>>, Fatal> {
    let kind = if siemens {
        "SIEMENS_DICOM_FILE"
    } else {
        "DICOM_FILE"
    };
    let _ = writeln!(out, "mriio.cpp: starting DICOMRead3({kind})");
    let images = Reader::new(g, out, err, env, dir).read_series(fname)?;
    let mut volumes = Vec::new();
    for image in images.unwrap_or_default() {
        let mut m = volume(g, out, err, env, image)?;
        // An unknown inversion time is -1 there.
        if let Some(m) = m.as_mut().filter(|m| m.ti < 0.0) {
            if siemens {
                g.notices
                    .add(&FS_2118, "a Siemens series that tells no inversion time");
            }
            if !siemens || g.notices.fix() {
                m.ti = 0.0;
            }
        }
        volumes.push(m);
    }
    if volumes.len() > 1 && volumes.iter().any(Option::is_none) {
        g.notices.add(
            &FS_2116,
            "one of several images of a DICOM series is of a kind FreeSurfer's volumes do not hold",
        );
        if g.notices.fix() {
            volumes.retain(Option::is_some);
        }
    }
    Ok(volumes)
}

/// The volume a program that asks for one gets: the last.
pub fn last(g: &mut Globals, mut volumes: Vec<Option<Mri>>, fname: &str) -> Option<Mri> {
    if volumes.len() > 1 {
        g.notices.add(
            &FS_2105,
            format!(
                "{fname}: its series gives {} images, of which this program reads the last (mri_convert writes them all)",
                volumes.len()
            ),
        );
    }
    volumes.pop().flatten()
}

/// `niiReadFromMriFsStruct(mrifsStruct, ascalefactors)`: a volume of an image dcm2niix made.
fn volume(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    env: &Environment,
    image: Given,
) -> Result<Option<Mri>, Fatal> {
    const WHO: &str = "niiReadFromMriFsStruct";
    let mut h = NiftiHdr(image.header.to_bytes());
    let refused = |g: &mut Globals, err: &mut dyn Write, code: i32, what: String| {
        log::error_printf(g, err, code, &format!("{WHO}(): {what}"));
        Ok(None)
    };
    if !(1..=7).contains(&h.dim(0)) {
        // (FreeSurfer turns the header's bytes round and looks again: no number from 1 to 7 there)
        let n = h.dim(0).swap_bytes();
        return refused(
            g,
            err,
            ERROR_BADFILE,
            format!("bad number of dimensions ({n})"),
        );
    }
    if h.magic() != b"n+1\0" {
        return refused(g, err, ERROR_BADFILE, "bad magic number".into());
    }
    if h.dim(0) > 5 {
        let what = format!("{} dimensions; unsupported", h.dim(0));
        return refused(g, err, ERROR_UNSUPPORTED, what);
    }
    let dt = h.datatype();
    if dt == 0 {
        let what = "unknown or no data type; bailing out".into();
        return refused(g, err, ERROR_UNSUPPORTED, what);
    }
    if h.dim(4) == 0 {
        let _ = out.write_all(b"WARNING: hdr->dim[4] = 0 (nframes), setting to 1\n");
        h.set_i16(48, 1);
    }
    let (space, time) = units(&h);
    let Some(space) = space else {
        let what = format!("unknown space units {}", h.xyzt_units() & 0x07);
        return refused(g, err, ERROR_BADFILE, what);
    };
    if time.is_none() && h.dim(4) > 1 {
        let _ = writeln!(
            out,
            "WARNING: niiRead(): unknown time units {}",
            h.xyzt_units() & 0x38
        );
    }
    if slice_code_refused(&h) {
        let what = format!("unsupported slice timing pattern {}", h.slice_code());
        return refused(g, err, ERROR_UNSUPPORTED, what);
    }
    let mut frames = if h.dim(0) < 4 { 1 } else { i32::from(h.dim(4)) };
    if h.dim(0) > 4 && h.dim(5) > 0 {
        frames = frames.wrapping_mul(i32::from(h.dim(5)));
    }
    if g.gdiag_no > 0 {
        let dims = [0, 1, 2, 3, 4, 5].map(|i| h.dim(i).to_string()).join(" ");
        let _ = writeln!(out, "{WHO}(): hdr->dim {dims}");
    }

    let (slope, inter) = (h.scl_slope(), h.scl_inter());
    let mut rescale = slope != 0.0 && !(slope == 1.0 && inter == 0.0);
    if rescale {
        let _ = writeln!(
            out,
            "\nRescale Slope (scl_slope) = {}, Rescale Intercept (scl_inter) = {}\nVoxel values need to be scaled!",
            cfmt::f(f64::from(slope), 6),
            cfmt::f(f64::from(inter), 6)
        );
        if env.get("NII_RESCALE_OFF").is_some() {
            let _ = out.write_all(
                b"Environment Variable NII_RESCALE_OFF set. Turn off voxel values scaling ...\n\n",
            );
            rescale = false;
        } else if env.get("FS_RESCALE_DICOM").is_some_and(|v| v == "0") {
            g.notices.add(
                &FS_2120,
                "--no-rescale-dicom (FS_RESCALE_DICOM is 0) and a series that tells a scale",
            );
            if g.notices.fix() {
                let _ = out.write_all(
                    b"FS_RESCALE_DICOM is 0 (--no-rescale-dicom): the voxel values stay as they are\n\n",
                );
                rescale = false;
            }
        }
    }
    let scaled = rescale || !image.scales.is_empty();
    let mtype = if scaled {
        let known = [
            DT_UNSIGNED_CHAR,
            DT_SIGNED_SHORT,
            DT_SIGNED_INT,
            DT_UINT32,
            DT_FLOAT,
            DT_DOUBLE,
            DT_INT8,
            DT_UINT16,
        ];
        known.contains(&dt).then_some(MRI_FLOAT)
    } else {
        match dt {
            DT_UNSIGNED_CHAR => Some(MRI_UCHAR),
            DT_SIGNED_SHORT => Some(MRI_SHORT),
            DT_UINT16 => Some(MRI_USHRT),
            DT_SIGNED_INT | DT_UINT32 => Some(MRI_INT),
            DT_FLOAT | DT_DOUBLE => Some(MRI_FLOAT),
            _ => None,
        }
    };
    let Some(mtype) = mtype else {
        let sign = if scaled { "!=" } else { "=" };
        let what = format!("unsupported datatype {dt} (with scl_slope {sign} 0)");
        return refused(g, err, ERROR_UNSUPPORTED, what);
    };
    if !scaled && dt == DT_UINT16 {
        let _ = err.write_all(b"INFO: This is an unsigned short.\n");
    }
    if !scaled && dt == DT_DOUBLE {
        let _ = writeln!(
            out,
            "{WHO}(): detected input as 64 bit double, reading in as 32 bit float"
        );
    }

    let (cols, rows, slices) = extents(g, WHO, &h, false);
    let mut m = mri::mri_alloc_sequence(g, out, err, cols, rows, slices, mtype, frames)?;
    m.fname_post_fixes = image.endings;
    m.len_fname_post_fixes = 256;
    m.vg.xsize = h.pixdim(1);
    m.vg.ysize = h.pixdim(2);
    m.vg.zsize = h.pixdim(3);
    m.tr = h.pixdim(4);
    let d = &image.first;
    m.te = d.te;
    m.ti = d.ti;
    m.flip_angle = std::f64::consts::PI * f64::from(d.flip_angle) / 180.0;
    m.field_strength = d.field_strength;
    m.pedir = match d.phase_encoding_rc {
        b'R' => Some(b"ROW".to_vec()),
        b'C' => Some(b"COL".to_vec()),
        _ => None,
    };
    if let Some(gradients) = image.gradients.filter(|g| !g.volumes.is_empty()) {
        let philips = d.manufacturer == Manufacturer::Philips;
        let _ = writeln!(out, "IsDWI = 1, IsPhilipsDWI = {}", i32::from(philips));
        let n = gradients.volumes.len() as i32;
        let mut values = matrix_alloc(g, out, err, n, 1, MATRIX_REAL)?;
        let mut directions = matrix_alloc(g, out, err, n, 3, MATRIX_REAL)?;
        for (i, v) in (1..).zip(&gradients.volumes) {
            if let Some(values) = &mut values {
                values.set_relt(i, 1, v[0]);
            }
            for (k, &x) in (1..).zip(&v[1..]) {
                if let Some(directions) = &mut directions {
                    directions.set_relt(i, k, x);
                }
            }
        }
        (m.bvals, m.bvecs) = (values, directions);
        m.bvec_space = BVEC_SPACE_VOXEL;
        if philips {
            // dcm2niix turned them into the image's axes, as every other maker's.
            g.notices
                .add(&FS_2119, "the gradient directions of a Philips series");
            if g.notices.reproduce() {
                m.bvec_space = BVEC_SPACE_SCANNER;
            }
        }
    }

    let info = |err: &mut dyn Write, form: &str, code: i16| {
        let _ = writeln!(
            err,
            "INFO: {WHO}() using NIfTI-1 {form} ({form}_code={code})"
        );
    };
    if h.sform_code() != 0 {
        info(err, "sform", h.sform_code());
        if nifti_sform_to_mri(g, out, err, &mut m, &h, None)? != NO_ERROR {
            return Ok(None);
        }
        m.vg.ras_good_flag = 1;
    } else if h.qform_code() != 0 {
        info(err, "qform", h.qform_code());
        nifti_qform_to_mri(&mut m, &h);
        m.vg.ras_good_flag = 1;
    } else {
        let _ = err.write_all(
            b"WARNING: neither NIfTI-1 qform or sform are valid\nWARNING: your volume will probably be incorrectly oriented\n",
        );
        no_form_guess(&mut m);
    }
    apply_units(&mut m, space, time.unwrap_or(0.0), true);
    if m.bvecs.is_some() && env.get("FS_DESIRED_BVEC_SPACE").is_some_and(|v| v == "1") {
        g.notices.add(
            &FS_2121,
            "--bvec-scanner (FS_DESIRED_BVEC_SPACE is 1) and a diffusion series",
        );
        if g.notices.fix() {
            dti_bvec_change_space(g, out, err, &mut m, BVEC_SPACE_SCANNER)?;
        }
    }
    if g.gdiag_no > 0 {
        let _ = out.write_all(b"nifti header ---------------------------------\n");
        nii_print_hdr(g, out, &h);
        let _ = out.write_all(b"-----------------------------------------\n");
    }

    let scale = rescale.then_some((slope, inter));
    if rescale {
        let _ = writeln!(
            out,
            "Voxel values scaling (nifti datatype={dt} => MRI_FLOAT) ... (Set environment variable 'NII_RESCALE_OFF' to turn off scaling)\n"
        );
    }
    if scaled || dt == DT_DOUBLE {
        fill_scaled(&mut m, dt, &image.voxels, &image.scales, scale);
    } else if let Some(chunk) = &mut m.chunk {
        if chunk.len() == image.voxels.len() {
            *chunk = image.voxels;
        } else {
            let n = chunk.len().min(image.voxels.len());
            chunk[..n].copy_from_slice(&image.voxels[..n]);
        }
    }
    if cols.wrapping_mul(rows).wrapping_mul(slices) == 163_842 {
        return ico7(g, out, err, m);
    }
    Ok(Some(m))
}

/// The voxels as `float`s: each divided by its slice's factor in `scales` (empty: none), then
/// `slope * value + intercept`.
fn fill_scaled(m: &mut Mri, dt: i16, voxels: &[u8], scales: &[f32], scale: Option<(f32, f32)>) {
    let [cols, rows] = [m.vg.width, m.vg.height].map(|n| n.max(0) as usize);
    let slice = cols * rows;
    let Some(chunk) = m.chunk.as_mut().filter(|_| slice > 0) else {
        return;
    };
    let mut values = vec![0f32; cols];
    let from = voxels.chunks_exact(cols * scaled_size(dt));
    let to = chunk.chunks_exact_mut(cols * 4);
    for (row, (from, to)) in from.zip(to).enumerate() {
        scaled_values(dt, from, &mut values, true);
        if !scales.is_empty() {
            let factor = scales.get(row / rows).copied().unwrap_or(1.0);
            for v in &mut values {
                *v = sse::div(*v, factor);
            }
        }
        if let Some((slope, inter)) = scale {
            for v in &mut values {
                *v = sse::add(sse::mul(*v, slope), inter);
            }
        }
        for (to, v) in to.as_chunks_mut::<4>().0.iter_mut().zip(&values) {
            *to = v.to_le_bytes();
        }
    }
}
