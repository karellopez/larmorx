// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! Which pairs of a moved vertex's faces and the faces near it need `tri_tri_intersect`, all pairs at
//! once in the widest vectors the processor has (relay 7 of track G, speed; larmorx's own
//! arrangement): the questions of [`larmorx_freesurfer_surf::nearfaces::Batch`], with its margins,
//! for the time step ([`crate::asynch`]). A pair is dropped when the two share a corner, when their
//! boxes share no voxel, or when one of the two lies for certain on one side of the other's plane
//! (the routine then says no at its first or second question). The copies for the different
//! processors give the same bits ([`larmorx_core::wide`]), and a pair kept is looked at exactly, so
//! nothing here decides an answer.

// The loops over lanes index several columns at once.
#![allow(clippy::needless_range_loop)]

use larmorx_core::wide::{self, Kernel};
use larmorx_freesurfer_surf::nearfaces::{Item, LANES, VoxBox};

type P = [f32; 3];

/// Lanes taken together, in every copy; [`LANES`] is a multiple.
const STEP: usize = 16;
/// The corners of a fan told apart, at most: a fan with more is looked at pair by pair.
const RIM: usize = 31;

/// A face of the moved vertex: its corners, the places they are at with the vertex moved, its
/// voxels.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Side {
    pub fno: u32,
    pub corners: [u32; 3],
    pub p: [P; 3],
    pub vox: VoxBox,
}

/// Near faces in columns (none of them has the vertex itself).
#[derive(Debug)]
pub(crate) struct Lanes {
    pub n: usize,
    pub item: [Item; LANES],
    corner: [[u32; LANES]; 3],
    /// Their corners' places less the vertex's new one.
    p: [[f32; LANES]; 9],
}

impl Default for Lanes {
    fn default() -> Lanes {
        Lanes {
            n: 0,
            item: [Item::default(); LANES],
            corner: [[0; LANES]; 3],
            p: [[0.0; LANES]; 9],
        }
    }
}

impl Lanes {
    #[inline]
    pub fn put(&mut self, g: Item, corners: [u32; 3], p: [P; 3], o: P) {
        let i = self.n % LANES;
        self.item[i] = g;
        for c in 0..3 {
            self.corner[c][i] = corners[c];
            for k in 0..3 {
                self.p[3 * c + k][i] = p[c][k] - o[k];
            }
        }
        self.n = i + 1;
    }

    /// For each face of `sides`, the fan of `me` moved to `new`, the faces here that must be looked
    /// at with it: a bit each, into `rest`. `reach`: the farthest a corner of either can be from
    /// `new` along an axis, for the margins; `None`: the planes are not looked at.
    pub fn rest(&self, me: u32, sides: &[Side], new: P, reach: Option<f32>, rest: &mut Vec<u64>) {
        rest.clear();
        wide::run(Rest {
            l: self,
            me,
            sides,
            new,
            reach,
            rest,
        });
    }
}

struct Rest<'a> {
    l: &'a Lanes,
    me: u32,
    sides: &'a [Side],
    new: P,
    reach: Option<f32>,
    rest: &'a mut Vec<u64>,
}

#[inline(always)]
fn less(a: P, b: P) -> P {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

/// `STEP` lanes of a column from `at` on.
#[inline(always)]
fn block<T>(c: &[T; LANES], at: usize) -> &[T; STEP] {
    &c.as_chunks::<STEP>().0[at]
}

impl Kernel for Rest<'_> {
    type Out = ();

    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        let l = self.l;
        let blocks = l.n.min(LANES).div_ceil(STEP);
        // the fan's other corners, once each, and which two each side has
        let mut rim = [0u32; RIM];
        let mut place = [[0f32; 3]; RIM];
        let mut corners = 0;
        let mut of = [0u32; 32];
        let mut told = self.reach.is_some() && self.sides.len() <= of.len();
        for (f, of) in self.sides.iter().zip(&mut of) {
            *of = 1;
            for (&c, &p) in f.corners.iter().zip(&f.p) {
                if c == self.me {
                    continue;
                }
                let i = (0..corners).find(|&i| rim[i] == c).unwrap_or(corners);
                if i == RIM {
                    told = false;
                    break;
                }
                if i == corners {
                    (rim[i], place[i]) = (c, less(p, self.new));
                    corners += 1;
                }
                *of |= 2 << i;
            }
        }
        // which corners of the fan lie surely above (below) each near face's plane: bit 0 the vertex,
        // which is the origin here
        let mut above = [0u32; LANES];
        let mut below = [0u32; LANES];
        if let Some(reach) = self.reach.filter(|_| told) {
            for b in 0..blocks {
                let p: [&[f32; STEP]; 9] = std::array::from_fn(|k| block(&l.p[k], b));
                let mut n = [[0f32; STEP]; 4];
                let mut m = [0f32; STEP];
                for i in 0..STEP {
                    let (a0, a1, a2) = (p[3][i] - p[0][i], p[4][i] - p[1][i], p[5][i] - p[2][i]);
                    let (b0, b1, b2) = (p[6][i] - p[0][i], p[7][i] - p[1][i], p[8][i] - p[2][i]);
                    let n0 = a1 * b2 - a2 * b1;
                    let n1 = a2 * b0 - a0 * b2;
                    let n2 = a0 * b1 - a1 * b0;
                    (n[0][i], n[1][i], n[2][i]) = (n0, n1, n2);
                    n[3][i] = -(n0 * p[0][i] + n1 * p[1][i] + n2 * p[2][i]);
                    let e2 = (a0 * a0 + a1 * a1 + a2 * a2) + (b0 * b0 + b1 * b1 + b2 * b2);
                    m[i] = 1e-5 * e2 * reach + 2e-6;
                }
                let (above, below) = (
                    &mut above.as_chunks_mut::<STEP>().0[b],
                    &mut below.as_chunks_mut::<STEP>().0[b],
                );
                for i in 0..STEP {
                    above[i] = u32::from(n[3][i] > m[i]);
                    below[i] = u32::from(n[3][i] < -m[i]);
                }
                for (c, v) in place[..corners].iter().enumerate() {
                    for i in 0..STEP {
                        let h = n[0][i] * v[0] + n[1][i] * v[1] + n[2][i] * v[2] + n[3][i];
                        above[i] |= u32::from(h > m[i]) << (c + 1);
                        below[i] |= u32::from(h < -m[i]) << (c + 1);
                    }
                }
            }
        }
        for (j, f) in self.sides.iter().enumerate() {
            let mut shared = [u32::MAX; 2];
            for (s, c) in shared
                .iter_mut()
                .zip(f.corners.into_iter().filter(|&c| c != self.me))
            {
                *s = c;
            }
            // the side's own plane, as the near faces' ([`Batch::one_side_for_certain`]'s)
            let v = f.p.map(|p| less(p, self.new));
            let (e1, e2) = (less(f.p[1], f.p[0]), less(f.p[2], f.p[0]));
            let n = [
                e1[1] * e2[2] - e1[2] * e2[1],
                e1[2] * e2[0] - e1[0] * e2[2],
                e1[0] * e2[1] - e1[1] * e2[0],
            ];
            let d = -(n[0] * v[0][0] + n[1] * v[0][1] + n[2] * v[0][2]);
            let e = e1.iter().chain(&e2).fold(0f32, |m, x| m.max(x.abs()));
            // (without planes no height is above the margin)
            let m = self
                .reach
                .map_or(f32::INFINITY, |reach| 1e-5 * e * e * reach + 2e-6);
            // (a bit no corner has: nothing is told by the near faces' planes)
            let need = if told { of[j] } else { 1 << 31 };
            let mut rest = 0u64;
            for b in 0..blocks {
                let p: [&[f32; STEP]; 9] = std::array::from_fn(|k| block(&l.p[k], b));
                let c: [&[u32; STEP]; 3] = std::array::from_fn(|k| block(&l.corner[k], b));
                let (above, below) = (block(&above, b), block(&below, b));
                let item = block(&l.item, b);
                let mut out = [0u32; STEP];
                for i in 0..STEP {
                    let at =
                        |k: usize| n[0] * p[k][i] + n[1] * p[k + 1][i] + n[2] * p[k + 2][i] + d;
                    let (x, y, z) = (at(0), at(3), at(6));
                    let one = ((x > m) & (y > m) & (z > m)) | ((x < -m) & (y < -m) & (z < -m));
                    let other = (above[i] & need == need) | (below[i] & need == need);
                    let mut mine = false;
                    for s in shared {
                        mine |= (c[0][i] == s) | (c[1][i] == s) | (c[2][i] == s);
                    }
                    out[i] = u32::from(one | other | mine);
                }
                for i in 0..STEP {
                    out[i] |= u32::from(!f.vox.touches(&item[i].0));
                }
                let mut bits = 0u64;
                for i in 0..STEP {
                    bits |= u64::from(out[i] == 0) << i;
                }
                rest |= bits << (b * STEP);
            }
            // (the lanes past the last face hold another batch's)
            self.rest
                .push(rest & u64::MAX.checked_shr(64 - l.n as u32).unwrap_or(0));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use larmorx_freesurfer_surf::nearfaces::{Batch, box_of, vox_box};

    /// Marsaglia's xorshift: numbers of -1 to 1.
    struct Draw(u64);

    impl Draw {
        fn next(&mut self) -> f32 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            (self.0 >> 40) as f32 / (1u64 << 23) as f32 - 1.0
        }

        fn point(&mut self, o: P, r: f32) -> P {
            o.map(|x| x + r * self.next())
        }
    }

    /// The pairs kept are [`Batch`]'s, in every copy: fans of 3 to 40 faces, near faces about and
    /// through them, some with their corners, 1 to 64 at a time.
    #[test]
    fn the_pairs_kept_are_the_batch_s() {
        let mut r = Draw(0x2545_f491_4f6c_dd1d);
        let mut kept = 0u32;
        for round in 0..400usize {
            let new = r.point([20.0, -35.0, 11.0], 30.0);
            let k = 3 + round % 38;
            let flat = if round % 3 == 0 { 0.001 } else { 0.4 };
            let rim: Vec<P> = (0..k)
                .map(|_| {
                    let d = [r.next(), r.next(), flat * r.next()];
                    [new[0] + d[0], new[1] + d[1], new[2] + d[2]]
                })
                .collect();
            let sides: Vec<Side> = (0..k)
                .map(|i| {
                    let j = (i + 1) % k;
                    let (a, b) = (10 + i as u32, 10 + j as u32);
                    let p = [new, rim[i], rim[j]];
                    let (lo, hi) = box_of(p);
                    let at = i % 3;
                    let (mut corners, mut p) = ([7, a, b], p);
                    corners.rotate_right(at);
                    p.rotate_right(at);
                    Side {
                        fno: i as u32,
                        corners,
                        p,
                        vox: vox_box(lo, hi),
                    }
                })
                .collect();
            let (mut l, mut b) = (Lanes::default(), Box::<Batch>::default());
            let n = 1 + round % LANES;
            for g in 0..n {
                let o = r.point(new, 1.5);
                let mut p = [r.point(o, 0.7), r.point(o, 0.7), r.point(o, 0.7)];
                if round % 3 == 0 {
                    p = p.map(|p| [p[0], p[1], new[2] + 0.001 * r.next()]);
                }
                let mut corners = [100 + 3 * g as u32, 101 + 3 * g as u32, 102 + 3 * g as u32];
                if g % 7 == 3 {
                    corners[g % 3] = 10 + (g % k) as u32;
                    p[g % 3] = rim[g % k];
                }
                let (lo, hi) = box_of(p);
                let item = Item::new(vox_box(lo, hi), g as u32);
                l.put(item, corners, p, new);
                b.put(item, corners, p, new);
            }
            for reach in [Some(20.0), None] {
                if let Some(reach) = reach {
                    b.planes(reach);
                }
                let mut want = Vec::new();
                for f in &sides {
                    let shared: Vec<u32> = f.corners.into_iter().filter(|&c| c != 7).collect();
                    b.cannot_meet(&shared, &f.vox);
                    if let Some(reach) = reach {
                        b.one_side_for_certain(&f.p, new, reach);
                    }
                    let bits = (0..n).filter(|&i| b.out[i] == 0);
                    want.push(bits.fold(0u64, |w, i| w | 1 << i));
                }
                // (past 31 corners the near faces' planes are not asked: more pairs are kept)
                let all = k <= RIM || reach.is_none();
                for w in wide::widths() {
                    let mut got = Vec::new();
                    let me = 7;
                    wide::run_at(
                        w,
                        Rest {
                            l: &l,
                            me,
                            sides: &sides,
                            new,
                            reach,
                            rest: &mut got,
                        },
                    );
                    if all {
                        assert_eq!(got, want, "round {round}, {w:?}, {reach:?}");
                    } else {
                        assert!(got.iter().zip(&want).all(|(g, w)| g & w == *w));
                    }
                }
                kept += want.iter().map(|w| w.count_ones()).sum::<u32>();
            }
        }
        assert!(kept > 1000, "{kept} pairs");
    }
}
