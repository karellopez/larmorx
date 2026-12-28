// SPDX-License-Identifier: Apache-2.0
//! Which face of a surface a point belongs to (`specs/freesurfer-surfio.md` §136, §148.4): the one with the nearest centroid among those the
//! point projects into, as FreeSurfer's table of voxels finds it.
//!
//! FreeSurfer looks at the voxels around a point shell by shell and stops as soon as the nearest so far is nearer than the next shell. The
//! same here, over one flat list of the faces by their voxels; a face's plane and the inverse of its corners' coordinates in it are worked out
//! once for all points.

use crate::crossing::{Voxel, corners, voxels_as_wide};
use crate::mesh::Mesh;
use crate::shape::Four;
use crate::threads::{each, pieces};

/// `|v| < 1e-15`.
fn none(v: f64) -> bool {
    v.abs() < 1e-15
}

pub(crate) type Point = [f64; 3];

pub(crate) fn dot(a: Point, b: Point) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// A face's plane: a corner, two axes in it, and its corners' places along them.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Plane {
    from: Point,
    axes: [Point; 2],
    x: Point,
    y: Point,
    /// None where the corners lie on a line.
    det: Option<f64>,
}

impl Plane {
    fn of([a, b, c]: [Point; 3]) -> Option<Plane> {
        let less = |p: Point, q: Point| [p[0] - q[0], p[1] - q[1], p[2] - q[2]];
        let unit = |v: Point| {
            let long = dot(v, v).sqrt();
            (!none(long)).then(|| v.map(|c| c / long))
        };
        let e1 = unit(less(b, a))?;
        let e2 = unit(less(c, a))?;
        let d = dot(e1, e2);
        let e2 = unit(less(e2, e1.map(|c| c * d)))?;
        let x = [
            e1[2] * a[2] + (e1[1] * a[1] + e1[0] * a[0]),
            (e1[0] * b[0] + e1[1] * b[1]) + e1[2] * b[2],
            (e1[1] * c[1] + e1[0] * c[0]) + e1[2] * c[2],
        ];
        let y = [
            (e2[1] * a[1] + e2[0] * a[0]) + e2[2] * a[2],
            b[2] * e2[2] + (e2[0] * b[0] + b[1] * e2[1]),
            (c[0] * e2[0] + c[1] * e2[1]) + c[2] * e2[2],
        ];
        let det = (x[0] - x[2]) * (y[1] - y[2]) - (y[0] - y[2]) * (x[1] - x[2]);
        Some(Plane {
            from: a,
            axes: [e1, e2],
            x,
            y,
            det: (!none(det)).then_some(det),
        })
    }

    /// How each corner's weight grows along the axes, and the plane's axes (none where the corners lie on a line).
    pub(crate) fn slopes(&self) -> Option<[Point; 3]> {
        let det = self.det?;
        let [e1, e2] = self.axes;
        let ([x1, x2, x3], [y1, y2, y3]) = (self.x, self.y);
        let along =
            |a: f64, b: f64| -> Point { std::array::from_fn(|k| (a * e1[k] + b * e2[k]) / det) };
        let (a, b) = (along(y2 - y3, x3 - x2), along(y3 - y1, x1 - x3));
        Some([a, b, std::array::from_fn(|k| -a[k] - b[k])])
    }

    /// The plane's normal, of length 1 but for the last digits.
    #[inline(always)]
    pub(crate) fn normal(&self) -> Point {
        let [a, b] = self.axes;
        [
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ]
    }

    /// How far a point lies from the plane.
    #[inline(always)]
    pub(crate) fn height(&self, p: Point) -> f64 {
        let from = self.from;
        dot(
            self.normal(),
            [p[0] - from[0], p[1] - from[1], p[2] - from[2]],
        )
    }

    /// The weights of the corners at a point's place in the plane.
    #[inline(always)]
    pub(crate) fn weights(&self, p: Point) -> Option<Point> {
        let det = self.det?;
        let [e1, e2] = self.axes;
        let q = [
            p[0] - self.from[0],
            p[1] - self.from[1],
            p[2] - self.from[2],
        ];
        let d1 = dot(e1, q);
        let d2 = (q[1] * e2[1] + q[0] * e2[0]) + q[2] * e2[2];
        let at: Point = std::array::from_fn(|k| (e2[k] * d2 + e1[k] * d1) + self.from[k]);
        let (x, y) = (dot(at, e1), dot(at, e2));
        let ([x1, x2, x3], [y1, y2, y3]) = (self.x, self.y);
        let l1 = ((x3 - x2) * (y - y3) + (y2 - y3) * (x - x3)) / det;
        let l2 = ((y3 - y1) * (x - x3) + (x1 - x3) * (y - y3)) / det;
        Some([l1, l2, (1.0 - l1) - l2])
    }
}

/// Whether corner weights are those of a point beside the face.
#[inline(always)]
pub(crate) fn is_beside(l: &Point) -> bool {
    if l.iter().all(|&l| l > 0.0 && l < 1.0) {
        return false;
    }
    l.iter().any(|&l| {
        let d = (if l < 1.0 - l { l } else { 1.0 - l }) as f32;
        d < 0.0 && d.abs() >= f32::EPSILON
    })
}

/// The faces of a surface by the voxels they pass.
pub struct FaceTable {
    wide: f64,
    low: Voxel,
    size: [i32; 3],
    start: Vec<u32>,
    items: Vec<u32>,
    pub(crate) planes: Vec<Option<Plane>>,
    pub(crate) centroids: Vec<[f32; 3]>,
}

/// A point's place: a face, and its corners' weights.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub face: u32,
    pub weights: Point,
}

impl FaceTable {
    /// The faces `there` of a mesh at the positions `at`, in voxels `wide` mm wide.
    pub fn new(
        mesh: &Mesh,
        at: &[Four],
        wide: f32,
        there: impl Fn(usize) -> bool,
        threads: usize,
    ) -> FaceTable {
        let faces = mesh.faces();
        let wide = f64::from(wide);
        let mut planes = vec![None; faces.len()];
        let mut lists: Vec<Vec<(Voxel, u32)>> = vec![Vec::new(); faces.len().div_ceil(4096)];
        let jobs: Vec<_> = pieces(&mut planes, 4096)
            .into_iter()
            .zip(&mut lists)
            .collect();
        each(threads, jobs, |((first, planes), list)| {
            let mut own = Vec::new();
            for (i, plane) in planes.iter_mut().enumerate() {
                let t = corners(at, &faces[first + i]);
                *plane = Plane::of(t);
                voxels_as_wide(&t, wide, &mut own);
                list.extend(own.iter().map(|v| (*v, (first + i) as u32)));
            }
        });
        let third = |f: &[u32; 3], k: usize| {
            let [a, b, c] = f.map(|v| at[v as usize][k]);
            ((a + b) + c) / 3.0
        };
        let centroids = faces
            .iter()
            .map(|f| std::array::from_fn(|k| third(f, k)))
            .collect();
        let listed = || lists.iter().flatten().filter(|(_, f)| there(*f as usize));
        let (mut low, mut high) = ([i32::MAX; 3], [i32::MIN; 3]);
        for (v, _) in listed() {
            for k in 0..3 {
                low[k] = low[k].min(v[k]);
                high[k] = high[k].max(v[k]);
            }
        }
        let size: Voxel = std::array::from_fn(|k| {
            if low[k] > high[k] {
                0
            } else {
                high[k] - low[k] + 1
            }
        });
        let cells = size.iter().map(|&n| n as usize).product::<usize>();
        let cell = |v: &Voxel| {
            let of = |k: usize| (v[k] - low[k]) as usize;
            (of(0) * size[1] as usize + of(1)) * size[2] as usize + of(2)
        };
        let mut start = vec![0u32; cells + 2];
        for (v, _) in listed() {
            start[cell(v) + 2] += 1;
        }
        for i in 1..start.len() {
            start[i] += start[i - 1];
        }
        let mut items = vec![0u32; start[cells + 1] as usize];
        for (v, f) in listed() {
            let to = &mut start[cell(v) + 1];
            items[*to as usize] = *f;
            *to += 1;
        }
        FaceTable {
            wide,
            low,
            size,
            start,
            items,
            planes,
            centroids,
        }
    }

    /// Whether a face is listed in the voxel its centroid lies in: then [`FaceTable::find`] never misses it where it is the nearest. (The
    /// table is filled from points of the faces half a voxel apart: a voxel a face only just passes may miss it.)
    pub(crate) fn lists_centroid(&self, f: u32) -> bool {
        let place = self.centroids[f as usize].map(|c| f64::from(c) / self.wide + 1000.0);
        self.listed(place.map(|c| c as i32)).contains(&f)
    }

    /// The faces of each voxel by these numbers of theirs: of two centroids equally near [`FaceTable::find`] takes the one listed first.
    pub fn listed_by(mut self, number: &[u32]) -> FaceTable {
        for ends in self.start.windows(2) {
            self.items[ends[0] as usize..ends[1] as usize]
                .sort_unstable_by_key(|&f| number[f as usize]);
        }
        self
    }

    /// The voxels' width, mm.
    pub(crate) fn wide(&self) -> f64 {
        self.wide
    }

    /// The faces listed in the voxel of a point.
    pub fn around(&self, p: [f32; 3]) -> &[u32] {
        self.listed(p.map(|c| (c / self.wide as f32 + 1000.0) as i32))
    }

    #[inline(always)]
    fn listed(&self, v: Voxel) -> &[u32] {
        let mut at = 0usize;
        for ((c, low), size) in v.iter().zip(self.low).zip(self.size) {
            let i = c - low;
            if i < 0 || i >= size {
                return &[];
            }
            at = at * size as usize + i as usize;
        }
        &self.items[self.start[at] as usize..self.start[at + 1] as usize]
    }

    /// The face with the nearest centroid among those `p` projects into (`inside`) or of all, within `longest` mm and `shells` voxels
    /// (none: as many as it takes), and its corners' weights.
    pub fn find(
        &self,
        p: [f32; 3],
        longest: f64,
        shells: Option<i32>,
        inside: bool,
    ) -> Option<Place> {
        let p = p.map(f64::from);
        let wide = self.wide;
        let (limit, shells) = match shells {
            None if 2.0 * longest <= wide => (longest, 0),
            None => (longest, (longest / wide).ceil() as i32),
            Some(n) if n >= 1 => (longest.min(f64::from(n) * wide), n),
            Some(n) => (longest.min(wide / 2.0), n),
        };
        let place = p.map(|c| c / wide + 1000.0);
        let own = place.map(|c| c as i32);
        let offset: Voxel = std::array::from_fn(|k| {
            if place[k] - f64::from(own[k]) <= 0.5 {
                -1
            } else {
                0
            }
        });
        let mut best: (f64, Option<Place>) = (1e6, None);
        let look = |v: Voxel, best: &mut (f64, Option<Place>)| {
            for &f in self.listed(v) {
                let c = self.centroids[f as usize];
                let d = [
                    f64::from(c[0]) - p[0],
                    f64::from(c[1]) - p[1],
                    f64::from(c[2]) - p[2],
                ];
                let d = d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
                if d >= best.0 {
                    continue;
                }
                let weights = self.planes[f as usize].as_ref().and_then(|t| t.weights(p));
                match weights {
                    Some(weights) if !is_beside(&weights) => {
                        *best = (d, Some(Place { face: f, weights }));
                    }
                    _ if !inside => {
                        *best = (
                            d,
                            Some(Place {
                                face: f,
                                weights: [1.0 / 3.0; 3],
                            }),
                        )
                    }
                    _ => {}
                }
            }
        };
        let end = |(square, place): (f64, Option<Place>)| place.filter(|_| square.sqrt() <= limit);
        let first = |i: Voxel| i.iter().zip(offset).all(|(&i, o)| i == o || i == o + 1);
        let at = |i: Voxel| [own[0] + i[0], own[1] + i[1], own[2] + i[2]];
        for i in 0..8 {
            look(
                at([
                    offset[0] + (i >> 2 & 1),
                    offset[1] + (i >> 1 & 1),
                    offset[2] + (i & 1),
                ]),
                &mut best,
            );
        }
        if shells <= 0 || limit <= wide / 2.0 || best.0.sqrt() <= wide / 2.0 {
            return end(best);
        }
        for x in -1..=1 {
            for y in -1..=1 {
                for z in -1..=1 {
                    if !first([x, y, z]) {
                        look(at([x, y, z]), &mut best);
                    }
                }
            }
        }
        // (no shell beyond the farthest voxel there is)
        let farthest = (0..3)
            .map(|k| (own[k] - self.low[k]).max(self.low[k] + self.size[k] - own[k]))
            .max()
            .unwrap_or(0);
        for r in 2..=shells.min(farthest) {
            let before = f64::from(r - 1) * wide;
            if best.0.sqrt() <= before || limit <= before {
                break;
            }
            for x in -r..=r {
                for y in -r..=r {
                    let wall = x.abs() == r || y.abs() == r;
                    let step = if wall { 1 } else { 2 * r };
                    let mut z = -r;
                    while z <= r {
                        look(at([x, y, z]), &mut best);
                        z += step;
                    }
                }
            }
        }
        end(best)
    }

    /// A point's corner weights in face `f`: a third each beside it.
    pub fn weights(&self, f: u32, at: [f32; 3]) -> Point {
        let plane = self.planes[f as usize].as_ref();
        let weights = plane.and_then(|t| t.weights(at.map(f64::from)));
        weights.filter(|l| !is_beside(l)).unwrap_or([1.0 / 3.0; 3])
    }
}
