// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The x87 `long double` numbers of `utils/surfgrad.cpp` in pairs of `double`s (relay 80 of track
//! D, for the edges' forces; moved here in relay 81, for the faces' normals and the edges'
//! metric): each number FreeSurfer computes in `long double` and stores as a `double` is computed
//! in two `double`s, which hold more bits than the x87's 64, and given when the x87's roundings
//! cannot change the `double` it is stored in; `None` for the few that lie too near the middle
//! between two `double`s and for everything out of the ordinary (numbers that are not finite or
//! very small, a length of 0): the caller then computes them operation by operation ([`exact`]).

use larmorx_core::x87::F80;

type P = [f32; 3];
type D3 = [f64; 3];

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

    /// [`length`] and the unit vector from `p` to `q`, stored (zero for a length of 0).
    #[must_use]
    pub fn unit(p: P, q: P) -> (f64, D3) {
        let w: [F80; 3] = std::array::from_fn(|k| {
            F80::from_f64(f64::from(q[k])) - F80::from_f64(f64::from(p[k]))
        });
        let l = w.iter().fold(F80::ZERO, |l, &x| l + x * x).sqrt();
        if l == F80::ZERO {
            return (0.0, [0.0; 3]);
        }
        (l.to_f64(), w.map(|x| (x / l).to_f64()))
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
}

/// The unit of the last of the x87's 64 bits, relative.
pub const E64: f64 = 1.0 / (1u128 << 64) as f64;

/// `a + b` and what the rounding left out.
#[inline]
#[must_use]
pub fn two_sum(a: f64, b: f64) -> (f64, f64) {
    let s = a + b;
    let t = s - a;
    (s, (a - (s - t)) + (b - t))
}

/// `a b` and what the rounding left out (neither near the ends of the range).
#[inline]
#[must_use]
pub fn two_prod(a: f64, b: f64) -> (f64, f64) {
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
#[must_use]
pub fn sure(h: f64, l: f64, slack: f64) -> Option<f64> {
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

/// The length `SurfGradUnitVector` returns, stored, where the pairs are sure of it: the root's five
/// roundings are under 4 units of the x87's last bit.
#[inline]
#[must_use]
pub fn try_length(p: P, q: P) -> Option<f64> {
    let (h, l) = root(shorts(q, p)?);
    sure(h, l, 4.0 * E64 * h)
}

/// The length and the unit vector from `p` to `q` (`SurfGradUnitVector`), stored, where the pairs
/// are sure of them.
#[inline]
#[must_use]
pub fn try_unit(p: P, q: P) -> Option<(f64, D3)> {
    let mut w = shorts(q, p)?;
    let root = root(w);
    let len = sure(root.0, root.1, 4.0 * E64 * root.0)?;
    over(&mut w, root)?;
    Some((len, w))
}

/// `x / root` for each number of `n`, stored.
#[inline]
fn over(n: &mut D3, (h, l): (f64, f64)) -> Option<()> {
    for x in n {
        if *x != 0.0 {
            let q = *x / h;
            let (m, e) = two_prod(q, h);
            *x = sure(q, ((*x - m) - e - q * l) / h, 6.0 * E64 * q.abs())?;
        }
    }
    Some(())
}

/// `MRISfaceNormalFace`'s numbers ([`exact::normal`]) where the pairs are sure of them.
#[inline]
#[must_use]
pub fn try_normal(p: [P; 3]) -> Option<(D3, f64, D3)> {
    let (a, b) = (shorts(p[1], p[0])?, shorts(p[2], p[1])?);
    let mut c = [0.0; 3];
    for (k, (i, j)) in [(1, 2), (2, 0), (0, 1)].into_iter().enumerate() {
        let (d, e) = two_sum(a[i] * b[j], -(a[j] * b[i]));
        if e != 0.0 || (d != 0.0 && d.abs() < 1e-60) {
            return None;
        }
        c[k] = d;
    }
    let root = root(c);
    let len = sure(root.0, root.1, 4.0 * E64 * root.0)?;
    let mut n = c;
    over(&mut n, root)?;
    Some((c, len, n))
}

/// `DVectorDot` of two normals, stored, where the pairs are sure of it.
#[inline]
#[must_use]
pub fn try_dot(a: D3, b: D3) -> Option<f64> {
    let (p, q, r) = (
        two_prod(a[0], b[0]),
        two_prod(a[1], b[1]),
        two_prod(a[2], b[2]),
    );
    let (s, e) = two_sum(p.0, q.0);
    let (t, f) = two_sum(s, r.0);
    let all = p.0.abs() + q.0.abs() + r.0.abs();
    sure(t, e + f + (p.1 + q.1 + r.1), 6.0 * E64 * all)
}

/// Three `double`s summed in `long double`, stored, where the pairs are sure of it.
#[inline]
#[must_use]
pub fn try_sum(p: D3) -> Option<f64> {
    let (s, e) = two_sum(p[0], p[1]);
    let (t, f) = two_sum(s, p[2]);
    sure(t, e + f, 2.0 * E64 * (s.abs() + t.abs()))
}

#[cfg(test)]
mod tests {
    use super::*;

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

    /// The pairs of `double`s give the x87's stored numbers, near ties and cancellations included,
    /// and give most of them.
    #[test]
    fn the_pairs_give_the_x87s_numbers() {
        let mut r = Rng(0x2545_f491_4f6c_dd1d);
        let mut given = [0usize; 5];
        for k in 0..300_000 {
            let p = [r.x(), r.x(), r.x()];
            let mut t = [p, r.near(p), r.near(p)];
            if k % 97 == 0 {
                t[2] = t[k % 2];
            }
            if let Some(a) = try_normal(t) {
                let b = exact::normal(t);
                assert!(
                    (0..3).all(|k| same(a.0[k], b.0[k]) && same(a.2[k], b.2[k])) && same(a.1, b.1),
                    "{t:?} {a:?} {b:?}"
                );
                given[0] += 1;
            }
            if let Some(a) = try_length(t[0], t[1]) {
                assert!(same(a, exact::length(t[0], t[1])), "{t:?}");
                given[1] += 1;
            }
            if let Some(a) = try_unit(t[0], t[1]) {
                let b = exact::unit(t[0], t[1]);
                assert!(
                    same(a.0, b.0) && (0..3).all(|k| same(a.1[k], b.1[k])),
                    "{t:?} {a:?} {b:?}"
                );
                given[2] += 1;
            }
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
            if let Some(a) = try_sum(q) {
                assert!(same(a, exact::sum(q)), "{q:?}");
                given[3] += 1;
            }
            let n = [r.d(), r.d(), r.d()];
            if let Some(a) = try_dot(q, n) {
                assert!(same(a, exact::dot(q, n)), "{q:?} {n:?}");
                given[4] += 1;
            }
        }
        assert!(given.iter().all(|&n| n > 200_000), "{given:?}");
    }
}
