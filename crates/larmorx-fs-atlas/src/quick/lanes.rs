// SPDX-License-Identifier: Apache-2.0
//! `N` single-precision numbers at a time.
//!
//! (A closure given to an array's `map` or `from_fn` is a function of its own, compiled for every processor: none here,
//! nor in the kernels' loops.)

use std::ops::{Add, Mul, Sub};

#[derive(Clone, Copy)]
pub struct V<const N: usize>(pub [f32; N]);

/// A vector's components for `N` nodes.
pub type V3<const N: usize> = [V<N>; 3];

macro_rules! lane_by_lane {
    ($($trait:ident $name:ident $op:tt),*) => {$(
        impl<const N: usize> $trait for V<N> {
            type Output = V<N>;
            #[inline(always)]
            fn $name(self, o: V<N>) -> V<N> {
                let mut r = self.0;
                for l in 0..N {
                    r[l] = self.0[l] $op o.0[l];
                }
                V(r)
            }
        }
    )*};
}
lane_by_lane!(Add add +, Sub sub -, Mul mul *);

impl<const N: usize> V<N> {
    /// The numbers from `i` on.
    #[inline(always)]
    pub fn at(s: &[f32], i: usize) -> V<N> {
        V(s[i..i + N].try_into().expect("N lanes"))
    }

    /// The same of three lists.
    #[inline(always)]
    pub fn three(s: [&[f32]; 3], i: usize) -> V3<N> {
        [V::at(s[0], i), V::at(s[1], i), V::at(s[2], i)]
    }

    #[inline(always)]
    pub fn put(self, s: &mut [f32], i: usize) {
        s[i..i + N].copy_from_slice(&self.0);
    }
}

/// The edges of `N` cells from `i` on.
#[inline(always)]
pub fn cells<const N: usize>([x, y, z]: [[&[f32]; 3]; 3], i: usize) -> [V3<N>; 3] {
    [V::three(x, i), V::three(y, i), V::three(z, i)]
}

#[inline(always)]
pub fn plus<const N: usize>(a: V3<N>, b: V3<N>) -> V3<N> {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

#[inline(always)]
pub fn cross<const N: usize>(a: V3<N>, b: V3<N>) -> V3<N> {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

#[inline(always)]
pub fn dot<const N: usize>(a: V3<N>, b: V3<N>) -> V<N> {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// Sixteen sums' sum.
#[inline(always)]
pub fn sum_lanes(mut s: [f64; 16]) -> f64 {
    let mut n = 8;
    while n > 0 {
        for l in 0..n {
            s[l] += s[l + n];
        }
        n /= 2;
    }
    s[0]
}

/// A list that begins where a cache line does: a vector that lies across two lines costs two loads.
#[derive(Default)]
pub struct Aligned<T> {
    v: Vec<T>,
    skip: usize,
    n: usize,
}

impl<T: Copy + Default> Aligned<T> {
    /// `n` numbers, those kept from before or 0, `more` numbers after the first line's beginning.
    pub fn size_from(&mut self, n: usize, more: usize) {
        const LINE: usize = 64;
        self.v
            .resize(n + more + LINE / size_of::<T>(), T::default());
        // (where the list lies in memory changes no number)
        let to_a_line = self
            .v
            .as_ptr()
            .align_offset(LINE)
            .min(LINE / size_of::<T>());
        (self.skip, self.n) = (to_a_line + more, n);
    }

    pub fn size(&mut self, n: usize) {
        self.size_from(n, 0);
    }
}

impl<T> std::ops::Deref for Aligned<T> {
    type Target = [T];

    #[inline(always)]
    fn deref(&self) -> &[T] {
        &self.v[self.skip..self.skip + self.n]
    }
}

impl<T> std::ops::DerefMut for Aligned<T> {
    #[inline(always)]
    fn deref_mut(&mut self) -> &mut [T] {
        &mut self.v[self.skip..self.skip + self.n]
    }
}
