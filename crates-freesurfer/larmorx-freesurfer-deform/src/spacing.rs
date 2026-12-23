// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The mean distance between neighbours, summed on every thread at once (relay 7 of track G,
//! speed): [`mean`], the value of [`mean_spacing`], whose sum runs over the vertices in the order of
//! their numbers.
//!
//! The order matters only where a sum is rounded, and this one is not. A distance is a `float`: a
//! whole multiple of the last place `q` of the smallest one that is not 0. So is every partial sum,
//! and a `double` holds every multiple of `q` up to `2^53 q`. While the total stays below that (here:
//! below `2^52 q`, so that a total rounded on the way could not hide it), every addition is exact in
//! any order. On a surface of 160,000 vertices 0.7 mm apart that asks for a smallest distance
//! of 0.002 mm or more; otherwise [`mean_spacing`] itself gives the answer.

use larmorx_freesurfer_surf::par;

use crate::layout::Layout;
use crate::placeterms::{Cols, mean_spacing};

/// `MRIScomputeTotalVertexSpacingStats`' mean, as [`mean_spacing`] gives it.
pub(crate) fn mean(c: &Cols<'_>, lay: &Layout, threads: usize) -> f64 {
    let ps = par::parts(threads, c.pos.len());
    let parts = par::run_parts(&ps, vec![(); ps.len()], |lo, hi, ()| {
        let (mut sum, mut count, mut least) = (0.0f64, 0u64, f32::INFINITY);
        for i in lo..hi {
            if c.rip[i] {
                continue;
            }
            let x = c.pos[i];
            let l = lay.all.list(i);
            count += l.len() as u64;
            for &u in l {
                let y = c.pos[u as usize];
                let e = [y[0] - x[0], y[1] - x[1], y[2] - x[2]];
                let d = (e[2] * e[2] + (e[0] * e[0] + e[1] * e[1])).sqrt();
                sum += f64::from(d);
                least = least.min(if d == 0.0 { f32::INFINITY } else { d });
            }
        }
        (sum, count, least)
    });
    let (mut sum, mut count, mut least) = (0.0f64, 0u64, f32::INFINITY);
    for (s, n, l) in parts {
        sum += s;
        count += n;
        least = least.min(l);
    }
    if exact(sum, least) {
        sum / count as f64
    } else {
        mean_spacing(c, lay, threads)
    }
}

/// Whether every partial sum of the distances is exact: `total` below `2^52` times the last place
/// of the smallest one above 0 (none: `least` infinite). A NaN's or an infinite total is not.
fn exact(total: f64, least: f32) -> bool {
    if least == f32::INFINITY {
        return total == 0.0;
    }
    // (a subnormal's last place is the smallest normal number's)
    let exponent = u64::from(least.to_bits() >> 23 & 0xff).max(1);
    // 2^(52 + (exponent - 127) - 23)
    let bound = f64::from_bits((1023 + 52 + exponent - 127 - 23) << 52);
    total < bound
}

#[cfg(test)]
mod tests {
    use super::exact;

    #[test]
    fn the_sum_is_exact_only_below_its_bound() {
        assert!(exact(7e5, 0.01));
        assert!(exact(1048575.0, 1.0 / 512.0));
        assert!(!exact(1048576.0, 1.0 / 512.0));
        assert!(!exact(7e5, 1e-4));
        assert!(!exact(f64::NAN, 0.5));
        assert!(!exact(f64::INFINITY, 0.5));
        assert!(exact(0.0, f32::INFINITY));
        assert!(!exact(f64::NAN, f32::INFINITY));
        assert!(!exact(1.0, f32::MIN_POSITIVE / 4.0));
        // sums in two orders: the same bits within the bound
        let d: Vec<f32> = (0..200_000u32)
            .map(|i| 0.02 + (i.wrapping_mul(2_654_435_761) >> 8) as f32 * 1e-7)
            .collect();
        let up: f64 = d.iter().map(|&x| f64::from(x)).sum();
        let down: f64 = d.iter().rev().map(|&x| f64::from(x)).sum();
        assert!(exact(up, 0.02));
        assert_eq!(up.to_bits(), down.to_bits());
    }
}
