// SPDX-License-Identifier: Apache-2.0
//! The smoothness sums over each node's 26 neighbours (§4.4's energy and §4.7 step 3's direction),
//! laid out for speed (FREE: relay 37).
//!
//! Each node's sum is the same sequence of operations in the same order as one node at a time:
//! its neighbours in the order of the clamped loops (x, then y, then z from -1 to 1), each term
//! added to that node's own running sum. What changes is only the layout and the grouping: the
//! displacements by component (structure of arrays), and `N` neighbouring inner nodes' sums carried
//! side by side, so that their chains of additions overlap and the lanes vectorise. So the sums are
//! the same bits as before.

use larmorx_core::wide::{self, Kernel};
use rayon::prelude::*;

use crate::reg::P3;

/// Values by component (FREE: structure of arrays).
pub type Soa = [Vec<f64>; 3];

/// `out[a][i] = p[i][a] - orig[i][a]`.
pub fn displacements(p: &[P3], orig: &[P3], out: &mut Soa) {
    for (a, o) in out.iter_mut().enumerate() {
        o.resize(p.len(), 0.0);
        o.par_iter_mut()
            .enumerate()
            .with_min_len(4096)
            .for_each(|(i, v)| *v = p[i][a] - orig[i][a]);
    }
}

/// The 26 neighbours of node `(x, y, z)` in the order of the clamped loops (x, then y, then z
/// from -1 to 1, the node itself left out), each coordinate clamped to the grid.
pub fn clamped(x: usize, y: usize, z: usize, [nx, ny, nz]: [usize; 3]) -> [usize; 26] {
    let mut out = [0usize; 26];
    let mut k = 0;
    for dx in -1i64..=1 {
        let qx = (x as i64 + dx).clamp(0, nx as i64 - 1) as usize;
        for dy in -1i64..=1 {
            let qy = (y as i64 + dy).clamp(0, ny as i64 - 1) as usize;
            for dz in -1i64..=1 {
                if dx == 0 && dy == 0 && dz == 0 {
                    continue;
                }
                let qz = (z as i64 + dz).clamp(0, nz as i64 - 1) as usize;
                out[k] = (qx * ny + qy) * nz + qz;
                k += 1;
            }
        }
    }
    out
}

/// `sum_q |d_q - d_i|^2` over the 26 neighbours of every node `i` of row `(x, y)` into `out`, in
/// the copy compiled for the processor's vectors.
pub fn squares_row(d: &Soa, at: [usize; 2], dims: [usize; 3], out: &mut [f64]) {
    wide::run(Squares { d, at, dims, out });
}

struct Squares<'a> {
    d: &'a Soa,
    at: [usize; 2],
    dims: [usize; 3],
    out: &'a mut [f64],
}

impl Kernel for Squares<'_> {
    type Out = ();

    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        if BYTES == 64 {
            self.lanes::<8>();
        } else {
            self.lanes::<4>();
        }
    }
}

impl Squares<'_> {
    #[inline(always)]
    fn lanes<const N: usize>(self) {
        let (d, offs) = (
            self.d,
            crate::reg::neighbour_offsets(self.dims[1], self.dims[2]),
        );
        row::<_, N>(
            self.at,
            self.dims,
            &offs,
            |i| squares_block(d, i, &offs),
            |i, nb| squares_one(d, i, nb),
            self.out,
        );
    }
}

/// `sum_q (d_q - d_i)` by component, as [`squares_row`].
pub fn differences_row(d: &Soa, at: [usize; 2], dims: [usize; 3], out: &mut [P3]) {
    wide::run(Differences { d, at, dims, out });
}

struct Differences<'a> {
    d: &'a Soa,
    at: [usize; 2],
    dims: [usize; 3],
    out: &'a mut [P3],
}

impl Kernel for Differences<'_> {
    type Out = ();

    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        if BYTES == 64 {
            self.lanes::<8>();
        } else {
            self.lanes::<4>();
        }
    }
}

impl Differences<'_> {
    #[inline(always)]
    fn lanes<const N: usize>(self) {
        let (d, offs) = (
            self.d,
            crate::reg::neighbour_offsets(self.dims[1], self.dims[2]),
        );
        row::<_, N>(
            self.at,
            self.dims,
            &offs,
            |i| differences_block(d, i, &offs),
            |i, nb| differences_one(d, i, nb),
            self.out,
        );
    }
}

/// Every node's sums of row `(x, y)` into `out[z]`: `block(i)` for the `N` inner nodes from `i`
/// (`N` at least 1),
/// `one(i, neighbours)` for any other node (the grid's faces from the clamped neighbours, the
/// inner nodes left over from the plain offsets).
#[inline(always)]
pub fn row<R: Copy, const N: usize>(
    [x, y]: [usize; 2],
    dims: [usize; 3],
    offs: &[isize; 26],
    block: impl Fn(usize) -> [R; N],
    one: impl Fn(usize, &[usize; 26]) -> R,
    out: &mut [R],
) {
    let [nx, ny, nz] = dims;
    let base = (x * ny + y) * nz;
    let mut z = 0;
    if x > 0 && y > 0 && x + 1 < nx && y + 1 < ny && nz >= 3 {
        out[0] = one(base, &clamped(x, y, 0, dims));
        z = 1;
        while z + N < nz {
            out[z..z + N].copy_from_slice(&block(base + z));
            z += N;
        }
        while z + 1 < nz {
            let i = base + z;
            out[z] = one(i, &std::array::from_fn(|k| (i as isize + offs[k]) as usize));
            z += 1;
        }
    }
    while z < nz {
        out[z] = one(base + z, &clamped(x, y, z, dims));
        z += 1;
    }
}

/// The `N` nodes' components from `i`.
#[inline(always)]
fn lanes<const N: usize>(v: &[f64], i: usize) -> [f64; N] {
    v[i..i + N].try_into().expect("N lanes")
}

/// `sum_q |d_q - d_i|^2` of the `N` inner nodes from `i`.
#[inline(always)]
pub fn squares_block<const N: usize>(d: &Soa, i: usize, offs: &[isize; 26]) -> [f64; N] {
    let c = [
        lanes::<N>(&d[0], i),
        lanes::<N>(&d[1], i),
        lanes::<N>(&d[2], i),
    ];
    let mut s = [0.0f64; N];
    for &o in offs {
        let q = (i as isize + o) as usize;
        let v = [
            lanes::<N>(&d[0], q),
            lanes::<N>(&d[1], q),
            lanes::<N>(&d[2], q),
        ];
        for l in 0..N {
            let e0 = v[0][l] - c[0][l];
            let e1 = v[1][l] - c[1][l];
            let e2 = v[2][l] - c[2][l];
            s[l] += e0 * e0 + e1 * e1 + e2 * e2;
        }
    }
    s
}

/// `sum_q |d_q - d_i|^2` of node `i` over `nb`.
#[inline(always)]
pub fn squares_one(d: &Soa, i: usize, nb: &[usize; 26]) -> f64 {
    let c = [d[0][i], d[1][i], d[2][i]];
    let mut s = 0.0f64;
    for &q in nb {
        let e0 = d[0][q] - c[0];
        let e1 = d[1][q] - c[1];
        let e2 = d[2][q] - c[2];
        s += e0 * e0 + e1 * e1 + e2 * e2;
    }
    s
}

/// `sum_q (d_q - d_i)` by component of the `N` inner nodes from `i`.
#[inline(always)]
pub fn differences_block<const N: usize>(d: &Soa, i: usize, offs: &[isize; 26]) -> [P3; N] {
    let c = [
        lanes::<N>(&d[0], i),
        lanes::<N>(&d[1], i),
        lanes::<N>(&d[2], i),
    ];
    let mut s = [[0.0f64; N]; 3];
    for &o in offs {
        let q = (i as isize + o) as usize;
        for a in 0..3 {
            let v = lanes::<N>(&d[a], q);
            for l in 0..N {
                s[a][l] += v[l] - c[a][l];
            }
        }
    }
    std::array::from_fn(|l| [s[0][l], s[1][l], s[2][l]])
}

/// `sum_q (d_q - d_i)` by component of node `i` over `nb`.
#[inline(always)]
pub fn differences_one(d: &Soa, i: usize, nb: &[usize; 26]) -> P3 {
    let mut s = [0.0f64; 3];
    for &q in nb {
        for a in 0..3 {
            s[a] += d[a][q] - d[a][i];
        }
    }
    s
}
