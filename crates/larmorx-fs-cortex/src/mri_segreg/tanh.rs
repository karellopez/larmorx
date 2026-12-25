// SPDX-License-Identifier: Apache-2.0 AND LicenseRef-fdlibm
//! The hyperbolic tangent of a pack of numbers, side by side, with the bits of [`larmorx_core::math::tanh_glibc`] (glibc 2.35's).
//!
//! The method, its constants and its order of operations are that function's: fdlibm's `tanh` over fdlibm's `expm1` with the
//! polynomial in Estrin's order. Here every number goes through the same operations: `expm1` of `2|x|` (from 1 up) or of `-2|x|`
//! (below 1) is computed in each of the forms its power of two may need, and one is chosen at the end, so the compiler makes one
//! vector instruction of each step. Numbers outside the common range (NaN, below 2^-54, from 22 up) are chosen at the end too.
//! The tests compare it with `tanh_glibc` over every form.

// ====================================================
// Copyright (C) 1993 by Sun Microsystems, Inc. All rights reserved.
//
// Developed at SunSoft, a Sun Microsystems, Inc. business.
// Permission to use, copy, modify, and distribute this
// software is freely granted, provided that this notice
// is preserved.
// ====================================================
//
// ====================================================
// Copyright (C) 2004 by Sun Microsystems, Inc. All rights reserved.
//
// Permission to use, copy, modify, and distribute this
// software is freely granted, provided that this notice
// is preserved.
// ====================================================

/// How many numbers go side by side.
pub(crate) const LANES: usize = 16;

const LN2_HI: f64 = f64::from_bits(0x3fe6_2e42_fee0_0000);
const LN2_LO: f64 = f64::from_bits(0x3dea_39ef_3579_3c76);
const INV_LN2: f64 = f64::from_bits(0x3ff7_1547_652b_82fe);
const Q: [f64; 5] = [
    f64::from_bits(0xBFA1_1111_1111_10F4),
    f64::from_bits(0x3F5A_01A0_19FE_5585),
    f64::from_bits(0xBF14_CE19_9EAA_DBB7),
    f64::from_bits(0x3ED0_CFCA_86E6_5239),
    f64::from_bits(0xBE8A_FDB7_6E09_C32D),
];
/// 2^52 and half of it more: a whole number added to it stands in its lowest bits.
const WHOLE: f64 = 6_755_399_441_055_744.0;
/// The largest number `tanh_glibc` does not split off as tiny, and where it gives 1.
const TINY: f64 = f64::from_bits(0x3c80_0000_0000_0000);
const ONE_FROM: f64 = 22.0;
/// The high words that part `expm1`'s ranges: half of ln 2 and one and a half of it, as fdlibm compares them (high words alone).
const HALF_LN2: f64 = f64::from_bits(0x3fd6_2e43_0000_0000);
const THREE_HALVES_LN2: f64 = f64::from_bits(0x3ff0_a2b2_0000_0000);

/// `tanh` of one number, in the forms described above.
#[inline(always)]
fn one(x: f64) -> f64 {
    let size = x.abs();
    let far = size >= 1.0;
    // expm1's argument: from 2 up, or from -2 to 0
    let a = if far { 2.0 * size } else { -2.0 * size };
    let b = a.abs();
    // its power of two, in the lowest bits of `kept`
    let turned = INV_LN2 * a + if far { 0.5 } else { -0.5 };
    let k = turned.trunc();
    let k = if b < THREE_HALVES_LN2 { -1.0 } else { k };
    let k = if b < HALF_LN2 { 0.0 } else { k };
    let hi = a - k * LN2_HI;
    let lo = k * LN2_LO;
    let r = hi - lo;
    let c = (hi - r) - lo;
    let half = 0.5 * r;
    let z = r * half;
    let r1 = 1.0 + z * Q[0];
    let z2 = z * z;
    let r2 = Q[1] + z * Q[2];
    let z4 = z2 * z2;
    let r3 = Q[3] + z * Q[4];
    let p = (r1 + z2 * r2) + z4 * r3;
    let t = 3.0 - p * half;
    let e0 = z * ((p - t) / (6.0 - r * t));
    let e = (r * (e0 - c) - c) - z;
    // 2^k by its bits, for the k of the common range (0 for the others: not taken)
    let power = f64::from_bits(((k + WHOLE).to_bits().wrapping_add(1023)) << 52);
    let inverse = f64::from_bits(((WHOLE - k).to_bits().wrapping_add(1023)) << 52);
    // -1 below 0.5 of ln 2 to 1.5; 0 nearer
    let near = r - (r * e0 - z);
    let minus_one = 0.5 * (r - e) - 0.5;
    let low = (1.0 - (e - r)) * power - 1.0;
    let below = if k == 0.0 { near } else { low };
    let below = if k == -1.0 { minus_one } else { below };
    // from 2 up: k from 3
    let middle = ((1.0 - inverse) - (e - r)) * power;
    let high = ((r - (e + inverse)) + 1.0) * power;
    let above = if k < 20.0 { middle } else { high };
    let above = if k > 56.0 { low } else { above };
    let m = if far { above } else { below };
    let d = m + 2.0;
    let q = if far { 2.0 } else { -m } / d;
    let y = if far { 1.0 - q } else { q };
    let y = if size >= ONE_FROM { 1.0 } else { y };
    let y = f64::from_bits(y.to_bits() | (x.to_bits() & (1 << 63)));
    let y = if size < TINY { x * (1.0 + x) } else { y };
    // (a NaN fails every comparison above)
    if x.is_nan() { 1.0 / x + 1.0 } else { y }
}

/// `tanh` of each number.
#[inline(always)]
pub(crate) fn tanh(x: &[f64; LANES]) -> [f64; LANES] {
    let mut y = [0.0; LANES];
    for i in 0..LANES {
        y[i] = one(x[i]);
    }
    y
}

#[cfg(test)]
mod tests {
    use super::*;
    use larmorx_core::math::tanh_glibc;
    use larmorx_core::wide::{self, Kernel};

    struct Work<'a>(&'a [f64]);

    impl Kernel for Work<'_> {
        type Out = Vec<u64>;
        #[inline(always)]
        fn run<const BYTES: usize>(self) -> Vec<u64> {
            let packs = self.0.as_chunks::<LANES>().0;
            packs
                .iter()
                .flat_map(|p| tanh(p).map(f64::to_bits))
                .collect()
        }
    }

    #[test]
    fn every_form_has_glibc_s_bits() {
        let mut z = 0x9E37_79B9_7F4A_7C15u64;
        let mut x = vec![
            0.0,
            -0.0,
            f64::INFINITY,
            f64::NEG_INFINITY,
            22.0,
            1.0,
            -1.0,
            0.5,
        ];
        for edge in [HALF_LN2, THREE_HALVES_LN2, 2.0, 44.0, 2.0 * TINY] {
            for d in -40i64..40 {
                let at = f64::from_bits((edge / 2.0).to_bits().wrapping_add_signed(d));
                let far = f64::from_bits((edge / 2.0).to_bits().wrapping_add_signed(d << 31));
                x.extend([at, -at, far, -far]);
            }
        }
        for k in 1..64 {
            for d in -8i64..8 {
                let at = (f64::from(k) + 0.5) * std::f64::consts::LN_2 / 2.0;
                x.push(f64::from_bits(at.to_bits().wrapping_add_signed(d)));
            }
        }
        while x.len() < 1 << 20 {
            z ^= z << 13;
            z ^= z >> 7;
            z ^= z << 17;
            let u = (z >> 11) as f64 / (1u64 << 53) as f64;
            x.push(match z % 4 {
                0 => 50.0 * u - 25.0,
                1 => 4.0 * u - 2.0,
                2 => u * f64::exp2(-((z >> 5 & 63) as f64)),
                _ => f64::from_bits(z),
            });
        }
        let want: Vec<u64> = x.iter().map(|&x| tanh_glibc(x).to_bits()).collect();
        for w in wide::widths() {
            let got = wide::run_at(w, Work(&x));
            for i in 0..got.len() {
                let same = got[i] == want[i] || (x[i].is_nan() && f64::from_bits(got[i]).is_nan());
                assert!(same, "{w:?}: tanh({:e}) {:x} {:x}", x[i], got[i], want[i]);
            }
        }
    }
}
