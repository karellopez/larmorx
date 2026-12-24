// SPDX-License-Identifier: Apache-2.0
//! One step of the vertices, one after the other, no face through another (`specs/freesurfer-mris-place-surface.md` §8.6).
//!
//! FreeSurfer keeps a table of the faces by the voxels they pass, takes a vertex's faces out, tests each at the vertex's new place against
//! the faces of the voxels it passes there, and lists them again. The answer is needed for every vertex, but nearly always it is "nothing
//! in the way": so what could be in the way is found first, for all faces at once ([`Closeby`]), from how far each vertex may go in this
//! step. What is left (a face in five has one such neighbour) is tested in FreeSurfer's way; and only two faces that do meet are asked
//! whether FreeSurfer's table would have shown one to the other ([`Tries::share_a_voxel`]).
//!
//! Nothing is missed: [`VERGE`] and [`is_tiny`] say why.

// (the lanes' loops go by the lanes' numbers: that is what the compiler makes one operation of)
#![allow(clippy::needless_range_loop)]

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};

use larmorx_core::wide::{self, Kernel};
use larmorx_fs_surf::closeby::{Bounds, Closeby, Pair};
use larmorx_fs_surf::crossing::{
    Plane, TINY, Triangle, VERGE, Voxel, around, corners, is_tiny, share_a_corner, triangle_meets,
    voxels_of, whole_voxels as whole,
};
use larmorx_fs_surf::lanes::{LANES, Many, Number, Triple, cross, less};
use larmorx_fs_surf::shape::{Four, Shape};
use larmorx_fs_surf::threads::{each, pieces};

mod plain;

/// The longest move of a vertex in one step, mm.
const LONGEST: f32 = 0.3;
/// The parts of the surface's box, per axis, whose insides do not see each other.
const PARTS: usize = 4;

/// The tries of one step of the surface: FreeSurfer's table of the faces is filled once for all of them, so a second try finds some faces
/// where the first one had put them (FS-1862; the finished surfaces hang on it).
#[derive(Default)]
pub(crate) struct Tries {
    start: Vec<Four>,
    done: Vec<Try>,
    /// Each vertex's turn in the try under way; the last number for those that stay.
    turn: Vec<u32>,
    /// Closer than this two vertices do not come nearer.
    touching: f32,
    /// FreeSurfer's way with the turns after a vertex turned away from its part (FS-1861).
    lost: bool,
    /// Such a vertex was met.
    away: bool,
    /// A face was not seen in the way, since the table had it where a try taken back had put it.
    unseen: AtomicBool,
}

struct Try {
    turn: Vec<u32>,
    end: Vec<Four>,
}

const NEVER: u32 = u32::MAX;

impl Tries {
    /// For a surface on a volume whose three voxel sizes make `across` mm together.
    pub fn new(across: f64, lost: bool) -> Tries {
        Tries {
            lost,
            touching: (0.01 * across / 3.0).max(0.01) as f32,
            ..Tries::default()
        }
    }

    /// Where the vertices were when the last step began.
    pub fn into_start(self) -> Vec<Four> {
        self.start
    }

    /// A new step from where the surface is.
    pub fn begin(&mut self, s: &Shape) {
        self.start.clone_from(&s.at);
        self.done.clear();
    }

    /// The try just made is taken back: the vertices return to where they were.
    pub fn take_back(&mut self, s: &mut Shape) {
        self.done.push(Try {
            turn: std::mem::take(&mut self.turn),
            end: s.at.clone(),
        });
        s.place(self.start.clone());
    }

    /// The voxels FreeSurfer's table lists face `f` in when vertex `now` has its turn; `t`: the face where it is now.
    fn voxels(&self, f: &[u32; 3], t: &Triangle, now: u32, list: &mut Vec<Voxel>) {
        if self.done.is_empty() {
            voxels_of(t, list);
            return;
        }
        let mut old = Vec::new();
        let mut moved = |list: &mut Vec<Voxel>, turn: &[u32], before: u32, end: &Triangle| {
            let mut at = corners(&self.start, f);
            let mut order = [0, 1, 2];
            order.sort_unstable_by_key(|&k| turn[f[k] as usize]);
            for k in order {
                if turn[f[k] as usize] >= before {
                    break;
                }
                // taken out where it lies, listed where it comes to lie
                voxels_of(&at, &mut old);
                list.retain(|v| !old.contains(v));
                at[k] = end[k];
                voxels_of(&at, &mut old);
                for v in &old {
                    if !list.contains(v) {
                        list.push(*v);
                    }
                }
            }
        };
        voxels_of(&corners(&self.start, f), list);
        for t in &self.done {
            moved(list, &t.turn, NEVER, &corners(&t.end, f));
        }
        moved(list, &self.turn, self.turn[now as usize], t);
    }

    /// Whether the table shows face `g`, now at `u`, to a face at `t` that vertex `now` moves.
    fn share_a_voxel(&self, t: &Triangle, g: &[u32; 3], u: &Triangle, now: u32) -> bool {
        let (mut a, mut b) = (Vec::new(), Vec::new());
        voxels_of(t, &mut a);
        self.voxels(g, u, now, &mut b);
        let shown = a.iter().any(|v| b.contains(v));
        if !shown && !self.done.is_empty() {
            voxels_of(u, &mut b);
            if a.iter().any(|v| b.contains(v)) {
                self.unseen.store(true, Relaxed);
            }
        }
        shown
    }

    /// Whether a vertex was turned away from its part (FS-1861).
    pub fn is_away(&self) -> bool {
        self.away
    }

    /// Whether two faces were moved through each other for that reason (FS-1862).
    pub fn is_blind(&self) -> bool {
        self.unseen.load(Relaxed)
    }

    /// A tiny face's whole voxels, wherever the table may list it: around `b`, its box in this try.
    fn whole_voxels(&self, f: &[u32; 3], b: Bounds) -> Bounds {
        let mut b = b.and(&around(&corners(&self.start, f)));
        for t in &self.done {
            // (a try moves its corners one by one)
            b = b.and(&around(&corners(&t.end, f)));
        }
        whole(b)
    }
}

/// The vertices' steps: `dt` times their pull, none longer than [`LONGEST`]; the fourth number is the step's length.
fn steps(pull: &[Four], dt: f32, threads: usize) -> Vec<Four> {
    let mut o = vec![[0f32; 4]; pull.len()];
    each(threads, pieces(&mut o, 8192), |(first, to)| {
        for (o, d) in to.iter_mut().zip(&pull[first..]) {
            let e = [dt * d[0], dt * d[1], dt * d[2]];
            let long = f64::from(((e[0] * e[0] + e[1] * e[1]) + e[2] * e[2]).sqrt());
            let by = f64::from(LONGEST) / long;
            let cut = long > f64::from(LONGEST);
            *o = [0, 1, 2, 3].map(|k| match k {
                3 => long.min(f64::from(LONGEST)) as f32,
                k if cut => (f64::from(e[k]) * by) as f32,
                k => e[k],
            });
        }
    });
    o
}

/// The box between a vertex's place and where its step ends.
#[inline(always)]
fn way(p: &Four, o: &Four) -> Bounds {
    let q: [f32; 3] = std::array::from_fn(|k| p[k] + o[k]);
    Bounds {
        low: std::array::from_fn(|k| p[k].min(q[k])),
        high: std::array::from_fn(|k| p[k].max(q[k])),
    }
}

/// The vertices that may find a neighbour closer than `touching` when their turn comes. A neighbour is then where it was or where its step
/// ends, unless it is such a vertex itself, whose step may be turned aside.
fn tight(s: &Shape, step: &[Four], touching: f32) -> Vec<bool> {
    let far = |v: usize, q: [f32; 3]| {
        let p = &s.at[v];
        let e = [q[0] - p[0], q[1] - p[1], q[2] - p[2]];
        (e[0] * e[0] + e[1] * e[1] + e[2] * e[2]).sqrt()
    };
    let near = touching + 1e-3;
    let mut tight = vec![false; step.len()];
    each(s.threads, pieces(&mut tight, 4096), |(first, tight)| {
        for (i, tight) in tight.iter_mut().enumerate() {
            let v = first + i;
            *tight = !s.is_ripped(v)
                && s.rings.within(v, 1).iter().any(|&w| {
                    let (q, o) = (&s.at[w as usize], &step[w as usize]);
                    far(v, [q[0], q[1], q[2]]) <= near
                        || far(v, [q[0] + o[0], q[1] + o[1], q[2] + o[2]]) <= near
                });
        }
    });
    let mut open: Vec<u32> = (0..step.len() as u32)
        .filter(|&v| tight[v as usize])
        .collect();
    while let Some(w) = open.pop() {
        let q = s.at[w as usize];
        for &v in s.rings.within(w as usize, 1) {
            let u = v as usize;
            if !tight[u]
                && !s.is_ripped(u)
                && far(u, [q[0], q[1], q[2]]) <= near + step[w as usize][3]
            {
                tight[u] = true;
                open.push(v);
            }
        }
    }
    tight
}

/// The order of the moves: part by part the vertices that see none of another part's, then the others, each list by number. The verge
/// grows with the distance `touching`, so with the volume's voxels (observed: 1.3 mm).
fn order(s: &Shape, ways: &[Bounds], touching: f32) -> (plain::Parts, Vec<Vec<u32>>) {
    let all = ways.iter().fold(Bounds::NONE, |a, b| a.and(b));
    let long: [f32; 3] = std::array::from_fn(|k| (all.high[k] - all.low[k]) / PARTS as f32);
    let verge = long.map(|l| (f64::from(l) * 0.02) as f32 + touching);
    const NONE: u8 = 255;
    // the part a vertex stays in with its verge. A face's lowest and highest corners lie in one part when its vertices' do: the part of a
    // coordinate never falls as the coordinate grows
    let mut of = vec![NONE; s.vertices()];
    each(s.threads, pieces(&mut of, 8192), |(first, of)| {
        for (to, b) in of.iter_mut().zip(&ways[first..]) {
            let mut at = 0;
            let mut whole = true;
            for k in 0..3 {
                let side = |c: f32| {
                    let c = (c - all.low[k]) / long[k];
                    (c as i32).clamp(0, PARTS as i32 - 1) as u8
                };
                let (a, b) = (side(b.low[k] - verge[k]), side(b.high[k] + verge[k]));
                whole &= a == b;
                at = at * PARTS as u8 + a;
            }
            *to = if whole { at } else { NONE };
        }
    });
    let mut free = vec![true; s.vertices()];
    for f in s.mesh.faces() {
        let [a, b, c] = f.map(|v| of[v as usize]);
        if a == NONE || a != b || a != c {
            for &v in f {
                free[v as usize] = false;
            }
        }
    }
    let cells = PARTS * PARTS * PARTS;
    let mut lists: Vec<Vec<u32>> = vec![Vec::new(); cells + 1];
    for (v, (&c, &free)) in of.iter().zip(&free).enumerate() {
        if !s.is_ripped(v) {
            lists[if free {
                usize::from(c).min(cells)
            } else {
                cells
            }]
            .push(v as u32);
        }
    }
    let parts = plain::Parts {
        low: all.low,
        long,
        verge,
    };
    (parts, lists)
}

/// For each face, the faces that could be in its way.
struct Ahead {
    start: Vec<u32>,
    items: Vec<u32>,
}

impl Ahead {
    fn new(faces: usize, pairs: &[Vec<Pair>]) -> Ahead {
        let mut start = vec![0u32; faces + 2];
        for [f, g] in pairs.iter().flatten() {
            start[*f as usize + 2] += 1;
            start[*g as usize + 2] += 1;
        }
        for i in 2..start.len() {
            start[i] += start[i - 1];
        }
        let mut items = vec![0u32; start[start.len() - 1] as usize];
        for &[f, g] in pairs.iter().flatten() {
            for (f, g) in [(f, g), (g, f)] {
                let to = &mut start[f as usize + 1];
                items[*to as usize] = g;
                *to += 1;
            }
        }
        start.pop();
        Ahead { start, items }
    }

    #[inline(always)]
    fn of(&self, f: usize) -> &[u32] {
        &self.items[self.start[f] as usize..self.start[f + 1] as usize]
    }
}

/// A vertex's place and its step, each with a fourth number: 0, and how far the vertex may end from there (for a step that may be turned
/// aside, whose own numbers are then 0).
type Way = [Four; 2];

/// Pairs of faces between which no plane stands for the whole step, wherever each corner is on its way.
struct NotApart<'a> {
    pairs: &'a [Pair],
    faces: &'a [[u32; 3]],
    ways: &'a [Way],
    tiny: &'a [bool],
    to: &'a mut Vec<Pair>,
}

const NOTHING: Triple<Many> = [Many([0.0; LANES]); 3];

#[inline(always)]
fn dot(a: &Triple<Many>, b: &Triple<Many>) -> Many {
    a[0].mul(b[0]).add(a[1].mul(b[1])).add(a[2].mul(b[2]))
}

/// The corners of up to sixteen things of `N` vertices: their places, their steps, and what the steps may add.
#[inline(always)]
fn gather<const N: usize>(
    ways: &[Way],
    corners: impl Iterator<Item = [u32; N]>,
) -> ([Triple<Many>; N], [Triple<Many>; N], [Many; N]) {
    let (mut at, mut by, mut more) = ([NOTHING; N], [NOTHING; N], [NOTHING[0]; N]);
    for (l, corners) in corners.enumerate().take(LANES) {
        for c in 0..N {
            let [p, o] = &ways[corners[c] as usize];
            for k in 0..3 {
                at[c][k].0[l] = p[k];
                by[c][k].0[l] = o[k];
            }
            more[c].0[l] = o[3];
        }
    }
    (at, by, more)
}

/// Which faces cannot lose their area in this step, whichever of their corners have moved.
struct KeepArea<'a> {
    faces: &'a [[u32; 3]],
    ways: &'a [Way],
    to: &'a mut [bool],
}

impl Kernel for KeepArea<'_> {
    type Out = ();
    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        for (faces, to) in self.faces.chunks(LANES).zip(self.to.chunks_mut(LANES)) {
            let (at, by, more) = gather::<3>(self.ways, faces.iter().copied());
            let end: [Triple<Many>; 3] = [0, 1, 2].map(|c| add(&at[c], &by[c]));
            let mut least = [f32::INFINITY; LANES];
            for which in 0..8usize {
                let p = |c: usize| if (which >> c) & 1 == 1 { end[c] } else { at[c] };
                let n = cross(less(p(1), p(0)), less(p(2), p(0)));
                let square = dot(&n, &n);
                for l in 0..LANES {
                    least[l] = if square.0[l] < least[l] {
                        square.0[l]
                    } else {
                        least[l]
                    };
                }
            }
            // (of a corner that may be turned aside nothing is known; with room for the rounding of single precision)
            let aside = more[0].add(more[1]).add(more[2]);
            for (l, to) in to.iter_mut().enumerate() {
                *to = least[l] > (4.0 * TINY * TINY) as f32 && aside.0[l] == 0.0;
            }
        }
    }
}

#[inline(always)]
fn add(a: &Triple<Many>, b: &Triple<Many>) -> Triple<Many> {
    [a[0].add(b[0]), a[1].add(b[1]), a[2].add(b[2])]
}

impl Kernel for NotApart<'_> {
    type Out = ();
    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        for pairs in self.pairs.chunks(LANES) {
            let corners = pairs.iter().map(|[f, g]| {
                let (f, g) = (&self.faces[*f as usize], &self.faces[*g as usize]);
                [f[0], f[1], f[2], g[0], g[1], g[2]]
            });
            let (mut at, by, more) = gather::<6>(self.ways, corners);
            let origin = at[0];
            for p in &mut at {
                *p = less(*p, origin);
            }
            let mut open = [true; LANES];
            let sides = |c: usize| {
                let e = [
                    less(at[c + 1], at[c]),
                    less(at[c + 2], at[c + 1]),
                    less(at[c], at[c + 2]),
                ];
                (e, cross(e[0], e[1]))
            };
            let ((ea, na), (eb, nb)) = (sides(0), sides(3));
            let directions = [
                na,
                nb,
                cross(ea[0], na),
                cross(ea[1], na),
                cross(ea[2], na),
                cross(eb[0], nb),
                cross(eb[1], nb),
                cross(eb[2], nb),
            ];
            for n in &directions {
                let long = dot(n, n).sqrt();
                let mut low = [[f32::INFINITY; LANES]; 2];
                let mut high = [[f32::NEG_INFINITY; LANES]; 2];
                for c in 0..6 {
                    let (p, o) = (dot(n, &at[c]).0, dot(n, &by[c]).0);
                    let r = more[c].mul(long).0;
                    let (low, high) = (&mut low[c / 3], &mut high[c / 3]);
                    for l in 0..LANES {
                        let a = p[l] + if o[l] < 0.0 { o[l] } else { 0.0 } - r[l];
                        let b = p[l] + if o[l] > 0.0 { o[l] } else { 0.0 } + r[l];
                        low[l] = if a < low[l] { a } else { low[l] };
                        high[l] = if b > high[l] { b } else { high[l] };
                    }
                }
                for l in 0..LANES {
                    let room = VERGE * long.0[l];
                    // (a direction that is none separates nothing)
                    let apart = (low[1][l] - high[0][l] > room) | (low[0][l] - high[1][l] > room);
                    open[l] &= !apart;
                }
            }
            for (l, p) in pairs.iter().enumerate() {
                if open[l] || self.tiny[p[0] as usize] || self.tiny[p[1] as usize] {
                    self.to.push(*p);
                }
            }
        }
    }
}

/// The vertices' places while they move, seen by every thread.
struct Places(Vec<[AtomicU32; 3]>);

impl Places {
    #[inline(always)]
    fn get(&self, v: u32) -> [f32; 3] {
        let p = &self.0[v as usize];
        [0, 1, 2].map(|k| f32::from_bits(p[k].load(Relaxed)))
    }

    fn set(&self, v: u32, p: [f32; 3]) {
        for (to, c) in self.0[v as usize].iter().zip(p) {
            to.store(c.to_bits(), Relaxed);
        }
    }

    #[inline(always)]
    fn corners(&self, f: &[u32; 3]) -> Triangle {
        f.map(|v| self.get(v).map(f64::from))
    }
}

/// Everything a turn looks at.
struct Turn<'a> {
    s: &'a Shape,
    places: &'a Places,
    step: &'a [Four],
    ahead: &'a Ahead,
    close: &'a Closeby,
    tries: &'a Tries,
    /// The faces of nearly no area at the step's start: all that share a voxel with them are ahead of them.
    tiny: &'a [bool],
    /// The vertices with a neighbour that may come too near.
    tight: &'a [bool],
    /// The vertices none of whose faces has anything ahead or can lose its area.
    open: &'a [bool],
    /// Longer than any side of a face in this step, mm.
    reach: f32,
    /// Each face's box for the whole step.
    boxes: &'a [Bounds],
    parts: &'a plain::Parts,
    /// The first turn of a vertex of no part.
    border: u32,
    /// A vertex was turned away from its part: the step is made again in the plain way.
    is_away: &'a AtomicBool,
}

/// The faces that lost their area in this step, each with the whole voxels it can come into.
#[derive(Default)]
struct Shrunk {
    faces: Vec<(u32, Bounds)>,
    /// The blocks of space from where a vertex has a face that may come into one of them, a bit each.
    blocks: Vec<u64>,
}

/// Blocks of 4 mm, 128 to an axis, the origin in the middle; what is further out counts to the last.
fn block(c: f32) -> usize {
    (c * 0.25 + 64.0).clamp(0.0, 127.0) as usize
}

impl Shrunk {
    /// One more; `reach`: no side of a face is longer in this step.
    fn add(&mut self, f: u32, b: Bounds, reach: f32) {
        self.blocks.resize(128 * 128 * 2, 0);
        self.faces.push((f, b));
        let b = b.grown(reach);
        for x in block(b.low[0])..=block(b.high[0]) {
            for y in block(b.low[1])..=block(b.high[1]) {
                for z in block(b.low[2])..=block(b.high[2]) {
                    self.blocks[(x * 128 + y) * 2 + z / 64] |= 1 << (z % 64);
                }
            }
        }
    }

    /// Whether a vertex may have a face that comes into one's voxels.
    #[inline(always)]
    fn may_reach(&self, p: &[f32; 3]) -> bool {
        if self.faces.is_empty() {
            return false;
        }
        let [x, y, z] = p.map(block);
        self.blocks[(x * 128 + y) * 2 + z / 64] >> (z % 64) & 1 != 0
    }

    fn meet<'a>(&'a self, b: &'a Bounds) -> impl Iterator<Item = u32> + 'a {
        let near = self.faces.iter().filter(move |(_, c)| c.meets(b));
        near.map(|(f, _)| *f)
    }
}

/// What a turn did: the step made, and whether a face was in the way.
type Made = ([f32; 3], bool);

impl Turn<'_> {
    /// Moves vertex `v`; `shrunk`: the faces that lost their area in this step.
    fn take(&self, v: u32, shrunk: &mut Shrunk) -> Made {
        let p = self.places.get(v);
        let o = &self.step[v as usize];
        let mut d = [o[0], o[1], o[2]];
        let star = self.s.mesh.corners().of(v as usize);
        let alone = !shrunk.may_reach(&p) || {
            let all = star
                .iter()
                .fold(Bounds::NONE, |b, c| b.and(&self.boxes[c.face()]));
            shrunk.meet(&all).next().is_none()
        };
        if self.open[v as usize] && alone {
            self.places.set(v, [p[0] + d[0], p[1] + d[1], p[2] + d[2]]);
            return (d, false);
        }
        let faces = self.s.mesh.faces();
        if self.tight[v as usize] {
            for &w in self.s.rings.within(v as usize, 1) {
                let q = self.places.get(w);
                let e = [q[0] - p[0], q[1] - p[1], q[2] - p[2]];
                let far = ((e[0] * e[0] + e[1] * e[1]) + e[2] * e[2]).sqrt();
                if far <= self.tries.touching {
                    let e = if far > 0.0 { e.map(|c| c / far) } else { e };
                    let c = (e[0] * d[0] + e[1] * d[1]) + e[2] * d[2];
                    if c > 0.0 {
                        for k in 0..3 {
                            d[k] -= c * e[k];
                        }
                        let end = [p[0] + d[0], p[1] + d[1], p[2] + d[2]];
                        let (from, to) = (self.parts.part(&p), self.parts.part(&end));
                        if self.tries.turn[v as usize] < self.border && from != to {
                            self.is_away.store(true, Relaxed);
                        }
                    }
                }
            }
        }
        let q = [p[0] + d[0], p[1] + d[1], p[2] + d[2]];
        let moved = |f: usize, to: [f32; 3]| {
            faces[f].map(|w| if w == v { to } else { self.places.get(w) }.map(f64::from))
        };
        let blocked = star.iter().any(|c| {
            let f = c.face();
            let t = moved(f, q);
            self.meets(f, &t, v, if alone { None } else { Some(&*shrunk) })
        });
        if blocked {
            return ([0.0; 3], true);
        }
        self.places.set(v, q);
        for c in star {
            let f = c.face();
            let t = moved(f, q);
            let known = |f: u32| shrunk.faces.iter().any(|(g, _)| *g == f);
            if !self.tiny[f] && is_tiny(&t) && !known(f as u32) {
                let b = self.tries.whole_voxels(&faces[f], self.boxes[f]);
                shrunk.add(f as u32, b, self.reach);
            }
        }
        (d, false)
    }

    /// Whether face `f`, with vertex `v` moved at `t`, meets one it shares no corner with.
    #[inline(always)]
    fn meets(&self, f: usize, t: &Triangle, v: u32, shrunk: Option<&Shrunk>) -> bool {
        let faces = self.s.mesh.faces();
        let plane = Plane::of(t);
        let test = |g: u32| {
            let other = &faces[g as usize];
            let u = self.places.corners(other);
            triangle_meets(t, &plane, &u) && self.tries.share_a_voxel(t, other, &u, v)
        };
        let ahead = self.ahead.of(f);
        if ahead.iter().any(|&g| test(g)) {
            return true;
        }
        let new = |g: u32| !ahead.contains(&g) && !share_a_corner(&faces[f], &faces[g as usize]);
        if let Some(shrunk) = shrunk
            && shrunk.meet(&around(t)).any(|g| new(g) && test(g))
        {
            return true;
        }
        if self.tiny[f] || !is_tiny(t) {
            return false;
        }
        let mut found = false;
        self.close.around(&whole(around(t)), |g| {
            found = found || (new(g) && test(g));
        });
        found
    }
}

/// Moves every vertex that may by `dt` times its pull, which becomes the step it made; `refused`: those a face held back.
pub(crate) fn step(
    s: &mut Shape,
    tries: &mut Tries,
    pull: &mut [Four],
    refused: &mut [bool],
    dt: f32,
) {
    let threads = s.threads;
    let step = steps(pull, dt, threads);
    let faces = s.mesh.faces();
    let mut ways = vec![Bounds::NONE; step.len()];
    each(threads, pieces(&mut ways, 8192), |(first, to)| {
        for (i, to) in to.iter_mut().enumerate() {
            *to = way(&s.at[first + i], &step[first + i]);
        }
    });
    let (parts, lists) = order(s, &ways, tries.touching);
    let is_away = AtomicBool::new(false);
    let first_border = lists[..lists.len() - 1].iter().map(Vec::len).sum::<usize>() as u32;
    // (a still vertex's step counts for the order alone)
    let mut step = step;
    for v in (0..step.len()).filter(|&v| s.is_ripped(v)) {
        step[v] = [0.0; 4];
        ways[v] = way(&s.at[v], &step[v]);
    }
    // T:mv-order
    tries.turn.clear();
    tries.turn.resize(step.len(), NEVER);
    for (turn, &v) in lists.iter().flatten().enumerate() {
        tries.turn[v as usize] = turn as u32;
    }
    // a step turned aside by a vertex too near ends elsewhere, no further away
    let tight = tight(s, &step, tries.touching);
    for (v, _) in tight.iter().enumerate().filter(|(_, t)| **t) {
        let p = [s.at[v][0], s.at[v][1], s.at[v][2]];
        ways[v] = Bounds { low: p, high: p }.grown(step[v][3] + 1e-3);
    }
    // T:mv-tight
    let paths: Vec<Way> = (s.at.iter().zip(&step).zip(&tight))
        .map(|((p, o), tight)| {
            let o = if *tight {
                [0.0, 0.0, 0.0, o[3] + 1e-3]
            } else {
                [o[0], o[1], o[2], 0.0]
            };
            [*p, o]
        })
        .collect();
    let mut kept = vec![false; faces.len()];
    each(threads, pieces(&mut kept, 8192), |(first, to)| {
        wide::run(KeepArea {
            faces: &faces[first..][..to.len()],
            ways: &paths,
            to,
        });
    });
    let mut tiny = vec![false; faces.len()];
    let mut boxes = vec![Bounds::NONE; faces.len()];
    let jobs = pieces(&mut tiny, 8192)
        .into_iter()
        .zip(pieces(&mut boxes, 8192));
    each(threads, jobs.collect(), |((first, tiny), (_, boxes))| {
        for (i, (tiny, to)) in tiny.iter_mut().zip(boxes).enumerate() {
            let f = &faces[first + i];
            let [a, b, c] = f.map(|v| &ways[v as usize]);
            let b = a.and(b).and(c);
            *tiny = !kept[first + i] && is_tiny(&corners(&s.at, f));
            *to = if *tiny {
                tries.whole_voxels(f, b)
            } else {
                b.grown(VERGE / 2.0)
            };
        }
    });
    // T:mv-boxes
    let close = Closeby::new(&boxes, faces, threads);
    // T:mv-close
    let pairs = close.pairs(faces, threads, |pairs, to| {
        wide::run(NotApart {
            pairs,
            faces,
            ways: &paths,
            tiny: &tiny,
            to,
        });
    });
    // T:mv-pairs
    let ahead = Ahead::new(faces.len(), &pairs);
    let mut open: Vec<bool> = tight.iter().map(|t| !t).collect();
    for (f, face) in faces.iter().enumerate() {
        if !kept[f] || !ahead.of(f).is_empty() {
            for &v in face {
                open[v as usize] = false;
            }
        }
    }
    // T:mv-ahead
    drop(pairs);
    let places = Places(
        s.at.iter()
            .map(|p| [0, 1, 2].map(|k| AtomicU32::new(p[k].to_bits())))
            .collect(),
    );
    let longest = boxes.iter().fold(0f32, |l, b| {
        let side = |k: usize| b.high[k] - b.low[k];
        l.max(side(0)).max(side(1)).max(side(2))
    });
    let reach = longest + 1.0;
    let turn = Turn {
        s,
        places: &places,
        step: &step,
        ahead: &ahead,
        close: &close,
        tries,
        tiny: &tiny,
        tight: &tight,
        open: &open,
        reach,
        boxes: &boxes,
        parts: &parts,
        border: first_border,
        is_away: &is_away,
    };
    let mut made: Vec<(Vec<Made>, Shrunk)> = lists.iter().map(|_| Default::default()).collect();
    let run = |list: &[u32], (made, shrunk): &mut (Vec<Made>, Shrunk)| {
        made.reserve(list.len());
        for &v in list {
            made.push(turn.take(v, shrunk));
        }
    };
    let (cells, border) = lists.split_at(PARTS * PARTS * PARTS);
    let (made_parts, made_border) = made.split_at_mut(cells.len());
    each(
        threads,
        cells.iter().zip(made_parts.iter_mut()).collect(),
        |(list, made)| run(list, made),
    );
    for (_, shrunk) in made_parts.iter() {
        for &(f, b) in &shrunk.faces {
            made_border[0].1.add(f, b, reach);
        }
    }
    run(&border[0], &mut made_border[0]);
    // T:mv-turns
    if is_away.into_inner() {
        tries.away = true;
        let mut listing = plain::Listing::new();
        listing.after(s, &tries.start, &tries.done);
        let how = (dt, tries.touching, tries.lost);
        tries.turn = plain::step(s, &mut listing, pull, refused, how);
        let at = s.at.clone();
        s.place(at);
        return;
    }
    for (list, (made, _)) in lists.iter().zip(&made) {
        for (&v, (d, blocked)) in list.iter().zip(made) {
            pull[v as usize] = [d[0], d[1], d[2], 0.0];
            refused[v as usize] = *blocked;
        }
    }
    let at = (0..places.0.len()).map(|v| {
        let p = places.get(v as u32);
        [p[0], p[1], p[2], s.at[v][3]]
    });
    let at = at.collect();
    s.place(at);
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use larmorx_fs_surf::Mesh;

    use super::*;

    /// A ball of `n` rings of `n` vertices and two poles, some 0.7 mm from one to the next, crumpled by `noise` mm.
    fn ball(n: u32, noise: f32, draw: &mut impl FnMut() -> f32) -> Shape {
        let (rings, around) = (n, n);
        let at = |r: u32, a: u32| 1 + r * around + a % around;
        let mut faces = Vec::new();
        for a in 0..around {
            faces.push([0, at(0, a), at(0, a + 1)]);
            faces.push([1 + rings * around, at(rings - 1, a + 1), at(rings - 1, a)]);
            for r in 0..rings - 1 {
                faces.push([at(r, a), at(r + 1, a), at(r + 1, a + 1)]);
                faces.push([at(r, a), at(r + 1, a + 1), at(r, a + 1)]);
            }
        }
        let radius = n as f32 * 0.7 / 6.0;
        // (a point on a circle by a rational formula: no function that differs between machines)
        let circle = |t: f32| {
            let quarter = (t * 4.0).floor();
            let u = t * 4.0 - quarter;
            let d = 1.0 + u * u;
            let (c, s) = ((1.0 - u * u) / d, 2.0 * u / d);
            match quarter as i32 % 4 {
                0 => (c, s),
                1 => (-s, c),
                2 => (-c, -s),
                _ => (s, -c),
            }
        };
        let mut places = vec![[0.0, 0.0, radius, 0.0]];
        for r in 0..rings {
            let (z, wide) = circle((r + 1) as f32 / (2 * (rings + 1)) as f32);
            for a in 0..around {
                let (x, y) = circle(a as f32 / around as f32);
                places.push([x * wide * radius, y * wide * radius, z * radius, 0.0]);
            }
        }
        places.push([0.0, 0.0, -radius, 0.0]);
        for p in &mut places {
            for c in &mut p[..3] {
                *c += noise * (draw() - 0.5);
            }
        }
        Shape::new(Arc::new(Mesh::new(places.len(), faces)), places, 1)
    }

    /// Three tries of a step on crumpled balls, beside the plain way, on one thread and on three.
    #[test]
    fn beside_the_plain_step() {
        let mut state = 11u32;
        let mut draw = || {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (state >> 8) as f32 / (1 << 24) as f32
        };
        let (mut blocked, mut moved) = (0, 0);
        for case in 0..24 {
            let n = [9, 14, 40][case % 3];
            let noise = [0.1, 0.5, 1.2, 0.0][case % 4];
            let mut start = ball(n, noise, &mut draw);
            for v in 0..start.vertices() {
                if draw() < 0.05 {
                    start.rip(v);
                }
                // (some so near each other that their faces have no area)
                if v > 9 && draw() < 0.01 {
                    let p = start.at[v - 1];
                    start.at[v] = [p[0] + 0.004 * draw(), p[1], p[2], 0.0];
                }
            }
            let pull: Vec<Four> = (0..start.vertices())
                .map(|_| {
                    let d = [0; 3].map(|_| 2.0 * (draw() - 0.5));
                    [d[0], d[1], d[2], 0.0]
                })
                .collect();
            let mut want = start.clone();
            let (mut pulled, mut refused) = (pull.clone(), vec![false; pull.len()]);
            let mut listing = plain::Listing::new();
            listing.fill(&want);
            let mut steps = Vec::new();
            for dt in [0.5, 0.25, 0.125] {
                want.place(start.at.clone());
                plain::step(
                    &mut want,
                    &mut listing,
                    &mut pulled,
                    &mut refused,
                    (dt, 0.01, false),
                );
                steps.push((want.at.clone(), pulled.clone(), refused.clone()));
                blocked += refused.iter().filter(|r| **r).count();
                moved += pulled.iter().filter(|d| d[0] != 0.0).count();
            }
            for threads in [1, 3] {
                let mut s = start.clone();
                s.threads = threads;
                let (mut pulled, mut refused) = (pull.clone(), vec![false; pull.len()]);
                let mut tries = Tries::new(3.0, false);
                tries.begin(&s);
                for (k, dt) in [0.5, 0.25, 0.125].into_iter().enumerate() {
                    step(&mut s, &mut tries, &mut pulled, &mut refused, dt);
                    assert!(
                        s.at == steps[k].0,
                        "case {case}, try {k}, {threads} threads"
                    );
                    assert!(pulled == steps[k].1 && refused == steps[k].2);
                    tries.take_back(&mut s);
                }
            }
        }
        assert!(blocked > 1000 && moved > 10_000, "{blocked} {moved}");
    }
}
