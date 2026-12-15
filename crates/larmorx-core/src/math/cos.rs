// SPDX-License-Identifier: Apache-2.0 AND MIT
//! Correctly rounded cosine for binary64 (`cos`).
//!
//! Port of CORE-MATH `src/binary64/cos/cos.c` at commit 6a07bac94dfc (2026-12-15; the file's
//! blob `6ec8a9044baa…`, last changed by e47f6991; <https://core-math.gitlabpages.inria.fr/>),
//! re-expressed in Rust. This newer cosine is built on sin.c's tables and 128-bit fixed-point
//! accurate path (`cr_cos_moderate` adapted from `cr_sin_moderate`), so it shares `sin.rs`'s
//! tables (`U1`, `U2`, `T`, `S1U`, `S2U`, `C2U`, identical in the two C files) and helpers
//! (the reductions, `muldd`, `fastsum`, `mh_uu`, `u128_tod`, whose C forms differ only in
//! spelling for the positive arguments the cosine passes them); its own parts are the
//! polynomials `PS` and `PC` of the accurate path (sin(2πx/8) and cos(2πx/8)), the accurate
//! path itself and its four exceptions. It replaced the older algorithm of commit 040ee482a8ca
//! (`cos_dint.rs`, which `tan.rs` still builds on) on 2026-12-15: about half the time per call
//! (track C relay 63; both are correctly rounded, so the bits are the same:
//! `validation/probes/coremath-cos/` and the tests below).
//!
//! Round-to-nearest only: the rounding-mode, errno and floating-point exception code of the C
//! file is dropped. Non-finite arguments keep the older port's results: `cos(±inf)` is
//! `f64::NAN` (`0x7ff8...`; the newer C sets the quiet bit of the infinity, `0xfff8...` for
//! `-inf`) and `cos(NaN)` is `x + x` (the NaN made quiet, its sign and payload kept, as the C's
//! `t.u |= 1 << 51`). Algorithms, tables and the order of every floating-point operation are
//! kept exactly; `__builtin_fma` is [`f64::mul_add`] (correctly rounded on every target),
//! unsigned 128-bit arithmetic wraps like C, and hex-float constants are written as their exact
//! binary64 bit patterns.
//!
//! Original licence of cos.c (MIT):
//!
//! Copyright (c) 2026 Paul Zimmermann
//!
//! This file is part of the CORE-MATH project
//! (<https://core-math.gitlabpages.inria.fr/>).
//!
//! Permission is hereby granted, free of charge, to any person obtaining a copy
//! of this software and associated documentation files (the "Software"), to deal
//! in the Software without restriction, including without limitation the rights
//! to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
//! copies of the Software, and to permit persons to whom the Software is
//! furnished to do so, subject to the following conditions:
//!
//! The above copyright notice and this permission notice shall be included in all
//! copies or substantial portions of the Software.
//!
//! THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
//! IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
//! FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
//! AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
//! LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
//! OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
//! SOFTWARE.

use super::sin::{
    C2U, PIH, PIL, S1U, S2U, U1, U2, fastsum, mh_uu, muldd, reduce_large, reduce_large_acc,
    roundeven_finite, u128_tod,
};

/// `f64` from its IEEE-754 bit pattern (constants are stored as exact bit patterns).
const fn fb(bits: u64) -> f64 {
    f64::from_bits(bits)
}

/// Degree-7 odd polynomial approximating sin(2*pi/8*x) for 0 <= x < 2^-11 with absolute
/// error < 2^-128.605. Coefficients of degree 1, 3, 5 are PS[i]/2^128, that of degree 7 is
/// PS[i]/2^64 (fixed point); the degree-3 and degree-7 signs are implicit (negative).
/// Generated with sinlarge_acc.sollya (`PS` in cos.c).
#[rustfmt::skip]
static PS: [u128; 4] = [
    0xc90fdaa22168c234_c4c6628b80dbed80, // degree 1
    0x14abbce625be52be_abb8e5506ca45b03, // degree 3, implicit - sign
    0x00a335e33bad570e_044c54995bb97635, // degree 5
    0x0000000000000000_000265a5999d06c4, // degree 7, implicit - sign
];

/// Degree-8 even polynomial approximating cos(2*pi/8*x) for 0 <= x < 2^-11, with absolute
/// error < 2^-128. Coefficients are PC[i]/2^128 (fixed point), except degree 8 (PC[i]/2^64);
/// the degree-2 and degree-6 signs are implicit (negative). Generated with
/// coslarge_acc.sollya (`PC` in cos.c).
#[rustfmt::skip]
static PC: [u128; 5] = [
    0xffffffffffffffff_ffffffffffffffff, // degree 0
    0x4ef4f326f9177969_2b71366cbcf0b096, // degree 2, implicit - sign
    0x040f07c206d6b0ec_d4c9076e3db78fed, // degree 4
    0x00155d3c7e3cbef9_eec6962368fb7c41, // degree 6, implicit - sign
    0x0000000000000000_00003c3e845b5510, // degree 8
];

/// Return Sr such that Sr/2^128 approximates sin2pi(r), for 0 <= r < 2^-14, where u/2^128
/// approximates r' = 8*r, u2/2^128 approximates r'^2, u4/2^128 approximates r'^4, and
/// u2h = floor(u2/2^64) (`evalPS` in cos.c).
#[inline(always)]
fn eval_ps(u: u128, u2: u128, u2h: u128, u4: u128) -> u128 {
    // fixed point: each variable a is interpreted as a/2^128; Estrin's scheme: the
    // degree-{1,3} part and the degree-{5,7} part multiplied by r^4
    let mut sh = PS[2].wrapping_sub(PS[3].wrapping_mul(u2h));
    sh = mh_uu(sh, u4);
    let mut s = mh_uu(PS[1], u2);
    s = PS[0].wrapping_sub(s);
    s = s.wrapping_add(sh);
    mh_uu(s, u) // multiply by r
}

/// Return Cr such that Cr/2^128 approximates cos2pi(r), for 0 <= r < 2^-14, where u2/2^128
/// approximates r'^2, u4/2^128 approximates r'^4, and u2h = floor(u2/2^64), with r' = 8*r
/// (`evalPC` in cos.c).
#[inline(always)]
fn eval_pc(u2: u128, u2h: u128, u4: u128) -> u128 {
    // Estrin's scheme
    let mut sh = PC[3].wrapping_sub(u2h.wrapping_mul(PC[4]));
    sh = PC[2].wrapping_sub(mh_uu(sh, u2));
    let mut s = mh_uu(PC[1], u2);
    s = PC[0].wrapping_sub(s);
    s.wrapping_add(mh_uu(sh, u4))
}

/// The four arguments whose cosine has 72 to 88 identical bits after the round bit: the
/// correctly rounded value written as `h + l` (`exceptions` in cos.c; round to nearest gives
/// `h`).
#[cold]
fn exceptions(x: f64, ret: f64) -> f64 {
    let ax = x.abs();
    // (|x|, h, l): 0x1.8000000000009p-23, 0x1.fffffffffff7p-1, 0x1.b56666666666cp-143;
    // 0x1.8000000000024p-22, 0x1.ffffffffffdcp-1, 0x1.b56666666667ep-137;
    // 0x1.800000000009p-21, 0x1.ffffffffff7p-1, 0x1.b5666666666c4p-131;
    // 0x1.20000000000f3p-20, 0x1.fffffffffebcp-1, 0x1.37642666666fdp-127
    #[rustfmt::skip]
    const CASES: [[f64; 3]; 4] = [
        [fb(0x3e88000000000009), fb(0x3fefffffffffff70), fb(0x370b56666666666c)],
        [fb(0x3e98000000000024), fb(0x3feffffffffffdc0), fb(0x376b56666666667e)],
        [fb(0x3ea8000000000090), fb(0x3feffffffffff700), fb(0x37cb5666666666c4)],
        [fb(0x3eb20000000000f3), fb(0x3fefffffffffebc0), fb(0x38037642666666fd)],
    ];
    for c in &CASES {
        if ax == c[0] {
            return c[1] + c[2];
        }
    }
    ret
}

/// The accurate path for 2^-27 <= x (`cos_large_accurate` in cos.c); `x` is positive.
#[cold]
#[inline(never)]
fn cos_large_accurate(x: f64) -> f64 {
    let (k, r, neg) = reduce_large_acc(x);

    let r = r << 3; // replace r by 8*r
    let u2 = mh_uu(r, r);
    let u4 = mh_uu(u2, u2);
    let u2h = u2 >> 64;

    // x/(2*pi) mod 1 = k/2^13 + r + eps with |r| <= 2^-14 and 0 <= eps < 2^-127.999, then
    // cos(x) ~ cos(pi*k/2^12)*cos(2*pi*r) - sin(pi*k/2^12)*sin(2*pi*r). Write
    // k = 2^12*s + 2^6*i1 + i2 and t1 = pi*i1/2^6, t2 = pi*i2/2^12.
    let mut sbit = ((k >> 12) & 1) as usize;
    let i1 = ((k >> 6) & 0x3f) as usize;
    let i2 = (k & 0x3f) as usize;

    // approximate |sin(z)| in s1u/2^128: sin(pi-x) = sin(x)
    let s1 = if i1 <= 32 { S1U[i1] } else { S1U[64 - i1] };
    // cos(x) = sin(x+pi/2): |C1u[i1]| = |S1u[(i1+32) mod 64]|
    let c1 = if i1 <= 32 { S1U[32 - i1] } else { S1U[i1 - 32] };
    let mut s1u = mh_uu(s1, C2U[i2]);
    let mut t = mh_uu(c1, S2U[i2]);
    // s1u +/- t approximates sin(z = t1 + t2) >= 0 (0 <= z < pi)
    s1u = if i1 < 32 {
        s1u.wrapping_add(t)
    } else {
        s1u.wrapping_sub(t)
    };

    // approximate cos(z) in c1u/2^128
    let mut c1u = mh_uu(c1, C2U[i2]);
    t = mh_uu(s1, S2U[i2]);
    c1u = if i1 < 32 {
        c1u.wrapping_sub(t)
    } else {
        c1u.wrapping_add(t)
    };

    let sr = eval_ps(r, u2, u2h, u4); // Sr/2^128 approximates |sin(2*pi*r)|
    let cr = eval_pc(u2, u2h, u4); // Cr/2^128 approximates cos(2*pi*r)

    // now combine: cos(x) ~ c1*C - s1*S
    c1u = mh_uu(c1u, cr);
    s1u = mh_uu(s1u, sr);

    // c1u/2^128 approximates cos(z)*cos(r), with cos(z) > 0 for i1 < 32 and cos(z) <= 0 for
    // i1 >= 32; s1u/2^128 approximates sin(z)*sin(r), which has the sign of r.
    let big = usize::from(i1 >= 32);
    if (big ^ neg as usize) != 0 {
        // cos(z) * r < 0
        c1u = c1u.wrapping_add(s1u);
    } else if c1u <= s1u {
        c1u = s1u.wrapping_sub(c1u);
        sbit ^= 1;
    } else {
        c1u = c1u.wrapping_sub(s1u);
    }
    // if i1 >= 32, cos(z) <= 0 thus the signs are exchanged
    let ret = u128_tod(c1u, sbit ^ big);
    let d = (c1u as u64).wrapping_add(5);
    if d <= 3 {
        return exceptions(x, ret);
    }
    ret
}

/// The fast path for 2^-27 <= x < 2^31 (`cr_cos_moderate` in cos.c, adapted there from
/// sin.c; its proof in cos.pdf); `x` is positive.
#[inline(always)]
fn cr_cos_moderate(x: f64) -> f64 {
    // 0x1.45f306dc9c883p+12: |invpi/2^14 - 1/pi| < 2^-55.496
    const INVPI: f64 = fb(0x40b45f306dc9c883);
    let k = roundeven_finite(INVPI * x);
    // |2^14*(pih + pil) + pi| < 2^-108.041
    let rh = k.mul_add(PIH, x); // rh is exact
    let rl = k * PIL;

    let r = rh + rl; // |r| < 2^-13.339 (see sin.pdf)
    let r2 = r * r;
    let j = k as i64;
    let sbit = ((j >> 14) & 1) as usize; // reduction by an odd multiple of pi?
    let i1 = ((j >> 7) & 0x7f) as usize;
    let i2 = (j & 0x7f) as usize;
    // c1h approximates cos(t1)*cos(t2) where t1 = i1*pi/2^7 and t2 = i2*pi/2^14
    let (c1h, c1l) = muldd(U1[i1][2], U1[i1][3], U2[i2][2], U2[i2][3]);
    // c2h approximates sin(t1)*sin(t2)
    let (c2h, c2l) = muldd(U2[i2][0], U2[i2][1], U1[i1][0], U1[i1][1]);
    // Ch+Cl approximates cos(t1+t2) = cos(t1)*cos(t2)-sin(t1)*sin(t2)
    let (ch_tab, cl_tab) = fastsum(c1h, c1l, -c2h, -c2l);
    // Sh approximates sin(t1+t2) = sin(t1)*cos(t2)+cos(t1)*sin(t2)
    let sh_tab = U1[i1][0] * U2[i2][2] + U1[i1][2] * U2[i2][0];

    // for |r| <= 2^-13.339, r - 0x1.55555553068fp-3 * r^3 approximates sin(r) with absolute
    // error < 2^-76.494, and -0.5 * r^2 + 0x1.55555553bfd3p-5 * r^4 approximates cos(r)-1
    // with absolute error < 2^-92.723 (sinmoderate.sollya)
    let sh = r * (1.0 - fb(0x3fc55555553068f0) * r2);
    let ch = r2 * (-0.5 + fb(0x3fa55555553bfd30) * r2);
    let mut fh = ch_tab;
    let mut fl = cl_tab + ch_tab * ch - sh_tab * sh;
    const SGN: [f64; 2] = [1.0, -1.0];
    fh *= SGN[sbit]; // Sgn[sbit] * fh (IEEE multiplication is commutative)
    fl *= SGN[sbit];
    // 0x1.dep-64
    const EPS: f64 = fb(0x3bfde00000000000);
    let lb = fh + (fl - EPS);
    let ub = fh + (fl + EPS);
    if ub == lb {
        return lb;
    }
    cos_large_accurate(x)
}

/// The fast path for x >= 2^31 (`cr_cos_large` in cos.c); `x` is positive.
#[inline(never)]
fn cr_cos_large(x: f64) -> f64 {
    let (j, r) = reduce_large(x);
    // now x/(2pi) ~ k + j/2^15 + r with 0 <= r < 2^-15

    let r2 = r * r;
    let sbit = (j >> 14) as usize; // reduction by an odd multiple of pi?
    let i1 = ((j >> 7) & 0x7f) as usize;
    let i2 = (j & 0x7f) as usize;
    let (c1h, c1l) = muldd(U1[i1][2], U1[i1][3], U2[i2][2], U2[i2][3]);
    let (c2h, c2l) = muldd(U2[i2][0], U2[i2][1], U1[i1][0], U1[i1][1]);
    let (ch_tab, cl_tab) = fastsum(c1h, c1l, -c2h, -c2l);
    let sh_tab = U1[i1][0] * U2[i2][2] + U1[i1][2] * U2[i2][0];

    // 0x1.921fb54442d18p2 - 0x1.4abbcdb6b26d1p5 * r2;
    // -0x1.3bd3cc9be45dep4 + 0x1.03c1eee483083p6 * r2
    let sh = r * (fb(0x401921fb54442d18) - fb(0x4044abbcdb6b26d1) * r2);
    let ch = r2 * (fb(0xc033bd3cc9be45de) + fb(0x40503c1eee483083) * r2);
    let mut fh = ch_tab;
    let mut fl = cl_tab + ch_tab * ch - sh_tab * sh;
    const SGN: [f64; 2] = [1.0, -1.0];
    fh *= SGN[sbit];
    fl *= SGN[sbit];
    // 0x1.01p-63 (cos.c: fails with eps=0x1.7fp-64 and x=0x1.64dd7934d0fdfp+953, rndz, no FMA)
    const EPS: f64 = fb(0x3c00100000000000);
    let lb = fh + (fl - EPS);
    let ub = fh + (fl + EPS);
    if lb == ub {
        return lb;
    }
    cos_large_accurate(x)
}

/// Correctly rounded cosine: the binary64 value nearest to the exact cos(x) (ties to
/// even), hence bit-identical on every platform. Port of CORE-MATH `cr_cos`.
///
/// `cos(±0) = 1`; `cos(±inf)` returns `f64::NAN` (`0x7ff8000000000000`) and `cos(NaN)` returns
/// the NaN made quiet (`x + x`).
#[inline(always)]
pub fn cos(x: f64) -> f64 {
    let z = x.abs();
    let e = (z.to_bits() >> 52) as i32;

    // tiny x: for |x| < 2^-27, cos(x) rounds to 1 to nearest
    if e < 0x3ff - 27 {
        return x.mul_add(-x, 1.0);
    }
    if e < 0x3ff + 31 {
        return cr_cos_moderate(z); // |x| < 2^31
    }
    if e == 0x7ff {
        // NaN, +Inf and -Inf: the older port's results (module documentation)
        if z.is_infinite() {
            return f64::NAN;
        }
        return x + x; // quiet NaN
    }
    // now z >= 2^31
    cr_cos_large(z)
}

#[cfg(test)]
mod tests {
    use super::cos;
    use crate::math::cos_dint::cos_040ee482;

    #[test]
    fn zeros_give_one() {
        assert_eq!(cos(0.0).to_bits(), 1.0f64.to_bits());
        assert_eq!(cos(-0.0).to_bits(), 1.0f64.to_bits());
    }

    #[test]
    fn non_finite_inputs_give_nan() {
        assert_eq!(cos(f64::INFINITY).to_bits(), 0x7ff8_0000_0000_0000);
        assert_eq!(cos(f64::NEG_INFINITY).to_bits(), 0x7ff8_0000_0000_0000);
        // NaNs from their bits: quiet ones unchanged, signalling ones made quiet, sign and
        // payload kept
        for (x, y) in [
            (0x7ff8_0000_0000_0000u64, 0x7ff8_0000_0000_0000u64),
            (0xfff8_0000_0000_0000, 0xfff8_0000_0000_0000),
            (0x7ff0_0000_0000_0001, 0x7ff8_0000_0000_0001),
            (0xfff4_0000_0000_0123, 0xfffc_0000_0000_0123),
            (0x7fff_ffff_ffff_ffff, 0x7fff_ffff_ffff_ffff),
        ] {
            assert_eq!(cos(f64::from_bits(x)).to_bits(), y, "{x:#018x}");
        }
    }

    #[test]
    fn tiny_and_subnormal_inputs() {
        // cos(x) rounds to 1 for |x| <= 0x1.6a09e667f3bccp-27
        for x in [
            f64::from_bits(1),
            -f64::MIN_POSITIVE,
            1e-300,
            -1e-9,
            f64::from_bits(0x3e3f_ffff_ffff_ffff), // the largest below 2^-27
            f64::from_bits(0x3e40_0000_0000_0000), // 2^-27: the moderate path
            f64::from_bits(0x3e46_a09e_667f_3bcc),
        ] {
            assert_eq!(cos(x).to_bits(), 1.0f64.to_bits(), "{x:e}");
        }
        // first input above the threshold rounds to 1 - 2^-53
        let x = f64::from_bits(0x3e46_a09e_667f_3bcd);
        assert_eq!(cos(x).to_bits(), 0x3fef_ffff_ffff_ffff);
    }

    /// Correctly rounded values (mpmath at 2000 bits, rounded to nearest-even).
    #[test]
    fn known_values() {
        let cases: &[(u64, u64)] = &[
            (0x3ff921fb54442d18, 0x3c91a62633145c07), // cos(0x1.921fb54442d18p+0) = 0x1.1a62633145c07p-54
            (0x400921fb54442d18, 0xbff0000000000000), // cos(0x1.921fb54442d18p+1) = -0x1.0000000000000p+0
            (0x401921fb54442d18, 0x3ff0000000000000), // cos(0x1.921fb54442d18p+2) = 0x1.0000000000000p+0
            (0x3ff0000000000000, 0x3fe14a280fb5068c), // cos(0x1.0000000000000p+0) = 0x1.14a280fb5068cp-1
            (0x3fe0000000000000, 0x3fec1528065b7d50), // cos(0x1.0000000000000p-1) = 0x1.c1528065b7d50p-1
            (0x3e50000000000000, 0x3fefffffffffffff), // cos(0x1.0000000000000p-26) = 0x1.fffffffffffffp-1
            (0x3e57137449123ef6, 0x3feffffffffffffe), // cos(0x1.7137449123ef6p-26) = 0x1.ffffffffffffep-1
            (0x3e46a09e667f3bcd, 0x3fefffffffffffff), // cos(0x1.6a09e667f3bcdp-27) = 0x1.fffffffffffffp-1
            (0x3ef0000000000000, 0x3feffffffff00000), // cos(0x1.0000000000000p-16) = 0x1.ffffffff00000p-1
            (0x41dfffffffffffff, 0x3fce70c0e3c38c22), // cos(0x1.fffffffffffffp+30) = 0x1.e70c0e3c38c22p-3
            (0x41e0000000000000, 0x3fce70c2d5131e55), // cos(0x1.0000000000000p+31) = 0x1.e70c2d5131e55p-3
            (0x4480f0cf064dd592, 0x3fe0be2cef01c8f4), // cos(0x1.0f0cf064dd592p+73) = 0x1.0be2cef01c8f4p-1
            (0x7fe0000000000000, 0xbfea719f26c232bf), // cos(0x1.0000000000000p+1023) = -0x1.a719f26c232bfp-1
            (0x7fefffffffffffff, 0xbfefffe62ecfab75), // cos(0x1.fffffffffffffp+1023) = -0x1.fffe62ecfab75p-1
            (0x400005023d32fee5, 0xbfdac6909aedad7b), // cos(0x1.005023d32fee5p+1) = -0x1.ac6909aedad7bp-2
            (0x7fe61a3db8c8d129, 0x3ff0000000000000), // cos(0x1.61a3db8c8d129p+1023) = 0x1.0000000000000p+0
            (0x7526ac5b262ca1ff, 0x3ff0000000000000), // cos(0x1.6ac5b262ca1ffp+851) = 0x1.0000000000000p+0
            (0x3f30009effd4beda, 0x3fefffffeffec1fc), // cos(0x1.0009effd4bedap-12) = 0x1.fffffeffec1fcp-1
            (0x3ff00147eec5cfa5, 0x3fe148001d3ec044), // cos(0x1.00147eec5cfa5p+0) = 0x1.148001d3ec044p-1
            (0x3e88000000000009, 0x3fefffffffffff70), // cos(0x1.8000000000009p-23) = 0x1.fffffffffff70p-1
            (0x4022400000000000, 0xbfee92a7637106ba), // cos(0x1.2400000000000p+3) = -0x1.e92a7637106bap-1
            (0x408f400000000000, 0x3fe1ff026793f1bb), // cos(0x1.f400000000000p+9) = 0x1.1ff026793f1bbp-1
        ];
        for &(x, y) in cases {
            let got = cos(f64::from_bits(x));
            assert_eq!(
                got.to_bits(),
                y,
                "cos({:e}) = {:e}, expected {:e}",
                f64::from_bits(x),
                got,
                f64::from_bits(y)
            );
            // even symmetry
            assert_eq!(cos(-f64::from_bits(x)).to_bits(), y);
        }
    }

    /// The four exceptions of the accurate path and their neighbours.
    #[test]
    fn exceptions_and_neighbours() {
        for b in [
            0x3e88000000000009u64,
            0x3e98000000000024,
            0x3ea8000000000090,
            0x3eb20000000000f3,
        ] {
            for d in 0..7u64 {
                let x = f64::from_bits(b + d - 3);
                assert_eq!(cos(x).to_bits(), cos_040ee482(x).to_bits(), "{x:e}");
                assert_eq!(cos(-x).to_bits(), cos_040ee482(x).to_bits(), "{x:e}");
            }
        }
    }

    /// The newer cosine against the older port (both correctly rounded: the same bits) on
    /// seeded arguments of five families; NaN bits included. The release-build probe
    /// `validation/probes/coremath-cos/` checks billions more against both C versions.
    #[test]
    fn same_bits_as_the_older_algorithm() {
        let mut s = 0x2545_f491_4f6c_dd1du64;
        let mut next = || {
            s ^= s << 13;
            s ^= s >> 7;
            s ^= s << 17;
            s
        };
        let n = if cfg!(debug_assertions) {
            40_000
        } else {
            400_000
        };
        for i in 0..n {
            let a = next();
            let b = next();
            let x = match i % 5 {
                0 => f64::from_bits(a),
                // uniform on (-8, 8)
                1 => ((a >> 11) as f64 / (1u64 << 53) as f64 * 2.0 - 1.0) * 8.0,
                // log-uniform from 2^-30 to 2^40, either sign (the moderate path and its edges)
                2 => f64::from_bits(((993 + b % 70) << 52) | (a & 0x800f_ffff_ffff_ffff)),
                // near multiples of pi/2 (the accurate path)
                3 => {
                    let k = (b % 4000) as f64 * std::f64::consts::FRAC_PI_2;
                    f64::from_bits((k.to_bits() as i64 + (a % 9) as i64 - 4) as u64)
                }
                // huge arguments (the large paths)
                _ => f64::from_bits(((1054 + b % 993) << 52) | (a & 0x800f_ffff_ffff_ffff)),
            };
            assert_eq!(
                cos(x).to_bits(),
                cos_040ee482(x).to_bits(),
                "{:#018x}",
                x.to_bits()
            );
        }
    }
}
