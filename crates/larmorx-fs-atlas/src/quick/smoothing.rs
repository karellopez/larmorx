// SPDX-License-Identifier: Apache-2.0
//! The direction's smoothing (§4.7 step 6) on a coarser grid (FREE: relay 51).
//!
//! A direction smoothed over `s` nodes (13 at 256 averages) holds nothing finer than that, so its values at every
//! node are more than are needed: here they are made every `h` nodes along each axis (`h` a third of `s`), and a
//! cubic B-spline puts the others between them. The coarse values are not samples of the smoothed field but the
//! spline's coefficients: for each place of an input node between two coarse ones, those whose spline lies nearest to
//! the kernel ([`Coarse::new`], least squares), so the whole is the kernel itself within 3e-5 of its sum. The first
//! axis costs a quarter of the plain sum, the second a sixteenth, the third a sixty-fourth, and the last step gives
//! the direction a row at a time.

use larmorx_core::wide::{self, Kernel};
use rayon::prelude::*;

use super::lanes::Aligned;
use crate::reg::D3;

/// The coarse nodes a node's value is made of, along one axis.
const NEAR: usize = 4;

/// A kernel's smoothing by way of a coarser grid.
pub struct Coarse {
    /// The nodes between two coarse ones.
    pub step: usize,
    /// The weights of the inputs `reach` before a coarse node to `reach` after it.
    taps: Vec<f32>,
    reach: usize,
    /// The coarse nodes' shares in a node `k` after one.
    shares: Vec<[f32; NEAR]>,
}

/// The cubic B-spline's shares of the coarse nodes -1, 0, 1 and 2 at `f` from 0 to 1.
fn spline(f: f64) -> [f64; NEAR] {
    let (f2, f3) = (f * f, f * f * f);
    let b = 1.0 - f;
    [
        b * b * b / 6.0,
        (3.0 * f3 - 6.0 * f2 + 4.0) / 6.0,
        (3.0 * f + 3.0 * f2 - 3.0 * f3 + 1.0) / 6.0,
        f3 / 6.0,
    ]
}

impl Coarse {
    /// The smoothing by `kernel` (an odd number of taps) over every `step`-th node.
    pub fn new(kernel: &[f32], step: usize) -> Coarse {
        let half = kernel.len() / 2;
        let reach = half + 4 * step;
        let (h, half_, reach_) = (step as i64, half as i64, reach as i64);
        let shares: Vec<[f64; NEAR]> = (0..step).map(|k| spline(k as f64 / h as f64)).collect();
        // the spline of coarse node 0 at node `n`
        let at = |n: i64| {
            let t = 1 - n.div_euclid(h);
            if (0..NEAR as i64).contains(&t) {
                shares[n.rem_euclid(h) as usize][t as usize]
            } else {
                0.0
            }
        };
        // the splines' products with each other, by how far apart they are (0 from 4 coarse nodes on)
        let along: Vec<f64> = (0..NEAR as i64)
            .map(|d| (-2 * h..6 * h).map(|n| at(n) * at(n - d * h)).sum())
            .collect();
        let far = reach_ / h + 4;
        let n = (2 * far + 1) as usize;
        // the products' matrix as `L L'`, its rows from the fourth before the diagonal on
        let mut l = vec![[0.0f64; NEAR]; n];
        for i in 0..n {
            for d in (0..NEAR.min(i + 1)).rev() {
                let j = i - d;
                let mut v = along[d];
                for k in j.saturating_sub(NEAR - 1).max(i.saturating_sub(NEAR - 1))..j {
                    v -= l[i][i - k] * l[j][j - k];
                }
                l[i][d] = if d == 0 { v.sqrt() } else { v / l[j][0] };
            }
        }
        let mut taps = vec![0.0f32; 2 * reach + 1];
        for r in 0..h {
            // the coefficients whose spline is nearest to the kernel around node `r`
            let mut a: Vec<f64> = (-far..=far)
                .map(|j| {
                    (-half_..=half_)
                        .map(|u| f64::from(kernel[(u + half_) as usize]) * at(u + r - j * h))
                        .sum()
                })
                .collect();
            for i in 0..n {
                for d in 1..NEAR.min(i + 1) {
                    a[i] -= l[i][d] * a[i - d];
                }
                a[i] /= l[i][0];
            }
            for i in (0..n).rev() {
                for d in 1..NEAR.min(n - i) {
                    a[i] -= l[i + d][d] * a[i + d];
                }
                a[i] /= l[i][0];
            }
            for (j, a) in (-far..=far).zip(a) {
                // (the tap of the input at `r` for the coarse node at `j h`)
                let q = r - j * h + reach_;
                if let Some(tap) = usize::try_from(q).ok().and_then(|q| taps.get_mut(q)) {
                    *tap = a as f32;
                }
            }
        }
        Coarse {
            step,
            taps,
            reach,
            shares: shares.iter().map(|s| s.map(|v| v as f32)).collect(),
        }
    }

    /// The coarse nodes along an axis of `n` nodes: one before its first and two after its last.
    fn count(&self, n: usize) -> usize {
        (n - 1) / self.step + NEAR
    }
}

/// Buffers kept between calls.
#[derive(Default)]
pub struct Bufs {
    once: Aligned<f32>,
    twice: Aligned<f32>,
    /// The coarse directions' components.
    coarse: [Aligned<f32>; 3],
}

/// The field whose components are `c` (extents `dims`, the last axis fastest) smoothed, into `out`.
pub fn smooth(
    c: [&[f32]; 3],
    [nx, ny, nz]: [usize; 3],
    k: &Coarse,
    bufs: &mut Bufs,
    out: &mut [D3],
) {
    let [mx, my, mz] = [nx, ny, nz].map(|n| k.count(n));
    let Bufs {
        once,
        twice,
        coarse,
    } = bufs;
    for (c, coarse) in c.into_iter().zip(coarse.iter_mut()) {
        slowest(c, [nz, ny, nx], k, once);
        slowest(once, [nz, mx, ny], k, twice);
        coarse.size(mx * my * mz);
        (coarse.par_chunks_mut(mz))
            .zip(twice.par_chunks(nz))
            .with_min_len(32)
            .for_each_init(Vec::new, |buf, (out, row)| {
                wide::run(Row { row, k, out, buf })
            });
    }
    let coarse = &*coarse;
    let tables = Tables::new(k, nz);
    (out.par_chunks_mut(ny * nz))
        .enumerate()
        .for_each_init(Between::default, |b, (x, out)| {
            wide::run(Finer {
                coarse,
                k,
                dims: [ny, nz],
                coarse_dims: [my, mz],
                x,
                tables: &tables,
                b,
                out,
            });
        });
}

/// The field whose components are `c` smoothed by `kernel` itself, for one of few taps: along the slowest axis for a row
/// of all slabs at a time, then along the other two for a slab at a time.
///
/// (The rows that a sum reads lie a power of two apart in memory and would push each other out of the caches: they are
/// brought together first, 64 KB on a head's grid.)
pub fn plain(
    c: [&[f32]; 3],
    [nx, ny, nz]: [usize; 3],
    kernel: &[f32],
    bufs: &mut Bufs,
    out: &mut [D3],
) {
    let once = &mut bufs.once;
    once.size(3 * nx * ny * nz);
    (once.par_chunks_mut(3 * nx * nz).enumerate()).for_each_init(
        Aligned::default,
        |rows, (y, out)| {
            wide::run(Slowest {
                c,
                dims: [nx, ny, nz],
                kernel,
                y,
                rows,
                out,
            });
        },
    );
    let once = &*once;
    (out.par_chunks_mut(ny * nz).enumerate()).for_each_init(SlabBufs::default, |b, (x, out)| {
        wide::run(PlainSlab {
            once,
            dims: [nx, ny, nz],
            kernel,
            x,
            b,
            out,
        });
    });
}

/// Row `y` of every slab smoothed along the slowest axis: the first component's rows, slab after slab, then the others'.
struct Slowest<'a> {
    c: [&'a [f32]; 3],
    dims: [usize; 3],
    kernel: &'a [f32],
    y: usize,
    rows: &'a mut Aligned<f32>,
    out: &'a mut [f32],
}

/// The place of tap `q` for the output `at` along an axis of `n`: the nearest one past the ends.
#[inline(always)]
fn near(at: usize, q: usize, half: usize, n: usize) -> usize {
    (at + q).saturating_sub(half).min(n - 1)
}

impl Kernel for Slowest<'_> {
    type Out = ();

    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        let Slowest {
            c,
            dims: [nx, ny, nz],
            kernel,
            y,
            rows,
            out,
        } = self;
        let half = kernel.len() / 2;
        rows.size(nx * nz);
        for (c, out) in c.into_iter().zip(out.chunks_exact_mut(nx * nz)) {
            for (x, row) in rows.chunks_exact_mut(nz).enumerate() {
                row.copy_from_slice(&c[(x * ny + y) * nz..][..nz]);
            }
            for (x, out) in out.chunks_exact_mut(nz).enumerate() {
                whole_run(rows, |q| near(x, q, half, nx) * nz, kernel, out);
            }
        }
    }
}

/// One thread's slab, the same after the second axis, and a row of each component after the third.
#[derive(Default)]
struct SlabBufs {
    slab: Aligned<f32>,
    twice: Aligned<f32>,
    padded: Vec<f32>,
    fine: [Aligned<f32>; 3],
}

struct PlainSlab<'a> {
    once: &'a [f32],
    dims: [usize; 3],
    kernel: &'a [f32],
    x: usize,
    b: &'a mut SlabBufs,
    out: &'a mut [D3],
}

/// The sums over the taps, in their order from 0, of runs of neighbouring numbers: tap `q`'s run begins at `from(q)` in
/// `src`; as many as fit in blocks of `N` from place `i` on. The first place left.
#[inline(always)]
fn runs<const N: usize>(
    src: &[f32],
    from: impl Fn(usize) -> usize,
    kernel: &[f32],
    out: &mut [f32],
    mut i: usize,
) -> usize {
    while i + N <= out.len() {
        let mut sum = [0.0f32; N];
        for (q, &k) in kernel.iter().enumerate() {
            let v: &[f32; N] = src[from(q) + i..].first_chunk().expect("a run");
            for l in 0..N {
                sum[l] += v[l] * k;
            }
        }
        out[i..i + N].copy_from_slice(&sum);
        i += N;
    }
    i
}

#[inline(always)]
fn whole_run(src: &[f32], from: impl Fn(usize) -> usize + Copy, kernel: &[f32], out: &mut [f32]) {
    let i = runs::<64>(src, from, kernel, out, 0);
    let i = runs::<16>(src, from, kernel, out, i);
    runs::<1>(src, from, kernel, out, i);
}

impl Kernel for PlainSlab<'_> {
    type Out = ();

    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        let PlainSlab {
            once,
            dims: [nx, ny, nz],
            kernel,
            x,
            b,
            out,
        } = self;
        let (plane, half) = (ny * nz, kernel.len() / 2);
        b.slab.size(plane);
        b.twice.size(3 * plane);
        for (a, twice) in b.twice.chunks_exact_mut(plane).enumerate() {
            for (y, row) in b.slab.chunks_exact_mut(nz).enumerate() {
                row.copy_from_slice(&once[((3 * y + a) * nx + x) * nz..][..nz]);
            }
            for (y, out) in twice.chunks_exact_mut(nz).enumerate() {
                whole_run(&b.slab, |q| near(y, q, half, ny) * nz, kernel, out);
            }
        }
        for fine in &mut b.fine {
            fine.size(nz);
        }
        for (y, out) in out.chunks_exact_mut(nz).enumerate() {
            for (twice, fine) in b.twice.chunks_exact(plane).zip(&mut b.fine) {
                let row = &twice[y * nz..(y + 1) * nz];
                b.padded.clear();
                b.padded.resize(half, row[0]);
                b.padded.extend_from_slice(row);
                b.padded.resize(nz + kernel.len(), row[nz - 1]);
                whole_run(&b.padded, |q| q, kernel, fine);
            }
            let [x, y, z] = &b.fine;
            together([x, y, z], out);
        }
    }
}

/// The coarse values along the slowest axis of `data` (extents `[w, h, d]`, the first fastest) into `out` with the two
/// slower axes exchanged (extents `[w, coarse, h]`).
fn slowest(data: &[f32], [w, h, d]: [usize; 3], k: &Coarse, out: &mut Aligned<f32>) {
    let m = k.count(d);
    out.size(w * m * h);
    (out.par_chunks_mut(w * m).enumerate()).for_each_init(Aligned::default, |buf, (y, out)| {
        wide::run(Columns {
            src: &data[y * w..],
            stride: w * h,
            lines: d,
            w,
            k,
            out,
            buf,
        });
    });
}

/// The input of coarse node `j`'s tap `q` along an axis of `n` nodes: the nearest one past the ends.
#[inline(always)]
fn input(j: usize, q: usize, k: &Coarse, n: usize) -> usize {
    let at = ((j * k.step + q) as i64) - (k.reach + k.step) as i64;
    at.clamp(0, n as i64 - 1) as usize
}

struct Columns<'a> {
    src: &'a [f32],
    stride: usize,
    lines: usize,
    w: usize,
    k: &'a Coarse,
    out: &'a mut [f32],
    buf: &'a mut Aligned<f32>,
}

impl Kernel for Columns<'_> {
    type Out = ();

    #[inline(always)]
    fn run<const BYTES: usize>(mut self) {
        // (four vectors of sums at a time: an addition waits for the one before it)
        let mut x = 0;
        if BYTES == 64 {
            x = self.blocks::<64>(x);
        }
        x = self.blocks::<32>(x);
        x = self.blocks::<16>(x);
        self.blocks::<1>(x);
    }
}

impl Columns<'_> {
    /// Blocks of `N` columns from column `x` on, while they fit: the first column left.
    #[inline(always)]
    fn blocks<const N: usize>(&mut self, mut x: usize) -> usize {
        let (k, w) = (self.k, self.w);
        let m = self.out.len() / w;
        let all = (m - 1) * k.step + k.taps.len();
        while x + N <= w {
            // the block's inputs side by side, the ends repeated
            self.buf.size(all * N);
            for (at, to) in self.buf.as_chunks_mut::<N>().0.iter_mut().enumerate() {
                let from = input(0, at, k, self.lines) * self.stride + x;
                to.copy_from_slice(&self.src[from..from + N]);
            }
            for j in 0..m {
                let mut sum = [0.0f32; N];
                let from = &self.buf[j * k.step * N..];
                for (v, &t) in from.as_chunks::<N>().0.iter().zip(&k.taps) {
                    for l in 0..N {
                        sum[l] += v[l] * t;
                    }
                }
                self.out[j * w + x..j * w + x + N].copy_from_slice(&sum);
            }
            x += N;
        }
        x
    }
}

/// A row's coarse values along itself.
struct Row<'a> {
    row: &'a [f32],
    k: &'a Coarse,
    out: &'a mut [f32],
    buf: &'a mut Vec<f32>,
}

impl Kernel for Row<'_> {
    type Out = ();

    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        const L: usize = 16;
        let Row { row, k, out, buf } = self;
        let all = (out.len() - 1) * k.step + k.taps.len();
        buf.clear();
        buf.extend((0..all).map(|at| row[input(0, at, k, row.len())]));
        for (j, out) in out.iter_mut().enumerate() {
            let v = &buf[j * k.step..j * k.step + k.taps.len()];
            let mut sum = [0.0f32; L];
            let (blocks, rest) = v.as_chunks::<L>();
            let (taps, taps_rest) = k.taps.as_chunks::<L>();
            for (v, t) in blocks.iter().zip(taps) {
                for l in 0..L {
                    sum[l] += v[l] * t[l];
                }
            }
            for l in 0..rest.len() {
                sum[l] += rest[l] * taps_rest[l];
            }
            let mut n = L / 2;
            while n > 0 {
                for l in 0..n {
                    sum[l] += sum[l + n];
                }
                n /= 2;
            }
            *out = sum[0];
        }
    }
}

/// The shares of the coarse nodes in each node of a row, one list for each of the four.
struct Tables([Vec<f32>; NEAR]);

impl Tables {
    fn new(k: &Coarse, n: usize) -> Tables {
        Tables(std::array::from_fn(|t| {
            (0..n).map(|z| k.shares[z % k.step][t]).collect()
        }))
    }
}

/// One thread's values between coarse and fine.
#[derive(Default)]
struct Between {
    slab: Vec<f32>,
    row: Vec<f32>,
    repeated: Vec<f32>,
    fine: [Vec<f32>; 3],
}

/// Slab `x` of the fine directions.
struct Finer<'a> {
    coarse: &'a [Aligned<f32>; 3],
    k: &'a Coarse,
    dims: [usize; 2],
    coarse_dims: [usize; 2],
    x: usize,
    tables: &'a Tables,
    b: &'a mut Between,
    out: &'a mut [D3],
}

/// `out := sum of four runs of `v`, each `step` after the one before, by their shares.
#[inline(always)]
fn mix(v: &[f32], step: usize, by: [f32; NEAR], out: &mut [f32]) {
    let n = out.len();
    let (a, b, c, d) = (
        &v[..n],
        &v[step..step + n],
        &v[2 * step..2 * step + n],
        &v[3 * step..3 * step + n],
    );
    for i in 0..n {
        out[i] = (a[i] * by[0] + b[i] * by[1]) + (c[i] * by[2] + d[i] * by[3]);
    }
}

#[inline(always)]
fn mix_each(v: &[f32], step: usize, [ta, tb, tc, td]: [&[f32]; NEAR], out: &mut [f32]) {
    let n = out.len();
    let (a, b, c, d) = (
        &v[..n],
        &v[step..step + n],
        &v[2 * step..2 * step + n],
        &v[3 * step..3 * step + n],
    );
    let (ta, tb, tc, td) = (&ta[..n], &tb[..n], &tc[..n], &td[..n]);
    for i in 0..n {
        out[i] = (a[i] * ta[i] + b[i] * tb[i]) + (c[i] * tc[i] + d[i] * td[i]);
    }
}

#[inline(always)]
fn together([x, y, z]: [&[f32]; 3], out: &mut [D3]) {
    let n = out.len();
    let (x, y, z) = (&x[..n], &y[..n], &z[..n]);
    for i in 0..n {
        out[i] = [x[i], y[i], z[i]];
    }
}

impl Kernel for Finer<'_> {
    type Out = ();

    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        let Finer {
            coarse,
            k,
            dims: [ny, nz],
            coarse_dims: [my, mz],
            x,
            tables,
            b,
            out,
        } = self;
        let h = k.step;
        let plane = my * mz;
        b.slab.resize(3 * plane, 0.0);
        for (slab, c) in b.slab.chunks_exact_mut(plane).zip(coarse) {
            mix(&c[x / h * plane..], plane, k.shares[x % h], slab);
        }
        b.row.resize(mz, 0.0);
        b.repeated.resize(mz * h, 0.0);
        for fine in &mut b.fine {
            fine.resize(nz, 0.0);
        }
        let [ta, tb, tc, td] = tables.0.each_ref().map(|t| &t[..]);
        for y in 0..ny {
            for (slab, fine) in b.slab.chunks_exact(plane).zip(&mut b.fine) {
                mix(&slab[y / h * mz..], mz, k.shares[y % h], &mut b.row);
                for (to, &v) in b.repeated.chunks_exact_mut(h).zip(&b.row) {
                    to.fill(v);
                }
                mix_each(&b.repeated, h, [ta, tb, tc, td], fine);
            }
            let fine = b.fine.each_ref().map(|v| &v[..]);
            together(fine, &mut out[y * nz..(y + 1) * nz]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::image::{convolve_axis, gaussian_kernel};

    /// The way over the coarse grid is the kernel's own sum within 3e-5 of the largest input, everywhere, the
    /// grid's ends included; the same bits in every copy.
    #[test]
    fn the_coarse_way_is_the_kernels() {
        let mut s = 0x2545_f491_4f6c_dd1du64;
        for (averages, step, dims) in [
            (256.0f64, 4, [36, 33, 40]),
            (64.0, 2, [21, 30, 32]),
            (64.0, 2, [32, 17, 19]),
        ] {
            let sigma: f64 = (2.0 * averages / std::f64::consts::PI).sqrt();
            let kernel = gaussian_kernel(sigma);
            let k = Coarse::new(&kernel, step);
            let [nx, ny, nz] = dims;
            let c: [Vec<f32>; 3] = std::array::from_fn(|_| {
                (0..nx * ny * nz)
                    .map(|_| {
                        s ^= s << 13;
                        s ^= s >> 7;
                        s ^= s << 17;
                        ((s >> 40) as f32 / (1u32 << 23) as f32) - 1.0
                    })
                    .collect()
            });
            let mut first: Option<Vec<D3>> = None;
            for w in wide::widths() {
                wide::limit(w);
                let mut out = vec![[0.0f32; 3]; nx * ny * nz];
                let fields = c.each_ref().map(|c| &c[..]);
                smooth(fields, dims, &k, &mut Bufs::default(), &mut out);
                if let Some(first) = &first {
                    let same = |(a, b): (&D3, &D3)| a.map(f32::to_bits) == b.map(f32::to_bits);
                    assert!(first.iter().zip(&out).all(same), "{w:?}");
                } else {
                    let gd = [nz, ny, nx];
                    for (a, c) in c.iter().enumerate() {
                        let v =
                            (0..3).fold(c.clone(), |v, axis| convolve_axis(&v, gd, &kernel, axis));
                        for (i, (v, o)) in v.iter().zip(&out).enumerate() {
                            let off = (v - o[a]).abs();
                            assert!(off < 3e-5, "{averages} {dims:?} {i}: {v} {}", o[a]);
                        }
                    }
                    first = Some(out);
                }
            }
            wide::limit(wide::Width::Avx512);
        }
    }

    /// The kernel itself a slab at a time gives the plain passes' numbers, every bit, in every copy.
    #[test]
    fn a_slab_at_a_time() {
        let mut s = 0x2545_f491_4f6c_dd1du64;
        for (averages, dims) in [
            (16.0f64, [21, 30, 70]),
            (1.0, [9, 5, 19]),
            (4.0, [6, 40, 33]),
        ] {
            let kernel = gaussian_kernel((2.0 * averages / std::f64::consts::PI).sqrt());
            let n = dims.iter().product();
            let c: [Vec<f32>; 3] = std::array::from_fn(|_| {
                (0..n)
                    .map(|_| {
                        s ^= s << 13;
                        s ^= s >> 7;
                        s ^= s << 17;
                        ((s >> 40) as f32 / (1u32 << 23) as f32) - 1.0
                    })
                    .collect()
            });
            let [nx, ny, nz] = dims;
            let by_axis = |c: &Vec<f32>, axis| convolve_axis(c, [nz, ny, nx], &kernel, axis);
            let want = c
                .each_ref()
                .map(|c| by_axis(&by_axis(&by_axis(c, 2), 1), 0));
            for w in wide::widths() {
                wide::limit(w);
                let mut out = vec![[0.0f32; 3]; n];
                let c = c.each_ref().map(|c| &c[..]);
                plain(c, dims, &kernel, &mut Bufs::default(), &mut out);
                for (i, o) in out.iter().enumerate() {
                    for a in 0..3 {
                        assert_eq!(o[a].to_bits(), want[a][i].to_bits(), "{averages} {i} {w:?}");
                    }
                }
            }
            wide::limit(wide::Width::Avx512);
        }
    }

    /// The kernel itself, from every place between two coarse nodes.
    #[test]
    fn the_kernel_from_every_place() {
        for (averages, step) in [(256.0f64, 4usize), (64.0, 2), (400.0, 5)] {
            let kernel = gaussian_kernel((2.0 * averages / std::f64::consts::PI).sqrt());
            let half = kernel.len() / 2;
            let k = Coarse::new(&kernel, step);
            let n = 4 * step * (k.reach / step + 4);
            for m in n / 2..n / 2 + step {
                let mut off = 0.0f64;
                for i in 0..n {
                    let v: f64 = (0..NEAR)
                        .map(|t| {
                            let j = i / step + t;
                            let q = m as i64 - (j * step) as i64 + (k.reach + step) as i64;
                            let tap = usize::try_from(q).ok().and_then(|q| k.taps.get(q));
                            f64::from(k.shares[i % step][t]) * f64::from(*tap.unwrap_or(&0.0))
                        })
                        .sum();
                    let want = (i + half).checked_sub(m).and_then(|d| kernel.get(d));
                    off += (v - f64::from(*want.unwrap_or(&0.0))).abs();
                }
                println!("averages {averages} step {step} place {m}: {off:.2e} of the sum");
                assert!(off < 1e-4, "{averages} {step} {m}: {off}");
            }
        }
    }
}
