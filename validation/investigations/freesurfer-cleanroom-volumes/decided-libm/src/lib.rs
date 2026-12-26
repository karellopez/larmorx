// SPDX-License-Identifier: Apache-2.0
//! `cabs`, `csqrt`, `clog` and `acos` for `LD_PRELOAD`: the correctly rounded ones that larmorx uses in
//! both modes (the project's decision for the functions whose last bit glibc misses), so that
//! FreeSurfer's program can be compared with larmorx to the last digit.

use larmorx_core::cplx;

#[repr(C)]
pub struct Complex {
    re: f64,
    im: f64,
}

impl Complex {
    fn of(z: cplx::C64) -> Self {
        Complex { re: z.re, im: z.im }
    }

    fn own(&self) -> cplx::C64 {
        cplx::C64::new(self.re, self.im)
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn cabs(z: Complex) -> f64 {
    cplx::cabs(z.own())
}

#[unsafe(no_mangle)]
pub extern "C" fn csqrt(z: Complex) -> Complex {
    Complex::of(cplx::csqrt(z.own()))
}

#[unsafe(no_mangle)]
pub extern "C" fn clog(z: Complex) -> Complex {
    Complex::of(cplx::clog(z.own()))
}

#[unsafe(no_mangle)]
pub extern "C" fn acos(x: f64) -> f64 {
    larmorx_core::math::acos(x)
}
