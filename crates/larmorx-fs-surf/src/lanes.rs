// SPDX-License-Identifier: Apache-2.0
//! A face's formulas over one face or over sixteen: [`Number`] is a float with x86-64's NaNs written out ([`Single`]) or sixteen
//! side by side ([`Many`]), whose operations are short loops of a fixed length that the compiler turns into one instruction
//! each, in the widest vectors the processor has.

use larmorx_fs_core::sse;

/// The faces side by side.
pub const LANES: usize = 16;

/// A number of a formula.
pub trait Number: Copy {
    fn add(self, b: Self) -> Self;
    fn sub(self, b: Self) -> Self;
    fn mul(self, b: Self) -> Self;
    fn div(self, b: Self) -> Self;
    fn sqrt(self) -> Self;
    fn times(self, b: f32) -> Self;
    /// Itself where it is above 0, else 1.
    fn or_one(self) -> Self;
    /// 1 over it, or 1 where it is smaller than `FLT_EPSILON`.
    fn inverse(self) -> Self;
    /// Its sign turned over where `s` is below 0.
    fn turned(self, s: Self) -> Self;
}

/// One float, every NaN as x86-64 gives it.
#[derive(Clone, Copy)]
pub struct Single(pub f32);

impl Number for Single {
    fn add(self, b: Single) -> Single {
        Single(sse::add32(self.0, b.0))
    }
    fn sub(self, b: Single) -> Single {
        Single(sse::sub32(self.0, b.0))
    }
    fn mul(self, b: Single) -> Single {
        Single(sse::mul32(self.0, b.0))
    }
    fn div(self, b: Single) -> Single {
        Single(sse::div32(self.0, b.0))
    }
    fn sqrt(self) -> Single {
        Single(sse::sqrt32(self.0))
    }
    fn times(self, b: f32) -> Single {
        Single(sse::mul32(self.0, b))
    }
    fn or_one(self) -> Single {
        Single(if self.0 > 0.0 { self.0 } else { 1.0 })
    }
    fn inverse(self) -> Single {
        Single(if self.0.abs() < f32::EPSILON {
            1.0
        } else {
            sse::div32(1.0, self.0)
        })
    }
    fn turned(self, s: Single) -> Single {
        Single(if s.0 < 0.0 { -self.0 } else { self.0 })
    }
}

/// Sixteen floats.
#[derive(Clone, Copy)]
pub struct Many(pub [f32; LANES]);

/// One operation on each of the sixteen.
macro_rules! each_lane {
    ($a:expr, $($b:expr)?, |$x:ident $(, $y:ident)?| $e:expr) => {{
        let mut r = [0f32; LANES];
        for i in 0..LANES {
            let $x = $a.0[i];
            $(let $y = $b.0[i];)?
            r[i] = $e;
        }
        Many(r)
    }};
}

impl Number for Many {
    #[inline(always)]
    fn add(self, b: Many) -> Many {
        each_lane!(self, b, |x, y| x + y)
    }
    #[inline(always)]
    fn sub(self, b: Many) -> Many {
        each_lane!(self, b, |x, y| x - y)
    }
    #[inline(always)]
    fn mul(self, b: Many) -> Many {
        each_lane!(self, b, |x, y| x * y)
    }
    #[inline(always)]
    fn div(self, b: Many) -> Many {
        each_lane!(self, b, |x, y| x / y)
    }
    #[inline(always)]
    fn sqrt(self) -> Many {
        each_lane!(self, , |x| x.sqrt())
    }
    #[inline(always)]
    fn times(self, b: f32) -> Many {
        each_lane!(self, , |x| x * b)
    }
    #[inline(always)]
    fn or_one(self) -> Many {
        each_lane!(self, , |x| if x > 0.0 { x } else { 1.0 })
    }
    #[inline(always)]
    fn inverse(self) -> Many {
        each_lane!(self, , |x| 1.0 / if x.abs() < f32::EPSILON { 1.0 } else { x })
    }
    #[inline(always)]
    fn turned(self, s: Many) -> Many {
        each_lane!(self, s, |x, y| f32::from_bits(
            x.to_bits() ^ u32::from(y < 0.0) << 31
        ))
    }
}

/// Three numbers.
pub type Triple<N> = [N; 3];

#[inline(always)]
pub fn less<N: Number>(a: Triple<N>, b: Triple<N>) -> Triple<N> {
    [a[0].sub(b[0]), a[1].sub(b[1]), a[2].sub(b[2])]
}

/// §40's cross product of the edge that comes into a corner and the one that goes out.
#[inline(always)]
pub fn cross<N: Number>(a: Triple<N>, b: Triple<N>) -> Triple<N> {
    [
        a[1].mul(b[2]).sub(b[1].mul(a[2])),
        b[0].mul(a[2]).sub(a[0].mul(b[2])),
        a[0].mul(b[1]).sub(b[0].mul(a[1])),
    ]
}

/// A vector's length, its squares added in order.
#[inline(always)]
pub fn length<N: Number>(v: Triple<N>) -> N {
    v[0].mul(v[0])
        .add(v[1].mul(v[1]))
        .add(v[2].mul(v[2]))
        .sqrt()
}

/// `v` divided by its length where that is above 0 (by 1 where it is not: one path for all sixteen).
#[inline(always)]
pub fn unit<N: Number>(v: Triple<N>) -> Triple<N> {
    let by = length(v).or_one();
    [v[0].div(by), v[1].div(by), v[2].div(by)]
}

/// The axes of the planes across sixteen unit vectors (§94), numbers only: none of a NaN's bits.
#[inline(always)]
pub fn tangents(n: Triple<Many>) -> [Triple<Many>; 2] {
    let square = |v: &Triple<Many>| [v[0].mul(v[0]), v[1].mul(v[1]), v[2].mul(v[2])];
    let first = cross(n, [n[1], n[2], n[0]]);
    let [x, y, z] = square(&first);
    let short = x.add(y).add(z).sqrt();
    let minus = {
        let mut r = n[2];
        for c in &mut r.0 {
            *c = -*c;
        }
        r
    };
    let second = cross(n, [n[1], minus, n[0]]);
    let mut e1 = first;
    for (e, s) in e1.iter_mut().zip(&second) {
        for i in 0..LANES {
            e.0[i] = if short.0[i] < 0.001 { s.0[i] } else { e.0[i] };
        }
    }
    let e2 = cross(n, e1);
    let unit = |v: Triple<Many>| {
        let [x, y, z] = square(&v);
        let by = y.add(x).add(z).sqrt().inverse();
        [v[0].mul(by), v[1].mul(by), v[2].mul(by)]
    };
    [unit(e1), unit(e2)]
}

/// A face's three edges, each from a corner to the next.
#[inline(always)]
fn edges<N: Number>(p: [Triple<N>; 3]) -> [Triple<N>; 3] {
    [less(p[1], p[0]), less(p[2], p[1]), less(p[0], p[2])]
}

/// The unit normals at a face's three corners: at each, of the edge that comes in and the one that goes out.
#[inline(always)]
pub(crate) fn corner_normals<N: Number>(p: [Triple<N>; 3]) -> [Triple<N>; 3] {
    normals(edges(p))
}

#[inline(always)]
fn normals<N: Number>([a, b, c]: [Triple<N>; 3]) -> [Triple<N>; 3] {
    let (a, b, c) = (unit(a), unit(b), unit(c));
    [unit(cross(c, a)), unit(cross(a, b)), unit(cross(b, c))]
}

/// A face's three corners: each one's unit normal and, beside it, its area.
#[inline(always)]
pub(crate) fn corners<N: Number>(p: [Triple<N>; 3]) -> [[N; 4]; 3] {
    let e = edges(p);
    let [a, b, c] = e;
    let n = normals(e);
    // (half of it: the same number as divided by 2)
    let area = |a: Triple<N>, b: Triple<N>| length(cross(a, b)).times(0.5);
    let beside = |n: Triple<N>, area: N| [n[0], n[1], n[2], area];
    [
        beside(n[0], area(c, a)),
        beside(n[1], area(a, b)),
        beside(n[2], area(b, c)),
    ]
}

/// A face's unit normal and, beside it, its area (§41), both turned over where the normal points inwards seen from the origin
/// (§42) when `SIGNED`.
#[inline(always)]
pub(crate) fn face<N: Number, const SIGNED: bool>(p: [Triple<N>; 3]) -> [N; 4] {
    let (a, b) = (less(p[1], p[0]), less(p[2], p[0]));
    let n = [
        b[2].mul(a[1]).sub(a[2].mul(b[1])),
        a[2].mul(b[0]).sub(a[0].mul(b[2])),
        a[0].mul(b[1]).sub(a[1].mul(b[0])),
    ];
    let [x, y, z] = [n[0].mul(n[0]), n[1].mul(n[1]), n[2].mul(n[2])];
    let area = z.add(x.add(y)).sqrt().times(0.5);
    let by = y.add(x).add(z).sqrt().inverse();
    let f = [n[0].mul(by), n[1].mul(by), by.mul(n[2]), area];
    if !SIGNED {
        return f;
    }
    let s = outwards(p, f);
    [
        f[0].turned(s),
        f[1].turned(s),
        f[2].turned(s),
        f[3].turned(s),
    ]
}

/// Below 0 where a face's normal points inwards (§42).
#[inline(always)]
pub(crate) fn outwards<N: Number>(p: [Triple<N>; 3], n: [N; 4]) -> N {
    let along = |k: usize| p[0][k].add(p[1][k]).add(p[2][k]).mul(n[k]);
    along(0).add(along(1)).add(along(2))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The sixteen side by side give what one gives.
    #[test]
    fn many_are_singles() {
        let v = |k: usize, i: usize| ((k * 7919 + i * 104_729) % 1000) as f32 / 37.0 - 13.0;
        let p: [[Many; 3]; 3] = std::array::from_fn(|c| {
            std::array::from_fn(|a| Many(std::array::from_fn(|i| v(3 * c + a, i))))
        });
        let (many, faces) = (corners(p), face::<Many, true>(p));
        for i in 0..LANES {
            let q = p.map(|c| c.map(|a| Single(a.0[i])));
            for (a, b) in many.iter().flatten().zip(corners(q).iter().flatten()) {
                assert_eq!(a.0[i].to_bits(), b.0.to_bits());
            }
            for (a, b) in faces.iter().zip(face::<Single, true>(q)) {
                assert_eq!(a.0[i].to_bits(), b.0.to_bits());
            }
        }
    }
}
