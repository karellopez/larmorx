// SPDX-License-Identifier: Apache-2.0
//! The arithmetic of the measures, twice: as the processor does it, for loops over many vertices or faces at once, and with
//! x86-64's rule for NaNs written out (`larmorx_fs_core::sse`), for the few whose result is one. A formula is written once,
//! over [`Real`]; a caller takes [`Exact`] again wherever [`Plain`] gave a NaN, so that every platform gives the same bits.

use larmorx_fs_core::sse;

/// Single and double precision operations.
pub(crate) trait Real: Copy + Send + Sync {
    fn add(a: f32, b: f32) -> f32;
    fn sub(a: f32, b: f32) -> f32;
    fn mul(a: f32, b: f32) -> f32;
    fn div(a: f32, b: f32) -> f32;
    fn sqrt(a: f32) -> f32;
    fn wide(a: f32) -> f64;
    fn narrow(a: f64) -> f32;
    fn add64(a: f64, b: f64) -> f64;
    fn sub64(a: f64, b: f64) -> f64;
    fn mul64(a: f64, b: f64) -> f64;
    fn div64(a: f64, b: f64) -> f64;
    fn sqrt64(a: f64) -> f64;
}

/// The processor's own.
#[derive(Clone, Copy)]
pub(crate) struct Plain;

/// With x86-64's NaNs.
#[derive(Clone, Copy)]
pub(crate) struct Exact;

macro_rules! real {
    ($t:ident, $($f:ident($($a:ident: $k:ty),*) -> $r:ty = $e:expr;)*) => {
        impl Real for $t { $(#[inline(always)] fn $f($($a: $k),*) -> $r { $e })* }
    };
}

real! { Plain,
    add(a: f32, b: f32) -> f32 = a + b;
    sub(a: f32, b: f32) -> f32 = a - b;
    mul(a: f32, b: f32) -> f32 = a * b;
    div(a: f32, b: f32) -> f32 = a / b;
    sqrt(a: f32) -> f32 = a.sqrt();
    wide(a: f32) -> f64 = f64::from(a);
    narrow(a: f64) -> f32 = a as f32;
    add64(a: f64, b: f64) -> f64 = a + b;
    sub64(a: f64, b: f64) -> f64 = a - b;
    mul64(a: f64, b: f64) -> f64 = a * b;
    div64(a: f64, b: f64) -> f64 = a / b;
    sqrt64(a: f64) -> f64 = a.sqrt();
}

real! { Exact,
    add(a: f32, b: f32) -> f32 = sse::add32(a, b);
    sub(a: f32, b: f32) -> f32 = sse::sub32(a, b);
    mul(a: f32, b: f32) -> f32 = sse::mul32(a, b);
    div(a: f32, b: f32) -> f32 = sse::div32(a, b);
    sqrt(a: f32) -> f32 = sse::sqrt32(a);
    wide(a: f32) -> f64 = sse::widen(a);
    narrow(a: f64) -> f32 = sse::narrow(a);
    add64(a: f64, b: f64) -> f64 = sse::add64(a, b);
    sub64(a: f64, b: f64) -> f64 = sse::sub64(a, b);
    mul64(a: f64, b: f64) -> f64 = sse::mul64(a, b);
    div64(a: f64, b: f64) -> f64 = sse::div64(a, b);
    sqrt64(a: f64) -> f64 = sse::sqrt64(a);
}

/// `p - q`, each coordinate.
#[inline(always)]
pub(crate) fn less<R: Real>(p: [f32; 3], q: [f32; 3]) -> [f32; 3] {
    [R::sub(p[0], q[0]), R::sub(p[1], q[1]), R::sub(p[2], q[2])]
}

/// The three coordinates of four floats.
#[inline(always)]
pub(crate) fn three(p: &[f32; 4]) -> [f32; 3] {
    [p[0], p[1], p[2]]
}
