// SPDX-License-Identifier: Apache-2.0
//! An image's centroid and its principal axes (`specs/freesurfer-robust.md` §3).

use larmorx_core::defects::{FS_966, FS_967};
use larmorx_core::vnl_eigen::symmetric_eigensystem;
use larmorx_core::vnl_fixed::det3;
use larmorx_fs_core::mri::Mri;
use larmorx_fs_core::{Process, Stop};

use super::matrices::{end, short};
use crate::voxels::Reading;

/// The rows of a frame's voxels, slice after slice: `take(row, slice, values)`.
fn rows(p: &mut Process, m: &Mri, mut take: impl FnMut(usize, usize, &[f32])) -> Result<(), Stop> {
    let g = &m.geom;
    let [w, h, d] = [g.width, g.height, g.depth].map(|n| n.max(0) as usize);
    let from = Reading::of(p, m, 0)?;
    let mut row = vec![0f32; w];
    for z in 0..d {
        for y in 0..h {
            from.read((z * h + y) * w, &mut row);
            take(y, z, &row);
        }
    }
    Ok(())
}

/// `centroid(m)`: the centre of the intensities, the first voxel's place 1.
pub fn centroid(p: &mut Process, m: &Mri) -> Result<[f64; 3], Stop> {
    let outside = m.outside_val;
    let near = outside / 255.0;
    // (four sums over all voxels, each in their order)
    let mut sums = [0f64; 4];
    rows(p, m, |y, z, row| {
        let (y, z) = ((y + 1) as f64, (z + 1) as f64);
        for (x, v) in row.iter().enumerate() {
            let v = f64::from(*v);
            let v = if (v - outside).abs() < near { 0.0 } else { v };
            let terms = [v, (x + 1) as f64 * v, y * v, z * v];
            for (sum, term) in sums.iter_mut().zip(terms) {
                *sum += term;
            }
        }
    })?;
    let [n, x, y, z] = sums;
    let at = [x / n, y / n, z / n];
    if (at[0] + at[1] + at[2]).is_nan() {
        let what = format!(
            "CostFunctions::centroid is NAN (empty image? n = {} )",
            short(n)
        );
        return Err(end(p, &what));
    }
    Ok(at)
}

/// `orientation(m)`: the principal axes as the columns of a matrix, the longest first.
pub fn orientation(p: &mut Process, m: &Mri) -> Result<[[f64; 3]; 3], Stop> {
    let mut n = 0f64;
    let mut sums = [0f64; 9];
    rows(p, m, |y, z, row| {
        let (h, d) = (y as i64 + 1, z as i64 + 1);
        for (x, v) in row.iter().enumerate() {
            let w = x as i64 + 1;
            n += f64::from(*v);
            let by = [w, h, d, w * w, h * h, d * d, w * h, h * d, w * d];
            for (sum, by) in sums.iter_mut().zip(by) {
                *sum += f64::from(by as f32 * v);
            }
        }
    })?;
    let [x, y, z, xx, yy, zz, xy, yz, xz] = sums.map(|v| v / n);
    let covariance = [
        [xx - x * x, xy - x * y, xz - x * z],
        [xy - x * y, yy - y * y, yz - y * z],
        [xz - x * z, yz - y * z, zz - z * z],
    ];
    let all: Vec<f64> = covariance.into_iter().flatten().collect();
    let finite = all.iter().all(|v| v.is_finite());
    let reproduce = p.mode().reproduce();
    let e = symmetric_eigensystem(&all, 3);
    if !finite {
        let known = reproduce && !e.never_returns() && e.ierr == 0;
        let detail = if known {
            "FreeSurfer's axes"
        } else {
            "an error"
        };
        p.note(&FS_967, detail);
        if !known {
            let what = "CostFunctions::orientation: the image has an infinite or NaN voxel (no covariance)";
            return Err(end(p, what));
        }
    }
    let d = &e.values;
    let (mut largest, mut smallest) = (0, 0);
    for k in 1..3 {
        if d[largest] < d[k] {
            largest = k;
        }
        if d[smallest] > d[k] {
            smallest = k;
        }
    }
    let mut columns = [largest, 3 - smallest - largest, smallest];
    if largest == smallest {
        let detail = if reproduce {
            "FreeSurfer's numbers from beside the matrix"
        } else {
            "the three axes in their order"
        };
        p.note(&FS_966, detail);
        if !reproduce {
            columns = [0, 1, 2];
        }
    }
    // (a column past the third: the next numbers of the matrix as it is stored, then nothing of its own)
    let at = |r: usize, c: usize| e.vectors.get(r * 3 + c).copied().unwrap_or(0.0);
    let mut axes = [0, 1, 2].map(|r| columns.map(|c| at(r, c)));
    if det3(&axes) < 0.0 {
        axes.iter_mut().for_each(|r| r[0] = -r[0]);
    }
    Ok(axes)
}
