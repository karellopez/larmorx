// SPDX-License-Identifier: Apache-2.0
//! The edges' forces (`specs/freesurfer-mris-place-surface.md` §10): springs with a resting length, and hinges that open the angle
//! between two faces.
//!
//! FreeSurfer adds these up in the x87's extended precision, and so does this; every number that is stored on the way is a double.

use larmorx_core::defects::FS_1867;
use larmorx_core::x87::F80;
use larmorx_fs_core::Process;
use larmorx_fs_surf::shape::{Four, Shape};

use super::text;

type Three = [f64; 3];

/// An edge: its two ends, the third corners of its two faces, those faces and where each corner stands in them.
struct Edge {
    corners: [u32; 4],
    faces: [u32; 2],
    places: [[u8; 2]; 4],
}

/// The surface's edges in the order FreeSurfer numbers them.
pub(crate) struct Edges(Vec<Edge>);

/// A corner that a face does not have.
const NONE: u8 = 9;

fn long(p: &Four) -> [F80; 3] {
    [p[0], p[1], p[2]].map(F80::from_f32)
}

fn wide(v: &Three) -> [F80; 3] {
    v.map(F80::from_f64)
}

fn less(a: [F80; 3], b: [F80; 3]) -> [F80; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot(a: [F80; 3], b: [F80; 3]) -> F80 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// A face's normal before it is made one mm long, its length, and the normal.
struct Normal {
    cross: Three,
    long: f64,
    unit: Three,
}

fn normal(at: [&Four; 3]) -> Normal {
    let (a, b) = (
        less(long(at[1]), long(at[0])),
        less(long(at[2]), long(at[1])),
    );
    let c = [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ];
    let l = dot(c, c).sqrt();
    Normal {
        cross: c.map(F80::to_f64),
        long: l.to_f64(),
        unit: c.map(|c| (c / l).to_f64()),
    }
}

impl Edges {
    pub fn new(s: &Shape) -> Edges {
        let faces = s.mesh.faces();
        let mut edges = Vec::with_capacity(faces.len() * 3 / 2);
        for v in 0..s.vertices() as u32 {
            for &w in s.rings.within(v as usize, 1) {
                if w < v {
                    continue;
                }
                let own = s.mesh.corners().of(v as usize);
                let mut both = own
                    .iter()
                    .map(|c| c.face())
                    .filter(|&f| faces[f].contains(&w));
                let (Some(a), Some(b)) = (both.next(), both.next()) else {
                    // (an open border: an edge with one face has no angle)
                    continue;
                };
                let third = |f: usize| {
                    faces[f]
                        .iter()
                        .copied()
                        .find(|&c| c != v && c != w)
                        .unwrap_or(0)
                };
                let corners = [v, w, third(a), third(b)];
                let place = |c: u32, f: usize| {
                    faces[f]
                        .iter()
                        .position(|&k| k == c)
                        .map_or(NONE, |k| k as u8)
                };
                let mut places = corners.map(|c| [place(c, a), place(c, b)]);
                (places[2][1], places[3][0]) = (NONE, NONE);
                edges.push(Edge {
                    corners,
                    faces: [a as u32, b as u32],
                    places,
                });
            }
        }
        Edges(edges)
    }

    fn length(s: &Shape, e: &Edge) -> f64 {
        let w = less(
            long(&s.at[e.corners[1] as usize]),
            long(&s.at[e.corners[0] as usize]),
        );
        dot(w, w).sqrt().to_f64()
    }

    /// The mean length of the edges none of whose corners is still, in single precision; `None` when there is none.
    pub fn resting_length(&self, s: &Shape) -> Option<f32> {
        self.mean_length(s, |e| !e.corners.iter().any(|&v| s.is_ripped(v as usize)))
    }

    /// The mean length of all edges.
    pub fn usual_length(&self, s: &Shape) -> Option<f32> {
        self.mean_length(s, |_| true)
    }

    fn mean_length(&self, s: &Shape, counts: impl Fn(&Edge) -> bool) -> Option<f32> {
        let (mut sum, mut n) = (F80::ZERO, 0usize);
        for e in self.0.iter().filter(|e| counts(e)) {
            sum += F80::from_f64(Edges::length(s, e));
            n += 1;
        }
        (n > 0).then(|| (sum / F80::from_f64(n as f64)).to_f64() as f32)
    }

    /// The springs' pull added to `pulls`, and their cost.
    pub fn stretch(
        &self,
        p: &mut Process,
        s: &Shape,
        resting: f32,
        weight: f32,
        pulls: &mut [Four],
    ) -> f64 {
        let mut sums = vec![[0f64; 3]; s.vertices()];
        let (mut cost, mut n) = (F80::ZERO, 0usize);
        let two = F80::from_f64(2.0);
        for e in &self.0 {
            let [a, b] = [e.corners[0] as usize, e.corners[1] as usize];
            if s.is_ripped(a) && s.is_ripped(b) {
                continue;
            }
            n += 1;
            let long = F80::from_f64(Edges::length(s, e));
            let more = long - F80::from_f32(resting);
            cost += more * more;
            let by = two * more / long;
            for (from, to) in [(a, b), (b, a)] {
                let (a, b) = (&s.at[from], &s.at[to]);
                for (k, sum) in sums[from].iter_mut().enumerate() {
                    *sum += (F80::from_f32(a[k] - b[k]) * by).to_f64();
                }
            }
        }
        add(p, s, &sums, weight, n, pulls);
        (cost / F80::from_f64(n as f64) * F80::from_f32(weight)).to_f64()
    }

    /// The hinges' pull added to `pulls`, and their cost.
    pub fn open(&self, p: &mut Process, s: &Shape, weight: f32, pulls: &mut [Four]) -> f64 {
        let faces = s.mesh.faces();
        let at = |f: usize, k: usize| &s.at[faces[f][k % 3] as usize];
        let normals: Vec<Normal> = (0..faces.len())
            .map(|f| normal([at(f, 0), at(f, 1), at(f, 2)]))
            .collect();
        let mut sums = vec![[0f64; 3]; s.vertices()];
        let (mut cost, mut n) = (F80::ZERO, 0usize);
        for e in &self.0 {
            if e.corners.iter().any(|&v| s.is_ripped(v as usize)) {
                continue;
            }
            n += 1;
            let both = e.faces.map(|f| &normals[f as usize]);
            let c = dot(wide(&both[0].unit), wide(&both[1].unit)).to_f64();
            let c = c.clamp(-1.0, 1.0);
            cost += F80::from_f64((1.0 - c) * (1.0 - c));
            for (m, places) in e.places.iter().enumerate() {
                // how the angle's cosine changes with this corner's place, by either face it is in
                let mut change = [0f64; 3];
                for (k, &j) in places.iter().enumerate() {
                    if j == NONE {
                        continue;
                    }
                    let f = e.faces[k] as usize;
                    let by = turning(&normals[f], at(f, j as usize + 2), at(f, j as usize + 1));
                    let other = wide(&both[1 - k].unit);
                    for (c, change) in change.iter_mut().enumerate() {
                        let column = [by[0][c], by[1][c], by[2][c]].map(F80::from_f64);
                        *change += dot(other, column).to_f64();
                    }
                }
                let sum = &mut sums[e.corners[m] as usize];
                for (sum, g) in sum.iter_mut().zip(change) {
                    *sum += g * (-2.0 * (1.0 - c));
                }
            }
        }
        add(p, s, &sums, weight, n, pulls);
        (cost / F80::from_f64(n as f64) * F80::from_f32(weight)).to_f64()
    }
}

/// The derivative of a face's normal by the place of the corner between `before` and `after`.
fn turning(n: &Normal, before: &Four, after: &Four) -> [Three; 3] {
    let [x, y, z] = less(long(after), long(before)).map(F80::to_f64);
    let k = [[0.0, z, -y], [-z, 0.0, x], [y, -x, 0.0]];
    let (one, square) = (1.0 / n.long, 1.0 / (n.long * n.long));
    let t: Three = std::array::from_fn(|c| {
        let column = [k[0][c], k[1][c], k[2][c]].map(F80::from_f64);
        dot(wide(&n.cross), column).to_f64() * one
    });
    std::array::from_fn(|i| std::array::from_fn(|c| k[i][c] * one - (n.cross[i] * t[c]) * square))
}

/// Takes the sums off the pulls of the vertices that may move.
fn add(p: &mut Process, s: &Shape, sums: &[Three], weight: f32, n: usize, pulls: &mut [Four]) {
    let by = f64::from(weight) / n as f64;
    let mut odd = false;
    for (v, (d, sum)) in pulls.iter_mut().zip(sums).enumerate() {
        if s.is_ripped(v) {
            continue;
        }
        for k in 0..3 {
            odd |= sum[k].is_nan();
            d[k] = (f64::from(d[k]) + -by * sum[k]) as f32;
        }
    }
    if odd {
        p.note(
            &FS_1867,
            "vertices of an edge without length or a face without area stay where they are",
        );
    }
}

/// The line of a cost.
pub(crate) fn tell(p: &mut Process, step: i32, what: &str, weight: f32, cost: f64) {
    p.put_out(
        format!(
            "#@% {step:2} {what}weight={}, cost = {}\n",
            text("%g", weight.into()),
            text("%14.12f", cost)
        )
        .as_bytes(),
    );
}
