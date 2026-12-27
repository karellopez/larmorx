// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `MRISsampleDistances`' vertices one after another, faster (relay 82 of track D; larmorx's own
//! code): what [`crate::sampdist`]'s translation of the loop does for each vertex of an ordinary
//! surface, with the same bits and the same random numbers in the same order.
//!
//! - **The walk** outwards from a vertex reads and marks vertices by the hundred. Here it runs on
//!   the 1-hop lists and the edges' lengths in one array each, and keeps what it finds under the
//!   order in which it found it (some 330 numbers for 10 rings), so it stays in the processor's
//!   nearest memory; the records are not touched. A walk depends on no other: they run on the
//!   run's threads, some vertices ahead.
//! - **The draws** must follow each other as FreeSurfer's do. They run on the calling thread, in
//!   the vertices' order. A vertex of the ring that lies too close to one taken stays so until the
//!   smallest angle shrinks, so it is tested once, not at every draw of it; and the test is
//!   first made on the directions' cosine in `float`, with a margin wider than its error.
//!
//! [`run`] does the vertices from the first on, and says how many: it stops before a vertex
//! whose walk FreeSurfer's loop would end the program at, and [`crate::sampdist`] goes on there.

use std::sync::Mutex;
use std::sync::mpsc::{Receiver, sync_channel};

use larmorx_core::thinlist::ThinList;
use larmorx_freesurfer_core::diag::DIAG_HEARTBEAT;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::random::OpenRan1;

use crate::cols::Ring;
use crate::dist::change_parts;
use crate::mris::{Mris, Vertex, VertexTopology};
use crate::par;
use crate::sampdist::{MAX_NBHD_VERTICES, MinAngle, Ray, fdist, fzero};
use crate::topology;

/// The largest coordinate taken here, in mm: no path of fewer than 100 edges between such
/// vertices comes near the 500 km at which FreeSurfer gives up.
const FAR: f32 = 1000.0;
/// The vertices of a block of walks.
const BLOCK: usize = 32;
/// The vertices whose samples wait to be stored.
const WINDOW: usize = 4096;
/// The most threads this step runs on, the one that draws among them. The draws follow each other, so more walkers
/// only wait for them, each with its columns and its blocks ahead (a few MB a thread on a head): with a bound here the
/// step needs the same memory for every count above.
const MOST_THREADS: usize = 4;
/// The `float` cosine of two unit vectors against FreeSurfer's (a `float` dot product over the
/// lengths in `double`): farther apart than this they never are (each is within 5e-7 of the
/// cosine of the angle).
const COS_ERROR: f32 = 4e-6;
/// Rays shorter than this (mm) are always tested by [`MinAngle::closer`].
const SHORT: f32 = 1e-2;

/// The surface as the walks read it.
struct Walked<'a> {
    pos: Vec<[f32; 3]>,
    ring: Ring,
    /// The distance correction.
    scale: f32,
    rows: Vec<Row>,
    nbrs: &'a [i32],
    max_nbhd: usize,
}

/// The edges of a row.
const ROW: usize = 8;

/// A vertex's first [`ROW`] edges in one line of memory: the vertices at their ends and the lengths
/// divided by the distance correction. The places after a shorter list hold the vertex itself, at an
/// infinite length: how many edges a vertex has cannot be guessed, how many a row has can.
#[derive(Clone, Copy)]
#[repr(align(64))]
struct Row {
    to: [i32; ROW],
    scaled: [f32; ROW],
}

/// The walks of some vertices, one after another.
#[derive(Default)]
struct Walks {
    /// The vertices found (not the walk's own), ring by ring, and their distances.
    verts: Vec<i32>,
    d: Vec<f32>,
    /// Their directions from the walk's vertex (a NaN: too short a ray for this).
    dir: [Vec<f32>; 3],
    /// Where each ring of each vertex ends in `verts`.
    ends: Vec<u32>,
    /// A walk of too many vertices ended the block before its last vertex.
    full: bool,
}

/// One thread's walk.
struct Walker {
    /// Each vertex's place in the walk, 0 for one not in it (the walk's vertex: 1).
    place: Vec<u16>,
    /// The walk's vertices by place.
    all: Vec<i32>,
    /// Their distances by place; that of place 0 is infinite.
    d: Box<[f32; PLACES]>,
    /// The ring's vertices' edges: the places of their ends when the ring is complete.
    ends: Vec<[u16; ROW]>,
}

/// Every place a `u16` can name.
const PLACES: usize = 1 << 16;

impl Walker {
    fn new(n: usize) -> Walker {
        let d = vec![f32::INFINITY; PLACES].into_boxed_slice();
        Walker {
            place: vec![0; n],
            all: vec![0; MAX_NBHD_VERTICES + 2 * ROW],
            d: d.try_into().expect("its length"),
            ends: Vec::with_capacity(256),
        }
    }

    /// The walk from `vno` into `out`; `false`: more vertices than FreeSurfer's lists hold.
    #[inline(always)]
    fn walk(&mut self, s: &Walked, vno: usize, out: &mut Walks) -> bool {
        let Walker {
            place,
            all,
            d,
            ends,
        } = self;
        // (place 0 is no vertex)
        all[0] = -1;
        all[1] = vno as i32;
        place[vno] = 1;
        d[1] = 0.0;
        let p = s.pos[vno];
        let (mut from, mut to) = (1, 2);
        let mut full = false;
        for hop in 1..=s.max_nbhd {
            // the ring: the ends not yet in the walk, in the order they are met
            let mut end = to;
            for i in from..to {
                if end > MAX_NBHD_VERTICES + 1 {
                    break;
                }
                let v = all[i] as usize;
                let room: &mut [i32; ROW] = (&mut all[end..end + ROW])
                    .try_into()
                    .expect("a row's places");
                let mut new = 0;
                for &w in &s.rows[v].to {
                    // written always, kept only when it is new: no branch to guess
                    let at = &mut place[w as usize];
                    let is_new = *at == 0;
                    room[new & (ROW - 1)] = w;
                    *at = if is_new { (end + new) as u16 } else { *at };
                    new += usize::from(is_new);
                }
                end += new;
                let (a, b) = (s.ring.off[v] as usize, s.ring.off[v + 1] as usize);
                if b - a > ROW {
                    for &w in &s.ring.nbr[a + ROW..b] {
                        if place[w as usize] == 0 && end < all.len() {
                            place[w as usize] = end as u16;
                            all[end] = w;
                            end += 1;
                        }
                    }
                }
            }
            if end > MAX_NBHD_VERTICES + 1 {
                // FreeSurfer's lists hold no more: its loop says so
                full = true;
                to = end;
                break;
            }
            ends.clear();
            ends.extend(
                all[to..end]
                    .iter()
                    .map(|&v| s.rows[v as usize].to.map(|w| place[w as usize])),
            );
            if hop <= 2 {
                for i in to..end {
                    let q = s.pos[all[i] as usize];
                    let [x, y, z] = [q[0] - p[0], q[1] - p[1], q[2] - p[2]];
                    d[i] = (x * x + y * y + z * z).sqrt();
                }
                // through the ring itself, one vertex after another
                for i in to..end {
                    d[i] = s.within(d, place, all[i], hop, to, d[i]);
                }
            } else {
                // from the ring before: this ring's own vertices are infinitely far until every
                // one is known
                d[to..end].fill(f32::INFINITY);
                let first = out.d.len();
                out.d.extend(
                    all[to..end]
                        .iter()
                        .zip(ends.iter())
                        .map(|(&v, e)| s.through(d, place, v as usize, e, f32::INFINITY)),
                );
                d[to..end].copy_from_slice(&out.d[first..]);
                out.d.truncate(first);
                // through the ring itself, one vertex after another (the ring before cannot
                // shorten a way again)
                for (i, e) in (to..end).zip(ends.iter()) {
                    d[i] = s.through(d, place, all[i] as usize, e, d[i]);
                }
            }
            out.d.extend_from_slice(&d[to..end]);
            out.verts.extend_from_slice(&all[to..end]);
            out.ends.push(out.verts.len() as u32);
            (from, to) = (to, end);
        }
        for &w in &all[1..to] {
            place[w as usize] = 0;
        }
        !full
    }
}

impl Walked<'_> {
    /// The length of the edge from `v` to `w`.
    #[inline(always)]
    fn len(&self, v: usize, w: usize) -> f32 {
        let (p, q) = (self.pos[v], self.pos[w]);
        fdist(q[0] - p[0], q[1] - p[1], q[2] - p[2])
    }

    /// The shortest way to `v` through the walk's vertices next to it (their places in `e`), or
    /// `least`.
    #[inline(always)]
    fn through(
        &self,
        d: &[f32; PLACES],
        place: &[u16],
        v: usize,
        e: &[u16; ROW],
        least: f32,
    ) -> f32 {
        let l = &self.rows[v].scaled;
        let mut x = [0.0f32; ROW];
        for k in 0..ROW {
            x[k] = d[usize::from(e[k])];
        }
        for k in 0..ROW {
            x[k] += l[k];
        }
        let mut m = least;
        for y in x {
            m = if y < m { y } else { m };
        }
        let (a, b) = (self.ring.off[v] as usize, self.ring.off[v + 1] as usize);
        for i in (a + ROW).min(b)..b {
            let w = self.ring.nbr[i] as usize;
            let y = d[usize::from(place[w])] + self.len(v, w) / self.scale;
            m = if y < m { y } else { m };
        }
        m
    }

    /// The shortest way to `v` through the vertices of its own ring, the first or the second, whose
    /// places start at `to` (in the first the walk's vertex counts too), or `least`.
    fn within(
        &self,
        d: &[f32; PLACES],
        place: &[u16],
        v: i32,
        hop: usize,
        to: usize,
        least: f32,
    ) -> f32 {
        let mut m = least;
        for &w in self.ring.list(v as usize) {
            let at = usize::from(place[w as usize]);
            if at >= to || (hop == 1 && at == 1) {
                let l = self.len(v as usize, w as usize);
                let y = d[at] + if hop == 1 { l } else { l / self.scale };
                m = if y < m { y } else { m };
            }
        }
        m
    }
}

/// Where `x` first is in `list`.
#[inline]
fn first_at(list: &[i32], x: i32) -> Option<usize> {
    const AT_ONCE: usize = 16;
    let (parts, rest) = list.as_chunks::<AT_ONCE>();
    for (k, part) in parts.iter().enumerate() {
        if part.iter().fold(false, |any, &y| any | (y == x)) {
            return part.iter().position(|&y| y == x).map(|i| AT_ONCE * k + i);
        }
    }
    let i = rest.iter().position(|&y| y == x)?;
    Some(list.len() - rest.len() + i)
}

/// What `MRISsampleDistances` does after its loop with the distances of an ordinary surface: the
/// neighbours a vertex had get their straight distances, and each pair of neighbours the mean of its
/// two distances.
///
/// FreeSurfer goes from vertex to vertex and, for each place `n` of a list, finds the vertex's
/// first place in the neighbour's list and gives both places their mean. A list may hold a neighbour
/// twice (a ring it had and a sample of it), so the order counts, but only among the places of one
/// pair of vertices: no other pair touches them. So each pair is done once, whole ([`Pairs`]).
fn settle(threads: usize, mris: &mut Mris, s: &Walked, nsize: u8) {
    let n = s.pos.len();
    let tops = &mris.vertices_topology.as_ref().expect("checked")[..n];
    let verts = &mut mris.vertices.as_mut().expect("checked")[..n];
    let ps = par::parts(threads, n);
    par::run_parts(&ps, par::cut(verts, &ps), |lo, _, verts| {
        for (k, v) in verts.iter_mut().enumerate() {
            let t = &tops[lo + k];
            let list = &t.v.as_ref().expect("checked")[..t.vtotal_at(nsize) as usize];
            let p = s.pos[lo + k];
            for (o, &w) in v.dist_orig.as_mut().expect("made").iter_mut().zip(list) {
                let q = s.pos[w as usize];
                *o = fdist(p[0] - q[0], p[1] - q[1], p[2] - q[2]);
            }
        }
    });
    mris.vtotalsMightBeTooBig = 1;
    // the pairs within each thread's part of the vertices; those across two parts, in parts that
    // begin in the middle of these; the rest (neighbours half a part from each other)
    let part = |v: usize| ps.partition_point(|&(_, hi)| hi <= v);
    let middle = |k: usize| (ps[k].0 + ps[k].1) / 2;
    let shifted: Vec<(usize, usize)> = (0..ps.len())
        .map(|k| {
            let hi = if k + 1 < ps.len() { middle(k + 1) } else { n };
            (if k == 0 { 0 } else { middle(k) }, hi)
        })
        .collect();
    let second = |v: usize| shifted.partition_point(|&(_, hi)| hi <= v);
    let done = |ps: &[(usize, usize)],
                verts: &mut [Vertex],
                mine: &(dyn Fn(usize, usize) -> bool + Sync)| {
        par::run_parts(ps, par::cut(verts, ps), |lo, hi, verts| {
            let mut pairs = Pairs {
                tops,
                lo,
                verts,
                twice: Vec::new(),
            };
            for v in lo..hi {
                pairs.of(v, &|w| w < hi && mine(v, w));
            }
        });
    };
    done(&ps, verts, &|_, _| true);
    if ps.len() > 1 {
        done(&shifted, verts, &|v, w| part(v) != part(w));
        done(&[(0, n)], verts, &|v, w| {
            part(v) != part(w) && second(v) != second(w)
        });
    }
}

/// The pairs of neighbours among the vertices from `lo` on.
struct Pairs<'a> {
    tops: &'a [VertexTopology],
    lo: usize,
    verts: &'a mut [Vertex],
    /// The present vertex's neighbours of which one of the two lists holds the other twice: the
    /// neighbour and its first place in the vertex's list.
    twice: Vec<(i32, usize)>,
}

impl Pairs<'_> {
    /// The pairs of `v` with the later vertices `mine` names: first what `v`'s turn does to their
    /// distances, then what the other's turn does.
    fn of(&mut self, v: usize, mine: &dyn Fn(usize) -> bool) {
        let list = |v: usize| {
            let t = &self.tops[v];
            &t.v.as_ref().expect("checked")[..t.vtotal as usize]
        };
        let near = list(v);
        if !near.iter().any(|&w| w as usize > v && mine(w as usize)) {
            return;
        }
        self.twice.clear();
        let mut d = self.verts[v - self.lo].dist_orig.take().expect("made");
        for (n, &w) in near.iter().enumerate() {
            let other = w as usize;
            if other < v || !mine(other) {
                continue;
            }
            let theirs = list(other);
            let Some(i) = first_at(theirs, v as i32) else {
                continue;
            };
            let a = &mut self.verts[other - self.lo]
                .dist_orig
                .as_mut()
                .expect("made")[i];
            let mean = (*a + d[n]) * 0.5;
            (*a, d[n]) = (mean, mean);
            let first = first_at(near, w).expect("it is there");
            let again = first < n
                || first_at(&near[n + 1..], w).is_some()
                || first_at(&theirs[i + 1..], v as i32).is_some();
            if again && first == n {
                self.twice.push((w, n));
            }
        }
        for &(w, first) in &self.twice {
            let other = w as usize;
            let theirs = self.verts[other - self.lo]
                .dist_orig
                .as_mut()
                .expect("made");
            for (x, &u) in theirs.iter_mut().zip(list(other)) {
                if u as usize == v {
                    let mean = (d[first] + *x) * 0.5;
                    (d[first], *x) = (mean, mean);
                }
            }
        }
        self.verts[v - self.lo].dist_orig = Some(d);
    }
}

impl Walks {
    fn of(s: &Walked, walkers: &Mutex<Vec<Walker>>, lo: usize, hi: usize) -> Walks {
        let taken = walkers.lock().expect("no walk panics").pop();
        let mut w = taken.unwrap_or_else(|| Walker::new(s.pos.len()));
        let mut out = Walks::default();
        for vno in lo..hi {
            let from = out.verts.len();
            if !w.walk(s, vno, &mut out) {
                out.full = true;
                break;
            }
            out.directions(s, vno, from);
        }
        walkers.lock().expect("no walk panics").push(w);
        out
    }

    /// The directions of the vertices from `from` on.
    fn directions(&mut self, s: &Walked, vno: usize, from: usize) {
        const AT_ONCE: usize = 8;
        let p = s.pos[vno];
        for part in self.verts[from..].chunks(AT_ONCE) {
            let mut v = [[0.0f32; AT_ONCE]; 3];
            for (i, &w) in part.iter().enumerate() {
                let q = s.pos[w as usize];
                for k in 0..3 {
                    v[k][i] = q[k] - p[k];
                }
            }
            let mut l = [0.0f32; AT_ONCE];
            for i in 0..AT_ONCE {
                let x = (v[0][i] * v[0][i] + v[1][i] * v[1][i] + v[2][i] * v[2][i]).sqrt();
                l[i] = if x > SHORT { x } else { f32::NAN };
            }
            for (v, to) in v.iter_mut().zip(&mut self.dir) {
                for i in 0..AT_ONCE {
                    v[i] /= l[i];
                }
                to.extend_from_slice(&v[..part.len()]);
            }
        }
    }
}

/// The random numbers, made some thousand at a time ahead of their use.
struct Numbers {
    ahead: Vec<f32>,
    at: usize,
    /// The generator before `ahead` was made.
    before: OpenRan1,
    now: OpenRan1,
    seed: i64,
    /// The numbers used of the blocks before.
    used: i64,
}

impl Numbers {
    const AHEAD: usize = 4096;

    fn new(g: &Globals) -> Numbers {
        Numbers {
            ahead: vec![0.0; Self::AHEAD],
            at: Self::AHEAD,
            before: g.random.ran1.clone(),
            now: g.random.ran1.clone(),
            seed: g.random.idum,
            used: -(Self::AHEAD as i64),
        }
    }

    /// `OpenRan1`'s next number.
    #[inline(always)]
    fn next(&mut self) -> f32 {
        if self.at >= Self::AHEAD {
            self.make();
        }
        let x = self.ahead[self.at];
        self.at += 1;
        x
    }

    #[cold]
    fn make(&mut self) {
        self.before = self.now.clone();
        self.now.draw_many(self.seed, &mut self.ahead);
        self.used += Self::AHEAD as i64;
        self.at = 0;
    }

    /// The program's generator and its count of numbers as after the numbers used.
    fn leave(mut self, g: &mut Globals) {
        if self.used >= 0 {
            self.before.draw_many(self.seed, &mut self.ahead[..self.at]);
            g.random.ran1 = self.before;
            g.random.nrgcalls += self.used + self.at as i64;
        }
    }
}

/// What the draws know of a ring's vertex: nothing, too close to one taken (at the smallest angle
/// of now), or taken.
const FREE: u8 = 0;
const CLOSE: u8 = 1;
const TAKEN: u8 = 2;

/// The draws' scratch.
#[derive(Default)]
struct Draws {
    state: Vec<u8>,
    /// The directions of the vertices taken from the ring, and their places in it.
    dir: [Vec<f32>; 3],
    taken: Vec<usize>,
    /// The vertex's samples.
    v: Vec<i32>,
    d: Vec<f32>,
}

impl Draws {
    /// The samples of one vertex (its walk is `w`'s rings ending at `ends`, the first starting at
    /// `at`) into `v` and `d`.
    fn vertex(
        &mut self,
        g: &mut Numbers,
        s: &Walked,
        vno: usize,
        w: &Walks,
        mut at: usize,
        ends: &[u32],
    ) {
        self.v.clear();
        self.d.clear();
        for (hop, &end) in (1..).zip(ends) {
            let ring = at..end as usize;
            at = end as usize;
            let asked = s.nbrs[hop];
            if asked <= 0 {
                continue;
            }
            if ring.len() <= asked as usize {
                self.v.extend_from_slice(&w.verts[ring.clone()]);
                self.d.extend_from_slice(&w.d[ring]);
            } else {
                self.ring(g, s, vno, w, ring, asked);
            }
        }
    }

    fn ring(
        &mut self,
        g: &mut Numbers,
        s: &Walked,
        vno: usize,
        w: &Walks,
        ring: std::ops::Range<usize>,
        asked: i32,
    ) {
        let found = ring.len();
        let (verts, dist) = (&w.verts[ring.clone()], &w.d[ring.clone()]);
        let dir = [0, 1, 2].map(|k| &w.dir[k][ring.clone()]);
        self.state.clear();
        self.state.resize(found, FREE);
        self.taken.clear();
        self.dir.iter_mut().for_each(Vec::clear);
        let mut angle =
            MinAngle::new(((0.9f64 * 2.0) * std::f64::consts::PI / f64::from(asked as f32)) as f32);
        let range = found as f64 - 1.0;
        for _ in 0..asked {
            let mut niter = 0usize;
            let i = loop {
                // a taken vertex is drawn again; a close one again too, but counted
                let i = loop {
                    // `nint(randomNumber(0.0, found - 1))`: never below 0
                    let i = (f64::from(g.next()) * range + 0.5) as usize;
                    let state = self.state[i];
                    niter += usize::from(state == CLOSE);
                    if state == FREE || niter > found {
                        break i;
                    }
                };
                let mut done = false;
                if self.state[i] == FREE {
                    done = !self.close(s, vno, verts, &dir, i, &angle);
                    self.state[i] = if done { FREE } else { CLOSE };
                    niter += 1;
                }
                if niter > found {
                    angle = MinAngle::new(angle.angle * 0.75);
                    for x in &mut self.state {
                        *x = if *x == CLOSE { FREE } else { *x };
                    }
                    niter = 0;
                }
                if done || fzero(angle.angle) {
                    break i;
                }
            };
            self.state[i] = TAKEN;
            self.taken.push(i);
            for (to, from) in self.dir.iter_mut().zip(&dir) {
                to.push(from[i]);
            }
            self.v.push(verts[i]);
            self.d.push(dist[i]);
        }
    }

    /// Whether the ring's vertex `i` is closer than the smallest angle to one taken.
    fn close(
        &self,
        s: &Walked,
        vno: usize,
        verts: &[i32],
        dir: &[&[f32]; 3],
        i: usize,
        angle: &MinAngle,
    ) -> bool {
        let [x, y, z] = [0, 1, 2].map(|k| dir[k][i]);
        // the largest cosine; a NaN (a short ray) makes the sum below one
        let (mut most, mut sum) = (f32::NEG_INFINITY, 0.0f32);
        for ((&a, &b), &c) in self.dir[0].iter().zip(&self.dir[1]).zip(&self.dir[2]) {
            let cos = x * a + y * b + z * c;
            most = if cos > most { cos } else { most };
            sum += cos;
        }
        if !sum.is_nan() {
            if f64::from(most - COS_ERROR) > angle.closer {
                return true;
            }
            if f64::from(most + COS_ERROR) < angle.apart {
                return false;
            }
        }
        let ray = |i: usize| {
            let (p, q) = (s.pos[verts[i] as usize], s.pos[vno]);
            Ray::new([p[0] - q[0], p[1] - q[1], p[2] - q[2]])
        };
        let mine = ray(i);
        self.taken.iter().any(|&t| angle.closer(&mine, &ray(t)))
    }
}

/// `MRISsampleDistances`' loop over the vertices, from the first on: how many are done, and the sum
/// of their neighbours in use. 0 done: a surface or a call this is not for. All done: what follows
/// the loop is done too, up to the count of the zero distances.
pub(crate) fn run(
    g: &mut Globals,
    mris: &mut Mris,
    nbrs: &[i32],
    max_nbhd: i32,
    max_possible: i64,
    dist_scale: f32,
) -> (usize, i64) {
    let n = usize::try_from(mris.nvertices).unwrap_or(0);
    let hops = usize::try_from(max_nbhd).unwrap_or(0);
    if g.random.idum == 0 || g.gdiag & DIAG_HEARTBEAT != 0 || g.gdiag_no >= 0 || hops == 0 || n == 0
    {
        return (0, 0);
    }
    let Some((nsize, s)) = Walked::of(mris, nbrs, hops, max_possible, dist_scale) else {
        return (0, 0);
    };
    mris.nsize = nsize as i8;
    let threads = g.threads.clamp(1, MOST_THREADS);
    let walkers = Mutex::new(Vec::new());
    let blocks = n.div_ceil(BLOCK);
    let mut draws = Draws::default();
    let mut numbers = Numbers::new(g);
    let (mut done, mut total) = (0usize, 0i64);
    let short = Short::take(threads, mris, nsize, max_possible as usize);
    let mut short = short.into_iter().enumerate();
    let mut window = Window::default();
    // `false`: the walks ended before the block did
    let mut take = |b: usize, w: Walks| -> bool {
        let mut at = 0;
        for (k, ends) in w.ends.chunks_exact(hops).enumerate() {
            let vno = b * BLOCK + k;
            draws.vertex(&mut numbers, &s, vno, &w, at, ends);
            at = ends[hops - 1] as usize;
            window.list.extend_from_slice(&draws.v);
            window.dist.extend_from_slice(&draws.d);
            window.ends.push(window.list.len());
            done += 1;
        }
        if window.ends.len() == WINDOW || w.full || done == n {
            let (_, short) = short.next().unwrap_or_default();
            total += window.store(threads, mris, &short, nsize, max_possible as usize);
        }
        !w.full
    };
    let block = |b: usize| Walks::of(&s, &walkers, b * BLOCK, ((b + 1) * BLOCK).min(n));
    // the walks on the other threads, each a few blocks ahead of the draws on this one
    let others = (threads - 1).min(blocks - 1);
    if others == 0 {
        for b in 0..blocks {
            if !take(b, block(b)) {
                break;
            }
        }
    } else {
        std::thread::scope(|sc| {
            let from: Vec<Receiver<Walks>> = (0..others)
                .map(|k| {
                    let (to, from) = sync_channel(1);
                    let block = &block;
                    sc.spawn(move || {
                        for b in (k..blocks).step_by(others) {
                            if to.send(block(b)).is_err() {
                                return;
                            }
                        }
                    });
                    from
                })
                .collect();
            for b in 0..blocks {
                // (a thread that panicked closes its channel, and the scope raises its panic)
                let Ok(w) = from[b % others].recv() else {
                    break;
                };
                if !take(b, w) {
                    break;
                }
            }
        });
    }
    numbers.leave(g);
    if done == n {
        settle(threads, mris, &s, nsize);
    } else {
        for (k, s) in short {
            s.give_back(mris, k * WINDOW, 0);
        }
    }
    (done, total)
}

/// The lists some vertices in a row had. All the vertices' lists are given back before the first longer one is
/// made, those of the faces too, which lie between the others: together they leave the allocator room
/// for long lists; lists that grow one by one leave holes nothing fits in (60 MB on a head).
#[derive(Default)]
struct Short {
    faces: Vec<i32>,
    places: Vec<u8>,
    list: Vec<i32>,
    dist: Vec<f32>,
    orig: Vec<f32>,
    /// Where each vertex's faces, their places and its neighbours end in these columns.
    ends: Vec<[usize; 3]>,
    /// How long its three lists of neighbours and distances were.
    lens: Vec<[u32; 3]>,
}

impl Short {
    /// The lists of the surface's vertices, a part for each [`WINDOW`] of them, if every vertex's are to
    /// grow; else nothing is taken.
    fn take(threads: usize, mris: &mut Mris, nsize: u8, max_possible: usize) -> Vec<Short> {
        let n = mris.nvertices as usize;
        let tops = &mut mris.vertices_topology.as_mut().expect("checked")[..n];
        let verts = &mut mris.vertices.as_mut().expect("checked")[..n];
        let grow = tops.iter().zip(&*verts).all(|(t, v)| {
            let had = t.vtotal_at(nsize) as usize;
            let (Some(l), Some(d), Some(o)) = (&t.v, &v.dist, &v.dist_orig) else {
                return false;
            };
            let lens = [l.len(), d.len(), o.len()];
            lens.iter().all(|n| (had..had + max_possible).contains(n))
                && v.dist_capacity as usize == d.len()
                && v.dist_orig_capacity as usize == o.len()
        });
        if !grow {
            return Vec::new();
        }
        // (on the run's threads, whose arenas the lists are in and the new ones will be)
        let windows = n.div_ceil(WINDOW);
        let t = if n < par::MIN_PARALLEL {
            1
        } else {
            threads.min(windows)
        };
        let bound = |k: usize| (k * windows / t * WINDOW).min(n);
        let ps: Vec<_> = (0..t).map(|k| (bound(k), bound(k + 1))).collect();
        let views = par::cut(tops, &ps).into_iter().zip(par::cut(verts, &ps));
        let parts = par::run_parts(&ps, views.collect(), |_, _, (tops, verts)| {
            let windows = tops.chunks_mut(WINDOW).zip(verts.chunks_mut(WINDOW));
            windows
                .map(|(t, v)| Short::of(t, v, nsize))
                .collect::<Vec<_>>()
        });
        parts.into_iter().flatten().collect()
    }

    fn of(tops: &mut [VertexTopology], verts: &mut [Vertex], nsize: u8) -> Short {
        let mut s = Short::default();
        for (t, v) in tops.iter_mut().zip(verts) {
            let had = t.vtotal_at(nsize) as usize;
            if let Some(f) = &mut t.f {
                s.faces.extend_from_slice(f);
                f.resize(0, 0);
            }
            if let Some(n) = &mut t.n {
                s.places.extend_from_slice(n);
                n.resize(0, 0);
            }
            let mut lens = [0; 3];
            if let (Some(l), Some(d), Some(o)) = (&mut t.v, &mut v.dist, &mut v.dist_orig) {
                lens = [l.len(), d.len(), o.len()].map(|n| n as u32);
                s.list.extend_from_slice(&l[..had]);
                s.dist.extend_from_slice(&d[..had]);
                s.orig.extend_from_slice(&o[..had]);
                l.resize(0, 0);
                d.resize(0, 0.0);
                o.resize(0, 0.0);
            }
            s.ends.push([s.faces.len(), s.places.len(), s.list.len()]);
            s.lens.push(lens);
        }
        s
    }

    /// The `k`-th vertex's lists of faces made again; what its neighbours' and its distances' begin with.
    fn faces(&self, k: usize, t: &mut VertexTopology) -> (&[i32], &[f32], &[f32]) {
        let from = k.checked_sub(1).map_or([0; 3], |k| self.ends[k]);
        let to = self.ends[k];
        if let Some(f) = &mut t.f {
            *f = ThinList::from_slice(&self.faces[from[0]..to[0]]);
        }
        if let Some(n) = &mut t.n {
            *n = ThinList::from_slice(&self.places[from[1]..to[1]]);
        }
        let e = from[2]..to[2];
        (&self.list[e.clone()], &self.dist[e.clone()], &self.orig[e])
    }

    /// The lists from the `from`-th vertex on as they were (what lay behind the neighbours in use
    /// aside: nothing reads it); the first vertex is `first`.
    fn give_back(&self, mris: &mut Mris, first: usize, from: usize) {
        let tops = mris.vertices_topology.as_mut().expect("checked");
        let verts = mris.vertices.as_mut().expect("checked");
        for k in from..self.ends.len() {
            let (t, v) = (&mut tops[first + k], &mut verts[first + k]);
            let (list, dist, orig) = self.faces(k, t);
            let [l, d, o] = self.lens[k].map(|n| n as usize);
            t.v = Some(padded(list, l));
            v.dist = Some(padded(dist, d));
            v.dist_orig = Some(padded(orig, o));
        }
    }
}

/// A list of `len` that begins with `with`, the rest 0.
fn padded<T: Copy + Default>(with: &[T], len: usize) -> ThinList<T> {
    let mut l = ThinList::new();
    l.resize(len, T::default());
    l[..with.len()].copy_from_slice(with);
    l
}

/// The samples of the vertices from `first` on, waiting to be stored.
#[derive(Default)]
struct Window {
    first: usize,
    list: Vec<i32>,
    dist: Vec<f32>,
    ends: Vec<usize>,
}

/// One thread's part of a window's vertices: their records, and the surface's room for distances.
type Part<'a> = (
    (&'a mut [VertexTopology], &'a mut [Vertex]),
    (Option<&'a mut [Room]>, Option<&'a mut [Room]>),
);
type Room = Option<ThinList<f32>>;

impl Window {
    /// The samples into the vertices' lists; how many neighbours those then have. The window goes on behind.
    fn store(
        &mut self,
        threads: usize,
        mris: &mut Mris,
        short: &Short,
        nsize: u8,
        max_possible: usize,
    ) -> i64 {
        let (first, n) = (self.first, self.ends.len());
        // every third window's lists are made on the calling thread, whose arena has as much room to
        // spare after the read (40 MB on a head) as such lists take; the others on the run's threads
        let here = n < WINDOW / 8 || (first / WINDOW).is_multiple_of(3);
        let t = if here { 1 } else { threads };
        let ps: Vec<_> = (0..t).map(|k| (k * n / t, (k + 1) * n / t)).collect();
        let here = first..first + n;
        let rooms = |s| rooms(s, here.clone(), &ps);
        let items: Vec<Part<'_>> = {
            let tops = &mut mris.vertices_topology.as_mut().expect("checked")[here.clone()];
            let verts = &mut mris.vertices.as_mut().expect("checked")[here.clone()];
            let records = par::cut(tops, &ps).into_iter().zip(par::cut(verts, &ps));
            let slots = rooms(mris.dist_storage.as_mut());
            let slots = slots
                .into_iter()
                .zip(rooms(mris.dist_orig_storage.as_mut()));
            records.zip(slots).collect()
        };
        let sums = par::run_parts(&ps, items, |lo, _, ((tops, verts), (mut a, mut b))| {
            let (mut total, mut flags) = (0i64, 0i8);
            for (k, (t, v)) in tops.iter_mut().zip(verts).enumerate() {
                let slots = (
                    a.as_mut().and_then(|s| s.get_mut(k)),
                    b.as_mut().and_then(|s| s.get_mut(k)),
                );
                let k = lo + k;
                let samples = k.checked_sub(1).map_or(0, |k| self.ends[k])..self.ends[k];
                let samples = (&self.list[samples.clone()], &self.dist[samples]);
                let (list, dist, orig) = if short.ends.is_empty() {
                    (&[][..], &[][..], &[][..])
                } else {
                    short.faces(k, t)
                };
                flags |= keep(t, v, slots, nsize, max_possible, samples);
                total += i64::from(t.vtotal);
                t.v.as_mut().expect("made")[..list.len()].copy_from_slice(list);
                v.dist.as_mut().expect("made")[..list.len()].copy_from_slice(dist);
                v.dist_orig.as_mut().expect("made")[..list.len()].copy_from_slice(orig);
            }
            (total, flags)
        });
        // (a walk that ended the block: the window's other vertices have their lists back)
        short.give_back(mris, first, n);
        self.first += n;
        self.list.clear();
        self.dist.clear();
        self.ends.clear();
        for (_, flags) in &sums {
            mris.dist_alloced_flags |= flags;
        }
        sums.iter().map(|s| s.0).sum()
    }
}

/// The parts of the surface's room for these vertices' distances, if it has any.
fn rooms<'a>(
    s: Option<&'a mut Vec<Room>>,
    here: std::ops::Range<usize>,
    ps: &[(usize, usize)],
) -> Vec<Option<&'a mut [Room]>> {
    match s.and_then(|s| s.get_mut(here)) {
        Some(s) => par::cut(s, ps).into_iter().map(Some).collect(),
        None => ps.iter().map(|_| None).collect(),
    }
}

/// The vertex's lists with its samples: `MRIS_setNsizeCur`, the lists' room, the neighbours and
/// original distances (those of the neighbours it had, FreeSurfer computes after the loop). The
/// surface's flags this sets.
fn keep(
    t: &mut VertexTopology,
    v: &mut Vertex,
    slots: (Option<&mut Room>, Option<&mut Room>),
    nsize: u8,
    max_possible: usize,
    (list, dist): (&[i32], &[f32]),
) -> i8 {
    let had = t.vtotal_at(nsize);
    t.vtotal = had;
    t.nsizeCur = nsize;
    let had = had as usize;
    let room = had + max_possible;
    let l = t.v.get_or_insert_default();
    l.resize(room, 0);
    l[had..had + list.len()].copy_from_slice(list);
    l[had + list.len()..].fill(0);
    let needed = topology::vsize_of(t).max(room as i32);
    let mut flags = i8::from(change_parts(v, slots.0, false, had as i32, needed));
    let old = v.dist_orig_capacity;
    flags |= i8::from(change_parts(v, slots.1, true, old, needed)) << 1;
    v.dist.as_mut().expect("made")[had..room].fill(0.0);
    let d = v.dist_orig.as_mut().expect("made");
    d[had..had + dist.len()].copy_from_slice(dist);
    d[had + dist.len()..room].fill(0.0);
    t.vtotal = (had + list.len()) as i16;
    flags
}

impl<'a> Walked<'a> {
    /// The columns, and the vertices' one largest neighbourhood; `None`: a ripped or marked vertex,
    /// one with a `d` already or a coordinate too large, vertices of different neighbourhoods, a
    /// neighbour that does not know the vertex, more neighbours than a vertex can count.
    fn of(
        mris: &Mris,
        nbrs: &'a [i32],
        max_nbhd: usize,
        max_possible: i64,
        dist_scale: f32,
    ) -> Option<(u8, Walked<'a>)> {
        let n = usize::try_from(mris.nvertices).ok()?;
        let verts = mris.vertices.as_ref()?.get(..n)?;
        let tops = mris.vertices_topology.as_ref()?.get(..n)?;
        let nsize = tops.first()?.nsizeMax;
        if !(1..=3).contains(&nsize) {
            return None;
        }
        for (v, t) in tops.iter().enumerate() {
            let had = t.vtotal_at(nsize);
            // (a list with the vertex itself, or with what is no vertex, is not for here either)
            let fits = t.v.as_ref().is_some_and(|l| {
                l.get(..had.max(0) as usize).is_some_and(|l| {
                    l.iter()
                        .all(|&w| w as usize != v && usize::try_from(w).is_ok_and(|w| w < n))
                })
            });
            if t.nsizeMax != nsize
                || had < 0
                || i64::from(had) + max_possible == 0
                || !fits
                || i64::from(had) + max_possible > i64::from(i16::MAX)
            {
                return None;
            }
        }
        let mut pos = Vec::with_capacity(n);
        for v in verts {
            let p = [v.x, v.y, v.z];
            if v.ripflag != 0 || v.marked != 0 || v.d != 0.0 || !p.iter().all(|c| c.abs() <= FAR) {
                return None;
            }
            pos.push(p);
        }
        let ring = Ring::of(mris)?;
        for v in 0..n {
            for &w in ring.list(v) {
                let w = usize::try_from(w).ok().filter(|&w| w < n)?;
                if !ring.list(w).contains(&(v as i32)) {
                    return None;
                }
            }
        }
        let mut s = Walked {
            pos,
            ring,
            scale: dist_scale,
            rows: Vec::new(),
            nbrs,
            max_nbhd,
        };
        s.rows = (0..n)
            .map(|v| {
                let mut r = Row {
                    to: [v as i32; ROW],
                    scaled: [f32::INFINITY; ROW],
                };
                for (k, &w) in s.ring.list(v).iter().take(ROW).enumerate() {
                    (r.to[k], r.scaled[k]) = (w, s.len(v, w as usize) / dist_scale);
                }
                r
            })
            .collect();
        Some((nsize, s))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use larmorx_core::defects::UpstreamDefects;
    use larmorx_freesurfer_core::random::set_random_seed;

    /// A ring of `n` vertices around two poles, its lists made by hand.
    fn double_pyramid(n: i32) -> Mris {
        let mut m = Mris {
            nvertices: n + 2,
            ..Mris::default()
        };
        let mut lists: Vec<Vec<i32>> = (0..n)
            .map(|i| vec![(i + 1) % n, (i + n - 1) % n, n, n + 1])
            .collect();
        lists.extend([(0..n).collect(), (0..n).rev().collect()]);
        m.vertices = Some(
            (0..n + 2)
                .map(|i| Vertex {
                    x: (i * i % 17) as f32,
                    y: (i % 5) as f32,
                    z: i as f32 / 4.0,
                    ..Vertex::default()
                })
                .collect(),
        );
        m.vertices_topology = Some(
            lists
                .iter()
                .map(|l| VertexTopology {
                    v: Some(ThinList::from_slice(l)),
                    vnum: l.len() as i16,
                    nsizeMax: 1,
                    ..VertexTopology::default()
                })
                .collect(),
        );
        m.dist_storage = Some(vec![None; n as usize + 2]);
        m.dist_orig_storage = Some(vec![None; n as usize + 2]);
        m
    }

    /// The tests of `tests/samp_fast.rs` mean something only while the surfaces they are for are
    /// sampled here: an ordinary one is, whole; without a seed, with a ripped vertex or with a
    /// diagnostic vertex none is.
    #[test]
    fn an_ordinary_surface_is_sampled_here() {
        let nbrs = [0, 3, 3];
        let done = |seed: i64, rip: bool, diag: i32| {
            let mut g = Globals::new(UpstreamDefects::Reproduce);
            if seed != 0 {
                set_random_seed(&mut g, seed);
            }
            g.gdiag_no = diag;
            let mut m = double_pyramid(12);
            m.vertices.as_mut().expect("made")[3].ripflag = i8::from(rip);
            run(&mut g, &mut m, &nbrs, 2, 6, 1.09)
        };
        // three of its neighbours and three of the others (each pole only the other one)
        assert_eq!(done(1234, false, -1), (14, 12 * (4 + 6) + 2 * (12 + 4)));
        assert_eq!(done(0, false, -1), (0, 0));
        assert_eq!(done(1234, true, -1), (0, 0));
        assert_eq!(done(1234, false, 5), (0, 0));
    }

    #[test]
    fn the_first_place_is_found() {
        let list: Vec<i32> = (0..70).map(|i| i % 41).collect();
        for n in [0, 1, 15, 16, 17, 40, 70] {
            for x in 0..45 {
                let expected = list[..n].iter().position(|&y| y == x);
                assert_eq!(first_at(&list[..n], x), expected);
            }
        }
    }
}
