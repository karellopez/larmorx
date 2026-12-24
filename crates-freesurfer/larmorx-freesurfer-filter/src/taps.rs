// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The sums of `MRIconvolve1d` (`utils/mrifilter.cpp` 3006, as [`crate::conv`] ports it) for whole
//! rows of voxels at once, the same bits (track F relay 6): each sum adds its products one after the
//! other in FreeSurfer's order, `total + v k[i]` from the first weight; the rows' sums run side by
//! side, four weights at a time, in the widest vectors the processor has.

use larmorx_core::wide::{self, Kernel};

/// `out[j]` the sum over the weights `i` of `float(of[start(i) + j]) * k[i]`.
pub(crate) fn sums<T: Copy>(
    of: &[T],
    float: impl Fn(T) -> f32 + Copy,
    start: impl Fn(usize) -> usize + Copy,
    k: &[f32],
    out: &mut [f32],
) {
    wide::run(Sums {
        of,
        float,
        start,
        k,
        out,
    });
}

struct Sums<'a, T, F, S> {
    of: &'a [T],
    float: F,
    start: S,
    k: &'a [f32],
    out: &'a mut [f32],
}

impl<T: Copy, F: Fn(T) -> f32 + Copy, S: Fn(usize) -> usize + Copy> Kernel for Sums<'_, T, F, S> {
    type Out = ();
    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        let (f, n) = (self.float, self.out.len());
        let row = |i: usize| &self.of[(self.start)(i)..][..n];
        self.out.fill(0.0);
        let (fours, rest) = self.k.as_chunks::<4>();
        for (i, &[k0, k1, k2, k3]) in fours.iter().enumerate() {
            let i = 4 * i;
            let (v0, v1, v2, v3) = (row(i), row(i + 1), row(i + 2), row(i + 3));
            for (j, s) in self.out.iter_mut().enumerate() {
                *s = (((*s + f(v0[j]) * k0) + f(v1[j]) * k1) + f(v2[j]) * k2) + f(v3[j]) * k3;
            }
        }
        for (i, &k) in rest.iter().enumerate() {
            for (s, &v) in self.out.iter_mut().zip(row(4 * fours.len() + i)) {
                *s += f(v) * k;
            }
        }
    }
}

/// `nint` of each value, its low bits into a voxel of `N` bytes; `false`, nothing to rely on
/// written, when a value is no number or passes an `int` (the caller's `nint` decides those).
pub(crate) fn whole<const N: usize>(v: &[f32], to: &mut [[u8; N]]) -> bool {
    wide::run(Whole { v, to })
}

struct Whole<'a, const N: usize> {
    v: &'a [f32],
    to: &'a mut [[u8; N]],
}

impl<const N: usize> Kernel for Whole<'_, N> {
    type Out = bool;
    #[inline(always)]
    fn run<const BYTES: usize>(self) -> bool {
        let mut ordinary = true;
        for (b, &x) in self.to.iter_mut().zip(self.v) {
            ordinary &= x.abs() < 2e9;
            let d = f64::from(x);
            let n = (if d < 0.0 { d - 0.5 } else { d + 0.5 }) as i32;
            b.copy_from_slice(&n.to_le_bytes()[..N]);
        }
        ordinary
    }
}
