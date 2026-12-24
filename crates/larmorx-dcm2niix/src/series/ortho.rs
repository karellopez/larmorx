// SPDX-License-Identifier: Apache-2.0 AND BSD-3-Clause
//! A 3D image turned, without interpolation, so that its axes run as nearly as they can from left
//! to right, back to front and bottom to top (`nii_setOrtho`, `nii_ortho.cpp`).

use rayon::prelude::*;

use crate::matrix::{self as mat, Mat33, Mat44};
use crate::{NiftiHeader, Prefs, nifti};

/// The turned image's corner that lies lowest on all axes, and the axes that must be turned round
/// for it (`minCornerFlip`).
fn lowest_corner(h: &NiftiHeader, m: &Mat44) -> ([f32; 3], [f32; 3]) {
    let corner = |i: usize| {
        let far = |axis: usize| {
            let far = f32::from(h.dim[axis + 1]) - 1.0;
            if i >> axis & 1 == 1 { far } else { 0.0 }
        };
        let v = [far(0), far(1), far(2)];
        [m[0], m[1], m[2]].map(|r| r[0] * v[0] + r[1] * v[1] + r[2] * v[2] + r[3])
    };
    let corners: [[f32; 3]; 8] = std::array::from_fn(corner);
    let mut lowest = corners[0];
    for c in &corners[1..] {
        for (low, &x) in lowest.iter_mut().zip(c) {
            if x < *low {
                *low = x;
            }
        }
    }
    let distance = |c: &[f32; 3]| {
        let square = |i: usize| f64::from(c[i] - lowest[i]).powi(2);
        (square(0) + square(1) + square(2)).sqrt() as f32
    };
    let mut nearest = 0;
    for i in 1..8 {
        if distance(&corners[i]) < distance(&corners[nearest]) {
            nearest = i;
        }
    }
    let flips = [0, 1, 2].map(|axis| if nearest >> axis & 1 == 1 { -1.0 } else { 1.0 });
    (corners[nearest], flips)
}

/// The exchange of axes nearest to the image's directions (`getBestOrient`).
fn best_turn(m: &Mat44, flips: [f32; 3]) -> Mat33 {
    let mut best = (0.0, None);
    // Which column holds each row's entry.
    for columns in [
        [0, 1, 2],
        [0, 2, 1],
        [1, 0, 2],
        [1, 2, 0],
        [2, 0, 1],
        [2, 1, 0],
    ] {
        let mut turn: Mat33 = [[0.0; 3]; 3];
        for (row, column) in columns.into_iter().enumerate() {
            turn[row][column] = flips[row];
        }
        let mut agreement = 0.0;
        for i in 0..3 {
            for (j, row) in turn.iter().enumerate() {
                agreement += m[i][j] * row[i];
            }
        }
        if agreement > best.0 {
            best = (agreement, Some(turn));
        }
    }
    best.1
        .unwrap_or([[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]])
}

/// Copies voxels of `N` bytes: `out`'s first axis steps through `from` by `step` voxels.
fn row<const N: usize>(from: &[u8], at: isize, step: isize, out: &mut [u8]) {
    let mut at = at;
    for to in out.as_chunks_mut::<N>().0 {
        let i = at as usize * N;
        to.copy_from_slice(&from[i..i + N]);
        at += step;
    }
}

/// Turns the image; `false`: it lay so already (or its place is not known, or it has colours, which
/// the original leaves alone). Runs on the threads of the pool it is called in.
pub(super) fn turn(h: &mut NiftiHeader, voxels: &mut [u8], prefs: &Prefs) -> bool {
    if h.dim[1..4].iter().any(|&n| n < 1) || h.sform_code == 0 {
        return false;
    }
    let m = h.sform();
    let straight = |i: usize, j: usize| {
        if i == j {
            m[i][j] > 0.0
        } else {
            m[i][j] == 0.0
        }
    };
    if (0..3).all(|i| (0..3).all(|j| straight(i, j))) {
        return false;
    }
    let (corner, flips) = lowest_corner(h, &m);
    let turn = best_turn(&m, flips);
    // Each new axis: the old one it was, and its sign.
    let mut axes = [(0, 1isize); 3];
    for (i, r) in turn.iter().enumerate() {
        for (j, &x) in r.iter().enumerate() {
            if x != 0.0 {
                axes[j] = (i, if x > 0.0 { 1 } else { -1 });
            }
        }
    }
    if axes == [(0, 1), (1, 1), (2, 1)] || h.datatype == nifti::RGB24 {
        return false;
    }
    let old = [h.dim[1], h.dim[2], h.dim[3]].map(|n| n as isize);
    let strides = [1, old[0], old[0] * old[1]];
    let new = axes.map(|(i, _)| old[i]);
    let step = axes.map(|(i, sign)| strides[i] * sign);
    let begin: isize = (0..3)
        .map(|k| {
            if step[k] < 0 {
                -step[k] * (new[k] - 1)
            } else {
                0
            }
        })
        .sum();
    let bytes = h.voxel_bytes();
    let line = bytes * new[0] as usize;
    let slice = line * new[1] as usize;
    let mut before = Vec::new();
    for volume in voxels.chunks_exact_mut(slice * new[2] as usize) {
        before.clear();
        before.extend_from_slice(volume);
        let slices = volume.par_chunks_exact_mut(slice).enumerate();
        slices.for_each(|(z, slice)| {
            for (y, line) in slice.chunks_exact_mut(line).enumerate() {
                let at = begin + z as isize * step[2] + y as isize * step[1];
                match bytes {
                    1 => row::<1>(&before, at, step[0], line),
                    2 => row::<2>(&before, at, step[0], line),
                    4 => row::<4>(&before, at, step[0], line),
                    8 => row::<8>(&before, at, step[0], line),
                    _ => {}
                }
            }
        });
    }
    let sizes = axes.map(|(i, _)| h.pixdim[i + 1]);
    for i in 0..3 {
        h.dim[i + 1] = new[i] as i16;
        h.pixdim[i + 1] = sizes[i];
    }
    let old = mat::rotation_part(&m);
    let product = |r: usize, c: usize| (0..3).fold(0.0, |s, k| s + old[r][k] * turn[k][c]);
    let new = [0, 1, 2].map(|r| [product(r, 0), product(r, 1), product(r, 2)]);
    let m = mat::with_origin(&new, corner);
    [h.srow_x, h.srow_y, h.srow_z] = [m[0], m[1], m[2]];
    h.qform_code = h.sform_code;
    let ([b, c, d], sign) = mat::quaternion(&m, prefs.freesurfer);
    (h.quatern_b, h.quatern_c, h.quatern_d) = (b, c, d);
    (h.qoffset_x, h.qoffset_y, h.qoffset_z) = (m[0][3], m[1][3], m[2][3]);
    h.pixdim[0] = sign;
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A sagittal image: every voxel keeps its place in the scanner.
    #[test]
    fn a_sagittal_image() {
        let (x, y, z) = (4usize, 3usize, 2usize);
        let mut h = NiftiHeader {
            dim: [3, x as i16, y as i16, z as i16, 1, 1, 1, 1],
            datatype: nifti::INT16,
            bitpix: 16,
            sform_code: 1,
            pixdim: [1.0, 2.0, 3.0, 4.0, 0.0, 0.0, 0.0, 0.0],
            srow_x: [0.0, 0.0, 4.0, -5.0],
            srow_y: [-2.0, 0.0, 0.0, 30.0],
            srow_z: [0.0, -3.0, 0.0, 40.0],
            ..NiftiHeader::default()
        };
        let mut voxels: Vec<u8> = (0..(x * y * z) as u16).flat_map(u16::to_le_bytes).collect();
        let place = |h: &NiftiHeader, v: [usize; 3]| {
            let v = [v[0] as f32, v[1] as f32, v[2] as f32, 1.0];
            mat::times_point(v, &h.sform())
        };
        let before = h.clone();
        assert!(turn(&mut h, &mut voxels, &Prefs::default()));
        assert_eq!(h.dim[1..4], [2, 4, 3]);
        assert_eq!(h.pixdim[1..4], [4.0, 2.0, 3.0]);
        let mut found = 0;
        for (i, v) in voxels.as_chunks::<2>().0.iter().enumerate() {
            let v = usize::from(u16::from_le_bytes(*v));
            let was = [v % x, v / x % y, v / (x * y)];
            let is = [i % 2, i / 2 % 4, i / 8];
            assert_eq!(place(&before, was), place(&h, is));
            found += 1;
        }
        assert_eq!(found, x * y * z);
        assert!(!turn(&mut h, &mut voxels, &Prefs::default()));
    }
}
