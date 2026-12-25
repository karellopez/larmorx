// SPDX-License-Identifier: Apache-2.0
//! A surface seen from one point: which faces a line through the point can meet.
//!
//! Every voxel of `mris_volmask` that is tested looks along a line through the same point, the centre of the surface's first face. So the
//! faces are sorted once by the direction they are seen in: six square windows around the point, each cut into cells, each cell with the
//! faces that show in it. A voxel's line crosses two cells, its own and the opposite one, some tens of faces in place of a tree's boxes
//! along the whole line.

use super::near::{Placed, Triangle, cross, dot, sub};

/// Room around a face in its window, in cells: more than the rounding of a direction.
const ROOM: f64 = 1e-4;

pub(crate) struct View<'a> {
    s: &'a Placed<'a>,
    pub centre: [f64; 3],
    /// Cells along a window's side.
    cells: usize,
    /// Each cell's place in `items`.
    start: Vec<u32>,
    /// The faces that show in each cell, the nearest to the point first: how far their farthest corner is, and which.
    items: Vec<(f32, u32)>,
    /// The faces so near the point that they show in every direction, and how far the farthest of them reaches.
    close: Vec<u32>,
    reach: f64,
    /// The longest side of a face: no face comes nearer to the point than its farthest corner less this.
    longest: f64,
}

/// A crossing: how far along the segment (0 its start, 1 its end), and whether the segment leaves the surface's inside there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Crossing {
    pub at: f64,
    pub leaves: bool,
}

/// Where the segment from `p` along `way` goes through a face: strictly inside it, after its start.
///
/// The published way (D. Badouel, "An Efficient Ray-Polygon Intersection", Graphics Gems, 1990): the plane by its unit normal, then the
/// place in the face along the two axes that the plane leans to least. It alone gives FreeSurfer's answers where a segment runs along a face
/// (observed: 263 of 263 voxels on which other ways disagree; the best of them has 252).
#[inline(always)]
pub(crate) fn crossing(t: &Triangle, p: [f64; 3], way: [f64; 3]) -> Option<Crossing> {
    let &[a, b, c] = t;
    let (u, v) = (sub(b, a), sub(c, a));
    let normal = cross(u, v);
    let long = dot(normal, normal).sqrt();
    let normal = normal.map(|v| v / long);
    let along = dot(normal, way);
    // (a face without a normal is met by nothing)
    if along.abs() < PARALLEL || along.is_nan() {
        return None;
    }
    let at = -dot(normal, sub(p, a)) / along;
    if !(at > 0.0 && at <= 1.0) {
        return None;
    }
    let m = normal.map(f64::abs);
    let k = if m[0] >= m[1] && m[0] >= m[2] {
        0
    } else if m[1] >= m[2] {
        1
    } else {
        2
    };
    let (i, j) = ((k + 1) % 3, (k + 2) % 3);
    let q = [i, j].map(|k| p[k] + at * way[k] - a[k]);
    let area = u[i] * v[j] - v[i] * u[j];
    let s = (q[0] * v[j] - v[i] * q[1]) / area;
    let t = (u[i] * q[1] - q[0] * u[j]) / area;
    // (a volume's voxel axes turn the other way than its RAS axes: outwards is against the corners' order)
    (s > 0.0 && t > 0.0 && s + t < 1.0).then_some(Crossing {
        at,
        leaves: along < 0.0,
    })
}

/// A plane's unit normal times a segment that counts as parallel to it.
pub(crate) const PARALLEL: f64 = 1e-6;

/// The first crossing of the segment from `p` that goes through `centre` and as far again beyond it, over the faces named.
pub(crate) fn first(
    s: &Placed,
    faces: impl Iterator<Item = u32>,
    p: [f64; 3],
    centre: [f64; 3],
) -> Option<Crossing> {
    let way = sub(centre, p).map(|v| 2.0 * v);
    let mut best: Option<Crossing> = None;
    for f in faces {
        if let Some(c) = crossing(&s.corners(f as usize), p, way)
            && best.is_none_or(|b| c.at < b.at)
        {
            best = Some(c);
        }
    }
    best
}

/// A direction's window (0 to 5) and its place there (-1 to 1 for what shows in it).
#[inline(always)]
fn window(d: [f64; 3]) -> (usize, f64, f64) {
    let m = d.map(f64::abs);
    let k = if m[0] >= m[1] && m[0] >= m[2] {
        0
    } else if m[1] >= m[2] {
        1
    } else {
        2
    };
    let (i, j) = ((k + 1) % 3, (k + 2) % 3);
    (2 * k + usize::from(d[k] < 0.0), d[i] / m[k], d[j] / m[k])
}

/// What a face shows in the window `(k, sign)`: the low and high places, or nothing; `Err` when it reaches beside or behind the point.
#[inline(always)]
fn shows(t: &Triangle, k: usize, sign: f64) -> Result<Option<[[f64; 2]; 2]>, ()> {
    let (i, j) = ((k + 1) % 3, (k + 2) % 3);
    let far = t.map(|v| sign * v[k]);
    // beside the window's pyramid altogether
    for q in [i, j] {
        if (0..3).all(|c| far[c] < t[c][q]) || (0..3).all(|c| far[c] < -t[c][q]) {
            return Ok(None);
        }
    }
    let size = t.iter().flatten().fold(0.0f64, |m, v| m.max(v.abs()));
    if far.iter().any(|&w| w <= 1e-6 * size) {
        return Err(());
    }
    Ok(Some([i, j].map(|q| {
        between([t[0][q] / far[0], t[1][q] / far[1], t[2][q] / far[2]])
    })))
}

/// The least and the greatest of three.
#[inline(always)]
fn between(v: [f64; 3]) -> [f64; 2] {
    let less = |a: f64, b: f64| if a < b { a } else { b };
    let more = |a: f64, b: f64| if a > b { a } else { b };
    [less(less(v[0], v[1]), v[2]), more(more(v[0], v[1]), v[2])]
}

/// A vertex seen from the point.
#[derive(Clone, Copy)]
struct Seen {
    /// How far it is, not less.
    far: f32,
    window: u32,
    place: [f64; 2],
}

/// A face in the cells of a window: how far its farthest corner is, the first cell, and how many cells more along both sides.
#[derive(Clone, Copy, Default)]
struct Shown {
    far: f32,
    face: u32,
    cell: u32,
    more: [u16; 2],
}

impl<'a> View<'a> {
    pub fn new(s: &'a Placed<'a>, centre: [f64; 3]) -> View<'a> {
        // (a cell somewhat larger than a face looks from the other end of the surface)
        let cells = ((s.faces.len() as f64 / 20.0).sqrt() as usize).clamp(4, 512);
        let half = cells as f64 / 2.0;
        let last = cells as f64 - 1.0;
        let cell = |v: f64| {
            let c = (v + 1.0) * half;
            let c = if c > 0.0 { c } else { 0.0 };
            (if c < last { c } else { last }) as usize
        };
        let see = |v: &[f32; 3]| {
            let d = sub(v.map(f64::from), centre);
            let (w, a, b) = window(d);
            Seen {
                far: (dot(d, d).sqrt() * (1.0 + 1e-6)) as f32,
                window: w as u32,
                place: [a, b],
            }
        };
        let seen: Vec<Seen> = s.at.iter().map(see).collect();
        let mut close = Vec::new();
        let mut reach = 0.0f64;
        let mut longest = 0.0f64;
        let room = ROOM / half;
        let mut shown: Vec<Shown> = Vec::with_capacity(s.faces.len() + s.faces.len() / 8);
        for (f, corners) in s.faces.iter().enumerate() {
            let corner = corners.map(|v| &seen[v as usize]);
            let far = corner[0].far.max(corner[1].far).max(corner[2].far);
            // (nothing goes through a face with a corner that is no place)
            if !corner.iter().all(|c| c.far.is_finite()) {
                continue;
            }
            let t = s.corners(f);
            let sides = [sub(t[1], t[0]), sub(t[2], t[1]), sub(t[0], t[2])].map(|e| dot(e, e));
            longest = longest.max(sides[0]).max(sides[1]).max(sides[2]);
            let mut put = |window: usize, [[a, b], [c, d]]: [[f64; 2]; 2]| {
                if a - room > 1.0 || b + room < -1.0 || c - room > 1.0 || d + room < -1.0 {
                    return;
                }
                let (i, j) = (cell(a - room), cell(c - room));
                shown.push(Shown {
                    far,
                    face: f as u32,
                    cell: ((window * cells + i) * cells + j) as u32,
                    more: [cell(b + room) - i, cell(d + room) - j].map(|n| n as u16),
                });
            };
            if corner[0].window == corner[1].window && corner[1].window == corner[2].window {
                let along = |q: usize| between([0, 1, 2].map(|c| corner[c].place[q]));
                put(corner[0].window as usize, [along(0), along(1)]);
                continue;
            }
            let t = t.map(|v| sub(v, centre));
            let ways = [0, 1, 2, 3, 4, 5]
                .map(|w: usize| shows(&t, w / 2, if w.is_multiple_of(2) { 1.0 } else { -1.0 }));
            if ways.iter().any(Result::is_err) {
                close.push(f as u32);
                reach = reach.max(f64::from(far));
                continue;
            }
            for (w, way) in ways.into_iter().enumerate() {
                if let Ok(Some(places)) = way {
                    put(w, places);
                }
            }
        }
        // nearest first, in every cell too
        by_distance(&mut shown);
        let mut start = vec![0u32; 6 * cells * cells + 1];
        for s in &shown {
            for i in 0..=usize::from(s.more[0]) {
                let row = s.cell as usize + i * cells;
                for n in &mut start[row + 1..=row + 1 + usize::from(s.more[1])] {
                    *n += 1;
                }
            }
        }
        for c in 1..start.len() {
            start[c] += start[c - 1];
        }
        let mut at = start.clone();
        let mut items = vec![(0.0, 0); start[start.len() - 1] as usize];
        for s in &shown {
            for i in 0..=usize::from(s.more[0]) {
                let row = s.cell as usize + i * cells;
                for k in &mut at[row..=row + usize::from(s.more[1])] {
                    items[*k as usize] = (s.far, s.face);
                    *k += 1;
                }
            }
        }
        View {
            s,
            centre,
            cells,
            start,
            items,
            close,
            reach,
            longest: longest.sqrt() * (1.0 + 1e-6),
        }
    }

    /// The faces that show in the direction `d`.
    fn faces(&self, d: [f64; 3]) -> &[(f32, u32)] {
        let (w, u, v) = window(d);
        let half = self.cells as f64 / 2.0;
        let cell = |v: f64| ((v + 1.0) * half).clamp(0.0, self.cells as f64 - 1.0) as usize;
        let c = (w * self.cells + cell(u)) * self.cells + cell(v);
        &self.items[self.start[c] as usize..self.start[c + 1] as usize]
    }

    /// The first crossing of the segment from `p` through the point and as far again beyond it.
    pub fn first(&self, p: [f64; 3]) -> Option<Crossing> {
        let d = sub(p, self.centre);
        let far = dot(d, d).sqrt();
        let way = sub(self.centre, p).map(|v| 2.0 * v);
        let here = self.faces(d);
        // from the faces around the voxel towards the point, until no other can come before the crossing found
        let from = here.partition_point(|&(f, _)| f64::from(f) <= far + self.longest);
        let mut best: Option<Crossing> = None;
        let mut nearest = 0.0;
        for &(corner, f) in here[..from].iter().rev() {
            if f64::from(corner) < nearest {
                break;
            }
            if let Some(c) = crossing(&self.s.corners(f as usize), p, way)
                && best.is_none_or(|b| c.at < b.at)
            {
                nearest = far * (1.0 - 2.0 * c.at) - 1e-6 * far;
                best = Some(c);
            }
        }
        if nearest <= self.reach || best.is_none() {
            let more = first(self.s, self.close.iter().copied(), p, self.centre);
            best = earlier(best, more);
        }
        if best.is_some_and(|c| c.at <= 0.5) {
            return best;
        }
        let beyond = self.faces(d.map(|v| -v)).iter().map(|&(_, f)| f);
        earlier(best, first(self.s, beyond, p, self.centre))
    }
}

fn earlier(a: Option<Crossing>, b: Option<Crossing>) -> Option<Crossing> {
    match (a, b) {
        (Some(a), Some(b)) => Some(if b.at < a.at { b } else { a }),
        (a, b) => a.or(b),
    }
}

/// Sorts by distance (all of them 0 or more): the bits of such numbers are in their order.
fn by_distance(list: &mut Vec<Shown>) {
    let mut other = vec![Shown::default(); list.len()];
    for shift in [0, 11, 22] {
        let key = |v: &Shown| (v.far.to_bits() >> shift) as usize & 2047;
        let mut at = [0u32; 2048];
        for v in &*list {
            at[key(v)] += 1;
        }
        let mut sum = 0;
        for a in &mut at {
            sum += std::mem::replace(a, sum);
        }
        for &v in &*list {
            let k = &mut at[key(&v)];
            other[*k as usize] = v;
            *k += 1;
        }
        std::mem::swap(list, &mut other);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A lumpy ball of whole numbers around (20, 20, 20), and lines from everywhere: the same crossings as with every face.
    #[test]
    fn every_face_that_a_line_meets() {
        let mut at = Vec::new();
        let mut faces = Vec::new();
        let n = 24u32;
        for i in 0..n {
            for j in 0..n {
                let turn = std::f64::consts::TAU / f64::from(n);
                let (u, v) = (f64::from(i) * turn, f64::from(j) * turn);
                let r = 4.0 + 1.5 * (3.0 * u).sin() * (2.0 * v).cos();
                let ring = 9.0 + r * v.cos();
                at.push(
                    [
                        20.0 + ring * u.cos(),
                        20.0 + ring * u.sin(),
                        20.0 + r * v.sin(),
                    ]
                    .map(|v| v as f32),
                );
                let id = |i: u32, j: u32| i % n * n + j % n;
                faces.push([id(i, j), id(i + 1, j), id(i + 1, j + 1)]);
                faces.push([id(i, j), id(i + 1, j + 1), id(i, j + 1)]);
            }
        }
        let s = Placed {
            at,
            faces: &faces,
            turned: false,
        };
        for f in [0, 77, 500] {
            let [a, b, c] = s.corners(f);
            let centre = [0, 1, 2].map(|k| (a[k] + b[k] + c[k]) / 3.0);
            let view = View::new(&s, centre);
            for z in (0..40).step_by(3) {
                for y in (0..40).step_by(3) {
                    for x in [1, 9, 14, 20, 27, 38] {
                        let p = [f64::from(x), f64::from(y), f64::from(z)];
                        let all = first(&s, 0..faces.len() as u32, p, centre);
                        assert_eq!(view.first(p), all, "{p:?}");
                    }
                }
            }
        }
    }
}
