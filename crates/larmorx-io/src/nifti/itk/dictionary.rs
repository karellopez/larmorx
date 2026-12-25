// SPDX-License-Identifier: Apache-2.0
//! The metadata dictionary ITK 5.4.5 makes of a NIfTI-1 or Analyze header
//! (`NiftiImageIO::SetImageIOMetadataFromNIfTI`, after nifti_clib's `nifti_convert_nhdr2nim`):
//! every field as text, which ITK's MetaImage and NRRD writers put into their headers when an
//! ANTs program writes the image it read. Ported from ITK v5.4.5 (Apache-2.0) and nifti_clib
//! (public domain); see `PROVENANCE.md`.

use larmorx_core::cfmt::ostream;

use super::super::header::NiftiHeader;
use super::is_nifti;
use crate::itk_image::{Dictionary, Value};

fn transform_name(code: i32) -> &'static str {
    match code {
        1 => "NIFTI_XFORM_SCANNER_ANAT",
        2 => "NIFTI_XFORM_ALIGNED_ANAT",
        3 => "NIFTI_XFORM_TALAIRACH",
        4 => "NIFTI_XFORM_MNI_152",
        _ => "NIFTI_XFORM_UNKNOWN",
    }
}

/// Bytes up to the first NUL, at most `max` of them.
pub(super) fn c_string(bytes: &[u8], max: usize) -> Vec<u8> {
    let bytes = &bytes[..max.min(bytes.len())];
    let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    bytes[..end].to_vec()
}

/// The dictionary of an image read from a file with the header `h` (as stored).
pub(super) fn of_header(h: &NiftiHeader) -> Dictionary {
    let nifti = is_nifti(&h.magic);
    let one_file = nifti && h.magic[1] == b'+';
    // nifti_clib keeps every number in float; non-finite ones become 0 (`FIXED_FLOAT`).
    let plain = |v: f64| ostream(f64::from(v as f32));
    let number = |v: f64| {
        let v = v as f32;
        ostream(f64::from(if v.is_finite() { v } else { 0.0 }))
    };
    let only_nifti = |v: f64| if nifti { number(v) } else { "0".to_owned() };
    let int = |v: i64| if nifti { v.to_string() } else { "0".to_owned() };

    let ndim = h.dim[0].clamp(0, 7) as usize;
    let mut dim = h.dim;
    let mut pixdim = h.pixdim.map(|p| p as f32);
    for i in 1..8 {
        if i <= ndim {
            if i > 1 && dim[i] <= 0 {
                dim[i] = 1;
            }
            if pixdim[i] == 0.0 || !pixdim[i].is_finite() {
                pixdim[i] = 1.0;
            }
        } else if dim[i] != 0 {
            dim[i] = 1;
        }
    }
    // `nim->pixdim[0]` is never set.
    pixdim[0] = 0.0;
    let qform = if nifti { h.qform_code.max(0) } else { 0 };
    let sform = if nifti { h.sform_code.max(0) } else { 0 };
    let offset = {
        let o = h.vox_offset as i64;
        if one_file { o.max(348) } else { o }
    };

    let mut d = Dictionary::new();
    d.text("ITK_sform_corrected", "NO");
    d.text(
        "nifti_type",
        match (nifti, one_file) {
            (false, _) => "0",
            (_, true) => "1",
            _ => "2",
        },
    );
    d.text("dim_info", int(i64::from(h.dim_info & 0x3f)));
    for (i, v) in dim.iter().enumerate() {
        d.text(format!("dim[{i}]"), v.to_string());
    }
    d.text("intent_p1", only_nifti(h.intent_p1));
    d.text("intent_p2", only_nifti(h.intent_p2));
    d.text("intent_p3", only_nifti(h.intent_p3));
    d.text("intent_code", int(i64::from(h.intent_code)));
    d.text("datatype", h.datatype.to_string());
    d.text("bitpix", bits(h.datatype).to_string());
    d.text("slice_start", int(h.slice_start));
    for (i, v) in pixdim.iter().enumerate() {
        d.text(format!("pixdim[{i}]"), ostream(f64::from(*v)));
    }
    d.text("vox_offset", offset.to_string());
    d.text("scl_slope", only_nifti(h.scl_slope));
    d.text("scl_inter", only_nifti(h.scl_inter));
    d.text("slice_end", int(h.slice_end));
    d.text("slice_code", int(i64::from(h.slice_code)));
    d.text("xyzt_units", int(i64::from(h.xyzt_units & 0x3f)));
    d.text("cal_max", number(h.cal_max));
    d.text("cal_min", number(h.cal_min));
    d.text("slice_duration", only_nifti(h.slice_duration));
    d.text("toffset", only_nifti(h.toffset));
    d.text("descrip", c_string(&h.descrip, 79));
    d.text("aux_file", c_string(&h.aux_file, 23));
    d.text("qform_code", qform.to_string());
    d.text("qform_code_name", transform_name(qform));
    d.text("sform_code", sform.to_string());
    d.text("sform_code_name", transform_name(sform));
    let q = |v: f64| if qform > 0 { number(v) } else { "0".to_owned() };
    d.text("quatern_b", q(h.quatern_b));
    d.text("quatern_c", q(h.quatern_c));
    d.text("quatern_d", q(h.quatern_d));
    d.text("qoffset_x", q(h.qoffset_x));
    d.text("qoffset_y", q(h.qoffset_y));
    d.text("qoffset_z", q(h.qoffset_z));
    let row = |r: &[f64; 4]| {
        r.map(|v| if sform > 0 { plain(v) } else { "0".to_owned() })
            .join(" ")
    };
    d.text("srow_x", row(&h.srow_x));
    d.text("srow_y", row(&h.srow_y));
    d.text("srow_z", row(&h.srow_z));
    d.text(
        "intent_name",
        if nifti {
            c_string(&h.intent_name, 15)
        } else {
            Vec::new()
        },
    );
    let qfac = match qform {
        0 => 0.0,
        _ if h.pixdim[0] < 0.0 => -1.0,
        _ => 1.0,
    };
    d.set("qfac", Value::Float(qfac));
    d.set("qto_xyz", Value::Other("N3itk6MatrixIfLj4ELj4EEE"));
    d.text("ITK_FileNotes", c_string(&h.descrip, 79));
    d
}

/// `8 · nbyper` of a NIfTI data type (`nifti_datatype_sizes`).
fn bits(datatype: i16) -> i32 {
    match datatype {
        2 | 256 => 8,
        4 | 512 => 16,
        8 | 16 | 768 => 32,
        128 => 24,
        2304 => 32,
        32 | 64 | 1024 | 1280 => 64,
        1536 | 1792 => 128,
        2048 => 256,
        _ => 0,
    }
}
