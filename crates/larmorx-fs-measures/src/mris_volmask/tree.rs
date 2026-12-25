// SPDX-License-Identifier: Apache-2.0
//! The distance of voxels far from a surface.
//!
//! [`super::near::distances`] lets each face look at the voxels around it: right for a few voxels, too much for many. A voxel farther away asks a
//! tree of boxes, and it knows nearly the answer: at most its neighbour's distance and 1 more. So few boxes are opened.

use super::near::{Exact, Placed};

/// Faces in a leaf.
const LEAF: usize = 4;

/// The faces in boxes in boxes: a complete binary tree over the faces in an order that keeps near ones together.
pub(crate) struct Tree<'a> {
    s: &'a Placed<'a>,
    faces: Vec<u32>,
    /// Each node's low and high corners; the children of `k` are `2 k + 1` and `2 k + 2`.
    boxes: Vec<[[f32; 3]; 2]>,
    /// The first leaf's node.
    leaves: usize,
}

const EMPTY: [[f32; 3]; 2] = [[f32::INFINITY; 3], [f32::NEG_INFINITY; 3]];

fn join(a: &[[f32; 3]; 2], b: &[[f32; 3]; 2]) -> [[f32; 3]; 2] {
    [
        [0, 1, 2].map(|k| a[0][k].min(b[0][k])),
        [0, 1, 2].map(|k| a[1][k].max(b[1][k])),
    ]
}

impl<'a> Tree<'a> {
    pub fn new(s: &'a Placed<'a>) -> Tree<'a> {
        let whole = |f: &u32| {
            let c = s.faces[*f as usize].map(|v| s.at[v as usize]);
            c.iter().flatten().all(|v| v.is_finite())
        };
        let mut faces: Vec<u32> = (0..s.faces.len() as u32).filter(whole).collect();
        let count = faces.len().div_ceil(LEAF).next_power_of_two();
        let middle = |f: u32, k: usize| {
            let [a, b, c] = s.faces[f as usize].map(|v| s.at[v as usize][k]);
            a + b + c
        };
        // halves along the longest side of the faces' middles, down to the leaves
        let mut parts = Vec::with_capacity(count);
        parts.push(0..faces.len());
        while parts.len() < count {
            let mut next = Vec::with_capacity(2 * parts.len());
            for part in parts {
                let list = &mut faces[part.clone()];
                let mut b = EMPTY;
                for &f in &*list {
                    let m = [0, 1, 2].map(|k| middle(f, k));
                    b = join(&b, &[m, m]);
                }
                let long = [0, 1, 2].map(|k| b[1][k] - b[0][k]);
                let k = if long[0] >= long[1] && long[0] >= long[2] {
                    0
                } else if long[1] >= long[2] {
                    1
                } else {
                    2
                };
                let half = list.len() / 2;
                if half > 0 {
                    list.select_nth_unstable_by(half, |&a, &b| {
                        middle(a, k).total_cmp(&middle(b, k)).then(a.cmp(&b))
                    });
                }
                let cut = part.start + half;
                next.push(part.start..cut);
                next.push(cut..part.end);
            }
            parts = next;
        }
        let leaves = count - 1;
        let mut boxes = vec![EMPTY; leaves + count];
        let mut placed = vec![u32::MAX; count * LEAF];
        for (n, part) in parts.into_iter().enumerate() {
            for (i, &f) in faces[part].iter().enumerate() {
                placed[n * LEAF + i] = f;
                for v in s.faces[f as usize] {
                    let v = s.at[v as usize];
                    boxes[leaves + n] = join(&boxes[leaves + n], &[v, v]);
                }
            }
        }
        for k in (0..leaves).rev() {
            boxes[k] = join(&boxes[2 * k + 1], &boxes[2 * k + 2]);
        }
        Tree {
            s,
            faces: placed,
            boxes,
            leaves,
        }
    }

    /// The squared distance of a point from a node's box, not more.
    fn outside(&self, node: usize, p: [f64; 3]) -> f64 {
        let [lo, hi] = &self.boxes[node];
        let mut sum = 0.0;
        for k in 0..3 {
            let d = (f64::from(lo[k]) - p[k]).max(p[k] - f64::from(hi[k]));
            if d > 0.0 {
                sum += d * d;
            }
        }
        sum * (1.0 - 1e-12)
    }

    /// The least squared distance of a face from `p`, where it is at most `bound`; else `bound`.
    pub fn nearest(&self, p: [f64; 3], bound: f64) -> f64 {
        let mut best = bound;
        let mut open = [(0u32, 0.0f64); 64];
        let mut count = 1;
        while count > 0 {
            count -= 1;
            let (node, away) = open[count];
            // (faces that share the nearest corner are as near: the least of their numbers counts)
            if away > best {
                continue;
            }
            let node = node as usize;
            if node >= self.leaves {
                let at = (node - self.leaves) * LEAF;
                for &f in &self.faces[at..at + LEAF] {
                    if f != u32::MAX {
                        let d = Exact::new(&self.s.corners(f as usize), p).square([0.0; 3]);
                        best = best.min(d);
                    }
                }
                continue;
            }
            let children = [2 * node + 1, 2 * node + 2].map(|c| (c as u32, self.outside(c, p)));
            let [near, far] = if children[0].1 <= children[1].1 {
                children
            } else {
                [children[1], children[0]]
            };
            for c in [far, near] {
                if c.1 <= best {
                    open[count] = c;
                    count += 1;
                }
            }
        }
        best
    }
}
