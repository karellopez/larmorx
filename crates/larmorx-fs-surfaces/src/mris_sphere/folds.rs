// SPDX-License-Identifier: Apache-2.0
//! The last folds of a sphere (`specs/freesurfer-mris-sphere.md` §4.6): faces the descent left turned over, taken out one neighbourhood
//! at a time.
//!
//! A face of corners `a, b, c` lies the right way round when `a · (b × c)` is above 0. For a vertex with its neighbours held still that
//! is one plane per face, so the places where none of its faces is turned over are a cone with flat sides, and the best place in it is
//! the one farthest from all its sides: three of them decide it. Where the cone is empty the vertex goes to the middle of its neighbours,
//! as FreeSurfer's do; where a neighbourhood stays tangled, a ring more is taken and spread evenly between what holds still around it.

use larmorx_fs_core::Process;
use larmorx_fs_surf::Mesh;
use larmorx_fs_surf::shape::Four;

type Point = [f64; 3];

/// The steps at the most, as FreeSurfer's.
const MOST: usize = 1000;
/// A face counts as turned over up to here (twice its area on the unit sphere): well above what rounding the places does to it.
const LEAST: f64 = 2e-9;
/// The steps without a face fewer after which a ring more is taken.
const PATIENCE: usize = 4;

fn dot(a: Point, b: Point) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: Point, b: Point) -> Point {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn unit(a: Point) -> Point {
    let l = dot(a, a).sqrt();
    if l > 0.0 { a.map(|c| c / l) } else { a }
}

struct Folds<'a> {
    mesh: &'a Mesh,
    at: Vec<Point>,
}

impl Folds<'_> {
    /// Six times a face's volume with the centre: above 0 for one the right way round.
    fn turn(&self, f: usize) -> f64 {
        let [a, b, c] = self.mesh.faces()[f].map(|v| self.at[v as usize]);
        dot(a, cross(b, c))
    }

    /// The sides of the cone where no face of `v` is turned over: a unit vector each, pointing inside.
    fn sides(&self, v: usize, sides: &mut Vec<Point>) {
        sides.clear();
        for c in self.mesh.corners().of(v) {
            let f = self.mesh.faces()[c.face()];
            let k = c.place();
            let (a, b) = (f[(k + 1) % 3] as usize, f[(k + 2) % 3] as usize);
            sides.push(unit(cross(self.at[a], self.at[b])));
        }
    }

    /// The place in the cone farthest from its sides, and how far.
    fn deepest(sides: &[Point]) -> Option<(Point, f64)> {
        let depth = |v: Point| {
            sides
                .iter()
                .map(|&s| dot(s, v))
                .fold(f64::INFINITY, f64::min)
        };
        let mut best: Option<(Point, f64)> = None;
        let n = sides.len();
        for i in 0..n {
            for j in i + 1..n {
                for k in j + 1..n {
                    let (a, b, c) = (sides[i], sides[j], sides[k]);
                    // as far from all three
                    let (bc, ca, ab) = (cross(b, c), cross(c, a), cross(a, b));
                    let whole = dot(a, bc);
                    if whole.abs() < 1e-14 {
                        continue;
                    }
                    let v = unit(std::array::from_fn(|x| (bc[x] + ca[x] + ab[x]) / whole));
                    let d = depth(v);
                    if best.is_none_or(|(_, m)| d > m) {
                        best = Some((v, d));
                    }
                }
            }
        }
        best
    }

    /// The middle of the vertices around `v`.
    fn middle(&self, v: usize) -> Point {
        let mut s = [0.0; 3];
        for &w in self.mesh.neighbours().of(v) {
            let q = self.at[w as usize];
            s = [s[0] + q[0], s[1] + q[1], s[2] + q[2]];
        }
        unit(s)
    }

    /// The vertices of some faces, and `rings` rings around them, by their numbers.
    fn around(&self, faces: &[u32], rings: usize) -> Vec<u32> {
        let mut list: Vec<u32> = faces
            .iter()
            .flat_map(|&f| self.mesh.faces()[f as usize])
            .collect();
        for _ in 0..=rings {
            list.sort_unstable();
            list.dedup();
        }
        for _ in 0..rings {
            let more: Vec<u32> = (list.iter())
                .flat_map(|&v| self.mesh.neighbours().of(v as usize))
                .copied()
                .collect();
            list.extend(more);
            list.sort_unstable();
            list.dedup();
        }
        list
    }
}

/// The faces still turned over taken out of the sphere `at` (unit vectors in the file's order); `step` the descent's steps, which the
/// lines are numbered on from.
pub(super) fn remove(p: &mut Process, mesh: &Mesh, at: &mut [Four], step: usize) {
    let mut s = Folds {
        mesh,
        at: at
            .iter()
            .map(|q| unit([q[0], q[1], q[2]].map(f64::from)))
            .collect(),
    };
    let mut bad: Vec<u32> = (0..mesh.faces().len() as u32)
        .filter(|&f| s.turn(f as usize) <= LEAST)
        .collect();
    let peak = p.vm_peak();
    p.put_out(
        format!(
            "-01: dt=0.0000, {:3} negative triangles  VmPeak {peak}\n",
            bad.len()
        )
        .as_bytes(),
    );
    let mut touched = vec![false; at.len()];
    let (mut rings, mut fewest, mut since) = (0, bad.len(), 0);
    let mut sides = Vec::new();
    for k in 0..MOST {
        if bad.is_empty() {
            break;
        }
        p.put_out(
            format!(
                "{:03}: dt=0.9900, {:3} negative triangles\n",
                step + k,
                bad.len()
            )
            .as_bytes(),
        );
        let region = s.around(&bad, rings);
        if rings > 0 {
            // spread evenly between what holds still around it
            for _ in 0..30 * (rings + 1) {
                for &v in &region {
                    s.at[v as usize] = s.middle(v as usize);
                }
            }
        }
        for &v in &region {
            let v = v as usize;
            touched[v] = true;
            s.sides(v, &mut sides);
            let now = sides
                .iter()
                .map(|&n| dot(n, s.at[v]))
                .fold(f64::INFINITY, f64::min);
            if now > 1e-5 {
                continue;
            }
            match Folds::deepest(&sides) {
                Some((q, d)) if d > now.max(0.0) => s.at[v] = q,
                _ => {
                    let m = s.middle(v);
                    let q = s.at[v];
                    s.at[v] = unit(std::array::from_fn(|x| q[x] + 0.99 * (m[x] - q[x])));
                }
            }
        }
        let mut near: Vec<u32> = (region.iter())
            .flat_map(|&v| mesh.corners().of(v as usize))
            .map(|c| c.face() as u32)
            .chain(bad.iter().copied())
            .collect();
        near.sort_unstable();
        near.dedup();
        near.retain(|&f| s.turn(f as usize) <= LEAST);
        bad = near;
        if bad.len() < fewest {
            (fewest, since) = (bad.len(), 0);
        } else {
            since += 1;
            if since >= PATIENCE {
                since = 0;
                rings += 1;
                p.put_out(format!("expanding nbhd size to {rings}\n").as_bytes());
            }
        }
    }
    if !bad.is_empty() {
        p.put_out(format!("{:03}: {} negative triangles\n", step + MOST, bad.len()).as_bytes());
    }
    p.flush();
    for ((q, s), _) in at.iter_mut().zip(&s.at).zip(&touched).filter(|(_, t)| **t) {
        *q = [s[0] as f32, s[1] as f32, s[2] as f32, 0.0];
    }
}
