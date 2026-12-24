// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `MRIgaussianSmoothNI` (`utils/mrifilter.cpp` 6518) of a `float` volume, fast (relay 8 of track G, for
//! `mri_fwhm`, which smooths a series again and again): the bits of `conv.rs`'s
//! [`mri_gaussian_smooth_ni`], which stays the reference and takes every other volume (another
//! type, a value that is not finite, the diagnostic lines).
//!
//! FreeSurfer multiplies each line of voxels by the whole matrix of Gaussian weights, in `float`. The
//! same sums here:
//!
//! - **the lines side by side**: a sum's terms are added in FreeSurfer's order, one for each of some
//!   lines at a time ([`Band`], in the processor's widest vectors: `larmorx_core::wide`);
//! - **without the weights that are 0**: far from the diagonal a weight is below the smallest `float`,
//!   0; 0 times a finite value added to a sum that began at +0 leaves it as it is (such a sum is
//!   never -0);
//! - **the last division**, by the kernel's sum in the 80-bit format: the quotient in `double`
//!   rounds to the same `float` unless it lies within a few units of the middle between two of them, and
//!   only then the 80-bit division decides ([`divided`]).

use std::io::Write;

use larmorx_core::wide::{self, Kernel};
use larmorx_core::x87::F80;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::Fatal;
use larmorx_freesurfer_core::matrix::Matrix;
use larmorx_freesurfer_core::matrix_ops::{gaussian_matrix, gaussian_matrix2};
use larmorx_freesurfer_core::team;
use larmorx_freesurfer_mri::mri::{MRI_FLOAT, Mri};
use larmorx_freesurfer_volume::arith::Pair;

use crate::conv::{Smni, mri_gaussian_smooth_ni};

/// Lines taken together.
const LANES: usize = 64;

/// A matrix of weights, each row from its first to its last weight that is not 0.
struct Weights {
    n: usize,
    rows: Vec<(usize, Vec<f32>)>,
}

/// The weights of a smoothing on its three axes (`None`: not smoothed), and their sum.
pub struct Smoothing {
    axes: [Option<Weights>; 3],
    scale: F80,
}

/// One row of weights times [`LANES`] lines.
struct Band<'a> {
    weights: &'a [f32],
    /// the lines' values from the row's first weight on: `LANES` of one voxel after those of another
    lines: &'a [[f32; LANES]],
    out: &'a mut [f32; LANES],
}

impl Kernel for Band<'_> {
    type Out = ();
    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        let mut sum = [0.0f32; LANES];
        for (w, v) in self.weights.iter().zip(self.lines) {
            for (s, v) in sum.iter_mut().zip(v) {
                *s += *v * *w;
            }
        }
        *self.out = sum;
    }
}

impl Weights {
    fn of(m: &Matrix) -> Weights {
        let n = m.rows as usize;
        let rows = (1..=m.rows)
            .map(|r| {
                let row: Vec<f32> = (1..=m.cols).map(|c| m.relt(r, c)).collect();
                let a = row.iter().position(|w| *w != 0.0).unwrap_or(0);
                let b = row.iter().rposition(|w| *w != 0.0).map_or(a, |b| b + 1);
                (a, row[a..b].to_vec())
            })
            .collect();
        Weights { n, rows }
    }

    /// `lines` (one group of [`LANES`] values a voxel of the axis) times the weights, into `out`.
    fn times(&self, lines: &[[f32; LANES]], out: &mut [[f32; LANES]]) {
        for ((a, w), to) in self.rows.iter().zip(out) {
            wide::run(Band {
                weights: w,
                lines: &lines[*a..*a + w.len()],
                out: to,
            });
        }
    }
}

impl Smoothing {
    /// The weights for standard deviations `std` (mm) on the axes of `vol`, or `None` when the volume is not
    /// one for this module.
    pub fn of(
        g: &mut Globals,
        out: &mut dyn Write,
        err: &mut dyn Write,
        vol: &Mri,
        std: [f64; 3],
        mix: &Smni,
    ) -> Result<Option<Smoothing>, Fatal> {
        let len = [vol.vg.width, vol.vg.height, vol.vg.depth];
        if g.gdiag_no > 0 || !plain(vol) || len.iter().any(|n| *n < 1) {
            return Ok(None);
        }
        let size = [vol.vg.xsize, vol.vg.ysize, vol.vg.zsize];
        let of = [
            (mix.cw1, mix.cstd2),
            (mix.rw1, mix.rstd2),
            (mix.sw1, mix.sstd2),
        ];
        let mut axes = [None, None, None];
        let mut middle: [Vec<f64>; 3] = std::array::from_fn(|_| vec![1.0]);
        for k in 0..3 {
            if std[k] <= 0.0 || std[k].is_nan() {
                continue;
            }
            let s = (std[k] / f64::from(size[k])) as f32;
            let (w1, std2) = of[k];
            let n = len[k];
            let m = if w1 == 1.0 {
                gaussian_matrix(g, out, err, n, s, 1, None)?
            } else {
                gaussian_matrix2(g, out, err, n, s, std2 / size[k], w1, 1, None)?
            };
            let Some(m) = m.into_new() else {
                return Ok(None);
            };
            if n > 1 {
                middle[k] = (1..=n).map(|c| f64::from(m.relt(n / 2, c))).collect();
            }
            let w = Weights::of(&m);
            if w.rows.iter().any(|(_, r)| r.iter().any(|w| !w.is_finite())) {
                return Ok(None);
            }
            axes[k] = Some(w);
        }
        let mut scale = F80::from(0.0f64);
        for a in &middle[0] {
            for b in &middle[1] {
                for c in &middle[2] {
                    scale += F80::from_f64(a * b * c);
                }
            }
        }
        Ok(Some(Smoothing { axes, scale }))
    }

    /// `vol` smoothed in place; `false` (and `vol` as it was) when it holds a value that is not finite.
    pub fn apply(&self, threads: usize, vol: &mut Mri) -> bool {
        let (w, h, d) = (
            vol.vg.width as usize,
            vol.vg.height as usize,
            vol.vg.depth as usize,
        );
        let plane = w * h * 4;
        let frame = plane * d;
        let n = vol.nframes as usize;
        let data = &mut vol.chunk.as_mut().expect("voxels")[..frame * n];
        let finite = |p: &[u8]| {
            p.as_chunks::<4>()
                .0
                .iter()
                .all(|b| u32::from_ne_bytes(*b) & 0x7f80_0000 != 0x7f80_0000)
        };
        if !team::map(threads, data.chunks(plane).collect(), finite)
            .iter()
            .all(|f| *f)
        {
            return false;
        }
        let [cols, rows, slices] = &self.axes;
        if cols.is_some() || rows.is_some() {
            team::run(threads, data.chunks_mut(plane).collect(), |p| {
                let mut b = Buffers::new(w.max(h));
                if let Some(m) = cols {
                    b.columns(m, p, w);
                }
                if let Some(m) = rows {
                    b.rows(m, p, w);
                }
            });
        }
        if let Some(m) = slices {
            let frames: Vec<&mut [u8]> = data.chunks_mut(frame).collect();
            let inner = if n >= threads { 1 } else { threads };
            let outer = if n >= threads { threads } else { 1 };
            team::run(outer, frames, |f| through(m, f, w * h, inner));
        }
        let scale = Scale::of(self.scale);
        team::run(threads, data.chunks_mut(plane).collect(), |p| {
            for v in p.as_chunks_mut::<4>().0 {
                *v = scale.divided(f32::from_ne_bytes(*v)).to_ne_bytes();
            }
        });
        true
    }
}

/// The groups of lines a thread works on.
struct Buffers {
    lines: Vec<[f32; LANES]>,
    out: Vec<[f32; LANES]>,
}

impl Buffers {
    fn new(n: usize) -> Buffers {
        Buffers {
            lines: vec![[0.0; LANES]; n],
            out: vec![[0.0; LANES]; n],
        }
    }

    /// The columns of a plane: each row of voxels a line.
    fn columns(&mut self, m: &Weights, plane: &mut [u8], w: usize) {
        for group in plane.chunks_mut(w * 4 * LANES) {
            for (l, row) in group.chunks(w * 4).enumerate() {
                for (c, v) in row.as_chunks::<4>().0.iter().enumerate() {
                    self.lines[c][l] = f32::from_ne_bytes(*v);
                }
            }
            m.times(&self.lines[..m.n], &mut self.out);
            for (l, row) in group.chunks_mut(w * 4).enumerate() {
                for (c, v) in row.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                    *v = self.out[c][l].to_ne_bytes();
                }
            }
        }
    }

    /// The rows of a plane: each column of voxels a line.
    fn rows(&mut self, m: &Weights, plane: &mut [u8], w: usize) {
        for x in (0..w).step_by(LANES) {
            let n = LANES.min(w - x);
            for (row, to) in plane.chunks(w * 4).zip(&mut self.lines) {
                for (v, t) in row[x * 4..(x + n) * 4].as_chunks::<4>().0.iter().zip(to) {
                    *t = f32::from_ne_bytes(*v);
                }
            }
            m.times(&self.lines[..m.n], &mut self.out);
            for (row, from) in plane.chunks_mut(w * 4).zip(&self.out) {
                let to = row[x * 4..(x + n) * 4].as_chunks_mut::<4>().0;
                for (v, t) in to.iter_mut().zip(from) {
                    *v = t.to_ne_bytes();
                }
            }
        }
    }
}

/// The slices of a frame of planes of `size` voxels: each voxel of a plane a line.
fn through(m: &Weights, frame: &mut [u8], size: usize, threads: usize) {
    // some groups at a time, their results kept until all of them are read
    let starts: Vec<usize> = (0..size).step_by(LANES).collect();
    let batch = threads * 16;
    for part in starts.chunks(batch) {
        let read = &*frame;
        let done = team::map(threads, part.to_vec(), |x| {
            let n = LANES.min(size - x);
            let mut b = Buffers::new(m.n);
            for (plane, to) in read.chunks(size * 4).zip(&mut b.lines) {
                for (v, t) in plane[x * 4..(x + n) * 4].as_chunks::<4>().0.iter().zip(to) {
                    *t = f32::from_ne_bytes(*v);
                }
            }
            m.times(&b.lines, &mut b.out);
            b.out
        });
        for (x, out) in part.iter().zip(done) {
            let n = LANES.min(size - x);
            for (plane, from) in frame.chunks_mut(size * 4).zip(&out) {
                let to = plane[x * 4..(x + n) * 4].as_chunks_mut::<4>().0;
                for (v, t) in to.iter_mut().zip(from) {
                    *v = t.to_ne_bytes();
                }
            }
        }
    }
}

/// A divisor in the 80-bit format.
struct Scale {
    exact: F80,
    double: f64,
}

impl Scale {
    fn of(exact: F80) -> Scale {
        Scale {
            exact,
            double: exact.to_f64(),
        }
    }

    /// `(float) ((long double) v / scale)`. The `double` quotient is within 2 units of its last place of
    /// the true one (the divisor's rounding and its own), the 80-bit one far nearer: they round to the
    /// same `float` unless a middle between two `float`s lies in between.
    #[inline(always)]
    fn divided(&self, v: f32) -> f32 {
        let q = f64::from(v) / self.double;
        // where the 29 bits a `float` does not keep stand, from the middle
        let low = (q.to_bits() & 0x1fff_ffff) as i64 - 0x1000_0000;
        let normal = q.abs() > 1.2e-38 && q.abs() < 3.4e38;
        if low.abs() > 8 && normal {
            return q as f32;
        }
        (F80::from_f64(f64::from(v)) / self.exact).to_f32()
    }
}

/// A `float` volume whose rows, slices and frames follow each other without gaps.
fn plain(m: &Mri) -> bool {
    let n = |v: i32| v.max(0) as u64;
    m.mtype == MRI_FLOAT
        && m.vox_per_row == n(m.vg.width)
        && m.chunk.as_ref().is_some_and(|c| {
            c.len() as u64 >= n(m.vg.width) * n(m.vg.height) * n(m.vg.depth) * n(m.nframes) * 4
        })
}

/// `MRIgaussianSmoothNI(vol, std[0], std[1], std[2], vol)`: this module's way where it can,
/// [`mri_gaussian_smooth_ni`]'s elsewhere.
pub fn smooth(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    vol: &mut Mri,
    std: [f64; 3],
    mix: &Smni,
) -> Result<(), Fatal> {
    // (FreeSurfer flushes standard output here: what a crash later keeps)
    let _ = out.flush();
    if let Some(s) = Smoothing::of(g, out, err, vol, std, mix)?
        && s.apply(g.threads, vol)
    {
        return Ok(());
    }
    mri_gaussian_smooth_ni(g, out, err, Pair::Same(vol), std[0], std[1], std[2], mix)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use larmorx_core::defects::UpstreamDefects;
    use larmorx_freesurfer_mri::mri::mri_alloc_sequence;

    fn volume(g: &mut Globals, e: [i32; 4], seed: u32) -> Mri {
        let (mut o, mut r) = (std::io::sink(), std::io::sink());
        let mut m = mri_alloc_sequence(g, &mut o, &mut r, e[0], e[1], e[2], MRI_FLOAT, e[3])
            .expect("a volume");
        m.vg.xsize = 1.5;
        m.vg.ysize = 2.0;
        m.vg.zsize = 3.25;
        let mut k = seed;
        for v in m.chunk.as_mut().expect("voxels").as_chunks_mut::<4>().0 {
            k = k.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            // numbers of both signs, some 0, some tiny
            let x = match k >> 28 {
                0 => 0.0,
                1 => -0.0,
                2 => (k as i32) as f32 * 1e-42,
                _ => (k as i32) as f32 * 1e-6,
            };
            *v = x.to_ne_bytes();
        }
        m
    }

    #[test]
    fn the_fast_smoothing_gives_the_reference_bits() {
        let mixes = [
            Smni::default(),
            Smni {
                cw1: 0.7,
                cstd2: 5.0,
                rw1: 0.4,
                rstd2: 3.0,
                sw1: 1.0,
                sstd2: 0.0,
            },
        ];
        let cases = [
            ([67, 19, 9, 3], [2.0, 1.1, 4.0]),
            ([5, 70, 12, 1], [0.0, 6.0, 2.0]),
            ([9, 8, 1, 2], [3.0, 0.3, 9.0]),
            ([40, 3, 66, 5], [0.4, 0.0, 30.0]),
        ];
        for (k, (e, std)) in cases.into_iter().enumerate() {
            for mix in &mixes {
                for threads in [1, 3] {
                    let mut g = Globals::new(UpstreamDefects::Fix);
                    g.threads = threads;
                    let (mut o, mut r) = (std::io::sink(), std::io::sink());
                    let mut a = volume(&mut g, e, k as u32 + 5);
                    let mut b = volume(&mut g, e, k as u32 + 5);
                    let [x, y, z] = std;
                    mri_gaussian_smooth_ni(
                        &mut g,
                        &mut o,
                        &mut r,
                        Pair::Same(&mut a),
                        x,
                        y,
                        z,
                        mix,
                    )
                    .expect("smoothed");
                    let s = Smoothing::of(&mut g, &mut o, &mut r, &b, std, mix)
                        .expect("weights")
                        .expect("a volume for it");
                    assert!(s.apply(threads, &mut b));
                    assert!(a.chunk == b.chunk, "case {k}, {threads} threads");
                }
            }
        }
    }

    #[test]
    fn the_quotient_is_the_80_bit_ones() {
        for s in [1.000_000_3, 0.999_999_1, 0.337, 1.0, 7.5e-3] {
            let exact = F80::from_f64(s) + F80::from_f64(s * 1.7e-18);
            let scale = Scale::of(exact);
            let mut k = 12_345u32;
            for _ in 0..200_000 {
                k = k.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                let v = f32::from_bits(k & 0xbfff_ffff);
                let want = (F80::from_f64(f64::from(v)) / exact).to_f32();
                assert_eq!(scale.divided(v).to_bits(), want.to_bits(), "{v} / {s}");
            }
        }
    }
}
