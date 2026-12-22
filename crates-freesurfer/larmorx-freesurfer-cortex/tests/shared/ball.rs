// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The closed test surfaces of this crate's golden cases, made with exact arithmetic (the same bytes
//! on every platform): the boundary of a ball of unit voxels, its corners in whole steps or moved
//! to the ball's sphere in quarter steps, and the binary triangle file.
#![allow(dead_code)]

use std::collections::{BTreeMap, BTreeSet};

/// The ball's radius (in voxels).
pub const R: i32 = 5;

/// The ball: the unit voxels whose centres are within `R` of the origin (`|2p + 1|^2 <= 4 R^2`).
pub fn ball() -> BTreeSet<[i32; 3]> {
    let mut s = BTreeSet::new();
    for x in -R..R {
        for y in -R..R {
            for z in -R..R {
                let d = (2 * x + 1).pow(2) + (2 * y + 1).pow(2) + (2 * z + 1).pow(2);
                if d <= 4 * R * R {
                    s.insert([x, y, z]);
                }
            }
        }
    }
    s
}

/// The boundary of the unit voxels `filled` (corners in whole steps): its grid points (sorted)
/// and two triangles per boundary square, each turning counter-clockwise seen from outside.
pub fn boundary(filled: &BTreeSet<[i32; 3]>) -> (Vec<[i32; 3]>, Vec<[i32; 3]>) {
    let mut squares: Vec<[[i32; 3]; 4]> = Vec::new();
    for &p in filled {
        for a in 0..3usize {
            let (b, cc) = ((a + 1) % 3, (a + 2) % 3);
            for d in [-1i32, 1] {
                let mut q = p;
                q[a] += d;
                if filled.contains(&q) {
                    continue;
                }
                let corner = |u: i32, w: i32| {
                    let mut r = p;
                    r[a] += i32::from(d > 0);
                    r[b] += u;
                    r[cc] += w;
                    r
                };
                let (p00, p10, p11, p01) = (corner(0, 0), corner(1, 0), corner(1, 1), corner(0, 1));
                squares.push(if d > 0 {
                    [p00, p10, p11, p01]
                } else {
                    [p00, p01, p11, p10]
                });
            }
        }
    }
    let points: BTreeSet<[i32; 3]> = squares.iter().flatten().copied().collect();
    let index: BTreeMap<[i32; 3], i32> = points
        .iter()
        .enumerate()
        .map(|(k, p)| (*p, k as i32))
        .collect();
    let mut faces = Vec::new();
    for s in &squares {
        let [a, b, c2, d] = s.map(|p| index[&p]);
        faces.push([a, b, c2]);
        faces.push([a, c2, d]);
    }
    (points.into_iter().collect(), faces)
}

/// A binary triangle file without tags (`f32` coordinates).
pub fn triangle_file(v: &[[f32; 3]], f: &[[i32; 3]]) -> Vec<u8> {
    let mut b = vec![0xff, 0xff, 0xfe];
    b.extend_from_slice(b"created by golden on Tue Dec 22 12:00:00 2026\n\n");
    b.extend_from_slice(&(v.len() as i32).to_be_bytes());
    b.extend_from_slice(&(f.len() as i32).to_be_bytes());
    for p in v {
        for &q in p {
            b.extend_from_slice(&q.to_be_bytes());
        }
    }
    for t in f {
        for &x in t {
            b.extend_from_slice(&x.to_be_bytes());
        }
    }
    b
}

/// The corners in whole steps (`ball`), or moved onto the sphere of radius `R` and rounded to
/// quarter steps (`round`: `round(4 R p / |p|) / 4`, the norm through the correctly rounded
/// `sqrt`).
pub fn corners(v: &[[i32; 3]], round: bool) -> Vec<[f32; 3]> {
    v.iter()
        .map(|p| {
            if !round {
                return p.map(|x| x as f32);
            }
            let n2 = f64::from(p[0] * p[0] + p[1] * p[1] + p[2] * p[2]);
            let n = n2.sqrt();
            p.map(|x| ((4.0 * f64::from(R) * f64::from(x) / n).round() / 4.0) as f32)
        })
        .collect()
}
