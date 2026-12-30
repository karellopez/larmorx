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

/// A slab's field of three components: a row of the first, the second and the third, then the next row's.
///
/// (A list a component would do for the arithmetic. But lists of a slab's size begin at the same place of a memory page
/// each, so the same row of a dozen of them would fall into the same few places of the processor's first cache and push
/// each other out. Rows side by side do not, and `skip` sets a slab's apart from another's.)
#[derive(Default)]
pub struct Rows<T> {
    v: Vec<T>,
    skip: usize,
    n: usize,
}

impl<T: Copy + Default> Rows<T> {
    /// `rows` rows of `n` nodes, the `k`-th of a task's fields.
    fn size(&mut self, rows: usize, n: usize, k: usize) {
        self.n = n;
        self.skip = (k * 5 % 16) * (256 / size_of::<T>());
        self.v.resize(self.skip + 3 * rows * n, T::default());
    }

    #[inline(always)]
    fn row(&self, y: usize) -> [&[T]; 3] {
        let n = self.n;
        let v = &self.v[self.skip + 3 * y * n..][..3 * n];
        [&v[..n], &v[n..2 * n], &v[2 * n..]]
    }

    #[inline(always)]
    fn row_mut(&mut self, y: usize) -> [&mut [T]; 3] {
        let n = self.n;
        three(&mut self.v[self.skip + 3 * y * n..][..3 * n], n)
    }

    /// Row `y`'s three components in one.
    #[inline(always)]
    fn whole(&self, y: usize) -> &[T] {
        &self.v[self.skip + 3 * y * self.n..][..3 * self.n]
    }

    #[inline(always)]
    fn whole_mut(&mut self, y: usize) -> &mut [T] {
        &mut self.v[self.skip + 3 * y * self.n..][..3 * self.n]
    }

    /// Row `y` and the one after it.
    #[inline(always)]
    fn two_rows(&mut self, y: usize) -> [[&mut [T]; 3]; 2] {
        let n = self.n;
        let (a, b) = self.v[self.skip + 3 * y * n..][..6 * n].split_at_mut(3 * n);
        [three(a, n), three(b, n)]
    }

    /// All rows, from the first on.
    fn all(&mut self) -> &mut [T] {
        &mut self.v[self.skip..]
    }
}

#[inline(always)]
fn three<T>(v: &mut [T], n: usize) -> [&mut [T]; 3] {
    let (x, rest) = v.split_at_mut(n);
    let (y, z) = rest.split_at_mut(n);
    [x, y, z]
}

/// The components of a row `n` nodes long whose edges along itself are `z`: those from each node on (`from` 1), or
/// those to each node (0). (The edge across a component's end belongs to no cell.)
#[inline(always)]
fn along_row(z: &[f32], from: usize, n: usize) -> [&[f32]; 3] {
    let z = &z[from..from + 3 * n];
    [&z[..n], &z[n..2 * n], &z[2 * n..]]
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

/// The edges between two rows of places, all components in one loop.
#[inline(always)]
fn edges(from: &[f64], to: &[f64], out: &mut [f32]) {
    let n = out.len();
    let (from, to) = (&from[..n], &to[..n]);
    for i in 0..n {
        out[i] = (to[i] - from[i]) as f32;
    }
}

#[inline(always)]
fn differences(from: &[f32], to: &[f32], out: &mut [f32]) {
    let n = out.len();
    let (from, to) = (&from[..n], &to[..n]);
    for i in 0..n {
        out[i] = to[i] - from[i];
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
        // (`max`, not a choice: the compiler would square both and choose then)
        let root = s.max(1e-15);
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
    place: [Rows<f64>; 2],
    /// The edges from the slab before to this one, from this one to the next.
    x: [Rows<f32>; 2],
    /// The edges from the row before, to the next row; along the row, the one to its first node before them.
    y: [Rows<f32>; 2],
    z: Vec<f32>,
    volume: Vec<f32>,
    w: Vec<f32>,
    beside: Rows<f32>,
    /// The directions of the slab before, of this one, of the next one, as far as their cells are visited.
    acc: [Rows<f32>; 3],
    /// The displacements of the slab before and of this one; the sums over a slab's nine nodes around each node: of the
    /// two slabs before and of this one.
    d: [Rows<f64>; 2],
    around: [Rows<f64>; 3],
    z_sums: Rows<f64>,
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
        let fields = self.place.iter_mut().chain(&mut self.d);
        for (k, v) in fields.chain(&mut self.around).enumerate() {
            v.size(ny, nz, k);
        }
        for (k, v) in self.acc.iter_mut().chain(&mut self.x).enumerate() {
            v.size(ny, nz, k + 7);
        }
        self.z_sums.size(3, nz, 11);
        for (k, v) in self.y.iter_mut().enumerate() {
            v.size(1, nz, k + 12);
        }
        self.beside.size(1, nz + 1, 14);
        self.z.resize(3 * nz + 1, 0.0);
        for v in [&mut self.volume, &mut self.w] {
            v.resize(nz, 0.0);
        }
    }

    /// The grid's first slab takes nothing from one before it.
    pub fn nothing_before(&mut self) {
        self.acc[1].all().fill(0.0);
    }

    /// The slab done moves on: the next one is at hand.
    pub fn turn(&mut self) {
        self.place.swap(0, 1);
        self.x.swap(0, 1);
        self.d.swap(0, 1);
        self.around.rotate_left(1);
        self.acc.rotate_left(1);
    }

    /// The directions of the slab before the one at hand, for the terms that add to them by node.
    pub fn directions(&mut self) -> &mut [f32] {
        self.acc[0].all()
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
        let to = &mut self.t.place[self.which];
        for (y, p) in self.p.chunks_exact(to.n).enumerate() {
            places(p, to.row_mut(y));
        }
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
            let at = (x * ny + y) * nz;
            // the row's edges: along it, to the next row, to the next slab
            let place = t.place[0].whole(y);
            edges(&place[..3 * nz - 1], &place[1..], &mut t.z[1..3 * nz]);
            t.y.swap(0, 1);
            if y + 1 < ny {
                edges(place, t.place[0].whole(y + 1), t.y[1].whole_mut(0));
            }
            if part != Part::After && x + 1 < nx {
                edges(place, t.place[1].whole(y), t.x[1].whole_mut(y));
            }
            // the second cells: from the nodes before to this one
            if part != Part::Before && x > 0 && y > 0 {
                let share = &cells.second[at..at + nz];
                let e = [t.x[0].row(y), t.y[0].row(0), along_row(&t.z, 0, nz)];
                volumes_of!(BYTES, e, share, &mut t.volume);
                let how = (what, weight, 200.0);
                barriers(&t.volume, share, how, &mut t.w, &mut sums);
                let mut beside = before_acc.row_mut(y);
                if after {
                    whole_row!(BYTES, second_beside([e[1], e[2]], &t.w, &mut beside));
                } else {
                    let [mut above, mut own] = acc.two_rows(y - 1);
                    let mut back = t.beside.row_mut(0);
                    whole_row!(
                        BYTES,
                        second_parts(e, &t.w, &mut own, &mut above, &mut beside, &mut back)
                    );
                    for (own, back) in own.into_iter().zip(back) {
                        take_away(&mut own[..nz - 1], &back[1..nz]);
                    }
                }
            }
            // the first ones: from this node to the ones after it
            if part != Part::After && x + 1 < nx {
                let mut beside = next_acc.row_mut(y);
                if y + 1 < ny {
                    let share = &cells.first[at..at + nz];
                    let e = [t.x[1].row(y), t.y[1].row(0), along_row(&t.z, 1, nz)];
                    volumes_of!(BYTES, e, share, &mut t.volume);
                    let how = (what, weight, 0.0);
                    barriers(&t.volume, share, how, &mut t.w, &mut sums);
                    if own {
                        let [mut own, mut below] = acc.two_rows(y);
                        let mut forth = t.beside.row_mut(0);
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
        for (y, orig) in orig.chunks_exact(nz).enumerate() {
            let [dx, dy, dz] = t.d[1].row_mut(y);
            displaced(t.place[0].row(y), orig, dx, dy, dz);
        }
        nine(&t.d[1], ny, &mut t.z_sums, &mut t.around[2]);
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
fn nine(v: &Rows<f64>, ny: usize, three: &mut Rows<f64>, out: &mut Rows<f64>) {
    // the rows' sums stand at their number's rest by three
    for (v, own) in v.row(0).into_iter().zip(three.row_mut(0)) {
        along(v, own);
    }
    for y in 0..ny {
        if y + 1 < ny {
            for (v, next) in v.row(y + 1).into_iter().zip(three.row_mut((y + 1) % 3)) {
                along(v, next);
            }
        }
        let before = three.row(y.saturating_sub(1) % 3);
        let (own, after) = (three.row(y % 3), three.row((y + 1).min(ny - 1) % 3));
        for (a, out) in out.row_mut(y).into_iter().enumerate() {
            sum_of(before[a], own[a], after[a], out);
        }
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
        for (y, r) in (0..n).step_by(nz).enumerate() {
            let [s0, s1, s2] = [around[0].row(y), around[1].row(y), around[2].row(y)];
            let (d, acc) = (t.d[0].row(y), t.acc[0].row(y));
            for a in 0..3 {
                let out = &mut out[a][r..r + nz];
                smoothed(
                    [s0[a], s1[a], s2[a]],
                    d[a],
                    acc[a],
                    weight / 26.0,
                    out,
                    &mut sum,
                );
            }
            let [x, y, z] = &mut out;
            let r = r..r + nz;
            shorten(
                &mut x[r.clone()],
                &mut y[r.clone()],
                &mut z[r],
                longest as f32,
            );
        }
        -2.0 / 26.0 * eight(&sum)
    }
}

#[inline(always)]
fn smoothed(
    [s0, s1, s2]: [&[f64]; 3],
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
    product([s0, s1, s2], d, d, sum);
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

/// One task's memory for the smoothness along a line: the displacements and the direction of the slab before and of the
/// one at hand, and their sums over nine nodes as in [`Task`].
#[derive(Default)]
pub struct BendTask {
    v: [[Rows<f64>; 2]; 2],
    around: [[Rows<f64>; 3]; 2],
    z_sums: Rows<f64>,
}

impl BendTask {
    pub fn size(&mut self, [ny, nz]: [usize; 2]) {
        let fields = self.v.iter_mut().flatten();
        for (k, v) in fields.chain(self.around.iter_mut().flatten()).enumerate() {
            v.size(ny, nz, k);
        }
        self.z_sums.size(3, nz, 10);
    }

    /// No slab comes after the one at hand: it is the one before now.
    pub fn past_the_last(&mut self) {
        for v in &mut self.v {
            v.swap(0, 1);
        }
        for v in &mut self.around {
            v.rotate_left(1);
        }
    }
}

/// The slab with the places `p`, the first places `orig` and the directions `g` comes to hand; its sums over nine nodes.
pub struct BendFill<'a> {
    pub t: &'a mut BendTask,
    pub p: &'a [P3],
    pub orig: &'a [P3],
    pub g: &'a [D3],
}

impl Kernel for BendFill<'_> {
    type Out = ();

    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        let BendFill { t, p, orig, g } = self;
        t.past_the_last();
        let [d, line] = &mut t.v;
        let n = d[1].n;
        let rows = p
            .chunks_exact(n)
            .zip(orig.chunks_exact(n))
            .zip(g.chunks_exact(n));
        for (y, ((p, orig), g)) in rows.enumerate() {
            let [x, y_, z] = d[1].row_mut(y);
            apart(p, orig, x, y_, z);
            let [x, y_, z] = line[1].row_mut(y);
            in_double(g, x, y_, z);
        }
        let ny = p.len() / n;
        nine(&d[1], ny, &mut t.z_sums, &mut t.around[0][2]);
        nine(&line[1], ny, &mut t.z_sums, &mut t.around[1][2]);
    }
}

#[inline(always)]
fn apart(p: &[P3], orig: &[P3], x: &mut [f64], y: &mut [f64], z: &mut [f64]) {
    let n = p.len();
    let (orig, x, y, z) = (&orig[..n], &mut x[..n], &mut y[..n], &mut z[..n]);
    for i in 0..n {
        x[i] = p[i][0] - orig[i][0];
        y[i] = p[i][1] - orig[i][1];
        z[i] = p[i][2] - orig[i][2];
    }
}

#[inline(always)]
fn in_double(g: &[D3], x: &mut [f64], y: &mut [f64], z: &mut [f64]) {
    let n = g.len();
    let (x, y, z) = (&mut x[..n], &mut y[..n], &mut z[..n]);
    for i in 0..n {
        x[i] = f64::from(g[i][0]);
        y[i] = f64::from(g[i][1]);
        z[i] = f64::from(g[i][2]);
    }
}

/// `B` and `C` of the slab before the one at hand, where the smoothness along `p + t g` is `A + 2 B t + C t^2`: by the
/// product at the module's head, `B` is `-sum_i g_i . sum_q (d_q - d_i)`, `C` the same with `g` for `d`.
pub struct Bend<'a> {
    pub t: &'a BendTask,
    pub beside: [bool; 2],
    pub ny: usize,
}

impl Kernel for Bend<'_> {
    type Out = [f64; 2];

    #[inline(always)]
    fn run<const BYTES: usize>(self) -> [f64; 2] {
        let Bend { t, beside, ny } = self;
        let mut out = [0.0; 2];
        for (k, out) in out.iter_mut().enumerate() {
            let a = &t.around[k];
            let around = [
                &a[usize::from(!beside[0])],
                &a[1],
                &a[if beside[1] { 2 } else { 1 }],
            ];
            let mut sum = [0.0f64; 8];
            for y in 0..ny {
                let s = [around[0].whole(y), around[1].whole(y), around[2].whole(y)];
                product(s, t.v[k][0].whole(y), t.v[1][0].whole(y), &mut sum);
            }
            *out = -2.0 / 26.0 * eight(&sum);
        }
        out
    }
}

/// Adds `g . (s0 + s1 + s2 - 27 v)`.
#[inline(always)]
fn product([s0, s1, s2]: [&[f64]; 3], v: &[f64], g: &[f64], sum: &mut [f64; 8]) {
    let n = v.len();
    let (s0, s1, s2, g) = (&s0[..n], &s1[..n], &s2[..n], &g[..n]);
    let whole = n - n % 8;
    for i in (0..whole).step_by(8) {
        for l in 0..8 {
            let i = i + l;
            sum[l] += g[i] * ((s0[i] + s1[i] + s2[i]) - 27.0 * v[i]);
        }
    }
    for i in whole..n {
        sum[i - whole] += g[i] * ((s0[i] + s1[i] + s2[i]) - 27.0 * v[i]);
    }
}

#[inline(always)]
fn eight(s: &[f64; 8]) -> f64 {
    ((s[0] + s[1]) + (s[2] + s[3])) + ((s[4] + s[5]) + (s[6] + s[7]))
}

// ------------------------------------------------------------------------------- along a line

/// One task's memory for the cells along a line.
#[derive(Default)]
pub struct LineTask {
    place: [Rows<f64>; 2],
    g: [Rows<f32>; 2],
    /// The edges of the places and of the direction: to the next slab; in either slab to the next row and along the
    /// row.
    x: [Rows<f32>; 2],
    y: [Rows<f32>; 2],
    z: [Vec<f32>; 2],
    cubic: [Vec<f32>; 4],
    volume: Vec<f32>,
    w: Vec<f32>,
    sums: Vec<Barriers>,
}

impl LineTask {
    pub fn size(&mut self, [ny, nz]: [usize; 2]) {
        for (k, v) in self.place.iter_mut().enumerate() {
            v.size(ny, nz, k);
        }
        for (k, v) in self.g.iter_mut().enumerate() {
            v.size(ny, nz, k + 2);
        }
        for (k, v) in self.x.iter_mut().chain(&mut self.y).enumerate() {
            v.size(1, nz, k + 4);
        }
        for z in &mut self.z {
            z.resize(3 * nz + 1, 0.0);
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
        let (place, line) = (&mut t.place[which], &mut t.g[which]);
        let n = place.n;
        for (y, (p, g)) in p.chunks_exact(n).zip(g.chunks_exact(n)).enumerate() {
            places(p, place.row_mut(y));
            components(g, line.row_mut(y));
        }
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

/// The edges between two rows, of the places and of the direction.
#[inline(always)]
fn both(place: [&[f64]; 2], g: [&[f32]; 2], [p_out, g_out]: &mut [Rows<f32>; 2]) {
    edges(place[0], place[1], p_out.whole_mut(0));
    differences(g[0], g[1], g_out.whole_mut(0));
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
            let of = |s: usize, y: usize| (t.place[s].whole(y), t.g[s].whole(y));
            let ((p0, g0), (p1, g1)) = (of(0, y), of(1, y));
            both([p0, p1], [g0, g1], &mut t.x);
            for (second, share) in [(false, &cells.first), (true, &cells.second)] {
                // (the first ones reach to the row below, the second ones come from the row above)
                if (second && y == 0) || (!second && y + 1 == ny) {
                    continue;
                }
                let (s, from) = if second { (1, y - 1) } else { (0, y) };
                let at = ((x + s) * ny + y) * nz;
                let share = &share[at..at + nz];
                let ((pa, ga), (pb, gb)) = (of(s, from), of(s, from + 1));
                both([pa, pb], [ga, gb], &mut t.y);
                let ((p, g), n) = (of(s, y), 3 * nz);
                let [z, gz] = &mut t.z;
                edges(&p[..n - 1], &p[1..], &mut z[1..n]);
                differences(&g[..n - 1], &g[1..], &mut gz[1..n]);
                let shift = usize::from(!second);
                let e = [t.x[0].row(0), t.y[0].row(0), along_row(&t.z[0], shift, nz)];
                let h = [t.x[1].row(0), t.y[1].row(0), along_row(&t.z[1], shift, nz)];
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
