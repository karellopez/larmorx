// SPDX-License-Identifier: Apache-2.0
//! The plane between the hemispheres (`specs/mri_cc.md` §2.2).
//!
//! FreeSurfer asks each voxel of each hemisphere on which side of a plane it lies, for every angle
//! and every column of the plane. The voxels of a row that lie past the plane are those from one
//! column on, which moves with the plane: here each row of voxels gives, for an angle, that column
//! once, and its counts for all the planes.

use larmorx_core::defects::GLIBC_07;
use larmorx_core::math;
use larmorx_core::wide::{self, Kernel};
use larmorx_fs_core::maths::Returned;
use larmorx_fs_core::maths::matrix::Matrix;
use larmorx_fs_core::{Process, Stop};

use super::options::{degrees, radians};
use crate::bits::Bits;
use crate::text::doubles;

/// The step of the angles, in degrees.
const STEP: f64 = 0.25;
/// The axes of FreeSurfer's rotations.
const ABOUT_Y: i32 = 1;
const ABOUT_Z: i32 = 2;

/// A plane: a point of it and the angles that turn it upright.
#[derive(Clone, Copy, Debug)]
pub struct Plane {
    pub x: f64,
    pub y0: i32,
    pub z0: i32,
    pub about_y: f64,
    pub about_z: f64,
}

/// A row of voxels that holds some of a hemisphere's.
struct Row {
    y: i32,
    z: i32,
}

/// The two hemispheres' voxels between the planes' columns, row by row.
pub struct Halves {
    /// The first plane's column and how many planes there are.
    first: i32,
    planes: usize,
    /// Columns of voxels, from the one before the first plane's.
    columns: usize,
    rows: Vec<Row>,
    /// For each row: how many voxels of the left one lie in a column or after it, how many of the
    /// right one before a column; with as many columns more on both sides as there are planes.
    left: Vec<u16>,
    right: Vec<u16>,
    /// The most voxels of a row.
    most: u16,
}

/// The planes' scores for one angle, in the widest copy the processor has.
struct Scores<'a> {
    halves: &'a Halves,
    plane: &'a Plane,
    n: [f64; 3],
    sums: &'a mut [i64],
}

impl Kernel for Scores<'_> {
    type Out = ();
    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        self.halves.sum_rows(self.plane, self.n, self.sums);
    }
}

impl Halves {
    /// For the planes in the columns `first..=last`; `rows` gives each row's voxels: its row and
    /// slice, and the count of the left and the right hemisphere in each column from `first - 1` to
    /// `last`.
    pub fn new([first, last]: [i32; 2]) -> Halves {
        let planes = (last - first + 1).max(0) as usize;
        Halves {
            first,
            planes,
            columns: planes + 1,
            rows: Vec::new(),
            left: Vec::new(),
            right: Vec::new(),
            most: 1,
        }
    }

    pub fn columns(&self) -> usize {
        self.columns
    }

    fn stride(&self) -> usize {
        self.columns + 1 + 2 * self.pad()
    }

    fn pad(&self) -> usize {
        self.columns + 2
    }

    pub fn push(&mut self, y: i32, z: i32, left: &[u16], right: &[u16]) {
        let (pad, columns) = (self.pad(), self.columns);
        self.rows.push(Row { y, z });
        let start = self.left.len();
        self.left.resize(start + self.stride(), 0);
        self.right.resize(start + self.stride(), 0);
        let to = &mut self.left[start..];
        let mut sum = 0;
        for k in (0..columns).rev() {
            sum += left[k];
            to[pad + k] = sum;
        }
        to[..pad].fill(sum);
        self.most = self.most.max(sum);
        let to = &mut self.right[start..];
        let mut sum = 0;
        for k in 0..columns {
            to[pad + k] = sum;
            sum += right[k];
        }
        to[pad + columns..].fill(sum);
        self.most = self.most.max(sum);
    }

    /// How many voxels lie on their own side of the plane through column `x`.
    fn score(&self, x: f64, plane: &Plane, n: [f64; 3]) -> i64 {
        let (stride, pad) = (self.stride(), self.pad());
        let mut sum = 0;
        for (k, row) in self.rows.iter().enumerate() {
            let [b, c] = across(row, plane, n);
            for i in 0..self.columns {
                let from = f64::from(self.first - 1 + i as i32) - x;
                let past = from * n[0] + b + c;
                let at = k * stride + pad + i;
                if past > 0.5 {
                    sum += i64::from(self.left[at] - self.left[at + 1]);
                }
                if past < -0.5 {
                    sum += i64::from(self.right[at + 1] - self.right[at]);
                }
            }
        }
        sum
    }

    /// The same for every plane of the columns.
    fn scores(&self, plane: &Plane, n: [f64; 3], sums: &mut [i64]) {
        if !(n[0] > 0.0 && n.iter().all(|v| v.is_finite())) {
            for (k, sum) in sums.iter_mut().enumerate() {
                *sum = self.score(f64::from(self.first + k as i32), plane, n);
            }
            return;
        }
        wide::run(Scores {
            halves: self,
            plane,
            n,
            sums,
        });
    }

    #[inline(always)]
    fn sum_rows(&self, plane: &Plane, n: [f64; 3], sums: &mut [i64]) {
        sums.fill(0);
        let (stride, pad, planes) = (self.stride(), self.pad(), self.planes);
        let reach = self.columns as i32 + 1;
        let together = usize::from(u16::MAX / self.most / 2).max(1);
        let mut part = vec![0u16; planes];
        for (r, rows) in self.rows.chunks(together).enumerate() {
            for (k, row) in rows.iter().enumerate() {
                let [b, c] = across(row, plane, n);
                // the first step to a column past the plane, and the last one before it
                let past = |k: i32| f64::from(k) * n[0] + b + c;
                let after = edge(reach, (0.5 - b - c) / n[0], |k| past(k) > 0.5) + 1;
                let before = edge(reach, (-0.5 - b - c) / n[0], |k| past(k) >= -0.5);
                let start = (r * together + k) * stride + pad;
                let from = |step: i32| (start as i64 + i64::from(step)) as usize;
                let left = &self.left[from(1 + after)..][..planes];
                let right = &self.right[from(2 + before)..][..planes];
                for ((sum, l), r) in part.iter_mut().zip(left).zip(right) {
                    *sum += l + r;
                }
            }
            for (sum, part) in sums.iter_mut().zip(&mut part) {
                *sum += i64::from(std::mem::take(part));
            }
        }
    }
}

/// The parts of a voxel's distance from the plane that its row and slice give.
#[inline(always)]
fn across(row: &Row, plane: &Plane, n: [f64; 3]) -> [f64; 2] {
    [
        f64::from(row.y - plane.y0) * n[1],
        f64::from(row.z - plane.z0) * n[2],
    ]
}

/// The last whole number from `-reach` to `reach` for which `is` does not hold yet, from about where
/// that is; `is` holds from some number on.
#[inline(always)]
fn edge(reach: i32, about: f64, is: impl Fn(i32) -> bool) -> i32 {
    let mut k = (about.floor() as i32).clamp(-reach, reach - 1);
    while k > -reach && is(k) {
        k -= 1;
    }
    while k < reach - 1 && !is(k + 1) {
        k += 1;
    }
    k
}

/// `cos` as the mode has it.
fn cos(p: &mut Process, v: f64) -> f64 {
    let (exact, theirs) = (math::cos(v), math::cos_glibc(v));
    if exact.to_bits() != theirs.to_bits() {
        p.note(&GLIBC_07, "the plane's first angle: cos in its last bit");
    }
    if p.mode().reproduce() { theirs } else { exact }
}

/// `asin`, the sign of its error's NaN FreeSurfer's.
fn asin(v: f64) -> f64 {
    let a = math::asin(v);
    if a.is_nan() && !v.is_nan() {
        -f64::NAN
    } else {
        a
    }
}

/// FreeSurfer's rotation about an axis.
pub fn rotation(p: &mut Process, angle: f64, axis: i32) -> Result<Matrix, Stop> {
    match p.matrix_rotation(4, angle as f32, axis, None)? {
        Returned::New(m) => Ok(m),
        _ => Err(super::CRASHED),
    }
}

/// `MatrixMultiply`: the product in single precision.
pub fn product(p: &mut Process, a: &Matrix, b: &Matrix) -> Result<Matrix, Stop> {
    match p.matrix_multiply(Some(a), Some(b), None)? {
        Returned::New(m) => Ok(m),
        _ => Err(super::CRASHED),
    }
}

pub fn about_y(p: &mut Process, angle: f64) -> Result<Matrix, Stop> {
    rotation(p, angle, ABOUT_Y)
}

pub fn about_z(p: &mut Process, angle: f64) -> Result<Matrix, Stop> {
    rotation(p, angle, ABOUT_Z)
}

/// The mean place of the voxels of the midline and their third direction, first element positive.
pub fn midline(p: &mut Process, voxels: &Bits) -> Result<([f64; 3], [f64; 3]), Stop> {
    let voxels = super::as_volume(p, voxels)?;
    let Returned::New(mut directions) = p.matrix_identity(3, None)? else {
        return Err(super::CRASHED);
    };
    let mut sizes = [0.0; 3];
    let (_, means) = p.mri_principle_components(&voxels, &mut directions, &mut sizes, 0)?;
    let n = [1, 2, 3].map(|r| f64::from(directions.at(r, 3)));
    let turned = n[0] < 0.0;
    Ok((means, if turned { n.map(|v| -v) } else { n }))
}

/// The plane with the most voxels of the hemispheres on their sides, from the midline's: its angles
/// within `width` of the best so far.
pub fn search(
    p: &mut Process,
    halves: &Halves,
    (means, normal): ([f64; 3], [f64; 3]),
    width: f64,
) -> Result<Plane, Stop> {
    let mut best = Plane {
        x: means[0],
        y0: means[1] as i32,
        z0: means[2] as i32,
        about_y: 0.0,
        about_z: 0.0,
    };
    let mut most = halves.score(best.x, &best, normal);
    best.about_z = -asin(normal[1]);
    best.about_y = asin(normal[2] / cos(p, best.about_z));
    let step = radians(STEP);
    let ends = [best.about_z, best.about_y].map(|a| [degrees(a - width), degrees(a + width)]);
    p.put_out(&doubles(
        "searching rotation angles z=[%2.0f %2.0f], y=[%2.0f %2.0f]\n",
        &ends.concat(),
    ));
    let mut sums = vec![0; halves.planes];
    let mut z = best.about_z - width;
    while z <= best.about_z + width {
        p.put_out(&doubles("\rsearching scale 1 Z rot %2.1f  ", &[degrees(z)]));
        p.flush();
        let turned_z = about_z(p, z)?;
        let mut y = best.about_y - width;
        while y <= best.about_y + width {
            let turned_y = about_y(p, y)?;
            let m = product(p, &turned_y, &turned_z)?;
            // (what the matrix makes of (1, 0, 0, 1))
            let n = [1, 2, 3].map(|r| f64::from(first_of(&m, r)));
            halves.scores(&best, n, &mut sums);
            for (k, &sum) in sums.iter().enumerate() {
                if sum > most {
                    most = sum;
                    best.x = f64::from(halves.first + k as i32);
                    best.about_y = y;
                    best.about_z = z;
                }
            }
            y += step;
        }
        z += step;
    }
    p.put_out(&doubles(
        "global minimum found at slice %2.1f, rotations (%2.2f, %2.2f)\n",
        &[best.x, degrees(best.about_y), degrees(best.about_z)],
    ));
    Ok(best)
}

/// A row of a matrix times (1, 0, 0, 1), summed as the library sums.
fn first_of(m: &Matrix, r: i32) -> f32 {
    let mut sum = 0.0f32;
    for (c, v) in [1.0f32, 0.0, 0.0, 1.0].into_iter().enumerate() {
        sum += m.at(r, c as i32 + 1) * v;
    }
    sum
}
