// SPDX-License-Identifier: Apache-2.0
//! A patch that uses some of a defect's vertices, by the order its edges come in (`-variable`; `specs/mris_fix_topology.md` §4f step 6):
//! a vertex that comes to lie in a triangle closed before it is done without.

use larmorx_fs_surf::mesh::Corner;

use super::bench::Bench;
use super::faces::Triangle;
use super::patch::Patch;
use super::table::Kind;

/// What a vertex is while a patch is made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Of {
    /// Without an edge, on an edge, the corner of a triangle, done without; not one of the patch's.
    Inside,
    Edge,
    Triangle,
    Gone,
    Outside,
}

/// The vertices' kinds, and the patch they are of.
struct Growing<'a> {
    b: &'a Bench,
    p: &'a mut Patch,
    of: Vec<Of>,
}

impl Patch {
    /// The edges of an order taken: `false` where a triangle has to be closed that an edge has no place for (FreeSurfer's failed assertion,
    /// FS-1575).
    pub(super) fn take_by_kinds(&mut self, b: &Bench, order: &[u32], gone: &[bool]) -> bool {
        let mut of = vec![Of::Outside; b.global.len()];
        for (v, k) in of.iter_mut().enumerate().take(b.patch) {
            *k = if v >= b.kept {
                Of::Triangle
            } else if gone[v] {
                Of::Gone
            } else {
                Of::Inside
            };
        }
        let mut g = Growing { b, p: self, of };
        for &e in order {
            let ends = b.edges[e as usize].ends;
            if b.edges[e as usize].kind == Kind::There
                || ends.iter().any(|&v| g.of[v as usize] == Of::Gone)
                || g.p.is_blocked(b, e)
            {
                continue;
            }
            if g.add(e, ends).is_none() {
                return false;
            }
        }
        // the triangles were for the way there; an edge stays between corners of triangles
        let of = g.of;
        let used = self.taken.clone();
        self.drop_faces(b);
        let stays = |e: &u32| {
            let ends = b.edges[*e as usize].ends;
            ends.iter().all(|&v| of[v as usize] == Of::Triangle)
        };
        for e in used.iter().filter(|e| !stays(e)) {
            let [v, w] = b.edges[*e as usize].ends;
            self.near[v as usize].retain(|&u| u != w);
            self.near[w as usize].retain(|&u| u != v);
        }
        for e in used.iter().filter(|e| !stays(e)) {
            let [v, w] = b.edges[*e as usize].ends;
            self.leave(b, v, w);
        }
        for v in self.taken.iter().flat_map(|&e| b.edges[e as usize].ends) {
            if (v as usize) < b.kept {
                self.reached[v as usize] = true;
            }
        }
        true
    }
}

impl Growing<'_> {
    /// Whether a vertex lies in one of another's triangles, those with a corner off the patch left aside.
    fn lies_in_a_triangle(&self, v: u32, of: u32) -> bool {
        let q = &self.b.sphere[v as usize];
        self.p.corners[of as usize].iter().any(|c: &Corner| {
            let t = *self.p.face(self.b, c.face());
            t.iter().all(|&w| self.of[w as usize] != Of::Outside)
                && Triangle::new(t.map(|w| &self.b.sphere[w as usize])).holds(q)
        })
    }

    /// A free edge between two vertices added, or one of them done without; nothing where the program ends.
    fn add(&mut self, e: u32, [v, w]: [u32; 2]) -> Option<()> {
        let kinds = [v, w].map(|v| self.of[v as usize]);
        let (v, w, kinds) = if kinds[0] == Of::Triangle {
            (w, v, [kinds[1], kinds[0]])
        } else {
            (v, w, kinds)
        };
        match kinds {
            [Of::Inside, Of::Triangle] => {
                if self.lies_in_a_triangle(v, w) {
                    self.of[v as usize] = Of::Gone;
                    return Some(());
                }
                self.join(e);
                self.of[v as usize] = Of::Edge;
            }
            [Of::Edge, Of::Triangle] => {
                if self.lies_in_a_triangle(v, w) {
                    self.remove(v);
                    return Some(());
                }
                self.join(e);
                self.close(v, w)?;
            }
            [Of::Edge, Of::Edge] | [Of::Triangle, Of::Triangle] => {
                self.join(e);
                self.close(v, w)?;
            }
            _ => {
                self.join(e);
                self.of[v as usize] = Of::Edge;
                self.of[w as usize] = Of::Edge;
            }
        }
        Some(())
    }

    fn join(&mut self, e: u32) {
        let [v, w] = self.b.edges[e as usize].ends;
        self.p.near[v as usize].push(w);
        self.p.near[w as usize].push(v);
        self.p.take(self.b, e);
    }

    /// The triangles a new edge closes, and what lies in them removed.
    fn close(&mut self, v: u32, w: u32) -> Option<()> {
        let mut i = 0;
        while i < self.p.near[v as usize].len() {
            let u = self.p.near[v as usize][i];
            i += 1;
            let t = [v, w, u];
            if u == w
                || self.of[u as usize] == Of::Outside
                || !self.p.near[w as usize].contains(&u)
                || self.p.is_face(self.b, t)
            {
                continue;
            }
            if [(v, w), (w, u), (u, v)]
                .iter()
                .any(|&(a, c)| self.p.faces_at(self.b, a, c) >= 2)
            {
                return None;
            }
            let before = self.p.near[v as usize].len();
            self.p.add(self.b, t);
            for &c in &t {
                self.of[c as usize] = Of::Triangle;
            }
            let q = Triangle::new(t.map(|v| &self.b.sphere[v as usize]));
            for c in t {
                let mut k = 0;
                while k < self.p.near[c as usize].len() {
                    let x = self.p.near[c as usize][k];
                    k += 1;
                    let kind = self.of[x as usize];
                    if matches!(kind, Of::Inside | Of::Edge) && q.holds(&self.b.sphere[x as usize])
                    {
                        self.remove(x);
                        k -= 1;
                    }
                }
            }
            // (what was dropped from the list moves the rest up; FreeSurfer goes on before the list's start where more went than were
            // passed: FS-1573)
            i = i.saturating_sub(before - self.p.near[v as usize].len());
        }
        Some(())
    }

    /// A vertex done without: its edges with it.
    fn remove(&mut self, v: u32) {
        self.p.trouble.removed = true;
        for w in std::mem::take(&mut self.p.near[v as usize]) {
            let near = &mut self.p.near[w as usize];
            near.retain(|&u| u != v);
            if near.is_empty() {
                self.of[w as usize] = Of::Inside;
            }
            self.p.leave(self.b, v, w);
        }
        self.of[v as usize] = Of::Gone;
    }
}
