// SPDX-License-Identifier: Apache-2.0
//! The solid that belongs to a vertex between two surfaces of one mesh, and which points are inside
//! (`specs/wb-volume-to-surface-mapping.md` §4.1).
//!
//! A solid is a list of triangles: its two caps, and each side face cut into two triangles both ways. For
//! each triangle all points of a vertex's voxels are looked at together, lane by lane; whether a ray passes
//! an edge on one side or the other is worked out from the edge alone, its ends in the order of their x, so
//! the triangles that share it always agree.

use crate::mesh::Neighbours;

/// Points looked at together.
pub const LANES: usize = 16;

type V3 = [f32; 3];

/// A triangle of a solid.
struct Face {
    corners: [V3; 3],
    /// Bit 0: in the first cut; bit 1: in the second. Those of the caps are in both; of a side face's four, two
    /// in each.
    cuts: u8,
    /// The last one of a side face, or a cap's: what was found of it is reckoned up.
    last: bool,
}

/// The triangles around each vertex, and two surfaces they stand between.
pub struct Ribbon<'a> {
    pub inner: &'a [V3],
    pub outer: &'a [V3],
    /// For each vertex, its triangles and which of their corners it is, one list behind the other.
    start: Vec<u32>,
    around: Vec<(u32, u8)>,
    triangles: &'a [[i32; 3]],
    edges: Neighbours,
    thin: bool,
}

/// How often the points of a vertex's voxels are inside: 2 for one that is whatever way the side faces are
/// cut, 1 for one between the two cuts.
#[derive(Default)]
pub struct Inside {
    faces: Vec<Face>,
    /// The points, in lanes.
    pub points: [Vec<f32>; 3],
    /// For each point, bit 0: it is inside so far; bit 1: it lies between the two cuts of some side face.
    odd: Vec<u32>,
    /// For each point, which cuts of the side face its ray crosses.
    face: Vec<u32>,
    pub counts: Vec<u8>,
}

impl<'a> Ribbon<'a> {
    /// `thin`: each triangle gives a vertex the quarter next to it.
    pub fn new(
        inner: &'a [V3],
        outer: &'a [V3],
        triangles: &'a [[i32; 3]],
        thin: bool,
    ) -> Ribbon<'a> {
        let n = inner.len();
        let mut start = vec![0u32; n + 1];
        for &v in triangles.as_flattened() {
            start[v as usize + 1] += 1;
        }
        for v in 0..n {
            start[v + 1] += start[v];
        }
        let mut next = start.clone();
        let mut around = vec![(0, 0); 3 * triangles.len()];
        for (i, t) in triangles.iter().enumerate() {
            for (k, &v) in t.iter().enumerate() {
                around[next[v as usize] as usize] = (i as u32, k as u8);
                next[v as usize] += 1;
            }
        }
        Ribbon {
            inner,
            outer,
            start,
            around,
            triangles,
            edges: Neighbours::new(n, triangles),
            thin,
        }
    }

    fn around(&self, v: usize) -> &[(u32, u8)] {
        &self.around[self.start[v] as usize..self.start[v + 1] as usize]
    }

    /// A vertex's place on both surfaces and its neighbours'.
    pub fn places(&self, v: usize) -> impl Iterator<Item = V3> {
        let all = std::iter::once(v).chain(self.edges.of(v).iter().map(|&w| w as usize));
        all.flat_map(|w| [self.inner[w], self.outer[w]])
    }

    /// Finds how often each of the points (`out.points`) is inside of a vertex's solid.
    #[inline(always)]
    pub fn count(&self, v: usize, out: &mut Inside) {
        out.faces.clear();
        for &(t, k) in self.around(v) {
            let t = self.triangles[t as usize].map(|v| v as usize);
            let k = usize::from(k);
            let at = |s: &[V3]| [s[v], s[t[(k + 1) % 3]], s[t[(k + 2) % 3]]];
            let (low, high) = (at(self.inner), at(self.outer));
            if self.thin {
                // the vertex, the middles of its two edges and the triangle's middle between them (that one
                // the same for all three vertices: they share the faces around it)
                let quarter = |c: [V3; 3], s: &[V3]| -> [V3; 4] {
                    let half = |a: V3, b: V3| std::array::from_fn(|k| (a[k] + b[k]) / 2.0);
                    let [p, q, r] = t.map(|v| s[v]);
                    let middle = std::array::from_fn(|k| (p[k] + q[k] + r[k]) / 3.0);
                    [c[0], half(c[0], c[1]), middle, half(c[0], c[2])]
                };
                let (low, high) = (quarter(low, self.inner), quarter(high, self.outer));
                for c in [&low, &high] {
                    out.cap([c[0], c[1], c[2]]);
                    out.cap([c[0], c[2], c[3]]);
                }
                out.side(low[1], low[2], high[2], high[1]);
                out.side(low[2], low[3], high[3], high[2]);
            } else {
                out.cap(low);
                out.cap(high);
                out.side(low[1], low[2], high[2], high[1]);
            }
        }
        out.cross();
    }
}

impl Inside {
    fn cap(&mut self, corners: [V3; 3]) {
        self.faces.push(Face {
            corners,
            cuts: 3,
            last: true,
        });
    }

    /// A side face with its corners in turn, cut both ways.
    fn side(&mut self, a: V3, b: V3, c: V3, d: V3) {
        let four = [
            ([a, b, c], 1),
            ([a, c, d], 1),
            ([a, b, d], 2),
            ([b, c, d], 2),
        ];
        for (i, (corners, cuts)) in four.into_iter().enumerate() {
            self.faces.push(Face {
                corners,
                cuts,
                last: i == 3,
            });
        }
    }

    #[inline(always)]
    fn cross(&mut self) {
        let n = self.points[0].len();
        for bits in [&mut self.odd, &mut self.face] {
            bits.clear();
            bits.resize(n, 0);
        }
        let mut met = false;
        for face in &self.faces {
            met |= crossed(face, &self.points, &mut self.face);
            if !(face.last && met) {
                continue;
            }
            met = false;
            // (a face crossed whichever way it is cut counts; where the cuts do not agree, the point is
            // between them, and half inside whatever the other faces say)
            for (odd, f) in self.odd.iter_mut().zip(&mut self.face) {
                *odd ^= u32::from(*f == 3);
                *odd |= u32::from(*f == 1 || *f == 2) << 1;
                *f = 0;
            }
        }
        self.counts.clear();
        self.counts.extend(
            self.odd
                .iter()
                .map(|&o| if o & 2 != 0 { 1 } else { 2 * o as u8 }),
        );
    }
}

#[inline(always)]
fn lanes_of(v: &[f32]) -> std::slice::Iter<'_, [f32; LANES]> {
    v.as_chunks::<LANES>().0.iter()
}

/// Turns the bits of a triangle's cuts for each point whose ray crosses it; whether there is one near.
#[inline(always)]
fn crossed(face: &Face, points: &[Vec<f32>; 3], bits: &mut [u32]) -> bool {
    let [a, b, c] = face.corners;
    let low = |k: usize| a[k].min(b[k]).min(c[k]);
    let high = |k: usize| a[k].max(b[k]).max(c[k]);
    let (from_x, to_x, from_y, to_y, top) = (low(0), high(0), low(1), high(1), high(2));
    let normal = {
        let u: V3 = std::array::from_fn(|k| b[k] - a[k]);
        let v: V3 = std::array::from_fn(|k| c[k] - a[k]);
        [
            u[1] * v[2] - u[2] * v[1],
            u[2] * v[0] - u[0] * v[2],
            u[0] * v[1] - u[1] * v[0],
        ]
    };
    if normal[2] == 0.0 || normal[2].is_nan() {
        return false;
    }
    // the edges with their ends in the order of x, and the y they have at a point's x
    let edges = [(a, b), (b, c), (c, a)].map(|(p, q)| if q[0] < p[0] { (q, p) } else { (p, q) });
    let slopes = edges.map(|(p, q)| (q[1] - p[1]) / (q[0] - p[0]));
    // (z at a point on the plane, from the first corner)
    let (dx, dy) = (-normal[0] / normal[2], -normal[1] / normal[2]);
    let cuts = u32::from(face.cuts);
    let [x, y, z] = points;
    let lanes = bits
        .as_chunks_mut::<LANES>()
        .0
        .iter_mut()
        .zip(lanes_of(x).zip(lanes_of(y)).zip(lanes_of(z)));
    let mut near = false;
    for (bits, ((x, y), z)) in lanes {
        let mut any = false;
        for i in 0..LANES {
            any |= (x[i] >= from_x)
                & (x[i] <= to_x)
                & (y[i] >= from_y)
                & (y[i] <= to_y)
                & (z[i] <= top);
        }
        if !any {
            continue;
        }
        near = true;
        let mut inside = [0u32; LANES];
        for ((p, q), slope) in edges.iter().zip(slopes) {
            for i in 0..LANES {
                let passes = (p[0] < x[i]) & !(q[0] < x[i]);
                let below = y[i] < p[1] + (x[i] - p[0]) * slope;
                inside[i] ^= u32::from(passes & below);
            }
        }
        for i in 0..LANES {
            let plane = a[2] + (x[i] - a[0]) * dx + (y[i] - a[1]) * dy;
            bits[i] ^= cuts * (inside[i] & u32::from(z[i] < plane));
        }
    }
    near
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_column_between_two_sheets() {
        // six triangles around a vertex, one sheet 3 above the other
        let ring: Vec<V3> = [
            [0.0, 0.0],
            [2.0, 0.0],
            [1.0, 2.0],
            [-1.0, 2.0],
            [-2.0, 0.0],
            [-1.0, -2.0],
            [1.0, -2.0],
        ]
        .iter()
        .map(|p| [p[0], p[1], 0.0])
        .collect();
        let above: Vec<V3> = ring.iter().map(|p| [p[0], p[1], 3.0]).collect();
        let triangles: Vec<[i32; 3]> = (0..6).map(|i| [0, i + 1, (i + 1) % 6 + 1]).collect();
        for thin in [false, true] {
            let ribbon = Ribbon::new(&ring, &above, &triangles, thin);
            let mut inside = Inside::default();
            let mut volume = 0.0;
            let step = 0.1;
            let points: Vec<V3> = (0..50 * 50 * 40)
                .map(|i| {
                    [
                        (i % 50) as f32 * step - 2.46,
                        (i / 50 % 50) as f32 * step - 2.47,
                        (i / 2500) as f32 * step - 0.51,
                    ]
                })
                .collect();
            for k in 0..3 {
                inside.points[k] = points.iter().map(|p| p[k]).collect();
            }
            ribbon.count(0, &mut inside);
            for &c in &inside.counts {
                volume += f64::from(c) / 2.0 * 1e-3;
            }
            let whole = if thin { 12.0 } else { 36.0 };
            assert!((volume / whole - 1.0).abs() < 0.05, "{thin}: {volume}");
        }
    }
}
