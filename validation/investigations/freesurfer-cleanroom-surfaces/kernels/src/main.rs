// SPDX-License-Identifier: Apache-2.0
//! The loops tried for the pass over a surface's neighbours (`larmorx_fs_surf::around`), side by side, on data made up: 4,096 vertices in
//! packs of sixteen with 18 rows of neighbours each. `K<1>`: each row fetched four vertices at a time and turned at once; `K<2>`, `K<3>`:
//! a pack's rows fetched first, then turned one by one; `Z`: one long loop over all the places (`S` 1: the fetch alone); `Y`: all
//! fetched, all turned in one long loop, then operations on rows of sixteen, the one chosen. The best time of 400, by vector width.
#![allow(clippy::all)]
use larmorx_core::wide::{self, Kernel};
use std::time::Instant;
type Four = [f32; 4];
const L: usize = 16;
const ROOM: usize = 8192;
type M = [f32; 16];
type Row = [Four; 16];
#[derive(Clone, Copy)]
struct V(M);
macro_rules! op {
    ($a:expr,$b:expr,|$x:ident,$y:ident|$e:expr) => {{
        let mut r = [0f32; 16];
        for i in 0..16 {
            let $x = $a.0[i];
            let $y = $b.0[i];
            r[i] = $e;
        }
        V(r)
    }};
}
impl V {
    #[inline(always)]
    fn a(self, b: V) -> V {
        op!(self, b, |x, y| x + y)
    }
    #[inline(always)]
    fn s(self, b: V) -> V {
        op!(self, b, |x, y| x - y)
    }
    #[inline(always)]
    fn m(self, b: V) -> V {
        op!(self, b, |x, y| x * y)
    }
    #[inline(always)]
    fn d(self, b: V) -> V {
        op!(self, b, |x, y| x / y)
    }
    #[inline(always)]
    fn q(self) -> V {
        let mut r = [0f32; 16];
        for i in 0..16 {
            r[i] = self.0[i].sqrt();
        }
        V(r)
    }
    #[inline(always)]
    fn k(v: f32) -> V {
        V([v; 16])
    }
    /// where self<b: c else e
    #[inline(always)]
    fn lt(self, b: f32, c: V, e: V) -> V {
        let mut r = [0f32; 16];
        for i in 0..16 {
            r[i] = if self.0[i] < b { c.0[i] } else { e.0[i] };
        }
        V(r)
    }
}
#[inline(always)]
fn turned(at: &[Four; ROOM], ix: [u16; 4]) -> [[f32; 4]; 3] {
    let [a, b, c, d] = ix.map(|i| at[i as usize & (ROOM - 1)]);
    let low = [a[0], b[0], a[1], b[1], c[0], d[0], c[1], d[1]];
    [
        [low[0], low[1], low[4], low[5]],
        [low[2], low[3], low[6], low[7]],
        [a[2], b[2], c[2], d[2]],
    ]
}
#[inline(always)]
fn g1(at: &[Four; ROOM], p: &[u16; 16]) -> [V; 3] {
    let mut r = [[0f32; 16]; 3];
    for l in 0..4 {
        let i = 4 * l;
        let q = turned(at, [p[i], p[i + 1], p[i + 2], p[i + 3]]);
        for (r, q) in r.iter_mut().zip(q) {
            r[i..i + 4].copy_from_slice(&q);
        }
    }
    r.map(V)
}
#[inline(always)]
fn g2(row: &Row) -> [V; 3] {
    let mut p = [[0f32; 16]; 3];
    for i in 0..16 {
        p[0][i] = row[i][0];
    }
    for i in 0..16 {
        p[1][i] = row[i][1];
    }
    for i in 0..16 {
        p[2][i] = row[i][2];
    }
    p.map(V)
}
#[inline(always)]
fn quarter(row: &Row) -> [V; 3] {
    // four registers of four vertices, turned by constant shuffles
    let f = row.as_flattened();
    let mut p = [[0f32; 16]; 3];
    for k in 0..3 {
        let mut t = [0f32; 16];
        for i in 0..16 {
            t[i] = f[4 * i + k];
        }
        p[k] = t;
    }
    p.map(V)
}
struct K<'a, const W: usize> {
    at: &'a [Four; ROOM],
    near: &'a [[u16; 16]],
    orig: &'a [M],
    rows: usize,
    out: &'a mut [Four],
}
impl<const W: usize> Kernel for K<'_, W> {
    type Out = f64;
    #[inline(always)]
    fn run<const B: usize>(self) -> f64 {
        let mut h = 0f64;
        let mut buf = [[[0f32; 4]; 16]; 32];
        let inv = V::k(0.055);
        for (k, (near, orig)) in self
            .near
            .chunks_exact(self.rows)
            .zip(self.orig.chunks_exact(self.rows))
            .enumerate()
        {
            let own: [u16; 16] = std::array::from_fn(|i| (16 * k + i) as u16);
            let p = g1(self.at, &own);
            let n = p;
            let mut pull = [V::k(0.0); 3];
            let mut spr = pull;
            let mut hh = V::k(0.0);
            let mut cc = hh;
            let mut close = hh;
            if W != 1 {
                for (b, near) in buf.iter_mut().zip(near) {
                    for i in 0..16 {
                        b[i] = self.at[near[i] as usize & (ROOM - 1)];
                    }
                }
            }
            for (r, (near, orig)) in near.iter().zip(orig).enumerate() {
                let q = if W == 1 {
                    g1(self.at, near)
                } else if W == 2 {
                    g2(&buf[r])
                } else {
                    quarter(&buf[r])
                };
                let y = [q[0].s(p[0]), q[1].s(p[1]), q[2].s(p[2])];
                if r < 6 {
                    for k in 0..3 {
                        spr[k] = spr[k].a(y[k]);
                    }
                }
                let sq = y[0].m(y[0]).a(y[1].m(y[1])).a(y[2].m(y[2]));
                let l = sq.q();
                let al = y[0].m(n[0]).a(y[1].m(n[1])).a(y[2].m(n[2]));
                let inverse = V::k(1.0).d(l.lt(f32::EPSILON, V::k(1.0), l));
                let by = sq.lt(1e-15, V::k(0.0), inverse);
                let e = l.s(V(*orig).d(V::k(1.01)));
                let t = al.m(inverse);
                hh = hh.a(sq.lt(f32::EPSILON, V::k(0.0), t.m(t)));
                cc = cc.a(sq.lt(f32::EPSILON, V::k(0.0), V::k(1.0)));
                close = close.a(sq.lt(
                    1.1 * f32::EPSILON,
                    sq.lt(0.9 * f32::EPSILON, V::k(0.0), V::k(1.0)),
                    V::k(0.0),
                ));
                for k in 0..3 {
                    pull[k] = y[k].m(by).m(e).a(pull[k]);
                }
            }
            let pull = pull.map(|c| c.m(inv));
            let c = n[0].m(pull[0]).a(n[1].m(pull[1])).a(n[2].m(pull[2]));
            let o = &mut self.out[16 * k..16 * k + 16];
            for i in 0..16 {
                o[i] = [
                    pull[0].0[i] - c.0[i] * n[0].0[i] + spr[0].0[i],
                    pull[1].0[i] - c.0[i] * n[1].0[i] + spr[1].0[i],
                    pull[2].0[i] - c.0[i] * n[2].0[i] + spr[2].0[i],
                    0.0,
                ];
            }
            h += hh.0.iter().map(|&x| x as f64).sum::<f64>()
                + cc.0.iter().map(|&x| x as f64).sum::<f64>()
                + close.0.iter().map(|&x| x as f64).sum::<f64>();
        }
        h
    }
}

const MOST: usize = 16 * 24;
struct Z<'a, const S: usize> {
    at: &'a [Four; ROOM],
    near: &'a [[u16; 16]],
    orig: &'a [M],
    rows: usize,
    out: &'a mut [Four],
}
#[inline(always)]
fn sums(t: &[f32], a: &mut M) {
    for r in t.as_chunks::<16>().0 {
        for i in 0..16 {
            a[i] = r[i] + a[i];
        }
    }
}
impl<const S: usize> Kernel for Z<'_, S> {
    type Out = f64;
    #[inline(always)]
    fn run<const B: usize>(self) -> f64 {
        let mut h = 0f64;
        let mut b = [[0f32; 4]; MOST];
        let mut c = [[0f32; 4]; MOST];
        let mut m = [[0f32; 4]; MOST];
        let (mut yx, mut yy, mut yz) = ([0f32; MOST], [0f32; MOST], [0f32; MOST]);
        let (mut tx, mut ty, mut tz) = (yx, yy, yz);
        let (mut hh, mut cc, mut cl) = (yx, yy, yz);
        for (k, (near, orig)) in self
            .near
            .chunks_exact(self.rows)
            .zip(self.orig.chunks_exact(self.rows))
            .enumerate()
        {
            let own = &self.at[16 * k..16 * k + 16];
            let near = near.as_flattened();
            let orig = orig.as_flattened();
            let len = near.len().min(MOST);
            for (b, &i) in b[..len].iter_mut().zip(near) {
                *b = self.at[i as usize & (ROOM - 1)];
            }
            if S == 1 {
                h += std::hint::black_box(&b)[5][0] as f64;
                continue;
            }
            for c in c[..len].chunks_exact_mut(16) {
                c.copy_from_slice(own);
            }
            for c in m[..len].chunks_exact_mut(16) {
                c.copy_from_slice(own);
            }
            let (b, c, n, orig) = (&b[..len], &c[..len], &m[..len], &orig[..len]);
            {
                let (yx, yy, yz, tx, ty, tz) = (
                    &mut yx[..len],
                    &mut yy[..len],
                    &mut yz[..len],
                    &mut tx[..len],
                    &mut ty[..len],
                    &mut tz[..len],
                );
                let (hh, cc, cl) = (&mut hh[..len], &mut cc[..len], &mut cl[..len]);
                for j in 0..len {
                    let y = [b[j][0] - c[j][0], b[j][1] - c[j][1], b[j][2] - c[j][2]];
                    yx[j] = y[0];
                    yy[j] = y[1];
                    yz[j] = y[2];
                    let sq = y[0] * y[0] + y[1] * y[1] + y[2] * y[2];
                    let l = sq.sqrt();
                    let al = y[0] * n[j][0] + y[1] * n[j][1] + y[2] * n[j][2];
                    let inv = 1.0 / if l < f32::EPSILON { 1.0 } else { l };
                    let by = if sq < 1e-15 { 0.0 } else { inv };
                    let e = l - orig[j] / 1.01;
                    tx[j] = y[0] * by * e;
                    ty[j] = y[1] * by * e;
                    tz[j] = y[2] * by * e;
                    let t = al * inv;
                    let there = sq >= f32::EPSILON;
                    hh[j] = if there { t * t } else { 0.0 };
                    cc[j] = if there { 1.0 } else { 0.0 };
                    cl[j] = if (sq > 0.9 * f32::EPSILON) & (sq < 1.1 * f32::EPSILON) {
                        1.0
                    } else {
                        0.0
                    };
                }
            }
            if S == 2 {
                h +=
                    std::hint::black_box((&tx, &ty, &tz, &hh, &cc, &cl, &yx, &yy, &yz)).0[5] as f64;
                continue;
            }
            let z = [0f32; 16];
            let mut p = [z; 3];
            let mut s = [z; 3];
            let (mut a, mut b2, mut c2) = (z, z, z);
            sums(&tx[..len], &mut p[0]);
            sums(&ty[..len], &mut p[1]);
            sums(&tz[..len], &mut p[2]);
            sums(&yx[..96], &mut s[0]);
            sums(&yy[..96], &mut s[1]);
            sums(&yz[..96], &mut s[2]);
            sums(&hh[..len], &mut a);
            sums(&cc[..len], &mut b2);
            sums(&cl[..len], &mut c2);
            let o = &mut self.out[16 * k..16 * k + 16];
            for i in 0..16 {
                let n = &own[i];
                let q = [p[0][i] * 0.055, p[1][i] * 0.055, p[2][i] * 0.055];
                let c = n[0] * q[0] + n[1] * q[1] + n[2] * q[2];
                o[i] = [
                    q[0] - c * n[0] + s[0][i],
                    q[1] - c * n[1] + s[1][i],
                    q[2] - c * n[2] + s[2][i],
                    0.0,
                ];
            }
            h += a.iter().map(|&x| x as f64).sum::<f64>()
                + b2.iter().map(|&x| x as f64).sum::<f64>()
                + c2.iter().map(|&x| x as f64).sum::<f64>();
        }
        h
    }
}

struct Y<'a> {
    at: &'a [Four; ROOM],
    near: &'a [[u16; 16]],
    orig: &'a [M],
    rows: usize,
    out: &'a mut [Four],
}
#[inline(always)]
fn turn(b: &[Four], x: &mut [f32], y: &mut [f32], z: &mut [f32]) {
    let n = b.len();
    let (x, y, z) = (&mut x[..n], &mut y[..n], &mut z[..n]);
    for i in 0..n {
        x[i] = b[i][0];
        y[i] = b[i][1];
        z[i] = b[i][2];
    }
}
impl Kernel for Y<'_> {
    type Out = f64;
    #[inline(always)]
    fn run<const B: usize>(self) -> f64 {
        let mut h = [0f64; 16];
        let mut b = [[0f32; 4]; MOST];
        let (mut x, mut y, mut z) = ([0f32; MOST], [0f32; MOST], [0f32; MOST]);
        let inv = V::k(0.055);
        for (k, (near, orig)) in self
            .near
            .chunks_exact(self.rows)
            .zip(self.orig.chunks_exact(self.rows))
            .enumerate()
        {
            let own = &self.at[16 * k..16 * k + 16];
            let nn = near.as_flattened();
            let len = nn.len().min(MOST - 16);
            b[..16].copy_from_slice(own);
            for (b, &i) in b[16..16 + len].iter_mut().zip(nn) {
                *b = self.at[i as usize & (ROOM - 1)];
            }
            turn(&b[..len + 16], &mut x, &mut y, &mut z);
            let (x, y, z) = (
                x.as_chunks::<16>().0,
                y.as_chunks::<16>().0,
                z.as_chunks::<16>().0,
            );
            let p = [V(x[0]), V(y[0]), V(z[0])];
            let n = p;
            let mut pull = [V::k(0.0); 3];
            let mut spr = pull;
            let mut hh = V::k(0.0);
            let mut close = hh;
            for (r, (((x, y), z), orig)) in x[1..]
                .iter()
                .zip(&y[1..])
                .zip(&z[1..])
                .zip(orig)
                .enumerate()
            {
                let y = [V(*x).s(p[0]), V(*y).s(p[1]), V(*z).s(p[2])];
                if r < 6 {
                    spr = [spr[0].a(y[0]), spr[1].a(y[1]), spr[2].a(y[2])];
                }
                let sq = y[0].m(y[0]).a(y[1].m(y[1])).a(y[2].m(y[2]));
                let l = sq.q();
                let al = y[0].m(n[0]).a(y[1].m(n[1])).a(y[2].m(n[2]));
                let inverse = V::k(1.0).d(l.lt(f32::EPSILON, V::k(1.0), l));
                let by = sq.lt(1e-15, V::k(0.0), inverse);
                let e = l.s(V(*orig).d(V::k(1.01)));
                let t = al.m(by);
                hh = hh.a(t.m(t));
                close = close.a(sq.lt(1.1 * f32::EPSILON, V::k(1.0), V::k(0.0)));
                pull = [
                    y[0].m(by).m(e).a(pull[0]),
                    y[1].m(by).m(e).a(pull[1]),
                    y[2].m(by).m(e).a(pull[2]),
                ];
            }
            let pull = pull.map(|c| c.m(inv));
            let c = n[0].m(pull[0]).a(n[1].m(pull[1])).a(n[2].m(pull[2]));
            let o = &mut self.out[16 * k..16 * k + 16];
            for i in 0..16 {
                o[i] = [
                    pull[0].0[i] - c.0[i] * n[0].0[i] + spr[0].0[i],
                    pull[1].0[i] - c.0[i] * n[1].0[i] + spr[1].0[i],
                    pull[2].0[i] - c.0[i] * n[2].0[i] + spr[2].0[i],
                    0.0,
                ];
            }
            for i in 0..16 {
                h[i] += hh.0[i] as f64;
            }
            for i in 0..16 {
                h[i] += close.0[i] as f64;
            }
        }
        h.iter().sum()
    }
}
fn main() {
    let mut at = Box::new([[0f32; 4]; ROOM]);
    let mut z = 1u64;
    let mut rnd = || {
        z ^= z << 13;
        z ^= z >> 7;
        z ^= z << 17;
        (z >> 40) as f32 / 16777216.0
    };
    for (i, p) in at.iter_mut().enumerate() {
        *p = [
            (i % 64) as f32 + rnd() * 0.3,
            (i / 64) as f32 + rnd() * 0.3,
            rnd() * 0.3,
            0.0,
        ];
    }
    let rows = 18;
    let near: Vec<[u16; 16]> = (0..256 * rows)
        .map(|r| {
            let k = r / rows;
            let j = r % rows;
            std::array::from_fn(|i| {
                let v = (16 * k + i) as i64;
                let d = [
                    1, -1, 64, -64, 65, -65, 2, -2, 128, -128, 63, -63, 66, -66, 62, -62, 130, -130,
                ][j];
                (v + d).rem_euclid(5000) as u16
            })
        })
        .collect();
    let orig: Vec<M> = near
        .iter()
        .map(|_| std::array::from_fn(|_| 1.0 + rnd()))
        .collect();
    let mut out = vec![[0f32; 4]; 4096];
    let mut s = 0.0;
    println!("ns a neighbour, best of many ({:?})", wide::width());
    let mut best = [[f64::MAX; 5]; 3];
    let ws: Vec<_> = wide::widths().collect();
    for _ in 0..400 {
        for (j, &w) in ws.iter().enumerate() {
            wide::limit(w);
            macro_rules! t {
                ($v:literal) => {
                    let t = Instant::now();
                    s += wide::run(K::<$v> {
                        at: &at,
                        near: &near,
                        orig: &orig,
                        rows,
                        out: &mut out,
                    });
                    let e = t.elapsed().as_secs_f64() * 1e9 / (4096.0 * 18.0);
                    best[j][$v] = best[j][$v].min(e);
                };
            }
            t!(3);
            {
                let t = Instant::now();
                s += wide::run(Z::<0> {
                    at: &at,
                    near: &near,
                    orig: &orig,
                    rows,
                    out: &mut out,
                });
                let e = t.elapsed().as_secs_f64() * 1e9 / (4096.0 * 18.0);
                best[j][4] = best[j][4].min(e);
            }
            {
                let t = Instant::now();
                s += wide::run(Z::<1> {
                    at: &at,
                    near: &near,
                    orig: &orig,
                    rows,
                    out: &mut out,
                });
                let e = t.elapsed().as_secs_f64() * 1e9 / (4096.0 * 18.0);
                best[j][1] = best[j][1].min(e);
            }
            {
                let t = Instant::now();
                s += wide::run(Y {
                    at: &at,
                    near: &near,
                    orig: &orig,
                    rows,
                    out: &mut out,
                });
                let e = t.elapsed().as_secs_f64() * 1e9 / (4096.0 * 18.0);
                best[j][2] = best[j][2].min(e);
            }
        }
    }
    wide::limit(wide::Width::Avx512);
    for copies in [1usize, 4, 8, 30] {
        let ats: Vec<_> = (0..copies).map(|_| at.clone()).collect();
        let nears: Vec<_> = (0..copies).map(|_| near.clone()).collect();
        let origs: Vec<_> = (0..copies).map(|_| orig.clone()).collect();
        let mut outs: Vec<_> = (0..copies).map(|_| out.clone()).collect();
        let mut b0 = f64::MAX;
        for _ in 0..60 {
            let t = Instant::now();
            for c in 0..copies {
                s += wide::run(Z::<0> {
                    at: &ats[c],
                    near: &nears[c],
                    orig: &origs[c],
                    rows,
                    out: &mut outs[c],
                });
            }
            b0 = b0.min(t.elapsed().as_secs_f64() * 1e9 / (4096.0 * 18.0 * copies as f64));
        }
        println!("{copies} patches: {b0:.2}");
    }
    for (w, b) in ws.iter().zip(best) {
        println!(
            "{w:?}: fetch {:.2}, turned first, then rows {:.2}, flattened {:.2}, long loops {:.2}",
            b[1], b[2], b[3], b[4]
        );
    }
    println!("{s}");
    let _ = L;
}
