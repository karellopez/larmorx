// SPDX-License-Identifier: Apache-2.0
//! The smoothness sums over each node's 26 neighbours (§4.4's energy, §4.7 step 3's direction and the
//! energy along a line), a row of nodes at a time in the copy compiled for the processor's vectors
//! ([`larmorx_core::wide`]).
//!
//! Each node's sum is the same sequence of operations in the same order as one node at a time: its
//! neighbours in the order of the clamped loops (x, then y, then z from -1 to 1), each term added to
//! that node's own running sum. What changes is only the layout and the grouping (FREE): the fields by
//! component, slab by slab, and a neighbour's terms for the whole row before the next neighbour's. So
//! the sums are the same bits, in every copy.

use larmorx_core::wide::{self, Kernel};

use crate::reg::{P3, dot, sub};

/// A slab's fields by component: the displacements from the original positions and, for a line, its
/// direction.
#[derive(Default)]
pub struct Fields {
    v: [Vec<f64>; 6],
}

impl Fields {
    /// The displacements `p - orig`.
    pub fn displacements(&mut self, p: &[P3], orig: &[P3]) {
        for v in &mut self.v[..3] {
            v.resize(p.len(), 0.0);
        }
        let [x, y, z, ..] = &mut self.v;
        wide::run(Displacements {
            p,
            orig,
            out: [x, y, z],
        });
    }

    /// The displacements, and the line's direction `g`.
    pub fn line(&mut self, p: &[P3], orig: &[P3], g: &[P3]) {
        self.displacements(p, orig);
        for (a, v) in self.v[3..].iter_mut().enumerate() {
            v.clear();
            v.extend(g.iter().map(|g| g[a]));
        }
    }
}

struct Displacements<'a> {
    p: &'a [P3],
    orig: &'a [P3],
    out: [&'a mut [f64]; 3],
}

impl Kernel for Displacements<'_> {
    type Out = ();

    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        let [x, y, z] = self.out;
        displacements(self.p, self.orig, x, y, z);
    }
}

#[inline(always)]
fn displacements(p: &[P3], orig: &[P3], x: &mut [f64], y: &mut [f64], z: &mut [f64]) {
    let n = p.len();
    let (orig, x, y, z) = (&orig[..n], &mut x[..n], &mut y[..n], &mut z[..n]);
    for i in 0..n {
        let d = sub(p[i], orig[i]);
        (x[i], y[i], z[i]) = (d[0], d[1], d[2]);
    }
}

/// Where a row's neighbours come from: the fields of slabs `x - 1`, `x` and `x + 1` (past the grid's
/// faces, slab `x` itself), rows `y - 1`, `y` and `y + 1` alike.
#[derive(Clone, Copy)]
pub struct Around<'a> {
    slabs: [&'a Fields; 3],
    rows: [usize; 3],
    nz: usize,
}

impl<'a> Around<'a> {
    pub fn new(slabs: [Option<&'a Fields>; 3], y: usize, ny: usize, nz: usize) -> Around<'a> {
        let [before, at, after] = slabs;
        let at = at.expect("the row's own slab");
        Around {
            slabs: [before.unwrap_or(at), at, after.unwrap_or(at)],
            rows: [y.saturating_sub(1), y, (y + 1).min(ny - 1)],
            nz,
        }
    }

    /// Three fields from `first` of the row `(dx, dy)` away (0, 1, 2: before, own, after).
    #[inline(always)]
    fn row(self, first: usize, dx: usize, dy: usize) -> [&'a [f64]; 3] {
        let a = self.rows[dy] * self.nz;
        let v = &self.slabs[dx].v;
        [
            &v[first][a..a + self.nz],
            &v[first + 1][a..a + self.nz],
            &v[first + 2][a..a + self.nz],
        ]
    }
}

/// One thread's rows of sums.
#[derive(Default)]
pub struct Sums {
    s: [Vec<f64>; 3],
}

impl Sums {
    fn zeroed(&mut self, n: usize) {
        for v in &mut self.s {
            v.clear();
            v.resize(n, 0.0);
        }
    }

    /// `sum_q (d_q - d_i)` of a row's nodes, by component.
    pub fn differences(&mut self, at: Around) -> [&[f64]; 3] {
        self.zeroed(at.nz);
        wide::run(Row::<Differences>::new(at, self));
        [&self.s[0], &self.s[1], &self.s[2]]
    }

    /// Adds each node's `sum_q |d_q - d_i|^2 / 26` to `sum`, in node order.
    pub fn squares(&mut self, at: Around, sum: &mut f64) {
        self.zeroed(at.nz);
        wide::run(Row::<Squares>::new(at, self));
        for v in &self.s[0] {
            *sum += v / 26.0;
        }
    }

    /// Adds each node's `sum_q |e|^2`, `sum_q e . h` and `sum_q |h|^2` over 26, with `e = d_q - d_i` and
    /// `h = g_q - g_i`, to `sums`, in node order.
    pub fn line(&mut self, at: Around, sums: &mut [f64; 3]) {
        self.zeroed(at.nz);
        wide::run(Row::<Products>::new(at, self));
        for (sum, s) in sums.iter_mut().zip(&self.s) {
            for v in s {
                *sum += v / 26.0;
            }
        }
    }
}

/// What a neighbour adds to a node's sums.
trait Term {
    /// Whether the term reads the line's direction.
    const LINE: bool;
    /// The three sums' terms from `e = d_q - d_i` and `h = g_q - g_i`.
    fn of(e: P3, h: P3) -> P3;
}

struct Differences;
struct Squares;
struct Products;

impl Term for Differences {
    const LINE: bool = false;
    #[inline(always)]
    fn of(e: P3, _: P3) -> P3 {
        e
    }
}

impl Term for Squares {
    const LINE: bool = false;
    #[inline(always)]
    fn of(e: P3, _: P3) -> P3 {
        [dot(e, e), 0.0, 0.0]
    }
}

impl Term for Products {
    const LINE: bool = true;
    #[inline(always)]
    fn of(e: P3, h: P3) -> P3 {
        [dot(e, e), dot(e, h), dot(h, h)]
    }
}

struct Row<'a, T> {
    at: Around<'a>,
    b: &'a mut Sums,
    term: std::marker::PhantomData<T>,
}

impl<'a, T> Row<'a, T> {
    fn new(at: Around<'a>, b: &'a mut Sums) -> Row<'a, T> {
        Row {
            at,
            b,
            term: std::marker::PhantomData,
        }
    }
}

impl<T: Term> Kernel for Row<'_, T> {
    type Out = ();

    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        let Row { at, b, .. } = self;
        let n = at.nz;
        let [s0, s1, s2] = &mut b.s;
        for k in 0..27 {
            let (dx, dy, dz) = (k / 9, k / 3 % 3, k % 3);
            if k == 13 {
                continue;
            }
            let g = |dx, dy| {
                if T::LINE {
                    at.row(3, dx, dy)
                } else {
                    at.row(0, dx, dy)
                }
            };
            let (d, di) = (at.row(0, dx, dy), at.row(0, 1, 1));
            let (g, gi) = (g(dx, dy), g(1, 1));
            // the nodes whose neighbour at `dz` is in the row, then the one at the row's end, whose
            // neighbour there is itself
            let (from, to) = (usize::from(dz == 0), n - usize::from(dz == 2));
            let end = if dz == 0 { 0 } else { n - 1 };
            let parts = [
                (from..to, from + dz - 1..to + dz - 1),
                (
                    end..end + usize::from(dz != 1),
                    end..end + usize::from(dz != 1),
                ),
            ];
            for (own, next) in parts {
                if own.is_empty() {
                    continue;
                }
                add::<T>(
                    cut(d, &next),
                    cut(di, &own),
                    cut(g, &next),
                    cut(gi, &own),
                    &mut s0[own.clone()],
                    &mut s1[own.clone()],
                    &mut s2[own],
                );
            }
        }
    }
}

#[inline(always)]
fn cut<'v>(v: [&'v [f64]; 3], r: &std::ops::Range<usize>) -> [&'v [f64]; 3] {
    v.map(|v| &v[r.clone()])
}

/// Adds the terms of one neighbour (`d`, `g`) of each node (`di`, `gi`).
#[inline(always)]
fn add<T: Term>(
    [dx, dy, dz]: [&[f64]; 3],
    [ex, ey, ez]: [&[f64]; 3],
    [gx, gy, gz]: [&[f64]; 3],
    [hx, hy, hz]: [&[f64]; 3],
    s0: &mut [f64],
    s1: &mut [f64],
    s2: &mut [f64],
) {
    let n = s0.len();
    let (s1, s2) = (&mut s1[..n], &mut s2[..n]);
    let (dx, dy, dz, ex, ey, ez) = (&dx[..n], &dy[..n], &dz[..n], &ex[..n], &ey[..n], &ez[..n]);
    let (gx, gy, gz, hx, hy, hz) = (&gx[..n], &gy[..n], &gz[..n], &hx[..n], &hy[..n], &hz[..n]);
    for i in 0..n {
        let e = [dx[i] - ex[i], dy[i] - ey[i], dz[i] - ez[i]];
        let h = [gx[i] - hx[i], gy[i] - hy[i], gz[i] - hz[i]];
        let t = T::of(e, h);
        s0[i] += t[0];
        s1[i] += t[1];
        s2[i] += t[2];
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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

    /// The rows give the plain sums' bits in every copy, on grids of one node to more than the lanes
    /// along every axis.
    #[test]
    fn rows_give_the_plain_sums() {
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
            let p: Vec<P3> = (0..n)
                .map(|i| std::array::from_fn(|a| orig[i][a] + move_by[i][a]))
                .collect();
            let d: Vec<P3> = (0..n).map(|i| sub(p[i], orig[i])).collect();
            for w in wide::widths() {
                wide::limit(w);
                let fields: Vec<Fields> = (0..nx)
                    .map(|x| {
                        let r = x * ny * nz..(x + 1) * ny * nz;
                        let mut f = Fields::default();
                        f.line(&p[r.clone()], &orig[r.clone()], &g[r]);
                        f
                    })
                    .collect();
                let mut b = Sums::default();
                for x in 0..nx {
                    let slabs = [
                        x.checked_sub(1).map(|x| &fields[x]),
                        Some(&fields[x]),
                        fields.get(x + 1),
                    ];
                    let (mut squares, mut line, mut want) = (0.5, [0.5; 3], [0.5; 3]);
                    for y in 0..ny {
                        let at = Around::new(slabs, y, ny, nz);
                        let got = b.differences(at);
                        for z in 0..nz {
                            let (s, t) = plain(&d, &g, dims, [x, y, z]);
                            for a in 0..3 {
                                assert_eq!(got[a][z].to_bits(), s[a].to_bits(), "{w:?} {dims:?}");
                                want[a] += t[a] / 26.0;
                            }
                        }
                        b.squares(at, &mut squares);
                        b.line(at, &mut line);
                    }
                    let bits = |v: [f64; 4]| v.map(f64::to_bits);
                    assert_eq!(
                        bits([squares, line[0], line[1], line[2]]),
                        bits([want[0], want[0], want[1], want[2]]),
                        "{w:?} {dims:?}"
                    );
                }
            }
        }
    }
}
