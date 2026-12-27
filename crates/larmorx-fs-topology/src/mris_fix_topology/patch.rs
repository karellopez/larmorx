// SPDX-License-Identifier: Apache-2.0
//! A patch made on the bench: an order of the possible edges, each taken unless it crosses one taken before, and the triangles they close
//! (`specs/mris_fix_topology.md` §4b steps 9 and 10).

use larmorx_core::wide::{self, Kernel};
use larmorx_fs_surf::mesh::Corner;
use larmorx_fs_surf::shape::Four;

use super::bench::{Bench, Line};
use super::corrected::corner;

/// How many crossed edges each possible edge remembers.
const WITNESSES: usize = 4;
const NOBODY: u32 = u32::MAX;

/// A patch on the bench, with the room it is made in: one a thread.
pub(crate) struct Patch {
    /// The bench's lists with the patch in them; the faces are the patch's own, numbered after the bench's.
    pub near: Vec<Vec<u32>>,
    pub corners: Vec<Vec<Corner>>,
    pub faces: Vec<[u32; 3]>,
    /// The edges taken, in the order's order.
    pub taken: Vec<u32>,
    /// The defect's vertices they reach, in the defect's order.
    pub inside: Vec<u32>,
    pub reached: Vec<bool>,
    /// The bench's own faces.
    given: usize,
    /// The edges taken: their cells side by side, and which they are.
    cells: Vec<u32>,
    is_taken: Vec<bool>,
    witness: Vec<[u32; WITNESSES]>,
    /// Vertices whose lists a patch has changed besides its own.
    touched: Vec<u32>,
    /// More triangles than FreeSurfer has room for.
    pub too_many: bool,
}

/// The first of sixteen or more edges' cells that share a column and a row with `q`, from the place `from`.
struct Next<'a> {
    cells: &'a [u32],
    q: u32,
    from: usize,
}

impl Kernel for Next<'_> {
    type Out = usize;

    #[inline(always)]
    fn run<const BYTES: usize>(self) -> usize {
        let met = |c: u32| {
            let x = c & self.q;
            (x & 0xffff != 0) & (x >> 16 != 0)
        };
        let (blocks, _) = self.cells[self.from..].as_chunks::<16>();
        let mut at = self.from;
        for b in blocks {
            let any = b.iter().fold(false, |a, &c| a | met(c));
            if any {
                break;
            }
            at += 16;
        }
        at + self.cells[at..]
            .iter()
            .position(|&c| met(c))
            .unwrap_or(self.cells.len() - at)
    }
}

fn less(a: &Four, b: &Four) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]].map(f64::from)
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    (a[0] * b[0] + a[1] * b[1]) + a[2] * b[2]
}

impl Patch {
    pub fn new(b: &Bench) -> Patch {
        Patch {
            near: b.near.clone(),
            corners: b.corners.clone(),
            faces: Vec::new(),
            taken: Vec::new(),
            inside: Vec::new(),
            reached: vec![false; b.kept],
            given: b.faces.len(),
            cells: Vec::new(),
            is_taken: vec![false; b.edges.len()],
            witness: vec![[NOBODY; WITNESSES]; b.edges.len()],
            touched: Vec::new(),
            too_many: false,
        }
    }

    /// The bench as it was.
    fn clear(&mut self, b: &Bench) {
        let whole = 0..b.patch as u32;
        for v in whole.chain(self.touched.drain(..)) {
            let v = v as usize;
            self.near[v].truncate(b.near[v].len());
            // (a new face stands behind the bench's own; those never change)
            self.corners[v].truncate(b.corners[v].len());
        }
        self.faces.clear();
        for &e in &self.taken {
            self.is_taken[e as usize] = false;
        }
        self.taken.clear();
        self.cells.clear();
        self.inside.clear();
        self.reached.fill(false);
        self.too_many = false;
    }

    /// The patch of an order of the possible edges, without the defect's vertices that are `gone`.
    pub fn make(&mut self, b: &Bench, order: &[u32], gone: &[bool]) {
        self.clear(b);
        let is_gone = |v: u32| (v as usize) < b.kept && gone[v as usize];
        for &e in order {
            let i = e as usize;
            if b.barred[i] {
                continue;
            }
            let [v, w] = b.edges[i].ends;
            if is_gone(v) || is_gone(w) || self.is_crossed(b, e) {
                continue;
            }
            self.is_taken[i] = true;
            self.taken.push(e);
            self.cells.push(b.lines[i].cells());
            self.near[v as usize].push(w);
            self.near[w as usize].push(v);
            for u in [v, w] {
                if (u as usize) < b.kept {
                    self.reached[u as usize] = true;
                }
            }
        }
        let reached = self.reached.iter().enumerate().filter(|(_, r)| **r);
        self.inside = reached.map(|(v, _)| v as u32).collect();
        self.close(b);
        self.orient(b);
    }

    /// Whether an edge taken before crosses the edge `e`.
    #[inline(always)]
    fn is_crossed(&mut self, b: &Bench, e: u32) -> bool {
        let known = &mut self.witness[e as usize];
        for w in *known {
            if w != NOBODY && self.is_taken[w as usize] {
                return true;
            }
        }
        let own: &Line = &b.lines[e as usize];
        let mut from = 0;
        loop {
            let k = wide::run(Next {
                cells: &self.cells,
                q: own.cells(),
                from,
            });
            let Some(&other) = self.taken.get(k) else {
                return false;
            };
            if own.meets(&b.lines[other as usize]) {
                known.rotate_right(1);
                known[0] = other;
                return true;
            }
            from = k + 1;
        }
    }

    /// The defect's vertices in the patch, then its border.
    pub fn vertices<'a>(&'a self, b: &Bench) -> impl Iterator<Item = u32> + 'a {
        self.inside
            .iter()
            .copied()
            .chain(b.kept as u32..b.patch as u32)
    }

    pub fn count(&self, b: &Bench) -> usize {
        self.inside.len() + b.patch - b.kept
    }

    /// A face, the bench's or the patch's.
    #[inline(always)]
    pub fn face<'a>(&'a self, b: &'a Bench, f: usize) -> &'a [u32; 3] {
        if f < self.given {
            &b.faces[f]
        } else {
            &self.faces[f - self.given]
        }
    }

    /// How many faces an edge has.
    #[inline(always)]
    pub fn faces_at(&self, b: &Bench, v: u32, w: u32) -> usize {
        let of = self.corners[v as usize].iter();
        of.filter(|c| self.face(b, c.face()).contains(&w)).count()
    }

    fn is_face(&self, b: &Bench, t: [u32; 3]) -> bool {
        self.corners[t[0] as usize].iter().any(|c| {
            let f = self.face(b, c.face());
            f.contains(&t[1]) && f.contains(&t[2])
        })
    }

    /// Whether a neighbour of the three corners lies in their triangle on the sphere (`specs/freesurfer-surfio.md` §97).
    fn holds_another(&self, b: &Bench, t: [u32; 3]) -> bool {
        let q = t.map(|v| &b.sphere[v as usize]);
        let sides = [(0, 1, 2), (1, 2, 0), (2, 0, 1)].map(|(i, j, k)| {
            let middle: [f64; 3] = std::array::from_fn(|a| f64::from((q[j][a] + q[k][a]) / 2.0));
            let along = less(q[k], q[j]);
            let n = [
                middle[1] * along[2] - along[1] * middle[2],
                middle[2] * along[0] - along[2] * middle[0],
                middle[0] * along[1] - along[0] * middle[1],
            ];
            let from =
                |p: &Four| -> [f64; 3] { std::array::from_fn(|a| f64::from(p[a]) - middle[a]) };
            (middle, n, dot(from(q[i]), n))
        });
        t.iter().any(|&v| {
            self.near[v as usize].iter().any(|&w| {
                if t.contains(&w) {
                    return false;
                }
                let p = &b.sphere[w as usize];
                sides.iter().all(|(middle, n, sign)| {
                    let d: [f64; 3] = std::array::from_fn(|a| f64::from(p[a]) - middle[a]);
                    sign * dot(d, *n) >= 0.0
                })
            })
        })
    }

    /// Every triangle the edges close.
    fn close(&mut self, b: &Bench) {
        let room = (self.taken.len() + 101).saturating_sub(self.inside.len());
        let vertices: Vec<u32> = self.vertices(b).collect();
        for v in vertices {
            for i in 0..self.near[v as usize].len() {
                let x = self.near[v as usize][i];
                // (an edge that has its two faces takes no other)
                let mut full = self.faces_at(b, v, x) >= 2;
                for j in 0..self.near[v as usize].len() {
                    if full {
                        break;
                    }
                    let y = self.near[v as usize][j];
                    if i == j || !self.near[x as usize].contains(&y) {
                        continue;
                    }
                    let t = [v, x, y];
                    if self.is_face(b, t)
                        || self.faces_at(b, v, y) >= 2
                        || self.faces_at(b, x, y) >= 2
                        || self.holds_another(b, t)
                    {
                        continue;
                    }
                    self.add(b, t);
                    full = self.faces_at(b, v, x) >= 2;
                }
            }
        }
        self.too_many = self.faces.len() > room;
    }

    fn add(&mut self, b: &Bench, t: [u32; 3]) {
        const MOST: usize = 255;
        let f = self.given + self.faces.len();
        self.faces.push(t);
        for (k, &v) in t.iter().enumerate() {
            if v as usize >= b.patch {
                self.touched.push(v);
            }
            if self.corners[v as usize].len() < MOST {
                self.corners[v as usize].push(corner(f, k));
            }
        }
        // turned outwards, looked at from each corner
        for k in 0..3 {
            let t = self.faces[f - self.given];
            let [q0, q, q1] = [(k + 2) % 3, k, (k + 1) % 3].map(|k| &b.sphere[t[k] as usize]);
            let unit = |a: [f32; 3]| {
                let l = ((a[0] * a[0] + a[1] * a[1]) + a[2] * a[2]).sqrt();
                if l > 0.0 { a.map(|c| c / l) } else { a }
            };
            let less = |a: &Four, b: &Four| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
            let (x, y) = (unit(less(q, q0)), unit(less(q1, q)));
            let n = [
                x[1] * y[2] - y[1] * x[2],
                x[2] * y[0] - y[2] * x[0],
                x[0] * y[1] - y[0] * x[1],
            ];
            let c = t.map(|v| &b.sphere[v as usize]);
            let c: [f32; 3] = std::array::from_fn(|a| ((c[1][a] + c[2][a]) / 2.0 + c[0][a]) / 2.0);
            if (n[0] * c[0] + n[1] * c[1]) + n[2] * c[2] < 0.0 {
                self.swap(f, (k + 2) % 3, (k + 1) % 3);
            }
        }
    }

    /// Two corners of one of the patch's faces exchanged.
    fn swap(&mut self, f: usize, i: usize, j: usize) {
        self.faces[f - self.given].swap(i, j);
        let t = self.faces[f - self.given];
        for k in [i, j] {
            for c in &mut self.corners[t[k] as usize] {
                if c.face() == f {
                    *c = corner(f, k);
                }
            }
        }
    }

    /// Every face of the patch turned so that it looks away from the sphere's middle.
    fn orient(&mut self, b: &Bench) {
        for f in 0..self.faces.len() {
            let q = self.faces[f].map(|v| &b.sphere[v as usize]);
            let less = |a: &Four, b: &Four| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
            let (x, y) = (less(q[1], q[0]), less(q[2], q[0]));
            let n = [
                x[1] * y[2] - x[2] * y[1],
                x[2] * y[0] - x[0] * y[2],
                x[0] * y[1] - x[1] * y[0],
            ];
            let c: [f32; 3] = std::array::from_fn(|a| (q[0][a] + q[1][a]) + q[2][a]);
            if (n[0] * c[0] + n[1] * c[1]) + n[2] * c[2] < 0.0 {
                self.swap(self.given + f, 1, 2);
            }
        }
    }

    /// The number of the patch's first face among all.
    pub fn first_face(&self) -> usize {
        self.given
    }
}
