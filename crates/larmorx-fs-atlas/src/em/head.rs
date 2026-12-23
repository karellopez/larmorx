// SPDX-License-Identifier: Apache-2.0
//! The head's box in a smoothed volume (`specs/freesurfer-volume.md` §20): from the centre of mass of
//! what is above a threshold, walks along the axes to the edges, each edge where the longest dark
//! run begins.

use rayon::prelude::*;

/// A smoothed volume (x fastest) and what it holds outside.
pub struct Head<'a> {
    pub values: &'a [f32],
    pub extent: [usize; 3],
    pub outside: f32,
}

/// The first voxel of a box on each axis and its extents.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Box3 {
    pub first: [i32; 3],
    pub extent: [i32; 3],
}

impl Box3 {
    pub fn last(&self) -> [i32; 3] {
        [0, 1, 2].map(|a| self.first[a] + self.extent[a] - 1)
    }
}

/// Which walk: the one to the left edge, the one to the top, or another.
#[derive(Clone, Copy, PartialEq)]
enum Walk {
    Left,
    Top,
    Other,
}

impl Head<'_> {
    /// The centre of mass of the values above `least` (0 with none).
    fn centre(&self, least: f32) -> [f64; 3] {
        let [w, h, _] = self.extent;
        let slices: Vec<[f64; 4]> = self
            .values
            .par_chunks((w * h).max(1))
            .enumerate()
            .map(|(z, slice)| {
                let mut sum = [0.0f64; 4];
                for (y, row) in slice.chunks(w).enumerate() {
                    let (mut n, mut at) = (0.0f64, 0.0f64);
                    for (x, &v) in row.iter().enumerate() {
                        let v = if v > least { f64::from(v) } else { 0.0 };
                        n += v;
                        at += x as f64 * v;
                    }
                    sum[0] += at;
                    sum[1] += y as f64 * n;
                    sum[2] += z as f64 * n;
                    sum[3] += n;
                }
                sum
            })
            .collect();
        let mut sum = [0.0f64; 4];
        for s in slices {
            sum.iter_mut().zip(s).for_each(|(a, b)| *a += b);
        }
        if sum[3] > 0.0 {
            [sum[0] / sum[3], sum[1] / sum[3], sum[2] / sum[3]]
        } else {
            [0.0; 3]
        }
    }

    fn value(&self, p: [i32; 3]) -> f32 {
        let inside = (0..3).all(|a| p[a] >= 0 && (p[a] as usize) < self.extent[a]);
        if inside {
            let [x, y, z] = p.map(|v| v as usize);
            self.values[(z * self.extent[1] + y) * self.extent[0] + x]
        } else {
            self.outside
        }
    }

    /// One walk along `axis` from `from`, up or down to the volume's end; its edge.
    fn edge(&self, axis: usize, from: [i32; 3], up: bool, threshold: f32, kind: Walk) -> i32 {
        let start = from[axis];
        let end = if up { self.extent[axis] as i32 - 1 } else { 0 };
        // the dark run under way and its first place, the bright samples in a row, the longest dark
        // run and the edge it gives, and (to the top) the most bright samples before a dark one
        let (mut dark, mut first, mut bright) = (0, start, 0);
        let (mut longest, mut edge, mut most) = (0, start, 0);
        let mut at = start;
        while if up { at <= end } else { at >= end } {
            let mut p = from;
            p[axis] = at;
            if self.value(p) < threshold {
                most = most.max(bright);
                if dark == 0 {
                    first = at;
                }
                dark += 1;
                bright = 0;
            } else {
                bright += 1;
                if bright > 30 {
                    longest = 0;
                }
                if dark > longest || (kind != Walk::Left && dark == longest) {
                    (longest, edge, most) = (dark, first, 0);
                }
                dark = 0;
            }
            at += if up { 1 } else { -1 };
        }
        if dark > longest || (kind == Walk::Top && dark > longest / 2 && most > 15) {
            (longest, edge) = (dark, first);
        }
        if longest < 10 { end } else { edge }
    }

    /// The head's box above the whole number `threshold`; the lines printed when the middle of the
    /// head has to be looked for higher up, and none when it is not found.
    pub fn find(&self, threshold: i32, say: &mut dyn FnMut(String)) -> Option<Box3> {
        let nint = |v: f64| v.round() as i32;
        let [cx, mut cy, cz] = self.centre(f32::from(threshold as u8));
        let t = threshold as f32;
        let (x, z) = (nint(cx), nint(cz));
        let mut b = Box3::default();
        loop {
            let at = [x, nint(cy), z];
            b.first[0] = self.edge(0, at, false, t, Walk::Left);
            b.extent[0] = self.edge(0, at, true, t, Walk::Other) - b.first[0] + 1;
            if b.extent[0] > 10 {
                break;
            }
            cy -= 10.0;
            let y = nint(cy);
            say(format!(
                "left/right detection failed, moving y coord to {} from {y}",
                y + 10
            ));
            if cy < 0.0 {
                return None;
            }
        }
        let y = nint(cy);
        b.first[1] = self.edge(1, [(x - 20).max(0), y, z], false, t, Walk::Top);
        b.extent[1] = self.edge(1, [x, y, z], true, t, Walk::Other) - b.first[1] + 1;
        for x in [x, x - 15] {
            b.first[2] = self.edge(2, [x, y, z], false, t, Walk::Other);
            b.extent[2] = self.edge(2, [x, y, z], true, t, Walk::Other) - b.first[2] + 1;
            if b.extent[2] >= 5 {
                break;
            }
        }
        Some(b)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ball_in_a_dark_volume_has_its_own_box() {
        let extent = [64usize, 60, 56];
        let mut values = vec![0f32; 64 * 60 * 56];
        for (i, v) in values.iter_mut().enumerate() {
            let (x, y, z) = (i % 64, i / 64 % 60, i / 64 / 60);
            let d = x.abs_diff(32).pow(2) + y.abs_diff(30).pow(2) + z.abs_diff(28).pow(2);
            *v = if d <= 15 * 15 { 100.0 } else { 0.0 };
        }
        let head = Head {
            values: &values,
            extent,
            outside: 0.0,
        };
        let b = head.find(20, &mut |s| panic!("{s}")).unwrap();
        // the walks end at the first dark voxel past the ball, at the top seen 20 voxels to the side
        assert_eq!((b.first[0], b.last()[0]), (16, 48));
        assert_eq!((b.first[2], b.last()[2]), (12, 44));
        assert_eq!(b.last()[1], 46);
    }

    #[test]
    fn a_head_too_narrow_to_be_one_is_not_found() {
        let values = vec![100f32; 8 * 40 * 40];
        let head = Head {
            values: &values,
            extent: [8, 40, 40],
            outside: 0.0,
        };
        let mut said = 0;
        assert_eq!(head.find(20, &mut |_| said += 1), None);
        assert!(said > 1);
    }
}
