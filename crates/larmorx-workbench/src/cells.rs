// SPDX-License-Identifier: Apache-2.0
//! Where Workbench's own search order decides the nearest triangle: a surface with a vertex that is no
//! place (a coordinate that is no number, or infinite), and one so small and far that all its triangles
//! are equally near.
//!
//! Workbench divides space into eight, and again, until a cell holds fewer than 50 triangles, and begins a
//! search in the cell the point is in, or nearest to, with that cell's first triangle; another one must be
//! nearer to replace it. When that first one has a vertex that is no place, its distance is no number, no
//! other distance is less than that, and the answer stays without a number; everywhere else such triangles
//! are passed over. (Observed, 2026-12-24: which octants of a sphere lose their answers when one vertex is
//! spoilt, by the vertex, the axis and the number of triangles; whose corners points get from a sphere of
//! 1e-18 mm.)

/// A cell holds fewer triangles than this, or is divided.
const FULL: usize = 50;

/// Cells smaller than this share of the whole are not divided.
const DEEPEST: usize = 20;

struct Cell {
    low: [f32; 3],
    high: [f32; 3],
    /// Nothing: a cell that is not divided.
    parts: Vec<Cell>,
    /// The triangles in it that are asked about, where it is not divided.
    those: Vec<u32>,
    /// Its first triangle.
    first: Option<u32>,
}

/// The cells of a surface.
pub struct Cells {
    top: Cell,
    /// Triangles with a vertex that is no place.
    spoilt: Vec<bool>,
}

/// The least and greatest coordinate of a triangle along each axis; everything where one is no place.
fn reach(c: [[f32; 3]; 3]) -> ([f32; 3], [f32; 3]) {
    let along = |k: usize, f: fn(f32, f32) -> f32, all: f32| {
        let v = c.map(|p| p[k]);
        if v.iter().all(|v| v.is_finite()) {
            f(f(v[0], v[1]), v[2])
        } else {
            all
        }
    };
    (
        std::array::from_fn(|k| along(k, f32::min, f32::NEG_INFINITY)),
        std::array::from_fn(|k| along(k, f32::max, f32::INFINITY)),
    )
}

impl Cell {
    fn new(
        low: [f32; 3],
        high: [f32; 3],
        all: &[(u32, [f32; 3], [f32; 3])],
        those: &[u32],
        depth: usize,
    ) -> Cell {
        let mut cell = Cell {
            low,
            high,
            parts: Vec::new(),
            those: Vec::new(),
            first: all.first().map(|t| t.0),
        };
        let here = || {
            let some = all.iter().map(|t| t.0);
            some.filter(|t| those.binary_search(t).is_ok()).collect()
        };
        if all.len() < FULL || depth == DEEPEST {
            cell.those = here();
            return cell;
        }
        let middle: [f32; 3] = std::array::from_fn(|k| (low[k] + high[k]) / 2.0);
        let mut parts = Vec::with_capacity(8);
        for part in 0..8 {
            let upper = |k: usize| part >> k & 1 == 1;
            let from: [f32; 3] = std::array::from_fn(|k| if upper(k) { middle[k] } else { low[k] });
            let to: [f32; 3] = std::array::from_fn(|k| if upper(k) { high[k] } else { middle[k] });
            let some: Vec<_> = all
                .iter()
                .filter(|t| (0..3).all(|k| t.1[k] <= to[k] && t.2[k] >= from[k]))
                .copied()
                .collect();
            parts.push((from, to, some));
        }
        // (a place that cannot be divided would be divided without end: WB-19)
        if parts.iter().map(|p| p.2.len()).sum::<usize>() < 4 * all.len() {
            cell.parts = parts
                .into_iter()
                .map(|(from, to, some)| Cell::new(from, to, &some, those, depth + 1))
                .collect();
        } else {
            cell.those = here();
        }
        cell
    }

    /// Adds each of the triangles asked about with the box of its cell.
    fn boxes(&self, out: &mut Vec<(u32, [f32; 3], [f32; 3])>) {
        out.extend(self.those.iter().map(|&t| (t, self.low, self.high)));
        self.parts.iter().for_each(|c| c.boxes(out));
    }

    fn distance(&self, p: [f32; 3]) -> f32 {
        nearest(p, self.low, self.high)
    }

    /// The first triangle of the cell nearest to `p` that has one.
    fn first(&self, p: [f32; 3]) -> Option<u32> {
        if self.parts.is_empty() {
            return self.first;
        }
        let mut parts: Vec<&Cell> = self.parts.iter().collect();
        parts.sort_by(|a, b| a.distance(p).total_cmp(&b.distance(p)));
        parts.into_iter().find_map(|c| c.first(p))
    }
}

impl Cells {
    /// `None`: no search order can matter for any of the points `asked`.
    pub fn new(points: &[[f32; 3]], triangles: &[[i32; 3]], asked: &[[f32; 3]]) -> Option<Cells> {
        let of = |k: usize| points.iter().map(move |p| p[k]).filter(|v| v.is_finite());
        let low = std::array::from_fn(|k| of(k).fold(f32::INFINITY, f32::min));
        let high = std::array::from_fn(|k| of(k).fold(f32::NEG_INFINITY, f32::max));
        let sound = points.as_flattened().iter().all(|v| v.is_finite());
        if sound && !asked.iter().any(|&p| one_place(p, low, high)) {
            return None;
        }
        Some(Cells::made(points, triangles, &[]))
    }

    /// The boxes of the cells that each of `those` triangles (in the order of their numbers) is in.
    pub fn boxes(
        points: &[[f32; 3]],
        triangles: &[[i32; 3]],
        those: &[u32],
    ) -> Vec<(u32, [f32; 3], [f32; 3])> {
        let mut out = Vec::new();
        Cells::made(points, triangles, those).top.boxes(&mut out);
        out.sort_by_key(|b| b.0);
        out
    }

    fn made(points: &[[f32; 3]], triangles: &[[i32; 3]], those: &[u32]) -> Cells {
        let of = |k: usize| points.iter().map(move |p| p[k]).filter(|v| v.is_finite());
        let low = std::array::from_fn(|k| of(k).fold(f32::INFINITY, f32::min));
        let high = std::array::from_fn(|k| of(k).fold(f32::NEG_INFINITY, f32::max));
        let corners = |t: &[i32; 3]| t.map(|v| points[v as usize]);
        let all: Vec<(u32, [f32; 3], [f32; 3])> = (0..)
            .zip(triangles)
            .map(|(i, t)| {
                let (low, high) = reach(corners(t));
                (i, low, high)
            })
            .collect();
        Cells {
            top: Cell::new(low, high, &all, those, 0),
            spoilt: triangles
                .iter()
                .map(|t| corners(t).as_flattened().iter().any(|v| !v.is_finite()))
                .collect(),
        }
    }

    /// The triangle that Workbench's search for the one nearest to `p` ends at because it is the first it
    /// meets, and whether that one has no place.
    pub fn first(&self, p: [f32; 3]) -> Option<(u32, bool)> {
        let t = self.top.first(p)?;
        let spoilt = self.spoilt[t as usize];
        (spoilt || one_place(p, self.top.low, self.top.high)).then_some((t, spoilt))
    }
}

/// The squared distance of `p` to the nearest place of a box.
pub fn nearest(p: [f32; 3], low: [f32; 3], high: [f32; 3]) -> f32 {
    (0..3)
        .map(|k| (low[k] - p[k]).max(p[k] - high[k]).max(0.0).powi(2))
        .sum()
}

/// Whether everything in a box is equally far from `p`, as far as single precision tells.
fn one_place(p: [f32; 3], low: [f32; 3], high: [f32; 3]) -> bool {
    let farthest: f32 = (0..3)
        .map(|k| (low[k] - p[k]).abs().max((p[k] - high[k]).abs()).powi(2))
        .sum();
    farthest == nearest(p, low, high)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_is_not_divided_without_end() {
        let points = vec![[1.0; 3]; 60];
        let triangles: Vec<[i32; 3]> = (0..58).map(|i| [i, i + 1, i + 2]).collect();
        let cells = Cells::new(&points, &triangles, &[[1e9; 3]]).unwrap();
        assert_eq!(cells.first([1e9; 3]), Some((0, false)));
        assert!(Cells::new(&points, &triangles, &[[2.0; 3]]).is_some());
    }

    #[test]
    fn a_spoilt_first_triangle_ends_the_search() {
        let mut points = vec![
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            [5.0, 5.0, 5.0],
        ];
        points[3][0] = f32::NAN;
        let first = |t: &[[i32; 3]]| Cells::new(&points, t, &[]).unwrap().first([0.2; 3]);
        assert_eq!(first(&[[0, 1, 3], [0, 1, 2]]), Some((0, true)));
        assert_eq!(first(&[[0, 1, 2], [0, 1, 3]]), None);
        points[3][0] = 5.0;
        assert!(Cells::new(&points, &[[0, 1, 2]], &[[0.2; 3]]).is_none());
    }
}
