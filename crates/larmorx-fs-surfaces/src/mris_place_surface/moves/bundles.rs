// SPDX-License-Identifier: Apache-2.0
//! Which faces may meet in a step: the pairs of faces that no plane across one of eleven directions keeps apart, but for those that share
//! a corner.
//!
//! The layout numbers the faces along a curve through space, so sixteen that follow each other lie together: a bundle, in a box of some
//! 4 mm. Sixteen bundles make a group with its box. Nothing is sorted and no table is filled for a step: every face's intervals are written where
//! they always stand, the boxes around them are taken anew, and what may meet is found from the groups down, sixteen comparisons at a time.
//! The three axes find the faces near each other; the eight directions between them tell most of these apart, the banks of a fold above
//! all, which lie beside each other in no box of the axes.

// (the lanes' loops go by the lanes' numbers: that is what the compiler makes one operation of)
#![allow(clippy::needless_range_loop)]

use larmorx_core::wide::{self, Kernel};
use larmorx_fs_surf::closeby::{Bounds, Pair};
use larmorx_fs_surf::crossing::{TINY, VERGE, is_tiny};
use larmorx_fs_surf::lanes::{LANES, Many, Number, Triple, cross, less};
use larmorx_fs_surf::threads::{each, pieces};

use super::{Spot, dot, gather, greater, lesser};

/// Sixteen intervals along each of `N` directions: their low ends and their high ones, in steps of 1 / 64 mm. (Half the memory of numbers with
/// a point, and it is the memory that a step waits for.) What is further out than 500 mm counts as being there.
type Along<const N: usize> = [[[i16; LANES]; 2]; N];

const NOTHING: [[i16; LANES]; 2] = [[i16::MAX; LANES], [i16::MIN; LANES]];

/// Steps to a millimetre.
const STEPS: f32 = 64.0;
const FAR: f32 = 500.0;

/// The step a place is nearest to. (The sum's last bits are the whole number: no conversion, which would be made one by one.)
#[inline(always)]
fn step(c: f32) -> i16 {
    (greater(lesser(c, FAR), -FAR) * STEPS + 12_582_912.0).to_bits() as i16
}

/// Half a step and more, mm: what an interval grows by so that its rounded ends hold it.
const HALF: f32 = 0.51 / STEPS;

/// The directions between the axes: four across the corners of a cube, four across its sides (the two that are left out would tell one pair in
/// twenty more apart, for a fifth more work).
const MORE: usize = 8;

/// How many pieces the groups are cut into for a thread to take.
const PIECE: usize = 4;

/// The faces' ways in one step.
#[derive(Default)]
pub(super) struct Bundles {
    /// By sixteen faces: along the axes, along the other directions, and the corners.
    axes: Vec<Along<3>>,
    more: Vec<Along<MORE>>,
    corner: Vec<[[u32; LANES]; 3]>,
    /// The boxes around the bundles, by sixteen, and those around the groups.
    boxes: Vec<Along<3>>,
    groups: Vec<Along<3>>,
    faces: usize,
}

/// What a step does to the faces, beside where they may go.
pub(super) struct Areas {
    /// The faces of nearly no area at the step's start.
    pub tiny: Vec<bool>,
    /// The faces that cannot lose their area in this step, whichever of their corners have moved.
    pub kept: Vec<bool>,
}

impl Bundles {
    /// Every face's intervals for a step of the vertices `spots`. A tiny face's are those of the box `whole` makes
    /// of its own: all that meets that has to do with it.
    pub fn renew(
        &mut self,
        faces: &[[u32; 3]],
        spots: &[Spot],
        whole: impl Fn(&[u32; 3], Bounds) -> Bounds + Sync,
        threads: usize,
    ) -> Areas {
        let n = faces.len().div_ceil(LANES);
        if self.corner.len() != n || self.faces != faces.len() {
            self.corner = vec![[[u32::MAX; LANES]; 3]; n];
            for (f, face) in faces.iter().enumerate() {
                for k in 0..3 {
                    self.corner[f / LANES][k][f % LANES] = face[k];
                }
            }
            self.axes = vec![[NOTHING; 3]; n];
            self.more = vec![[NOTHING; MORE]; n];
            self.boxes = vec![[NOTHING; 3]; n.div_ceil(LANES)];
            self.groups = vec![[NOTHING; 3]; n.div_ceil(LANES * LANES)];
            self.faces = faces.len();
        }
        let mut areas = Areas {
            tiny: vec![false; faces.len()],
            kept: vec![false; faces.len()],
        };
        const SOME: usize = LANES * LANES;
        let jobs = pieces(&mut self.axes, SOME)
            .into_iter()
            .zip(self.more.chunks_mut(SOME))
            .zip(self.boxes.chunks_mut(LANES))
            .zip(areas.tiny.chunks_mut(SOME * LANES))
            .zip(areas.kept.chunks_mut(SOME * LANES));
        each(
            threads,
            jobs.collect(),
            |(((((first, axes), more), boxes), tiny), kept)| {
                wide::run(Stretch {
                    faces: &faces[first * LANES..][..kept.len()],
                    spots,
                    axes,
                    more,
                    kept,
                });
                for (i, tiny) in tiny.iter_mut().enumerate() {
                    let f = first * LANES + i;
                    if !kept[i] && is_tiny(&faces[f].map(|v| spots[v as usize].place())) {
                        *tiny = true;
                        let (b, l) = (i / LANES, i % LANES);
                        let all = faces[f].map(|v| {
                            let Spot([p, q]) = &spots[v as usize];
                            Bounds {
                                low: [0, 1, 2].map(|k| p[k].min(q[k]) - q[3]),
                                high: [0, 1, 2].map(|k| p[k].max(q[k]) + q[3]),
                            }
                        });
                        let all = whole(&faces[f], all[0].and(&all[1]).and(&all[2]));
                        write(&mut axes[b], &mut more[b], l, &all);
                    }
                }
                for (b, bundle) in axes.iter().enumerate() {
                    let all = around(bundle);
                    for k in 0..3 {
                        boxes[b / LANES][k][0][b % LANES] = all.low[k];
                        boxes[b / LANES][k][1][b % LANES] = all.high[k];
                    }
                }
            },
        );
        for (g, bundles) in self.boxes.iter().enumerate() {
            let all = around(bundles);
            for k in 0..3 {
                self.groups[g / LANES][k][0][g % LANES] = all.low[k];
                self.groups[g / LANES][k][1][g % LANES] = all.high[k];
            }
        }
        areas
    }

    /// The box face `f` does not leave in this step.
    #[inline(always)]
    pub fn bounds(&self, f: usize) -> Bounds {
        let b = taken(&self.axes[f / LANES], f % LANES);
        let place = |c: i16| f32::from(c) / STEPS;
        Bounds {
            low: b.low.map(place),
            high: b.high.map(place),
        }
    }

    /// The faces whose boxes meet `b`.
    pub fn around(&self, b: &Bounds, each: &mut impl FnMut(u32)) {
        let b = Steps {
            low: b.low.map(|c| step(c - HALF)),
            high: b.high.map(|c| step(c + HALF)),
        };
        wide::run(Around { of: self, b, each });
    }

    /// Every pair that may meet, in pieces, each through `keep`, which adds to its last argument what it wants of them.
    pub fn pairs(
        &self,
        threads: usize,
        keep: impl Fn(&[Pair], &mut Vec<Pair>) + Sync,
    ) -> Vec<Vec<Pair>> {
        let mut found: Vec<Vec<Pair>> = Vec::new();
        found.resize_with(self.boxes.len().div_ceil(PIECE), Vec::new);
        each(threads, pieces(&mut found, 1), |(k, to)| {
            let mut pairs = Vec::new();
            wide::run(Near {
                of: self,
                groups: k * PIECE..self.boxes.len().min((k + 1) * PIECE),
                to: &mut pairs,
            });
            keep(&pairs, &mut to[0]);
        });
        found
    }
}

/// A box in steps.
#[derive(Clone, Copy)]
struct Steps {
    low: [i16; 3],
    high: [i16; 3],
}

/// The box around sixteen.
#[inline(always)]
fn around(all: &Along<3>) -> Steps {
    Steps {
        low: std::array::from_fn(|k| all[k][0].iter().fold(i16::MAX, |a, b| a.min(*b))),
        high: std::array::from_fn(|k| all[k][1].iter().fold(i16::MIN, |a, b| a.max(*b))),
    }
}

/// One of sixteen.
#[inline(always)]
fn taken(of: &Along<3>, l: usize) -> Steps {
    Steps {
        low: std::array::from_fn(|k| of[k][0][l]),
        high: std::array::from_fn(|k| of[k][1][l]),
    }
}

/// The eight directions' numbers of sixteen points.
#[inline(always)]
fn between([x, y, z]: &Triple<Many>) -> [Many; MORE] {
    let (a, b) = (x.add(*y), x.sub(*y));
    [
        a.add(*z),
        a.sub(*z),
        b.add(*z),
        b.sub(*z),
        x.add(*z),
        x.sub(*z),
        y.add(*z),
        y.sub(*z),
    ]
}

/// The intervals of sixteen faces along a direction of length `long`: around each corner's two ends, `aside` further where it may be turned aside,
/// and `room` more; none behind the first `count`.
#[inline(always)]
fn interval(
    ends: &[[Many; 2]; 3],
    aside: &[Many; 3],
    long: f32,
    room: f32,
    count: usize,
) -> [[i16; LANES]; 2] {
    let mut reach = [[f32::INFINITY; LANES], [f32::NEG_INFINITY; LANES]];
    for c in 0..3 {
        let ([p, q], more) = (&ends[c], &aside[c]);
        for l in 0..LANES {
            let far = more.0[l] * long + room;
            let least = lesser(p.0[l], q.0[l]) - far;
            let most = greater(p.0[l], q.0[l]) + far;
            reach[0][l] = lesser(least, reach[0][l]);
            reach[1][l] = greater(most, reach[1][l]);
        }
    }
    let mut out = NOTHING;
    for l in 0..LANES {
        out[0][l] = step(reach[0][l]);
        out[1][l] = step(reach[1][l]);
    }
    for l in count..LANES {
        (out[0][l], out[1][l]) = (i16::MAX, i16::MIN);
    }
    out
}

/// How much further a face is taken to reach along each direction: half of [`VERGE`] on that direction's scale, and what the sums' rounding
/// may be.
const ROOM: [f32; 3] = [
    VERGE / 2.0 + HALF,
    VERGE * 0.8661 + 1e-4 + HALF,
    VERGE * 0.7072 + 1e-4 + HALF,
];

/// Writes a box as one of sixteen.
fn write(axes: &mut Along<3>, more: &mut Along<MORE>, l: usize, b: &Bounds) {
    for k in 0..3 {
        axes[k][0][l] = step(b.low[k] - HALF);
        axes[k][1][l] = step(b.high[k] + HALF);
    }
    for (k, to) in more.iter_mut().enumerate() {
        // the ends of a sum are the sums of the ends
        let side = |high: bool| {
            let end = |k: usize, up: bool| if up { b.high[k] } else { b.low[k] };
            let signs: [[i8; 3]; MORE] = [
                [1, 1, 1],
                [1, 1, -1],
                [1, -1, 1],
                [1, -1, -1],
                [1, 0, 1],
                [1, 0, -1],
                [0, 1, 1],
                [0, 1, -1],
            ];
            let mut sum = 0f32;
            for (axis, sign) in signs[k].iter().enumerate() {
                match sign {
                    1 => sum += end(axis, high),
                    -1 => sum -= end(axis, !high),
                    _ => {}
                }
            }
            sum
        };
        to[0][l] = step(side(false) - HALF - 1e-3);
        to[1][l] = step(side(true) + HALF + 1e-3);
    }
}

/// How much longer a side may be with one of its corners moved than where both are or both are not, mm.
const SLACK: f32 = 0.7;

/// The intervals of some faces, and which of them keep their area.
struct Stretch<'a> {
    faces: &'a [[u32; 3]],
    spots: &'a [Spot],
    axes: &'a mut [Along<3>],
    more: &'a mut [Along<MORE>],
    kept: &'a mut [bool],
}

impl Kernel for Stretch<'_> {
    type Out = ();
    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        let jobs = self.faces.chunks(LANES).zip(self.kept.chunks_mut(LANES));
        for ((faces, kept), (axes, more)) in jobs.zip(self.axes.iter_mut().zip(self.more)) {
            let (at, end, aside) = gather::<3>(self.spots, faces.iter().copied());
            let count = faces.len();
            for k in 0..3 {
                let ends = [
                    [at[0][k], end[0][k]],
                    [at[1][k], end[1][k]],
                    [at[2][k], end[2][k]],
                ];
                axes[k] = interval(&ends, &aside, 1.0, ROOM[0], count);
            }
            let from = [between(&at[0]), between(&at[1]), between(&at[2])];
            let to = [between(&end[0]), between(&end[1]), between(&end[2])];
            for k in 0..MORE {
                let (long, room) = if k < 4 {
                    (1.7321, ROOM[1])
                } else {
                    (1.4143, ROOM[2])
                };
                let ends = [
                    [from[0][k], to[0][k]],
                    [from[1][k], to[1][k]],
                    [from[2][k], to[2][k]],
                ];
                more[k] = interval(&ends, &aside, long, room, count);
            }
            let mut least = [f32::INFINITY; LANES];
            for which in 0..8usize {
                let p = |c: usize| if (which >> c) & 1 == 1 { end[c] } else { at[c] };
                let n = cross(less(p(1), p(0)), less(p(2), p(0)));
                let square = dot(&n, &n);
                for l in 0..LANES {
                    least[l] = if square.0[l] < least[l] {
                        square.0[l]
                    } else {
                        least[l]
                    };
                }
            }
            // (a corner that may go anywhere within `aside` of its ways' ends changes the area by no more than that and the sides allow; with
            // room for the rounding of single precision, which is some 1e-7 of the sides' product)
            let sides = [
                less(at[1], at[0]),
                less(at[2], at[0]),
                less(end[1], end[0]),
                less(end[2], end[0]),
            ];
            let far = sides.map(|e| dot(&e, &e).0);
            let mut keeps = [false; LANES];
            for l in 0..LANES {
                let (one, two) = (far[0][l] + far[2][l], far[1][l] + far[3][l]);
                let any = 2.0 * greater(greater(aside[0].0[l], aside[1].0[l]), aside[2].0[l]);
                let less = any * (one.sqrt() + two.sqrt() + 2.0 * any + SLACK);
                let is = least[l].sqrt() - less > 1.05 * TINY as f32;
                keeps[l] = is & (one * two < 1e6);
            }
            kept.copy_from_slice(&keeps[..count]);
        }
    }
}

/// Which of sixteen boxes meet one, a byte each.
#[inline(always)]
fn meets<const N: usize>(low: &[i16; N], high: &[i16; N], all: &Along<N>) -> [u8; LANES] {
    let mut hit = [0u8; LANES];
    for l in 0..LANES {
        let mut is = true;
        for k in 0..N {
            is &= (all[k][0][l] <= high[k]) & (low[k] <= all[k][1][l]);
        }
        hit[l] = u8::from(is);
    }
    hit
}

/// The places of the bytes that are set.
#[inline(always)]
fn set(hit: [u8; LANES]) -> impl Iterator<Item = usize> {
    let mut bits = u128::from_le_bytes(hit);
    std::iter::from_fn(move || {
        (bits != 0).then(|| {
            let l = bits.trailing_zeros() as usize / 8;
            bits &= bits - 1;
            l
        })
    })
}

/// The faces around a box.
struct Around<'a, F> {
    of: &'a Bundles,
    b: Steps,
    each: &'a mut F,
}

impl<F: FnMut(u32)> Kernel for Around<'_, F> {
    type Out = ();
    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        let (of, Steps { low, high }) = (self.of, &self.b);
        for (h, groups) in of.groups.iter().enumerate() {
            for g in set(meets(low, high, groups)) {
                let g = h * LANES + g;
                for b in set(meets(low, high, &of.boxes[g])) {
                    let b = g * LANES + b;
                    for l in set(meets(low, high, &of.axes[b])) {
                        (self.each)((b * LANES + l) as u32);
                    }
                }
            }
        }
    }
}

/// The pairs whose first face is in some groups; the other's group is the same one or a later one.
struct Near<'a> {
    of: &'a Bundles,
    groups: std::ops::Range<usize>,
    to: &'a mut Vec<Pair>,
}

/// A face and the ones of a bundle its box meets, a byte each.
#[derive(Clone, Copy, Default)]
struct Pack {
    hit: [u8; LANES],
    face: u32,
    bundle: u32,
}

/// So many of these are gone through together. (Whether there is one at all is a toss of a coin, twice: they are written down without a branch.)
const PACKS: usize = 512;

impl Near<'_> {
    /// The faces of two bundles whose boxes meet, added to `packs`; gives how many there are now.
    #[inline(always)]
    fn of_two(
        &self,
        a: usize,
        b: usize,
        box_b: &Steps,
        packs: &mut [Pack; PACKS],
        n: usize,
    ) -> usize {
        let (first, second) = (&self.of.axes[a], &self.of.axes[b]);
        let mut n = n;
        for i in set(meets(&box_b.low, &box_b.high, first)) {
            let one = taken(first, i);
            let mut hit = meets(&one.low, &one.high, second);
            if a == b {
                // (each pair once)
                hit[..=i].fill(0);
            }
            packs[n % PACKS] = Pack {
                hit,
                face: (a * LANES + i) as u32,
                bundle: b as u32,
            };
            n += usize::from(u128::from_le_bytes(hit) != 0);
        }
        n
    }

    /// Of these the pairs that share no corner and that no other direction tells apart.
    #[inline(always)]
    fn told(&mut self, packs: &mut [Pack]) {
        let of = self.of;
        let mut n = 0;
        for k in 0..packs.len() {
            let mut pack = packs[k];
            let face = pack.face as usize;
            let (own, other) = (&of.corner[face / LANES], &of.corner[pack.bundle as usize]);
            let i = face % LANES;
            let [p, q, r] = [own[0][i], own[1][i], own[2][i]];
            for l in 0..LANES {
                let (x, y, z) = (other[0][l], other[1][l], other[2][l]);
                let shared = (x == p) | (x == q) | (x == r) | (y == p) | (y == q) | (y == r);
                pack.hit[l] &= u8::from(!(shared | (z == p) | (z == q) | (z == r)));
            }
            packs[n] = pack;
            n += usize::from(u128::from_le_bytes(pack.hit) != 0);
        }
        // (half of them are left)
        let packs = &mut packs[..n];
        let mut n = 0;
        for k in 0..packs.len() {
            let mut pack = packs[k];
            let (face, i) = (pack.face as usize, pack.face as usize % LANES);
            let own = &of.more[face / LANES];
            let (mut low, mut high) = ([0i16; MORE], [0i16; MORE]);
            for k in 0..MORE {
                low[k] = own[k][0][i];
                high[k] = own[k][1][i];
            }
            let near = meets(&low, &high, &of.more[pack.bundle as usize]);
            for l in 0..LANES {
                pack.hit[l] &= near[l];
            }
            packs[n] = pack;
            n += usize::from(u128::from_le_bytes(pack.hit) != 0);
        }
        for pack in &packs[..n] {
            for l in set(pack.hit) {
                self.to
                    .push([pack.face, pack.bundle * LANES as u32 + l as u32]);
            }
        }
    }
}

impl Kernel for Near<'_> {
    type Out = ();
    #[inline(always)]
    fn run<const BYTES: usize>(mut self) {
        let of = self.of;
        let mut packs = [Pack::default(); PACKS];
        let mut n = 0;
        for g in self.groups.clone() {
            let own = taken(&of.groups[g / LANES], g % LANES);
            for h in g / LANES..of.groups.len() {
                for other in set(meets(&own.low, &own.high, &of.groups[h])) {
                    let other = h * LANES + other;
                    if other < g {
                        continue;
                    }
                    let whole = taken(&of.groups[h], other % LANES);
                    for i in set(meets(&whole.low, &whole.high, &of.boxes[g])) {
                        let a = taken(&of.boxes[g], i);
                        for j in set(meets(&a.low, &a.high, &of.boxes[other])) {
                            if other > g || j >= i {
                                let b = taken(&of.boxes[other], j);
                                n = self.of_two(
                                    g * LANES + i,
                                    other * LANES + j,
                                    &b,
                                    &mut packs,
                                    n,
                                );
                                if n > PACKS - LANES {
                                    self.told(&mut packs[..n]);
                                    n = 0;
                                }
                            }
                        }
                    }
                }
            }
        }
        self.told(&mut packs[..n]);
    }
}
