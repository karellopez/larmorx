// SPDX-License-Identifier: Apache-2.0 AND BSD-3-Clause
//! Where a series' slices lie: the distance between two, the tilt of the gantry, whether two share
//! a place (`isSamePosition`, `intersliceDistance`, `intersliceDistanceSigned`,
//! `computeGantryTiltPrecise` of `nii_dicom_batch.cpp`).

use std::f64::consts::PI;

use larmorx_core::math;

use crate::DicomHeader;
use crate::matrix::{cross, dot, length, nearly, same};
use crate::message::{G, Gs, Messages, text};

/// Millimetres by which the distances of a regular stack of slices may differ (`kSliceTolerance`).
pub(super) const TOLERANCE: f32 = 0.2;

fn position(d: &DicomHeader) -> [f32; 3] {
    let p = &d.patient_position;
    [p[1], p[2], p[3]]
}

fn read_direction(d: &DicomHeader) -> [f32; 3] {
    [d.orient[1], d.orient[2], d.orient[3]]
}

fn phase_direction(d: &DicomHeader) -> [f32; 3] {
    [d.orient[4], d.orient[5], d.orient[6]]
}

/// Whether the file does not tell its position (some Siemens colour images of 2007).
fn nowhere(d: &DicomHeader) -> bool {
    position(d).iter().any(|v| v.is_nan())
}

pub(super) fn same_place(a: &DicomHeader, b: &DicomHeader) -> bool {
    let pairs = position(a).into_iter().zip(position(b));
    !nowhere(a) && !nowhere(b) && pairs.into_iter().all(|(a, b)| same(a, b))
}

fn tilt_of(d: &DicomHeader) -> f64 {
    math::cos(f64::from(d.gantry_tilt) * PI / 180.0)
}

fn step(from: &DicomHeader, to: &DicomHeader) -> [f32; 3] {
    let (a, b) = (position(from), position(to));
    [b[0] - a[0], b[1] - a[1], b[2] - a[2]]
}

/// The distance between two slices; the slice thickness of `a` where one's place is unknown. With a
/// tilted gantry: the distance between the planes, not along the bed.
pub(super) fn distance(a: &DicomHeader, b: &DicomHeader) -> f32 {
    if nowhere(a) || nowhere(b) {
        return a.xyz_mm[3];
    }
    let mut tilt = 1.0;
    if a.gantry_tilt != 0.0 {
        tilt = tilt_of(a) as f32;
    }
    tilt * length(step(b, a))
}

/// [`distance`], negative where `b` lies behind `a` as the image's plane looks.
pub(super) fn signed_distance(a: &DicomHeader, b: &DicomHeader) -> f32 {
    let step = step(a, b);
    let mut d = length(step);
    if same(d, 0.0) {
        return d;
    }
    if a.gantry_tilt != 0.0 {
        d = (f64::from(d) * tilt_of(a)) as f32;
    }
    let normal = cross(read_direction(a), phase_direction(a));
    if dot(normal, step) < 0.0 { -d } else { d }
}

/// The component of the largest size, with its sign.
fn largest(v: [f32; 3]) -> f32 {
    let mut most = v[0];
    for x in [v[1], v[2]] {
        if x.abs() > most.abs() {
            most = x;
        }
    }
    most
}

/// The vector or its opposite: the one whose largest component is positive.
fn upwards(v: [f32; 3]) -> [f32; 3] {
    if largest(v) >= 0.0 { v } else { v.map(|x| -x) }
}

/// The gantry's tilt in degrees from the slices' places and directions, more exact than the
/// optional (0018,1120), which some programs leave after they corrected the images. NaN where the
/// file's numbers make no sense.
pub(super) fn gantry_tilt(
    [first, last]: [&DicomHeader; 2],
    fix: bool,
    verbose: bool,
    log: &mut Messages,
) -> f32 {
    if nowhere(first) {
        return 0.0;
    }
    let mut slice = step(first, last);
    let mut along = length(slice);
    if same(along, 0.0) {
        let (a, b) = (position(first), &first.patient_position_last);
        slice = [b[1] - a[0], b[2] - a[1], b[3] - a[2]];
        along = length(slice);
        if same(along, 0.0) {
            return 0.0;
        }
    }
    if slice[0].is_nan() {
        return 0.0;
    }
    let mut slice = upwards(slice);
    let (read, phase) = (read_direction(first), phase_direction(first));
    let normal = upwards(cross(read, phase));
    let across = length(normal);
    if same(across, 0.0) {
        return 0.0;
    }
    if fix && dot(normal, slice) < 0.0 && dot(normal, slice).is_finite() {
        slice = slice.map(|v| -v); // both upwards on another axis: no gantry is tilted by more than 90
    }
    let cosine = dot(normal, slice) / (along * across);
    let mut tilt = 0.0;
    if !nearly(cosine, 1.0) {
        tilt = (f64::from(math::acosf_glibc(cosine)) * (180.0 / PI)) as f32;
    }
    if (same(tilt, 0.0) && same(tilt, first.gantry_tilt)) || nearly(tilt, 0.0) {
        return 0.0;
    }
    if largest(cross(slice, normal)) > 0.0 {
        tilt = -tilt;
    }
    if nearly(tilt, 0.0) {
        return 0.0;
    }
    if verbose || tilt.is_nan() {
        log.out(text!["Gantry Tilt Parameters (see issue 253)\n"]);
        for (name, v) in [
            (" Read", read),
            (" Phase", phase),
            (" CrossReadPhase", normal),
            (" Slice", slice),
        ] {
            log.out(text![name, " =[", Gs(&v, " "), "]\n"]);
        }
    }
    log.out(text![
        "Gantry Tilt based on 0018,1120 ",
        G(f64::from(first.gantry_tilt)),
        ", estimated from slice vector ",
        G(f64::from(tilt)),
        "\n"
    ]);
    tilt
}
