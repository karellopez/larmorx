// SPDX-License-Identifier: Apache-2.0
//! The volume barrier of the energy (§4.4) and its direction (§4.7 step 4) in single precision, a row of
//! nodes at a time (FREE: relay 39), in the copy compiled for the processor's vectors
//! ([`larmorx_core::wide`]): sixteen nodes per operation with AVX-512.
//!
//! What single precision needs is small numbers. A node is held as its displacement from the grid the
//! registration started from ([`Start`]), so an edge is the grid's own edge plus the difference of two
//! displacements, good to about 1e-6 of its length; FreeSurfer keeps its edges and volumes in single
//! precision too. The parallelepipeds of that grid all have one volume, so the ratios need no table
//! ([`Originals`] keeps one for a start that is no grid).
//!
//! The bits are the same in every copy, so on every processor: additions, multiplications and divisions
//! alone, and the sums over nodes in the same sixteen lanes. The direction's eight contributions pass
//! from row to row and slab to slab as they are made, so that no parallelepiped is stored.

use std::ops::{Add, Div, Mul, Sub};

use larmorx_core::wide::{self, Kernel};

use crate::reg::{D3, P3, cross, dot, sub};

// ------------------------------------------------------------------------------- the start

/// The grid a registration starts from (the affine's placement): node `(x, y, z)` at
/// `base + x ex + y ey + z ez`.
#[derive(Clone, Copy, Debug)]
pub struct Start {
    base: P3,
    edges: [P3; 3],
}

impl Start {
    /// The grid of the initial positions, from its corners.
    pub fn of(pos: &[P3], [nx, ny, nz]: [usize; 3]) -> Start {
        let base = pos[0];
        let edge = |far: usize, n: usize| {
            if n < 2 {
                [0.0; 3]
            } else {
                sub(pos[far], base).map(|v| v / (n - 1) as f64)
            }
        };
        Start {
            base,
            edges: [
                edge((nx - 1) * ny * nz, nx),
                edge((ny - 1) * nz, ny),
                edge(nz - 1, nz),
            ],
        }
    }

    /// The parallelepipeds' volume.
    fn volume(&self) -> f64 {
        let [x, y, z] = self.edges;
        dot(cross(y, z), x)
    }

    /// Row `(x, y)`'s first node.
    #[inline(always)]
    fn row(&self, x: usize, y: usize) -> P3 {
        let ([ex, ey, _], (x, y)) = (self.edges, (x as f64, y as f64));
        std::array::from_fn(|a| self.base[a] + x * ex[a] + y * ey[a])
    }

    /// Whether every position lies on the grid (to 1e-6).
    fn holds(&self, pos: &[P3], [_, ny, nz]: [usize; 3]) -> bool {
        pos.iter().enumerate().all(|(i, p)| {
            let b = self.row(i / (ny * nz), (i / nz) % ny);
            let z = (i % nz) as f64;
            (0..3).all(|a| (b[a] + z * self.edges[2][a] - p[a]).abs() < 1e-6)
        })
    }
}

/// What the barrier measures a node's two parallelepipeds against: the reciprocals of their volumes at
/// the start (0: no term) and the node's original area (§4.4.1), a row at a time. A grid's are the same
/// for every row, so one row is kept.
#[derive(Clone, Debug, Default)]
pub struct Originals {
    first: Vec<f32>,
    second: Vec<f32>,
    area: Vec<f32>,
    /// From one row to the next (0: one row for all).
    step: usize,
}

impl Originals {
    /// From the volumes `o1` and `o2` at the start (`NaN` where a node has none).
    pub fn new(start: &Start, pos: &[P3], dims: [usize; 3], o1: &[f64], o2: &[f64]) -> Originals {
        let nz = dims[2];
        let volume = start.volume();
        // (a grid of one node along an axis has no parallelepiped: nothing is read)
        if start.holds(pos, dims) && volume.is_finite() && volume != 0.0 {
            return Originals {
                first: vec![(1.0 / volume) as f32; nz],
                second: vec![(1.0 / volume) as f32; nz],
                area: vec![volume as f32; nz],
                step: 0,
            };
        }
        Originals::per_node(dims[2], o1, o2)
    }

    /// The same with a row of its own for every row of nodes.
    pub fn per_node(nz: usize, o1: &[f64], o2: &[f64]) -> Originals {
        let one = |o: &[f64]| -> Vec<f32> {
            let r = |&v: &f64| {
                if v.is_nan() || v == 0.0 {
                    0.0
                } else {
                    (1.0 / v) as f32
                }
            };
            o.iter().map(r).collect()
        };
        let area = |(&a, &b): (&f64, &f64)| match (a.is_nan(), b.is_nan()) {
            (false, false) => (0.5 * (a + b)) as f32,
            (false, true) => a as f32,
            (true, false) => b as f32,
            (true, true) => 0.0,
        };
        Originals {
            first: one(o1),
            second: one(o2),
            area: o1.iter().zip(o2).map(area).collect(),
            step: nz,
        }
    }

    /// Row `y` of slab `x`.
    #[inline(always)]
    pub fn row(&self, x: usize, y: usize, [ny, nz]: [usize; 2]) -> Row<'_> {
        let a = (x * ny + y) * self.step;
        Row {
            y,
            ny,
            nz,
            first: &self.first[a..a + nz],
            second: &self.second[a..a + nz],
            area: &self.area[a..a + nz],
        }
    }
}

/// A row's place in its slab and what its parallelepipeds are measured against ([`Originals`]).
#[derive(Clone, Copy)]
pub struct Row<'a> {
    pub y: usize,
    pub ny: usize,
    pub nz: usize,
    first: &'a [f32],
    second: &'a [f32],
    area: &'a [f32],
}

// ------------------------------------------------------------------------------- the displacements

/// A slab's displacements from the start by component, with one value before and one after each (so that a
/// row's neighbours at `z - 1` and `z + 1` can be read for every node of every row; those past the row
/// are never used).
#[derive(Default)]
pub struct Plane([Vec<f32>; 3]);

/// A slab and its neighbours (`None` past the grid, or where they are not read), and the grid's edges.
#[derive(Clone, Copy)]
pub struct Slabs<'a> {
    pub start: &'a Start,
    pub prev: Option<&'a Plane>,
    pub cur: &'a Plane,
    pub next: Option<&'a Plane>,
}

impl Plane {
    /// Slab `x`'s displacements at the positions `p`, or `p + dt g` with `line` `(g, dt)`.
    pub fn fill(
        &mut self,
        start: &Start,
        x: usize,
        nz: usize,
        p: &[P3],
        line: Option<(&[D3], f64)>,
    ) {
        for o in &mut self.0 {
            o.resize(p.len() + 2, 0.0);
        }
        let [ox, oy, oz] = self.0.each_mut().map(|o| &mut o[1..=p.len()]);
        wide::run(Fill {
            start,
            x,
            nz,
            p,
            line,
            out: [ox, oy, oz],
        });
    }

    /// Row `r` of rows of `n` nodes, each node's neighbour `by` (-1, 0 or 1) further along z.
    #[inline(always)]
    fn row(&self, r: usize, n: usize, by: isize) -> [&[f32]; 3] {
        let a = (r * n + 1).wrapping_add_signed(by);
        self.0.each_ref().map(|v| &v[a..a + n])
    }
}

struct Fill<'a> {
    start: &'a Start,
    x: usize,
    nz: usize,
    p: &'a [P3],
    line: Option<(&'a [D3], f64)>,
    out: [&'a mut [f32]; 3],
}

impl Kernel for Fill<'_> {
    type Out = ();

    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        let Fill {
            start,
            x,
            nz,
            p,
            line,
            out: [ox, oy, oz],
        } = self;
        let step = start.edges[2];
        for (y, p) in p.chunks(nz).enumerate() {
            let r = y * nz..y * nz + p.len();
            let b = start.row(x, y);
            let out = [&mut ox[r.clone()], &mut oy[r.clone()], &mut oz[r.clone()]];
            match line {
                None => fill_row(b, step, p, out),
                Some((g, dt)) => fill_line(b, step, p, &g[r], dt as f32, out),
            }
        }
    }
}

#[inline(always)]
fn fill_row(b: P3, s: P3, p: &[P3], [x, y, z]: [&mut [f32]; 3]) {
    let n = p.len();
    let (x, y, z) = (&mut x[..n], &mut y[..n], &mut z[..n]);
    for i in 0..n {
        let t = i as u32 as f64;
        x[i] = (p[i][0] - (b[0] + t * s[0])) as f32;
        y[i] = (p[i][1] - (b[1] + t * s[1])) as f32;
        z[i] = (p[i][2] - (b[2] + t * s[2])) as f32;
    }
}

#[inline(always)]
fn fill_line(b: P3, s: P3, p: &[P3], g: &[D3], dt: f32, [x, y, z]: [&mut [f32]; 3]) {
    let n = p.len();
    let (g, x, y, z) = (&g[..n], &mut x[..n], &mut y[..n], &mut z[..n]);
    for i in 0..n {
        let t = i as u32 as f64;
        x[i] = (p[i][0] + f64::from(dt * g[i][0]) - (b[0] + t * s[0])) as f32;
        y[i] = (p[i][1] + f64::from(dt * g[i][1]) - (b[1] + t * s[1])) as f32;
        z[i] = (p[i][2] + f64::from(dt * g[i][2]) - (b[2] + t * s[2])) as f32;
    }
}

/// The displacements a row's parallelepipeds of one kind are made of: the nodes' and their neighbours'
/// along x, y and z; and the grid's edges from the node to its neighbours (along x, for the second kind,
/// from the neighbour to the node).
#[derive(Clone, Copy)]
struct Corners<'a> {
    c: [&'a [f32]; 3],
    x: [&'a [f32]; 3],
    y: [&'a [f32]; 3],
    z: [&'a [f32]; 3],
    e: [[f32; 3]; 3],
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
            e: s.start.edges.map(|e| e.map(|v| v as f32)),
        })
    }

    /// The second parallelepipeds': the neighbours at `x - 1`, `y - 1` and `z - 1`. (The row's first
    /// node has none.)
    #[inline(always)]
    fn second(s: Slabs<'a>, r: Row) -> Option<Corners<'a>> {
        let prev = s.prev?;
        let [x, y, z] = s.start.edges.map(|e| e.map(|v| v as f32));
        (r.y > 0).then(|| Corners {
            c: s.cur.row(r.y, r.nz, 0),
            x: prev.row(r.y, r.nz, 0),
            y: s.cur.row(r.y - 1, r.nz, 0),
            z: s.cur.row(r.y, r.nz, -1),
            e: [x, y.map(|v| -v), z.map(|v| -v)],
        })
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

/// `exp(-v)` for `v` from 0 to 87, within about an ulp (FREE): `v = n ln 2 + r` with
/// `|r| <= ln 2 / 2`, Taylor's polynomial of `exp(-r)` to the 7th power, `2^-n` from its bits.
#[inline(always)]
fn exp_neg(v: f32) -> f32 {
    // 1.5 * 2^23: its sum with a number below 2^22 holds the nearest whole number in its low bits
    const ROUND: f32 = 12582912.0;
    // ln 2 in two parts, the first with 15 zero bits at its end (n times it is exact)
    const LN2_HIGH: f32 = 0.693_359_4;
    const LN2_LOW: f32 = -2.121_944_4e-4;
    const C: [f32; 8] = [
        1.0,
        -1.0,
        1.0 / 2.0,
        -1.0 / 6.0,
        1.0 / 24.0,
        -1.0 / 120.0,
        1.0 / 720.0,
        -1.0 / 5040.0,
    ];
    let t = v * std::f32::consts::LOG2_E + ROUND;
    let n = t - ROUND;
    let r = (v - n * LN2_HIGH) - n * LN2_LOW;
    let r2 = r * r;
    let low = (C[0] + r * C[1]) + r2 * (C[2] + r * C[3]);
    let high = (C[4] + r * C[5]) + r2 * (C[6] + r * C[7]);
    let scale = f32::from_bits(127u32.wrapping_sub(t.to_bits()) << 23);
    (low + (r2 * r2) * high) * scale
}

/// `log1p(t)` for `t` from 0 to 1, within about an ulp or two (FREE): `t` times a polynomial of the
/// 9th power that agrees with `log1p(t) / t` at ten Chebyshev points.
#[inline(always)]
fn log1p_unit(t: f32) -> f32 {
    const C: [f32; 10] = [
        1.0,
        -0.499_998_93,
        0.333_297_1,
        -0.249_516_16,
        0.196_632_74,
        -0.152_696_67,
        0.105_436_236,
        -0.056_373_61,
        0.019_542_526,
        -0.003_176_057,
    ];
    let (t2, t4) = (t * t, (t * t) * (t * t));
    let low = (C[0] + t * C[1]) + t2 * (C[2] + t * C[3]);
    let middle = (C[4] + t * C[5]) + t2 * (C[6] + t * C[7]);
    let top = C[8] + t * C[9];
    t * (low + t4 * (middle + t4 * top))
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

/// The edges at `N` nodes from `z`: the first parallelepiped's from the node to its neighbours; the
/// second's (`SECOND`) along x from the neighbour to the node.
#[inline(always)]
fn edges<const SECOND: bool, const N: usize>(c: &Corners, z: usize) -> [V3<N>; 3] {
    let load = |p: [&[f32]; 3]| p.map(|v| V::<N>::at(v, z));
    let n = load(c.c);
    let edge = |e: [f32; 3], q: V3<N>| std::array::from_fn(|a| V::all(e[a]) + (q[a] - n[a]));
    let q = load(c.x);
    let x = if SECOND {
        std::array::from_fn(|a| V::all(c.e[0][a]) + (n[a] - q[a]))
    } else {
        edge(c.e[0], q)
    };
    [x, edge(c.e[1], load(c.y)), edge(c.e[2], load(c.z))]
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

/// One thread's rows for the barrier.
#[derive(Default)]
pub struct BarrierRows {
    /// The nodes' first and second volumes, `NaN` where a node has none.
    volumes: [Vec<f32>; 2],
    /// Their terms.
    terms: Vec<f32>,
}

impl BarrierRows {
    /// Adds the row's barrier terms (§4.4's `E_J`) to `sum` and gives the row's negative nodes (§4.4.1).
    pub fn energy(&mut self, slabs: Slabs, row: Row, k: f64, sum: &mut f64) -> usize {
        let (negative, s) = self.run(slabs, row, Some(k as f32));
        *sum += f64::from(s);
        negative
    }

    /// The row's negative nodes alone.
    pub fn negative(&mut self, slabs: Slabs, row: Row) -> usize {
        self.run(slabs, row, None).0
    }

    fn run(&mut self, slabs: Slabs, row: Row, k: Option<f32>) -> (usize, f32) {
        for v in &mut self.volumes {
            v.resize(row.nz, 0.0);
        }
        self.terms.resize(row.nz, 0.0);
        let b = self;
        wide::run(Barrier { slabs, row, k, b })
    }
}

/// A row's volumes, its negative nodes and, with the sharpness `k`, its barrier.
struct Barrier<'a> {
    slabs: Slabs<'a>,
    row: Row<'a>,
    k: Option<f32>,
    b: &'a mut BarrierRows,
}

impl Kernel for Barrier<'_> {
    type Out = (usize, f32);

    #[inline(always)]
    fn run<const BYTES: usize>(self) -> (usize, f32) {
        let Barrier { slabs, row, k, b } = self;
        let nz = row.nz;
        let [a1, a2] = &mut b.volumes;
        let (a1, a2) = (&mut a1[..nz], &mut a2[..nz]);
        match Corners::first(slabs, row) {
            Some(c) => {
                by_width!(BYTES, nz, volumes[false](&c, a1));
                a1[nz - 1] = f32::NAN;
            }
            None => a1.fill(f32::NAN),
        }
        match Corners::second(slabs, row) {
            Some(c) => {
                by_width!(BYTES, nz, volumes[true](&c, a2));
                a2[0] = f32::NAN;
            }
            None => a2.fill(f32::NAN),
        }
        let mut sum = 0.0;
        if let Some(k) = k {
            // above 200 (FS-272): 0 for the first parallelepiped, 200 for the second
            for (a, o, high) in [(&*a1, row.first, 0.0), (&*a2, row.second, 200.0)] {
                let t = &mut b.terms[..nz];
                terms(a, o, k, high, t);
                sum += sum_lanes(t);
            }
        }
        (negative(a1, a2, row.area), sum)
    }
}

#[inline(always)]
fn volumes<const SECOND: bool, const N: usize>(c: &Corners, out: &mut [f32]) {
    let mut at = Some(0);
    while let Some(z) = at {
        let [vx, vy, vz] = edges::<SECOND, N>(c, z);
        dot3(cross3(vy, vz), vx).put(out, z);
        at = next_block::<N>(z, out.len());
    }
}

/// The barrier `log(1 + exp(x))`, `x = -k a / o`, of the volumes `a` with the reciprocals `o` of the
/// original ones: `max(x, 0) + log1p(exp(-|x|))`; `high` above 200, 0 where there is no term.
#[inline(always)]
fn terms(a: &[f32], o: &[f32], k: f32, high: f32, out: &mut [f32]) {
    let n = out.len();
    let (a, o) = (&a[..n], &o[..n]);
    for i in 0..n {
        let x = -k * (a[i] * o[i]);
        // (60 stands for all above: exp(-60) is far below the sum's last bit)
        let size = if x.abs() < 60.0 { x.abs() } else { 60.0 };
        let f = log1p_unit(exp_neg(size)) + if x > 0.0 { x } else { 0.0 };
        let f = if x > 200.0 { high } else { f };
        out[i] = if (o[i] == 0.0) | x.is_nan() { 0.0 } else { f };
    }
}

/// §4.4.1's negative nodes ([`crate::reg::is_negative`]): a volume at 0 or below, the original area
/// above 0. (A comparison with NaN is false: a node without volumes has none at 0 or below.)
#[inline(always)]
fn negative(a1: &[f32], a2: &[f32], area: &[f32]) -> usize {
    let n = a1.len();
    let (a2, area) = (&a2[..n], &area[..n]);
    let mut count = 0u32;
    for i in 0..n {
        count += u32::from((area[i] > 0.0) & ((a1[i] <= 0.0) | (a2[i] <= 0.0)));
    }
    count as usize
}

/// `v`'s sum in sixteen lanes (the same in every copy).
#[inline(always)]
fn sum_lanes(v: &[f32]) -> f32 {
    let (blocks, rest) = v.as_chunks::<16>();
    let mut s = [0.0f32; 16];
    for b in blocks {
        for l in 0..16 {
            s[l] += b[l];
        }
    }
    for (s, v) in s.iter_mut().zip(rest) {
        *s += v;
    }
    let mut n = 8;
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
        (o, [ny, nz], k): (&Originals, [usize; 2], f64),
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
        let k = k as f32;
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
        (o, [ny, nz], k): (&Originals, [usize; 2], f64),
    ) {
        let k = k as f32;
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

/// A parallelepiped's weight in the direction, `k o / (1 + exp(k a o))` for the volume `a` and the
/// reciprocal `o` of the original one; 0 where it has none.
#[inline(always)]
fn weight<const N: usize>(a: V<N>, o: V<N>, k: f32) -> V<N> {
    let y = V::all(k) * (a * o);
    let e = y.map(|v| if v.abs() < 60.0 { v.abs() } else { 60.0 });
    let e = e.map(exp_neg);
    let up = e.with(y, |e, y| if y >= 0.0 { e } else { 1.0 });
    let w = V::all(k) * o * (up / (V::all(1.0) + e));
    w.with(y, |w, y| if y.is_nan() { 0.0 } else { w })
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
    k: f32,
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
        let Some(c) = Corners::first(slabs, row) else {
            to_x.into_iter().for_each(|v| v.fill(0.0));
            for v in own.into_iter().flatten().flatten() {
                v.fill(0.0);
            }
            return;
        };
        match own {
            None => by_width!(BYTES, row.nz, first_to_x[](&c, row.first, k, &mut to_x)),
            Some([mut own, mut to_y, mut to_z]) => {
                let out = [&mut own, &mut to_x, &mut to_y, &mut to_z];
                by_width!(BYTES, row.nz, first[](&c, row.first, k, out));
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
    c: &Corners,
    o: &[f32],
    k: f32,
    [own, to_x, to_y, to_z]: [&mut [&mut [f32]; 3]; 4],
) {
    let mut at = Some(0);
    while let Some(z) = at {
        let [vx, vy, vz] = edges::<false, N>(c, z);
        let d = [cross3(vy, vz), cross3(vz, vx), cross3(vx, vy)];
        let w = weight(dot3(d[0], vx), V::at(o, z), k);
        // its own node's: minus the three areas' sum
        let minus = w.map(|v| -v);
        let sum = std::array::from_fn(|a| minus * (d[0][a] + d[1][a] + d[2][a]));
        put3(sum.map(|v| where_weighted(w, v)), own, z);
        put3(scaled(w, d[0]), to_x, z);
        put3(scaled(w, d[1]), to_y, z);
        put3(scaled(w, d[2]), to_z, z);
        at = next_block::<N>(z, o.len());
    }
}

#[inline(always)]
fn first_to_x<const N: usize>(c: &Corners, o: &[f32], k: f32, to_x: &mut [&mut [f32]; 3]) {
    let mut at = Some(0);
    while let Some(z) = at {
        let [vx, vy, vz] = edges::<false, N>(c, z);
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
    k: f32,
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
        let Some(c) = Corners::second(slabs, row) else {
            w.fill(0.0);
            back_x.into_iter().flatten().for_each(|v| v.fill(0.0));
            return;
        };
        by_width!(
            BYTES,
            row.nz,
            second_weights[](&c, row.second, k, w, &mut back_x)
        );
        w[0] = 0.0;
        back_x.into_iter().flatten().for_each(|v| v[0] = 0.0);
    }
}

#[inline(always)]
fn second_weights<const N: usize>(
    c: &Corners,
    o: &[f32],
    k: f32,
    w: &mut [f32],
    back: &mut Option<[&mut [f32]; 3]>,
) {
    let mut at = Some(0);
    while let Some(z) = at {
        let [vx, vy, vz] = edges::<true, N>(c, z);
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
        let Some(c) = Corners::second(slabs, row) else {
            for v in own.into_iter().chain(back_y).chain(back_z) {
                v.fill(0.0);
            }
            return;
        };
        let out = [&mut own, &mut back_y, &mut back_z];
        by_width!(BYTES, row.nz, second[](&c, w, out));
        for v in own.into_iter().chain(back_y).chain(back_z) {
            v[0] = 0.0;
        }
    }
}

#[inline(always)]
fn second<const N: usize>(
    c: &Corners,
    w: &[f32],
    [own, back_y, back_z]: [&mut [&mut [f32]; 3]; 3],
) {
    let mut at = Some(0);
    while let Some(z) = at {
        let [vx, vy, vz] = edges::<true, N>(c, z);
        let d = [cross3(vy, vz), cross3(vz, vx), cross3(vx, vy)];
        let v = V::<N>::at(w, z);
        // its own node's: the area across x less the two others
        let sum = std::array::from_fn(|a| v * (d[0][a] - d[1][a] - d[2][a]));
        put3(sum.map(|s| where_weighted(v, s)), own, z);
        put3(scaled(v, d[1]), back_y, z);
        put3(scaled(v, d[2]), back_z, z);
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
                let (at_first, ..) = grid(dims, 0.0, 1);
                let start = Start::of(&at_first, dims);
                let originals = if odd {
                    Originals::per_node(nz, &o1, &o2)
                } else {
                    Originals::new(&start, &at_first, dims, &o1, &o2)
                };
                assert_eq!(
                    originals.step,
                    if odd || dims.contains(&1) { nz } else { 0 }
                );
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
                    let bits = check(
                        &plain,
                        (&start, &originals),
                        if move_by > 1.0 { 2e-3 } else { 2e-4 },
                        w,
                    );
                    assert!(
                        first.get_or_insert_with(|| bits.clone()) == &bits,
                        "{w:?} {dims:?}"
                    );
                }
            }
        }
    }

    /// Checks every row's values and gives their bits.
    fn check(
        g: &plain::Grid,
        (start, originals): (&Start, &Originals),
        within: f64,
        w: wide::Width,
    ) -> Vec<u64> {
        let near = |a: f64, b: f64, size: f64| {
            a == b || (a.is_nan() && b.is_nan()) || (a - b).abs() <= within * size.abs() + 1e-20
        };
        let bits = |v: f64| if v.is_nan() { u64::MAX } else { v.to_bits() };
        let mut all_bits = Vec::new();
        let [nx, ny, nz] = g.dims;
        let plane = ny * nz;
        let planes: Vec<Plane> = (0..nx)
            .map(|x| {
                let mut q = Plane::default();
                q.fill(start, x, nz, &g.p[x * plane..(x + 1) * plane], None);
                q
            })
            .collect();
        let slabs = |x: usize| Slabs {
            start,
            prev: x.checked_sub(1).map(|x| &planes[x]),
            cur: &planes[x],
            next: planes.get(x + 1),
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
            // (the plain form leaves out the terms below 1e-13)
            assert!(
                near(sum, want.0, want.0 + 1e-7),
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
                    let got = b.row(i / nz, nz).map(|v| f64::from(v[i % nz]));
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

    /// The exponential and the logarithm of the barrier, over their whole ranges.
    #[test]
    fn exponential_and_logarithm_are_close() {
        for i in 0..=870_000 {
            let v = i as f32 * 1e-4;
            let (got, want) = (exp_neg(v), (-f64::from(v)).exp());
            assert!(
                (f64::from(got) / want - 1.0).abs() < 2.5e-7,
                "exp(-{v}) = {got:e}"
            );
        }
        for i in 1..=1_000_000 {
            let t = i as f32 * 1e-6;
            let (got, want) = (log1p_unit(t), f64::from(t).ln_1p());
            assert!(
                (f64::from(got) / want - 1.0).abs() < 4e-7,
                "log1p({t}) = {got:e}"
            );
        }
        assert_eq!(exp_neg(0.0), 1.0);
        assert_eq!(log1p_unit(1e-20), 1e-20);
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
            let (at_first, ..) = grid(dims, 0.0, 1);
            let start = Start::of(&at_first, dims);
            let o = Originals::new(&start, &at_first, dims, &o1, &o2);
            for (x, q) in planes.iter_mut().enumerate() {
                q.fill(
                    &start,
                    x + 4,
                    nz,
                    &p[(x + 4) * plane..(x + 5) * plane],
                    None,
                );
            }
            let [prev, cur, next] = &planes;
            let slabs = Slabs {
                start: &start,
                prev: Some(prev),
                cur,
                next: Some(next),
            };
            let row = |y: usize| o.row(5, y, [ny, nz]);
            let mut b = BarrierRows::default();
            let mut spare = Plane::default();
            let g: Vec<D3> = p[..plane].iter().map(|p| p.map(|v| v as f32)).collect();
            time("displacements", &mut || {
                spare.fill(&start, 0, nz, &p[..plane], None)
            });
            time("displacements along a line", &mut || {
                spare.fill(&start, 0, nz, &p[..plane], Some((&g, 0.1)))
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
            let how = (&o, [ny, nz], 20.0);
            d.start(5, None, slabs, how);
            time("the direction", &mut || {
                let after = Slabs {
                    prev: Some(cur),
                    cur: next,
                    next: None,
                    ..slabs
                };
                d.slab(5, slabs, Some(after), how);
            });
        }
    }
}
