// SPDX-License-Identifier: Apache-2.0
//! The solid that belongs to a vertex between two surfaces of one mesh, and which points are inside
//! (`specs/wb-volume-to-surface-mapping.md` §4.1).
//!
//! A solid is a list of triangles: its two caps, and each side face cut into two triangles both ways. A
//! triangle's plane is solved from its three corners in single precision, as the specification has it to the
//! last bit: points on a face are common where surfaces or voxels stand at round numbers, and which side
//! they fall on is a matter of that rounding. For each triangle all points of a vertex's voxels are looked
//! at together, lane by lane; what a rounded plane or edge can reach at most is worked out in the same
//! arithmetic, so whatever is passed over could not have been met.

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
            let ([p, a, b], [q, c, d]) = (at(self.inner), at(self.outer));
            if self.thin {
                // the middles of the two edges and the triangle's middle between them (that one the same
                // for all three vertices: they share the faces around it)
                let half = |a: V3, b: V3| -> V3 { std::array::from_fn(|k| (a[k] + b[k]) / 2.0) };
                let middle = |s: &[V3]| -> V3 {
                    let [p, q, r] = t.map(|v| s[v]);
                    std::array::from_fn(|k| (p[k] + q[k] + r[k]) / 3.0)
                };
                let (h, k, m) = (half(p, a), half(b, p), middle(self.inner));
                let (i, l, n) = (half(q, c), half(d, q), middle(self.outer));
                out.cap([p, k, m]);
                out.cap([p, m, h]);
                out.cap([q, i, n]);
                out.cap([q, n, l]);
                out.side(h, m, n, i);
                out.side(m, k, l, n);
            } else {
                out.cap([p, b, a]);
                out.cap([q, c, d]);
                out.side(a, b, d, c);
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

    /// A side face with its corners in turn, two on the inner surface and two on the outer one, cut both ways.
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

/// The plane z = A x + B y + C through three places: their three equations, x A + y B + C = z, solved by
/// elimination over the whole system, column by column. Of equally large elements the first is the pivot, so
/// the order of the places counts. None where a number of the three is none.
#[inline(always)]
fn plane(corners: &[V3; 3]) -> Option<V3> {
    let mut rows = corners.map(|[x, y, z]| [x, y, 1.0, z]);
    let mut done = 0;
    for column in 0..4 {
        if done == 3 {
            break;
        }
        let (mut pivot, mut most) = (done, 0.0f32);
        for (i, row) in rows.iter().enumerate().skip(done) {
            if row[column].abs() > most {
                (pivot, most) = (i, row[column].abs());
            }
        }
        if most == 0.0 {
            continue;
        }
        rows.swap(done, pivot);
        let by = rows[done][column];
        let own = rows[done].map(|v| v / by);
        rows[done] = own;
        for i in (0..3).filter(|&i| i != done) {
            let times = rows[i][column];
            for (v, o) in rows[i].iter_mut().zip(own) {
                *v -= o * times;
            }
        }
        done += 1;
    }
    let [a, b, c] = rows.map(|r| r[3]);
    (a + b + c).is_finite().then_some([a, b, c])
}

/// Turns the bits of a triangle's cuts for each point that is under it; whether there is one near.
#[inline(always)]
fn crossed(face: &Face, points: &[Vec<f32>; 3], bits: &mut [u32]) -> bool {
    let [a, b, c] = face.corners;
    let (from_x, to_x) = (a[0].min(b[0]).min(c[0]), a[0].max(b[0]).max(c[0]));
    let Some(plane) = plane(&face.corners) else {
        return false;
    };
    // the edges, each from its end with the lower x, and the y they have at a point's x
    let edges = [(a, b), (b, c), (c, a)].map(|(p, q)| if q[0] < p[0] { (q, p) } else { (p, q) });
    let slopes = edges.map(|(p, q)| (p[1] - q[1]) / (p[0] - q[0]));
    let edge = |i: usize, x: f32| slopes[i] * (x - edges[i].1[0]) + edges[i].1[1];
    // How far up and down they go: rounding keeps the order of what is rounded, so the most is at an end.
    let (mut from_y, mut to_y) = (f32::INFINITY, f32::NEG_INFINITY);
    for (i, (p, q)) in edges.iter().enumerate().filter(|(_, (p, q))| p[0] < q[0]) {
        for y in [edge(i, p[0]), edge(i, q[0])] {
            (from_y, to_y) = (from_y.min(y), to_y.max(y));
        }
    }
    let height = |x: f32, y: f32| x * plane[0] + y * plane[1] + plane[2];
    let mut top = f32::NEG_INFINITY;
    for (x, y) in [
        (from_x, from_y),
        (from_x, to_y),
        (to_x, from_y),
        (to_x, to_y),
    ] {
        // (no number, from numbers near the largest one: nothing is at or above it)
        let z = height(x, y);
        top = if z.is_nan() {
            f32::INFINITY
        } else {
            top.max(z)
        };
    }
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
            any |=
                (x[i] > from_x) & (x[i] <= to_x) & (y[i] >= from_y) & (y[i] < to_y) & (z[i] < top);
        }
        if !any {
            continue;
        }
        near = true;
        let mut inside = [0u32; LANES];
        for ((p, q), slope) in edges.iter().zip(slopes) {
            for i in 0..LANES {
                let passes = (p[0] < x[i]) & !(q[0] < x[i]);
                let above = slope * (x[i] - q[0]) + q[1] > y[i];
                inside[i] ^= u32::from(passes & above);
            }
        }
        for i in 0..LANES {
            let plane = x[i] * plane[0] + y[i] * plane[1] + plane[2];
            bits[i] ^= cuts * (inside[i] & u32::from(!(z[i] >= plane)));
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
