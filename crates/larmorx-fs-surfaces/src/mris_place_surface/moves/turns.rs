// SPDX-License-Identifier: Apache-2.0
//! What becomes of each vertex in a step (`specs/freesurfer-mris-place-surface.md` §8.6): it goes its whole way, or stays, or is turned aside.
//!
//! FreeSurfer gives the vertices their turns one after the other, and each sees the others where they are then. Where a vertex is when
//! another's turn comes hangs on two things only: which of the two comes first, and what became of it. So nothing has to be moved while the
//! turns go on, and nobody has to wait: every thread goes through its share of the vertices, and whoever is needed first is worked out first,
//! whosever share it is in ([`Turns::settle`]); where two need the same vertex at the same time both find the same. Most vertices need no turn at all: nothing can be in their way, whatever the others do ([`Turns::new`]).

// (the lanes' loops go by the lanes' numbers: that is what the compiler makes one operation of)
#![allow(clippy::needless_range_loop)]

use std::cell::{Cell, RefCell};
use std::sync::OnceLock;
use std::sync::atomic::{
    AtomicBool, AtomicU8, AtomicU32,
    Ordering::{Acquire, Relaxed, Release},
};

use larmorx_core::wide::{self, Kernel};
use larmorx_fs_surf::closeby::{Bounds, Pair};
use larmorx_fs_surf::crossing::{
    Plane, Triangle, around, is_tiny, share_a_corner, triangle_meets, whole_voxels_as_wide,
};
use larmorx_fs_surf::lanes::{LANES, Many, Number, Triple, cross, less};
use larmorx_fs_surf::shape::Four;
use larmorx_fs_surf::threads::{each, pieces};

use super::{
    Ahead, Bundles, LIST, Layout, NEVER, SOME, Tries, dot, filled, greater, lesser, plain,
};

/// What became of a vertex.
const STAYS: u8 = 0;
/// The whole step.
const WHOLE: u8 = 1;
/// Not known yet.
const OPEN: u8 = 2;
/// Another step than its own, since a neighbour stands too near.
const ASIDE: u8 = 3;
/// A vertex: its place and the end of its whole step, each with a fourth number: when its turn is, and how far from its place it may end where it
/// may be turned aside, 0 where it may not.
#[derive(Clone, Copy, Default)]
#[repr(align(32))]
pub(super) struct Spot(pub [Four; 2]);

impl Spot {
    #[inline(always)]
    fn turn(&self) -> u32 {
        self.0[0][3].to_bits()
    }

    #[inline(always)]
    pub fn place(&self) -> [f64; 3] {
        let p = &self.0[0];
        [p[0], p[1], p[2]].map(f64::from)
    }
}

/// How a vertex's turn ended.
pub(super) enum End {
    Whole,
    Stays,
    /// The place it went to and the step it made.
    Aside([[f32; 3]; 2]),
}

/// The place a vertex turned aside goes to, and the step it makes.
type Aside = OnceLock<[[f32; 3]; 2]>;

/// How many shares of the vertices there are for every thread.
const SHARES: usize = 8;

/// What a step's turns look at.
pub(super) struct Given<'a> {
    pub near: &'a Layout,
    pub tries: &'a Tries,
    pub spots: &'a [Spot],
    /// The steps the vertices shall make.
    pub step: &'a [Four],
    pub ahead: &'a Ahead,
    pub bundles: &'a Bundles,
    /// The faces of nearly no area at the step's start: all that share a voxel with them are ahead of them.
    pub tiny: &'a [bool],
    /// The faces that cannot lose their area in this step.
    pub kept: &'a [bool],
    /// The vertices with a neighbour that may come too near.
    pub tight: &'a [bool],
    pub parts: &'a plain::Parts,
    /// The first turn of a vertex of no part.
    pub border: u32,
}

pub(super) struct Turns<'a> {
    of: Given<'a>,
    fates: Vec<AtomicU8>,
    /// The vertices that may be turned aside, by their numbers.
    asides: Vec<(u32, Aside)>,
    frail: Frail,
    /// A vertex was turned away from its part: the step is made again in the plain way.
    is_away: AtomicBool,
}

/// What a turn could not be told: the vertices whose fate it needs.
#[derive(Default)]
struct Waits {
    any: Cell<bool>,
    list: RefCell<Vec<u32>>,
}

impl Waits {
    #[cold]
    fn add(&self, v: u32) {
        self.any.set(true);
        self.list.borrow_mut().push(v);
    }
}

/// The faces that may lose their area in this step, and which others are near enough to be asked about them then.
#[derive(Default)]
struct Frail {
    /// The faces and their voxels.
    faces: Vec<(u32, Bounds)>,
    /// Of each up to which turn it is known to have kept its area, and the turn it lost it with, where that is known.
    known: Vec<[AtomicU32; 2]>,
    /// For each face of the surface where the numbers of those it is near begin.
    first: Vec<u32>,
    of: Vec<u32>,
}

impl Frail {
    fn new(given: &Given, threads: usize) -> Frail {
        let faces = given.near.faces();
        let mut lists: Vec<Vec<(u32, Bounds)>> = vec![Vec::new(); faces.len().div_ceil(SOME)];
        each(threads, pieces(&mut lists, 1), |(k, to)| {
            for f in k * SOME..faces.len().min((k + 1) * SOME) {
                if !given.kept[f] && !given.tiny[f] {
                    let voxels = given.tries.whole_voxels(&faces[f], given.bundles.bounds(f));
                    to[0].push((f as u32, voxels));
                }
            }
        });
        let list = lists.concat();
        if list.is_empty() {
            return Frail::default();
        }
        let mut near: Vec<Vec<u32>> = vec![Vec::new(); list.len()];
        each(threads, pieces(&mut near, 32), |(first, near)| {
            for (i, near) in near.iter_mut().enumerate() {
                given
                    .bundles
                    .around(&list[first + i].1, &mut |g| near.push(g));
            }
        });
        let mut first = vec![0u32; faces.len() + 2];
        for &g in near.iter().flatten() {
            first[g as usize + 2] += 1;
        }
        for i in 2..first.len() {
            first[i] += first[i - 1];
        }
        let mut of = vec![0; first[first.len() - 1] as usize];
        for (i, near) in near.iter().enumerate() {
            for &g in near {
                let to = &mut first[g as usize + 1];
                of[*to as usize] = i as u32;
                *to += 1;
            }
        }
        first.pop();
        Frail {
            known: list
                .iter()
                .map(|_| [AtomicU32::new(0), AtomicU32::new(NEVER)])
                .collect(),
            faces: list,
            first,
            of,
        }
    }

    /// The numbers of those face `f` is near.
    #[inline(always)]
    fn of(&self, f: usize) -> &[u32] {
        if self.faces.is_empty() {
            return &[];
        }
        &self.of[self.first[f] as usize..self.first[f + 1] as usize]
    }
}

/// Up to sixteen pairs of faces: a vertex's own face as its two other corners, and the other face's three.
struct Pairs {
    own: [[Four; LANES]; 2],
    other: [[Four; LANES]; 3],
    who: [Pair; LANES],
    count: usize,
}

/// Which pairs FreeSurfer's test says "no" to, as far as a plane between the two shows it. First that of one of them, with the other wholly
/// on one side of it: the test looks at these two planes first. Then the six directions along the planes across the triangles' sides (the
/// faces of two banks of a fold that touch lie nearly in one plane, most of them beside each other), last the nine across a side of each:
/// two triangles that do not meet are always apart along one of the seventeen.
///
/// The test takes a corner for one on the other's plane when it is within [`NEAR`] of it, on the scale of twice that face's area. Where the
/// planes meet at an angle this moves what is compared along their line: the two points found at one place of it lie no further apart than
/// 5.5 times `NEAR` times the longer normal over the length of the normals' cross product. So two triangles further apart than that and
/// [`CLEAR`] do not meet in the test. It takes them for two in one plane only when that cross product is below 40 times `NEAR` times their
/// longest side: then, and where the angle is lost in the rounding, the test itself is asked.
struct Apart<'a> {
    pairs: &'a Pairs,
    /// Where the vertex would go: the origin.
    at: [f32; 3],
}

/// FreeSurfer's own number.
const NEAR: f32 = 1e-6;
/// A distance that no rounding makes 0, mm.
const CLEAR: f32 = 1e-3;

/// The gap between the own face (whose first corner is the origin) and the other along `d`, on that direction's scale: below 0 when there is none.
#[inline(always)]
fn gap(
    d: &Triple<Many>,
    [a, b]: &[Triple<Many>; 2],
    [u, v, w]: &[Triple<Many>; 3],
) -> [f32; LANES] {
    let (p, q) = (dot(d, a).0, dot(d, b).0);
    let (x, y, z) = (dot(d, u).0, dot(d, v).0, dot(d, w).0);
    let mut gap = [0f32; LANES];
    for l in 0..LANES {
        let one = lesser(lesser(x[l], y[l]), z[l]) - greater(greater(p[l], q[l]), 0.0);
        let two = lesser(lesser(p[l], q[l]), 0.0) - greater(greater(x[l], y[l]), z[l]);
        gap[l] = greater(one, two);
    }
    gap
}

impl Kernel for Apart<'_> {
    type Out = u32;
    #[inline(always)]
    fn run<const BYTES: usize>(self) -> u32 {
        let from = self.at;
        let seen = |rows: &[Four; LANES]| {
            let mut t = [[0f32; LANES]; 3];
            for l in 0..LANES {
                t[0][l] = rows[l][0] - from[0];
                t[1][l] = rows[l][1] - from[1];
                t[2][l] = rows[l][2] - from[2];
            }
            [Many(t[0]), Many(t[1]), Many(t[2])]
        };
        let own = [seen(&self.pairs.own[0]), seen(&self.pairs.own[1])];
        let other = [
            seen(&self.pairs.other[0]),
            seen(&self.pairs.other[1]),
            seen(&self.pairs.other[2]),
        ];
        let [a, b] = own;
        let [u, v, w] = other;
        let n = cross(a, b);
        let (uv, uw, vw) = (less(v, u), less(w, u), less(w, v));
        let m = cross(uv, uw);
        let (long_n, long_m) = (dot(&n, &n), dot(&m, &m));
        let on_n = [dot(&n, &u), dot(&n, &v), dot(&n, &w)];
        let far = dot(&m, &u);
        let on_m = [far, far.sub(dot(&m, &a)), far.sub(dot(&m, &b))];
        let ab = less(b, a);
        let square = |t: &Triple<Many>| dot(t, t).0;
        let (far_a, far_b) = (square(&a), square(&b));
        let (far_u, far_v, far_w) = (square(&u), square(&v), square(&w));
        let (far_uv, far_uw) = (square(&uv), square(&uw));
        // what single precision may make of a distance from each plane, on its scale, with the test's own room: nothing is
        // parted by less
        let (mut least_n, mut least_m) = ([0f32; LANES], [0f32; LANES]);
        let (mut sides, mut away) = ([0f32; LANES], [0f32; LANES]);
        for l in 0..LANES {
            let far = greater(
                greater(greater(far_u[l], far_v[l]), far_w[l]),
                greater(far_a[l], far_b[l]),
            )
            .sqrt();
            let one = (far_a[l] * far_b[l]).sqrt();
            let two = (far_uv[l] * far_uw[l]).sqrt();
            least_n[l] = 1.5 * NEAR + 1e-6 * one * far;
            least_m[l] = 1.5 * NEAR + 2e-6 * two * far;
            sides[l] = greater(one, two);
            away[l] = far;
        }
        let mut apart = [0u8; LANES];
        for l in 0..LANES {
            let beside = |d: &[Many; 3], long: f32, least: f32| {
                let (x, y, z) = (d[0].0[l], d[1].0[l], d[2].0[l]);
                let low = lesser(lesser(x, y), z);
                let high = greater(greater(x, y), z);
                let by = greater(low, -high);
                (by > least) & (by * by > CLEAR * CLEAR * long)
            };
            let one = beside(&on_n, long_n.0[l], least_n[l]);
            let two = beside(&on_m, long_m.0[l], least_m[l]);
            apart[l] = u8::from(one | two);
        }
        let all = u32::MAX >> (32 - self.pairs.count);
        let bits = |apart: &[u8; LANES]| {
            let mut bits = 0;
            for (l, a) in apart.iter().enumerate() {
                bits |= u32::from(*a) << l;
            }
            bits
        };
        let found = bits(&apart);
        if found & all == all {
            return found;
        }
        // how far apart two triangles have to be, squared
        let line = cross(n, m);
        let slant = dot(&line, &line).0;
        let mut room = [0f32; LANES];
        for l in 0..LANES {
            let (n, m) = (long_n.0[l], long_m.0[l]);
            let by = 10.0 * NEAR * (greater(n, m) / slant[l]).sqrt();
            let one_plane = 100.0 * NEAR * away[l];
            let told = (by * sides[l] < 1.0) & (slant[l] > one_plane * one_plane);
            let r = if told { CLEAR + by } else { f32::INFINITY };
            room[l] = r * r;
        }
        // (the vertex itself is the origin: the own face's first corner)
        let across = [
            cross(a, n),
            cross(b, n),
            cross(ab, n),
            cross(uv, m),
            cross(uw, m),
            cross(vw, m),
        ];
        let mut parted = |d: &Triple<Many>| {
            let long = dot(d, d).0;
            let gap = gap(d, &own, &other);
            for l in 0..LANES {
                apart[l] |= u8::from((gap[l] > 0.0) & (gap[l] * gap[l] > room[l] * long[l]));
            }
        };
        across.iter().for_each(&mut parted);
        let found = bits(&apart);
        if found & all == all {
            return found;
        }
        let mut parted = |d: &Triple<Many>| {
            let long = dot(d, d).0;
            let gap = gap(d, &own, &other);
            for l in 0..LANES {
                apart[l] |= u8::from((gap[l] > 0.0) & (gap[l] * gap[l] > room[l] * long[l]));
            }
        };
        for e in [a, b, ab] {
            for f in [uv, uw, vw] {
                parted(&cross(e, f));
            }
        }
        bits(&apart)
    }
}

/// A thread's own things.
struct Hand {
    stack: Vec<u32>,
    waits: Waits,
    pairs: Box<Pairs>,
}

impl Default for Hand {
    fn default() -> Hand {
        Hand {
            stack: Vec::new(),
            waits: Waits::default(),
            pairs: Box::new(Pairs {
                own: [[[0.0; 4]; LANES]; 2],
                other: [[[0.0; 4]; LANES]; 3],
                who: [[0; 2]; LANES],
                count: 0,
            }),
        }
    }
}

/// Who asks: a vertex at its turn, and where it would go.
#[derive(Clone, Copy)]
struct Asker {
    v: u32,
    now: u32,
    to: [f32; 3],
}

impl<'a> Turns<'a> {
    /// Every vertex of which it is known beforehand has its fate: those that stay, and those nothing can be in the way of. Those have nothing
    /// ahead of their faces, no neighbour near, and no face near that may lose its area in this step, their own among them.
    pub fn new(given: Given<'a>, threads: usize) -> Turns<'a> {
        let frail = Frail::new(&given, threads);
        let near = given.near;
        let fates = filled(threads, given.spots.len(), |v| {
            let is_free = || {
                near.star(v as u32).iter().all(|c| {
                    let f = c.face();
                    given.ahead.of(f).is_empty() && frail.of(f).is_empty()
                })
            };
            if given.tries.turn[v] == NEVER {
                STAYS
            } else if !given.tight[v] && is_free() {
                WHOLE
            } else {
                OPEN
            }
        });
        let asides = given.tight.iter().zip(0..);
        let asides = asides.filter(|(t, _)| **t);
        let asides = asides.map(|(_, v)| (v, Aside::new())).collect();
        Turns {
            of: given,
            fates: fates.into_iter().map(AtomicU8::new).collect(),
            asides,
            frail,
            is_away: AtomicBool::new(false),
        }
    }

    /// Works out what becomes of every vertex. By their turns: nobody hangs on one that comes later, and whose turns follow each other lie near
    /// each other (the parts of the box one after the other, and the numbers of a surface's file run from one end of it to the other).
    pub fn settle(&self, threads: usize) {
        let mut found: Vec<Vec<(u32, u32)>> = vec![Vec::new(); self.fates.len().div_ceil(SOME)];
        each(threads, pieces(&mut found, 1), |(k, to)| {
            for (i, fate) in self.fates[k * SOME..].iter().take(SOME).enumerate() {
                if fate.load(Relaxed) == OPEN {
                    let v = k * SOME + i;
                    to[0].push((self.of.tries.turn[v], v as u32));
                }
            }
        });
        // the parts' vertices part by part; those of no part last, whom the others do not see
        let mut lists: Vec<Vec<(u32, u32)>> =
            vec![Vec::new(); (self.of.border >> LIST) as usize + 1];
        for &(turn, v) in found.iter().flatten() {
            lists[(turn >> LIST) as usize].push((turn, v));
        }
        each(threads, pieces(&mut lists, 1), |(_, list)| {
            list[0].sort_unstable()
        });
        let count = lists.iter().map(Vec::len).sum::<usize>();
        let size = count.div_ceil(SHARES * threads).max(64);
        let all = lists.concat();
        each(threads, all.chunks(size).collect(), |some| {
            let mut hand = Hand::default();
            for &(_, v) in some {
                self.settle_one(v, &mut hand);
            }
        });
    }

    /// One vertex, and before it those it hangs on.
    fn settle_one(&self, v: u32, hand: &mut Hand) {
        hand.stack.push(v);
        while let Some(&v) = hand.stack.last() {
            let fate = &self.fates[v as usize];
            if fate.load(Acquire) != OPEN {
                hand.stack.pop();
                continue;
            }
            hand.waits.any.set(false);
            let what = self.take(v, &hand.waits, &mut hand.pairs);
            if hand.waits.any.get() {
                // (they come before it in the order of the turns, so nobody ever waits in a circle)
                hand.stack.append(&mut hand.waits.list.borrow_mut());
                continue;
            }
            fate.store(what, Release);
            hand.stack.pop();
        }
    }

    /// Where vertex `w` is when turn `now` comes.
    #[inline(always)]
    fn at(&self, w: u32, now: u32, waits: &Waits) -> Four {
        // (which of the two comes first is a toss of a coin: no branch for it)
        let spot = &self.of.spots[w as usize];
        let fate = self.fates[w as usize].load(Acquire);
        let before = spot.turn() < now;
        if before & (fate >= OPEN) {
            return self.elsewhere(w, fate, waits);
        }
        spot.0[usize::from(before & (fate == WHOLE))]
    }

    /// The same of a vertex turned aside, or whose fate is not known yet.
    #[cold]
    fn elsewhere(&self, w: u32, fate: u8, waits: &Waits) -> Four {
        if fate == OPEN {
            waits.add(w);
        } else if let Ok(i) = self.asides.binary_search_by_key(&w, |(v, _)| *v)
            && let Some([p, _]) = self.asides[i].1.get()
        {
            return [p[0], p[1], p[2], 0.0];
        }
        self.of.spots[w as usize].0[0]
    }

    /// The corners of a face as a vertex sees them that would have moved.
    #[inline(always)]
    fn corners(&self, f: usize, by: &Asker, waits: &Waits) -> Triangle {
        self.of.near.faces()[f].map(|w| {
            let p = if w == by.v {
                by.to
            } else {
                let p = self.at(w, by.now, waits);
                [p[0], p[1], p[2]]
            };
            p.map(f64::from)
        })
    }

    /// What becomes of vertex `v`; nothing that counts when `waits` holds one it hangs on.
    fn take(&self, v: u32, waits: &Waits, pairs: &mut Pairs) -> u8 {
        let of = &self.of;
        let i = v as usize;
        let now = of.tries.turn[i];
        let end = self.of.spots[i].0[1];
        let mut by = Asker {
            v,
            now,
            to: [end[0], end[1], end[2]],
        };
        let mut aside = None;
        if of.tight[i] {
            aside = self.turned_aside(v, now, waits);
            if waits.any.get() {
                return OPEN;
            }
            if let Some(d) = aside {
                let p = &self.of.spots[i].0[0];
                by.to = [p[0] + d[0], p[1] + d[1], p[2] + d[2]];
            }
        }
        let unseen = Cell::new(false);
        let blocked = self.meets_ahead(&by, waits, pairs, &unseen)
            || (!waits.any.get() && self.meets_frail(&by, waits, &unseen));
        if blocked || waits.any.get() {
            return STAYS;
        }
        if unseen.get() {
            of.tries.unseen.store(true, Relaxed);
        }
        let Some(d) = aside else {
            return WHOLE;
        };
        if let Ok(k) = self.asides.binary_search_by_key(&v, |(w, _)| *w) {
            // (another thread may have found the same)
            let _ = self.asides[k].1.set([by.to, d]);
        }
        ASIDE
    }

    /// The step of a vertex with neighbours too near, where it is another than its own.
    fn turned_aside(&self, v: u32, now: u32, waits: &Waits) -> Option<[f32; 3]> {
        let of = &self.of;
        let i = v as usize;
        let (p, o) = (&self.of.spots[i].0[0], &of.step[i]);
        let mut d = [o[0], o[1], o[2]];
        let mut turned = false;
        for &w in of.near.around(i) {
            let q = self.at(w, now, waits);
            if waits.any.get() {
                continue;
            }
            let e = [q[0] - p[0], q[1] - p[1], q[2] - p[2]];
            let far = ((e[0] * e[0] + e[1] * e[1]) + e[2] * e[2]).sqrt();
            if far <= of.tries.touching {
                let e = if far > 0.0 { e.map(|c| c / far) } else { e };
                let c = (e[0] * d[0] + e[1] * d[1]) + e[2] * d[2];
                if c > 0.0 {
                    for k in 0..3 {
                        d[k] -= c * e[k];
                    }
                    turned = true;
                    let from = [p[0], p[1], p[2]];
                    let end = [p[0] + d[0], p[1] + d[1], p[2] + d[2]];
                    if now < of.border && of.parts.part(&from) != of.parts.part(&end) {
                        self.is_away.store(true, Relaxed);
                    }
                }
            }
        }
        turned.then_some(d)
    }

    /// Whether FreeSurfer sees face `g` in the way of a face at `t`.
    fn is_in_the_way(
        &self,
        t: &Triangle,
        plane: &Plane,
        g: u32,
        by: &Asker,
        waits: &Waits,
        unseen: &Cell<bool>,
    ) -> bool {
        let u = self.corners(g as usize, by, waits);
        let other = &self.of.near.faces()[g as usize];
        triangle_meets(t, plane, &u)
            && !waits.any.get()
            && (self.of.tries).share_a_voxel(t, other, &u, by.v, unseen)
    }

    /// Whether a face of the vertex meets one of those that could be in its way.
    #[inline(always)]
    fn meets_ahead(
        &self,
        by: &Asker,
        waits: &Waits,
        pairs: &mut Pairs,
        unseen: &Cell<bool>,
    ) -> bool {
        let faces = self.of.near.faces();
        pairs.count = 0;
        for c in self.of.near.star(by.v) {
            let (f, k) = (c.face(), c.place());
            let ahead = self.of.ahead.of(f);
            if ahead.is_empty() {
                continue;
            }
            let own = [1, 2].map(|i| self.at(faces[f][(k + i) % 3], by.now, waits));
            for &[g, ref other @ ..] in ahead {
                let n = pairs.count;
                pairs.own[0][n] = own[0];
                pairs.own[1][n] = own[1];
                for c in 0..3 {
                    pairs.other[c][n] = self.at(other[c], by.now, waits);
                }
                pairs.who[n] = [f as u32, g];
                pairs.count = n + 1;
                if pairs.count == LANES {
                    if self.look(pairs, by, waits, unseen) {
                        return true;
                    }
                    pairs.count = 0;
                }
            }
        }
        pairs.count > 0 && self.look(pairs, by, waits, unseen)
    }

    /// Whether one of these pairs meets.
    #[inline(always)]
    fn look(&self, pairs: &Pairs, by: &Asker, waits: &Waits, unseen: &Cell<bool>) -> bool {
        if waits.any.get() {
            return false;
        }
        let all = u32::MAX >> (32 - pairs.count);
        let mut left = !wide::run(Apart { pairs, at: by.to }) & all;
        while left != 0 {
            let [f, g] = pairs.who[left.trailing_zeros() as usize];
            left &= left - 1;
            let t = self.corners(f as usize, by, waits);
            if self.is_in_the_way(&t, &Plane::of(&t), g, by, waits, unseen) {
                return true;
            }
        }
        false
    }

    /// Whether a face of the vertex meets one that was not known to be in its way before the step: one that has lost its area in it, or any
    /// where it has lost its own.
    fn meets_frail(&self, by: &Asker, waits: &Waits, unseen: &Cell<bool>) -> bool {
        let of = &self.of;
        let faces = of.near.faces();
        of.near.star(by.v).iter().any(|c| {
            let f = c.face();
            let near = self.frail.of(f);
            let may_lose = !of.kept[f] && !of.tiny[f];
            let is_lost = |&i: &u32| {
                self.frail.faces[i as usize].0 as usize != f && self.is_lost(i, by.now, waits)
            };
            // (hardly one of them does lose its area)
            let first = near.iter().position(is_lost);
            if first.is_none() && !may_lose {
                return false;
            }
            let t = self.corners(f, by, waits);
            let plane = Plane::of(&t);
            let own = around(&t);
            let ahead = of.ahead.of(f);
            let new = |g: u32| {
                !ahead.iter().any(|a| a[0] == g)
                    && !of.near.out[g as usize]
                    && !share_a_corner(&faces[f], &faces[g as usize])
            };
            let test = |g: u32| new(g) && self.is_in_the_way(&t, &plane, g, by, waits, unseen);
            let lost = near[first.unwrap_or(near.len())..].iter().any(|i| {
                let (g, b) = &self.frail.faces[*i as usize];
                b.meets(&own) && is_lost(i) && test(*g)
            });
            if lost || !may_lose || !is_tiny(&t) {
                return lost;
            }
            let mut found = false;
            let all = whole_voxels_as_wide(own, of.tries.rule.voxel);
            of.bundles.around(&all, &mut |g| found = found || test(g));
            found
        })
    }

    /// Whether the frail face of number `i` has lost its area before turn `now`: with one of its corners' moves.
    fn is_lost(&self, i: u32, now: u32, waits: &Waits) -> bool {
        let [kept, lost] = &self.frail.known[i as usize];
        if lost.load(Relaxed) < now {
            return true;
        }
        if kept.load(Relaxed) >= now {
            return false;
        }
        let face = &self.of.near.faces()[self.frail.faces[i as usize].0 as usize];
        let mut t = face.map(|w| self.of.spots[w as usize].0[0]);
        let turn = |k: usize| self.of.tries.turn[face[k] as usize];
        let mut order = [0, 1, 2];
        order.sort_unstable_by_key(|&k| turn(k));
        let mut until = NEVER;
        for k in order {
            if turn(k) >= now {
                until = turn(k);
                break;
            }
            let was = t[k];
            t[k] = self.at(face[k], now, waits);
            if waits.any.get() {
                return false;
            }
            // (one that stays leaves it as it is)
            let went = was[..3] != t[k][..3];
            if went && is_tiny(&t.map(|p| [p[0], p[1], p[2]].map(f64::from))) {
                lost.store(turn(k), Relaxed);
                return true;
            }
        }
        // (until the turn of its next corner)
        kept.store(until, Relaxed);
        false
    }

    /// Whether a vertex was turned away from its part.
    pub fn is_away(&self) -> bool {
        self.is_away.load(Relaxed)
    }

    /// How the turn of a vertex ended.
    #[inline(always)]
    pub fn end(&self, v: u32) -> End {
        match self.fates[v as usize].load(Relaxed) {
            WHOLE => End::Whole,
            ASIDE => {
                let i = self.asides.binary_search_by_key(&v, |(w, _)| *w);
                let end = i.ok().and_then(|i| self.asides[i].1.get());
                end.map_or(End::Stays, |end| End::Aside(*end))
            }
            _ => End::Stays,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A pair that the lanes hold for told apart is one FreeSurfer's test says "no" to: triangles of every size and shape, slivers among them,
    /// at any angle and nearly in one plane, near each other and touching.
    #[test]
    fn what_is_apart_does_not_meet() {
        let mut state = 41u32;
        let mut draw = || {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (state >> 8) as f32 / (1 << 24) as f32
        };
        let (mut told, mut met, mut left) = (0, 0, 0);
        for round in 0..20_000 {
            let mut pairs = Pairs {
                own: [[[0.0; 4]; LANES]; 2],
                other: [[[0.0; 4]; LANES]; 3],
                who: [[0; 2]; LANES],
                count: LANES,
            };
            let from = [80.0 * draw() - 40.0, 100.0 * draw() - 50.0, 90.0 * draw()];
            // how flat both lie, how thin the second is, how far apart they are
            let flat = [1.0, 0.1, 1e-3, 1e-5][round % 4];
            let thin = [1.0, 0.1, 0.01, 1e-3][round / 4 % 4];
            let away = [0.0, 0.02, 0.3][round / 16 % 3];
            for l in 0..LANES {
                let mut point = |centre: [f32; 3], thin: f32| {
                    let d = [draw() - 0.5, (draw() - 0.5) * thin, (draw() - 0.5) * flat];
                    [0, 1, 2].map(|k| from[k] + centre[k] + d[k])
                };
                let four = |p: [f32; 3]| [p[0], p[1], p[2], 0.0];
                pairs.own[0][l] = four(point([0.4, 0.0, 0.0], 1.0));
                pairs.own[1][l] = four(point([0.0, 0.4, 0.0], 1.0));
                let centre = [0.5, 0.3, away * flat];
                for c in 0..3 {
                    pairs.other[c][l] = four(point(centre, thin));
                }
            }
            let apart = wide::run(Apart {
                pairs: &pairs,
                at: from,
            });
            for l in 0..LANES {
                let place = |p: &Four| [p[0], p[1], p[2]].map(f64::from);
                let t = [
                    from.map(f64::from),
                    place(&pairs.own[0][l]),
                    place(&pairs.own[1][l]),
                ];
                let u = [0, 1, 2].map(|c| place(&pairs.other[c][l]));
                let meet = triangle_meets(&t, &Plane::of(&t), &u);
                let is_apart = apart >> l & 1 == 1;
                assert!(!(is_apart && meet), "round {round}, lane {l}: {t:?} {u:?}");
                told += usize::from(is_apart);
                met += usize::from(meet);
                left += usize::from(!is_apart && !meet);
            }
        }
        // (half of these lie in one plane but for the last digits, which only the test itself can tell)
        assert!(met > 20_000 && told > left, "{told} {met} {left}");
    }
}
