// SPDX-License-Identifier: Apache-2.0
//! A patch made on the bench: an order of the possible edges, each taken unless it crosses one taken before, and the triangles they close
//! (`specs/mris_fix_topology.md` §4b steps 9 and 10).

use larmorx_core::defects::{FS_1574, FS_1575, FS_1576};
use larmorx_core::wide::{self, Kernel};
use larmorx_fs_core::process::BUILD_ROOT;
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::mesh::Corner;

use super::bench::{Bench, Line};
use super::corrected::corner;
use super::faces::{Triangle, is_turned, looks_inwards};
use super::refused::Scratch;
use super::table::Kind;

/// How many more crossed edges than the last one each possible edge remembers.
const WITNESSES: usize = 3;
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
    is_taken: Bits,
    /// For each edge the one that refused it last, and those before; [`Patch::shut`] for one that is never taken.
    first: Vec<u32>,
    witness: Vec<[u32; WITNESSES]>,
    /// The edges that are never taken while the vertices `without` are gone, and those that are refused by the ones taken.
    never: Bits,
    without: Option<Vec<bool>>,
    never_far: bool,
    refused: Bits,
    scratch: Scratch,
    /// Vertices whose lists a patch has changed besides its own.
    touched: Vec<u32>,
    pub trouble: Trouble,
    /// Whether an edge without a whole list has been looked at in this patch.
    asked: bool,
}

/// Where FreeSurfer's program comes to grief while it makes a patch.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Trouble {
    /// An edge that reaches the far side of the sphere was laid out (FreeSurfer says so once a run).
    pub far: bool,
    /// An edge without a whole list of those that cross it was looked at after another was taken (FS-1576).
    pub late: bool,
    /// A vertex with edges was done without (FS-1574).
    pub removed: bool,
    /// A triangle had to be closed that an edge has no place for (FS-1575): there is no patch.
    pub failed: bool,
}

impl Trouble {
    /// What a patch's trouble does to the program, once its turn has come.
    pub fn check(self, p: &mut Process, curious: &mut bool) -> Result<(), Stop> {
        if self.far && !*curious {
            *curious = true;
            p.put_out(b"Large defect found - not a problem, but a curiousity\n");
        }
        if self.late {
            p.note(
                &FS_1576,
                "-edge_table: an edge that more than its list's room cross",
            );
            if p.mode().reproduce() {
                return Err(Stop::Exit(139));
            }
        }
        if self.removed {
            p.note(
                &FS_1574,
                "-variable: the edges that are left looked at after a vertex was taken out (FreeSurfer reads places that have moved, or crashes)",
            );
        }
        if self.failed {
            p.note(&FS_1575, "-variable: a triangle an edge has no place for");
            let file = format!("{BUILD_ROOT}/utils/mrisurf_deform.cpp");
            let test = b"mrisCanAttachFaceToVertices(mris, vno0, vno1, vno2)";
            return Err(p.assert_failed(file.as_bytes(), 5455, test));
        }
        Ok(())
    }
}

/// A bit for each possible edge.
#[derive(Clone, Default)]
struct Bits(Vec<u64>);

impl Bits {
    fn new(n: usize) -> Bits {
        Bits(vec![0; n.div_ceil(64)])
    }

    #[inline(always)]
    fn has(&self, e: u32) -> bool {
        self.0[e as usize / 64] >> (e % 64) & 1 == 1
    }

    #[inline(always)]
    fn put(&mut self, e: u32, on: bool) {
        let to = &mut self.0[e as usize / 64];
        *to = *to & !(1 << (e % 64)) | u64::from(on) << (e % 64);
    }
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
            is_taken: Bits::new(b.edges.len() + 1),
            first: Vec::new(),
            witness: Vec::new(),
            never: Bits::default(),
            without: None,
            never_far: false,
            refused: Bits::default(),
            scratch: Scratch::default(),
            touched: Vec::new(),
            trouble: Trouble::default(),
            asked: false,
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
            self.is_taken.put(e, false);
        }
        self.taken.clear();
        self.cells.clear();
        self.inside.clear();
        self.reached.fill(false);
    }

    /// The patch of an order of the possible edges, without the defect's vertices that are `gone`.
    pub fn make(&mut self, b: &Bench, order: &[u32], gone: &[bool]) {
        self.clear(b);
        self.trouble = Trouble::default();
        self.asked = false;
        if b.test.by_kinds {
            self.trouble.failed = !self.take_by_kinds(b, order, gone);
            if self.trouble.failed {
                return;
            }
        } else {
            self.take_in_order(b, order, gone);
        }
        let reached = self.reached.iter().enumerate().filter(|(_, r)| **r);
        self.inside = reached.map(|(v, _)| v as u32).collect();
        self.close(b);
        self.orient(b);
    }

    /// The edges of an order taken, each unless one before it refuses it.
    fn take_in_order(&mut self, b: &Bench, order: &[u32], gone: &[bool]) {
        self.close_off(b, gone);
        if let Some(rows) = &b.refused {
            self.refused.0.clone_from(&self.never.0);
            for &e in order {
                if !self.refused.has(e) {
                    rows.join(&b.lines, e as usize, &mut self.scratch, &mut self.refused.0);
                    self.taken.push(e);
                    self.connect(b, e);
                }
            }
            self.trouble.far |= self.never_far;
            return;
        }
        for &e in order {
            if self.crossing_known(e) {
                continue;
            }
            if !self.is_blocked(b, e) {
                self.take(b, e);
                self.connect(b, e);
            }
        }
        self.trouble.far |= self.never_far;
    }

    /// Whether the edge that refused `e` last is taken now, or `e` is never taken.
    #[inline(always)]
    fn crossing_known(&self, e: u32) -> bool {
        let w = self.first.get(e as usize).copied().unwrap_or(NOBODY);
        w != NOBODY && self.is_taken.has(w)
    }

    /// An edge's ends made neighbours.
    #[inline(always)]
    fn connect(&mut self, b: &Bench, e: u32) {
        let [v, w] = b.edges[e as usize].ends;
        self.near[v as usize].push(w);
        self.near[w as usize].push(v);
        for u in [v, w] {
            if (u as usize) < b.kept {
                self.reached[u as usize] = true;
            }
        }
    }

    /// The edges that no patch without the vertices `gone` takes, where these are others than those of the patch before.
    fn close_off(&mut self, b: &Bench, gone: &[bool]) {
        if self.without.as_deref() == Some(gone) {
            return;
        }
        self.without = Some(gone.to_vec());
        let n = b.edges.len();
        let is_gone = |v: u32| (v as usize) < b.kept && gone[v as usize];
        // (one more edge than there are, which is always taken)
        let shut = n as u32;
        let by_rows = b.refused.is_some();
        if by_rows {
            self.never = Bits::new(n);
        } else {
            self.is_taken.put(shut, true);
            self.first.resize(n, NOBODY);
            self.witness.resize(n, [NOBODY; WITNESSES]);
        }
        self.never_far = false;
        for (i, e) in b.edges.iter().enumerate() {
            let [v, w] = e.ends;
            let looked = e.kind != Kind::There && !is_gone(v) && !is_gone(w);
            // (with a list of its own an edge is asked for by that)
            let by_list = b.crossing.is_some();
            let far = b.far_around || b.far[v as usize] || b.far[w as usize];
            self.never_far |= looked && !by_list && far;
            let never = !looked || (b.barred[i] && !by_list);
            if by_rows {
                self.never.put(i as u32, never);
            } else if never {
                self.first[i] = shut;
            } else if self.first[i] == shut {
                self.first[i] = NOBODY;
            }
        }
    }

    /// Whether something that is there crosses the edge `e`.
    #[inline(always)]
    pub(super) fn is_blocked(&mut self, b: &Bench, e: u32) -> bool {
        let Some(list) = b.crossing.as_ref().map(|c| &c[e as usize]) else {
            return self.look(b, e);
        };
        let taken = |e: &u32| self.is_taken.has(*e) || b.edges[*e as usize].kind == Kind::There;
        if list.edges.iter().any(taken) {
            return true;
        }
        if list.whole {
            return list.barred;
        }
        // (FreeSurfer lays the edges out at the first such question, and only then takes in those added since)
        self.trouble.late |= !self.asked && !self.taken.is_empty();
        self.asked = true;
        self.look(b, e)
    }

    /// Whether an edge that is there crosses the edge `e`, looked for on the plane.
    #[inline(always)]
    fn look(&mut self, b: &Bench, e: u32) -> bool {
        let [v, w] = b.edges[e as usize].ends;
        self.trouble.far |= b.far_around | b.far[v as usize] | b.far[w as usize];
        b.barred[e as usize] || self.is_crossed(b, e)
    }

    /// The edge `e` noted among those taken.
    #[inline(always)]
    pub(super) fn take(&mut self, b: &Bench, e: u32) {
        self.is_taken.put(e, true);
        self.taken.push(e);
        self.cells.push(b.lines[e as usize].cells());
    }

    /// The edge between two vertices taken back.
    pub(super) fn leave(&mut self, b: &Bench, v: u32, w: u32) {
        let is = |e: &u32| {
            let ends = b.edges[*e as usize].ends;
            ends == [v, w] || ends == [w, v]
        };
        if let Some(k) = self.taken.iter().position(is) {
            self.is_taken.put(self.taken[k], false);
            self.taken.remove(k);
            self.cells.remove(k);
        }
    }

    /// The patch's faces taken back.
    pub(super) fn drop_faces(&mut self, b: &Bench) {
        for v in 0..b.patch {
            self.corners[v].truncate(b.corners[v].len());
        }
        self.faces.clear();
    }

    /// Whether an edge taken before crosses the edge `e`.
    #[inline(always)]
    fn is_crossed(&mut self, b: &Bench, e: u32) -> bool {
        if self.first.is_empty() {
            self.first.resize(b.edges.len(), NOBODY);
            self.witness.resize(b.edges.len(), [NOBODY; WITNESSES]);
        }
        let first = &mut self.first[e as usize];
        let known = &mut self.witness[e as usize];
        for w in known.iter_mut() {
            if *w != NOBODY && self.is_taken.has(*w) {
                std::mem::swap(first, w);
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
                known[0] = *first;
                *first = other;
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

    pub(super) fn is_face(&self, b: &Bench, t: [u32; 3]) -> bool {
        self.corners[t[0] as usize].iter().any(|c| {
            let f = self.face(b, c.face());
            f.contains(&t[1]) && f.contains(&t[2])
        })
    }

    /// Whether a neighbour of the three corners lies in their triangle on the sphere (`specs/freesurfer-surfio.md` §97).
    fn holds_another(&self, b: &Bench, t: [u32; 3]) -> bool {
        let q = Triangle::new(t.map(|v| &b.sphere[v as usize]));
        t.iter().any(|&v| {
            self.near[v as usize]
                .iter()
                .any(|&w| !t.contains(&w) && q.holds(&b.sphere[w as usize]))
        })
    }

    /// Every triangle the edges close.
    fn close(&mut self, b: &Bench) {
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
    }

    pub(super) fn add(&mut self, b: &Bench, t: [u32; 3]) {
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
            let [at, q] = [&b.before, &b.sphere].map(|of| t.map(|v| &of[v as usize]));
            if looks_inwards(at, q, k) {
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
            if is_turned(self.faces[f].map(|v| &b.sphere[v as usize])) {
                self.swap(self.given + f, 1, 2);
            }
        }
    }

    /// The number of the patch's first face among all.
    pub fn first_face(&self) -> usize {
        self.given
    }
}
