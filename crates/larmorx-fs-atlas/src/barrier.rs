// SPDX-License-Identifier: Apache-2.0
//! The volume barrier of the energy (§4.4) and its direction (§4.7 step 4), a row of nodes at a time, in the copy
//! compiled for the processor's vectors ([`larmorx_core::wide`]): eight nodes per operation with AVX2 or AVX-512.
//!
//! The arithmetic is FreeSurfer's, bit for bit (relay 50, found on one step of its program from randomly moved nodes,
//! every bit of 18,633 components): an edge is the difference of two places in double, rounded to single; the areas
//! across it, the volumes and a volume's share of its original in single; the exponential in double, a cell's weight
//! rounded to single; and the cells' parts added in single in one order. A node's edges are made once, when its slab is
//! read ([`Plane`]), so the kernels read single-precision numbers alone.
//!
//! The bits are the same in every copy, so on every processor: additions, multiplications and divisions alone, and the
//! sums over nodes in the same sixteen lanes. The direction's eight contributions pass from row to row and slab to slab
//! as they are made, so that no parallelepiped is stored.

use std::ops::{Add, Div, Mul, Sub};

use larmorx_core::math::exp_glibc;
use larmorx_core::wide::{self, Kernel};

use crate::reg::{D3, P3};

// ------------------------------------------------------------------------------- the rows

/// A row's place in its slab and the original volumes its nodes' two parallelepipeds are measured against (`NaN` or
/// 0: no term).
#[derive(Clone, Copy)]
pub struct Row<'a> {
    pub y: usize,
    pub ny: usize,
    pub nz: usize,
    pub first: &'a [f32],
    pub second: &'a [f32],
}

/// The original volumes of all nodes, x outermost.
#[derive(Clone, Copy)]
pub struct Originals<'a> {
    pub first: &'a [f32],
    pub second: &'a [f32],
}

impl<'a> Originals<'a> {
    /// Row `y` of slab `x`.
    #[inline(always)]
    pub fn row(&self, x: usize, y: usize, [ny, nz]: [usize; 2]) -> Row<'a> {
        let r = (x * ny + y) * nz..(x * ny + y + 1) * nz;
        Row {
            y,
            ny,
            nz,
            first: &self.first[r.clone()],
            second: &self.second[r],
        }
    }
}

/// A slab's edges by component, each from a node to the next: along x from the slab before, along y to the next row,
/// along z to the next node (with one value before the slab's first, so that a row's `z - 1` can be read for every
/// node; what lies past a row or the slab is never used). The places they are made of stay for the next slab.
#[derive(Default)]
pub struct Plane {
    place: [Vec<f64>; 3],
    x: [Vec<f32>; 3],
    y: [Vec<f32>; 3],
    z: [Vec<f32>; 3],
}

/// A slab and its neighbours (`None` past the grid, or where they are not read).
#[derive(Clone, Copy)]
pub struct Slabs<'a> {
    pub prev: Option<&'a Plane>,
    pub cur: &'a Plane,
    pub next: Option<&'a Plane>,
}

impl Plane {
    /// A slab's edges at the positions `p`, or `p + dt g` with `line` `(g, dt)`; `before`: the slab before it, filled
    /// already (`None`: its edges along x are not read).
    pub fn fill(
        &mut self,
        before: Option<&Plane>,
        nz: usize,
        p: &[P3],
        line: Option<(&[D3], f64)>,
    ) {
        for a in 0..3 {
            self.place[a].resize(p.len(), 0.0);
            self.x[a].resize(p.len(), 0.0);
            self.y[a].resize(p.len(), 0.0);
            self.z[a].resize(p.len() + 1, 0.0);
        }
        wide::run(Fill {
            before,
            nz,
            p,
            line,
            out: self,
        });
    }

    /// Row `r` of rows of `n` nodes of one direction's edges.
    #[inline(always)]
    fn row(v: &[Vec<f32>; 3], at: usize, n: usize) -> [&[f32]; 3] {
        v.each_ref().map(|v| &v[at..at + n])
    }
}

struct Fill<'a> {
    before: Option<&'a Plane>,
    nz: usize,
    p: &'a [P3],
    line: Option<(&'a [D3], f64)>,
    out: &'a mut Plane,
}

impl Kernel for Fill<'_> {
    type Out = ();

    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        let Fill {
            before,
            nz,
            p,
            line,
            out,
        } = self;
        for (y, p) in p.chunks(nz).enumerate() {
            let r = y * nz..y * nz + p.len();
            let [px, py, pz] = &mut out.place;
            let to = [&mut px[r.clone()], &mut py[r.clone()], &mut pz[r.clone()]];
            match line {
                None => places(p, to),
                Some((g, dt)) => places_along(p, &g[r.clone()], dt as f32, to),
            }
            for a in 0..3 {
                let place = &out.place[a];
                let own = &place[r.clone()];
                if let Some(before) = before {
                    edges_between(&before.place[a][r.clone()], own, &mut out.x[a][r.clone()]);
                }
                if y > 0 {
                    let r = r.start - nz..r.start;
                    edges_between(&place[r.clone()], own, &mut out.y[a][r]);
                }
                let along = &mut out.z[a][r.start + 1..r.end];
                edges_between(&own[..own.len() - 1], &own[1..], along);
            }
        }
    }
}

#[inline(always)]
fn places(p: &[P3], [x, y, z]: [&mut [f64]; 3]) {
    let n = p.len();
    let (x, y, z) = (&mut x[..n], &mut y[..n], &mut z[..n]);
    for i in 0..n {
        (x[i], y[i], z[i]) = (p[i][0], p[i][1], p[i][2]);
    }
}

#[inline(always)]
fn places_along(p: &[P3], g: &[D3], dt: f32, [x, y, z]: [&mut [f64]; 3]) {
    let n = p.len();
    let (g, x, y, z) = (&g[..n], &mut x[..n], &mut y[..n], &mut z[..n]);
    for i in 0..n {
        x[i] = p[i][0] + f64::from(dt * g[i][0]);
        y[i] = p[i][1] + f64::from(dt * g[i][1]);
        z[i] = p[i][2] + f64::from(dt * g[i][2]);
    }
}

#[inline(always)]
fn edges_between(from: &[f64], to: &[f64], out: &mut [f32]) {
    let n = out.len();
    let (from, to) = (&from[..n], &to[..n]);
    for i in 0..n {
        out[i] = (to[i] - from[i]) as f32;
    }
}

/// The edges a row's parallelepipeds of one kind are made of. The first ones go from the node to its next neighbours;
/// the second ones from the previous neighbours to the node (FreeSurfer takes those along y and z the other way round:
/// the same numbers with the other sign).
#[derive(Clone, Copy)]
struct Edges<'a>([[&'a [f32]; 3]; 3]);

impl<'a> Edges<'a> {
    /// The first parallelepipeds'; `None` when the row's nodes have none. (The row's last node has none: its values
    /// are not used.)
    #[inline(always)]
    fn first(s: Slabs<'a>, r: Row) -> Option<Edges<'a>> {
        let next = s.next?;
        let at = r.y * r.nz;
        (r.y + 1 < r.ny).then(|| {
            Edges([
                Plane::row(&next.x, at, r.nz),
                Plane::row(&s.cur.y, at, r.nz),
                Plane::row(&s.cur.z, at + 1, r.nz),
            ])
        })
    }

    /// The second parallelepipeds'. (The row's first node has none.)
    #[inline(always)]
    fn second(s: Slabs<'a>, r: Row) -> Option<Edges<'a>> {
        s.prev?;
        let at = r.y * r.nz;
        (r.y > 0).then(|| {
            Edges([
                Plane::row(&s.cur.x, at, r.nz),
                Plane::row(&s.cur.y, at - r.nz, r.nz),
                Plane::row(&s.cur.z, at, r.nz),
            ])
        })
    }

    /// Those of `N` nodes from `z`.
    #[inline(always)]
    fn at<const N: usize>(&self, z: usize) -> [V3<N>; 3] {
        let [x, y, z_] = &self.0;
        let load = |e: &[&[f32]; 3]| [V::at(e[0], z), V::at(e[1], z), V::at(e[2], z)];
        [load(x), load(y), load(z_)]
    }
}

// ------------------------------------------------------------------------------- nodes in lanes

/// `N` nodes' values.
#[derive(Clone, Copy)]
struct V<const N: usize>([f32; N]);

macro_rules! lane_by_lane {
    ($($trait:ident $name:ident $op:tt),*) => {$(
        impl<const N: usize> $trait for V<N> {
            type Output = V<N>;
            #[inline(always)]
            fn $name(self, o: V<N>) -> V<N> {
                let mut r = self.0;
                for l in 0..N {
                    r[l] = self.0[l] $op o.0[l];
                }
                V(r)
            }
        }
    )*};
}
lane_by_lane!(Add add +, Sub sub -, Mul mul *, Div div /);

impl<const N: usize> V<N> {
    #[inline(always)]
    fn all(v: f32) -> V<N> {
        V([v; N])
    }

    /// The nodes from `i`.
    #[inline(always)]
    fn at(s: &[f32], i: usize) -> V<N> {
        V(s[i..i + N].try_into().expect("N lanes"))
    }

    #[inline(always)]
    fn put(self, s: &mut [f32], i: usize) {
        s[i..i + N].copy_from_slice(&self.0);
    }

    #[inline(always)]
    fn map(self, f: impl Fn(f32) -> f32) -> V<N> {
        let mut r = self.0;
        for v in &mut r {
            *v = f(*v);
        }
        V(r)
    }

    /// Lane by lane `f(self, o)`.
    #[inline(always)]
    fn with(self, o: V<N>, f: impl Fn(f32, f32) -> f32) -> V<N> {
        let mut r = self.0;
        for l in 0..N {
            r[l] = f(self.0[l], o.0[l]);
        }
        V(r)
    }
}

/// `exp(-v)` for `v` from -700 to 700, within about 0.6 of a unit in the last place: `v = n ln 2 + r` with
/// `|r| <= ln 2 / 2`, Taylor's polynomial of `exp(-r)` to the 13th power, `2^-n` from its bits.
#[inline(always)]
fn exp_neg(v: f64) -> f64 {
    // 1.5 * 2^52: its sum with a number below 2^51 holds the nearest whole number in its low bits
    const ROUND: f64 = 6755399441055744.0;
    // ln 2 in two parts, the first a whole number of 2^-32 (n times it is exact)
    const LN2_HIGH: f64 = 0.6931471806019545;
    const LN2_LOW: f64 = -4.2009150726810846e-11;
    let t = v * std::f64::consts::LOG2_E + ROUND;
    let n = t - ROUND;
    let r = (v - n * LN2_HIGH) - n * LN2_LOW;
    let (r2, r4) = (r * r, (r * r) * (r * r));
    let a = (1.0 / 2.0 - r * (1.0 / 6.0)) + r2 * (1.0 / 24.0 - r * (1.0 / 120.0));
    let b = (1.0 / 720.0 - r * (1.0 / 5040.0)) + r2 * (1.0 / 40320.0 - r * (1.0 / 362880.0));
    let c = (1.0 / 3628800.0 - r * (1.0 / 39916800.0))
        + r2 * (1.0 / 479001600.0 - r * (1.0 / 6227020800.0));
    let scale = f64::from_bits(1023u64.wrapping_sub(t.to_bits()) << 52);
    (1.0 + (r2 * (a + r4 * (b + r4 * c)) - r)) * scale
}

/// `log(m)` for `m` from 1 to 2: with `m` or `m / 2` between `1 / sqrt 2` and `sqrt 2`,
/// `2 (s + s^3 / 3 + s^5 / 5 + ...)`, `s = (m - 1) / (m + 1)`.
#[inline(always)]
fn log_near(m: f64) -> f64 {
    let far = m > std::f64::consts::SQRT_2;
    let (m, whole) = if far {
        (0.5 * m, std::f64::consts::LN_2)
    } else {
        (m, 0.0)
    };
    let s = (m - 1.0) / (m + 1.0);
    let (s2, s4) = (s * s, (s * s) * (s * s));
    let s8 = s4 * s4;
    let low = (1.0 + s2 * (1.0 / 3.0)) + s4 * (1.0 / 5.0 + s2 * (1.0 / 7.0));
    let high = (1.0 / 9.0 + s2 * (1.0 / 11.0)) + s4 * (1.0 / 13.0 + s2 * (1.0 / 15.0));
    whole + 2.0 * s * (low + s8 * (high + s8 * (1.0 / 17.0 + s2 * (1.0 / 19.0))))
}

type V3<const N: usize> = [V<N>; 3];

#[inline(always)]
fn cross3<const N: usize>(a: V3<N>, b: V3<N>) -> V3<N> {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

#[inline(always)]
fn dot3<const N: usize>(a: V3<N>, b: V3<N>) -> V<N> {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

#[inline(always)]
fn scaled<const N: usize>(w: V<N>, v: V3<N>) -> V3<N> {
    [w * v[0], w * v[1], w * v[2]]
}

/// `v`'s components at `z` of `out`.
#[inline(always)]
fn put3<const N: usize>(v: V3<N>, out: &mut [&mut [f32]; 3], z: usize) {
    for (o, v) in out.iter_mut().zip(v) {
        v.put(o, z);
    }
}

/// The start of the block after the one at `z` of the nodes up to `to`, the last one moved back so
/// that it ends there (its first nodes are then computed twice, alike); `None` after it.
#[inline(always)]
fn next_block<const N: usize>(z: usize, to: usize) -> Option<usize> {
    (z + N < to).then(|| (z + N).min(to - N))
}

/// Calls `$f` with the lane count `N` that fits the copy's vectors and a row of `$n` nodes.
macro_rules! by_width {
    ($bytes:expr, $n:expr, $f:ident[$($k:tt),*]($($a:expr),* $(,)?)) => {
        if $bytes >= 32 && $n >= 8 {
            $f::<$($k,)* 8>($($a),*)
        } else if $n >= 4 {
            $f::<$($k,)* 4>($($a),*)
        } else {
            $f::<$($k,)* 1>($($a),*)
        }
    };
}

// ------------------------------------------------------------------------------- the energy

/// One thread's rows for the barrier: the nodes' first and second volumes, `NaN` where a node has none.
#[derive(Default)]
pub struct BarrierRows([Vec<f32>; 2]);

impl BarrierRows {
    /// Adds the row's barrier terms (§4.4's `E_J`) to `sum` and gives the row's negative nodes (§4.4.1).
    pub fn energy(&mut self, slabs: Slabs, row: Row, k: f64, sum: &mut f64) -> usize {
        let (negative, s) = self.run(slabs, row, Some(k));
        *sum += s;
        negative
    }

    /// The row's negative nodes alone.
    pub fn negative(&mut self, slabs: Slabs, row: Row) -> usize {
        self.run(slabs, row, None).0
    }

    /// Calls `f` with the row's nodes that have a volume at 0 or below.
    pub fn low(&mut self, slabs: Slabs, row: Row, mut f: impl FnMut(usize)) {
        self.run(slabs, row, None);
        let [a1, a2] = &self.0;
        let low = |z: usize| (a1[z] <= 0.0) | (a2[z] <= 0.0);
        if (0..row.nz).fold(false, |any, z| any | low(z)) {
            (0..row.nz).filter(|&z| low(z)).for_each(&mut f);
        }
    }

    /// Calls `f` with the row's nodes one of whose volumes may be 0 or below somewhere on the way from the places of
    /// `from` to those of `to`, every node on a straight line: all that are, and a few others.
    pub fn may_fold(&mut self, from: Slabs, to: Slabs, row: Row, mut f: impl FnMut(usize)) {
        for v in &mut self.0 {
            v.resize(row.nz, 0.0);
        }
        let b = &mut *self;
        wide::run(Room { from, to, row, b });
        let [a1, a2] = &self.0;
        let low = |z: usize| (a1[z] <= 0.0) | (a2[z] <= 0.0);
        if (0..row.nz).fold(false, |any, z| any | low(z)) {
            (0..row.nz).filter(|&z| low(z)).for_each(&mut f);
        }
    }

    fn run(&mut self, slabs: Slabs, row: Row, k: Option<f64>) -> (usize, f64) {
        for v in &mut self.0 {
            v.resize(row.nz, 0.0);
        }
        let b = self;
        wide::run(Barrier { slabs, row, k, b })
    }
}

/// A row's volumes, its negative nodes and, with the sharpness `k`, its barrier.
struct Barrier<'a> {
    slabs: Slabs<'a>,
    row: Row<'a>,
    k: Option<f64>,
    b: &'a mut BarrierRows,
}

impl Kernel for Barrier<'_> {
    type Out = (usize, f64);

    #[inline(always)]
    fn run<const BYTES: usize>(self) -> (usize, f64) {
        let Barrier { slabs, row, k, b } = self;
        let nz = row.nz;
        let [a1, a2] = &mut b.0;
        let (a1, a2) = (&mut a1[..nz], &mut a2[..nz]);
        match Edges::first(slabs, row) {
            Some(e) => {
                by_width!(BYTES, nz, volumes[](&e, a1));
                a1[nz - 1] = f32::NAN;
            }
            None => a1.fill(f32::NAN),
        }
        match Edges::second(slabs, row) {
            Some(e) => {
                by_width!(BYTES, nz, volumes[](&e, a2));
                a2[0] = f32::NAN;
            }
            None => a2.fill(f32::NAN),
        }
        // above 200 (FS-272): 0 for the first parallelepiped, 200 for the second
        let sum = k.map_or(0.0, |k| {
            terms(a1, row.first, k, 0.0) + terms(a2, row.second, k, 200.0)
        });
        (negative(a1, a2, row), sum)
    }
}

/// What a row's volumes have left of their size when all of it is taken that a way from `from` to `to` can take.
struct Room<'a> {
    from: Slabs<'a>,
    to: Slabs<'a>,
    row: Row<'a>,
    b: &'a mut BarrierRows,
}

impl Kernel for Room<'_> {
    type Out = ();

    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        let Room { from, to, row, b } = self;
        let nz = row.nz;
        let [a1, a2] = &mut b.0;
        let (a1, a2) = (&mut a1[..nz], &mut a2[..nz]);
        match (Edges::first(from, row), Edges::first(to, row)) {
            (Some(from), Some(to)) => {
                by_width!(BYTES, nz, room[](&from, &to, a1));
                a1[nz - 1] = f32::NAN;
            }
            _ => a1.fill(f32::NAN),
        }
        match (Edges::second(from, row), Edges::second(to, row)) {
            (Some(from), Some(to)) => {
                by_width!(BYTES, nz, room[](&from, &to, a2));
                a2[0] = f32::NAN;
            }
            _ => a2.fill(f32::NAN),
        }
    }
}

/// A volume with edges no longer than `l` loses at most `3 l^2 d + 3 l d^2 + d^3` where none of its edges changes by
/// more than `d`; a little more is taken for the roundings.
#[inline(always)]
fn room<const N: usize>(from: &Edges, to: &Edges, out: &mut [f32]) {
    let longest = |[x, y, z]: [V3<N>; 3]| {
        let max = |a: V<N>, b: V<N>| a.with(b, |a, b| if a > b { a } else { b });
        max(max(dot3(x, x), dot3(y, y)), dot3(z, z))
    };
    let mut at = Some(0);
    while let Some(z) = at {
        let (e, to) = (from.at::<N>(z), to.at::<N>(z));
        let [vx, vy, vz] = e;
        let change = std::array::from_fn(|i| std::array::from_fn(|a| to[i][a] - e[i][a]));
        let (l2, d2) = (longest(e), longest(change));
        let lost = l2.with(d2, |l2, d2| {
            let (l, d) = (l2.sqrt(), d2.sqrt());
            1.001 * d * (3.0 * l2 + 3.0 * l * d + d2) + 1e-5 * l2 * l
        });
        (dot3(cross3(vy, vz), vx) - lost).put(out, z);
        at = next_block::<N>(z, out.len());
    }
}

#[inline(always)]
fn volumes<const N: usize>(e: &Edges, out: &mut [f32]) {
    let mut at = Some(0);
    while let Some(z) = at {
        let [vx, vy, vz] = e.at::<N>(z);
        dot3(cross3(vy, vz), vx).put(out, z);
        at = next_block::<N>(z, out.len());
    }
}

/// The nodes whose terms are made together.
const TOGETHER: usize = 16;
/// Where the logarithm of `1 + t` is `t - t^2 / 2` to eleven digits.
const SMALL: f64 = -12.0;

/// The sum of the barriers `log(1 + exp(x))`, `x = -k a / o`, of the volumes `a` with the original ones `o`:
/// `max(x, 0) + log(1 + exp(-|x|))`; `high` above 200, 0 where there is no term.
#[inline(always)]
fn terms(a: &[f32], o: &[f32], k: f64, high: f64) -> f64 {
    let mut sums = [0.0f64; TOGETHER];
    let (blocks, rest) = a.as_chunks::<TOGETHER>();
    let (of, of_rest) = o.as_chunks::<TOGETHER>();
    for (a, o) in blocks.iter().zip(of) {
        terms_together(a, o, k, high, &mut sums);
    }
    if !rest.is_empty() {
        let (mut a, mut o) = ([f32::NAN; TOGETHER], [0.0; TOGETHER]);
        a[..rest.len()].copy_from_slice(rest);
        o[..rest.len()].copy_from_slice(of_rest);
        terms_together(&a, &o, k, high, &mut sums);
    }
    sum_lanes(sums)
}

#[inline(always)]
fn terms_together(
    a: &[f32; TOGETHER],
    o: &[f32; TOGETHER],
    k: f64,
    high: f64,
    sums: &mut [f64; TOGETHER],
) {
    let mut x = [0.0f64; TOGETHER];
    let mut largest = f64::NEG_INFINITY;
    for l in 0..TOGETHER {
        let v = -k * f64::from(a[l] / o[l]);
        // (-1e9: no term at all)
        x[l] = if (o[l] == 0.0) | v.is_nan() { -1e9 } else { v };
    }
    for v in x {
        largest = if v > largest { v } else { largest };
    }
    if largest < SMALL {
        for l in 0..TOGETHER {
            // (60 stands for all above: exp(-60) is far below the sum's last bit)
            let t = exp_neg(if x[l] > -60.0 { -x[l] } else { 60.0 });
            sums[l] += t - 0.5 * t * t;
        }
        return;
    }
    for l in 0..TOGETHER {
        let size = if x[l].abs() < 60.0 { x[l].abs() } else { 60.0 };
        let f = log_near(1.0 + exp_neg(size)) + if x[l] > 0.0 { x[l] } else { 0.0 };
        sums[l] += if x[l] > 200.0 { high } else { f };
    }
}

/// §4.4.1's negative nodes ([`crate::reg::is_negative`]): a volume at 0 or below, the original area (the mean of the
/// original volumes there are) above 0. (A comparison with NaN is false: a node without volumes has none at 0 or
/// below.)
#[inline(always)]
fn negative(a1: &[f32], a2: &[f32], row: Row) -> usize {
    let n = a1.len();
    let (a2, o1, o2) = (&a2[..n], &row.first[..n], &row.second[..n]);
    let mut count = 0u32;
    for i in 0..n {
        let of = |v: f32| if v.is_nan() { 0.0 } else { v };
        let area = of(o1[i]) + of(o2[i]);
        count += u32::from((area > 0.0) & ((a1[i] <= 0.0) | (a2[i] <= 0.0)));
    }
    count as usize
}

/// The lanes' sum (the same in every copy).
#[inline(always)]
fn sum_lanes(mut s: [f64; TOGETHER]) -> f64 {
    let mut n = TOGETHER / 2;
    while n > 0 {
        for l in 0..n {
            s[l] += s[l + n];
        }
        n /= 2;
    }
    s[0]
}

// ------------------------------------------------------------------------------- the direction

/// Values of a row or a slab, by component.
type Rows3 = [Vec<f32>; 3];

/// One task's buffers for the barrier's direction. A node's direction adds the contributions of
/// the parallelepipeds it belongs to: its own first one, those of the nodes at `x - 1`, `y - 1`
/// and `z - 1`; its own second one, those at `x + 1`, `y + 1` and `z + 1`.
#[derive(Default)]
pub struct DirectionBufs {
    /// The first parallelepipeds' contributions to the nodes at `x + 1`: the slab before's, this
    /// slab's.
    to_x: [Rows3; 2],
    /// The second parallelepipeds' weights: this slab's, the next one's.
    weights: [Vec<f32>; 2],
    /// The first ones: a row's own; to `y + 1`, the row before's and this row's; to `z + 1`, at the
    /// node each is for (one value more).
    own1: Rows3,
    to_y: [Rows3; 2],
    to_z: Rows3,
    /// The second ones: own, this row's and the next row's; to `z - 1`, this row's and the next
    /// row's, at the node each is for (one value more); to `y - 1`, the next row's; to `x - 1`, the
    /// next slab's.
    own2: [Rows3; 2],
    back_z: [Rows3; 2],
    back_y: Rows3,
    back_x: Rows3,
    /// The slab's directions.
    out: Rows3,
}

impl DirectionBufs {
    /// Before a task's first slab `x`: the contributions slab `x - 1` sends to it (`before`: the slabs
    /// around `x - 1`; `None` for the grid's first slab), and the weights of its second parallelepipeds
    /// (`slabs` around `x`).
    pub fn start(
        &mut self,
        x: usize,
        before: Option<Slabs>,
        slabs: Slabs,
        (o, [ny, nz], k): (Originals, [usize; 2], f64),
    ) {
        for r in self.to_x.iter_mut().flatten().chain(&mut self.weights) {
            r.resize(ny * nz, 0.0);
        }
        self.out.iter_mut().for_each(|v| v.resize(ny * nz, 0.0));
        let one = [
            &mut self.own1,
            &mut self.to_z,
            &mut self.back_y,
            &mut self.back_x,
        ];
        let two = [&mut self.to_y, &mut self.own2, &mut self.back_z];
        for r in one.into_iter().chain(two.into_iter().flatten()).flatten() {
            r.resize(nz + 1, 0.0);
        }
        for y in 0..ny {
            let r = y * nz..(y + 1) * nz;
            if let Some(slabs) = before {
                wide::run(First {
                    slabs,
                    row: o.row(x - 1, y, [ny, nz]),
                    k,
                    to_x: part(&mut self.to_x[0], r.clone()),
                    own: None,
                });
            }
            wide::run(Weights {
                slabs,
                row: o.row(x, y, [ny, nz]),
                k,
                w: &mut self.weights[0][r],
                back_x: None,
            });
        }
    }

    /// The directions of slab `x`, which `slabs` is around; `after`: the slabs around the next one
    /// (`None` for the grid's last). Leaves the buffers ready for the next slab.
    pub fn slab(
        &mut self,
        x: usize,
        slabs: Slabs,
        after: Option<Slabs>,
        (o, [ny, nz], k): (Originals, [usize; 2], f64),
    ) {
        for r in [&mut self.own2[0], &mut self.back_z[0], &mut self.to_y[0]] {
            r.iter_mut().for_each(|v| v.fill(0.0));
        }
        for y in 0..ny {
            let r = y * nz..(y + 1) * nz;
            wide::run(First {
                slabs,
                row: o.row(x, y, [ny, nz]),
                k,
                to_x: part(&mut self.to_x[1], r.clone()),
                own: Some([
                    part(&mut self.own1, 0..nz),
                    part(&mut self.to_y[1], 0..nz),
                    part(&mut self.to_z, 1..nz + 1),
                ]),
            });
            if let Some(slabs) = after {
                wide::run(Weights {
                    slabs,
                    row: o.row(x + 1, y, [ny, nz]),
                    k,
                    w: &mut self.weights[1][r.clone()],
                    back_x: Some(part(&mut self.back_x, 0..nz)),
                });
            }
            // the second parallelepipeds of the row after, whose weights are known
            if y + 1 < ny {
                wide::run(Second {
                    slabs,
                    row: o.row(x, y + 1, [ny, nz]),
                    w: &self.weights[0][r.end..r.end + nz],
                    own: part(&mut self.own2[1], 0..nz),
                    back_y: part(&mut self.back_y, 0..nz),
                    back_z: part(&mut self.back_z[1], 0..nz),
                });
            } else {
                self.back_y.iter_mut().for_each(|v| v.fill(0.0));
            }
            // (a contribution to z + 1 is at the node it is for; one to z - 1 is one place after it,
            // written there by the node it comes from)
            wide::run(Total {
                parts: [
                    all(&self.own1, 0..nz),
                    all(&self.to_x[0], r.clone()),
                    all(&self.to_y[0], 0..nz),
                    all(&self.to_z, 0..nz),
                    all(&self.own2[0], 0..nz),
                    all(&self.back_x, 0..nz),
                    all(&self.back_y, 0..nz),
                    all(&self.back_z[0], 1..nz + 1),
                ],
                before: slabs.prev.is_some(),
                after: after.is_some(),
                out: part(&mut self.out, r),
            });
            self.own2.swap(0, 1);
            self.back_z.swap(0, 1);
            self.to_y.swap(0, 1);
        }
        self.to_x.swap(0, 1);
        self.weights.swap(0, 1);
    }

    /// Row `y` of the slab's directions, by component.
    pub fn row(&self, y: usize, nz: usize) -> [&[f32]; 3] {
        all(&self.out, y * nz..(y + 1) * nz)
    }
}

fn part(s: &mut Rows3, r: std::ops::Range<usize>) -> [&mut [f32]; 3] {
    s.each_mut().map(|v| &mut v[r.clone()])
}

fn all(s: &Rows3, r: std::ops::Range<usize>) -> [&[f32]; 3] {
    s.each_ref().map(|v| &v[r.clone()])
}

/// A parallelepiped's weight in the direction, `(k / o) / (1 + exp(k a / o))` for the volume `a` and the original one
/// `o`, the exponent at most 200: in double, then rounded; 0 where it has none. The exponential is glibc's where its last
/// place counts.
#[inline(always)]
fn weight<const N: usize>(a: V<N>, o: V<N>, k: f64) -> V<N> {
    let share = a / o;
    let mut w = [0.0f32; N];
    let mut near = false;
    for l in 0..N {
        let y = k * f64::from(share.0[l]);
        let y = if y < 200.0 { y } else { 200.0 };
        // (-60 stands for all below: 1 + exp(-60) is 1)
        let y = if y > -60.0 { y } else { -60.0 };
        let o = o.0[l];
        let v = (k / f64::from(o)) / (1.0 + exp_neg(-y));
        near |= near_the_middle(v);
        w[l] = if (o == 0.0) | share.0[l].is_nan() {
            0.0
        } else {
            v as f32
        };
    }
    if near {
        // (once in ten million)
        for l in 0..N {
            if w[l] != 0.0 {
                let y = (k * f64::from(share.0[l])).min(200.0);
                w[l] = ((k / f64::from(o.0[l])) / (1.0 + exp_glibc(y))) as f32;
            }
        }
    }
    V(w)
}

/// Whether a last place or eight of the double decides which single-precision number is the nearest.
#[inline(always)]
fn near_the_middle(v: f64) -> bool {
    (v.to_bits() & 0x1fff_ffff).wrapping_sub(0x1000_0000 - 8) <= 16
}

/// `v` where the weight `w` is not 0, else 0 (the areas may not be finite there).
#[inline(always)]
fn where_weighted<const N: usize>(w: V<N>, v: V<N>) -> V<N> {
    v.with(w, |v, w| if w == 0.0 { 0.0 } else { v })
}

/// A row's first parallelepipeds' contributions: to the nodes at `x + 1` (`to_x`) and, with `own`,
/// to their own nodes, to those at `y + 1` and to those at `z + 1`.
struct First<'a> {
    slabs: Slabs<'a>,
    row: Row<'a>,
    k: f64,
    to_x: [&'a mut [f32]; 3],
    own: Option<[[&'a mut [f32]; 3]; 3]>,
}

impl Kernel for First<'_> {
    type Out = ();

    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        let First {
            slabs,
            row,
            k,
            mut to_x,
            own,
        } = self;
        let last = row.nz - 1;
        let Some(e) = Edges::first(slabs, row) else {
            to_x.into_iter().for_each(|v| v.fill(0.0));
            for v in own.into_iter().flatten().flatten() {
                v.fill(0.0);
            }
            return;
        };
        match own {
            None => by_width!(BYTES, row.nz, first_to_x[](&e, row.first, k, &mut to_x)),
            Some([mut own, mut to_y, mut to_z]) => {
                let out = [&mut own, &mut to_x, &mut to_y, &mut to_z];
                by_width!(BYTES, row.nz, first[](&e, row.first, k, out));
                // the row's last node has no first parallelepiped
                for v in own.into_iter().chain(to_y).chain(to_z) {
                    v[last] = 0.0;
                }
            }
        }
        to_x.into_iter().for_each(|v| v[last] = 0.0);
    }
}

#[inline(always)]
fn first<const N: usize>(
    e: &Edges,
    o: &[f32],
    k: f64,
    [own, to_x, to_y, to_z]: [&mut [&mut [f32]; 3]; 4],
) {
    let mut at = Some(0);
    while let Some(z) = at {
        let [vx, vy, vz] = e.at::<N>(z);
        let d = [cross3(vy, vz), cross3(vz, vx), cross3(vx, vy)];
        let w = weight(dot3(d[0], vx), V::at(o, z), k);
        // its own node's: minus the three areas' sum, the middle one last
        let minus = w.map(|v| -v);
        let sum = std::array::from_fn(|a| minus * ((d[0][a] + d[2][a]) + d[1][a]));
        put3(sum.map(|v| where_weighted(w, v)), own, z);
        put3(scaled(w, d[0]), to_x, z);
        put3(scaled(w, d[1]), to_y, z);
        put3(scaled(w, d[2]), to_z, z);
        at = next_block::<N>(z, o.len());
    }
}

#[inline(always)]
fn first_to_x<const N: usize>(e: &Edges, o: &[f32], k: f64, to_x: &mut [&mut [f32]; 3]) {
    let mut at = Some(0);
    while let Some(z) = at {
        let [vx, vy, vz] = e.at::<N>(z);
        let d = cross3(vy, vz);
        let w = weight(dot3(d, vx), V::at(o, z), k);
        put3(scaled(w, d), to_x, z);
        at = next_block::<N>(z, o.len());
    }
}

/// A row's second parallelepipeds' weights and, with `back_x`, their contributions to the nodes at
/// `x - 1`.
struct Weights<'a> {
    slabs: Slabs<'a>,
    row: Row<'a>,
    k: f64,
    w: &'a mut [f32],
    back_x: Option<[&'a mut [f32]; 3]>,
}

impl Kernel for Weights<'_> {
    type Out = ();

    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        let Weights {
            slabs,
            row,
            k,
            w,
            mut back_x,
        } = self;
        let Some(e) = Edges::second(slabs, row) else {
            w.fill(0.0);
            back_x.into_iter().flatten().for_each(|v| v.fill(0.0));
            return;
        };
        by_width!(
            BYTES,
            row.nz,
            second_weights[](&e, row.second, k, w, &mut back_x)
        );
        w[0] = 0.0;
        back_x.into_iter().flatten().for_each(|v| v[0] = 0.0);
    }
}

#[inline(always)]
fn second_weights<const N: usize>(
    e: &Edges,
    o: &[f32],
    k: f64,
    w: &mut [f32],
    back: &mut Option<[&mut [f32]; 3]>,
) {
    let mut at = Some(0);
    while let Some(z) = at {
        let [vx, vy, vz] = e.at::<N>(z);
        let d = cross3(vy, vz);
        let v = weight(dot3(d, vx), V::at(o, z), k);
        v.put(w, z);
        if let Some(back) = back {
            put3(scaled(v.map(|v| -v), d), back, z);
        }
        at = next_block::<N>(z, o.len());
    }
}

/// A row's second parallelepipeds' contributions with the weights `w`: to their own nodes, to those
/// at `y - 1` and to those at `z - 1`.
struct Second<'a> {
    slabs: Slabs<'a>,
    row: Row<'a>,
    w: &'a [f32],
    own: [&'a mut [f32]; 3],
    back_y: [&'a mut [f32]; 3],
    back_z: [&'a mut [f32]; 3],
}

impl Kernel for Second<'_> {
    type Out = ();

    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        let Second {
            slabs,
            row,
            w,
            mut own,
            mut back_y,
            mut back_z,
        } = self;
        let Some(e) = Edges::second(slabs, row) else {
            for v in own.into_iter().chain(back_y).chain(back_z) {
                v.fill(0.0);
            }
            return;
        };
        let out = [&mut own, &mut back_y, &mut back_z];
        by_width!(BYTES, row.nz, second[](&e, w, out));
        for v in own.into_iter().chain(back_y).chain(back_z) {
            v[0] = 0.0;
        }
    }
}

#[inline(always)]
fn second<const N: usize>(e: &Edges, w: &[f32], [own, back_y, back_z]: [&mut [&mut [f32]; 3]; 3]) {
    let mut at = Some(0);
    while let Some(z) = at {
        let [vx, vy, vz] = e.at::<N>(z);
        let d = [cross3(vy, vz), cross3(vz, vx), cross3(vx, vy)];
        let v = V::<N>::at(w, z);
        // its own node's: the three areas' sum, the middle one last
        let sum = std::array::from_fn(|a| v * ((d[0][a] + d[2][a]) + d[1][a]));
        put3(sum.map(|s| where_weighted(v, s)), own, z);
        let minus = v.map(|v| -v);
        put3(scaled(minus, d[1]), back_y, z);
        put3(scaled(minus, d[2]), back_z, z);
        at = next_block::<N>(z, w.len());
    }
}

/// The sum of a row's eight contributions, in their order: the second one only with a slab `before`,
/// the sixth only with one `after`.
struct Total<'a> {
    parts: [[&'a [f32]; 3]; 8],
    before: bool,
    after: bool,
    out: [&'a mut [f32]; 3],
}

impl Kernel for Total<'_> {
    type Out = ();

    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        let given = [true, self.before, true, true, true, self.after, true, true];
        for (a, out) in self.out.into_iter().enumerate() {
            by_width!(BYTES, out.len(), total[](&self.parts, a, given, out));
        }
    }
}

#[inline(always)]
fn total<const N: usize>(parts: &[[&[f32]; 3]; 8], a: usize, given: [bool; 8], out: &mut [f32]) {
    let mut at = Some(0);
    while let Some(z) = at {
        let mut s = V::<N>::all(0.0);
        for (p, given) in parts.iter().zip(given) {
            if given {
                s = s + V::at(p[a], z);
            }
        }
        s.put(out, z);
        at = next_block::<N>(z, out.len());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A grid of positions one unit apart, each moved by up to `move_by` along each axis, and the
    /// original volumes of the grid before the moves (all 1, or `NaN` where a node has none).
    fn grid([nx, ny, nz]: [usize; 3], move_by: f64, mut s: u64) -> (Vec<P3>, Vec<f32>, Vec<f32>) {
        let mut unit = || {
            s ^= s << 13;
            s ^= s >> 7;
            s ^= s << 17;
            (s >> 12) as f64 / (1u64 << 51) as f64 - 1.0
        };
        let (mut p, mut o1, mut o2) = (Vec::new(), Vec::new(), Vec::new());
        for x in 0..nx {
            for y in 0..ny {
                for z in 0..nz {
                    p.push([x, y, z].map(|v| v as f64 + move_by * unit()));
                    let first = x + 1 < nx && y + 1 < ny && z + 1 < nz;
                    let second = x > 0 && y > 0 && z > 0;
                    o1.push(if first { 1.0 } else { f32::NAN });
                    o2.push(if second { 1.0 } else { f32::NAN });
                }
            }
        }
        (p, o1, o2)
    }

    /// The plain forms: one node at a time, in FreeSurfer's precisions, with its edges and signs.
    mod plain {
        use crate::reg::{P3, is_negative};
        use larmorx_core::math::{exp, log};

        type S3 = [f32; 3];

        fn edge(from: P3, to: P3) -> S3 {
            std::array::from_fn(|a| (to[a] - from[a]) as f32)
        }

        fn cross(a: S3, b: S3) -> S3 {
            [
                a[1] * b[2] - a[2] * b[1],
                a[2] * b[0] - a[0] * b[2],
                a[0] * b[1] - a[1] * b[0],
            ]
        }

        fn dot(a: S3, b: S3) -> f32 {
            a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
        }

        pub struct Grid<'a> {
            pub dims: [usize; 3],
            pub p: &'a [P3],
            pub o1: &'a [f32],
            pub o2: &'a [f32],
            pub k: f64,
        }

        impl Grid<'_> {
            fn idx(&self, [x, y, z]: [usize; 3]) -> usize {
                (x * self.dims[1] + y) * self.dims[2] + z
            }

            /// Node `n`'s edges of its first or second parallelepiped.
            fn edges(&self, [x, y, z]: [usize; 3], second: bool) -> Option<[S3; 3]> {
                let [nx, ny, nz] = self.dims;
                let at = |n: [usize; 3]| self.p[self.idx(n)];
                let c = at([x, y, z]);
                if second {
                    (x > 0 && y > 0 && z > 0).then(|| {
                        [
                            edge(at([x - 1, y, z]), c),
                            edge(c, at([x, y - 1, z])),
                            edge(c, at([x, y, z - 1])),
                        ]
                    })
                } else {
                    (x + 1 < nx && y + 1 < ny && z + 1 < nz).then(|| {
                        [
                            edge(c, at([x + 1, y, z])),
                            edge(c, at([x, y + 1, z])),
                            edge(c, at([x, y, z + 1])),
                        ]
                    })
                }
            }

            fn volume(&self, n: [usize; 3], second: bool) -> f32 {
                self.edges(n, second)
                    .map_or(f32::NAN, |[vx, vy, vz]| dot(vx, cross(vy, vz)))
            }

            /// A barrier term, `None` where the node has none.
            fn term(&self, a: f32, o: f32, high: f64) -> Option<f64> {
                if a.is_nan() || o.is_nan() || o == 0.0 {
                    return None;
                }
                let e = -self.k * f64::from(a / o);
                Some(if e > 200.0 { high } else { log(1.0 + exp(e)) })
            }

            /// Slab `x`'s barrier and negative nodes.
            pub fn energy(&self, x: usize) -> (f64, usize) {
                let (mut sum, mut negative) = (0.0, 0);
                for y in 0..self.dims[1] {
                    for z in 0..self.dims[2] {
                        let n = [x, y, z];
                        let (o1, o2) = (self.o1[self.idx(n)], self.o2[self.idx(n)]);
                        let (a1, a2) = (self.volume(n, false), self.volume(n, true));
                        let both = [self.term(a1, o1, 0.0), self.term(a2, o2, 200.0)];
                        sum += both.into_iter().flatten().sum::<f64>();
                        negative += usize::from(is_negative(a1, a2, o1, o2));
                    }
                }
                (sum, negative)
            }

            /// A parallelepiped's areas across its edges and its weight.
            fn part(&self, n: [usize; 3], second: bool) -> Option<([S3; 3], f32)> {
                let [vx, vy, vz] = self.edges(n, second)?;
                let d = [cross(vy, vz), cross(vz, vx), cross(vx, vy)];
                let a = dot(vx, d[0]);
                let o = if second { self.o2 } else { self.o1 }[self.idx(n)];
                let w = if o.is_nan() || o == 0.0 || a.is_nan() {
                    0.0
                } else {
                    let share = f64::from(a / o);
                    ((self.k / f64::from(o)) / (1.0 + exp((self.k * share).min(200.0)))) as f32
                };
                Some((d, w))
            }

            /// Node `n`'s direction, the sum over the parallelepipeds it belongs to in their fixed order.
            pub fn direction(&self, [x, y, z]: [usize; 3]) -> S3 {
                let [nx, ny, nz] = self.dims;
                let mut out = [0.0f32; 3];
                let mut add = |w: f32, d: S3| {
                    for a in 0..3 {
                        out[a] += w * d[a];
                    }
                };
                if let Some((d, w)) = self.part([x, y, z], false).filter(|p| p.1 != 0.0) {
                    add(-w, std::array::from_fn(|a| (d[0][a] + d[2][a]) + d[1][a]));
                }
                let before = [
                    (x > 0).then(|| [x - 1, y, z]),
                    (y > 0).then(|| [x, y - 1, z]),
                    (z > 0).then(|| [x, y, z - 1]),
                ];
                for (a, n) in before.into_iter().enumerate() {
                    if let Some((d, w)) = n.and_then(|n| self.part(n, false)) {
                        add(w, d[a]);
                    }
                }
                if let Some((d, w)) = self.part([x, y, z], true).filter(|p| p.1 != 0.0) {
                    add(w, std::array::from_fn(|a| (d[0][a] - d[2][a]) - d[1][a]));
                }
                let after = [
                    (x + 1 < nx).then(|| [x + 1, y, z]),
                    (y + 1 < ny).then(|| [x, y + 1, z]),
                    (z + 1 < nz).then(|| [x, y, z + 1]),
                ];
                for (a, n) in after.into_iter().enumerate() {
                    if let Some((d, w)) = n.and_then(|n| self.part(n, true)) {
                        add(if a == 0 { -w } else { w }, d[a]);
                    }
                }
                out
            }
        }
    }

    /// The rows give the plain forms' values, the direction and the negative nodes to the bit, and the same bits in
    /// every copy this processor has, on grids of every size around the lanes' and with every exception: folded and
    /// stretched nodes (moves up to several units), original volumes of 0, `NaN` and below 0, positions that are
    /// infinite or `NaN`.
    #[test]
    fn rows_give_the_plain_forms_values() {
        let sizes = [1, 2, 3, 4, 5, 7, 8, 9, 15, 16, 17, 21];
        for (case, &nz) in sizes.iter().enumerate() {
            for (move_by, odd) in [(0.05, false), (0.6, true), (4.0, true)] {
                let dims = [3 + case % 3, 1 + (case * 5) % 7, nz];
                let (mut p, mut o1, mut o2) = grid(dims, move_by, 77 + case as u64);
                if odd {
                    let n = p.len();
                    // (where the node has the parallelepiped)
                    for (i, v) in [0.0, -1.0, 3.0, 1e-3].into_iter().enumerate() {
                        for (o, at) in [(&mut o1, i * 7 + 1), (&mut o2, i * 11 + 2)] {
                            if !o[at % n].is_nan() {
                                o[at % n] = v;
                            }
                        }
                    }
                    if move_by > 1.0 {
                        p[n / 2][1] = f64::INFINITY;
                        p[n / 3][2] = f64::NAN;
                    }
                }
                let plain = plain::Grid {
                    dims,
                    p: &p,
                    o1: &o1,
                    o2: &o2,
                    k: 20.0,
                };
                let mut first: Option<Vec<u64>> = None;
                for w in wide::widths() {
                    wide::limit(w);
                    let bits = check(&plain, w);
                    let first = first.get_or_insert_with(|| bits.clone());
                    assert!(*first == bits, "{w:?} {dims:?}");
                }
            }
        }
    }

    /// Checks every row's values and gives their bits.
    fn check(g: &plain::Grid, w: wide::Width) -> Vec<u64> {
        let bits = |v: f64| if v.is_nan() { u64::MAX } else { v.to_bits() };
        let mut all_bits = Vec::new();
        let [nx, ny, nz] = g.dims;
        let plane = ny * nz;
        let mut planes: Vec<Plane> = Vec::new();
        for x in 0..nx {
            let mut q = Plane::default();
            q.fill(planes.last(), nz, &g.p[x * plane..(x + 1) * plane], None);
            planes.push(q);
        }
        let slabs = |x: usize| Slabs {
            prev: x.checked_sub(1).map(|x| &planes[x]),
            cur: &planes[x],
            next: planes.get(x + 1),
        };
        let originals = Originals {
            first: g.o1,
            second: g.o2,
        };
        let mut b = BarrierRows::default();
        for x in 0..nx {
            let (mut sum, mut negative, mut alone) = (0.0, 0, 0);
            for y in 0..ny {
                let row = originals.row(x, y, [ny, nz]);
                negative += b.energy(slabs(x), row, g.k, &mut sum);
                alone += b.negative(slabs(x), row);
            }
            let want = g.energy(x);
            assert!(
                sum == want.0
                    || (sum.is_nan() && want.0.is_nan())
                    || (sum - want.0).abs() <= 1e-11 * want.0 + 1e-14,
                "{w:?} {:?}: {sum:e}, not {:e}",
                g.dims,
                want.0
            );
            assert_eq!((negative, alone), (want.1, want.1), "{w:?} {:?}", g.dims);
            all_bits.push(bits(sum));
        }
        // the direction, a task starting at every slab
        for x0 in 0..nx {
            let mut b = DirectionBufs::default();
            let how = (originals, [ny, nz], g.k);
            b.start(x0, x0.checked_sub(1).map(slabs), slabs(x0), how);
            for x in x0..nx {
                b.slab(x, slabs(x), (x + 1 < nx).then(|| slabs(x + 1)), how);
                for i in 0..plane {
                    let got = b.row(i / nz, nz).map(|v| v[i % nz]);
                    let want = g.direction([x, i / nz, i % nz]);
                    assert!(
                        (0..3).all(|a| got[a] == want[a] || (got[a].is_nan() && want[a].is_nan())),
                        "{w:?} {:?} from {x0}, node ({x}, {}, {}): {got:?}, not {want:?}",
                        g.dims,
                        i / nz,
                        i % nz
                    );
                    all_bits.extend(got.map(|v| bits(f64::from(v))));
                }
            }
        }
        all_bits
    }

    /// The exponential and the logarithm of the barrier, over their whole ranges.
    #[test]
    fn exponential_and_logarithm_are_close() {
        for i in -200_000..=700_000 {
            let v = f64::from(i) * 1e-3;
            let (got, want) = (exp_neg(v), larmorx_core::math::exp(-v));
            let off = (got.to_bits() as i64 - want.to_bits() as i64).abs();
            assert!(off <= 1, "exp(-{v}) = {got:e}, not {want:e}");
        }
        for i in 0..=1_000_000 {
            let m = 1.0 + f64::from(i) * 1e-6;
            let (got, want) = (log_near(m), larmorx_core::math::log(m));
            assert!(
                (got - want).abs() <= 1e-15 * want + 1e-18,
                "log({m}) = {got:e}, not {want:e}"
            );
        }
        assert_eq!(exp_neg(0.0), 1.0);
    }

    /// A weight is the one glibc's exponential gives, also where a last place of the double decides.
    #[test]
    fn weights_are_the_exponentials() {
        let plain = |a: f32, o: f32, k: f64| {
            let y = (k * f64::from(a / o)).min(200.0);
            (k / f64::from(o)) / (1.0 + exp_glibc(y))
        };
        let (mut seen, mut near) = (0u32, 0u32);
        for i in 0..4_000_000u32 {
            // (volumes from -1.4 to 2.6, in steps of a prime share)
            let a = (f64::from(i.wrapping_mul(2_654_435_761)) / 4_294_967_296.0 * 4.0 - 1.4) as f32;
            let o = 1.0 + (i % 1021) as f32 * 1.7e-4;
            let want = plain(a, o, 20.0);
            let got = weight(V([a; 1]), V([o; 1]), 20.0).0[0];
            assert_eq!(
                got.to_bits(),
                (want as f32).to_bits(),
                "volume {a}, original {o}"
            );
            seen += 1;
            near += u32::from((want.to_bits() & 0x1fff_ffff).abs_diff(0x1000_0000) < 1 << 12);
        }
        assert!(seen == 4_000_000 && near > 10, "{near} near the middle");
        // the double's last places on both sides of the middle between two single-precision numbers
        let middle = f64::from(1.5f32) + f64::from(f32::EPSILON) * 0.5;
        for k in 0..9u64 {
            assert!(near_the_middle(f64::from_bits(middle.to_bits() + k)));
            assert!(near_the_middle(f64::from_bits(middle.to_bits() - k)));
        }
        assert!(!near_the_middle(f64::from_bits(middle.to_bits() + 9)));
        assert!(!near_the_middle(f64::from_bits(middle.to_bits() - 9)));
        assert!(!near_the_middle(1.5));
    }

    /// The rows' speed (run by hand: `cargo test --release -p larmorx-fs-atlas lanes_speed -- --ignored
    /// --nocapture`): nanoseconds per node of each part, in each copy, one thread.
    #[test]
    #[ignore = "a timing"]
    fn lanes_speed() {
        let dims = [16usize, 128, 128];
        let (p, o1, o2) = grid(dims, 0.2, 7);
        let [_, ny, nz] = dims;
        let plane = ny * nz;
        let of = |x: usize| &p[x * plane..(x + 1) * plane];
        for w in wide::widths() {
            wide::limit(w);
            let time = |what: &str, f: &mut dyn FnMut()| {
                let mut best = f64::MAX;
                for _ in 0..40 {
                    let t = std::time::Instant::now();
                    f();
                    best = best.min(t.elapsed().as_secs_f64());
                }
                println!("{w:?} {what}: {:.2} ns per node", best * 1e9 / plane as f64);
            };
            let [mut prev, mut cur, mut next]: [Plane; 3] = Default::default();
            prev.fill(None, nz, of(4), None);
            cur.fill(Some(&prev), nz, of(5), None);
            next.fill(Some(&cur), nz, of(6), None);
            let slabs = Slabs {
                prev: Some(&prev),
                cur: &cur,
                next: Some(&next),
            };
            let o = Originals {
                first: &o1,
                second: &o2,
            };
            let row = |y: usize| o.row(5, y, [ny, nz]);
            let mut b = BarrierRows::default();
            let mut spare = Plane::default();
            let g: Vec<D3> = p[..plane].iter().map(|p| p.map(|v| v as f32)).collect();
            time("edges", &mut || spare.fill(Some(&prev), nz, of(5), None));
            time("edges along a line", &mut || {
                spare.fill(Some(&prev), nz, of(5), Some((&g, 0.1)))
            });
            time("negative nodes", &mut || {
                for y in 0..ny {
                    std::hint::black_box(b.negative(slabs, row(y)));
                }
            });
            time("the barrier", &mut || {
                let mut s = 0.0;
                for y in 0..ny {
                    b.energy(slabs, row(y), 20.0, &mut s);
                }
                std::hint::black_box(s);
            });
            let mut d = DirectionBufs::default();
            let how = (o, [ny, nz], 20.0);
            d.start(5, None, slabs, how);
            time("the direction", &mut || {
                let after = Slabs {
                    prev: Some(&cur),
                    cur: &next,
                    next: None,
                };
                d.slab(5, slabs, Some(after), how);
            });
        }
    }
}
