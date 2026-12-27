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
//!   an angle is below the limit ([`Limit::new`]). No arccosine is computed on the way;
//! - and the cosines themselves are single-precision ones, sixteen side by side: only one within [`UNSURE`] of the limit is worked out as
//!   FreeSurfer does ([`Exact`]).

use std::sync::Mutex;
use std::sync::mpsc::{Receiver, sync_channel};

use larmorx_core::math;
use larmorx_core::wide::{self, Kernel};
use larmorx_fs_core::random::NumbersAhead;
use larmorx_fs_surf::lanes::{Many, Number};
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
    /// A cosine of single precision below the one, or above the other, lies on its side of it for sure.
    low: f32,
    high: f32,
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
            low: cosine as f32 - UNSURE,
            high: cosine as f32 + UNSURE,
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

/// The rings around some vertices: where each ring of each vertex begins, a whole number of lanes from the first one, and how many
/// vertices it has; the vertices; the directions to them from the middle, for the rings that are drawn from.
#[derive(Default)]
struct Walked {
    rings: Vec<[u32; 2]>,
    near: Vec<u32>,
    toward: [Vec<f32>; 3],
}

impl Walked {
    fn clear(&mut self) {
        self.rings.clear();
        self.near.clear();
        self.toward.iter_mut().for_each(Vec::clear);
    }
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
            // (no way leads over a vertex that was taken out)
            if !s.is_ripped(v) {
                let near = s.rings.within(v, 1).iter();
                e.to.extend(near.filter(|&&w| !s.is_ripped(w as usize)));
            }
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
    /// The rings around `v`.
    fn walk(&mut self, walk: &Walk, v: u32, to: &mut Walked) {
        if self.now == u32::MAX {
            self.met.fill(0);
            self.now = 0;
        }
        self.now += 1;
        let now = self.now;
        self.met[v as usize] = now;
        let first = to.near.len();
        // (a vertex is written down whether it was met before or not, and stays if not: nobody can guess which)
        let Walked { rings, near, .. } = to;
        let mut len = first;
        let mut look = |near: &mut Vec<u32>, len: &mut usize, u: u32| {
            let around = walk.edges.of(u);
            if near.len() < *len + around.len() {
                near.resize((*len + around.len()).next_multiple_of(1024), v);
            }
            for &w in around {
                near[*len] = w;
                let met = &mut self.met[w as usize];
                *len += usize::from(*met != now);
                *met = now;
            }
        };
        let (mut from, mut end) = (0, 0);
        for r in 0..walk.rings {
            let begin = len;
            if r == 0 {
                look(near, &mut len, v);
            }
            for i in from..end {
                let u = near[i];
                look(near, &mut len, u);
            }
            (from, end) = (begin, len);
            rings.push([begin as u32, (end - begin) as u32]);
            len = end.next_multiple_of(LANES);
            if near.len() < len {
                near.resize(len.next_multiple_of(1024), v);
            }
            near[end..len].fill(v);
        }
        near.truncate(len);
        let p = &walk.at[v as usize];
        for t in &mut to.toward {
            t.resize(to.near.len(), 0.0);
        }
        let [x, y, z] = to.toward.each_mut().map(|t| &mut t[first..]);
        for (((x, y), z), &w) in x.iter_mut().zip(y).zip(z).zip(&to.near[first..]) {
            let q = &walk.at[w as usize];
            let [a, b, c] = [q[0] - p[0], q[1] - p[1], q[2] - p[2]];
            let long = (a * a + b * b + c * c).sqrt();
            // (a vertex on top of the middle: nothing is sure of it)
            let by = if long > NEAR { 1.0 / long } else { f32::NAN };
            (*x, *y, *z) = (a * by, b * by, c * by);
        }
    }
}

/// What the walks have in common.
struct Walk<'a> {
    edges: &'a Edges,
    at: &'a [Four],
    rings: usize,
}

/// Closer than this to the middle, mm, a vertex's direction is worked out exactly each time.
const NEAR: f32 = 1e-3;

/// What puts the next numbers in place of those used.
type More<'a> = Box<dyn FnMut(&mut Vec<f32>) + Send + 'a>;

/// The stream's numbers, some thousands at a time.
struct Numbers<'a> {
    now: Vec<f32>,
    at: usize,
    more: More<'a>,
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
const LANES: usize = larmorx_fs_surf::lanes::LANES;
/// How far a cosine of single precision may lie from FreeSurfer's at most (some units of its last place), several times over.
const UNSURE: f32 = 4e-6;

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
    to: &'a mut Lists,
}

impl Kernel for Draw<'_, '_> {
    type Out = ();
    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        let w = self.walked;
        for (i, rings) in w.rings.chunks(self.rings).enumerate() {
            let v = self.first + i;
            self.to
                .items
                .extend_from_slice(self.s.rings.within(v, self.hops));
            for &[begin, n] in rings {
                let (begin, n) = (begin as usize, n as usize);
                let near = &w.near[begin..begin + n];
                if n <= self.count {
                    self.to.items.extend_from_slice(near);
                    continue;
                }
                let exact = Exact {
                    at: &self.s.at,
                    from: v,
                    near,
                };
                if n > FEW {
                    exact.draw(self.count, self.numbers, self.limits, &mut self.to.items);
                    continue;
                }
                let lanes = begin..begin + n.next_multiple_of(LANES);
                let toward = [0, 1, 2].map(|k| w.toward[k][lanes.clone()].as_chunks::<LANES>().0);
                let mut nearest: Nearest = [[f32::NEG_INFINITY; LANES]; FEW / LANES];
                let mut ring = Ring {
                    exact,
                    range: (n - 1) as f64,
                    limits: self.limits,
                    limit: 0,
                    taken: [0; FEW],
                    count: 0,
                    free: u64::MAX >> (FEW - n),
                };
                let mut open = ring.free;
                for k in 0..self.count {
                    let t = ring.draw(self.numbers, &nearest, open);
                    self.to.items.push(near[t]);
                    ring.taken[k] = t as u8;
                    ring.count = k + 1;
                    ring.free &= !(1 << t);
                    if k + 1 < self.count {
                        let limit = &self.limits[ring.limit];
                        let sure = turn(toward, t, &mut nearest, [limit.low, limit.high]);
                        open = ring.sure(sure);
                    }
                }
            }
            self.to.start.push(self.to.items.len() as u32);
        }
    }
}

/// The largest cosines, with vertex `t` of a ring taken; and a bit for each vertex whose cosine lies below `low`, and above `high`.
#[inline(always)]
fn turn(
    [x, y, z]: [&[[f32; LANES]]; 3],
    t: usize,
    nearest: &mut Nearest,
    [low, high]: [f32; 2],
) -> [u64; 2] {
    let of = |v: &[[f32; LANES]]| Many([v[t / LANES][t % LANES]; LANES]);
    let (tx, ty, tz) = (of(x), of(y), of(z));
    let (mut far, mut near) = (0, 0);
    for (b, to) in nearest.iter_mut().enumerate().take(x.len()) {
        let c = Many(x[b])
            .mul(tx)
            .add(Many(y[b]).mul(ty))
            .add(Many(z[b]).mul(tz))
            .0;
        let was = *to;
        let mut now = [0f32; LANES];
        for l in 0..LANES {
            // (one that is no number stays, whatever comes after it)
            let keep = (c[l] <= was[l]) | was[l].is_nan();
            now[l] = if keep { was[l] } else { c[l] };
        }
        let mut flags = [0u8; LANES];
        for l in 0..LANES {
            flags[l] = u8::from(now[l] < low);
        }
        far |= bits(flags) << (b * LANES);
        for l in 0..LANES {
            flags[l] = u8::from(now[l] > high);
        }
        near |= bits(flags) << (b * LANES);
        *to = now;
    }
    [far, near]
}

/// A ring as FreeSurfer looks at it.
#[derive(Clone, Copy)]
struct Exact<'a> {
    at: &'a [Four],
    from: usize,
    near: &'a [u32],
}

impl Exact<'_> {
    fn way(&self, i: usize) -> ([f32; 3], f64) {
        let (p, q) = (&self.at[self.from], &self.at[self.near[i] as usize]);
        let d = [q[0] - p[0], q[1] - p[1], q[2] - p[2]];
        let [x, y, z] = d.map(f64::from);
        (d, (x * x + y * y + z * z).sqrt())
    }

    /// The cosine of the angle between two of the ring's vertices, as FreeSurfer has it before its arccosine.
    fn cosine(&self, (a, long): ([f32; 3], f64), t: usize) -> f64 {
        let (b, other) = self.way(t);
        let dot = f64::from((a[0] * b[0] + a[1] * b[1]) + a[2] * b[2]);
        let norm = long * other;
        if norm < f64::from(f32::EPSILON) {
            // (any limit is above their angle, 0)
            return 2.0;
        }
        // (a product longer than the two lengths': its own size stands for them)
        (dot / norm).clamp(-1.0, 1.0)
    }

    /// Whether vertex `i` is too near to one of those taken.
    #[cold]
    #[inline(never)]
    fn is_near(&self, i: usize, taken: &[u8], limit: &Limit) -> bool {
        let way = self.way(i);
        (taken.iter()).any(|&t| self.cosine(way, t.into()) > limit.cosine)
    }

    /// `count` vertices of a ring of any size.
    #[cold]
    #[inline(never)]
    fn draw(&self, count: usize, numbers: &mut Numbers, limits: &[Limit], to: &mut Vec<u32>) {
        let n = self.near.len();
        let ways: Vec<_> = (0..n).map(|i| self.way(i)).collect();
        let mut nearest = vec![f64::NEG_INFINITY; n];
        let mut free = vec![true; n];
        let mut limit = 0;
        for _ in 0..count {
            let mut tries = 0;
            let t = loop {
                let i = (f64::from(numbers.next()) * (n - 1) as f64 + 0.5) as usize;
                if !free[i] {
                    continue;
                }
                let is_near = nearest[i] > limits[limit].cosine;
                tries += 1;
                if tries > n {
                    // (the draw that is taken counts too, and one beyond the last limit is taken)
                    limit = (limit + 1).min(limits.len() - 1);
                    tries = 0;
                }
                if !is_near || limits[limit].is_none {
                    break i;
                }
            };
            free[t] = false;
            to.push(self.near[t]);
            for (way, to) in ways.iter().zip(&mut nearest) {
                *to = self.cosine(*way, t).max(*to);
            }
        }
    }
}

/// The rings whose vertices have a bit each of one number.
const FEW: usize = 64;
/// The draws looked at together.
const DRAWS: usize = 16;

/// For each vertex of a ring the largest cosine to one of those taken.
type Nearest = [[f32; LANES]; FEW / LANES];

#[inline(always)]
fn all_bits(flags: &[u8; FEW]) -> u64 {
    let four = flags.as_chunks::<16>().0;
    bits(four[0]) | bits(four[1]) << 16 | bits(four[2]) << 32 | bits(four[3]) << 48
}

/// Sixteen bytes of 0 or 1 as sixteen bits.
#[inline(always)]
fn bits(flags: [u8; 16]) -> u64 {
    let eight = |k: usize| {
        let b = u64::from_le_bytes(flags.as_chunks::<8>().0[k]);
        // (byte k's one to bit 56 + k)
        b.wrapping_mul(0x0102_0408_1020_4080) >> 56
    };
    eight(0) | eight(1) << 8
}

/// The draws from a ring of at most [`FEW`] vertices.
struct Ring<'a> {
    exact: Exact<'a>,
    /// Its vertices less one.
    range: f64,
    limits: &'a [Limit],
    /// The limit in force; it stays for the rest of the ring.
    limit: usize,
    taken: [u8; FEW],
    count: usize,
    /// A bit for each vertex not taken yet.
    free: u64,
}

impl Ring<'_> {
    /// A bit for each vertex not taken that is far enough from those taken.
    #[inline(always)]
    fn open(&self, nearest: &Nearest) -> u64 {
        let limit = &self.limits[self.limit];
        // (all at once, whatever the ring's size: one loop of a fixed length)
        let nearest: &[f32; FEW] = nearest.as_flattened().try_into().unwrap();
        let mut flags = [0u8; FEW];
        for l in 0..FEW {
            flags[l] = u8::from(nearest[l] < limit.low);
        }
        let far = all_bits(&flags);
        for l in 0..FEW {
            flags[l] = u8::from(nearest[l] > limit.high);
        }
        self.sure([far, all_bits(&flags)])
    }

    /// The same from the bits of those that are surely far, and surely near.
    #[inline(always)]
    fn sure(&self, [mut far, near]: [u64; 2]) -> u64 {
        // (beyond the last limit every draw is taken, one in the same place as another too)
        if self.limits[self.limit].is_none {
            return self.free;
        }
        let mut unsure = self.free & !far & !near;
        while unsure != 0 {
            let i = unsure.trailing_zeros();
            unsure &= unsure - 1;
            let taken = &self.taken[..self.count];
            let limit = &self.limits[self.limit];
            if !self.exact.is_near(i as usize, taken, limit) {
                far |= 1 << i;
            }
        }
        far & self.free
    }

    /// Too many draws were refused: the next limit, and the vertices open under it.
    #[inline(always)]
    fn give_way(&mut self, nearest: &Nearest) -> u64 {
        self.limit = (self.limit + 1).min(self.limits.len() - 1);
        self.open(nearest)
    }

    /// The next vertex drawn that is not too near to those taken: sixteen numbers looked at together, those behind the one that is taken
    /// again the next time. A draw of one that is taken does not count, and more draws than the ring has vertices make the limit weaker.
    #[inline(always)]
    fn draw(&mut self, numbers: &mut Numbers, nearest: &Nearest, mut open: u64) -> usize {
        let n = self.range as u32 + 1;
        let mut tries = 0;
        loop {
            let Some(some) = numbers.now[numbers.at..].first_chunk::<DRAWS>() else {
                // (the end of the numbers at hand, one by one)
                let i = (f64::from(numbers.next()) * self.range + 0.5) as usize;
                let is_far = open >> i & 1 == 1;
                tries += (self.free >> i & 1) as u32;
                if tries > n {
                    open = self.give_way(nearest);
                    tries = 0;
                    if self.limits[self.limit].is_none {
                        return i;
                    }
                }
                if is_far {
                    return i;
                }
                continue;
            };
            const TWO_52: f64 = 4_503_599_627_370_496.0;
            let mut place = [0u64; DRAWS];
            for (to, &x) in place.iter_mut().zip(some) {
                // (cut towards 0 without a conversion, which would be made one by one)
                let x = f64::from(x) * self.range + 0.5;
                let sum = x + TWO_52;
                *to = (sum.to_bits() & 0xffff) - u64::from(sum - TWO_52 > x);
            }
            let (mut hits, mut counted) = ([0u8; DRAWS], [0u8; DRAWS]);
            for l in 0..DRAWS {
                hits[l] = (open >> (place[l] & 63) & 1) as u8;
                counted[l] = (self.free >> (place[l] & 63) & 1) as u8;
            }
            let (hits, counted) = (bits(hits), bits(counted));
            // the first one that is far enough, or the one with which there were too many
            let first = hits.trailing_zeros().min(DRAWS as u32);
            let used = if first < DRAWS as u32 {
                first + 1
            } else {
                first
            };
            let seen = (counted & ((1u64 << used) - 1)).count_ones();
            if tries + seen <= n {
                tries += seen;
                numbers.at += used as usize;
                if first < DRAWS as u32 {
                    return place[first as usize] as usize;
                }
                continue;
            }
            // the limit grows weaker within these: up to that one
            let mut l = 0;
            for _ in tries..n {
                l += (counted >> l).trailing_zeros() + 1;
            }
            l += (counted >> l).trailing_zeros();
            numbers.at += l as usize + 1;
            open = self.give_way(nearest);
            tries = 0;
            // (the draw that is taken counts too, and one beyond the last limit is taken)
            if hits >> l & 1 == 1 || self.limits[self.limit].is_none {
                return place[l as usize] as usize;
            }
        }
    }
}

/// One thread's share: the draws for the vertices walked around before, or a walk around the next ones.
enum Job<'a, 'b> {
    Draw(&'a [Walked], usize, &'a mut Numbers<'b>, &'a mut Lists),
    Walk(usize, usize, &'a mut Walked),
}

/// Why FreeSurfer's lists have no room for a vertex's neighbours.
pub(crate) enum Refused {
    /// Beside so many of its own.
    Lists { own: usize, vertex: usize },
    /// The rings around a vertex.
    Walk,
}

/// The neighbours a vertex's list can count, and the vertices a walk around it may find.
const LONGEST: usize = 32_767;
const FARTHEST: usize = 20_000;

/// Whether a vertex has more neighbours than there is room for.
fn check(
    s: &Shape,
    w: &Walked,
    first: usize,
    hops: u8,
    rings: usize,
    count: usize,
) -> Option<Refused> {
    w.rings.chunks(rings).enumerate().find_map(|(i, of)| {
        let vertex = first + i;
        let own = s.rings.within(vertex, hops).len();
        let stored = of
            .iter()
            .map(|[_, n]| (*n as usize).min(count))
            .sum::<usize>();
        if own + stored > LONGEST {
            return Some(Refused::Lists { own, vertex });
        }
        let found = of.iter().map(|[_, n]| *n as usize).sum::<usize>();
        (found > FARTHEST).then_some(Refused::Walk)
    })
}

/// The lists of `-distances rings count`: `count` vertices of every ring up to `rings` after each vertex's own `hops` rings; `ahead`: the
/// stream of random numbers from where the program stands.
pub(crate) fn sampled(
    s: &Shape,
    hops: u8,
    rings: usize,
    count: usize,
    mut ahead: NumbersAhead,
    threads: usize,
) -> Result<Lists, Refused> {
    const PIECE: usize = 64;
    let n = s.vertices();
    let mut lists = Lists::with_room(n, 37 + rings * count);
    let limits = Limit::all(count as i32);
    let walk = Walk {
        edges: &Edges::new(s),
        at: &s.at,
        rings,
    };
    // (a walk needs a number a vertex; one set of them for each walk under way)
    let walkers: Mutex<Vec<Walker>> = Mutex::new(Vec::new());
    let walker = || {
        let spare = walkers.lock().ok().and_then(|mut w| w.pop());
        spare.unwrap_or_else(|| Walker {
            met: vec![0; n],
            now: 0,
        })
    };
    let mut go = |numbers: &mut Numbers| -> Result<(), Refused> {
        let pieces = if threads <= 1 { 1 } else { 4 * threads };
        let (mut done, mut next) = (Vec::new(), Vec::new());
        // (the first vertex of those walked around and of the next ones)
        let (mut before, mut first) = (0, 0);
        while first < n || !done.is_empty() {
            let left = (n - first).div_ceil(PIECE).min(pieces);
            next.resize_with(left, Walked::default);
            let mut jobs = Vec::new();
            for (k, w) in done.iter().enumerate() {
                if let Some(refused) = check(s, w, before + k * PIECE, hops, rings, count) {
                    return Err(refused);
                }
            }
            if !done.is_empty() {
                jobs.push(Job::Draw(&done, before, numbers, &mut lists));
            }
            for (k, to) in next.iter_mut().enumerate() {
                let from = first + k * PIECE;
                jobs.push(Job::Walk(from, (from + PIECE).min(n), to));
            }
            each(threads, jobs, |job| match job {
                Job::Draw(walked, mut first, numbers, to) => {
                    // B:draws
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
                            to,
                        });
                        first += w.rings.len() / rings;
                    }
                    // E:draws
                }
                Job::Walk(from, end, to) => {
                    // B:walks
                    to.clear();
                    let mut walker = walker();
                    for v in from..end {
                        walker.walk(&walk, v as u32, to);
                    }
                    if let Ok(mut w) = walkers.lock() {
                        w.push(walker);
                    }
                    // E:walks
                }
            });
            before = first;
            first = (first + left * PIECE).min(n);
            std::mem::swap(&mut done, &mut next);
        }
        Ok(())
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
        })?;
        return Ok(lists);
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
        })
    })?;
    Ok(lists)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bit_for_each_byte() {
        for k in 0..1u64 << 16 {
            let flags = std::array::from_fn(|l| (k >> l & 1) as u8);
            assert_eq!(bits(flags), k);
        }
    }

    /// The cosine on either side of which an angle is, or is not, below a limit.
    #[test]
    fn limits_split_the_cosines() {
        for limit in Limit::all(10).iter().zip(0..).take(12) {
            let (limit, k) = limit;
            let angle = (0..k).fold((0.9 * 2.0 * std::f64::consts::PI / 10.0) as f32, |a, _| {
                a * 0.75
            });
            assert!((math::acos(limit.cosine) as f32) >= angle);
            assert!((math::acos(limit.cosine.next_up()) as f32) < angle);
        }
    }
}
