// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The forces a surface placement takes from the surface's edges (`utils/surfgrad.cpp`; queue item
//! 3.5-10, relay 80 of track D, for `mris_place_surface --hinge`, `--spring_nzr` and `--fit`):
//! `MRISedgeLengthCost` (lines 1442-1565: a spring with a resting length) and `MRISedgeAngleCost`
//! (1703-1777: the hinge between an edge's two faces), with the gradients they stand on:
//! `MRISfaceNormalGradFace` (233-319), `MRISedgeMetricEdge`'s with `DoGrad` 1 to 3 (425-450),
//! `MRISedgeGradDotEdgeVertex` (782-834), `MRISedgeAngleCostEdgeVertex` (555-576), and of
//! `utils/dmatrix.cpp` `DMatrixMultiply` (414-459), `DMatrixAddMul` and `DVectorDot` as they use
//! them. (The gradient of the edges' unit vectors, `SurfGradUnitVector`'s, is computed by
//! FreeSurfer and read by no one: left out.)
//!
//! FreeSurfer computes in x87 `long double` and stores `double`s. The numbers here are the same to
//! the last bit: each is computed in pairs of `double`s, which hold more bits than the x87's 64,
//! and kept when the x87's roundings cannot change the `double` it is stored in; the few that lie
//! too near the middle between two `double`s, and everything out of the ordinary, go through
//! [`F80`] ([`exact`]).
//!
//! Each edge's part of its vertices' gradients is computed on the run's threads; a vertex then sums
//! the parts of its edges in the order of the edges' numbers, as FreeSurfer's one loop over the
//! edges does.
//!
//! A face without area or an edge without length gives its vertices no number (NaN) for a
//! gradient, and the step refuses to move them: FS-1867, the same in both modes.

use larmorx_core::x87::F80;
use larmorx_freesurfer_core::sse;
use larmorx_freesurfer_surf::mris::Mris;
use larmorx_freesurfer_surf::par;

use crate::layout::Layout;
use crate::placeterms::{Cols, P};

type D3 = [f64; 3];

/// A face's unit normal and its gradient with respect to each corner (`f->norm`, `f->gradNorm`;
/// `[corner][row][column]`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FaceGrad {
    pub n: D3,
    pub g: [[D3; 3]; 3],
}

/// The numbers as FreeSurfer's instructions make them, operation by operation.
pub mod exact {
    use super::{D3, F80, P};

    fn sub(a: f32, b: f32) -> F80 {
        F80::from_f32(a) - F80::from_f32(b)
    }

    /// `MRISfaceNormalFace`: the cross product, its length and the unit normal, stored.
    #[must_use]
    pub fn normal(p: [P; 3]) -> (D3, f64, D3) {
        let a: [F80; 3] = std::array::from_fn(|k| sub(p[1][k], p[0][k]));
        let b: [F80; 3] = std::array::from_fn(|k| sub(p[2][k], p[1][k]));
        let c = [
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ];
        let l = (c[0] * c[0] + c[1] * c[1] + c[2] * c[2]).sqrt();
        (c.map(F80::to_f64), l.to_f64(), c.map(|x| (x / l).to_f64()))
    }

    /// The length `SurfGradUnitVector` returns, stored.
    #[must_use]
    pub fn length(p: P, q: P) -> f64 {
        let w: [F80; 3] = std::array::from_fn(|k| {
            F80::from_f64(f64::from(q[k])) - F80::from_f64(f64::from(p[k]))
        });
        w.iter().fold(F80::ZERO, |l, &x| l + x * x).sqrt().to_f64()
    }

    /// `val += p` over the terms, `double`s, in `long double`, stored.
    #[must_use]
    pub fn sum(p: D3) -> f64 {
        p.iter()
            .fold(F80::ZERO, |s, &x| s + F80::from_f64(x))
            .to_f64()
    }

    /// `DVectorDot` of two normals.
    #[must_use]
    pub fn dot(a: D3, b: D3) -> f64 {
        (0..3)
            .fold(F80::ZERO, |s, k| {
                s + F80::from_f64(a[k]) * F80::from_f64(b[k])
            })
            .to_f64()
    }

    /// `(2 dl / len) d`, stored.
    #[must_use]
    pub fn pull(dl: f64, len: f64, d: f32) -> f64 {
        let a = F80::from_f64(2.0) * F80::from_f64(dl) / F80::from_f64(len);
        (a * F80::from_f32(d)).to_f64()
    }
}

/// The unit of the last of the x87's 64 bits, relative.
const E64: f64 = 1.0 / (1u128 << 64) as f64;

/// `a + b` and what the rounding left out.
#[inline]
fn two_sum(a: f64, b: f64) -> (f64, f64) {
    let s = a + b;
    let t = s - a;
    (s, (a - (s - t)) + (b - t))
}

/// `a b` and what the rounding left out (neither near the ends of the range).
#[inline]
fn two_prod(a: f64, b: f64) -> (f64, f64) {
    let split = |x: f64| {
        let c = 134_217_729.0 * x;
        let h = c - (c - x);
        (h, x - h)
    };
    let p = a * b;
    let ((ah, al), (bh, bl)) = (split(a), split(b));
    (p, ((ah * bh - p) + ah * bl + al * bh) + al * bl)
}

/// The `double` nearest to `h + l` when no number within `slack` of it rounds to another one.
#[inline]
fn sure(h: f64, l: f64, slack: f64) -> Option<f64> {
    let (s, e) = two_sum(h, l);
    let bits = s.to_bits();
    let half = f64::from_bits(bits & (0x7ff << 52)) * (1.0 / (1u64 << 53) as f64);
    // (a power of two has a nearer neighbour below)
    (e.abs() + slack < half && bits & ((1 << 52) - 1) != 0).then_some(s)
}

/// `a - b` of two `float`s, when a `double` holds it in 26 bits (its products are then exact).
#[inline]
fn short(a: f32, b: f32) -> Option<f64> {
    let d = f64::from(a) - f64::from(b);
    (f64::from(d as f32) == d && (d == 0.0 || d.abs() > 1e-30)).then_some(d)
}

#[inline]
fn shorts(a: P, b: P) -> Option<D3> {
    Some([short(a[0], b[0])?, short(a[1], b[1])?, short(a[2], b[2])?])
}

/// The square root of the sum of squares, in two parts.
#[inline]
fn root(c: D3) -> (f64, f64) {
    let (p, q, r) = (
        two_prod(c[0], c[0]),
        two_prod(c[1], c[1]),
        two_prod(c[2], c[2]),
    );
    let (s, e) = two_sum(p.0, q.0);
    let (s, f) = two_sum(s, r.0);
    let low = e + f + (p.1 + q.1 + r.1);
    let h = s.sqrt();
    let (hh, hl) = two_prod(h, h);
    (h, ((s - hh) - hl + low) / (2.0 * h))
}

/// The length: the root's five roundings are under 4 units of the x87's last bit.
#[inline]
fn length(p: P, q: P) -> f64 {
    let fast = || {
        let (h, l) = root(shorts(q, p)?);
        sure(h, l, 4.0 * E64 * h)
    };
    fast().unwrap_or_else(|| exact::length(p, q))
}

#[inline]
fn normal(p: [P; 3]) -> (D3, f64, D3) {
    let fast = || {
        let (a, b) = (shorts(p[1], p[0])?, shorts(p[2], p[1])?);
        let mut c = [0.0; 3];
        for (k, (i, j)) in [(1, 2), (2, 0), (0, 1)].into_iter().enumerate() {
            let (d, e) = two_sum(a[i] * b[j], -(a[j] * b[i]));
            if e != 0.0 || (d != 0.0 && d.abs() < 1e-60) {
                return None;
            }
            c[k] = d;
        }
        let (h, l) = root(c);
        let len = sure(h, l, 4.0 * E64 * h)?;
        let mut n = c;
        for x in &mut n {
            if *x != 0.0 {
                let q = *x / h;
                let (m, e) = two_prod(q, h);
                *x = sure(q, ((*x - m) - e - q * l) / h, 6.0 * E64 * q.abs())?;
            }
        }
        Some((c, len, n))
    };
    fast().unwrap_or_else(|| exact::normal(p))
}

/// Three `double`s summed in `long double` and stored.
#[inline]
fn sum(p: D3) -> f64 {
    let (s, e) = two_sum(p[0], p[1]);
    let (t, f) = two_sum(s, p[2]);
    sure(t, e + f, 2.0 * E64 * (s.abs() + t.abs())).unwrap_or_else(|| exact::sum(p))
}

#[inline]
fn dot(a: D3, b: D3) -> f64 {
    let (p, q, r) = (
        two_prod(a[0], b[0]),
        two_prod(a[1], b[1]),
        two_prod(a[2], b[2]),
    );
    let (s, e) = two_sum(p.0, q.0);
    let (t, f) = two_sum(s, r.0);
    let all = p.0.abs() + q.0.abs() + r.0.abs();
    sure(t, e + f + (p.1 + q.1 + r.1), 6.0 * E64 * all).unwrap_or_else(|| exact::dot(a, b))
}

#[inline]
fn pull(dl: f64, len: f64, d: f32) -> f64 {
    let fast = || {
        if !(1e-30..1e30).contains(&len) || dl.abs() < 1e-30 || d.abs() < 1e-30 {
            return None;
        }
        let x = 2.0 * dl;
        let q = x / len;
        let (m, e) = two_prod(q, len);
        let r = ((x - m) - e) / len;
        let d = f64::from(d);
        let (p, e) = two_prod(q, d);
        sure(p, e + r * d, 4.0 * E64 * p.abs())
    };
    fast().unwrap_or_else(|| exact::pull(dl, len, d))
}

/// `DMatrixScalarMul`'s element: `0 + v x`, nothing added for a factor of 0.
#[inline]
fn scaled(v: f64, x: f64) -> f64 {
    if v == 0.0 { 0.0 } else { 0.0 + v * x }
}

/// `MRISfaceNormalGradFace` of the face with its corners at `p`.
#[inline]
#[must_use]
pub fn face_grad(p: [P; 3]) -> FaceGrad {
    let (c, len, n) = normal(p);
    let (inv, inv2) = (1.0 / len, 1.0 / (len * len));
    let ordinary = len > 1e-100 && len < 1e100;
    let mut f = FaceGrad {
        n,
        g: [[[0.0; 3]; 3]; 3],
    };
    for (at, g) in f.g.iter_mut().enumerate() {
        // from the corner before to the one after
        let (src, other) = (p[(at + 2) % 3], p[(at + 1) % 3]);
        let b: D3 = std::array::from_fn(|k| {
            (
                F80::from_f32(other[k]),
                F80::from_f32(src[k]),
                other[k],
                src[k],
            )
        })
        .map(|(x, y, a, b)| {
            let d = f64::from(a) - f64::from(b);
            if f64::from(d as f32) == d {
                d
            } else {
                (x - y).to_f64()
            }
        });
        let gc = [[0.0, b[2], -b[1]], [-b[2], 0.0, b[0]], [b[1], -b[0], 0.0]];
        // the length's gradient, `c' gc / len`
        let gl: D3 = std::array::from_fn(|k| {
            let (i, j) = [(1, 2), (0, 2), (0, 1)][k];
            let (x, y) = (c[i] * gc[i][k], c[j] * gc[j][k]);
            let v = if ordinary {
                let (s, e) = two_sum(x, y);
                sure(s, e, 2.0 * E64 * s.abs())
            } else {
                None
            };
            let v = v
                .unwrap_or_else(|| exact::sum([c[0] * gc[0][k], c[1] * gc[1][k], c[2] * gc[2][k]]));
            scaled(inv, v)
        });
        for r in 0..3 {
            for k in 0..3 {
                let part = scaled(inv2, 0.0 + c[r] * gl[k]);
                g[r][k] = (0.0 + scaled(inv, gc[r][k])) + -part;
            }
        }
    }
    f
}

/// An edge's hinge: `(1 - dot)^2` and its gradient at the edge's four vertices
/// (`MRISedgeGradDotEdgeVertex`, `MRISedgeAngleCostEdgeVertex`). `corner`: each vertex's corner in
/// the two faces (beyond 2: not of that face).
#[inline]
#[must_use]
pub fn hinge(f: [&FaceGrad; 2], corner: &[[u8; 2]; 4]) -> (f64, [D3; 4]) {
    let (n0, n1) = (&f[0].n, &f[1].n);
    // `if (dot > 1) dot = 1; if (dot < -1) dot = -1;` (a NaN stays)
    let d = dot(*n0, *n1).clamp(-1.0, 1.0);
    let (rest, cost);
    if d.is_nan() {
        rest = sse::sub64(1.0, d);
        cost = sse::mul64(rest, rest);
    } else {
        rest = 1.0 - d;
        cost = rest * rest;
    }
    let v = -2.0 * rest;
    let mut out = [[0.0; 3]; 4];
    for (o, c) in out.iter_mut().zip(corner) {
        let (a, b) = (f[0].g.get(usize::from(c[0])), f[1].g.get(usize::from(c[1])));
        for (k, o) in o.iter_mut().enumerate() {
            let x = a.map(|g| sum([g[0][k] * n1[0], g[1][k] * n1[1], g[2][k] * n1[2]]));
            let y = b.map(|g| sum([n0[0] * g[0][k], n0[1] * g[1][k], n0[2] * g[2][k]]));
            let s = match (x, y) {
                (Some(x), Some(y)) => (0.0 + x) + y,
                (Some(x), None) | (None, Some(x)) => x,
                (None, None) => 0.0,
            };
            *o = scaled(v, s);
        }
    }
    (cost, out)
}

/// The surface's edges by place: an edge's place follows that of its first vertex.
#[derive(Debug)]
struct Edges {
    /// Each edge's two ends and the two vertices across, its two faces, by place.
    verts: Vec<[u32; 4]>,
    faces: Vec<[u32; 2]>,
    corner: Vec<[[u8; 2]; 4]>,
    /// Each edge's place.
    at: Vec<u32>,
    /// Each vertex's edges in the order of their numbers: `4 place + which of the four it is`.
    off: Vec<u32>,
    list: Vec<u32>,
}

impl Edges {
    fn of(mris: &Mris, lay: &Layout) -> Edges {
        let es = mris.edges.as_deref().unwrap_or(&[]);
        let ne = usize::try_from(mris.nedges).unwrap_or(0).min(es.len());
        let es = &es[..ne];
        let place = |v: i32| lay.at[v as usize];
        let mut keys: Vec<(u32, u32)> = es
            .iter()
            .enumerate()
            .map(|(i, e)| (place(e.vtxno[0]).min(place(e.vtxno[1])), i as u32))
            .collect();
        keys.sort_unstable();
        let mut at = vec![0u32; ne];
        let mut out = Edges {
            verts: Vec::with_capacity(ne),
            faces: Vec::with_capacity(ne),
            corner: Vec::with_capacity(ne),
            at: Vec::new(),
            off: vec![0; lay.len() + 1],
            list: vec![0; 4 * ne],
        };
        for (i, &(_, e)) in keys.iter().enumerate() {
            at[e as usize] = i as u32;
            let e = &es[e as usize];
            out.verts.push(e.vtxno.map(place));
            out.faces.push(e.faceno.map(|f| lay.face_at[f as usize]));
            out.corner.push(e.corner);
            for v in e.vtxno {
                out.off[place(v) as usize + 1] += 1;
            }
        }
        for i in 1..out.off.len() {
            out.off[i] += out.off[i - 1];
        }
        let mut next = out.off.clone();
        for &i in &at {
            for (k, &v) in out.verts[i as usize].iter().enumerate() {
                let n = &mut next[v as usize];
                out.list[*n as usize] = 4 * i + k as u32;
                *n += 1;
            }
        }
        out.at = at;
        out
    }
}

/// The two terms of a placement, their arrays kept from step to step.
#[derive(Debug)]
pub struct EdgeTerms {
    edges: Edges,
    /// `l_spring_nzr` with its resting length, `l_hinge`; `None` when not above 0.
    spring: Option<(f64, f64)>,
    hinge: Option<f64>,
    faces: Vec<FaceGrad>,
    /// Each edge's squared difference from the resting length and its first end's gradient (the
    /// second's is the opposite); its hinge's cost and gradients. The edges left out hold zeros.
    long: Vec<(F80, D3)>,
    bent: Vec<(f64, [D3; 4])>,
    /// `weight / nhits` of each.
    a: [f64; 2],
}

/// The costs FreeSurfer prints: of the edges' lengths, of the hinges.
pub type Costs = (Option<f64>, Option<f64>);

impl EdgeTerms {
    /// The terms of the surface's edges, for the weights above 0; `None` when neither is.
    #[must_use]
    pub fn new(mris: &Mris, lay: &Layout, nzr: f32, nzr_len: f32, hinge: f32) -> Option<EdgeTerms> {
        let w = |x: f32| (x > 0.0).then_some(f64::from(x));
        let (spring, hinge) = (w(nzr).map(|w| (w, f64::from(nzr_len))), w(hinge));
        (spring.is_some() || hinge.is_some()).then(|| EdgeTerms {
            edges: Edges::of(mris, lay),
            spring,
            hinge,
            faces: Vec::new(),
            long: Vec::new(),
            bent: Vec::new(),
            a: [0.0; 2],
        })
    }

    /// Every edge's part at the positions `c.pos`, and the costs.
    pub fn compute(&mut self, lay: &Layout, c: &Cols<'_>, threads: usize) -> Costs {
        let (e, ne) = (&self.edges, self.edges.verts.len());
        let at = |v: u32| c.pos[v as usize];
        let rip = |v: u32| c.rip[v as usize];
        let ps = par::parts(threads, ne);
        let spring = self.spring.map(|(weight, rest)| {
            self.long.resize(ne, (F80::ZERO, [0.0; 3]));
            par::run_parts(&ps, par::cut(&mut self.long, &ps), |lo, hi, out| {
                for (v, out) in e.verts[lo..hi].iter().zip(out) {
                    // (a spring with one frozen end pulls the other)
                    if rip(v[0]) && rip(v[1]) {
                        continue;
                    }
                    let (p, q) = (at(v[0]), at(v[1]));
                    let len = length(p, q);
                    let dl = len - rest;
                    let x = F80::from_f64(dl);
                    *out = (x * x, std::array::from_fn(|k| pull(dl, len, p[k] - q[k])));
                }
            });
            let hit = |i: usize| !(rip(e.verts[i][0]) && rip(e.verts[i][1]));
            let (cost, n) = total(&e.at, hit, |i| self.long[i].0);
            self.a[0] = sse::div64(weight, f64::from(n));
            mean(cost, n, weight)
        });
        let hinge = self.hinge.map(|weight| {
            self.faces.resize(lay.corners.len(), FaceGrad::default());
            let fs = par::parts(threads, self.faces.len());
            par::run_parts(&fs, par::cut(&mut self.faces, &fs), |lo, hi, out| {
                for (v, out) in lay.corners[lo..hi].iter().zip(out) {
                    *out = face_grad(v.map(at));
                }
            });
            self.bent.resize(ne, (0.0, [[0.0; 3]; 4]));
            let faces = &self.faces;
            let hit = |i: usize| !e.verts[i].iter().any(|&v| rip(v));
            par::run_parts(&ps, par::cut(&mut self.bent, &ps), |lo, _, out| {
                for (i, out) in out.iter_mut().enumerate() {
                    let i = lo + i;
                    if hit(i) {
                        let f = e.faces[i].map(|f| &faces[f as usize]);
                        *out = hinge(f, &e.corner[i]);
                    }
                }
            });
            let (cost, n) = total(&e.at, hit, |i| F80::from_f64(self.bent[i].0));
            self.a[1] = sse::div64(weight, f64::from(n));
            mean(cost, n, weight)
        });
        (spring, hinge)
    }

    /// The two gradients of the vertex at place `i` taken from `d` (`v->dx += -a tx`).
    #[inline]
    pub fn add(&self, i: usize, d: &mut P) {
        let e = &self.edges;
        let list = &e.list[e.off[i] as usize..e.off[i + 1] as usize];
        let mut take = |a: f64, t: D3| {
            for k in 0..3 {
                d[k] = (f64::from(d[k]) + -a * t[k]) as f32;
            }
        };
        if self.spring.is_some() {
            let mut t = [0.0; 3];
            for &x in list {
                let g = &self.long[(x / 4) as usize].1;
                match x % 4 {
                    0 => (0..3).for_each(|k| t[k] += g[k]),
                    1 => (0..3).for_each(|k| t[k] -= g[k]),
                    _ => {}
                }
            }
            take(self.a[0], t);
        }
        if self.hinge.is_some() {
            let mut t = [0.0; 3];
            for &x in list {
                let g = &self.bent[(x / 4) as usize].1[(x % 4) as usize];
                (0..3).for_each(|k| t[k] += g[k]);
            }
            take(self.a[1], t);
        }
    }

    /// Whether the last gradients hold what is not a number (FS-1867).
    #[must_use]
    pub fn broken(costs: Costs) -> bool {
        costs.0.is_some_and(f64::is_nan) || costs.1.is_some_and(f64::is_nan)
    }
}

/// The costs of the edges that count, added in `long double` in the order of their numbers, and
/// their count.
fn total(at: &[u32], hit: impl Fn(usize) -> bool, cost: impl Fn(usize) -> F80) -> (F80, i32) {
    let (mut s, mut n) = (F80::ZERO, 0i32);
    for &i in at {
        if hit(i as usize) {
            s += cost(i as usize);
            n += 1;
        }
    }
    (s, n)
}

/// `totcost /= nhits; totcost *= weight`, stored.
fn mean(s: F80, n: i32, weight: f64) -> f64 {
    (s / F80::from_i64(i64::from(n)) * F80::from_f64(weight)).to_f64()
}

#[cfg(test)]
mod tests {
    use super::{D3, FaceGrad, P, dot, exact, face_grad, length, normal, pull, scaled, sum};
    use larmorx_core::x87::F80;

    struct Rng(u64);

    impl Rng {
        fn next(&mut self) -> u64 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            self.0
        }

        /// A coordinate: a surface's, one of few bits, or a tiny one.
        fn x(&mut self) -> f32 {
            let r = self.next();
            let v = (r >> 40) as i32 - (1 << 23);
            match r % 16 {
                0 => (v >> 18) as f32 / 8.0,
                1 => v as f32 * 1e-12,
                _ => v as f32 / 65536.0,
            }
        }

        /// A point near `p`.
        fn near(&mut self, p: P) -> P {
            p.map(|c| {
                let r = self.next();
                let d = ((r >> 44) as i32 - (1 << 19)) as f32 / (1 << 19) as f32;
                match r % 8 {
                    0 => c,
                    1 => c + (d * 4.0).round() / 4.0,
                    _ => c + d,
                }
            })
        }

        fn d(&mut self) -> f64 {
            let m = (self.next() >> 11) as f64 / (1u64 << 53) as f64 - 0.5;
            let r = self.next();
            match r % 8 {
                0 => (m * 16.0).round() / 16.0,
                1 => m * 1e-9,
                _ => m,
            }
        }
    }

    fn same(a: f64, b: f64) -> bool {
        a.to_bits() == b.to_bits() || (a.is_nan() && b.is_nan())
    }

    /// The gradient by the definition, every sum in `long double`.
    fn slow_grad(p: [P; 3]) -> FaceGrad {
        let (c, len, n) = exact::normal(p);
        let mut f = FaceGrad {
            n,
            g: [[[0.0; 3]; 3]; 3],
        };
        for (at, g) in f.g.iter_mut().enumerate() {
            let (src, other) = (p[(at + 2) % 3], p[(at + 1) % 3]);
            let b: D3 =
                std::array::from_fn(|k| (F80::from_f32(other[k]) - F80::from_f32(src[k])).to_f64());
            let gc = [[0.0, b[2], -b[1]], [-b[2], 0.0, b[0]], [b[1], -b[0], 0.0]];
            let gl: D3 = std::array::from_fn(|k| {
                scaled(
                    1.0 / len,
                    exact::sum(std::array::from_fn(|i| c[i] * gc[i][k])),
                )
            });
            for r in 0..3 {
                for k in 0..3 {
                    let t = exact::sum([c[r] * gl[k], 0.0, 0.0]);
                    g[r][k] = scaled(1.0 / len, gc[r][k]) - scaled(1.0 / (len * len), t);
                }
            }
        }
        f
    }

    /// The pairs of `double`s give the x87's stored numbers, near ties and cancellations included.
    #[test]
    fn the_pairs_give_the_x87s_numbers() {
        let mut r = Rng(0x2545_f491_4f6c_dd1d);
        for k in 0..300_000 {
            let p = [r.x(), r.x(), r.x()];
            let mut t = [p, r.near(p), r.near(p)];
            if k % 97 == 0 {
                t[2] = t[k % 2];
            }
            let (a, b) = (normal(t), exact::normal(t));
            assert!(
                (0..3).all(|k| same(a.0[k], b.0[k]) && same(a.2[k], b.2[k])) && same(a.1, b.1),
                "{t:?} {a:?} {b:?}"
            );
            assert!(same(length(t[0], t[1]), exact::length(t[0], t[1])), "{t:?}");
            let mut q = [r.d(), r.d(), r.d()];
            match k % 5 {
                // sums whose rest is about half a unit of the last bit
                0 => q[1] = q[0] * f64::EPSILON * 0.5,
                1 => q[1] = -q[0] + q[2] * 1e-3,
                2 => {
                    let u = f64::from_bits(q[0].to_bits() & (0x7ff << 52)) * f64::EPSILON;
                    (q[1], q[2]) = (u * 0.5, q[2] * u / 1024.0);
                }
                _ => {}
            }
            assert!(same(sum(q), exact::sum(q)), "{q:?}");
            let n = [r.d(), r.d(), r.d()];
            assert!(same(dot(q, n), exact::dot(q, n)), "{q:?} {n:?}");
            let (l, d) = (q[2].abs(), n[0] as f32);
            assert!(same(pull(n[1], l, d), exact::pull(n[1], l, d)));
        }
        for _ in 0..30_000 {
            let p = [r.x(), r.x(), r.x()];
            let t = [p, r.near(p), r.near(p)];
            let (a, b) = (face_grad(t), slow_grad(t));
            let flat = |f: &FaceGrad| -> Vec<f64> { f.g.concat().concat() };
            assert!(
                flat(&a)
                    .iter()
                    .zip(flat(&b))
                    .all(|(&x, y)| x == y || (x.is_nan() && y.is_nan())),
                "{t:?} {a:?} {b:?}"
            );
        }
    }
}
