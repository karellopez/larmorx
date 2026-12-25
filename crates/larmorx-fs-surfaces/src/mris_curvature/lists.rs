// SPDX-License-Identifier: Apache-2.0
//! The neighbours each vertex's curvature is fitted to (`specs/mris_curvature.md` §3, `specs/freesurfer-surfio.md` §140).
//!
//! With `-distances n k` a vertex has, beside its three rings, `k` vertices of each ring up to the `n`th, drawn so that no two of them stand
//! closer than an angle seen from the vertex. FreeSurfer's draws follow one stream of random numbers through all vertices, a thousand of
//! them a vertex, nearly all refused. So:
//! - the rings are walked on every thread, some hundred vertices ahead of the draws; the stream's numbers are made ahead on a thread of
//!   their own (they do not depend on what they are used for);
//! - of each vertex of a ring the largest cosine to those taken so far is kept. A draw is then one number, one rounding and one comparison,
//!   and the cosines are made anew only when a vertex is taken (nine times a ring);
//! - the angle is an arccosine rounded to a float, which falls as the cosine grows: so there is one cosine, found once for all, from which on
//!   an angle is below the limit ([`Limit::new`]). No arccosine is computed on the way.

use std::sync::Mutex;
use std::sync::mpsc::{Receiver, sync_channel};

use larmorx_core::math;
use larmorx_core::wide::{self, Kernel};
use larmorx_fs_core::random::NumbersAhead;
use larmorx_fs_surf::shape::{Four, Shape};
use larmorx_fs_surf::threads::each;

/// Each vertex's neighbours, one list after the other.
#[derive(Clone, Debug, Default)]
pub(crate) struct Lists {
    pub start: Vec<u32>,
    pub items: Vec<u32>,
}

impl Lists {
    /// The vertices within `hops` edges of each one.
    pub fn of_rings(s: &Shape, hops: u8) -> Lists {
        let mut lists = Lists::with_room(s.vertices(), 24);
        for v in 0..s.vertices() {
            lists.add(s.rings.within(v, hops), &[]);
        }
        lists
    }

    fn with_room(n: usize, each: usize) -> Lists {
        let mut start = Vec::with_capacity(n + 1);
        start.push(0);
        Lists {
            start,
            items: Vec::with_capacity(n * each),
        }
    }

    /// The next vertex's list, in two parts.
    pub fn add(&mut self, near: &[u32], more: &[u32]) {
        self.items.extend_from_slice(near);
        self.items.extend_from_slice(more);
        self.start.push(self.items.len() as u32);
    }

    #[inline(always)]
    pub fn of(&self, v: usize) -> &[u32] {
        &self.items[self.start[v] as usize..self.start[v + 1] as usize]
    }
}

/// An angle no two of a ring's drawn vertices may be closer than, as the cosine above which they are.
#[derive(Clone, Copy, Debug)]
struct Limit {
    cosine: f64,
    /// So small that the draw is kept however near it is.
    is_none: bool,
}

impl Limit {
    /// The largest number whose arccosine, rounded to a float, is not below `angle`.
    fn new(angle: f32) -> Limit {
        let is_near = |x: f64| (math::acos(x) as f32) < angle;
        // (ordered as whole numbers: those below 0 the other way round)
        let place = |x: f64| {
            let b = x.to_bits() as i64;
            if b < 0 { i64::MIN - b } else { b }
        };
        let number = |k: i64| f64::from_bits(if k < 0 { i64::MIN - k } else { k } as u64);
        let cosine = if is_near(-1.0) {
            f64::NEG_INFINITY
        } else if !is_near(1.0) {
            1.0
        } else {
            let (mut far, mut near) = (place(-1.0), place(1.0));
            while near - far > 1 {
                let middle = far + (near - far) / 2;
                if is_near(number(middle)) {
                    near = middle;
                } else {
                    far = middle;
                }
            }
            number(far)
        };
        Limit {
            cosine,
            is_none: angle < f32::EPSILON,
        }
    }

    /// The limit for `count` vertices of a ring, and what it becomes each time too many draws are refused.
    fn all(count: i32) -> Vec<Limit> {
        let mut angle = (0.9 * 2.0 * std::f64::consts::PI / f64::from(count)) as f32;
        let mut limits = Vec::new();
        loop {
            limits.push(Limit::new(angle));
            if angle < f32::EPSILON {
                return limits;
            }
            angle *= 0.75;
        }
    }
}

/// The rings around some vertices: where each ring of each vertex ends, the vertices, the ways to them from the middle and their lengths.
#[derive(Default)]
struct Walked {
    ends: Vec<u32>,
    near: Vec<u32>,
    way: [Vec<f32>; 3],
    long: Vec<f64>,
}

/// What finds the rings around one vertex after the other.
struct Walker {
    met: Vec<u32>,
    now: u32,
}

/// The neighbours one edge away, side by side.
struct Edges {
    start: Vec<u32>,
    to: Vec<u32>,
}

impl Edges {
    fn new(s: &Shape) -> Edges {
        let mut e = Edges {
            start: vec![0],
            to: Vec::with_capacity(6 * s.vertices()),
        };
        for v in 0..s.vertices() {
            e.to.extend_from_slice(s.rings.within(v, 1));
            e.start.push(e.to.len() as u32);
        }
        e
    }

    #[inline(always)]
    fn of(&self, v: u32) -> &[u32] {
        &self.to[self.start[v as usize] as usize..self.start[v as usize + 1] as usize]
    }
}

impl Walker {
    fn walk(&mut self, edges: &Edges, at: &[Four], v: u32, rings: usize, to: &mut Walked) {
        if self.now == u32::MAX {
            self.met.fill(0);
            self.now = 0;
        }
        self.now += 1;
        let now = self.now;
        self.met[v as usize] = now;
        let first = to.near.len();
        let mut from = first;
        for r in 0..rings {
            let end = to.near.len();
            if r == 0 {
                for &w in edges.of(v) {
                    if std::mem::replace(&mut self.met[w as usize], now) != now {
                        to.near.push(w);
                    }
                }
            }
            for i in from..end {
                for &w in edges.of(to.near[i]) {
                    if std::mem::replace(&mut self.met[w as usize], now) != now {
                        to.near.push(w);
                    }
                }
            }
            from = end;
            to.ends.push(to.near.len() as u32);
        }
        let p = &at[v as usize];
        for &w in &to.near[first..] {
            let q = &at[w as usize];
            let d = [q[0] - p[0], q[1] - p[1], q[2] - p[2]];
            for (to, d) in to.way.iter_mut().zip(d) {
                to.push(d);
            }
            let [x, y, z] = d.map(f64::from);
            to.long.push((x * x + y * y + z * z).sqrt());
        }
    }
}

/// The stream's numbers, some thousands at a time.
struct Numbers<'a> {
    now: Vec<f32>,
    at: usize,
    more: Box<dyn FnMut(&mut Vec<f32>) + Send + 'a>,
}

impl Numbers<'_> {
    #[inline(always)]
    fn next(&mut self) -> f32 {
        if self.at == self.now.len() {
            self.renew();
        }
        let x = self.now[self.at];
        self.at += 1;
        x
    }

    #[cold]
    #[inline(never)]
    fn renew(&mut self) {
        (self.more)(&mut self.now);
        self.at = 0;
    }
}

/// Lanes of the cosines.
const LANES: usize = 8;
/// The cosine of a vertex to itself: it is taken.
const TAKEN: f64 = f64::INFINITY;
/// And of one that lies on the middle, or beside one that does: any limit is above their angle, 0.
const ON_TOP: f64 = 2.0;

/// The draws for some vertices, one after the other.
struct Draw<'a, 'b> {
    s: &'a Shape,
    walked: &'a Walked,
    first: usize,
    /// The rings a vertex keeps before those drawn.
    hops: u8,
    rings: usize,
    count: usize,
    limits: &'a [Limit],
    numbers: &'a mut Numbers<'b>,
    /// For each vertex of a ring, the largest cosine to one of those taken.
    nearest: &'a mut Vec<[f64; LANES]>,
    to: &'a mut Lists,
}

impl Kernel for Draw<'_, '_> {
    type Out = ();
    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        let w = self.walked;
        let mut from = 0;
        for (i, ends) in w.ends.chunks(self.rings).enumerate() {
            let v = self.first + i;
            self.to
                .items
                .extend_from_slice(self.s.rings.within(v, self.hops));
            for &end in ends {
                let ring = from..end as usize;
                from = end as usize;
                if ring.len() <= self.count {
                    self.to.items.extend_from_slice(&w.near[ring]);
                    continue;
                }
                let n = ring.len();
                self.nearest.clear();
                self.nearest
                    .resize(n.div_ceil(LANES), [f64::NEG_INFINITY; LANES]);
                let way = [0, 1, 2].map(|k| &w.way[k][ring.clone()]);
                let long = &w.long[ring.clone()];
                let near = &w.near[ring];
                let range = (n - 1) as f64;
                let mut limit = 0;
                for k in 0..self.count {
                    let mut tries = 0;
                    let taken = loop {
                        let i = (f64::from(self.numbers.next()) * range + 0.5) as usize;
                        let cosine = self.nearest.as_flattened()[i];
                        if cosine == TAKEN {
                            continue;
                        }
                        let is_near = cosine > self.limits[limit].cosine;
                        tries += 1;
                        if tries > n {
                            // (the draw that is taken counts too, and one beyond the last limit is taken)
                            limit = (limit + 1).min(self.limits.len() - 1);
                            tries = 0;
                        }
                        if !is_near || self.limits[limit].is_none {
                            break i;
                        }
                    };
                    self.to.items.push(near[taken]);
                    if k + 1 < self.count {
                        turn(way, long, taken, self.nearest);
                        self.nearest.as_flattened_mut()[taken] = TAKEN;
                    }
                }
            }
            self.to.start.push(self.to.items.len() as u32);
        }
    }
}

/// The largest cosines, with vertex `t` of a ring taken: the angle FreeSurfer takes of two ways, before its arccosine.
#[inline(always)]
fn turn(way: [&[f32]; 3], long: &[f64], t: usize, nearest: &mut [[f64; LANES]]) {
    let [x, y, z] = way;
    let (tx, ty, tz, tl) = (x[t], y[t], z[t], long[t]);
    let one = |x: f32, y: f32, z: f32, l: f64| {
        let dot = f64::from((x * tx + y * ty) + z * tz);
        let norm = l * tl;
        let c = dot / norm;
        // (a product longer than the two lengths': its own size stands for them)
        let c = if c > 1.0 { 1.0 } else { c };
        let c = if c < -1.0 { -1.0 } else { c };
        if norm < f64::from(f32::EPSILON) {
            ON_TOP
        } else {
            c
        }
    };
    let whole = x.len() / LANES;
    for (b, to) in nearest.iter_mut().enumerate().take(whole) {
        let of = |v: &[f32]| -> [f32; LANES] { *v[b * LANES..].first_chunk().unwrap() };
        let (x, y, z) = (of(x), of(y), of(z));
        let l: [f64; LANES] = *long[b * LANES..].first_chunk().unwrap();
        for k in 0..LANES {
            let c = one(x[k], y[k], z[k], l[k]);
            to[k] = if c > to[k] { c } else { to[k] };
        }
    }
    for i in whole * LANES..x.len() {
        let to = &mut nearest[whole][i - whole * LANES];
        let c = one(x[i], y[i], z[i], long[i]);
        *to = if c > *to { c } else { *to };
    }
}

/// One thread's share: the draws for the vertices walked around before, or a walk around the next ones.
enum Job<'a, 'b> {
    Draw(
        &'a [Walked],
        usize,
        &'a mut Vec<[f64; LANES]>,
        &'a mut Numbers<'b>,
        &'a mut Lists,
    ),
    Walk(usize, usize, &'a mut Walked),
}

/// The lists of `-distances rings count`: `count` vertices of every ring up to `rings` after each vertex's own `hops` rings; `ahead`: the
/// stream of random numbers from where the program stands. For a surface of which nothing was taken out.
pub(crate) fn sampled(
    s: &Shape,
    hops: u8,
    rings: usize,
    count: usize,
    mut ahead: NumbersAhead,
    threads: usize,
) -> Lists {
    const PIECE: usize = 64;
    let n = s.vertices();
    let mut lists = Lists::with_room(n, 37 + rings * count);
    let limits = Limit::all(count as i32);
    let edges = Edges::new(s);
    // (a walk needs a number a vertex; one set of them for each walk under way)
    let walkers: Mutex<Vec<Walker>> = Mutex::new(Vec::new());
    let walker = || {
        let spare = walkers.lock().ok().and_then(|mut w| w.pop());
        spare.unwrap_or_else(|| Walker {
            met: vec![0; n],
            now: 0,
        })
    };
    let mut go = |numbers: &mut Numbers| {
        let pieces = if threads <= 1 { 1 } else { 4 * threads };
        let mut nearest = Vec::new();
        let (mut done, mut next) = (Vec::new(), Vec::new());
        // (the first vertex of those walked around and of the next ones)
        let (mut before, mut first) = (0, 0);
        while first < n || !done.is_empty() {
            let left = (n - first).div_ceil(PIECE).min(pieces);
            next.resize_with(left, Walked::default);
            let mut jobs = Vec::new();
            if !done.is_empty() {
                jobs.push(Job::Draw(&done, before, &mut nearest, numbers, &mut lists));
            }
            for (k, to) in next.iter_mut().enumerate() {
                let from = first + k * PIECE;
                jobs.push(Job::Walk(from, (from + PIECE).min(n), to));
            }
            each(threads, jobs, |job| match job {
                Job::Draw(walked, mut first, nearest, numbers, to) => {
                    for w in walked {
                        wide::run(Draw {
                            s,
                            walked: w,
                            first,
                            hops,
                            rings,
                            count,
                            limits: &limits,
                            numbers,
                            nearest,
                            to,
                        });
                        first += w.ends.len() / rings;
                    }
                }
                Job::Walk(from, end, to) => {
                    to.ends.clear();
                    to.near.clear();
                    to.way.iter_mut().for_each(Vec::clear);
                    to.long.clear();
                    let mut walker = walker();
                    for v in from..end {
                        walker.walk(&edges, &s.at, v as u32, rings, to);
                    }
                    if let Ok(mut w) = walkers.lock() {
                        w.push(walker);
                    }
                }
            });
            before = first;
            first = (first + left * PIECE).min(n);
            std::mem::swap(&mut done, &mut next);
        }
    };
    const BLOCK: usize = 1 << 15;
    if threads <= 2 {
        go(&mut Numbers {
            now: Vec::new(),
            at: 0,
            more: Box::new(move |to| {
                to.resize(BLOCK / 8, 0.0);
                ahead.fill(to);
            }),
        });
        return lists;
    }
    // the numbers on a thread of their own, the used lists back to it
    let (send, take): (_, Receiver<Vec<f32>>) = sync_channel(8);
    let (back, used) = sync_channel::<Vec<f32>>(16);
    std::thread::scope(|scope| {
        scope.spawn(move || {
            loop {
                let mut block = used.try_recv().unwrap_or_default();
                block.resize(BLOCK, 0.0);
                ahead.fill(&mut block);
                if send.send(block).is_err() {
                    return;
                }
            }
        });
        go(&mut Numbers {
            now: Vec::new(),
            at: 0,
            more: Box::new(move |to| {
                // (the other end stays until this one is gone)
                let fresh = take.recv().unwrap_or_default();
                let _ = back.try_send(std::mem::replace(to, fresh));
            }),
        });
    });
    lists
}
