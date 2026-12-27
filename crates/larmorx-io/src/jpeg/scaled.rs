// SPDX-License-Identifier: Apache-2.0 AND IJG
//! What release 9f of IJG's library (14-Jan-2024, Guido Vollbeding) does otherwise than 6b when it
//! reads a file: the inverse transforms to blocks of 16 samples across or down (`jidctint.c`:
//! `jpeg_idct_16x16`, `jpeg_idct_16x8`, `jpeg_idct_8x16`), by which it brings colour planes of half
//! the size to the full one, and the choice of them (`jpeg_calc_output_dimensions`, `jdmaster.c`).

use super::decode::range_limit;

const CONST_BITS: u32 = 13;
const PASS1_BITS: u32 = 2;

/// `FIX(x)`.
const fn fix(x: f64) -> i64 {
    (x * 8192.0 + 0.5) as i64
}

/// The size of a component's blocks after the transform, across or down: twice 8 where the
/// component has at most half the samples and the factors allow it.
pub(super) fn block_size(factor: i32, largest: i32) -> usize {
    // (`DCT_scaled_size` doubles while it is at most 8.)
    if largest % (factor * 2) == 0 { 16 } else { 8 }
}

/// The 8-point kernel; `x[0]` and `x[4]` are scaled by `2^13` already.
#[inline(always)]
fn eight(x: [i64; 8]) -> [i64; 8] {
    let (t0, t1) = (x[0] + x[4], x[0] - x[4]);
    let z1 = (x[2] + x[6]) * 4433;
    let (t2, t3) = (z1 + x[2] * 6270, z1 - x[6] * 15137);
    let even = [t0 + t2, t1 + t3, t1 - t3, t0 - t2];
    let z1 = (x[7] + x[3] + x[5] + x[1]) * 9633;
    let z2 = (x[7] + x[3]) * -16069 + z1;
    let z3 = (x[5] + x[1]) * -3196 + z1;
    let z1 = (x[7] + x[1]) * -7373;
    let (o0, o3) = (x[7] * 2446 + z1 + z2, x[1] * 12299 + z1 + z3);
    let z1 = (x[5] + x[3]) * -20995;
    let (o1, o2) = (x[5] * 16819 + z1 + z3, x[3] * 25172 + z1 + z2);
    let odd = [o3, o2, o1, o0];
    std::array::from_fn(|i| {
        if i < 4 {
            even[i] + odd[i]
        } else {
            even[7 - i] - odd[7 - i]
        }
    })
}

/// The 16-point kernel; `x[0]` is scaled by `2^13` already.
#[inline(always)]
fn sixteen(x: [i64; 8]) -> [i64; 16] {
    let (t1, t2) = (x[4] * fix(1.306562965), x[4] * 4433);
    let (t10, t11, t12, t13) = (x[0] + t1, x[0] - t1, x[0] + t2, x[0] - t2);
    let d = x[2] - x[6];
    let (z4, z3) = (d * fix(0.275899379), d * fix(1.387039845));
    let t0 = z3 + x[6] * 20995;
    let t1 = z4 + x[2] * 7373;
    let t2 = z3 - x[2] * fix(0.601344887);
    let t3 = z4 - x[6] * fix(0.509795579);
    let even = [
        t10 + t0,
        t12 + t1,
        t13 + t2,
        t11 + t3,
        t11 - t3,
        t13 - t2,
        t12 - t1,
        t10 - t0,
    ];

    let (z1, z2, z3, z4) = (x[1], x[3], x[5], x[7]);
    let mut t1 = (z1 + z2) * fix(1.353318001);
    let mut t2 = (z1 + z3) * fix(1.247225013);
    let mut t3 = (z1 + z4) * fix(1.093201867);
    let mut t10 = (z1 - z4) * fix(0.897167586);
    let mut t11 = (z1 + z3) * fix(0.666655658);
    let mut t12 = (z1 - z2) * fix(0.410524528);
    let t0 = t1 + t2 + t3 - z1 * fix(2.286341144);
    let t13 = t10 + t11 + t12 - z1 * fix(1.835730603);
    let z = (z2 + z3) * fix(0.138617169);
    t1 += z + z2 * fix(0.071888074);
    t2 += z - z3 * fix(1.125726048);
    let z = (z3 - z2) * fix(1.407403738);
    t11 += z - z3 * fix(0.766367282);
    t12 += z + z2 * fix(1.971951411);
    let z2 = z2 + z4;
    let z = z2 * -fix(0.666655658);
    t1 += z;
    t3 += z + z4 * fix(1.065388962);
    let z = z2 * -fix(1.247225013);
    t10 += z + z4 * fix(3.141271809);
    t12 += z;
    let z = (z3 + z4) * -fix(1.353318001);
    t2 += z;
    t3 += z;
    let z = (z4 - z3) * fix(0.410524528);
    t10 += z;
    t11 += z;
    let odd = [t0, t1, t2, t3, t10, t11, t12, t13];
    std::array::from_fn(|i| {
        if i < 8 {
            even[i] + odd[i]
        } else {
            even[15 - i] - odd[15 - i]
        }
    })
}

/// The inverse transform of one block to `width` by `height` samples, 8 or 16 each and not both 8,
/// into `out` (rows of `stride` samples).
pub(super) fn idct(
    coef: &[i16; 64],
    quant: &[i32; 64],
    (width, height): (usize, usize),
    out: &mut [u8],
    stride: usize,
) {
    let mut columns = [[0i64; 8]; 16];
    for c in 0..8 {
        let mut x: [i64; 8] = std::array::from_fn(|r| {
            i64::from(i32::from(coef[r * 8 + c]).wrapping_mul(quant[r * 8 + c]))
        });
        // The rounding of the shift below.
        x[0] = (x[0] << CONST_BITS) + (1 << (CONST_BITS - PASS1_BITS - 1));
        let mut put = |values: &[i64]| {
            for (row, v) in columns.iter_mut().zip(values) {
                row[c] = i64::from((v >> (CONST_BITS - PASS1_BITS)) as i32);
            }
        };
        if height == 16 {
            put(&sixteen(x));
        } else {
            x[4] <<= CONST_BITS;
            put(&eight(x));
        }
    }
    for (r, row) in columns.iter().take(height).enumerate() {
        let mut x = *row;
        x[0] = (x[0] + (1 << (PASS1_BITS + 2))) << CONST_BITS;
        let line = &mut out[r * stride..][..width];
        let mut put = |values: &[i64]| {
            for (o, v) in line.iter_mut().zip(values) {
                *o = range_limit((v >> (CONST_BITS + PASS1_BITS + 3)) as i32);
            }
        };
        if width == 16 {
            put(&sixteen(x));
        } else {
            x[4] <<= CONST_BITS;
            put(&eight(x));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_coefficient_alone_fills_the_block() {
        let mut coef = [0i16; 64];
        coef[0] = 40;
        let quant = [4i32; 64];
        for (w, h) in [(16, 16), (16, 8), (8, 16)] {
            let mut out = vec![0u8; w * h];
            idct(&coef, &quant, (w, h), &mut out, w);
            assert!(out.iter().all(|&v| v == 128 + 20), "{w} x {h}: {out:?}");
        }
        assert_eq!(block_size(1, 2), 16);
        assert_eq!(block_size(1, 4), 16);
        assert_eq!(block_size(2, 2), 8);
        assert_eq!(block_size(2, 3), 8);
    }
}
