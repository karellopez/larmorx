// SPDX-License-Identifier: Apache-2.0 AND BSD-3-Clause
//! The NIfTI header of a file or a series: its type, size and place (`headerDcm2Nii`,
//! `headerDcm2Nii2`, `headerDcm2NiiSForm`, `verify_slice_dir`, `setQSForm` of `nii_dicom.cpp`).

use larmorx_core::cfmt;
use larmorx_core::defects::{self, Notices};

use crate::code::{Manufacturer, Modality, SLICE_ORDER_UNKNOWN};
use crate::matrix::{self as mat, Mat44};
use crate::message::{Messages, text};
use crate::nifti::{self, NiftiHeader};
use crate::{DicomHeader, Prefs, tags};

/// The slices' direction of a mosaic whose third axis had to be turned: gradients follow it.
pub const MOSAIC_NEGATIVE_DETERMINANT: i32 = 4;

/// The direction of the slices of `h` (1 sagittal, 2 coronal, 3 axial, negative where they run
/// against the third axis of `m`, which is then turned; 0 for a single slice), from the
/// positions of the first file `d` and the last one `last`.
fn slice_direction(
    d: &DicomHeader,
    last: &DicomHeader,
    slices: i32,
    m: &mut Mat44,
    verbose: bool,
    log: &mut Messages,
) -> i32 {
    if slices < 2 {
        return 0;
    }
    let [x, y, z] = [m[0][2].abs(), m[1][2].abs(), m[2][2].abs()];
    let mut axis = 1;
    if y >= x && y >= z {
        axis = 2;
    }
    if z >= x && z >= y {
        axis = 3;
    }
    let first = d.patient_position[axis];
    let mut position = f32::NAN;
    for other in [last.patient_position[axis], d.patient_position_last[axis]] {
        if position.is_nan() && !other.is_nan() && !mat::same(other, first) {
            position = other;
        }
    }
    for other in [d.stack_offcentre[axis], d.last_scan_loc] {
        if position.is_nan() {
            position = other;
        }
    }
    let end = mat::times_point([0.0, 0.0, (f64::from(slices) - 1.0) as f32, 1.0], m)[axis - 1];
    let start = m[axis - 1][3];
    let against = if position.is_nan() {
        let o = &d.orient;
        let normal = mat::cross([o[1], o[2], o[3]], [o[4], o[5], o[6]]);
        if verbose {
            log.warning(text![
                "Unable to determine slice direction: please check whether slices are flipped",
                if d.is_derived {
                    " (derived image)\n"
                } else {
                    "\n"
                }
            ]);
        }
        normal[0] + normal[1] + normal[2] < 0.0
    } else {
        (position > start) != (end > start)
    };
    if !against {
        return axis as i32;
    }
    for row in m.iter_mut() {
        row[2] = -row[2];
    }
    -(axis as i32)
}

/// Writes a voxel-to-world matrix into the header, as rows and as a quaternion.
pub(crate) fn set_matrix(
    h: &mut NiftiHeader,
    m: &Mat44,
    verbose: bool,
    prefs: &Prefs,
    log: &mut Messages,
) {
    let mut m = *m;
    if m.iter().flatten().any(|v| v.is_nan()) {
        h.session_error = nifti::BAD_MATRIX;
        if verbose {
            log.warning(text![
                "Bogus spatial matrix (perhaps non-spatial image): inspect spatial orientation\n"
            ]);
        }
        m = [
            [1.0, 0.0, 0.0, 0.0],
            [0.0, -1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
            [0.0, 0.0, 0.0, 1.0],
        ];
    }
    h.sform_code = i16::from(h.session_error != nifti::BAD_MATRIX); // the scanner's space
    h.qform_code = h.sform_code;
    [h.srow_x, h.srow_y, h.srow_z] = [m[0], m[1], m[2]];
    let ([b, c, d], sign) = mat::quaternion(&m, prefs.freesurfer);
    (h.quatern_b, h.quatern_c, h.quatern_d) = (b, c, d);
    (h.qoffset_x, h.qoffset_y, h.qoffset_z) = (m[0][3], m[1][3], m[2][3]);
    h.pixdim[0] = sign;
}

/// The voxel-to-world matrix and the slices' direction.
fn matrix_of(
    d: &DicomHeader,
    last: &DicomHeader,
    h: &NiftiHeader,
    verbose: bool,
    log: &mut Messages,
) -> (Mat44, i32) {
    let mut m = mat::from_dicom(&d.orient, &d.patient_position, &d.xyz_mm);
    if d.is_segami_oasis {
        // Its positions are not DICOM's: the image is centred.
        m = [
            [-h.pixdim[1], 0.0, 0.0, 0.0],
            [0.0, -h.pixdim[2], 0.0, 0.0],
            [0.0, 0.0, h.pixdim[3], 0.0],
            [0.0, 0.0, 0.0, 1.0],
        ];
        let centre = [1, 2, 3].map(|i| (f32::from(h.dim[i]) + 1.0) / 2.0);
        let origin = mat::times_point([centre[0], centre[1], centre[2], 1.0], &m);
        for i in 0..3 {
            m[i][3] = -origin[i];
        }
        if verbose {
            log.warning(text![
                "Segami coordinates defy DICOM convention, please check orientation\n"
            ]);
        }
        return (m, 0);
    }
    let mosaic = d.manufacturer == Manufacturer::Siemens && d.csa.mosaic_slices > 1;
    let mut direction = 0;
    if mosaic {
        // DICOM's position is the whole mosaic's corner.
        let tiles = f64::from(d.csa.mosaic_slices).sqrt().ceil();
        let shift = |n: i32| (f64::from(n) - f64::from(n) / tiles) / 2.0;
        let (x, y) = (shift(d.xyz_dim[1]), shift(d.xyz_dim[2]));
        for row in m.iter_mut().take(3) {
            row[3] = (f64::from(row[0]) * x + f64::from(row[1]) * y + f64::from(row[3])) as f32;
        }
    } else {
        direction = slice_direction(d, last, i32::from(h.dim[3]), &mut m, verbose, log);
    }
    for row in m.iter_mut().take(2) {
        *row = row.map(|v| -v); // DICOM's left and posterior to NIfTI's right and anterior
    }
    if mosaic {
        let (o, n) = (&d.orient, &d.csa.slice_norm_v);
        if mat::determinant(&[1, 2, 3].map(|i| [o[i], o[i + 3], n[i]])) < 0.0 {
            // Siemens' sagittal slices run right to left: their order stays, the matrix says it.
            direction = MOSAIC_NEGATIVE_DETERMINANT;
            m = mat::mul44(
                &m,
                &[
                    [1.0, 0.0, 0.0, 0.0],
                    [0.0, 1.0, 0.0, 0.0],
                    [0.0, 0.0, -1.0, 0.0],
                    [0.0, 0.0, 0.0, 1.0],
                ],
            );
        }
    }
    (m, direction)
}

/// Sets the place of an image from its first file `d` and its last `last`; the slices' direction.
pub(crate) fn set_place(
    d: &DicomHeader,
    last: &DicomHeader,
    h: &mut NiftiHeader,
    verbose: bool,
    prefs: &Prefs,
    log: &mut Messages,
) -> i32 {
    let assumed;
    let mut d = d;
    if h.dim[3] >= 2 {
        (h.sform_code, h.qform_code) = (0, 0);
        if d.orient[1..].iter().all(|&v| v == 0.0) {
            let colours = d.bits_allocated == 8
                && d.samples_per_pixel == 3
                && d.manufacturer == Manufacturer::Siemens;
            log.out(if d.is_derived || colours {
                text![
                    "Unable to determine spatial orientation: 0020,0037 missing (probably not a problem: derived image)\n"
                ]
            } else {
                text![
                    "Unable to determine spatial orientation: 0020,0037 missing (Type 1 attribute: not a valid DICOM) Series ",
                    d.series_num,
                    "\n"
                ]
            });
            assumed = DicomHeader {
                orient: [d.orient[0], 1.0, 0.0, 0.0, 0.0, 1.0, 0.0],
                ..d.clone()
            };
            d = &assumed;
        }
    }
    let (m, direction) = matrix_of(d, last, h, verbose, log);
    set_matrix(h, &m, verbose, prefs, log);
    direction
}

/// Completes the header of an image whose size is known, from its first file `d` and its last
/// `last`: the slices' order, the description, the comment, the axes' roles and the place. Gives
/// the slices' direction: 1 sagittal, 2 coronal, 3 axial, negative where the slices run against it,
/// 0 for one slice, [`MOSAIC_NEGATIVE_DETERMINANT`].
pub fn complete_header(
    d: &DicomHeader,
    last: &DicomHeader,
    h: &mut NiftiHeader,
    verbose: bool,
    prefs: &Prefs,
    log: &mut Messages,
) -> i32 {
    for order in [d.csa.slice_order, last.csa.slice_order] {
        if i32::from(h.slice_code) == SLICE_ORDER_UNKNOWN {
            h.slice_code = order as u8;
        }
    }
    let mut line = String::new();
    if d.modality == Modality::Mr {
        line = format!("TE={};", cfmt::g(f64::from(d.te), 2));
    }
    if !prefs.removes(tags::ACQUISITION_TIME) {
        line += &format!("Time={}", cfmt::f(d.acquisition_time, 3));
    }
    if d.csa.phase_encoding_direction_positive >= 0 {
        line += &format!(";phase={}", d.csa.phase_encoding_direction_positive);
    }
    match d.phase_encoding_rc {
        b'R' => h.dim_info = (3 << 4) + (1 << 2) + 2,
        b'C' => h.dim_info = (3 << 4) + (2 << 2) + 1,
        _ => {}
    }
    if d.csa.multi_band_factor > 1 {
        line += &format!(";mb={}", d.csa.multi_band_factor);
    }
    h.descrip = [0; 80];
    let kept = line.len().min(79);
    h.descrip[..kept].copy_from_slice(&line.as_bytes()[..kept]);
    let comment = d.image_comments.as_bytes();
    let kept = !prefs.removes(tags::IMAGE_COMMENTS);
    if kept && !comment.is_empty() && h.aux_file[0] == 0 {
        h.aux_file = [0; 24];
        let kept = comment.len().min(23);
        h.aux_file[..kept].copy_from_slice(&comment[..kept]);
    }
    if h.aux_file[..2] == *b"\t\0" {
        h.aux_file[0] = 0; // no comment, asked for
    }
    set_place(d, last, h, verbose, prefs, log)
}

/// The NIfTI header of one file as it is stored: a mosaic is still one slice. `None` for voxels
/// NIfTI has no type for.
pub fn file_header(
    d: &DicomHeader,
    log: &mut Messages,
    notices: &mut Notices,
) -> Option<NiftiHeader> {
    let (datatype, bits) = match (d.bits_allocated, d.samples_per_pixel) {
        (8, 3) => (nifti::RGB24, 24),
        (1 | 8, 1) => (nifti::UINT8, 8),
        (12, 1) => (nifti::INT16, 16),
        // Whole numbers of fewer than 16 bits fit the signed type, which more programs read.
        (16, 1) if d.is_signed || (1..16).contains(&d.bits_stored) => (nifti::INT16, 16),
        (16, 1) => (nifti::UINT16, 16),
        (32, n) => {
            let kind = if d.is_float {
                nifti::FLOAT32
            } else {
                nifti::INT32
            };
            (kind, 32i32.wrapping_mul(n))
        }
        (64, n) if d.is_float => (nifti::FLOAT64, 64i32.wrapping_mul(n)),
        (bits, samples) => {
            log.out(text![
                "Unsupported DICOM bit-depth ",
                bits,
                " with ",
                samples,
                " samples per pixel\n"
            ]);
            return None;
        }
    };
    let [_, x, y, z, t] = d.xyz_dim;
    if [x, y, z, t].iter().any(|&n| i16::try_from(n).is_err()) {
        notices.add(
            &defects::DCM_36,
            format!("an image of {x} x {y} x {z} x {t} voxels"),
        );
        if notices.fix() {
            log.error(text![
                "NIfTI holds at most 32767 voxels in a direction: an image of ",
                x,
                " x ",
                y,
                " x ",
                z,
                " x ",
                t,
                " voxels cannot be kept\n"
            ]);
            return None;
        }
    }
    let dim = [x, y, z, t].map(|n| n as i16);
    Some(NiftiHeader {
        datatype,
        bitpix: bits as i16,
        scl_inter: d.inten_intercept,
        scl_slope: d.inten_scale,
        vox_offset: d.image_start as f32,
        pixdim: [
            1.0,
            d.xyz_mm[1],
            d.xyz_mm[2],
            d.xyz_mm[3],
            (f64::from(d.tr) / 1000.0) as f32,
            0.0,
            0.0,
            0.0,
        ],
        dim: [
            if dim[3] < 2 { 3 } else { 4 },
            dim[0],
            dim[1],
            dim[2],
            dim[3],
            1,
            1,
            1,
        ],
        srow_x: [-1.0, 0.0, 0.0, f32::from(dim[0]) / 2.0],
        srow_y: [0.0, 0.0, 1.0, -(f32::from(dim[2]) / 2.0)],
        srow_z: [0.0, -1.0, 0.0, f32::from(dim[1]) / 2.0],
        slice_code: d.csa.slice_order as u8,
        ..NiftiHeader::default()
    })
}
