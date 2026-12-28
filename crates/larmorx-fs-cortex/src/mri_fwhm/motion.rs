// SPDX-License-Identifier: Apache-2.0
//! The motion blurs of a slice (spec §3.3): each voxel a weighted mean along the line to the centre, or along the circle around it. Where
//! each voxel takes its samples is worked out once for all slices and frames.

use larmorx_core::math::{Libm, atan2};
use larmorx_fs_core::sse::{add64, mul64, narrow, widen};
use larmorx_fs_surf::threads::each;

use super::grid::{Number, get};
use super::options::{Motion, per_deviation};

/// Where a voxel's samples lie.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Way {
    Radial,
    Tangential,
}

/// Every voxel's samples in a slice.
pub(super) struct Blur {
    n: [usize; 2],
    /// Where each voxel's samples begin in the two lists.
    start: Vec<u32>,
    from: Vec<u32>,
    weights: Vec<f64>,
}

/// Whether the blur's angles are taken as FreeSurfer takes them (FS-2379).
pub(super) fn is_skewed(sizes: [f32; 3], way: Way) -> bool {
    way == Way::Tangential || sizes[0] != sizes[1]
}

/// The nearest whole number, a half away from 0 (a sample half a voxel before the first one lies outside).
fn nearest(v: f64) -> f64 {
    (v + 0.5f64.copysign(v)).trunc()
}

/// How the samples are laid out.
#[derive(Clone, Copy)]
pub(super) struct Layout {
    pub way: Way,
    /// The angles as FreeSurfer takes them (FS-2379).
    pub skewed: bool,
    /// The centre is the slice's first voxel and the samples lie on one point: FreeSurfer's without `--smooth-only` (FS-2075).
    pub astray: bool,
    /// A voxel whose width is below 0 becomes 0 (FS-2491), else it stays.
    pub lost: bool,
}

impl Blur {
    /// The samples for slices of `n` voxels of a size, and whether a voxel's width is below 0.
    pub fn new(
        libm: Libm,
        n: [usize; 2],
        sizes: [f32; 3],
        motion: Motion,
        layout: Layout,
    ) -> (Blur, bool) {
        let [w, h] = n;
        let [x_size, y_size] = [widen(sizes[0]), widen(sizes[1])];
        let Layout {
            way,
            skewed,
            astray,
            lost,
        } = layout;
        let step = if astray { 0.0 } else { x_size / 2.0 };
        let [middle_x, middle_y] = [w, h].map(|n| if astray { 0.0 } else { (n / 2) as f64 });
        let mut b = Blur {
            n,
            start: vec![0],
            from: Vec::new(),
            weights: Vec::new(),
        };
        let mut below = false;
        let mut found: Vec<(Option<u32>, f64)> = Vec::new();
        for r in 0..h {
            for c in 0..w {
                let (right, down) = (c as f64 - middle_x, r as f64 - middle_y);
                // (a voxel's place in mm is a `float`)
                let [x, y] = [(right, 0), (down, 1)].map(|(at, k)| widen(at as f32 * sizes[k]));
                let exact = (x * x + y * y).sqrt();
                let far = widen(narrow(exact));
                // (where the voxels are square both are one angle, and FreeSurfer's last digits are kept)
                let angle = match skewed || sizes[0] == sizes[1] {
                    true => atan2(down, right),
                    false => atan2(y, x),
                };
                let angle = widen(narrow(angle));
                let width = widen(narrow(motion.width + exact * motion.slope / 100.0));
                below |= width < 0.0 && !astray;
                if width == 0.0 || width < 0.0 && !astray && !lost {
                    b.from.push((r * w + c) as u32);
                    b.weights.push(1.0);
                    b.start.push(b.from.len() as u32);
                    continue;
                }
                let std = width / per_deviation();
                let half = if astray {
                    0.0
                } else {
                    (4.0 * std / step).ceil()
                };
                let count = 2 * half as i64 + 1;
                // (the samples' weights go by their distances from the centre, whichever way they lie)
                let first = widen(narrow(exact - half * step));
                let turn = step / exact;
                let turned = angle - turn * if skewed { count as f64 / 2.0 } else { half };
                found.clear();
                let mut sum = 0.0;
                for i in 0..count {
                    let at = first + i as f64 * step;
                    let off = at - far;
                    let weight = libm.exp(-(off * off) / (2.0 * std * std));
                    sum += weight;
                    let (px, py) = match way {
                        Way::Radial => (at * libm.cos(angle), at * libm.sin(angle)),
                        Way::Tangential if exact > 0.0 => {
                            let a = turned + i as f64 * turn;
                            (exact * libm.cos(a), exact * libm.sin(a))
                        }
                        // (the centre has no circle around it)
                        Way::Tangential if skewed => (f64::NAN, f64::NAN),
                        Way::Tangential => (0.0, 0.0),
                    };
                    let column = nearest(px / x_size + middle_x);
                    let row = nearest(py / y_size + middle_y);
                    let inside = column >= 0.0 && column < w as f64 && row >= 0.0 && row < h as f64;
                    let voxel = inside.then(|| (row as usize * w + column as usize) as u32);
                    found.push((voxel, weight));
                }
                for &(voxel, weight) in &found {
                    if let Some(voxel) = voxel {
                        b.from.push(voxel);
                        b.weights.push(weight / sum);
                    }
                }
                b.start.push(b.from.len() as u32);
            }
        }
        (b, below)
    }

    /// Blurs a frame.
    pub fn apply(&self, v: &mut [Number], threads: usize) {
        let size = self.n[0] * self.n[1];
        if size == 0 {
            return;
        }
        each(
            threads,
            v.chunks_mut(size).collect(),
            |slice: &mut [Number]| {
                let before = slice.to_vec();
                for (out, s) in slice.iter_mut().zip(self.start.windows(2)) {
                    let samples = s[0] as usize..s[1] as usize;
                    let from = self.from[samples.clone()].iter();
                    let sum = from
                        .zip(&self.weights[samples])
                        .fold(0f32, |sum, (&i, &w)| {
                            let v = widen(get(&before[i as usize]));
                            narrow(add64(mul64(v, w), widen(sum)))
                        });
                    *out = sum.to_le_bytes();
                }
            },
        );
    }
}
