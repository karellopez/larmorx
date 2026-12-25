// SPDX-License-Identifier: Apache-2.0 AND BSD-3-Clause
//! Where the image of a PAR file lies: the scan's angles and centre, checked against the slices' own
//! positions. (The original follows Xiangrui Li's dicm2nii, whose turns were found by trial.)

use larmorx_core::defects;
use larmorx_core::math::Libm;

use super::Reader;
use crate::DicomHeader;
use crate::code::{ORIENT_CORONAL, ORIENT_SAGITTAL, ORIENT_TRANSVERSE};
use crate::matrix::{Mat33, length, mul33, mul44, nearly, times_point, with_origin};
use crate::message::{G, Gs, text};

/// Mm by which positions rounded to two decimals agree.
const ROUNDED: f32 = 0.1;

/// Entries 1 to 3.
fn three(v: &[f32; 4]) -> [f32; 3] {
    [v[1], v[2], v[3]]
}

/// The directions of columns, rows and slices, turned by degrees about RL, AP and FH.
fn directions(libm: &Libm, angles: &[f32; 4], orient: i32) -> Mat33 {
    let radians = (std::f64::consts::PI / 180.0) as f32;
    let c = [1, 2, 3].map(|i| libm.cosf(angles[i] * radians));
    let s = [1, 2, 3].map(|i| libm.sinf(angles[i] * radians));
    let x = [[1.0, 0.0, 0.0], [0.0, c[0], -s[0]], [0.0, s[0], c[0]]];
    let y = [[c[1], 0.0, s[1]], [0.0, 1.0, 0.0], [-s[1], 0.0, c[1]]];
    let z = [[c[2], -s[2], 0.0], [s[2], c[2], 0.0], [0.0, 0.0, 1.0]];
    let turned = mul33(&mul33(&x, &y), &z);
    turned.map(|[a, b, c]| match orient {
        ORIENT_SAGITTAL => [b, -c, -a],
        ORIENT_CORONAL => [a, -c, b],
        _ => [a, b, c],
    })
}

/// The root of the sum of squares of `a - b`.
fn apart(a: [f32; 3], b: [f32; 3]) -> f32 {
    let square = |i: usize| f64::from(a[i] - b[i]) * f64::from(a[i] - b[i]);
    (square(0) + square(1) + square(2)).sqrt() as f32
}

fn halfway(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [0, 1, 2].map(|i| (f64::from(a[i] + b[i]) * 0.5) as f32)
}

impl Reader<'_> {
    /// The distance between slices from the first one's and the last one's place (issue 273).
    pub(super) fn distance(&mut self, d: &mut DicomHeader, steps: i32) {
        let (first, last) = (three(&d.patient_position), three(&d.patient_position_last));
        let mm = apart(first, last) / steps as f32;
        if !nearly(mm, d.xyz_mm[3]) {
            self.log.warning(text![
                "Distance between slices reported by slice gap+thick does not match estimate from slice positions (issue 273).\n"
            ]);
            d.xyz_mm[3] = mm;
        }
    }

    /// The directions, and the first and the last slice's corner.
    pub(super) fn place(&mut self, d: &mut DicomHeader, version: i32) {
        let libm = Libm::quiet(self.prefs.defects);
        self.orientation(&libm, d);
        let r = directions(&libm, &d.angulation, d.slice_orient);
        for (i, row) in (1..).zip(&r) {
            (d.orient[i], d.orient[i + 3]) = (row[0], row[1]);
        }
        let mm = &d.xyz_mm;
        let r = mul33(
            &r,
            &[[mm[1], 0.0, 0.0], [0.0, mm[2], 0.0], [0.0, 0.0, mm[3]]],
        );
        let axis = match d.slice_orient {
            ORIENT_SAGITTAL => 1,
            ORIENT_CORONAL => 2,
            _ => 3,
        };
        self.centre(d, axis);
        let n = [1, 2, 3].map(|i| d.xyz_dim[i] as f32);
        // Philips' software before release 3 names the voxel half a step beyond the middle, and versions 3
        // and 4.0 of the format are of that time (measured on DICOM files: philips_centre.py; the
        // original calls it a guess).
        let whole = if version > 40 { 1.0 } else { 0.0 };
        let middle = [
            (n[0] - whole) / 2.0,
            (n[1] - whole) / 2.0,
            (n[2] - 1.0) / 2.0,
        ];
        let unit = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        let m = mul44(
            &with_origin(&r, three(&d.stack_offcentre)),
            &with_origin(&unit, middle.map(|v| 0.0 - v)),
        );
        let near = [0.0, m[0][3], m[1][3], m[2][3]];
        let end = times_point([0.0, 0.0, n[2] - 1.0, 1.0], &m);
        let far = [0.0, end[0], end[1], end[2]];
        let down = d.patient_position[axis] - d.patient_position_last[axis];
        let turned = if axis == 1 { down > 0.0 } else { down <= 0.0 };
        let (first, last) = if turned { (near, far) } else { (far, near) };
        d.patient_position[1..].copy_from_slice(&first[1..]);
        d.patient_position_last[1..].copy_from_slice(&last[1..]);
    }

    /// Release 11 calls the slices of some coronal scans transverse: they go where their positions do.
    fn orientation(&mut self, libm: &Libm, d: &mut DicomHeader) {
        let (first, last) = (three(&d.patient_position), three(&d.patient_position_last));
        let step = [0, 1, 2].map(|i| last[i] - first[i]);
        let long = length(step);
        if d.xyz_dim[3] < 2 || long.is_nan() || long <= ROUNDED {
            return;
        }
        let along = |orient: i32| {
            let r = directions(libm, &d.angulation, orient);
            let along = r[0][2] * step[0] + r[1][2] * step[1] + r[2][2] * step[2];
            along.abs() / long
        };
        if along(d.slice_orient) > 0.5 {
            return;
        }
        let others = [ORIENT_TRANSVERSE, ORIENT_SAGITTAL, ORIENT_CORONAL];
        if let Some(orient) = others.into_iter().find(|&o| along(o) > 0.9) {
            self.notices.add(
                &defects::DCM_109,
                "a PAR file whose slices lie across the direction it tells",
            );
            if self.notices.fix() {
                d.slice_orient = orient;
            }
        }
    }

    /// The slices' positions against the stack's centre: some files give them in the order RL, AP, FH.
    fn centre(&mut self, d: &mut DicomHeader, axis: usize) {
        let told = three(&d.stack_offcentre);
        let ends = [three(&d.patient_position), three(&d.patient_position_last)];
        let moved = ends.map(|[a, b, c]| [b, c, a]);
        let (as_told, as_moved) = (halfway(ends[0], ends[1]), halfway(moved[0], moved[1]));
        let (far, far_moved) = (apart(as_told, told), apart(as_moved, told));
        let several = d.xyz_dim[3] > 1;
        let theirs = several && far > 1.0 && far_moved < far;
        // (The original takes the lesser of two faults for the reason, however large it is.)
        let exchanged = theirs && far_moved <= 1.0;
        let known = as_told.iter().all(|v| !v.is_nan());
        let elsewhere = far > ROUNDED || (far.is_nan() && known);
        if !exchanged && elsewhere {
            self.notices.add(
                &defects::DCM_110,
                "a PAR file whose slices lie elsewhere than its stack",
            );
            if self.notices.fix() {
                let [x, y, z] = as_told;
                d.stack_offcentre = [d.stack_offcentre[0], x, y, z];
                return;
            }
        }
        if !theirs {
            return;
        }
        let g = |v: f32| G(f64::from(v));
        self.log.out(text![
            "Order of 'image offcentre (ap,fh,rl in mm )' appears incorrect (assuming rl,ap,fh)\n"
        ]);
        for (order, far, its) in [
            ("ap,fh,rl", far, as_told),
            ("rl,ap,fh", far_moved, as_moved),
        ] {
            self.log.out(text![
                " err[",
                order,
                "]= ",
                g(far),
                " (",
                Gs(&its, " "),
                ") \n"
            ]);
        }
        self.log.out(text![
            " orient\t",
            axis as i32 - 1,
            "\tOffCentre 1st->mid->nth\t",
            Gs(&ends[0], "\t"),
            "\t->\t",
            Gs(&told, "\t"),
            "\t->\t",
            Gs(&ends[1], "\t"),
            "\t=\t",
            g(ends[0][axis - 1] - ends[1][axis - 1]),
            "\t",
            self.name,
            "\n"
        ]);
        d.patient_position[1..].copy_from_slice(&moved[0]);
        d.patient_position_last[1..].copy_from_slice(&moved[1]);
    }
}
