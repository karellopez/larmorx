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
    items: Vec<u32>,
    /// The faces so near the point that they show in every direction.
    close: Vec<u32>,
}

/// A crossing: how far along the segment (0 its start, 1 its end), and whether the segment leaves the surface's inside there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Crossing {
    pub at: f64,
    pub leaves: bool,
}

/// Where the segment from `p` along `way` goes through a face: strictly inside it, after its start.
#[inline(always)]
pub(crate) fn crossing(t: &Triangle, p: [f64; 3], way: [f64; 3]) -> Option<Crossing> {
    let [a, b, c] = t.map(|v| sub(v, p));
    let u = dot(way, cross(c, b));
    let v = dot(way, cross(a, c));
    let w = dot(way, cross(b, a));
    if !((u > 0.0 && v > 0.0 && w > 0.0) || (u < 0.0 && v < 0.0 && w < 0.0)) {
        return None;
    }
    let normal = cross(sub(b, a), sub(c, a));
    let along = dot(normal, way);
    let at = dot(normal, a) / along;
    // (a volume's voxel axes turn the other way than its RAS axes: outwards is against the corners' order)
    (at > 0.0 && at <= 1.0).then_some(Crossing {
        at,
        leaves: along < 0.0,
    })
}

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
        let v = [t[0][q] / far[0], t[1][q] / far[1], t[2][q] / far[2]];
        [v[0].min(v[1]).min(v[2]), v[0].max(v[1]).max(v[2])]
    })))
}

impl<'a> View<'a> {
    pub fn new(s: &'a Placed<'a>, centre: [f64; 3]) -> View<'a> {
        let cells = ((s.faces.len() as f64 / 60.0).sqrt() as usize).clamp(4, 256);
        let half = cells as f64 / 2.0;
        let cell = |v: f64| ((v + 1.0) * half).clamp(0.0, cells as f64 - 1.0) as usize;
        let mut shown: Vec<(u32, u32)> = Vec::with_capacity(s.faces.len() * 3);
        let mut close = Vec::new();
        'faces: for f in 0..s.faces.len() {
            let t = s.corners(f).map(|v| sub(v, centre));
            if !t.iter().flatten().all(|v| v.is_finite()) {
                continue;
            }
            let ways = t.map(|v| window(v).0);
            let one = ways[0] == ways[1] && ways[1] == ways[2];
            let begun = shown.len();
            for w in if one { ways[0]..ways[0] + 1 } else { 0..6 } {
                match shows(&t, w / 2, if w % 2 == 0 { 1.0 } else { -1.0 }) {
                    Err(()) => {
                        shown.truncate(begun);
                        close.push(f as u32);
                        continue 'faces;
                    }
                    Ok(None) => {}
                    Ok(Some([[a, b], [c, d]])) => {
                        let room = ROOM / half;
                        if a - room > 1.0 || b + room < -1.0 || c - room > 1.0 || d + room < -1.0 {
                            continue;
                        }
                        for i in cell(a - room)..=cell(b + room) {
                            for j in cell(c - room)..=cell(d + room) {
                                shown.push((((w * cells + i) * cells + j) as u32, f as u32));
                            }
                        }
                    }
                }
            }
        }
        // each cell's faces side by side
        let mut start = vec![0u32; 6 * cells * cells + 1];
        for &(c, _) in &shown {
            start[c as usize + 1] += 1;
        }
        for c in 1..start.len() {
            start[c] += start[c - 1];
        }
        let mut at = start.clone();
        let mut items = vec![0; shown.len()];
        for &(c, f) in &shown {
            let k = &mut at[c as usize];
            items[*k as usize] = f;
            *k += 1;
        }
        View {
            s,
            centre,
            cells,
            start,
            items,
            close,
        }
    }

    /// The faces that show in the direction `d`.
    fn faces(&self, d: [f64; 3]) -> &[u32] {
        let (w, u, v) = window(d);
        let half = self.cells as f64 / 2.0;
        let cell = |v: f64| ((v + 1.0) * half).clamp(0.0, self.cells as f64 - 1.0) as usize;
        let c = (w * self.cells + cell(u)) * self.cells + cell(v);
        &self.items[self.start[c] as usize..self.start[c + 1] as usize]
    }

    /// The first crossing of the segment from `p` through the point and as far again beyond it.
    pub fn first(&self, p: [f64; 3]) -> Option<Crossing> {
        let d = sub(p, self.centre);
        let here = self.faces(d).iter().chain(&self.close).copied();
        let found = first(self.s, here, p, self.centre);
        if found.is_some_and(|c| c.at <= 0.5) {
            return found;
        }
        let beyond = first(
            self.s,
            self.faces(d.map(|v| -v)).iter().copied(),
            p,
            self.centre,
        );
        match (found, beyond) {
            (Some(a), Some(b)) => Some(if b.at < a.at { b } else { a }),
            (a, b) => a.or(b),
        }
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
            for z in 0..40 {
                for y in 0..40 {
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
