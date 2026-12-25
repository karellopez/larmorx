// SPDX-License-Identifier: Apache-2.0 AND BSD-3-Clause
//! FreeSurfer's MGH format, every number with its highest byte first (`nii_saveMGH`, `writeMghGz`,
//! `nii_dicom_batch.cpp`): 284 bytes of header, the voxels, then the scan's times.

use std::fs::File;
use std::io;
use std::path::Path;

use super::{Picture, gzip, store};
use crate::nifti;

/// FreeSurfer's number of a voxel's type.
fn kind(datatype: i16) -> i32 {
    match datatype {
        nifti::UINT8 => 0,
        nifti::INT32 => 1,
        nifti::FLOAT32 => 3,
        _ => 4,
    }
}

pub(super) fn write(path: &Path, image: &Picture) -> io::Result<()> {
    let (h, d) = (image.header, image.dicom);
    // The original asks its compiler for the machine's byte order by a name GCC does not know: built with
    // it, as for Linux, it writes the lowest byte first, which no reader expects.
    let big = image.fix();
    let float = |v: f32| {
        if big {
            v.to_be_bytes()
        } else {
            v.to_le_bytes()
        }
    };
    let mut out: Vec<u8> = Vec::with_capacity(284);
    let dims = [h.dim[1], h.dim[2], h.dim[3], h.dim[4].max(1)].map(i32::from);
    for n in [1].into_iter().chain(dims).chain([kind(h.datatype), 0]) {
        out.extend(if big {
            n.to_be_bytes()
        } else {
            n.to_le_bytes()
        });
    }
    out.extend(if big { [0, 1] } else { [1, 0] });
    let size = [1, 2, 3].map(|k| if h.pixdim[k] <= 0.0 { 1.0 } else { h.pixdim[k] });
    let rows = [h.srow_x, h.srow_y, h.srow_z];
    let half = [1, 2, 3].map(|k| (f64::from(h.dim[k]) * 0.5) as f32);
    let centre = rows.map(|row| row[0] * half[0] + row[1] * half[1] + row[2] * half[2] + row[3]);
    let axes = (0..3).flat_map(|k| rows.map(|row| row[k] / size[k]));
    for v in size.into_iter().chain(axes).chain(centre) {
        out.extend(float(v));
    }
    out.resize(284, 0);
    // FreeSurfer keeps the flip angle in radians.
    let angle = if image.fix() {
        (f64::from(d.flip_angle) * std::f64::consts::PI / 180.0) as f32
    } else {
        d.flip_angle
    };
    let times = [d.tr, angle, d.te, d.ti].map(float).concat();
    let parts = [out[..].into(), image.voxels(big), times[..].into()];
    match image.options.gzip {
        // The original ends the stream before the times, and counts them for its check sum.
        Some(level) if !image.fix() => gzip(
            &mut File::create(path)?,
            &parts[..2],
            &times,
            level,
            image.options,
        ),
        level => store(path, &parts, level, image.options),
    }
}
