// SPDX-License-Identifier: Apache-2.0
//! The first rotation (`specs/mris_register.md` §4c): the angles that bring the whole sphere's folds nearest to the average ones, looked for
//! on a grid, coarse first, then finer around the best.

use std::collections::HashMap;

use larmorx_core::defects::FS_1583;
use larmorx_fs_core::Process;
use larmorx_fs_surf::map::Target;
use larmorx_fs_surf::shape::Shape;

/// The grid of angles.
struct Grid {
    /// The places, a power of two: the first is the lowest angle, the highest is none of them.
    n: i32,
    step: f32,
}

impl Grid {
    fn new(least: f32, largest: f32) -> Grid {
        let mut n = 1;
        while n < 1 << 20 && largest / n as f32 > least {
            n *= 2;
        }
        Grid {
            n,
            step: largest / n as f32,
        }
    }

    fn angle(&self, i: i32) -> f32 {
        (i - self.n / 2) as f32 * self.step
    }
}

/// The angles about z, y and x that make the sum of the differences least, and that sum.
pub(super) fn find(
    p: &mut Process,
    s: &Shape,
    target: &Target,
    own: &[f32],
    [least, largest]: [f32; 2],
    angles: i32,
) -> ([f32; 3], f64) {
    let radians = |a: f32| (f64::from(a) * std::f64::consts::PI / 180.0) as f32;
    let grid = Grid::new(radians(least), radians(largest));
    // (the vertices there are, on the sphere, in the file's order)
    let mut at = Vec::with_capacity(s.vertices());
    let mut there = Vec::with_capacity(s.vertices());
    for v in s.in_file_order().filter(|&v| !s.is_ripped(v)) {
        let [x, y, z, _] = s.at[v];
        let by = (100.0 / f64::from((x * x + y * y + z * z).sqrt())) as f32;
        at.push([x * by, y * by, z * by]);
        there.push(own[v]);
    }
    let mut stride = (grid.n + angles - 1) / angles.max(1) - 1;
    if stride < 1 {
        p.note(
            &FS_1583,
            "a step of 1 across the grid of angles (FreeSurfer's search never ends)",
        );
        stride = 1;
    }
    let mut known: HashMap<[i32; 3], f64> = HashMap::new();
    let mut best = [grid.n / 2; 3];
    let mut lowest: Option<f64> = None;
    loop {
        let centre = best;
        let line = |k: usize| -> Vec<i32> {
            (0..=angles)
                .map(|j| centre[k] + stride * (j - angles / 2))
                .filter(|i| (0..grid.n).contains(i))
                .collect()
        };
        let mut moved = false;
        for &g in &line(2) {
            for &b in &line(1) {
                let new: Vec<i32> = line(0)
                    .into_iter()
                    .filter(|&a| !known.contains_key(&[a, b, g]))
                    .collect();
                let turns: Vec<f32> = new.iter().map(|&a| grid.angle(a)).collect();
                let about = [grid.angle(b), grid.angle(g)];
                let sums = target.turned_errors(p, &at, &there, about, &turns, s.threads);
                for (&a, e) in new.iter().zip(sums) {
                    known.insert([a, b, g], e);
                    let here = [a, b, g];
                    let near = (0..3).all(|k| (here[k] - best[k]).abs() <= stride * angles / 3);
                    let better = match lowest {
                        None => near,
                        Some(l) if near => l >= e,
                        Some(l) => l > e,
                    };
                    if better {
                        (best, lowest, moved) = (here, Some(e), true);
                    }
                }
            }
        }
        if !moved {
            if stride == 1 {
                break;
            }
            stride /= 2;
        }
    }
    (best.map(|i| grid.angle(i)), lowest.unwrap_or(-1.0))
}
