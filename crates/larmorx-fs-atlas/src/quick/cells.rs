// SPDX-License-Identifier: Apache-2.0
//! The barrier (§4.4, §4.7 step 4) and the smoothness (§4.4, §4.7 step 3) of the quick way (relay 51), slab by slab.
//!
//! **One pass gives the energy and the direction.** A cell's volume, its exponential and the areas its edges span serve
//! both, so an energy costs next to nothing beside the direction that is wanted at the same places anyway. Each
//! cell is visited once and hands its parts to its four corners.
//!
//! **A whole line for the price of one place.** Along `p + t g` a cell's volume is a cubic in `t`: its four coefficients
//! are made once, and every size tried costs a cubic and an exponential a cell ([`Gap`]).
//!
//! **The smoothness in one product.** Over the grid, `sum_i sum_q |d_q - d_i|^2 = -2 sum_i d_i . sum_q (d_q - d_i)`: each
//! node is taken as a neighbour as often as it has some, at the faces too, where a neighbour past the grid is the
//! face's own node. So the sum the direction needs gives the energy.
//!
//! Volumes and exponentials are in single precision, sixteen cells at a time with AVX-512; every sum over cells has the
//! same sixteen lanes in every copy, so the bits do not depend on the processor.

use larmorx_core::wide::Kernel;

use super::lanes::{V, cells, cross, dot, plus, sum_lanes};
use crate::reg::{D3, P3};

const L: usize = 16;

/// A field's three components, each a list.
pub type C3<T> = [Vec<T>; 3];

fn sized<T: Clone + Default>(v: &mut C3<T>, n: usize) {
    for v in v {
        v.resize(n, T::default());
    }
}

#[inline(always)]
fn row<T>(v: &C3<T>, at: usize, n: usize) -> [&[T]; 3] {
    v.each_ref().map(|v| &v[at..at + n])
}

#[inline(always)]
fn row_mut<T>(v: &mut C3<T>, at: usize, n: usize) -> [&mut [T]; 3] {
    v.each_mut().map(|v| &mut v[at..at + n])
}

/// Every cell's sharpness over its original volume, `k / o`, 0 where a node has no such cell: the first cells, the
/// second ones.
pub struct Cells {
    pub k: f64,
    pub first: Vec<f32>,
    pub second: Vec<f32>,
}

impl Cells {
    /// `None` where an original volume is not above 0.
    pub fn new(k: f64, first: &[f32], second: &[f32]) -> Option<Cells> {
        let of = |o: &[f32]| -> Option<Vec<f32>> {
            let share = |&o: &f32| match o {
                o if o.is_nan() => Some(0.0),
                o if o > 0.0 => Some((k / f64::from(o)) as f32).filter(|v| v.is_finite()),
                _ => None,
            };
            o.iter().map(share).collect()
        };
        Some(Cells {
            k,
            first: of(first)?,
            second: of(second)?,
        })
    }
}

// ------------------------------------------------------------------------------- places and edges

/// A slab's places by component, `p` as they are.
#[inline(always)]
fn places(p: &[P3], [x, y, z]: [&mut [f64]; 3]) {
    let n = p.len();
    let (x, y, z) = (&mut x[..n], &mut y[..n], &mut z[..n]);
    for i in 0..n {
        (x[i], y[i], z[i]) = (p[i][0], p[i][1], p[i][2]);
    }
}

#[inline(always)]
fn components(g: &[D3], [x, y, z]: [&mut [f32]; 3]) {
    let n = g.len();
    let (x, y, z) = (&mut x[..n], &mut y[..n], &mut z[..n]);
    for i in 0..n {
        (x[i], y[i], z[i]) = (g[i][0], g[i][1], g[i][2]);
    }
}

/// The edges between two rows of places.
#[inline(always)]
fn edges(from: [&[f64]; 3], to: [&[f64]; 3], out: [&mut [f32]; 3]) {
    for ((from, to), out) in from.into_iter().zip(to).zip(out) {
        between(from, to, out);
    }
}

#[inline(always)]
fn between(from: &[f64], to: &[f64], out: &mut [f32]) {
    let n = out.len();
    let (from, to) = (&from[..n], &to[..n]);
    for i in 0..n {
        out[i] = (to[i] - from[i]) as f32;
    }
}

#[inline(always)]
fn differences(from: [&[f32]; 3], to: [&[f32]; 3], out: [&mut [f32]; 3]) {
    for ((from, to), out) in from.into_iter().zip(to).zip(out) {
        let n = out.len();
        let (from, to) = (&from[..n], &to[..n]);
        for i in 0..n {
            out[i] = to[i] - from[i];
        }
    }
}

/// Places moved by `by g`, and by `k` times their last move with `k`; their whole move into `last`.
pub struct Move<'a> {
    pub p: &'a mut [f64],
    pub last: &'a mut [f32],
    pub g: &'a [f32],
    pub by: f32,
    pub k: Option<f32>,
}

impl Kernel for Move<'_> {
    type Out = ();

    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        match self.k {
            None => moved(self.p, self.last, self.g, |g, _| self.by * g),
            Some(k) => moved(self.p, self.last, self.g, |g, last| self.by * g + k * last),
        }
    }
}

#[inline(always)]
fn moved(p: &mut [f64], last: &mut [f32], g: &[f32], by: impl Fn(f32, f32) -> f32) {
    let n = p.len();
    let (last, g) = (&mut last[..n], &g[..n]);
    for i in 0..n {
        let d = by(g[i], last[i]);
        last[i] = d;
        p[i] += f64::from(d);
    }
}

// ------------------------------------------------------------------------------- the barrier

/// `exp(-v)` for `v` from 0 to 87, within about a unit in the last place of single precision.
#[inline(always)]
fn exp_minus(v: f32) -> f32 {
    // 1.5 * 2^23: its sum with a number below 2^22 holds the nearest whole number in its low bits
    const ROUND: f32 = 12582912.0;
    // ln 2 in two parts, the first of nine bits (n times it is exact)
    const LN2_HIGH: f32 = 0.693_359_4;
    const LN2_LOW: f32 = -2.121_944_4e-4;
    let t = v * std::f32::consts::LOG2_E + ROUND;
    let n = t - ROUND;
    let r = (v - n * LN2_HIGH) - n * LN2_LOW;
    let r2 = r * r;
    let a = (1.0 / 2.0 - r * (1.0 / 6.0)) + r2 * (1.0 / 24.0 - r * (1.0 / 120.0));
    let b = 1.0 / 720.0 - r * (1.0 / 5040.0);
    let scale = f32::from_bits(127u32.wrapping_sub(t.to_bits()) << 23);
    (1.0 + (r2 * (a + (r2 * r2) * b) - r)) * scale
}

/// What a row's cells are wanted for.
#[derive(Clone, Copy, PartialEq, Eq)]
enum For {
    Energy,
    Direction,
    Both,
}

/// The barriers of the cells looked at, in lanes, and how many of them are folded.
#[derive(Clone, Copy)]
struct Barriers {
    sum: [f64; L],
    folded: [f32; L],
}

impl Barriers {
    const NONE: Barriers = Barriers {
        sum: [0.0; L],
        folded: [0.0; L],
    };

    fn total(self) -> (f64, bool) {
        (sum_lanes(self.sum), self.folded.iter().any(|&n| n > 0.0))
    }
}

/// Sixteen cells with `v = k a / o` and `share = k / o` (0: no cell): their barriers `log(1 + exp(-v))` added to `sum`
/// (`high` where `v` is below -200, §4.4's FS-272), their weights in the direction, `by k / o / (1 + exp(v))`, into
/// `w`; the folded ones counted.
///
/// (The compiler makes vectors of loops like these over sixteen lanes, sums and counts in single precision among them;
/// what is gathered over the lanes is gathered once a slab.)
#[inline(always)]
fn sixteen(
    (v, share): (&[f32; L], &[f32; L]),
    (what, by, high): (For, f32, f32),
    (sum, folded): (&mut [f32; L], &mut [f32; L]),
    w: &mut [f32; L],
) {
    let mut e = [0.0f32; L];
    for l in 0..L {
        let a = v[l].abs();
        // (no number here becomes so small that the processor takes a detour for it: below 1e-38)
        e[l] = exp_minus(if a < 80.0 { a } else { 80.0 });
    }
    // 1 / (1 + e) and 1 / (2 + e), in one division
    let mut one = [0.0f32; L];
    let mut two = [0.0f32; L];
    for l in 0..L {
        let (a, b) = (1.0 + e[l], 2.0 + e[l]);
        let q = 1.0 / (a * b);
        one[l] = q * b;
        two[l] = q * a;
    }
    if what != For::Energy {
        for l in 0..L {
            let part = share[l] * by * one[l];
            w[l] = if v[l] >= 0.0 { part * e[l] } else { part };
        }
    }
    if what == For::Direction {
        return;
    }
    for l in 0..L {
        // log(1 + e) = 2 atanh(e / (2 + e))
        let s = e[l] * two[l];
        let root = if s > 1e-15 { s } else { 1e-15 };
        let s2 = root * root;
        let top = 1.0 / 9.0 + s2 * (1.0 / 11.0 + s2 * (1.0 / 13.0));
        let low = 1.0 / 3.0 + s2 * (1.0 / 5.0 + s2 * (1.0 / 7.0 + s2 * top));
        let near = 2.0 * s * (1.0 + s2 * low);
        let t = near + if v[l] < 0.0 { -v[l] } else { 0.0 };
        let t = if v[l] < -200.0 { high } else { t };
        sum[l] += if share[l] != 0.0 { t } else { 0.0 };
    }
    for l in 0..L {
        folded[l] += if (v[l] <= 0.0) & (share[l] != 0.0) {
            1.0
        } else {
            0.0
        };
    }
}

/// [`sixteen`] for a row.
#[inline(always)]
fn barriers(v: &[f32], share: &[f32], how: (For, f32, f32), w: &mut [f32], to: &mut Barriers) {
    let mut sum = [0.0f32; L];
    let mut folded = to.folded;
    let (vs, v_rest) = v.as_chunks::<L>();
    let (shares, share_rest) = share.as_chunks::<L>();
    let (ws, w_rest) = w.as_chunks_mut::<L>();
    for ((v, share), w) in vs.iter().zip(shares).zip(ws) {
        sixteen((v, share), how, (&mut sum, &mut folded), w);
    }
    if !v_rest.is_empty() {
        let mut w = [0.0; L];
        let (v, share) = (padded(v_rest), padded(share_rest));
        sixteen((&v, &share), how, (&mut sum, &mut folded), &mut w);
        w_rest.copy_from_slice(&w[..w_rest.len()]);
    }
    to.folded = folded;
    for l in 0..L {
        to.sum[l] += f64::from(sum[l]);
    }
}

#[inline(always)]
fn padded(r: &[f32]) -> [f32; L] {
    let mut a = [0.0f32; L];
    a[..r.len()].copy_from_slice(r);
    a
}

/// `share` times the volumes the edges `x`, `y` and `z` span.
#[inline(always)]
fn volumes<const N: usize>([x, y, z]: [[&[f32]; 3]; 3], share: &[f32], out: &mut [f32]) {
    let mut i = 0;
    while i + N <= out.len() {
        let [x, y, z] = cells::<N>([x, y, z], i);
        (V::at(share, i) * dot(cross(y, z), x)).put(out, i);
        i += N;
    }
    for i in i..out.len() {
        let [x, y, z] = cells::<1>([x, y, z], i);
        (V::<1>::at(share, i) * dot(cross(y, z), x)).put(out, i);
    }
}

/// A first cell's parts in the directions: `w` times its areas to the corners after it, minus their sum to its own.
/// `beside` is written, the others added to; the parts for the node after it along the row go to `after`, a place
/// ahead.
#[inline(always)]
fn first_parts<const N: usize>(
    [x, y, z]: [[&[f32]; 3]; 3],
    w: &[f32],
    own: &mut [&mut [f32]; 3],
    below: &mut [&mut [f32]; 3],
    beside: &mut [&mut [f32]; 3],
    after: &mut [&mut [f32]; 3],
    from: usize,
) -> usize {
    let mut i = from;
    while i + N <= w.len() {
        let [ex, ey, ez] = cells::<N>([x, y, z], i);
        let d = [cross(ey, ez), cross(ez, ex), cross(ex, ey)];
        let w = V::at(w, i);
        for a in 0..3 {
            let part = [w * d[0][a], w * d[1][a], w * d[2][a]];
            (V::at(own[a], i) - (part[0] + part[1] + part[2])).put(own[a], i);
            part[0].put(beside[a], i);
            (V::at(below[a], i) + part[1]).put(below[a], i);
            part[2].put(after[a], i + 1);
        }
        i += N;
    }
    i
}

/// A second cell's: `w` times its areas' sum to its own node, minus each to the corners before it.
#[inline(always)]
fn second_parts<const N: usize>(
    [x, y, z]: [[&[f32]; 3]; 3],
    w: &[f32],
    own: &mut [&mut [f32]; 3],
    above: &mut [&mut [f32]; 3],
    beside: &mut [&mut [f32]; 3],
    before: &mut [&mut [f32]; 3],
    from: usize,
) -> usize {
    let mut i = from;
    while i + N <= w.len() {
        let [ex, ey, ez] = cells::<N>([x, y, z], i);
        let d = [cross(ey, ez), cross(ez, ex), cross(ex, ey)];
        let w = V::at(w, i);
        for a in 0..3 {
            let part = [w * d[0][a], w * d[1][a], w * d[2][a]];
            (V::at(own[a], i) + (part[0] + part[1] + part[2])).put(own[a], i);
            (V::at(beside[a], i) - part[0]).put(beside[a], i);
            (V::at(above[a], i) - part[1]).put(above[a], i);
            part[2].put(before[a], i);
        }
        i += N;
    }
    i
}

/// `w` times a first cell's area across x alone, written: what a task's first slab takes from the one before it.
#[inline(always)]
fn first_beside<const N: usize>(
    [y, z]: [[&[f32]; 3]; 2],
    w: &[f32],
    out: &mut [&mut [f32]; 3],
    from: usize,
) -> usize {
    let mut i = from;
    while i + N <= w.len() {
        let d = cross(V::<N>::three(y, i), V::three(z, i));
        let w = V::at(w, i);
        for a in 0..3 {
            (w * d[a]).put(out[a], i);
        }
        i += N;
    }
    i
}

#[inline(always)]
fn second_beside<const N: usize>(
    [y, z]: [[&[f32]; 3]; 2],
    w: &[f32],
    out: &mut [&mut [f32]; 3],
    from: usize,
) -> usize {
    let mut i = from;
    while i + N <= w.len() {
        let d = cross(V::<N>::three(y, i), V::three(z, i));
        let w = V::at(w, i);
        for a in 0..3 {
            (V::at(out[a], i) - w * d[a]).put(out[a], i);
        }
        i += N;
    }
    i
}

/// `$f` for the whole of a row: with the copy's lanes, then one at a time.
macro_rules! whole_row {
    ($bytes:expr, $f:ident($($a:expr),*)) => {{
        let i = match $bytes {
            64 => $f::<16>($($a,)* 0),
            32 => $f::<8>($($a,)* 0),
            _ => $f::<4>($($a,)* 0),
        };
        $f::<1>($($a,)* i);
    }};
}

macro_rules! volumes_of {
    ($bytes:expr, $e:expr, $share:expr, $out:expr) => {
        match $bytes {
            64 => volumes::<16>($e, $share, $out),
            32 => volumes::<8>($e, $share, $out),
            _ => volumes::<4>($e, $share, $out),
        }
    };
}

/// One task's memory.
#[derive(Default)]
pub struct Task {
    /// The places of the slab at hand and of the next one.
    place: [C3<f64>; 2],
    /// The edges from the slab before to this one.
    x: C3<f32>,
    /// The edges to the row before, to the next row; to the next slab; along the row (one before it first).
    y: [C3<f32>; 2],
    next: C3<f32>,
    z: C3<f32>,
    volume: Vec<f32>,
    w: Vec<f32>,
    beside: C3<f32>,
    /// The directions of the slab before, of this one, of the next one, as far as their cells are visited.
    acc: [C3<f32>; 3],
    /// The displacements of the slab before and of this one; the sums over a slab's nine nodes around each node: of the
    /// two slabs before and of this one.
    d: [C3<f64>; 2],
    around: [C3<f64>; 3],
    z_sums: C3<f64>,
}

/// What a task does with a slab.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Part {
    /// The slab before the task's first: only what its first cells push into that one.
    Before,
    Own,
    /// The slab after the task's last: only what its second cells push back.
    After,
}

impl Task {
    pub fn size(&mut self, [ny, nz]: [usize; 2]) {
        let n = ny * nz;
        for v in self
            .place
            .iter_mut()
            .chain(&mut self.d)
            .chain(&mut self.around)
        {
            sized(v, n);
        }
        for v in self.acc.iter_mut().chain([&mut self.x]) {
            sized(v, n);
        }
        sized(&mut self.z_sums, 3 * nz);
        let rows = self.y.iter_mut();
        for v in rows.chain([&mut self.next, &mut self.z, &mut self.beside]) {
            sized(v, nz + 1);
        }
        for v in [&mut self.volume, &mut self.w] {
            v.resize(nz, 0.0);
        }
    }

    /// The grid's first slab takes nothing from one before it.
    pub fn nothing_before(&mut self) {
        self.acc[1].iter_mut().for_each(|v| v.fill(0.0));
    }

    /// The slab done moves on: the next one is at hand.
    pub fn turn(&mut self) {
        self.place.swap(0, 1);
        self.d.swap(0, 1);
        self.around.rotate_left(1);
        self.acc.rotate_left(1);
    }

    /// The directions of the slab before the one at hand, for the terms that add to them by node.
    pub fn directions(&mut self) -> [&mut [f32]; 3] {
        self.acc[0].each_mut().map(|v| &mut v[..])
    }
}

/// The places of a slab, into the memory of the slab at hand (`which` 0) or of the next one (1).
pub struct Fill<'a> {
    pub t: &'a mut Task,
    pub which: usize,
    pub p: &'a [P3],
}

impl Kernel for Fill<'_> {
    type Out = ();

    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        let to = self.t.place[self.which].each_mut().map(|v| &mut v[..]);
        places(self.p, to);
    }
}

/// The cells of slab `x`: their barrier and what they push on its nodes and its neighbours'.
pub struct Slab<'a> {
    pub t: &'a mut Task,
    pub dims: [usize; 3],
    pub x: usize,
    pub part: Part,
    pub cells: &'a Cells,
    /// The barrier's weight in the direction.
    pub weight: f32,
}

impl Kernel for Slab<'_> {
    type Out = (f64, bool);

    #[inline(always)]
    fn run<const BYTES: usize>(self) -> (f64, bool) {
        let Slab {
            t,
            dims: [nx, ny, nz],
            x,
            part,
            cells,
            weight,
        } = self;
        let (own, after) = (part == Part::Own, part == Part::After);
        let mut sums = Barriers::NONE;
        let what = if own { For::Both } else { For::Direction };
        let [before_acc, acc, next_acc] = &mut t.acc;
        for y in 0..ny {
            let r = y * nz;
            let at = (x * ny + y) * nz;
            // the row's edges: along it, to the next row, to the next slab
            let place = row(&t.place[0], r, nz);
            for v in &mut t.z {
                (v[0], v[nz]) = (0.0, 0.0);
            }
            let [here, next] = neighbours(place);
            edges(here, next, row_mut(&mut t.z, 1, nz - 1));
            t.y.swap(0, 1);
            if y + 1 < ny {
                let below = row(&t.place[0], r + nz, nz);
                edges(place, below, row_mut(&mut t.y[1], 0, nz));
            }
            if part != Part::After && x + 1 < nx {
                let beside = row(&t.place[1], r, nz);
                edges(place, beside, row_mut(&mut t.next, 0, nz));
            }
            // the second cells: from the nodes before to this one
            if part != Part::Before && x > 0 && y > 0 {
                let share = &cells.second[at..at + nz];
                let e = [row(&t.x, r, nz), row(&t.y[0], 0, nz), row(&t.z, 0, nz)];
                volumes_of!(BYTES, e, share, &mut t.volume);
                let how = (what, weight, 200.0);
                barriers(&t.volume, share, how, &mut t.w, &mut sums);
                let mut beside = row_mut(before_acc, r, nz);
                if after {
                    whole_row!(BYTES, second_beside([e[1], e[2]], &t.w, &mut beside));
                } else {
                    let [ax, ay, az] = acc.each_mut().map(|v| v[r - nz..r + nz].split_at_mut(nz));
                    let (mut above, mut own) = ([ax.0, ay.0, az.0], [ax.1, ay.1, az.1]);
                    let mut back = row_mut(&mut t.beside, 0, nz);
                    whole_row!(
                        BYTES,
                        second_parts(e, &t.w, &mut own, &mut above, &mut beside, &mut back)
                    );
                    for (own, back) in own.into_iter().zip(back) {
                        take_away(&mut own[..nz - 1], &back[1..]);
                    }
                }
            }
            // the first ones: from this node to the ones after it
            if part != Part::After && x + 1 < nx {
                let mut beside = row_mut(next_acc, r, nz);
                if y + 1 < ny {
                    let share = &cells.first[at..at + nz];
                    let e = [row(&t.next, 0, nz), row(&t.y[1], 0, nz), row(&t.z, 1, nz)];
                    volumes_of!(BYTES, e, share, &mut t.volume);
                    let how = (what, weight, 0.0);
                    barriers(&t.volume, share, how, &mut t.w, &mut sums);
                    if own {
                        let [ax, ay, az] =
                            acc.each_mut().map(|v| v[r..r + 2 * nz].split_at_mut(nz));
                        let (mut own, mut below) = ([ax.0, ay.0, az.0], [ax.1, ay.1, az.1]);
                        let mut forth = row_mut(&mut t.beside, 0, nz + 1);
                        whole_row!(
                            BYTES,
                            first_parts(e, &t.w, &mut own, &mut below, &mut beside, &mut forth)
                        );
                        for (own, forth) in own.into_iter().zip(forth) {
                            add(&mut own[1..], &forth[1..nz]);
                        }
                    } else {
                        whole_row!(BYTES, first_beside([e[1], e[2]], &t.w, &mut beside));
                    }
                } else {
                    beside.into_iter().for_each(|v| v.fill(0.0));
                }
                for (x, next) in row_mut(&mut t.x, r, nz).into_iter().zip(&t.next) {
                    x.copy_from_slice(&next[..nz]);
                }
            }
        }
        sums.total()
    }
}

#[inline(always)]
fn add(to: &mut [f32], v: &[f32]) {
    let n = to.len();
    let v = &v[..n];
    for i in 0..n {
        to[i] += v[i];
    }
}

#[inline(always)]
fn take_away(to: &mut [f32], v: &[f32]) {
    let n = to.len();
    let v = &v[..n];
    for i in 0..n {
        to[i] -= v[i];
    }
}

// ------------------------------------------------------------------------------- the smoothness

/// The displacements of the slab at hand from its nodes' first places `orig`, and their sums over the nine nodes of the
/// slab around each.
pub struct Displaced<'a> {
    pub t: &'a mut Task,
    pub orig: &'a [P3],
    pub dims: [usize; 2],
}

impl Kernel for Displaced<'_> {
    type Out = ();

    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        let Displaced {
            t,
            orig,
            dims: [ny, nz],
        } = self;
        {
            let [x, y, z] = t.place[0].each_ref().map(|v| &v[..]);
            let [dx, dy, dz] = t.d[1].each_mut().map(|v| &mut v[..]);
            displaced([x, y, z], orig, dx, dy, dz);
        }
        for a in 0..3 {
            nine(&t.d[1][a], [ny, nz], &mut t.z_sums[a], &mut t.around[2][a]);
        }
    }
}

#[inline(always)]
fn displaced([x, y, z]: [&[f64]; 3], orig: &[P3], dx: &mut [f64], dy: &mut [f64], dz: &mut [f64]) {
    let n = orig.len();
    let (x, y, z) = (&x[..n], &y[..n], &z[..n]);
    let (dx, dy, dz) = (&mut dx[..n], &mut dy[..n], &mut dz[..n]);
    for i in 0..n {
        dx[i] = x[i] - orig[i][0];
        dy[i] = y[i] - orig[i][1];
        dz[i] = z[i] - orig[i][2];
    }
}

/// The sums of `v` over the nine nodes of a slab around each (past the grid's faces the faces' own), with `three` for
/// three rows' sums along themselves.
#[inline(always)]
fn nine(v: &[f64], [ny, nz]: [usize; 2], three: &mut [f64], out: &mut [f64]) {
    let (mut before, rest) = three.split_at_mut(nz);
    let (mut own, mut after) = rest.split_at_mut(nz);
    along(&v[..nz], own);
    before.copy_from_slice(own);
    for (y, out) in out.chunks_exact_mut(nz).enumerate() {
        if y + 1 < ny {
            along(&v[(y + 1) * nz..(y + 2) * nz], after);
        } else {
            after.copy_from_slice(own);
        }
        sum_of(before, own, after, out);
        (before, own, after) = (own, after, before);
    }
}

#[inline(always)]
fn along(v: &[f64], out: &mut [f64]) {
    let n = out.len();
    out[0] = v[0] + v[0] + v[1.min(n - 1)];
    out[n - 1] = v[n - 1] + v[n - 1] + v[n.max(2) - 2];
    if n < 3 {
        return;
    }
    let (a, b, c) = (&v[..n - 2], &v[1..n - 1], &v[2..n]);
    let out = &mut out[1..n - 1];
    for i in 0..n - 2 {
        out[i] = a[i] + b[i] + c[i];
    }
}

#[inline(always)]
fn sum_of(a: &[f64], b: &[f64], c: &[f64], out: &mut [f64]) {
    let n = out.len();
    let (a, b, c) = (&a[..n], &b[..n], &c[..n]);
    for i in 0..n {
        out[i] = a[i] + b[i] + c[i];
    }
}

/// The slab before the one at hand, whose cells and neighbours are all visited: its smoothness energy, and its
/// directions with the smoothness' part, none longer than `longest`, into `out`.
pub struct Finish<'a> {
    pub t: &'a mut Task,
    /// Whether there is a slab before it, and one after.
    pub beside: [bool; 2],
    pub weight: f64,
    pub longest: f64,
    pub out: [&'a mut [f32]; 3],
    pub nz: usize,
}

impl Kernel for Finish<'_> {
    type Out = f64;

    #[inline(always)]
    fn run<const BYTES: usize>(self) -> f64 {
        let Finish {
            t,
            beside,
            weight,
            longest,
            mut out,
            nz,
        } = self;
        let around = [
            &t.around[usize::from(!beside[0])],
            &t.around[1],
            &t.around[if beside[1] { 2 } else { 1 }],
        ];
        let mut sum = [0.0f64; 8];
        let n = out[0].len();
        for r in (0..n).step_by(nz) {
            for a in 0..3 {
                let [s0, s1, s2] = around.map(|v| &v[a][r..r + nz]);
                let (d, acc) = (&t.d[0][a][r..r + nz], &t.acc[0][a][r..r + nz]);
                smoothed(
                    s0,
                    s1,
                    s2,
                    d,
                    acc,
                    weight / 26.0,
                    &mut out[a][r..r + nz],
                    &mut sum,
                );
            }
            let [x, y, z] = out.each_mut().map(|v| &mut v[r..r + nz]);
            shorten(x, y, z, longest as f32);
        }
        -2.0 * ((sum[0] + sum[1]) + (sum[2] + sum[3]) + ((sum[4] + sum[5]) + (sum[6] + sum[7])))
            / 26.0
    }
}

#[inline(always)]
#[allow(clippy::too_many_arguments)]
fn smoothed(
    s0: &[f64],
    s1: &[f64],
    s2: &[f64],
    d: &[f64],
    acc: &[f32],
    weight: f64,
    out: &mut [f32],
    sum: &mut [f64; 8],
) {
    let n = out.len();
    let (s0, s1, s2, d, acc) = (&s0[..n], &s1[..n], &s2[..n], &d[..n], &acc[..n]);
    for i in 0..n {
        let off = (s0[i] + s1[i] + s2[i]) - 27.0 * d[i];
        out[i] = acc[i] + (weight * off) as f32;
    }
    let whole = n - n % 8;
    for i in (0..whole).step_by(8) {
        for l in 0..8 {
            let i = i + l;
            sum[l] += d[i] * ((s0[i] + s1[i] + s2[i]) - 27.0 * d[i]);
        }
    }
    for i in whole..n {
        sum[i - whole] += d[i] * ((s0[i] + s1[i] + s2[i]) - 27.0 * d[i]);
    }
}

/// Directions longer than `longest` scaled to that length.
#[inline(always)]
fn shorten(x: &mut [f32], y: &mut [f32], z: &mut [f32], longest: f32) {
    let n = x.len();
    let (y, z) = (&mut y[..n], &mut z[..n]);
    let most = longest * longest;
    let mut any = false;
    for i in 0..n {
        any |= x[i] * x[i] + y[i] * y[i] + z[i] * z[i] > most;
    }
    if !any {
        return;
    }
    for i in 0..n {
        let l2 = x[i] * x[i] + y[i] * y[i] + z[i] * z[i];
        let k = if l2 > most { longest / l2.sqrt() } else { 1.0 };
        (x[i], y[i], z[i]) = (x[i] * k, y[i] * k, z[i] * k);
    }
}

// ------------------------------------------------------------------------------- along a line

/// One task's memory for the cells along a line.
#[derive(Default)]
pub struct LineTask {
    place: [C3<f64>; 2],
    g: [C3<f32>; 2],
    /// The edges of the places and of the direction: to the next slab; in either slab to the next row and along the
    /// row.
    x: [C3<f32>; 2],
    y: [[C3<f32>; 2]; 2],
    z: [C3<f32>; 2],
    cubic: [Vec<f32>; 4],
    volume: Vec<f32>,
    w: Vec<f32>,
    sums: Vec<Barriers>,
}

impl LineTask {
    pub fn size(&mut self, [ny, nz]: [usize; 2]) {
        self.place.iter_mut().for_each(|v| sized(v, ny * nz));
        self.g.iter_mut().for_each(|v| sized(v, ny * nz));
        let rows = self.x.iter_mut().chain(&mut self.z);
        for v in rows.chain(self.y.iter_mut().flatten()) {
            sized(v, nz + 1);
        }
        let more = [&mut self.volume, &mut self.w];
        for v in self.cubic.iter_mut().chain(more) {
            v.resize(nz, 0.0);
        }
    }

    pub fn turn(&mut self) {
        self.place.swap(0, 1);
        self.g.swap(0, 1);
    }
}

/// A slab's places and directions, for the slab at hand (`which` 0) or the next one (1).
pub struct FillLine<'a> {
    pub t: &'a mut LineTask,
    pub which: usize,
    pub p: &'a [P3],
    pub g: &'a [D3],
}

impl Kernel for FillLine<'_> {
    type Out = ();

    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        let FillLine { t, which, p, g } = self;
        places(p, t.place[which].each_mut().map(|v| &mut v[..]));
        components(g, t.g[which].each_mut().map(|v| &mut v[..]));
    }
}

/// What a line's cells give for each size.
#[derive(Clone, Copy, Default)]
pub struct Trial {
    pub ll: f64,
    pub barrier: f64,
    pub folded: bool,
}

/// The cells between slab `x` and the next one: slab `x`'s first ones and the next one's second ones, at each of the
/// sizes `sizes`. Gives whether a cell might fold on the way to the smallest size and not there.
pub struct Gap<'a> {
    pub t: &'a mut LineTask,
    pub dims: [usize; 2],
    pub x: usize,
    pub cells: &'a Cells,
    pub sizes: &'a [f32],
    pub out: &'a mut [Trial],
}

/// A row's nodes but the last, and those after each.
#[inline(always)]
fn neighbours<T>(v: [&[T]; 3]) -> [[&[T]; 3]; 2] {
    [v.map(|v| &v[..v.len() - 1]), v.map(|v| &v[1..])]
}

/// The row's edges between two rows of places and of directions.
#[inline(always)]
fn both(
    place: [[&[f64]; 3]; 2],
    g: [[&[f32]; 3]; 2],
    [p_out, g_out]: &mut [C3<f32>; 2],
    [at, n]: [usize; 2],
) {
    edges(place[0], place[1], row_mut(p_out, at, n));
    differences(g[0], g[1], row_mut(g_out, at, n));
}

impl Kernel for Gap<'_> {
    type Out = bool;

    #[inline(always)]
    fn run<const BYTES: usize>(self) -> bool {
        let Gap {
            t,
            dims: [ny, nz],
            x,
            cells,
            sizes,
            out,
        } = self;
        let mut tight = false;
        t.sums.clear();
        t.sums.resize(sizes.len(), Barriers::NONE);
        for y in 0..ny {
            let r = y * nz;
            let of = |s: usize, r: usize| (row(&t.place[s], r, nz), row(&t.g[s], r, nz));
            let ((p0, g0), (p1, g1)) = (of(0, r), of(1, r));
            both([p0, p1], [g0, g1], &mut t.x, [0, nz]);
            for (second, share) in [(false, &cells.first), (true, &cells.second)] {
                // (the first ones reach to the row below, the second ones come from the row above)
                if (second && y == 0) || (!second && y + 1 == ny) {
                    continue;
                }
                let (s, from) = if second { (1, r - nz) } else { (0, r) };
                let at = ((x + s) * ny + y) * nz;
                let share = &share[at..at + nz];
                let ((pa, ga), (pb, gb)) = (of(s, from), of(s, from + nz));
                both([pa, pb], [ga, gb], &mut t.y[0], [0, nz]);
                let (p, g) = of(s, r);
                for v in t.z.iter_mut().flatten() {
                    (v[0], v[nz]) = (0.0, 0.0);
                }
                both(neighbours(p), neighbours(g), &mut t.z, [1, nz - 1]);
                let shift = usize::from(!second);
                let e = [
                    row(&t.x[0], 0, nz),
                    row(&t.y[0][0], 0, nz),
                    row(&t.z[0], shift, nz),
                ];
                let h = [
                    row(&t.x[1], 0, nz),
                    row(&t.y[0][1], 0, nz),
                    row(&t.z[1], shift, nz),
                ];
                {
                    let [c0, c1, c2, c3] = &mut t.cubic;
                    let mut c = [&mut c0[..], &mut c1[..], &mut c2[..], &mut c3[..]];
                    whole_row!(BYTES, cubics(e, h, share, &mut c));
                }
                let c = t.cubic.each_ref().map(|v| &v[..]);
                tight |= may_fold(c, share, sizes[0]);
                for (&size, sums) in sizes.iter().zip(&mut t.sums) {
                    cubic_at(c, size, &mut t.volume);
                    let high = if second { 200.0 } else { 0.0 };
                    let how = (For::Energy, 0.0, high);
                    barriers(&t.volume, share, how, &mut t.w, sums);
                }
            }
        }
        for (sums, out) in t.sums.iter().zip(out) {
            (out.barrier, out.folded) = sums.total();
        }
        tight
    }
}

/// `share` times the volumes that the edges `e + t h` span, by the powers of `t`.
#[inline(always)]
fn cubics<const N: usize>(
    e: [[&[f32]; 3]; 3],
    h: [[&[f32]; 3]; 3],
    share: &[f32],
    out: &mut [&mut [f32]; 4],
    from: usize,
) -> usize {
    let mut i = from;
    while i + N <= share.len() {
        let [x, y, z] = cells::<N>(e, i);
        let [gx, gy, gz] = cells::<N>(h, i);
        let share = V::at(share, i);
        let still = cross(y, z);
        let once = plus(cross(y, gz), cross(gy, z));
        let twice = cross(gy, gz);
        (share * dot(still, x)).put(out[0], i);
        (share * (dot(once, x) + dot(still, gx))).put(out[1], i);
        (share * (dot(twice, x) + dot(once, gx))).put(out[2], i);
        (share * dot(twice, gx)).put(out[3], i);
        i += N;
    }
    i
}

#[inline(always)]
fn cubic_at([a, b, c, d]: [&[f32]; 4], t: f32, out: &mut [f32]) {
    let n = out.len();
    let (a, b, c, d) = (&a[..n], &b[..n], &c[..n], &d[..n]);
    for i in 0..n {
        out[i] = a[i] + t * (b[i] + t * (c[i] + t * d[i]));
    }
}

/// Whether one of the cells has less room than its volume can lose on the way to the size `t`.
#[inline(always)]
fn may_fold([a, b, c, d]: [&[f32]; 4], share: &[f32], t: f32) -> bool {
    let n = share.len();
    let (a, b, c, d) = (&a[..n], &b[..n], &c[..n], &d[..n]);
    let mut any = false;
    for i in 0..n {
        let lost = t * (b[i].abs() + t * (c[i].abs() + t * d[i].abs()));
        any |= (a[i] <= 1.001 * lost + 1e-5) & (share[i] != 0.0);
    }
    any
}

#[cfg(test)]
mod tests {
    use super::*;
    use larmorx_core::wide;

    struct Piece<'a>(usize, &'a [f32], &'a [f32], &'a mut [f32], &'a mut [f32]);
    impl Kernel for Piece<'_> {
        type Out = f64;
        #[inline(always)]
        fn run<const BYTES: usize>(self) -> f64 {
            let Piece(k, v, share, e, w) = self;
            let mut sums = Barriers::NONE;
            match k {
                0 => barriers(v, share, (For::Direction, 1.0, 0.0), w, &mut sums),
                1 => barriers(v, share, (For::Energy, 1.0, 0.0), w, &mut sums),
                2 => barriers(v, share, (For::Both, 1.0, 0.0), w, &mut sums),
                _ => cubic_at([v, v, v, v], 0.3, e),
            }
            sums.total().0
        }
    }

    #[test]
    #[ignore = "a measure, not a test"]
    fn pieces() {
        let v: Vec<f32> = (0..128)
            .map(|i| 8.0 + (i * 37 % 128) as f32 * 0.2)
            .collect();
        let far: Vec<f32> = v.iter().map(|v| v + 20.0).collect();
        let share = vec![2.5f32; 128];
        let (mut e, mut w) = (vec![0.0f32; 128], vec![0.0f32; 128]);
        for (v, name) in [(&v, "near"), (&far, "far")] {
            for k in 0..4 {
                let t = std::time::Instant::now();
                let mut s = 0.0;
                for _ in 0..100_000 {
                    s += wide::run(Piece(k, v, &share, &mut e, &mut w));
                }
                let each = t.elapsed().as_secs_f64() * 1e9 / 100_000.0 / 128.0;
                eprintln!("{each:6.3} ns a node  piece {k} {name} {s:.1e}");
            }
        }
    }
}
