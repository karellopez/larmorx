// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! A volume's distances to a surface (`include/MRISdistancefield.h`'s `MRISDistanceField`; queue
//! item 3.5-19): each voxel's distance to the nearest face, up to a limit.
//!
//! FreeSurfer goes over the faces one after the other and lowers each voxel of a face's box
//! (its corners moved out by the limit and rounded) when the face is nearer than the voxel's
//! value, a `float`. The value a voxel ends with is the smallest of its faces' distances rounded
//! to `float`, whatever their order: so the slices are shared among the threads, and a face is
//! not measured from a voxel that is already nearer to another one than to the face's own box.

use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::utils::nint;

use crate::geomtools::Triangle;
use crate::par;

/// A face's box of voxels, both ends included: x, y, z.
type VoxelBox = [[i32; 3]; 2];

/// `std::max(a, b)`: `a` when either is a NaN.
fn cmax(a: f32, b: f32) -> f32 {
    if a < b { b } else { a }
}

/// `std::min(a, b)`.
fn cmin(a: f32, b: f32) -> f32 {
    if b < a { b } else { a }
}

fn corners(pos: &[[f32; 3]], face: &[i32; 3]) -> [[f32; 3]; 3] {
    face.map(|v| pos[v as usize])
}

/// `computeBB`: the corners' box, `max` farther on every side, each end rounded with `nint`.
fn face_box(g: &mut Globals, p: &[[f32; 3]; 3], max: f64) -> VoxelBox {
    let lo: [i32; 3] = std::array::from_fn(|i| {
        let m = cmin(cmin(p[0][i], p[1][i]), p[2][i]);
        nint(g, f64::from(m) - max)
    });
    let hi: [i32; 3] = std::array::from_fn(|i| {
        let m = cmax(cmax(p[0][i], p[1][i]), p[2][i]);
        nint(g, f64::from(m) + max)
    });
    [lo, hi]
}

/// How far a rounding error can bring a computed squared distance below the true one, with room:
/// `1e-11` of the largest term of its sums (each has some twenty roundings).
fn slack(t: &Triangle, max: f64) -> f64 {
    let m = t.size2() + max * max + 1.0;
    1e-11 * m
}

/// One face against the slices `z0..z1` of `field` (its first voxel is the slice `z0`'s).
fn measure(
    field: &mut [f32],
    (z0, z1): (i32, i32),
    dims: [i32; 3],
    p: &[[f32; 3]; 3],
    b: &VoxelBox,
    max: f64,
) {
    let [w, h, _] = dims;
    let (k0, k1) = (b[0][2].max(z0), b[1][2].min(z1 - 1));
    if k0 > k1 {
        return;
    }
    let t = Triangle::new(&p[0], &p[1], &p[2]);
    let slack = slack(&t, max);
    let lo: [f64; 3] = std::array::from_fn(|i| f64::from(p[0][i].min(p[1][i]).min(p[2][i])));
    let hi: [f64; 3] = std::array::from_fn(|i| f64::from(p[0][i].max(p[1][i]).max(p[2][i])));
    // the distance from a coordinate to the corners' box along an axis
    let off = |i: usize, x: i32| {
        let x = f64::from(x);
        (lo[i] - x).max(x - hi[i]).max(0.0)
    };
    let far = max * max + slack;
    for k in k0..=k1 {
        let dz = off(2, k);
        let dz2 = dz * dz;
        for j in b[0][1]..=b[1][1] {
            let dy = off(1, j);
            let dyz2 = dy * dy + dz2;
            if dyz2 > far {
                continue;
            }
            let row = ((k - z0) as usize * h as usize + j as usize) * w as usize;
            for i in b[0][0]..=b[1][0] {
                let v = &mut field[row + i as usize];
                let cur = f64::from(*v);
                let dx = off(0, i);
                if dx * dx + dyz2 > cur * cur + slack {
                    continue;
                }
                let d = t.distance(&[f64::from(i), f64::from(j), f64::from(k)]);
                if d < cur {
                    *v = d as f32;
                }
            }
        }
    }
}

/// Parts of the slices with about the same work: `n` is each slice's work.
fn balanced(threads: usize, n: &[u64]) -> Vec<(usize, usize)> {
    let total: u64 = n.iter().sum();
    let t = threads.min(n.len()).max(1) as u64;
    let mut parts = Vec::new();
    let (mut lo, mut sum) = (0, 0);
    for (k, x) in n.iter().enumerate() {
        sum += x;
        let done = parts.len() as u64 + 1;
        if done < t && sum * t >= total * done && k + 1 > lo {
            parts.push((lo, k + 1));
            lo = k + 1;
        }
    }
    if lo < n.len() {
        parts.push((lo, n.len()));
    }
    parts
}

/// `MRISDistanceField::Generate()` with `SetMaxDistance(max_distance)`: for every voxel of a volume
/// of `dims` (x fastest) the distance to the nearest of `faces`, at most `max_distance`; `pos` are
/// the vertices in voxels.
///
/// FreeSurfer clips a face's box to the volume, but a box that starts before the first row or slice
/// moves its first column instead (`minc[0]` written for `minc[1]` and `minc[2]`). Nothing comes of it:
/// a voxel at a negative place reads as 0 (`MRIgetVoxVal`'s `outside_val`), which no distance is
/// below, and the added columns are farther than the limit. So the box is clipped here.
pub fn surface_distance(
    g: &mut Globals,
    pos: &[[f32; 3]],
    faces: &[[i32; 3]],
    dims: [i32; 3],
    max_distance: f32,
) -> Vec<f32> {
    let [w, h, d] = dims;
    let (wu, hu, du) = (w as usize, h as usize, d as usize);
    let max = f64::from(max_distance);
    let mut field = vec![max_distance; wu * hu * du];
    let mut boxes = Vec::with_capacity(faces.len());
    let mut work = vec![1u64; du];
    for (n, f) in faces.iter().enumerate() {
        let full = face_box(g, &corners(pos, f), max);
        let b: VoxelBox = [
            full[0].map(|x| x.max(0)),
            std::array::from_fn(|i| full[1][i].min(dims[i] - 1)),
        ];
        if (0..3).all(|i| b[0][i] <= b[1][i]) {
            let area = u64::from((b[1][0] - b[0][0] + 1).unsigned_abs())
                * u64::from((b[1][1] - b[0][1] + 1).unsigned_abs());
            for x in &mut work[b[0][2] as usize..=b[1][2] as usize] {
                *x += area;
            }
            boxes.push((n as u32, b));
        }
    }
    let parts = balanced(g.threads, &work);
    let voxels: Vec<_> = parts
        .iter()
        .map(|&(a, b)| (a * wu * hu, b * wu * hu))
        .collect();
    let views = par::cut(&mut field, &voxels);
    par::run_parts(&parts, views, |z0, z1, view: &mut [f32]| {
        for (n, b) in &boxes {
            measure(
                view,
                (z0 as i32, z1 as i32),
                dims,
                &corners(pos, &faces[*n as usize]),
                b,
                max,
            );
        }
    });
    field
}

#[cfg(test)]
mod tests {
    use super::*;
    use larmorx_core::defects::UpstreamDefects;

    /// FreeSurfer's loop as it is written: every voxel of every box measured, in the faces' order.
    fn plain(
        g: &mut Globals,
        pos: &[[f32; 3]],
        faces: &[[i32; 3]],
        dims: [i32; 3],
        max: f32,
    ) -> Vec<f32> {
        let [w, h, d] = dims;
        let mut f = vec![max; (w * h * d) as usize];
        for face in faces {
            let p = corners(pos, face);
            let b = face_box(g, &p, f64::from(max));
            let t = Triangle::new(&p[0], &p[1], &p[2]);
            for i in b[0][0].max(0)..=b[1][0].min(w - 1) {
                for j in b[0][1].max(0)..=b[1][1].min(h - 1) {
                    for k in b[0][2].max(0)..=b[1][2].min(d - 1) {
                        let v = &mut f[((k * h + j) * w + i) as usize];
                        let x = t.distance(&[f64::from(i), f64::from(j), f64::from(k)]);
                        if x < f64::from(*v) {
                            *v = x as f32;
                        }
                    }
                }
            }
        }
        f
    }

    #[test]
    fn the_shared_slices_give_the_plain_loop_at_any_thread_count() {
        // triangles of many shapes: small, long, without area, partly outside the volume
        let mut s = 7u64;
        let mut u = || {
            s = s
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (s >> 40) as f32 / (1u64 << 24) as f32
        };
        for case in 0..12 {
            let dims = [19 + case, 23, 17];
            let max = [3.0f32, 1.5, 0.4, 6.0][case as usize % 4];
            let mut pos = Vec::new();
            let mut faces = Vec::new();
            for f in 0..120 {
                let at = [u() * 24.0 - 1.0, u() * 25.0 + 2.0, u() * 14.0 + 6.5];
                let size = [0.8, 3.0, 0.01, 9.0][f % 4];
                for k in 0..3 {
                    let q = [at[0] + size * u(), at[1] + size * u(), at[2] + size * u()];
                    pos.push(if k == 2 && f % 17 == 0 {
                        *pos.last().unwrap()
                    } else {
                        q
                    });
                }
                let n = pos.len() as i32;
                faces.push([n - 3, n - 2, n - 1]);
            }
            let mut g = Globals::new(UpstreamDefects::Fix);
            let want = plain(&mut g, &pos, &faces, dims, max);
            for threads in [1, 2, 5] {
                g.threads = threads;
                let got = surface_distance(&mut g, &pos, &faces, dims, max);
                assert!(
                    got.iter()
                        .zip(&want)
                        .all(|(a, b)| a.to_bits() == b.to_bits()),
                    "case {case}, {threads} threads"
                );
            }
        }
    }
}
