// SPDX-License-Identifier: Apache-2.0
//! The volume barrier of the energy (§4.4) and its direction (§4.7 step 4), a row of nodes at a time
//! (FREE: relay 38), in the copy compiled for the processor's vectors ([`larmorx_core::wide`]).
//!
//! The bits are the same in every copy, so on every processor: additions, multiplications and divisions
//! alone, and every sum over nodes in the same eight lanes. They agree to about 13 digits with the
//! plain form's, one node at a time with correctly rounded exponentials (kept in this file's tests).
//! The layout is chosen so that the compiler turns each loop into vector operations: the positions by component; the exceptions (a
//! node on the grid's face has one parallelepiped or none, an original volume of 0, exponents out of
//! range) as selected values instead of branches; a loop over a whole row, whose values at the row's
//! end are replaced after it; and the direction's eight contributions passed on from row to row and
//! slab to slab as they are made, so that no parallelepiped is stored.

use std::ops::{Add, Div, Mul, Sub};

use larmorx_core::math::log1p_in_place;
use larmorx_core::wide::{self, Kernel};

use crate::reg::{P3, cross, dot, sub};

// ------------------------------------------------------------------------------- positions

/// A slab's positions by component, with one value before and one after each (so that a row's
/// neighbours at `z - 1` and `z + 1` can be read for every node of every row; those past the row are
/// never used).
#[derive(Default)]
pub struct Plane([Vec<f64>; 3]);

/// A slab's positions and its neighbours' (`None` past the grid, or where they are not read).
#[derive(Clone, Copy)]
pub struct Slabs<'a> {
    pub prev: Option<&'a Plane>,
    pub cur: &'a Plane,
    pub next: Option<&'a Plane>,
}

/// A row's positions by component.
#[derive(Clone, Copy)]
struct Points<'a> {
    x: &'a [f64],
    y: &'a [f64],
    z: &'a [f64],
}

impl<'a> Points<'a> {
    /// The row alone, so that the compiler knows its length.
    #[inline(always)]
    fn to(self, n: usize) -> Points<'a> {
        Points {
            x: &self.x[..n],
            y: &self.y[..n],
            z: &self.z[..n],
        }
    }

    #[inline(always)]
    fn at(self, i: usize) -> P3 {
        [self.x[i], self.y[i], self.z[i]]
    }
}

impl Plane {
    /// The positions `p`, or `p + dt g` with `line` `(g, dt)`.
    pub fn fill(&mut self, p: &[P3], line: Option<(&[P3], f64)>) {
        for o in self.0.iter_mut() {
            o.resize(p.len() + 2, 0.0);
        }
        let [x, y, z] = self.0.each_mut().map(|o| &mut o[1..=p.len()]);
        wide::run(Fill { p, line, x, y, z });
    }

    /// Node `i`'s position.
    #[inline]
    pub fn node(&self, i: usize) -> P3 {
        [self.0[0][i + 1], self.0[1][i + 1], self.0[2][i + 1]]
    }

    /// Row `r` of rows of `n` nodes, each node's neighbour `by` (-1, 0 or 1) further along z.
    #[inline(always)]
    fn row(&self, r: usize, n: usize, by: isize) -> Points<'_> {
        let a = (r * n + 1).wrapping_add_signed(by);
        let [x, y, z] = self.0.each_ref().map(|v| &v[a..a + n]);
        Points { x, y, z }
    }
}

struct Fill<'a> {
    p: &'a [P3],
    line: Option<(&'a [P3], f64)>,
    x: &'a mut [f64],
    y: &'a mut [f64],
    z: &'a mut [f64],
}

impl Kernel for Fill<'_> {
    type Out = ();

    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        match self.line {
            None => fill_plain(self.p, self.x, self.y, self.z),
            Some((g, dt)) => fill_line(self.p, g, dt, self.x, self.y, self.z),
        }
    }
}

#[inline(always)]
fn fill_plain(p: &[P3], x: &mut [f64], y: &mut [f64], z: &mut [f64]) {
    for (((p, x), y), z) in p.iter().zip(x).zip(y).zip(z) {
        (*x, *y, *z) = (p[0], p[1], p[2]);
    }
}

#[inline(always)]
fn fill_line(p: &[P3], g: &[P3], dt: f64, x: &mut [f64], y: &mut [f64], z: &mut [f64]) {
    for ((((p, g), x), y), z) in p.iter().zip(g).zip(x).zip(y).zip(z) {
        *x = p[0] + dt * g[0];
        *y = p[1] + dt * g[1];
        *z = p[2] + dt * g[2];
    }
}

// ------------------------------------------------------------------------------- the edges

/// A row's place in its slab and the volumes its nodes' parallelepipeds had at first.
#[derive(Clone, Copy)]
pub struct Row<'a> {
    pub y: usize,
    pub ny: usize,
    pub nz: usize,
    /// The first and the second parallelepiped's original volumes.
    pub first: &'a [f64],
    pub second: &'a [f64],
}

/// The positions a row's parallelepipeds of one kind are made of: the nodes' and their neighbours'
/// along x, y and z.
#[derive(Clone, Copy)]
struct Corners<'a> {
    c: Points<'a>,
    x: Points<'a>,
    y: Points<'a>,
    z: Points<'a>,
}

impl<'a> Corners<'a> {
    /// The first parallelepipeds': the neighbours at `x + 1`, `y + 1` and `z + 1`; `None` when the
    /// row's nodes have none. (The row's last node has none: its values are not used.)
    #[inline(always)]
    fn first(s: Slabs<'a>, r: Row) -> Option<Corners<'a>> {
        let next = s.next?;
        (r.y + 1 < r.ny).then(|| Corners {
            c: s.cur.row(r.y, r.nz, 0),
            x: next.row(r.y, r.nz, 0),
            y: s.cur.row(r.y + 1, r.nz, 0),
            z: s.cur.row(r.y, r.nz, 1),
        })
    }

    /// The second parallelepipeds': the neighbours at `x - 1`, `y - 1` and `z - 1`. (The row's first
    /// node has none.)
    #[inline(always)]
    fn second(s: Slabs<'a>, r: Row) -> Option<Corners<'a>> {
        let prev = s.prev?;
        (r.y > 0).then(|| Corners {
            c: s.cur.row(r.y, r.nz, 0),
            x: prev.row(r.y, r.nz, 0),
            y: s.cur.row(r.y - 1, r.nz, 0),
            z: s.cur.row(r.y, r.nz, -1),
        })
    }

    #[inline(always)]
    fn to(self, n: usize) -> Corners<'a> {
        Corners {
            c: self.c.to(n),
            x: self.x.to(n),
            y: self.y.to(n),
            z: self.z.to(n),
        }
    }

    /// Node `i`'s edges along x, y and z: the first parallelepiped's from the node to its
    /// neighbours; the second's (`SECOND`) along x from the neighbour to the node.
    #[inline(always)]
    fn edges<const SECOND: bool>(self, i: usize) -> [P3; 3] {
        let (c, x) = (self.c.at(i), self.x.at(i));
        [
            if SECOND { sub(c, x) } else { sub(x, c) },
            sub(self.y.at(i), c),
            sub(self.z.at(i), c),
        ]
    }

    #[inline(always)]
    fn volume<const SECOND: bool>(self, i: usize) -> f64 {
        let [vx, vy, vz] = self.edges::<SECOND>(i);
        dot(cross(vy, vz), vx)
    }
}

// ------------------------------------------------------------------------------- the barrier

/// One thread's rows for the barrier.
#[derive(Default)]
pub struct BarrierRows {
    /// The nodes' first and second volumes, `NaN` where a node has none.
    volumes: [Vec<f64>; 2],
    /// The first parallelepipeds' exponents, then the second ones'; then their terms.
    terms: Vec<f64>,
    /// The terms that are not an exponential's: a constant, else `NaN`.
    fixed: Vec<f64>,
}

/// An exponent for the nodes whose term is a constant (any that the logarithm's fast path takes
/// after the exponential).
const NO_EXPONENT: f64 = -20.0;

impl BarrierRows {
    fn rows(&mut self, nz: usize) {
        for v in &mut self.volumes {
            v.resize(nz, 0.0);
        }
        self.terms.resize(2 * nz, 0.0);
        self.fixed.resize(2 * nz, 0.0);
    }

    /// Adds the row's barrier terms (§4.4's `E_J`: its nodes' first parallelepipeds', then their
    /// second ones', summed in eight lanes) to `sum` and gives the row's negative nodes (§4.4.1).
    pub fn energy(&mut self, slabs: Slabs, row: Row, k: f64, sum: &mut f64) -> usize {
        self.rows(row.nz);
        let negative = wide::run(Barrier {
            slabs,
            row,
            k: Some(k),
            b: self,
        });
        log1p_in_place(&mut self.terms);
        *sum += wide::run(Terms {
            terms: &mut self.terms,
            fixed: &self.fixed,
        });
        negative
    }

    /// The row's negative nodes alone.
    pub fn negative(&mut self, slabs: Slabs, row: Row) -> usize {
        self.rows(row.nz);
        wide::run(Barrier {
            slabs,
            row,
            k: None,
            b: self,
        })
    }
}

/// A row's volumes, its negative nodes and, with the sharpness `k`, its barrier's exponentials.
struct Barrier<'a> {
    slabs: Slabs<'a>,
    row: Row<'a>,
    k: Option<f64>,
    b: &'a mut BarrierRows,
}

impl Kernel for Barrier<'_> {
    type Out = usize;

    #[inline(always)]
    fn run<const BYTES: usize>(self) -> usize {
        let Barrier { slabs, row, k, b } = self;
        let nz = row.nz;
        let [a1, a2] = &mut b.volumes;
        let (a1, a2) = (&mut a1[..nz], &mut a2[..nz]);
        match Corners::first(slabs, row) {
            Some(c) => {
                volumes::<false>(c, a1);
                a1[nz - 1] = f64::NAN;
            }
            None => a1.fill(f64::NAN),
        }
        match Corners::second(slabs, row) {
            Some(c) => {
                volumes::<true>(c, a2);
                a2[0] = f64::NAN;
            }
            None => a2.fill(f64::NAN),
        }
        if let Some(k) = k {
            let (e1, e2) = b.terms[..2 * nz].split_at_mut(nz);
            let (f1, f2) = b.fixed[..2 * nz].split_at_mut(nz);
            // above 200 (FS-272): 0 for the first parallelepiped, 200 for the second
            exponents(a1, row.first, k, 0.0, e1, f1);
            exponents(a2, row.second, k, 200.0, e2, f2);
            exponentials(&mut b.terms[..2 * nz]);
        }
        negative(a1, a2, row.first, row.second)
    }
}

/// The sum of a row's terms: each the logarithm made, or the constant that stands for it.
struct Terms<'a> {
    terms: &'a mut [f64],
    fixed: &'a [f64],
}

impl Kernel for Terms<'_> {
    type Out = f64;

    #[inline(always)]
    fn run<const BYTES: usize>(self) -> f64 {
        for (t, &f) in self.terms.iter_mut().zip(self.fixed) {
            *t = if f.is_nan() { *t } else { f };
        }
        crate::smooth::sum_lanes(self.terms)
    }
}

/// `exp` of every value, within an ulp or two (FREE: relay 38; the values only weigh and sum: a last
/// bit of one term is far below the energy's own rounding). `x = n ln 2 + r` with `|r| <= ln 2 / 2`,
/// Taylor's polynomial of `exp(r)` to the 13th power, `2^n` from its bits. Additions and
/// multiplications alone, so every processor gives the same bits. Below -700 the value of -700
/// (1e-304); a NaN stays NaN; never above 709 here (the exponents end at 200).
#[inline(always)]
fn exponentials(x: &mut [f64]) {
    // 1.5 * 2^52: its sum with a number below 2^51 holds the nearest whole number in its low bits
    const ROUND: f64 = 6755399441055744.0;
    // ln 2 in two parts, the first with 21 zero bits at its end (n times it is exact)
    const LN2_HIGH: f64 = f64::from_bits(0x3fe6_2e42_fee0_0000);
    const LN2_LOW: f64 = f64::from_bits(0x3dea_39ef_3579_3c76);
    const C: [f64; 14] = [
        1.0,
        1.0,
        1.0 / 2.0,
        1.0 / 6.0,
        1.0 / 24.0,
        1.0 / 120.0,
        1.0 / 720.0,
        1.0 / 5040.0,
        1.0 / 40320.0,
        1.0 / 362880.0,
        1.0 / 3628800.0,
        1.0 / 39916800.0,
        1.0 / 479001600.0,
        1.0 / 6227020800.0,
    ];
    for v in x.iter_mut() {
        let x = if *v < -700.0 { -700.0 } else { *v };
        let t = x * std::f64::consts::LOG2_E + ROUND;
        let n = t - ROUND;
        let r = (x - n * LN2_HIGH) - n * LN2_LOW;
        let (r2, r4) = (r * r, (r * r) * (r * r));
        let low = (C[0] + r * C[1]) + r2 * (C[2] + r * C[3]);
        let middle = (C[4] + r * C[5]) + r2 * (C[6] + r * C[7]);
        let high = (C[8] + r * C[9]) + r2 * (C[10] + r * C[11]);
        let top = C[12] + r * C[13];
        let p = low + r4 * (middle + r4 * (high + r4 * top));
        let scale = f64::from_bits(t.to_bits().wrapping_add(1023) << 52);
        *v = p * scale;
    }
}

#[inline(always)]
fn volumes<const SECOND: bool>(c: Corners, a: &mut [f64]) {
    let n = a.len();
    let c = c.to(n);
    for i in 0..n {
        a[i] = c.volume::<SECOND>(i);
    }
}

/// The barrier's exponents `-k a / o` of the volumes `a` with the original volumes `o`, and the
/// terms that need none: 0 without a volume or with the original volume 0, `high` above 200, 0
/// below -30 (its value is below 1e-13).
#[inline(always)]
fn exponents(a: &[f64], o: &[f64], k: f64, high: f64, e: &mut [f64], fixed: &mut [f64]) {
    let n = a.len();
    let (o, e, fixed) = (&o[..n], &mut e[..n], &mut fixed[..n]);
    for i in 0..n {
        let x = -k * a[i] / o[i];
        let none = a[i].is_nan() | o[i].is_nan() | (o[i] == 0.0);
        let (above, below) = (x > 200.0, x < -30.0);
        let f = if below { 0.0 } else { f64::NAN };
        let f = if above { high } else { f };
        fixed[i] = if none { 0.0 } else { f };
        e[i] = if none | above | below { NO_EXPONENT } else { x };
    }
}

/// §4.4.1's negative nodes ([`crate::reg::is_negative`], with selects).
#[inline(always)]
fn negative(a1: &[f64], a2: &[f64], o1: &[f64], o2: &[f64]) -> usize {
    let n = a1.len();
    let (a2, o1, o2) = (&a2[..n], &o1[..n], &o2[..n]);
    let mut count = 0u64;
    for i in 0..n {
        let both = 0.5 * (o1[i] + o2[i]);
        let area = if a2[i].is_nan() { o1[i] } else { both };
        let area = if a1[i].is_nan() { o2[i] } else { area };
        // (a comparison with NaN is false: a node without volumes has none at 0 or below)
        count += u64::from((area > 0.0) & ((a1[i] <= 0.0) | (a2[i] <= 0.0)));
    }
    count as usize
}

// ------------------------------------------------------------------------------- nodes in lanes

/// `N` nodes' values.
#[derive(Clone, Copy)]
struct V<const N: usize>([f64; N]);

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
    fn all(v: f64) -> V<N> {
        V([v; N])
    }

    /// The nodes from `i`.
    #[inline(always)]
    fn at(s: &[f64], i: usize) -> V<N> {
        V(s[i..i + N].try_into().expect("N lanes"))
    }

    #[inline(always)]
    fn put(self, s: &mut [f64], i: usize) {
        s[i..i + N].copy_from_slice(&self.0);
    }

    /// Where `test` holds of (`self`, `o`).
    #[inline(always)]
    fn test(self, o: V<N>, test: impl Fn(f64, f64) -> bool) -> M<N> {
        let mut r = [false; N];
        for l in 0..N {
            r[l] = test(self.0[l], o.0[l]);
        }
        M(r)
    }
}

/// A condition on `N` nodes.
#[derive(Clone, Copy)]
struct M<const N: usize>([bool; N]);

impl<const N: usize> M<N> {
    /// `a` where the condition holds, else `b`.
    #[inline(always)]
    fn pick(self, a: V<N>, b: V<N>) -> V<N> {
        let mut r = b.0;
        for l in 0..N {
            r[l] = if self.0[l] { a.0[l] } else { b.0[l] };
        }
        V(r)
    }
}

type V3<const N: usize> = [V<N>; 3];

#[inline(always)]
fn sub3<const N: usize>(a: V3<N>, b: V3<N>) -> V3<N> {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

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

/// The start of the block after the one at `z` of the nodes up to `to`, the last one moved back so
/// that it ends there (its first nodes are then computed twice, alike); `None` after it.
#[inline(always)]
fn next_block<const N: usize>(z: usize, to: usize) -> Option<usize> {
    (z + N < to).then(|| (z + N).min(to - N))
}

/// Calls `$f` with the lane count `N` that fits the copy's vectors and a row of `$n` nodes.
macro_rules! by_width {
    ($bytes:expr, $n:expr, $f:ident($($a:expr),* $(,)?)) => {
        if $bytes == 64 && $n >= 8 {
            $f::<8>($($a),*)
        } else if $bytes >= 32 && $n >= 4 {
            $f::<4>($($a),*)
        } else if $n >= 2 {
            $f::<2>($($a),*)
        } else {
            $f::<1>($($a),*)
        }
    };
}

// ------------------------------------------------------------------------------- the direction

/// Values of a row or a slab, by component.
type Rows3 = [Vec<f64>; 3];

/// One task's buffers for the barrier's direction. A node's direction adds the contributions of
/// the parallelepipeds it belongs to: its own first one, those of the nodes at `x - 1`, `y - 1`
/// and `z - 1`; its own second one, those at `x + 1`, `y + 1` and `z + 1`.
#[derive(Default)]
pub struct DirectionBufs {
    /// The first parallelepipeds' contributions to the nodes at `x + 1`: the slab before's, this
    /// slab's.
    to_x: [Rows3; 2],
    /// The second parallelepipeds' weights: this slab's, the next one's.
    weights: [Vec<f64>; 2],
    /// Exponents of a row of first parallelepipeds, then of second ones.
    e: Vec<f64>,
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
    out: Vec<P3>,
}

/// Adds to a row of directions `g` the smoothness's sums over 26 neighbours and the barrier's
/// directions, each with its weight, and scales a direction longer than `max` to that length (§4.7
/// steps 3 to 5).
pub fn finish(
    g: &mut [P3],
    smooth: Option<([&[f64]; 3], f64)>,
    barrier: Option<(&[P3], f64)>,
    max: f64,
) {
    wide::run(Finish {
        g,
        smooth,
        barrier,
        max,
    });
}

struct Finish<'a> {
    g: &'a mut [P3],
    smooth: Option<([&'a [f64]; 3], f64)>,
    barrier: Option<(&'a [P3], f64)>,
    max: f64,
}

impl Kernel for Finish<'_> {
    type Out = ();

    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        let Finish {
            g,
            smooth,
            barrier,
            max,
        } = self;
        if let Some((s, w)) = smooth {
            add_smooth(g, s, w);
        }
        if let Some((b, w)) = barrier {
            for (g, b) in g.iter_mut().zip(b) {
                for a in 0..3 {
                    g[a] += w * b[a];
                }
            }
        }
        for g in g.iter_mut() {
            let len = dot(*g, *g).sqrt();
            let k = if len > max { max / len } else { 1.0 };
            *g = [g[0] * k, g[1] * k, g[2] * k];
        }
    }
}

#[inline(always)]
fn add_smooth(g: &mut [P3], [x, y, z]: [&[f64]; 3], w: f64) {
    let n = g.len();
    let (x, y, z) = (&x[..n], &y[..n], &z[..n]);
    for i in 0..n {
        g[i][0] += w * x[i] / 26.0;
        g[i][1] += w * y[i] / 26.0;
        g[i][2] += w * z[i] / 26.0;
    }
}

impl DirectionBufs {
    /// Before a task's first slab `x`: the contributions slab `x - 1` sends to it (`before`: the
    /// slabs around `x - 1` and its original first volumes; `None` for the grid's first slab), and the
    /// weights of its second parallelepipeds (`slabs` around `x`, its original second volumes).
    pub fn start(
        &mut self,
        before: Option<(Slabs, &[f64])>,
        (slabs, second): (Slabs, &[f64]),
        [ny, nz]: [usize; 2],
        k: f64,
    ) {
        for r in self.to_x.iter_mut().flatten().chain(&mut self.weights) {
            r.resize(ny * nz, 0.0);
        }
        self.e.resize(2 * nz, 0.0);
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
            let (e, _) = self.e.split_at_mut(nz);
            let row = Row {
                y,
                ny,
                nz,
                first: &[],
                second: &[],
            };
            if let Some((s, o)) = before {
                let row = Row {
                    first: &o[r.clone()],
                    ..row
                };
                wide::run(Exponents {
                    slabs: s,
                    row,
                    second: false,
                    k,
                    e,
                });
                wide::run(First {
                    slabs: s,
                    row,
                    k,
                    e,
                    to_x: part(&mut self.to_x[0], r.clone()),
                    own: None,
                });
            }
            let row = Row {
                second: &second[r.clone()],
                ..row
            };
            wide::run(Exponents {
                slabs,
                row,
                second: true,
                k,
                e,
            });
            wide::run(Weights {
                slabs,
                row,
                k,
                e,
                w: &mut self.weights[0][r],
                back_x: None,
            });
        }
    }

    /// The directions of the slab `slabs` is around (its original first volumes `first`) into `out`;
    /// `after`: the slabs around the next one and its original second volumes (`None` for the grid's
    /// last). Leaves the buffers ready for the next slab.
    pub fn slab(
        &mut self,
        (slabs, first): (Slabs, &[f64]),
        after: Option<(Slabs, &[f64])>,
        [ny, nz]: [usize; 2],
        k: f64,
    ) {
        for r in [&mut self.own2[0], &mut self.back_z[0], &mut self.to_y[0]] {
            r.iter_mut().for_each(|v| v.fill(0.0));
        }
        self.out.resize(ny * nz, [0.0; 3]);
        let mut out = std::mem::take(&mut self.out);
        for (y, out) in out.chunks_mut(nz).enumerate() {
            let r = y * nz..(y + 1) * nz;
            let row = Row {
                y,
                ny,
                nz,
                first: &first[r.clone()],
                second: &[],
            };
            let next = after.map(|(s, o)| {
                (
                    s,
                    Row {
                        second: &o[r.clone()],
                        ..row
                    },
                )
            });
            let (e1, e2) = self.e.split_at_mut(nz);
            wide::run(Exponents {
                slabs,
                row,
                second: false,
                k,
                e: e1,
            });
            wide::run(First {
                slabs,
                row,
                k,
                e: e1,
                to_x: part(&mut self.to_x[1], r.clone()),
                own: Some([
                    part(&mut self.own1, 0..nz),
                    part(&mut self.to_y[1], 0..nz),
                    part(&mut self.to_z, 1..nz + 1),
                ]),
            });
            if let Some((slabs, row)) = next {
                wide::run(Exponents {
                    slabs,
                    row,
                    second: true,
                    k,
                    e: e2,
                });
                wide::run(Weights {
                    slabs,
                    row,
                    k,
                    e: e2,
                    w: &mut self.weights[1][r.clone()],
                    back_x: Some(part(&mut self.back_x, 0..nz)),
                });
            }
            // the second parallelepipeds of the row after, whose weights are known
            if y + 1 < ny {
                wide::run(Second {
                    slabs,
                    row: Row { y: y + 1, ..row },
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
                out,
            });
            self.own2.swap(0, 1);
            self.back_z.swap(0, 1);
            self.to_y.swap(0, 1);
        }
        self.out = out;
        self.to_x.swap(0, 1);
        self.weights.swap(0, 1);
    }

    /// Row `y` of the slab's directions.
    pub fn row(&self, y: usize, nz: usize) -> &[P3] {
        &self.out[y * nz..(y + 1) * nz]
    }
}

fn part(s: &mut Rows3, r: std::ops::Range<usize>) -> [&mut [f64]; 3] {
    s.each_mut().map(|v| &mut v[r.clone()])
}

fn all(s: &Rows3, r: std::ops::Range<usize>) -> [&[f64]; 3] {
    s.each_ref().map(|v| &v[r.clone()])
}

/// The edges at `N` nodes from `z` ([`Corners::edges`]).
#[inline(always)]
fn edges<const SECOND: bool, const N: usize>(c: Corners, z: usize) -> [V3<N>; 3] {
    let load = |p: Points| [V::at(p.x, z), V::at(p.y, z), V::at(p.z, z)];
    let (n, x) = (load(c.c), load(c.x));
    [
        if SECOND { sub3(n, x) } else { sub3(x, n) },
        sub3(load(c.y), n),
        sub3(load(c.z), n),
    ]
}

/// Whether a parallelepiped of volume `a` and original volume `o` has a weight.
#[inline(always)]
fn weighted<const N: usize>(a: V<N>, o: V<N>) -> M<N> {
    let mut r = [false; N];
    for l in 0..N {
        r[l] = !(o.0[l].is_nan() | (o.0[l] == 0.0) | a.0[l].is_nan());
    }
    M(r)
}

/// A parallelepiped's weight in the direction, `(k / o) / (1 + exp(min(k a / o, 200)))` with the
/// exponential given; 0 where it has none.
#[inline(always)]
fn weight<const N: usize>(a: V<N>, o: V<N>, k: f64, exp: V<N>) -> V<N> {
    let w = V::all(k) / o / (V::all(1.0) + exp);
    weighted(a, o).pick(w, V::all(0.0))
}

/// `v`'s components at `z` of `out`.
#[inline(always)]
fn put3<const N: usize>(v: V3<N>, out: &mut [&mut [f64]; 3], z: usize) {
    for (o, v) in out.iter_mut().zip(v) {
        v.put(o, z);
    }
}

#[inline(always)]
fn scaled<const N: usize>(w: V<N>, v: V3<N>) -> V3<N> {
    [w * v[0], w * v[1], w * v[2]]
}

/// The exponentials `exp(min(k a / o, 200))` of a row's first or second parallelepipeds' weights (any
/// where there is none).
struct Exponents<'a> {
    slabs: Slabs<'a>,
    row: Row<'a>,
    second: bool,
    k: f64,
    e: &'a mut [f64],
}

impl Kernel for Exponents<'_> {
    type Out = ();

    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        let Exponents {
            slabs,
            row,
            second,
            k,
            e,
        } = self;
        let n = row.nz;
        if second {
            match Corners::second(slabs, row) {
                Some(c) => {
                    weight_exponents::<true>(c, row.second, k, e);
                    e[0] = NO_EXPONENT;
                }
                None => e.fill(NO_EXPONENT),
            }
        } else {
            match Corners::first(slabs, row) {
                Some(c) => {
                    weight_exponents::<false>(c, row.first, k, e);
                    e[n - 1] = NO_EXPONENT;
                }
                None => e.fill(NO_EXPONENT),
            }
        }
        exponentials(e);
    }
}

#[inline(always)]
fn weight_exponents<const SECOND: bool>(c: Corners, o: &[f64], k: f64, e: &mut [f64]) {
    let n = e.len();
    let (c, o) = (c.to(n), &o[..n]);
    for i in 0..n {
        let a = c.volume::<SECOND>(i);
        let x = k * a / o[i];
        // (`f64::min`: 200 for a NaN too)
        let x = if x < 200.0 { x } else { 200.0 };
        let some = !(o[i].is_nan() | (o[i] == 0.0) | a.is_nan());
        e[i] = if some { x } else { NO_EXPONENT };
    }
}

/// A row's first parallelepipeds' contributions: to the nodes at `x + 1` (`to_x`) and, with `own`,
/// to their own nodes, to those at `y + 1` and to those at `z + 1`.
struct First<'a> {
    slabs: Slabs<'a>,
    row: Row<'a>,
    k: f64,
    e: &'a [f64],
    to_x: [&'a mut [f64]; 3],
    own: Option<[[&'a mut [f64]; 3]; 3]>,
}

impl Kernel for First<'_> {
    type Out = ();

    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        let First {
            slabs,
            row,
            k,
            e,
            mut to_x,
            own,
        } = self;
        let last = row.nz - 1;
        let Some(c) = Corners::first(slabs, row) else {
            to_x.into_iter().for_each(|v| v.fill(0.0));
            for v in own.into_iter().flatten().flatten() {
                v.fill(0.0);
            }
            return;
        };
        match own {
            None => by_width!(BYTES, row.nz, first_to_x(c, row.first, k, e, &mut to_x)),
            Some([mut own, mut to_y, mut to_z]) => {
                by_width!(
                    BYTES,
                    row.nz,
                    first(
                        c, row.first, k, e, &mut own, &mut to_x, &mut to_y, &mut to_z
                    )
                );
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
#[allow(clippy::too_many_arguments)]
fn first<const N: usize>(
    c: Corners,
    o: &[f64],
    k: f64,
    e: &[f64],
    own: &mut [&mut [f64]; 3],
    to_x: &mut [&mut [f64]; 3],
    to_y: &mut [&mut [f64]; 3],
    to_z: &mut [&mut [f64]; 3],
) {
    let zero = V::<N>::all(0.0);
    let mut at = Some(0);
    while let Some(z) = at {
        let [vx, vy, vz] = edges::<false, N>(c, z);
        let d = [cross3(vy, vz), cross3(vz, vx), cross3(vx, vy)];
        let w = weight(dot3(d[0], vx), V::at(o, z), k, V::at(e, z));
        // its own node's: minus the three areas' sum, nothing with the weight 0
        let some = w.test(zero, |a, b| a != b);
        let minus = V(w.0.map(|v| -v));
        let s = std::array::from_fn(|a| some.pick(minus * (d[0][a] + d[1][a] + d[2][a]), zero));
        put3(s, own, z);
        put3(scaled(w, d[0]), to_x, z);
        put3(scaled(w, d[1]), to_y, z);
        put3(scaled(w, d[2]), to_z, z);
        at = next_block::<N>(z, e.len());
    }
}

#[inline(always)]
fn first_to_x<const N: usize>(
    c: Corners,
    o: &[f64],
    k: f64,
    e: &[f64],
    to_x: &mut [&mut [f64]; 3],
) {
    let mut at = Some(0);
    while let Some(z) = at {
        let [vx, vy, vz] = edges::<false, N>(c, z);
        let d = cross3(vy, vz);
        let w = weight(dot3(d, vx), V::at(o, z), k, V::at(e, z));
        put3(scaled(w, d), to_x, z);
        at = next_block::<N>(z, e.len());
    }
}

/// A row's second parallelepipeds' weights and, with `back_x`, their contributions to the nodes at
/// `x - 1`.
struct Weights<'a> {
    slabs: Slabs<'a>,
    row: Row<'a>,
    k: f64,
    e: &'a [f64],
    w: &'a mut [f64],
    back_x: Option<[&'a mut [f64]; 3]>,
}

impl Kernel for Weights<'_> {
    type Out = ();

    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        let Weights {
            slabs,
            row,
            k,
            e,
            w,
            mut back_x,
        } = self;
        let Some(c) = Corners::second(slabs, row) else {
            w.fill(0.0);
            back_x.into_iter().flatten().for_each(|v| v.fill(0.0));
            return;
        };
        by_width!(
            BYTES,
            row.nz,
            second_weights(c, row.second, k, e, w, &mut back_x)
        );
        w[0] = 0.0;
        back_x.into_iter().flatten().for_each(|v| v[0] = 0.0);
    }
}

#[inline(always)]
fn second_weights<const N: usize>(
    c: Corners,
    o: &[f64],
    k: f64,
    e: &[f64],
    w: &mut [f64],
    back: &mut Option<[&mut [f64]; 3]>,
) {
    let mut at = Some(0);
    while let Some(z) = at {
        let [vx, vy, vz] = edges::<true, N>(c, z);
        let d = cross3(vy, vz);
        let v = weight(dot3(d, vx), V::at(o, z), k, V::at(e, z));
        v.put(w, z);
        if let Some(back) = back {
            put3(scaled(V(v.0.map(|v| -v)), d), back, z);
        }
        at = next_block::<N>(z, e.len());
    }
}

/// A row's second parallelepipeds' contributions with the weights `w`: to their own nodes, to those
/// at `y - 1` and to those at `z - 1`.
struct Second<'a> {
    slabs: Slabs<'a>,
    row: Row<'a>,
    w: &'a [f64],
    own: [&'a mut [f64]; 3],
    back_y: [&'a mut [f64]; 3],
    back_z: [&'a mut [f64]; 3],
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
        let Some(c) = Corners::second(slabs, row) else {
            for v in own.into_iter().chain(back_y).chain(back_z) {
                v.fill(0.0);
            }
            return;
        };
        by_width!(
            BYTES,
            row.nz,
            second(c, w, &mut own, &mut back_y, &mut back_z)
        );
        for v in own.into_iter().chain(back_y).chain(back_z) {
            v[0] = 0.0;
        }
    }
}

#[inline(always)]
fn second<const N: usize>(
    c: Corners,
    w: &[f64],
    own: &mut [&mut [f64]; 3],
    back_y: &mut [&mut [f64]; 3],
    back_z: &mut [&mut [f64]; 3],
) {
    let zero = V::<N>::all(0.0);
    let mut at = Some(0);
    while let Some(z) = at {
        let [vx, vy, vz] = edges::<true, N>(c, z);
        let d = [cross3(vy, vz), cross3(vz, vx), cross3(vx, vy)];
        let v = V::<N>::at(w, z);
        // its own node's: the area across x less the two others, nothing with the weight 0
        let some = v.test(zero, |a, b| a != b);
        let s = std::array::from_fn(|a| some.pick(v * (d[0][a] - d[1][a] - d[2][a]), zero));
        put3(s, own, z);
        put3(scaled(v, d[1]), back_y, z);
        put3(scaled(v, d[2]), back_z, z);
        at = next_block::<N>(z, w.len());
    }
}

/// The sum of a row's eight contributions, in their order: the second one only with a slab `before`,
/// the sixth only with one `after`.
struct Total<'a> {
    parts: [[&'a [f64]; 3]; 8],
    before: bool,
    after: bool,
    out: &'a mut [P3],
}

impl Kernel for Total<'_> {
    type Out = ();

    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        let given = [true, self.before, true, true, true, self.after, true, true];
        by_width!(BYTES, self.out.len(), total(&self.parts, given, self.out));
    }
}

#[inline(always)]
fn total<const N: usize>(parts: &[[&[f64]; 3]; 8], given: [bool; 8], out: &mut [P3]) {
    let mut at = Some(0);
    while let Some(z) = at {
        let mut s = [V::<N>::all(0.0); 3];
        for (p, given) in parts.iter().zip(given) {
            if given {
                for a in 0..3 {
                    s[a] = s[a] + V::at(p[a], z);
                }
            }
        }
        let o: &mut [P3; N] = (&mut out[z..z + N]).try_into().expect("N lanes");
        for l in 0..N {
            o[l] = [s[0].0[l], s[1].0[l], s[2].0[l]];
        }
        at = next_block::<N>(z, out.len());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A grid of positions one unit apart, each moved by up to `move_by` along each axis, and the
    /// original volumes of the grid before the moves (all 1, or `NaN` where a node has none).
    fn grid([nx, ny, nz]: [usize; 3], move_by: f64, mut s: u64) -> (Vec<P3>, Vec<f64>, Vec<f64>) {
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
                    o1.push(if first { 1.0 } else { f64::NAN });
                    o2.push(if second { 1.0 } else { f64::NAN });
                }
            }
        }
        (p, o1, o2)
    }

    /// The plain forms: one node at a time, as §4.4 and §4.7 step 4 say them (relays 27 to 37).
    mod plain {
        use crate::reg::{P3, cross, dot, is_negative, sub};
        use larmorx_core::math::{exp, log1p};

        pub struct Grid<'a> {
            pub dims: [usize; 3],
            pub p: &'a [P3],
            pub o1: &'a [f64],
            pub o2: &'a [f64],
            pub k: f64,
        }

        impl Grid<'_> {
            fn idx(&self, [x, y, z]: [usize; 3]) -> usize {
                (x * self.dims[1] + y) * self.dims[2] + z
            }

            /// Node `n`'s edges of its first or second parallelepiped.
            fn edges(&self, [x, y, z]: [usize; 3], second: bool) -> Option<[P3; 3]> {
                let [nx, ny, nz] = self.dims;
                let c = self.p[self.idx([x, y, z])];
                if second {
                    (x > 0 && y > 0 && z > 0).then(|| {
                        [
                            sub(c, self.p[self.idx([x - 1, y, z])]),
                            sub(self.p[self.idx([x, y - 1, z])], c),
                            sub(self.p[self.idx([x, y, z - 1])], c),
                        ]
                    })
                } else {
                    (x + 1 < nx && y + 1 < ny && z + 1 < nz).then(|| {
                        [
                            sub(self.p[self.idx([x + 1, y, z])], c),
                            sub(self.p[self.idx([x, y + 1, z])], c),
                            sub(self.p[self.idx([x, y, z + 1])], c),
                        ]
                    })
                }
            }

            fn volume(&self, n: [usize; 3], second: bool) -> f64 {
                self.edges(n, second)
                    .map_or(f64::NAN, |[vx, vy, vz]| dot(cross(vy, vz), vx))
            }

            /// A barrier term, `None` where the node has none.
            fn term(&self, a: f64, o: f64, high: f64) -> Option<f64> {
                if a.is_nan() || o.is_nan() || o == 0.0 {
                    return None;
                }
                let e = -self.k * a / o;
                Some(if e > 200.0 {
                    high
                } else if e < -30.0 {
                    0.0
                } else {
                    log1p(exp(e))
                })
            }

            /// Slab `x`'s barrier and negative nodes.
            pub fn energy(&self, x: usize) -> (f64, usize) {
                let (mut sum, mut negative) = (0.0, 0);
                for y in 0..self.dims[1] {
                    for z in 0..self.dims[2] {
                        let n = [x, y, z];
                        let (o1, o2) = (self.o1[self.idx(n)], self.o2[self.idx(n)]);
                        let (a1, a2) = (self.volume(n, false), self.volume(n, true));
                        for t in [self.term(a1, o1, 0.0), self.term(a2, o2, 200.0)]
                            .into_iter()
                            .flatten()
                        {
                            sum += t;
                        }
                        negative += usize::from(is_negative(a1, a2, o1, o2));
                    }
                }
                (sum, negative)
            }

            /// A parallelepiped's areas across its edges and its weight.
            fn part(&self, n: [usize; 3], second: bool) -> Option<([P3; 3], f64)> {
                let [vx, vy, vz] = self.edges(n, second)?;
                let d = [cross(vy, vz), cross(vz, vx), cross(vx, vy)];
                let a = dot(d[0], vx);
                let o = if second { self.o2 } else { self.o1 }[self.idx(n)];
                let w = if o.is_nan() || o == 0.0 || a.is_nan() {
                    0.0
                } else {
                    (self.k / o) / (1.0 + exp((self.k * a / o).min(200.0)))
                };
                Some((d, w))
            }

            /// Node `n`'s direction, the sum over the parallelepipeds it belongs to in their fixed
            /// order, and the largest of its terms.
            pub fn direction(&self, [x, y, z]: [usize; 3]) -> (P3, f64) {
                let [nx, ny, nz] = self.dims;
                let (mut out, mut largest) = ([0.0f64; 3], 0.0f64);
                let mut add = |w: f64, d: P3| {
                    for a in 0..3 {
                        out[a] += w * d[a];
                        largest = largest.max((w * d[a]).abs());
                    }
                };
                if let Some((d, w)) = self.part([x, y, z], false).filter(|p| p.1 != 0.0) {
                    add(-w, std::array::from_fn(|a| d[0][a] + d[1][a] + d[2][a]));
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
                    add(w, std::array::from_fn(|a| d[0][a] - d[1][a] - d[2][a]));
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
                (out, largest)
            }
        }
    }

    /// The rows give the plain forms' values, and the same bits in every copy this processor has, on
    /// grids of every size around the lanes' and with every exception: folded and stretched nodes
    /// (moves up to several units), original volumes of 0, `NaN` and below 0, positions that are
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
                    for (i, v) in [0.0, f64::NAN, -1.0, 3.0, 1e-300].into_iter().enumerate() {
                        o1[(i * 7 + 1) % n] = v;
                        o2[(i * 11 + 2) % n] = v;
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
                    assert!(
                        first.get_or_insert_with(|| bits.clone()) == &bits,
                        "{w:?} {dims:?}"
                    );
                }
            }
        }
    }

    /// Checks every row's values and gives their bits.
    fn check(g: &plain::Grid, w: wide::Width) -> Vec<u64> {
        let near = |a: f64, b: f64, size: f64| {
            a == b || (a.is_nan() && b.is_nan()) || (a - b).abs() <= 1e-13 * size.abs().max(1e-300)
        };
        let bits = |v: f64| if v.is_nan() { u64::MAX } else { v.to_bits() };
        let mut all_bits = Vec::new();
        let [nx, ny, nz] = g.dims;
        let plane = ny * nz;
        let planes: Vec<Plane> = (0..nx)
            .map(|x| {
                let mut q = Plane::default();
                q.fill(&g.p[x * plane..(x + 1) * plane], None);
                q
            })
            .collect();
        let slabs = |x: usize| Slabs {
            prev: x.checked_sub(1).map(|x| &planes[x]),
            cur: &planes[x],
            next: planes.get(x + 1),
        };
        let slab = |o: &'_ [f64], x: usize| o[x * plane..(x + 1) * plane].to_vec();
        let mut b = BarrierRows::default();
        for x in 0..nx {
            let (mut sum, mut negative, mut alone) = (0.0, 0, 0);
            for y in 0..ny {
                let r = (x * ny + y) * nz..(x * ny + y + 1) * nz;
                let row = Row {
                    y,
                    ny,
                    nz,
                    first: &g.o1[r.clone()],
                    second: &g.o2[r],
                };
                negative += b.energy(slabs(x), row, g.k, &mut sum);
                alone += b.negative(slabs(x), row);
            }
            let want = g.energy(x);
            assert!(
                near(sum, want.0, want.0),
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
            let first = x0.checked_sub(1).map(|x| slab(g.o1, x));
            let before = first.as_ref().map(|o| (slabs(x0 - 1), &o[..]));
            b.start(before, (slabs(x0), &slab(g.o2, x0)), [ny, nz], g.k);
            for x in x0..nx {
                let second = (x + 1 < nx).then(|| slab(g.o2, x + 1));
                let after = second.as_ref().map(|o| (slabs(x + 1), &o[..]));
                b.slab((slabs(x), &slab(g.o1, x)), after, [ny, nz], g.k);
                for i in 0..plane {
                    let got = b.row(i / nz, nz)[i % nz];
                    let (want, size) = g.direction([x, i / nz, i % nz]);
                    assert!(
                        (0..3).all(|a| near(got[a], want[a], size)),
                        "{w:?} {:?} from {x0}, node ({x}, {}, {}): {got:?}, not {want:?}",
                        g.dims,
                        i / nz,
                        i % nz
                    );
                    all_bits.extend(got.map(bits));
                }
            }
        }
        all_bits
    }

    /// The exponential: within two ulps of the correctly rounded one from -700 to 700, exactly 1 at
    /// 0, the value of -700 below it, NaN for NaN.
    #[test]
    fn exponentials_are_close() {
        let mut x: Vec<f64> = (0..200_001).map(|i| i as f64 * 0.007 - 700.0).collect();
        x.extend([
            0.0,
            -0.0,
            1e-300,
            -1e-17,
            200.0,
            -20.0,
            0.5 * std::f64::consts::LN_2,
        ]);
        let mut y = x.clone();
        exponentials(&mut y);
        for (&x, &y) in x.iter().zip(&y) {
            let want = larmorx_core::math::exp(x);
            let ulps = y.to_bits().abs_diff(want.to_bits());
            assert!(ulps <= 2, "exp({x}) = {y:e}, {ulps} ulps from {want:e}");
        }
        let mut odd = [f64::NAN, -1e308, f64::NEG_INFINITY, -700.0, 0.0];
        exponentials(&mut odd);
        assert!(odd[0].is_nan() && odd[1] == odd[3] && odd[2] == odd[3] && odd[4] == 1.0);
        assert!(odd[3] > 0.0 && odd[3] < 1e-300);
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
        let mut planes: [Plane; 3] = Default::default();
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
            for (x, q) in planes.iter_mut().enumerate() {
                q.fill(&p[(x + 4) * plane..(x + 5) * plane], None);
            }
            let [prev, cur, next] = &planes;
            let slabs = Slabs {
                prev: Some(prev),
                cur,
                next: Some(next),
            };
            let row = |y: usize| Row {
                y,
                ny,
                nz,
                first: &o1[(5 * ny + y) * nz..(5 * ny + y + 1) * nz],
                second: &o2[(5 * ny + y) * nz..(5 * ny + y + 1) * nz],
            };
            let mut b = BarrierRows::default();
            let mut spare = Plane::default();
            time("positions", &mut || spare.fill(&p[..plane], None));
            time("positions along a line", &mut || {
                spare.fill(&p[..plane], Some((&p[plane..2 * plane], 0.1)))
            });
            time("negative nodes", &mut || {
                for y in 0..ny {
                    std::hint::black_box(b.negative(slabs, row(y)));
                }
            });
            b.rows(nz);
            time("the barrier's exponents", &mut || {
                for y in 0..ny {
                    std::hint::black_box(wide::run(Barrier {
                        slabs,
                        row: row(y),
                        k: Some(20.0),
                        b: &mut b,
                    }));
                }
            });
            let args: Vec<f64> = (0..ny)
                .flat_map(|y| {
                    wide::run(Barrier {
                        slabs,
                        row: row(y),
                        k: Some(20.0),
                        b: &mut b,
                    });
                    b.terms.clone()
                })
                .collect();
            let mut e = args.clone();
            time(
                "exponentials (two per node; correctly rounded)",
                &mut || {
                    e.copy_from_slice(&args);
                    for r in e.chunks_mut(2 * nz) {
                        larmorx_core::math::exp_in_place(r);
                    }
                },
            );
            let exps = e.clone();
            time("logarithms (two per node)", &mut || {
                e.copy_from_slice(&exps);
                for r in e.chunks_mut(2 * nz) {
                    log1p_in_place(r);
                }
            });
            time("the copy alone", &mut || {
                e.copy_from_slice(&exps);
                std::hint::black_box(&e);
            });
            time("the barrier whole", &mut || {
                let mut s = 0.0;
                for y in 0..ny {
                    b.energy(slabs, row(y), 20.0, &mut s);
                }
                std::hint::black_box(s);
            });
            let mut d = DirectionBufs::default();
            let o = |x: usize, o: &'_ [f64]| -> Vec<f64> { o[x * plane..(x + 1) * plane].to_vec() };
            let (f, s, n) = (o(5, &o1), o(5, &o2), o(6, &o2));
            d.start(None, (slabs, &s), [ny, nz], 20.0);
            time("the direction", &mut || {
                let after = Slabs {
                    prev: Some(cur),
                    cur: next,
                    next: None,
                };
                d.slab((slabs, &f), Some((after, &n)), [ny, nz], 20.0);
            });
        }
    }
}
