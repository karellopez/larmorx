// SPDX-License-Identifier: Apache-2.0
//! The smoothness sums over each node's 26 neighbours (§4.4's energy, §4.7 step 3's direction and the
//! energy along a line), from box sums (FREE: relay 38).
//!
//! With `d` the displacements from the original positions and `S(v)` the sum of a field `v` over a
//! node's 26 neighbours and the node itself (the neighbours past the grid's faces are the faces' own
//! nodes, as in the clamped loops of the plain form):
//!
//! - `sum_q (d_q - d_i) = S(d) - 27 d_i`;
//! - `sum_q |d_q - d_i|^2 = S(|d|^2) - 2 d_i . S(d) + 27 |d_i|^2`;
//! - along `d + t g`: that sum for `d` and for `g`, and `S(d . g) - d_i . S(g) - g_i . S(d) + 27 d_i . g_i`.
//!
//! A box sum takes ten additions per field and node (nine rows, then three nodes along the row) where
//! the plain form reads 26 neighbours in each of three components. The values agree to about 13 digits. The direction's
//! sum is the plain one, for its last places count (relay 50);
//! a row runs in the copy compiled for the processor's vectors ([`larmorx_core::wide`]), and every sum
//! over nodes adds in the same eight lanes in every copy, so the bits do not depend on the processor.

use larmorx_core::wide::{self, Kernel};

use crate::reg::{D3, P3, dot, sub};

/// A slab's fields: the displacements' components; for the energy, their squared length; for a line,
/// the direction's components and the three products too.
#[derive(Default)]
pub struct Fields {
    v: [Vec<f64>; 9],
    /// The energy's displacements, in single precision (§4.4).
    s: [Vec<f32>; 3],
}

/// Where the fields are in [`Fields`].
const D: usize = 0;
const DD: usize = 3;
const G: usize = 4;
const DG: usize = 7;
const GG: usize = 8;

impl Fields {
    fn sized(&mut self, n: usize, fields: &[usize]) {
        for &f in fields {
            self.v[f].resize(n, 0.0);
        }
    }

    /// The displacements `p - orig` and their squared lengths; the largest of these.
    pub fn displacements(&mut self, p: &[P3], orig: &[P3]) -> f64 {
        self.sized(p.len(), &[D, D + 1, D + 2, DD]);
        let [x, y, z, dd, ..] = &mut self.v;
        wide::run(Displacements {
            p,
            orig,
            out: [x, y, z, dd],
        })
    }

    /// The displacements as the energy has them, each rounded to single precision (§4.4).
    pub fn single(&mut self, p: &[P3], orig: &[P3]) {
        for v in &mut self.s {
            v.resize(p.len(), 0.0);
        }
        let out = self.s.each_mut().map(|v| &mut v[..]);
        wide::run(Single { p, orig, out });
    }

    /// The fields along the line of direction `g`; the largest squared displacement.
    pub fn line(&mut self, p: &[P3], orig: &[P3], g: &[D3]) -> f64 {
        let farthest = self.displacements(p, orig);
        self.sized(p.len(), &[G, G + 1, G + 2, DG, GG]);
        let [dx, dy, dz, _, gx, gy, gz, dg, gg] = &mut self.v;
        wide::run(Products {
            d: [dx, dy, dz],
            g,
            out: [gx, gy, gz, dg, gg],
        });
        farthest
    }
}

struct Displacements<'a> {
    p: &'a [P3],
    orig: &'a [P3],
    out: [&'a mut [f64]; 4],
}

impl Kernel for Displacements<'_> {
    type Out = f64;

    #[inline(always)]
    fn run<const BYTES: usize>(self) -> f64 {
        let [x, y, z, dd] = self.out;
        displacements(self.p, self.orig, x, y, z, dd)
    }
}

struct Single<'a> {
    p: &'a [P3],
    orig: &'a [P3],
    out: [&'a mut [f32]; 3],
}

impl Kernel for Single<'_> {
    type Out = ();

    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        let [x, y, z] = self.out;
        let n = self.p.len();
        let orig = &self.orig[..n];
        let (x, y, z) = (&mut x[..n], &mut y[..n], &mut z[..n]);
        for (i, p) in self.p.iter().enumerate() {
            let d = sub(*p, orig[i]).map(|v| v as f32);
            (x[i], y[i], z[i]) = (d[0], d[1], d[2]);
        }
    }
}

#[inline(always)]
fn displacements(
    p: &[P3],
    orig: &[P3],
    x: &mut [f64],
    y: &mut [f64],
    z: &mut [f64],
    dd: &mut [f64],
) -> f64 {
    let n = p.len();
    let orig = &orig[..n];
    let (x, y, z, dd) = (&mut x[..n], &mut y[..n], &mut z[..n], &mut dd[..n]);
    for i in 0..n {
        let d = sub(p[i], orig[i]);
        (x[i], y[i], z[i]) = (d[0], d[1], d[2]);
        dd[i] = dot(d, d);
    }
    dd.iter()
        .fold(0.0, |most, &d| if d > most { d } else { most })
}

struct Products<'a> {
    d: [&'a [f64]; 3],
    g: &'a [D3],
    out: [&'a mut [f64]; 5],
}

impl Kernel for Products<'_> {
    type Out = ();

    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        let [x, y, z, dg, gg] = self.out;
        products(self.d, self.g, x, y, z, dg, gg);
    }
}

#[inline(always)]
fn products(
    [dx, dy, dz]: [&[f64]; 3],
    g: &[D3],
    x: &mut [f64],
    y: &mut [f64],
    z: &mut [f64],
    dg: &mut [f64],
    gg: &mut [f64],
) {
    let n = g.len();
    let (dx, dy, dz) = (&dx[..n], &dy[..n], &dz[..n]);
    let (x, y, z) = (&mut x[..n], &mut y[..n], &mut z[..n]);
    let (dg, gg) = (&mut dg[..n], &mut gg[..n]);
    for i in 0..n {
        let h = g[i].map(f64::from);
        (x[i], y[i], z[i]) = (h[0], h[1], h[2]);
        dg[i] = dot([dx[i], dy[i], dz[i]], h);
        gg[i] = dot(h, h);
    }
}

/// Where a row's 27 rows of neighbours come from: the fields of slabs `x - 1`, `x` and `x + 1` (past
/// the grid's faces, slab `x` itself), rows `y - 1`, `y` and `y + 1` alike.
#[derive(Clone, Copy)]
pub struct Around<'a> {
    slabs: [&'a Fields; 3],
    rows: [usize; 3],
    nz: usize,
    /// Whether there is a slab, and a row, before and after.
    beside: [[bool; 2]; 2],
}

impl<'a> Around<'a> {
    pub fn new(slabs: [Option<&'a Fields>; 3], y: usize, ny: usize, nz: usize) -> Around<'a> {
        let [before, at, after] = slabs;
        let at = at.expect("the row's own slab");
        Around {
            slabs: [before.unwrap_or(at), at, after.unwrap_or(at)],
            rows: [y.saturating_sub(1), y, (y + 1).min(ny - 1)],
            nz,
            beside: [[before.is_some(), after.is_some()], [y > 0, y + 1 < ny]],
        }
    }

    /// The row's own values of field `f`.
    #[inline(always)]
    fn own(self, f: usize) -> &'a [f64] {
        &self.slabs[1].v[f][self.rows[1] * self.nz..(self.rows[1] + 1) * self.nz]
    }

    /// `sum_q (v_q - v_i)` of field `f` for the row's nodes, into `out`: neighbour by neighbour in the grid's order,
    /// as FreeSurfer adds them. (A box sum is another double's last places off, which turns a direction's last place
    /// in single precision at some nodes of every step.)
    #[inline(always)]
    fn differences<const BYTES: usize>(self, f: usize, out: &mut [f64]) {
        let n = self.nz;
        let rows: [&[f64]; 9] = std::array::from_fn(|k| {
            let a = self.rows[k % 3] * n;
            &self.slabs[k / 3].v[f][a..a + n]
        });
        let one = |z: usize| {
            let mut s = 0.0;
            for (k, row) in rows.iter().enumerate() {
                for (c, q) in [z.saturating_sub(1), z, (z + 1).min(n - 1)]
                    .into_iter()
                    .enumerate()
                {
                    if (k, c) != (4, 1) {
                        s += row[q] - rows[4][z];
                    }
                }
            }
            s
        };
        out[0] = one(0);
        // (four vectors of sums at a time: an addition waits for the one before it)
        let mut z = 1;
        z = match BYTES {
            64 => differences_of::<32>(&rows, z, out),
            32 => differences_of::<16>(&rows, z, out),
            _ => z,
        };
        z = differences_of::<8>(&rows, z, out);
        for z in z..n {
            out[z] = one(z);
        }
    }

    /// The row's share of the grid's `sum_i sum_q |d_q - d_i|^2`: the differences of the displacements in single precision, as
    /// FreeSurfer has them, their squares and sums in double. (An RMS that decides a step's size is read in single
    /// precision; a sum without these roundings is 1e-11 to 1e-9 of itself off, enough to turn it once in a while.)
    ///
    /// FREE: two nodes that are each other's neighbours give the same square twice, so half of the directions are
    /// looked at and counted twice; the other half where the neighbour lies outside the grid, whose place a node of the
    /// face takes. So the shares of all rows add up to the sum, one alone is not its own row's.
    #[inline(always)]
    fn squares(self) -> f64 {
        let n = self.nz;
        let row = |k: [i64; 2]| -> [&'a [f32]; 3] {
            let [s, r] = k.map(|v| (v + 1) as usize);
            let a = self.rows[r] * n;
            let v = &self.slabs[s].s;
            [&v[0][a..a + n], &v[1][a..a + n], &v[2][a..a + n]]
        };
        let own = row([0, 0]);
        let at = |v: [&[f32]; 3], z: usize| v.map(|v| v[z]);
        let square = |q: [&[f32]; 3], z: usize, by: i64| {
            let (o, q) = (
                at(own, z),
                at(q, (z as i64 + by).clamp(0, n as i64 - 1) as usize),
            );
            let d: P3 = std::array::from_fn(|a| f64::from(q[a] - o[a]));
            dot(d, d)
        };
        let (mut twice, mut once) = (0.0, 0.0);
        for (dx, dy) in [(0, 0), (0, 1), (1, -1), (1, 0), (1, 1)] {
            for dz in -1i64..=1 {
                if (dx, dy) == (0, 0) && dz < 1 {
                    continue;
                }
                for (step, forth) in [([dx, dy, dz], true), ([-dx, -dy, -dz], false)] {
                    let q = row([step[0], step[1]]);
                    let by = step[2];
                    if !self.inside([step[0], step[1]]) {
                        once += squares_of(own, q, 1..n.max(1) - 1, by);
                        once += square(q, 0, by);
                        if n > 1 {
                            once += square(q, n - 1, by);
                        }
                        continue;
                    }
                    // the nodes whose neighbour lies on the grid, and the one at the row's end that has none
                    if forth {
                        let (from, to) = ((-by).max(0) as usize, n - (by.max(0) as usize).min(n));
                        twice += squares_of(own, q, from..to.max(from), by);
                    }
                    match by {
                        1 => once += square(q, n - 1, by),
                        -1 => once += square(q, 0, by),
                        _ => {}
                    }
                }
            }
        }
        2.0 * twice + once
    }

    /// Whether the row `by` slabs and rows away lies on the grid.
    #[inline(always)]
    fn inside(self, by: [i64; 2]) -> bool {
        let of = |by: i64, ends: [bool; 2]| match by {
            -1 => ends[0],
            1 => ends[1],
            _ => true,
        };
        of(by[0], self.beside[0]) && of(by[1], self.beside[1])
    }

    /// The box sums of field `f` for the row's nodes, into `out`.
    #[inline(always)]
    fn sums(self, f: usize, out: &mut [f64], tmp: &mut [f64]) {
        let row = |s: usize, y: usize| {
            let a = self.rows[y] * self.nz;
            &self.slabs[s].v[f][a..a + self.nz]
        };
        box_sums(
            [row(0, 0), row(0, 1), row(0, 2)],
            [row(1, 0), row(1, 1), row(1, 2)],
            [row(2, 0), row(2, 1), row(2, 2)],
            out,
            tmp,
        );
    }
}

#[inline(always)]
fn box_sums(
    [a, b, c]: [&[f64]; 3],
    [d, e, f]: [&[f64]; 3],
    [g, h, i]: [&[f64]; 3],
    out: &mut [f64],
    tmp: &mut [f64],
) {
    let n = out.len();
    let (a, b, c, d) = (&a[..n], &b[..n], &c[..n], &d[..n]);
    let (e, f, g, h, i) = (&e[..n], &f[..n], &g[..n], &h[..n], &i[..n]);
    {
        let t = &mut tmp[1..=n];
        for z in 0..n {
            t[z] = (a[z] + b[z] + c[z]) + (d[z] + e[z] + f[z]) + (g[z] + h[z] + i[z]);
        }
    }
    (tmp[0], tmp[n + 1]) = (tmp[1], tmp[n]);
    let (t0, t1, t2) = (&tmp[..n], &tmp[1..=n], &tmp[2..n + 2]);
    for z in 0..n {
        out[z] = t0[z] + t1[z] + t2[z];
    }
}

/// `v`'s sum in eight lanes (the same in every copy).
#[inline(always)]
pub fn sum_lanes(v: &[f64]) -> f64 {
    let (blocks, rest) = v.as_chunks::<8>();
    let mut s = [0.0f64; 8];
    for b in blocks {
        for l in 0..8 {
            s[l] += b[l];
        }
    }
    for (s, v) in s.iter_mut().zip(rest) {
        *s += v;
    }
    ((s[0] + s[1]) + (s[2] + s[3])) + ((s[4] + s[5]) + (s[6] + s[7]))
}

/// One thread's rows.
#[derive(Default)]
pub struct Sums {
    s: [Vec<f64>; 9],
    tmp: Vec<f64>,
}

impl Sums {
    fn sized(&mut self, n: usize) {
        for v in &mut self.s {
            v.resize(n, 0.0);
        }
        self.tmp.resize(n + 2, 0.0);
    }

    /// `sum_q (d_q - d_i)` of a row's nodes, by component.
    pub fn differences(&mut self, at: Around) -> [&[f64]; 3] {
        self.sized(at.nz);
        wide::run(Differences { at, b: self });
        [&self.s[0], &self.s[1], &self.s[2]]
    }

    /// The row's share of the grid's `sum_i sum_q |d_q - d_i|^2` ([`Around::squares`]).
    pub fn squares(&self, at: Around) -> f64 {
        wide::run(Squares { at })
    }

    /// The row's sums of `sum_q |e|^2`, `sum_q e . h` and `sum_q |h|^2` with `e = d_q - d_i` and
    /// `h = g_q - g_i`.
    pub fn line(&mut self, at: Around) -> [f64; 3] {
        self.sized(at.nz);
        wide::run(Line { at, b: self })
    }
}

/// The nodes from `z` on whose neighbours both lie in the row, `L` at a time (the last ones once more where they do not
/// fill a block), into `out`; the first left: the row's last, or `z` in a row too short.
#[inline(always)]
fn differences_of<const L: usize>(rows: &[&[f64]; 9], mut z: usize, out: &mut [f64]) -> usize {
    let n = out.len();
    if n < L + 2 {
        return z;
    }
    while z + 1 < n {
        z = z.min(n - 1 - L);
        let own: &[f64; L] = rows[4][z..].first_chunk().expect("a block");
        let mut s = [0.0f64; L];
        for (k, row) in rows.iter().enumerate() {
            for c in 0..3 {
                if (k, c) == (4, 1) {
                    continue;
                }
                let q: &[f64; L] = row[z + c - 1..].first_chunk().expect("a block");
                for l in 0..L {
                    s[l] += q[l] - own[l];
                }
            }
        }
        out[z..z + L].copy_from_slice(&s);
        z += L;
    }
    z
}

/// `sum |q_(z + by) - o_z|^2` over the nodes `at`, all of whose neighbours lie in the row.
#[inline(always)]
fn squares_of(o: [&[f32]; 3], q: [&[f32]; 3], at: std::ops::Range<usize>, by: i64) -> f64 {
    const L: usize = 16;
    if at.is_empty() {
        return 0.0;
    }
    let from = (at.start as i64 + by) as usize;
    let n = at.len();
    let [o0, o1, o2] = o.map(|v| &v[at.start..at.start + n]);
    let [q0, q1, q2] = q.map(|v| &v[from..from + n]);
    let mut sum = [0.0f64; L];
    let blocks = n / L;
    for b in 0..blocks {
        let of = |v: &[f32]| -> [f32; L] { *v[b * L..].first_chunk().expect("a block") };
        let (a0, a1, a2) = (of(o0), of(o1), of(o2));
        let (b0, b1, b2) = (of(q0), of(q1), of(q2));
        for l in 0..L {
            let x = f64::from(b0[l] - a0[l]);
            let y = f64::from(b1[l] - a1[l]);
            let z = f64::from(b2[l] - a2[l]);
            sum[l] += x * x + y * y + z * z;
        }
    }
    let mut rest = 0.0;
    for i in blocks * L..n {
        let d = [q0[i] - o0[i], q1[i] - o1[i], q2[i] - o2[i]].map(f64::from);
        rest += dot(d, d);
    }
    rest + sum_lanes(&sum)
}

struct Differences<'a> {
    at: Around<'a>,
    b: &'a mut Sums,
}

impl Kernel for Differences<'_> {
    type Out = ();

    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        let Differences { at, b } = self;
        for (a, out) in b.s[..3].iter_mut().enumerate() {
            at.differences::<BYTES>(D + a, out);
        }
    }
}

struct Squares<'a> {
    at: Around<'a>,
}

impl Kernel for Squares<'_> {
    type Out = f64;

    #[inline(always)]
    fn run<const BYTES: usize>(self) -> f64 {
        self.at.squares()
    }
}

/// `sum_q (u_q - u_i) . (v_q - v_i)` of a row's nodes, summed: from the nodes' own `u`, `v` and
/// `u . v` and the box sums of the three.
#[inline(always)]
fn products_sum(
    u: [&[f64]; 3],
    su: [&[f64]; 3],
    v: [&[f64]; 3],
    sv: [&[f64]; 3],
    uv: &[f64],
    suv: &[f64],
    out: &mut [f64],
) -> f64 {
    let n = out.len();
    let ([u0, u1, u2], [v0, v1, v2]) = (u, v);
    let ([a0, a1, a2], [b0, b1, b2]) = (su, sv);
    let (u0, u1, u2) = (&u0[..n], &u1[..n], &u2[..n]);
    let (v0, v1, v2) = (&v0[..n], &v1[..n], &v2[..n]);
    let (a0, a1, a2) = (&a0[..n], &a1[..n], &a2[..n]);
    let (b0, b1, b2) = (&b0[..n], &b1[..n], &b2[..n]);
    let (uv, suv) = (&uv[..n], &suv[..n]);
    for z in 0..n {
        let cross = dot([u0[z], u1[z], u2[z]], [b0[z], b1[z], b2[z]])
            + dot([v0[z], v1[z], v2[z]], [a0[z], a1[z], a2[z]]);
        out[z] = (suv[z] - cross) + 27.0 * uv[z];
    }
    sum_lanes(out)
}

struct Line<'a> {
    at: Around<'a>,
    b: &'a mut Sums,
}

impl Kernel for Line<'_> {
    type Out = [f64; 3];

    #[inline(always)]
    fn run<const BYTES: usize>(self) -> [f64; 3] {
        let Line { at, b } = self;
        for f in 0..9 {
            at.sums(f, &mut b.s[f], &mut b.tmp);
        }
        let n = at.nz;
        let [x, y, z, dd, gx, gy, gz, dg, gg] = &b.s;
        let own = |f| at.own(f);
        let (d, g) = (
            [own(D), own(D + 1), own(D + 2)],
            [own(G), own(G + 1), own(G + 2)],
        );
        let (sd, sg): ([&[f64]; 3], [&[f64]; 3]) = ([x, y, z], [gx, gy, gz]);
        let out = &mut b.tmp[..n];
        [
            products_sum(d, sd, d, sd, own(DD), dd, out),
            products_sum(d, sd, g, sg, own(DG), dg, out),
            products_sum(g, sg, g, sg, own(GG), gg, out),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The energy's sum at a node, one neighbour at a time: single-precision displacements and differences.
    fn plain_squares(d: &[P3], [nx, ny, nz]: [usize; 3], [x, y, z]: [usize; 3]) -> f64 {
        let at = |x: usize, y: usize, z: usize| (x * ny + y) * nz + z;
        let near = |v: usize, by: i64, n: usize| (v as i64 + by).clamp(0, n as i64 - 1) as usize;
        let i = at(x, y, z);
        let mut s = 0.0;
        for k in (0..27i64).filter(|k| *k != 13) {
            let q = at(
                near(x, k / 9 - 1, nx),
                near(y, k / 3 % 3 - 1, ny),
                near(z, k % 3 - 1, nz),
            );
            let e: P3 = std::array::from_fn(|a| f64::from(d[q][a] as f32 - d[i][a] as f32));
            s += dot(e, e);
        }
        s
    }

    /// §4.4's and §4.7's sums over the 26 neighbours, one at a time: `sum (d_q - d_i)`, then the three
    /// products' sums.
    fn plain(
        d: &[P3],
        g: &[P3],
        [nx, ny, nz]: [usize; 3],
        [x, y, z]: [usize; 3],
    ) -> (P3, [f64; 3]) {
        let at = |x: usize, y: usize, z: usize| (x * ny + y) * nz + z;
        let near = |v: usize, by: i64, n: usize| (v as i64 + by).clamp(0, n as i64 - 1) as usize;
        let i = at(x, y, z);
        let (mut s, mut t) = ([0.0; 3], [0.0; 3]);
        for k in 0..27i64 {
            let q = at(
                near(x, k / 9 - 1, nx),
                near(y, k / 3 % 3 - 1, ny),
                near(z, k % 3 - 1, nz),
            );
            if k == 13 {
                continue;
            }
            let (e, h) = (sub(d[q], d[i]), sub(g[q], g[i]));
            for a in 0..3 {
                s[a] += e[a];
            }
            for (t, v) in t.iter_mut().zip([dot(e, e), dot(e, h), dot(h, h)]) {
                *t += v;
            }
        }
        (s, t)
    }

    /// The box sums give the plain sums to 12 digits of their terms, with the same bits in every copy,
    /// on grids of one node to more than the lanes along every axis.
    #[test]
    fn box_sums_give_the_plain_sums() {
        let mut s = 0x9e37_79b9_7f4a_7c15u64;
        let mut value = |size: f64| {
            s ^= s << 13;
            s ^= s >> 7;
            s ^= s << 17;
            ((s >> 12) as f64 / (1u64 << 51) as f64 - 1.0) * size
        };
        for dims in [
            [1, 1, 1],
            [2, 1, 3],
            [1, 4, 8],
            [3, 3, 7],
            [4, 2, 17],
            [3, 5, 33],
        ] {
            let [nx, ny, nz] = dims;
            let n = nx * ny * nz;
            let mut points = |size: f64| {
                (0..n)
                    .map(|_| [value(size), value(size), value(size)])
                    .collect::<Vec<P3>>()
            };
            let (orig, move_by, g) = (points(200.0), points(3.0), points(0.3));
            let line: Vec<D3> = g.iter().map(|g| g.map(|v| v as f32)).collect();
            let g: Vec<P3> = line.iter().map(|g| g.map(f64::from)).collect();
            let p: Vec<P3> = (0..n)
                .map(|i| std::array::from_fn(|a| orig[i][a] + move_by[i][a]))
                .collect();
            let d: Vec<P3> = (0..n).map(|i| sub(p[i], orig[i])).collect();
            let mut first: Option<Vec<u64>> = None;
            for w in wide::widths() {
                wide::limit(w);
                let fields: Vec<Fields> = (0..nx)
                    .map(|x| {
                        let r = x * ny * nz..(x + 1) * ny * nz;
                        let mut f = Fields::default();
                        f.line(&p[r.clone()], &orig[r.clone()], &line[r.clone()]);
                        f.single(&p[r.clone()], &orig[r]);
                        f
                    })
                    .collect();
                let (mut b, mut bits) = (Sums::default(), Vec::new());
                let mut whole = [0.0; 2];
                for x in 0..nx {
                    let slabs = [
                        x.checked_sub(1).map(|x| &fields[x]),
                        Some(&fields[x]),
                        fields.get(x + 1),
                    ];
                    for y in 0..ny {
                        let at = Around::new(slabs, y, ny, nz);
                        let mut want = [0.0; 3];
                        let got = b.differences(at);
                        for z in 0..nz {
                            let (s, t) = plain(&d, &g, dims, [x, y, z]);
                            for a in 0..3 {
                                assert_eq!(got[a][z].to_bits(), s[a].to_bits(), "{w:?} {dims:?}");
                                want[a] += t[a];
                                bits.push(got[a][z].to_bits());
                            }
                        }
                        let (square, line) = (b.squares(at), b.line(at));
                        let size = 27.0 * 27.0 * nz as f64;
                        let single: f64 = (0..nz).map(|z| plain_squares(&d, dims, [x, y, z])).sum();
                        whole = [whole[0] + square, whole[1] + single];
                        bits.push(square.to_bits());
                        for (got, want) in line.into_iter().zip(want) {
                            assert!(
                                (got - want).abs() < 1e-12 * size,
                                "{w:?} {dims:?}: {got} {want}"
                            );
                            bits.push(got.to_bits());
                        }
                    }
                }
                assert!(
                    (whole[0] - whole[1]).abs() <= 1e-13 * whole[1],
                    "{w:?} {dims:?}: {whole:?}"
                );
                assert!(
                    first.get_or_insert_with(|| bits.clone()) == &bits,
                    "{w:?} {dims:?}"
                );
            }
        }
    }

    /// The sums' speed (run by hand: `cargo test --release -p larmorx-fs-atlas sums_speed -- --ignored --nocapture`):
    /// nanoseconds a node, one thread, in each copy.
    #[test]
    #[ignore = "a timing"]
    fn sums_speed() {
        let (nx, ny, nz) = (24usize, 128usize, 128usize);
        let n = nx * ny * nz;
        let mut s = 0x9e37_79b9_7f4a_7c15u64;
        let mut value = |size: f64| {
            s ^= s << 13;
            s ^= s >> 7;
            s ^= s << 17;
            ((s >> 12) as f64 / (1u64 << 51) as f64 - 1.0) * size
        };
        let orig: Vec<P3> = (0..n)
            .map(|_| [value(99.0), value(99.0), value(99.0)])
            .collect();
        let p: Vec<P3> = orig.iter().map(|o| o.map(|v| v + value(3.0))).collect();
        for w in wide::widths() {
            wide::limit(w);
            let fields: Vec<Fields> = (0..nx)
                .map(|x| {
                    let r = x * ny * nz..(x + 1) * ny * nz;
                    let mut f = Fields::default();
                    f.displacements(&p[r.clone()], &orig[r.clone()]);
                    f.single(&p[r.clone()], &orig[r]);
                    f
                })
                .collect();
            let mut b = Sums::default();
            let mut time = |what: &str, f: &mut dyn FnMut(Around, &mut Sums)| {
                let since = std::time::Instant::now();
                for _ in 0..5 {
                    for x in 0..nx {
                        let slabs = [
                            x.checked_sub(1).map(|x| &fields[x]),
                            Some(&fields[x]),
                            fields.get(x + 1),
                        ];
                        for y in 0..ny {
                            f(Around::new(slabs, y, ny, nz), &mut b);
                        }
                    }
                }
                let ns = since.elapsed().as_secs_f64() * 1e9 / (5 * n) as f64;
                eprintln!("{w:?} {what}: {ns:.1} ns a node");
            };
            time("the direction's differences", &mut |at, b| {
                std::hint::black_box(b.differences(at));
            });
            time("the energy's squares", &mut |at, b| {
                std::hint::black_box(b.squares(at));
            });
        }
    }
}
