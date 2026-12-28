// SPDX-License-Identifier: Apache-2.0 AND BSD-3-Clause
//! What becomes of an image's voxels before and beside the one it writes: values cut to 12 bits or
//! stretched over 16, volumes put in order, a tilted gantry's slices set straight, slices of unequal
//! distance made equal, the neck cut off (`nii_mask12bit`, `nii_scale16bit*`,
//! `nii_check16bitUnsigned`, `reorderVolumes`, `nii_saveNII3Dtilt*`, `nii_saveNII3Deq`,
//! `nii_saveCrop`, `PhilipsPrecise`, `nii_dicom_batch.cpp`).

use std::f64::consts::PI;

use larmorx_core::defects::{self, Notices};
use larmorx_core::math;

use super::Range16;
use crate::code::Manufacturer;
use crate::matrix::{self as mat, Mat44, same};
use crate::message::{G, Messages, text};
use crate::orient::set_matrix;
use crate::{DicomHeader, Image, NiftiHeader, Prefs, nifti};

/// Values of 12 bits stored in 16: what stands in the other four is no part of them.
pub(super) fn twelve_bits(h: &NiftiHeader, voxels: &mut [u8], signed: bool) {
    if h.datatype != nifti::INT16 {
        return;
    }
    let voxels = voxels.as_chunks_mut::<2>().0.iter_mut();
    if signed {
        voxels.for_each(|v| *v = (i16::from_le_bytes(*v) << 4 >> 4).to_le_bytes());
    } else {
        voxels.for_each(|v| v[1] &= 15);
    }
}

/// Voxels as floats, their scale applied.
pub(super) fn to_floats(h: &mut NiftiHeader, voxels: &mut Vec<u8>) {
    let scale = [h.scl_slope, h.scl_inter];
    if h.datatype == nifti::FLOAT32 {
        for v in voxels.as_chunks_mut::<4>().0 {
            *v = (f32::from_le_bytes(*v) * scale[0] + scale[1]).to_le_bytes();
        }
    } else {
        let mut out = vec![0; voxels.len() / h.voxel_bytes().max(1) * 4];
        crate::voxels::scaled(voxels, h.datatype, scale, &mut out);
        *voxels = out;
    }
    (h.datatype, h.bitpix) = (nifti::FLOAT32, 32);
    (h.scl_slope, h.scl_inter) = (1.0, 0.0);
}

/// A scale of whole numbers is applied to 16-bit values where they stay within their type
/// (`removeSclSlopeInter`).
pub(super) fn whole_scale(h: &mut NiftiHeader, voxels: &mut [u8]) {
    let (slope, inter) = (h.scl_slope, h.scl_inter);
    let whole = |v: f32| same(v % 1.0, 0.0);
    let signed = h.datatype == nifti::INT16;
    if (same(inter, 0.0) && same(slope, 1.0))
        || !(whole(inter) && whole(slope))
        || !(signed || h.datatype == nifti::UINT16)
    {
        return;
    }
    let all = voxels.as_chunks_mut::<2>().0;
    let value = |v: &[u8; 2]| {
        if signed {
            f32::from(i16::from_le_bytes(*v))
        } else {
            f32::from(u16::from_le_bytes(*v))
        }
    };
    let ends = all.iter().map(value);
    let (least, most) = ends.fold((f32::MAX, f32::MIN), |(a, b), v| (a.min(v), b.max(v)));
    let room = if signed {
        -32768.0..=32767.0
    } else {
        0.0..=65535.0
    };
    if [least, most]
        .iter()
        .any(|v| !room.contains(&(v * slope + inter)))
    {
        return;
    }
    for v in all {
        let new = (value(v) * slope + inter).round();
        *v = if signed {
            (new as i16).to_le_bytes()
        } else {
            (new as u16).to_le_bytes()
        };
    }
    (h.scl_slope, h.scl_inter) = (1.0, 0.0);
}

/// `-l`: 16-bit values stretched over their range, or, where they fit, told as signed.
pub(super) fn range(
    h: &mut NiftiHeader,
    voxels: &mut [u8],
    (range, signed_file): (Range16, bool),
    verbose: bool,
    log: &mut Messages,
    notices: &mut Notices,
) {
    let all = voxels.as_chunks_mut::<2>().0;
    let signed = h.datatype == nifti::INT16;
    let unsigned = h.datatype == nifti::UINT16 && !signed_file;
    // (A damaged file's image can have a negative size.)
    let none = h.dim[1] < 1 || h.dim[2] < 1;
    if none || all.is_empty() || range == Range16::Kept || !(signed || unsigned) {
        return;
    }
    let value = |v: &[u8; 2]| {
        if signed {
            i32::from(i16::from_le_bytes(*v))
        } else {
            i32::from(u16::from_le_bytes(*v))
        }
    };
    let (least, most) = all.iter().fold((i32::MAX, i32::MIN), |(a, b), v| {
        (a.min(value(v)), b.max(value(v)))
    });
    if range == Range16::Signed {
        if signed {
            return;
        }
        if most <= 32767 {
            h.datatype = nifti::INT16;
            log.out(text![
                "UINT16->INT16 Future release will change default. github.com/rordenlab/dcm2niix/issues/338\n"
            ]);
        } else if verbose {
            log.out(text![
                "Note: 16-bit UNSIGNED integer image. Some tools will convert to 32-bit.\n"
            ]);
        }
        return;
    }
    if most == 0 {
        notices.add(&defects::DCM_46, "no value above 0");
    }
    let room = if signed { 32000i32 } else { 64000 };
    let largest = if signed { most.max(-least) } else { most };
    let scale = room.checked_div(largest).unwrap_or(1);
    if scale < 2 {
        if verbose {
            log.out(if signed {
                text!["Sufficient 16-bit range: raw ", least, "..", most, "\n"]
            } else {
                text!["Sufficient unsigned 16-bit range: raw max ", most, "\n"]
            });
        }
        return;
    }
    h.scl_slope /= scale as f32;
    for v in all {
        *v = (u16::from_le_bytes(*v).wrapping_mul(scale as u16)).to_le_bytes();
    }
    log.out(if signed {
        text![
            "Maximizing 16-bit range: raw ",
            least,
            "..",
            most,
            " is",
            scale,
            "\n"
        ]
    } else {
        text![
            "Maximizing 16-bit range: raw max ",
            most,
            " is",
            scale,
            "\n"
        ]
    });
    let told = format!(" is{scale}");
    let used = h.descrip.iter().position(|&b| b == 0).unwrap_or(80);
    if used + told.len() < 80 {
        h.descrip[used..used + told.len()].copy_from_slice(told.as_bytes());
    }
}

/// The slope and intercept of Philips' precise values (PMC3998685) from those of the values shown.
pub(super) fn precise([slope, inter, scale]: [f32; 3]) -> [f32; 2] {
    let value = |v: f32| {
        if slope * scale == 0.0 {
            0.0
        } else {
            (v * slope + inter) / (slope * scale)
        }
    };
    let (zero, one) = (value(0.0), value(1.0));
    if zero == one {
        return [slope, inter];
    }
    [one - zero, zero]
}

/// Philips' own scale: the precise values rather than those shown; `told`: the image's slope and
/// intercept.
pub(super) fn philips_scale(
    d: &mut DicomHeader,
    told: &mut (f32, f32),
    precise: bool,
    verbose: bool,
    log: &mut Messages,
) {
    let [slope, inter, scale] = [d.inten_scale, d.inten_intercept, d.inten_scale_philips];
    if d.manufacturer != Manufacturer::Philips || d.is_scale_varies_enh || scale == 0.0 {
        return;
    }
    let [to_slope, to_inter] = self::precise([slope, inter, scale]);
    if same(inter, to_inter) && same(slope, to_slope) {
        return;
    }
    let g = |v: f32| G(f64::from(v));
    log.out(text![
        "Philips Scaling Values RS:RI:SS = ",
        g(slope),
        ":",
        g(inter),
        ":",
        g(scale),
        " (see PMC3998685)\n"
    ]);
    if verbose {
        log.out(text![
            " R = raw value, P = precise value, D = displayed value\n RS = rescale slope, RI = rescale intercept, SS = scale slope\n D = R * RS + RI; P = D/(RS * SS)\n D scl_slope:scl_inter = ",
            g(slope),
            ":",
            g(inter),
            "\n P scl_slope:scl_inter = ",
            g(to_slope),
            ":",
            g(to_inter),
            if precise {
                "\n Using P values ('-p n ' for D values)\n"
            } else {
                "\n Using D values ('-p y ' for P values)\n"
            }
        ]);
    }
    if precise {
        *told = (to_slope, to_inter);
        d.inten_scale_philips = 0.0; // once only
    }
}

/// Puts volume `order[i]` in place `i`, by exchange: no second image in memory. A damaged series can
/// have more gradients than its image has volumes: those without a volume move nothing (the original
/// then reads its list past the end).
pub(super) fn sort_volumes(voxels: &mut [u8], bytes: usize, order: &[usize]) {
    let volumes = voxels.len() / bytes.max(1);
    let mut at: Vec<usize> = (0..volumes).collect();
    for (to, &wanted) in order.iter().enumerate().take(volumes) {
        let Some(&from) = at.get(wanted) else {
            continue;
        };
        if from == to {
            continue;
        }
        let (low, high) = (to.min(from), to.max(from));
        let (first, second) = voxels.split_at_mut(high * bytes);
        first[low * bytes..(low + 1) * bytes].swap_with_slice(&mut second[..bytes]);
        at[to] = from;
    }
}

/// Mixes two voxels into one.
type Mix<'a, const N: usize> = &'a (dyn Fn([u8; N], [u8; N]) -> [u8; N] + Sync);

fn mix<const N: usize>(low: &[u8], high: &[u8], out: &mut [u8], f: Mix<N>) {
    let pairs = low.as_chunks::<N>().0.iter().zip(high.as_chunks::<N>().0);
    for (to, (a, b)) in out.as_chunks_mut::<N>().0.iter_mut().zip(pairs) {
        *to = f(*a, *b);
    }
}

/// Voxels between two rows or slices, `share` of the second one. Values between two whole numbers
/// are rounded; the original rounds those that are none too (DCM-48).
struct Between {
    datatype: i16,
    round: bool,
    /// Voxels outside the image (0028,0120): not mixed, the nearer one is taken.
    outside: Option<f32>,
}

impl Between {
    fn mix(&self, low: &[u8], high: &[u8], share: f32, out: &mut [u8]) {
        let rest = 1.0 - share;
        let near = if f64::from(share) >= 0.5 { 1 } else { 0 };
        match self.datatype {
            nifti::FLOAT32 => mix::<4>(low, high, out, &|a, b| {
                let v = [f32::from_le_bytes(a), f32::from_le_bytes(b)];
                if self.outside.is_some_and(|o| v.contains(&o)) {
                    return [a, b][near];
                }
                let v = v[0] * rest + v[1] * share;
                if self.round { v.round() } else { v }.to_le_bytes()
            }),
            nifti::INT16 => {
                let outside = self.outside.map(|o| o.round() as i16);
                mix::<2>(low, high, out, &|a, b| {
                    let v = [i16::from_le_bytes(a), i16::from_le_bytes(b)];
                    if outside.is_some_and(|o| v.contains(&o)) {
                        return [a, b][near];
                    }
                    let v = f32::from(v[0]) * rest + f32::from(v[1]) * share;
                    (v.round() as i16).to_le_bytes()
                });
            }
            _ => mix::<1>(low, high, out, &|a, b| {
                let v = f32::from(a[0]) * rest + f32::from(b[0]) * share;
                [v.round() as u8]
            }),
        }
    }
}

/// The least value of an image, as its bytes.
fn darkest(datatype: i16, voxels: &[u8]) -> Vec<u8> {
    if datatype == nifti::FLOAT32 {
        let mut values = voxels
            .as_chunks::<4>()
            .0
            .iter()
            .map(|b| f32::from_le_bytes(*b));
        let first = values.next().unwrap_or(0.0);
        let least = values.fold(first, |a, v| if v < a { v } else { a });
        return least.to_le_bytes().to_vec();
    }
    let values = voxels
        .as_chunks::<2>()
        .0
        .iter()
        .map(|b| i16::from_le_bytes(*b));
    values.min().unwrap_or(0).to_le_bytes().to_vec()
}

/// The matrix of an image whose slices are moved along their plane until they lie above one
/// another: the third column without what it has of the other two.
pub(super) fn upright(m: &Mat44) -> Mat44 {
    let column = |k: usize| [m[0][k], m[1][k], m[2][k]];
    let z = column(2);
    let across = |k: usize| mat::dot(z, column(k)) / mat::dot(column(k), column(k));
    let (x, y) = (across(0), across(1));
    let mut out = *m;
    for (out, m) in out.iter_mut().zip(m).take(3) {
        out[2] = m[2] - x * m[0] - y * m[1];
    }
    out
}

/// A tilted gantry's slices moved along their columns until they lie above one another; the image
/// grows by the rows the last slice is moved. `None`: not an image that can be.
pub(super) fn straighten(
    h: &mut NiftiHeader,
    voxels: &[u8],
    d: &DicomHeader,
    places: Option<&[f32]>,
    prefs: &Prefs,
    log: &mut Messages,
    notices: &mut Notices,
) -> Option<Vec<u8>> {
    let [x, y, z] = [h.dim[1], h.dim[2], h.dim[3]].map(|n| usize::try_from(n).unwrap_or(0));
    let tilt = d.gantry_tilt;
    if tilt == 0.0 || x * y < 1 || h.dim[0] != 3 || z < 3 {
        return None;
    }
    if ![nifti::FLOAT32, nifti::INT16].contains(&h.datatype) {
        log.out(text![
            "Only able to correct gantry tilt for 16-bit integer data with at least 3 slices."
        ]);
        return None;
    }
    let size = h.pixdim[3];
    // (An image turned along the scanner's axes has other slices than those the places tell of.)
    let place = |s: usize| {
        let told = places.and_then(|p| p.get(s).copied());
        told.unwrap_or(s as f32 * size)
    };
    let highest = place(z - 1).abs();
    // Rows a slice is moved for each mm it lies above the first.
    let rows_per_mm = if notices.fix() {
        let m = h.sform();
        let along = |k: usize| {
            let axis = [m[0][k], m[1][k], m[2][k]];
            mat::dot([m[0][2], m[1][2], m[2][2]], axis) / mat::dot(axis, axis) / size
        };
        if (along(0) * highest).abs() > 0.5 {
            log.out(text![
                "Gantry tilt along the images' rows: slices cannot be set straight by moving their rows.\n"
            ]);
            notices.add(
                &defects::DCM_47,
                "an image of a gantry tilted along its rows, left as it is",
            );
            return None;
        }
        if (along(1) * highest).abs() < 1e-3 {
            // no row moves
            notices.add(
                &defects::DCM_47,
                "an image of a tilted gantry whose slices lie above one another, left as it is",
            );
            return None;
        }
        along(1)
    } else {
        (math::tan(f64::from(tilt) / (180.0 / PI)) / f64::from(h.pixdim[2])) as f32
    };
    log.out(text![
        "Gantry Tilt Correction is new: please validate conversions\n"
    ]);
    let more = (rows_per_mm * highest).abs().ceil();
    let mut rows = y.saturating_add(more as usize);
    let more = crate::csa::whole(f64::from(more));
    if i16::try_from(rows).is_err() {
        notices.add(&defects::DCM_36, format!("a tilted image of {rows} rows"));
        // (What stays of the number in the header's 16 bits.)
        let kept = (y as i32).wrapping_add(more) as i16;
        if notices.fix() || kept < 1 {
            log.out(text![
                "Gantry tilt of ",
                G(f64::from(tilt)),
                " degrees: an image of ",
                rows,
                " rows cannot be kept\n"
            ]);
            return None;
        }
        rows = kept as usize;
    }
    h.dim[2] = rows as i16;
    if notices.fix() {
        let mut m = upright(&h.sform());
        if rows_per_mm < 0.0 {
            for row in m.iter_mut().take(3) {
                row[3] += rows_per_mm * highest * row[1];
            }
        }
        set_matrix(h, &m, false, prefs, log);
    } else if rows_per_mm < 0.0 {
        first_row_moved(h, more as f32);
    }
    notices.add(&defects::DCM_47, "an image of a tilted gantry");
    let bytes = h.voxel_bytes();
    let outside = (!d.pixel_padding_value.is_nan()).then_some(d.pixel_padding_value);
    let round = h.datatype == nifti::FLOAT32 && {
        notices.add(&defects::DCM_48, "a tilted image of floats");
        notices.reproduce()
    };
    let fill = match outside {
        None => darkest(h.datatype, voxels),
        Some(v) if h.datatype == nifti::FLOAT32 => v.to_le_bytes().to_vec(),
        Some(v) => (v.round() as i16).to_le_bytes().to_vec(),
    };
    let between = Between {
        datatype: h.datatype,
        round,
        outside,
    };
    let line = x * bytes;
    let mut out = fill.repeat(x * rows * z);
    let slices = voxels.chunks_exact(line * y);
    for (s, (slice, out)) in slices.zip(out.chunks_exact_mut(line * rows)).enumerate() {
        let mut above = place(s);
        if rows_per_mm < 0.0 {
            above -= highest;
        }
        let moved = rows_per_mm * above;
        let share = moved.ceil() - moved;
        for (r, out) in out.chunks_exact_mut(line).enumerate() {
            let mut from = r as f32 - moved;
            if notices.fix() && from.abs() < 1e-3 {
                from = 0.0; // a whole row but for the rounding of the shift
            }
            if !(from >= 0.0 && from < y as f32) {
                continue;
            }
            let low = from.floor() as usize;
            let high = if low + 1 < y { low + 1 } else { low };
            let row = |r: usize| &slice[r * line..(r + 1) * line];
            between.mix(row(low), row(high), share, out);
        }
    }
    Some(out)
}

/// The place of an image that begins `rows` rows earlier, as the original moves it: along the
/// matrix's second row instead of its second column (`adjustOriginForNegativeTilt`; DCM-47).
fn first_row_moved(h: &mut NiftiHeader, rows: f32) {
    if h.sform_code > 0 {
        let [x, y, z, _] = h.srow_y;
        h.srow_x[3] -= rows * x;
        h.srow_y[3] -= rows * y;
        h.srow_z[3] -= rows * z;
    }
    if h.qform_code > 0 {
        let [x, y, z, _] = mat::from_quaternion(h)[1];
        h.qoffset_x -= rows * x;
        h.qoffset_y -= rows * y;
        h.qoffset_z -= rows * z;
    }
}

/// An image whose slices lie at `places` (mm from the first) with slices at equal distances: the
/// smallest of the old ones, or twice as many slices at most.
pub(super) fn equal_slices(
    h: &NiftiHeader,
    voxels: &[u8],
    places: &[f32],
    log: &mut Messages,
    notices: &mut Notices,
) -> Option<Image> {
    let [x, y, z] = [h.dim[1], h.dim[2], h.dim[3]].map(|n| usize::try_from(n).unwrap_or(0));
    if x * y < 1 || h.dim[0] != 3 || z < 3 {
        return None;
    }
    let known = [nifti::FLOAT32, nifti::UINT8, nifti::RGB24, nifti::INT16];
    if !known.contains(&h.datatype) {
        log.out(text![
            "Only able to make equidistant slices from 8,16,24-bit integer or 32-bit float image data."
        ]);
        return None;
    }
    let mut step = places[1] - places[0];
    for w in places[..z].windows(2) {
        let d = w[1] - w[0];
        if d < step && !same(d, 0.0) {
            step = d;
        }
    }
    if step <= 0.0 {
        let mut line = text![
            "Unable to equalize slice distances: slice order not consistently ascending:\ndx=[0"
        ];
        for p in &places[..z - 1] {
            line.extend(text![" ", G(f64::from(*p))]);
        }
        line.extend(b"]\n Recompiling with '-DmyInstanceNumberOrderIsNotSpatial' might help.\n");
        log.out(line);
        return None;
    }
    let (last, before) = (places[z - 1], places[z - 2]);
    let whole = f64::from(last) - 0.5 * f64::from(last - before);
    let mut slices = crate::csa::whole((whole / f64::from(step)).ceil());
    if slices > 2 * z as i32 {
        slices = 2 * z as i32;
        step = last / (slices - 1) as f32;
    }
    if slices < 3 {
        return None;
    }
    let mut new = h.clone();
    new.dim[3] = slices as i16;
    new.pixdim[3] = step;
    if h.pixdim[3] != 0.0 && h.pixdim[3] != step {
        let scale = step / h.pixdim[3];
        // The third column; the original scales the third row.
        let slanted = h.srow_x[2] != 0.0 || h.srow_y[2] != 0.0;
        if slanted || h.srow_z[0] != 0.0 || h.srow_z[1] != 0.0 {
            notices.add(&defects::DCM_49, "slices that do not lie across the bed");
        }
        if notices.fix() {
            new.srow_x[2] *= scale;
            new.srow_y[2] *= scale;
            new.srow_z[2] *= scale;
        } else {
            new.srow_z[..3].iter_mut().for_each(|v| *v *= scale);
        }
    }
    let round = h.datatype == nifti::FLOAT32 && {
        notices.add(
            &defects::DCM_48,
            "slices between those of an image of floats",
        );
        notices.reproduce()
    };
    let between = Between {
        datatype: h.datatype,
        round,
        outside: None,
    };
    let bytes = x * y * h.voxel_bytes();
    let slice = |s: usize| &voxels[s * bytes..(s + 1) * bytes];
    let mut out = vec![0; bytes * slices as usize];
    for (s, out) in out.chunks_exact_mut(bytes).enumerate() {
        let at = s as f32 * step;
        let mut high = 0;
        while high < z - 1 && places[high] < at {
            high += 1;
        }
        let low = high.saturating_sub(1);
        let (above, below) = (places[high], places[low]);
        if above == below || at > above {
            out.copy_from_slice(slice(high));
        } else {
            let share = (at - below) / (above - below);
            between.mix(slice(low), slice(high), share, out);
        }
    }
    Some(Image {
        header: new,
        voxels: out,
    })
}

/// The slices of a head without the neck below it and the air above: `None` where there is nothing
/// to cut (`nii_saveCrop`; the image as [`super::ortho::turn`] leaves it).
pub(super) fn crop(
    h: &NiftiHeader,
    voxels: &[u8],
    prefs: &Prefs,
    log: &mut Messages,
) -> Option<Image> {
    const DARK: f32 = 0.09; // of the brightest slice
    const TALLEST: f64 = 169.0; // mm
    let slice = h.slice_bytes();
    let n = usize::try_from(h.dim[3]).unwrap_or(0);
    if slice < 1 || f64::from(h.pixdim[3].abs()) < 0.001 || h.dim[0] != 3 || n < 128 {
        return None;
    }
    let signed = h.datatype == nifti::INT16;
    if !signed && h.datatype != nifti::UINT16 {
        log.out(text!["Only able to crop 16-bit volumes."]);
        return None;
    }
    let sum = |slice: &[u8]| -> f64 {
        let values = slice.as_chunks::<2>().0.iter();
        // Whole numbers: exact in 64 bits, as in the original's doubles.
        let sum: i64 = if signed {
            values.map(|b| i64::from(i16::from_le_bytes(*b))).sum()
        } else {
            values.map(|b| i64::from(u16::from_le_bytes(*b))).sum()
        };
        sum as f64
    };
    let sums: Vec<f64> = voxels.chunks_exact(slice).take(n).map(sum).collect();
    let brightest = sums.iter().fold(0.0, |a, &b| if b > a { b } else { a });
    if brightest <= 0.0 {
        return None;
    }
    let mut smooth = sums.clone();
    for i in 1..n - 1 {
        smooth[i] = sums[i - 1] * 0.25 + sums[i] * 0.25 * 2.0 + sums[i + 1] * 0.25;
    }
    let bright = |i: usize| smooth[i] / brightest > f64::from(DARK);
    let top = (1..n).rev().find(|&i| bright(i - 1)).unwrap_or(0);
    if top <= 1 {
        return None;
    }
    let tallest = (TALLEST / f64::from(h.pixdim[3])).round();
    let bottom = ((top as f64 - tallest) as i32).max(0);
    log.out(text![
        " Cropping from slice ",
        bottom,
        " to ",
        top,
        " (of ",
        n,
        ")\n"
    ]);
    let mut new = h.clone();
    let kept = top - bottom as usize + 1;
    new.dim[3] = kept as i16;
    let below = bottom as f32;
    new.srow_x[3] += h.srow_x[2] * below;
    new.srow_y[3] += h.srow_y[2] * below;
    new.srow_z[3] += h.srow_z[2] * below;
    let m = new.sform();
    let ([b, c, d], sign) = mat::quaternion(&m, prefs.freesurfer);
    (new.quatern_b, new.quatern_c, new.quatern_d) = (b, c, d);
    (new.qoffset_x, new.qoffset_y, new.qoffset_z) = (m[0][3], m[1][3], m[2][3]);
    new.pixdim[0] = sign;
    let from = bottom as usize * slice;
    Some(Image {
        header: new,
        voxels: voxels[from..from + kept * slice].to_vec(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn volumes_in_order() {
        let mut v = [0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5];
        // Volumes 1 and 3 were computed: the measured ones come first.
        sort_volumes(&mut v, 2, &[0, 2, 4, 5, 4, 5]);
        assert_eq!(v, [0, 0, 2, 2, 4, 4, 5, 5, 1, 1, 3, 3]);
        // More gradients than volumes, and an image without one.
        let mut v = [0, 0, 1, 1, 2, 2];
        sort_volumes(&mut v, 2, &[0, 2, 3, 4, 4]);
        assert_eq!(v, [0, 0, 2, 2, 1, 1]);
        sort_volumes(&mut v, 8, &[1, 0]);
        assert_eq!(v, [0, 0, 2, 2, 1, 1]);
    }

    #[test]
    fn twelve() {
        let h = NiftiHeader {
            datatype: nifti::INT16,
            ..NiftiHeader::default()
        };
        let mut v = [0xff, 0xff, 0x01, 0x18];
        twelve_bits(&h, &mut v, true);
        assert_eq!(v, [0xff, 0xff, 0x01, 0xf8]);
        twelve_bits(&h, &mut v, false);
        assert_eq!(v, [0xff, 0x0f, 0x01, 0x08]);
    }
}
