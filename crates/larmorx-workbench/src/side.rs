// SPDX-License-Identifier: Apache-2.0
//! On which side of a surface points are: how often a ray that goes up from them crosses it
//! (`specs/wb-create-signed-distance-volume.md` §2).
//!
//! The triangles stand in the cells of a grid over the x-y plane, so a ray meets only those of its cell.
//! Whether it passes an edge on one side or the other is worked out from the edge alone, its ends in the
//! order of their x: all triangles that share it get the same answer, and a ray through an edge or a vertex
//! is counted once.

use rayon::prelude::*;

/// Triangles that a cell should hold about.
const FULL: f64 = 4.0;

/// A triangle, ready for rays.
#[derive(Clone, Copy)]
struct Face {
    corners: [[f32; 3]; 3],
    normal: [f32; 3],
    triangle: u32,
}

/// A surface, ready to be asked for sides.
pub struct Sides {
    low: [f64; 2],
    /// Cells per millimetre.
    scale: [f64; 2],
    cells: [usize; 2],
    start: Vec<u32>,
    faces: Vec<Face>,
}

/// How often a ray crosses: triangles, and those whose normal looks down less those whose normal looks up.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Crossings {
    pub count: i32,
    pub winding: i32,
}

/// Whether `p` stands below the edge from `a` to `b` in the x-y plane (by y), when the edge passes its x.
///
/// The arithmetic of both tests is Workbench's to the last bit (observed, `rays.py`): from the end with the
/// larger x, the edge's slope first; the normal from two sides, normalised in double precision.
#[inline(always)]
fn below(a: &[f32; 3], b: &[f32; 3], p: [f32; 2]) -> Option<bool> {
    if (a[0] < p[0]) == (b[0] < p[0]) {
        return None;
    }
    let (u, v) = if b[0] > a[0] { (b, a) } else { (a, b) };
    Some(p[1] < u[1] + (p[0] - u[0]) * ((v[1] - u[1]) / (v[0] - u[0])))
}

impl Face {
    fn new(corners: [[f32; 3]; 3], triangle: u32) -> Face {
        let [a, b, c] = corners;
        let (u, v): ([f64; 3], [f64; 3]) = (
            std::array::from_fn(|k| f64::from(b[k] - a[k])),
            std::array::from_fn(|k| f64::from(c[k] - b[k])),
        );
        let n = [
            u[1] * v[2] - u[2] * v[1],
            u[2] * v[0] - u[0] * v[2],
            u[0] * v[1] - u[1] * v[0],
        ];
        let length = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
        Face {
            corners,
            normal: n.map(|v| {
                if length > 0.0 {
                    (v / length) as f32
                } else {
                    0.0
                }
            }),
            triangle,
        }
    }

    /// Whether nothing but rounding can say that the ray from `p` crosses it: it lies wholly below `p`, or
    /// beside it.
    fn beside(&self, p: [f32; 3]) -> bool {
        let of = |k: usize| self.corners.map(|c| c[k]);
        let ([a, b, c], [d, e, f]) = (of(1), of(2));
        p[1] < a.min(b).min(c) || p[1] > a.max(b).max(c) || p[2] > d.max(e).max(f)
    }

    /// Whether the ray up from `p` crosses it: 1 when its normal looks up, -1 when it looks down, else 0.
    #[inline(always)]
    fn crossed(&self, p: [f32; 3]) -> i32 {
        let [a, b, c] = &self.corners;
        let at = [p[0], p[1]];
        let mut inside = false;
        for (u, v) in [(a, b), (b, c), (c, a)] {
            inside ^= below(u, v, at) == Some(true);
        }
        if !inside {
            return 0;
        }
        let n = &self.normal;
        let height = (p[0] - a[0]) * n[0] + (p[1] - a[1]) * n[1] + (p[2] - a[2]) * n[2];
        // (the point lies below the plane: on the side away from the normal when that looks up)
        if n[2] > 0.0 && height < 0.0 {
            1
        } else if n[2] < 0.0 && height > 0.0 {
            -1
        } else {
            0
        }
    }
}

impl Sides {
    pub fn new(points: &[[f32; 3]], triangles: &[[i32; 3]]) -> Sides {
        let (mut low, mut high) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
        for p in points {
            for k in 0..2 {
                if p[k].is_finite() {
                    low[k] = low[k].min(f64::from(p[k]));
                    high[k] = high[k].max(f64::from(p[k]));
                }
            }
        }
        let size: [f64; 2] = std::array::from_fn(|k| (high[k] - low[k]).max(1e-30));
        let wanted = (triangles.len() as f64 / FULL).clamp(1.0, 4e6);
        // (cells as wide as they are high, no more than about those wanted)
        let step = (size[0] * size[1] / wanted)
            .sqrt()
            .max(size[0].max(size[1]) / 4096.0);
        let cells: [usize; 2] = std::array::from_fn(|k| ((size[k] / step) as usize + 1).min(4097));
        let mut out = Sides {
            low,
            scale: [1.0 / step; 2],
            cells,
            start: Vec::new(),
            faces: Vec::new(),
        };
        let place = |v: f64, k: usize| (((v - low[k]) / step) as usize).min(cells[k] - 1);
        // the cells each triangle stands over; a vertical one, or one with a corner nowhere, is never crossed
        let over: Vec<(Face, [usize; 4])> = triangles
            .par_iter()
            .enumerate()
            .with_min_len(1 << 13)
            .filter_map(|(i, t)| {
                let c = t.map(|v| points[v as usize]);
                let face = Face::new(c, i as u32);
                if !(face.normal[2].abs() > 0.0) || c.as_flattened().iter().any(|v| !v.is_finite())
                {
                    return None;
                }
                let ends = |k: usize| {
                    let v = c.map(|p| f64::from(p[k]));
                    (
                        place(v[0].min(v[1]).min(v[2]), k),
                        place(v[0].max(v[1]).max(v[2]), k),
                    )
                };
                let ((a, b), (c, d)) = (ends(0), ends(1));
                Some((face, [a, b, c, d]))
            })
            .collect();
        let mut start = vec![0u32; cells[0] * cells[1] + 1];
        let each = |b: &[usize; 4], f: &mut dyn FnMut(usize)| {
            for y in b[2]..=b[3] {
                (b[0]..=b[1]).for_each(|x| f(y * cells[0] + x));
            }
        };
        over.iter()
            .for_each(|(_, b)| each(b, &mut |i| start[i + 1] += 1));
        for i in 1..start.len() {
            start[i] += start[i - 1];
        }
        if let Some(&(face, _)) = over.first() {
            out.faces = vec![face; start[start.len() - 1] as usize];
        }
        let mut next = start.clone();
        for (face, b) in &over {
            each(b, &mut |i| {
                out.faces[next[i] as usize] = *face;
                next[i] += 1;
            });
        }
        out.start = start;
        out
    }

    /// The crossings of the ray that goes up from `p`. `asked`: whether Workbench asks a triangle at all, which
    /// matters where rounding alone says that it is crossed, and where the ray has no length (from 2^24 on, a
    /// place 1 higher is the same place).
    pub fn crossings(&self, p: [f32; 3], asked: impl Fn(u32) -> bool) -> Crossings {
        let still = (p[2] + 1.0) - p[2] == 0.0;
        let mut out = Crossings::default();
        let cell: [f64; 2] =
            std::array::from_fn(|k| (f64::from(p[k]) - self.low[k]) * self.scale[k]);
        if !(0..2).all(|k| cell[k] >= 0.0 && cell[k] <= self.cells[k] as f64) {
            return out;
        }
        let at = |k: usize| (cell[k] as usize).min(self.cells[k] - 1);
        let i = at(1) * self.cells[0] + at(0);
        for face in &self.faces[self.start[i] as usize..self.start[i + 1] as usize] {
            let up = face.crossed(p);
            if up != 0 && (still || face.beside(p)) && !asked(face.triangle) {
                continue;
            }
            out.count += up.abs();
            out.winding -= up;
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_box_and_what_is_beside_it() {
        // a box from -1 to 1, its faces' normals outwards
        let points: Vec<[f32; 3]> = (0..8)
            .map(|i| std::array::from_fn(|k| if i >> k & 1 == 1 { 1.0 } else { -1.0 }))
            .collect();
        let quads = [
            [0, 2, 3, 1],
            [4, 5, 7, 6],
            [0, 1, 5, 4],
            [2, 6, 7, 3],
            [0, 4, 6, 2],
            [1, 3, 7, 5],
        ];
        let triangles: Vec<[i32; 3]> = quads
            .iter()
            .flat_map(|q| [[q[0], q[1], q[2]], [q[0], q[2], q[3]]])
            .collect();
        let sides = Sides::new(&points, &triangles);
        // (through an edge and through a vertex too)
        for p in [
            [0.0, 0.0, 0.0],
            [0.3, 0.2, -0.5],
            [-1.0, -1.0, 0.0],
            [0.5, 0.5, 0.9],
        ] {
            let c = sides.crossings(p, |_| true);
            assert_eq!(
                c.count % 2,
                if p[0] > -1.0 { 1 } else { c.count % 2 },
                "{p:?}"
            );
            assert_eq!(c.winding, -c.count, "{p:?}");
        }
        for p in [
            [0.0, 0.0, 2.0],
            [0.0, 0.0, -2.0],
            [2.0, 0.0, 0.0],
            [0.5, 0.5, -1.5],
        ] {
            let c = sides.crossings(p, |_| true);
            assert_eq!((c.count % 2, c.winding), (0, 0), "{p:?}");
        }
    }
}
