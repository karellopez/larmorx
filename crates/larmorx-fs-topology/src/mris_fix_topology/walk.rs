// SPDX-License-Identifier: Apache-2.0
//! Whether a face is listed in one of a box of voxels: the walk of [`larmorx_fs_surf::crossing::voxels_of`], ended where it meets the box and
//! without the list, which takes long to make for a face that spans half the sphere.

use larmorx_fs_surf::crossing::{Triangle, Voxel, voxel};

fn less(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// Whether one of the voxels a face is listed in lies in the box from `low` to `high`.
pub(crate) fn meets(t: &Triangle, low: &Voxel, high: &Voxel) -> bool {
    // (between two voxels of the walk every one of the box they span is listed)
    let spanned = |a: Voxel, b: Voxel| {
        (0..3).fold(true, |meet, k| {
            meet & (a[k].min(b[k]) <= high[k]) & (a[k].max(b[k]) >= low[k])
        })
    };
    let [a, b, c] = *t;
    let (ab, ac) = (less(a, b), less(a, c));
    let (sb, sc) = (dot(ab, ab), dot(ac, ac));
    let long = if sb >= sc { sb } else { sc }.sqrt();
    let steps = (2.0 * long).ceil().max(1.0);
    let (db, dc) = (ab.map(|d| d / steps), ac.map(|d| d / steps));
    let (mut p, mut q) = (b, c);
    let (mut at_p, mut at_q) = (voxel(p), voxel(q));
    for step in 0..=steps as usize {
        if step > 0 {
            for k in 0..3 {
                p[k] += db[k];
                q[k] += dc[k];
            }
        }
        let (now_p, now_q) = (voxel(p), voxel(q));
        if spanned(at_p, now_p) || spanned(at_q, now_q) {
            return true;
        }
        (at_p, at_q) = (now_p, now_q);
        if now_p == now_q || !spanned(now_p, now_q) {
            continue;
        }
        let rung = less(q, p);
        let pieces = (2.0 * dot(rung, rung).sqrt()).ceil().max(1.0);
        let part = 0.9995 / pieces;
        let d = rung.map(|r| r * part);
        let (mut r, mut at) = (p, now_p);
        for _ in 0..pieces as usize {
            for k in 0..3 {
                r[k] += d[k];
            }
            let now = voxel(r);
            if now != at && spanned(at, now) {
                return true;
            }
            at = now;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use larmorx_fs_surf::crossing::voxels_of;

    #[test]
    fn the_walk_meets_what_the_list_holds() {
        let mut n = 0u64;
        let mut draw = |wide: f64| {
            n = n
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            ((n >> 33) as f64 / (1u64 << 31) as f64 - 0.5) * wide
        };
        let mut list = Vec::new();
        let mut met = 0;
        for turn in 0..4000 {
            let wide = [1.0, 3.0, 12.0, 30.0][turn % 4];
            let t: Triangle = std::array::from_fn(|_| std::array::from_fn(|_| draw(wide)));
            voxels_of(&t, &mut list);
            let low = voxel(std::array::from_fn(|_| draw(wide)));
            let high = std::array::from_fn(|k| low[k] + (turn / 4 % 3) as i32);
            let holds = |v: &Voxel| (0..3).all(|k| low[k] <= v[k] && v[k] <= high[k]);
            let want = list.iter().any(holds);
            met += usize::from(want);
            assert_eq!(meets(&t, &low, &high), want, "{t:?} {low:?} {high:?}");
        }
        assert!((400..3600).contains(&met), "{met}");
    }
}
