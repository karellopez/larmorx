// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `MRIgaussianSmooth` in place on a `float` volume, several times faster than line by line, the same
//! bits (track F relay 5; `utils/mrifilter.cpp` 2643 and 6517, as [`crate::conv`] ports them).
//!
//! FreeSurfer multiplies every line of `n` voxels by an `n` x `n` matrix of weights, one weight and
//! one sum at a time. Here:
//! - the weights that are exactly 0 (a Gaussian's tails, most of a 256 x 256 matrix) are left out: a
//!   sum that began at +0 is not changed by adding a zero;
//! - many sums run side by side, each adding its products in FreeSurfer's order: the voxels of a row
//!   of the image at once for the rows and slices, the line's new voxels at once for the columns;
//! - the columns and rows of one slice are smoothed together, so a slice is read once.
//!
//! Voxels that are no number, infinite or beyond 1e25 (a zero weight times one is not 0) go through
//! [`mri_gaussian_smooth`].

use std::io::Write;

use larmorx_core::wide::{self, Kernel};
use larmorx_core::x87::F80;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::Fatal;
use larmorx_freesurfer_core::matrix_ops::gaussian_matrix;
use larmorx_freesurfer_core::team;
use larmorx_freesurfer_mri::mri::{MRI_FLOAT, Mri};
use larmorx_freesurfer_volume::arith::Pair;

use crate::conv::mri_gaussian_smooth;

/// An axis' weights: `n` rows of `n` (`rows`), the same by column (`columns`), and for each row and
/// each column where its weights begin and end being other than 0.
struct Weights {
    n: usize,
    rows: Vec<f32>,
    columns: Vec<f32>,
    row: Vec<(usize, usize)>,
    column: Vec<(usize, usize)>,
}

impl Weights {
    fn new(n: usize, rows: Vec<f32>) -> Weights {
        let columns: Vec<f32> = (0..n * n).map(|k| rows[(k % n) * n + k / n]).collect();
        let spans = |m: &[f32]| {
            m.chunks_exact(n)
                .map(|r| {
                    let first = r.iter().position(|&x| x != 0.0).unwrap_or(0);
                    let end = r.iter().rposition(|&x| x != 0.0).map_or(0, |k| k + 1);
                    (first, end.max(first))
                })
                .collect()
        };
        Weights {
            n,
            row: spans(&rows),
            column: spans(&columns),
            rows,
            columns,
        }
    }

    /// The row FreeSurfer takes for the kernel's own weights (its number `n / 2`, counted from 1).
    fn middle(&self) -> Vec<f64> {
        if self.n < 2 {
            return vec![1.0];
        }
        let r = self.n / 2 - 1;
        self.rows[r * self.n..(r + 1) * self.n]
            .iter()
            .map(|&x| f64::from(x))
            .collect()
    }
}

/// The lines along the rows of `v` (each `weights.n` voxels), smoothed into `out`.
struct Along<'a> {
    weights: &'a Weights,
    v: &'a [f32],
    out: &'a mut [f32],
}

impl Kernel for Along<'_> {
    type Out = ();
    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        let w = self.weights;
        let lines = self.v.chunks_exact(w.n).zip(self.out.chunks_exact_mut(w.n));
        for (line, sums) in lines {
            sums.fill(0.0);
            for ((&x, by), &(a, b)) in line.iter().zip(w.columns.chunks_exact(w.n)).zip(&w.column) {
                for (s, &k) in sums[a..b].iter_mut().zip(&by[a..b]) {
                    *s += k * x;
                }
            }
        }
    }
}

/// The lines across the rows of `v` (`weights.n` rows of `width`), smoothed into `out`.
struct Across<'a> {
    weights: &'a Weights,
    width: usize,
    v: &'a [f32],
    out: &'a mut [f32],
}

impl Kernel for Across<'_> {
    type Out = ();
    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        let (w, width) = (self.weights, self.width);
        let row = |i: usize| &self.v[i * width..(i + 1) * width];
        let rows = w.rows.chunks_exact(w.n).zip(&w.row);
        for (sums, (k, &(a, b))) in self.out.chunks_exact_mut(width).zip(rows) {
            sums.fill(0.0);
            let mut i = a;
            // (four products at a time, added in the same order)
            while i + 4 <= b {
                let (k0, k1, k2, k3) = (k[i], k[i + 1], k[i + 2], k[i + 3]);
                let (v0, v1, v2, v3) = (row(i), row(i + 1), row(i + 2), row(i + 3));
                for (j, s) in sums.iter_mut().enumerate() {
                    *s = (((*s + k0 * v0[j]) + k1 * v1[j]) + k2 * v2[j]) + k3 * v3[j];
                }
                i += 4;
            }
            for (&k, i) in k[i..b].iter().zip(i..) {
                for (s, &x) in sums.iter_mut().zip(row(i)) {
                    *s += k * x;
                }
            }
        }
    }
}

fn floats(b: &[u8], to: &mut [f32]) {
    for (x, b) in to.iter_mut().zip(b.as_chunks::<4>().0) {
        *x = f32::from_le_bytes(*b);
    }
}

fn bytes(v: &[f32], to: &mut [u8]) {
    for (b, x) in to.as_chunks_mut::<4>().0.iter_mut().zip(v) {
        *b = x.to_le_bytes();
    }
}

/// `(float) ((long double) val / scale)`: the `double` quotient decides unless it is within a few
/// units of a `float`'s rounding boundary, or the result is no ordinary `float`.
#[inline(always)]
fn over(val: f32, scale: F80, near: f64) -> f32 {
    let q = f64::from(val) / near;
    let from_middle = (q.to_bits() & 0x1fff_ffff).abs_diff(0x1000_0000);
    if from_middle > 16 && (1e-37..1e38).contains(&q.abs()) {
        q as f32
    } else {
        (F80::from_f64(f64::from(val)) / scale).to_f32()
    }
}

/// Whether every voxel is a number that weights cannot take out of a `float`'s range.
fn ordinary(threads: usize, b: &[u8]) -> bool {
    let parts: Vec<&[u8]> = b.chunks(1 << 20).collect();
    team::map(threads, parts, |p| {
        p.as_chunks::<4>()
            .0
            .iter()
            .fold(true, |ok, b| ok & (f32::from_le_bytes(*b).abs() <= 1e25))
    })
    .iter()
    .all(|&x| x)
}

/// `MRIgaussianSmooth(mri, std, norm, mri)`: [`mri_gaussian_smooth`] with the volume as its own target
/// (`false`: refused, `norm` 0).
pub fn mri_gaussian_smooth_in_place(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    vol: &mut Mri,
    std: f64,
    norm: i32,
) -> Result<bool, Fatal> {
    let size = [vol.vg.width, vol.vg.height, vol.vg.depth].map(|n| n.max(0) as usize);
    let [w, h, d] = size;
    let whole = w * h * d * vol.nframes.max(0) as usize;
    let threads = g.threads.max(1);
    let plain = vol.mtype == MRI_FLOAT
        && whole > 0
        && (vol.vox_per_row, vol.vox_per_slice) == (w as u64, (w * h) as u64)
        && vol.vox_per_vol == (w * h * d) as u64
        && vol.chunk.as_ref().is_some_and(|c| c.len() == 4 * whole);
    if norm == 0
        || std.is_nan()
        || std <= 0.0
        || g.gdiag_no > 0
        || !plain
        || !ordinary(threads, vol.chunk.as_ref().expect("voxels"))
    {
        let done = mri_gaussian_smooth(g, out, err, Pair::Same(vol), std, norm)?;
        return Ok(!done.is_null());
    }
    let mut axes = Vec::with_capacity(3);
    for (n, step) in size
        .into_iter()
        .zip([vol.vg.xsize, vol.vg.ysize, vol.vg.zsize])
    {
        let voxels = (std / f64::from(step)) as f32;
        let m = gaussian_matrix(g, out, err, n as i32, voxels, 1, None)?;
        let Some(m) = m.into_new() else {
            return Ok(false);
        };
        let rows: Vec<f32> = (1..=n as i32)
            .flat_map(|r| (1..=n as i32).map(move |c| (r, c)))
            .map(|(r, c)| m.relt(r, c))
            .collect();
        if rows.iter().any(|x| !x.is_finite()) {
            let done = mri_gaussian_smooth(g, out, err, Pair::Same(vol), std, norm)?;
            return Ok(!done.is_null());
        }
        axes.push(Weights::new(n, rows));
    }
    // the kernel's sum, in long double: every product of the three middle rows
    let mut scale = F80::from(0.0f64);
    let [a, b, c] = [&axes[0], &axes[1], &axes[2]].map(Weights::middle);
    for &a in a.iter().filter(|&&x| x != 0.0) {
        for &b in b.iter().filter(|&&x| x != 0.0) {
            for &c in c.iter().filter(|&&x| x != 0.0) {
                scale += F80::from_f64(a * b * c);
            }
        }
    }
    let near = scale.to_f64();
    let chunk = vol.chunk.as_mut().expect("voxels");
    let slice = 4 * w * h;
    for volume in chunk.chunks_exact_mut(slice * d) {
        // the columns and rows, slice by slice
        team::run(threads, volume.chunks_exact_mut(slice).collect(), |s| {
            let mut v = vec![0.0f32; w * h];
            let mut to = vec![0.0f32; w * h];
            floats(s, &mut v);
            wide::run(Along {
                weights: &axes[0],
                v: &v,
                out: &mut to,
            });
            wide::run(Across {
                weights: &axes[1],
                width: w,
                v: &to,
                out: &mut v,
            });
            bytes(&v, s);
        });
        // the slices, some rows at a time (a few MiB), then the division
        let batch = (4 * threads).max(16);
        for y0 in (0..h).step_by(batch) {
            let rows: Vec<usize> = (y0..h.min(y0 + batch)).collect();
            let shared: &[u8] = volume;
            let done = team::map(threads, rows, |y| {
                let mut v = vec![0.0f32; w * d];
                let mut to = vec![0.0f32; w * d];
                for (z, v) in v.chunks_exact_mut(w).enumerate() {
                    floats(&shared[slice * z + 4 * w * y..][..4 * w], v);
                }
                wide::run(Across {
                    weights: &axes[2],
                    width: w,
                    v: &v,
                    out: &mut to,
                });
                for x in &mut to {
                    *x = over(*x, scale, near);
                }
                to
            });
            let slices: Vec<(usize, &mut [u8])> =
                volume.chunks_exact_mut(slice).enumerate().collect();
            team::run(threads, slices, |(z, s)| {
                for (y, rows) in (y0..).zip(&done) {
                    bytes(&rows[z * w..][..w], &mut s[4 * w * y..][..4 * w]);
                }
            });
        }
    }
    Ok(true)
}
