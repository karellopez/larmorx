// SPDX-License-Identifier: Apache-2.0
//! The vertices sixteen side by side with the neighbours of their two rings, for the loops that every step repeats.
//!
//! The `k`-th neighbour of each of the sixteen stands in row `k`; a vertex with fewer has itself in the rows left, whose offset is 0, and a
//! number per vertex says how many rows are its own. The lists of places are read straight through, so the processor fetches ahead.

// (the lanes' loops go by the lanes' numbers: that is what the compiler makes one operation of)
#![allow(clippy::needless_range_loop)]

use larmorx_fs_surf::lanes::{LANES, Many, Number, Triple};
use larmorx_fs_surf::mesh::Order;
use larmorx_fs_surf::shape::{Four, Shape};
use larmorx_fs_surf::threads::{each, pieces};

/// The most neighbours a vertex of a pack may have; the few with more are worked on one by one.
pub(crate) const MOST: usize = 48;

/// Sixteen vertices, one after the other in the surface's list.
#[derive(Clone, Copy)]
pub(crate) struct Pack {
    /// The rows of the first ring, and of both.
    pub near_rows: u8,
    pub rows: u8,
    /// Where the rows start in the list of places.
    start: u32,
    /// Each vertex's own rows, in the first ring and in both; 0 for one that stays or is left out.
    pub near: [f32; LANES],
    pub both: [f32; LANES],
}

#[derive(Default)]
pub(crate) struct Packs {
    pub packs: Vec<Pack>,
    places: Vec<[u32; LANES]>,
    /// The free vertices left out: those of more than [`MOST`] neighbours.
    pub apart: Vec<u32>,
}

impl Packs {
    /// The free vertices of the surface.
    pub fn new(s: &Shape) -> Packs {
        const SOME: usize = 256 * LANES;
        let mut made: Vec<Packs> = Vec::new();
        made.resize_with(s.vertices().div_ceil(SOME), Packs::default);
        each(s.threads, pieces(&mut made, 1), |(k, to)| {
            to[0] = Packs::some(s, k * SOME..s.vertices().min((k + 1) * SOME));
        });
        let mut all = Packs {
            packs: Vec::with_capacity(s.vertices().div_ceil(LANES)),
            places: Vec::with_capacity(made.iter().map(|m| m.places.len()).sum()),
            apart: Vec::new(),
        };
        for m in made {
            let before = all.places.len() as u32;
            all.packs.extend(m.packs.iter().map(|p| Pack {
                start: p.start + before,
                ..*p
            }));
            all.places.extend_from_slice(&m.places);
            all.apart.extend_from_slice(&m.apart);
        }
        all
    }

    /// Those of some numbers, from a multiple of sixteen on.
    fn some(s: &Shape, some: std::ops::Range<usize>) -> Packs {
        let n = s.vertices();
        let mut packs = Packs {
            packs: Vec::with_capacity(some.len().div_ceil(LANES)),
            places: Vec::new(),
            apart: Vec::new(),
        };
        for first in some.step_by(LANES) {
            let mut pack = Pack {
                near_rows: 0,
                rows: 0,
                start: packs.places.len() as u32,
                near: [0.0; LANES],
                both: [0.0; LANES],
            };
            let mut rows = [0, 0];
            for l in 0..LANES.min(n - first) {
                let v = first + l;
                if s.is_ripped(v) {
                    continue;
                }
                let [near, both, _] = s.rings.counts(v).map(usize::from);
                let both = if s.hops < 2 { near } else { both };
                if both > MOST {
                    packs.apart.push(v as u32);
                    continue;
                }
                pack.near[l] = near as f32;
                pack.both[l] = both as f32;
                rows = [rows[0].max(near), rows[1].max(both)];
            }
            pack.near_rows = rows[0] as u8;
            pack.rows = rows[1] as u8;
            for r in 0..rows[1] {
                packs.places.push(std::array::from_fn(|l| {
                    let own = (first + l).min(n - 1);
                    if r < pack.both[l] as usize {
                        s.rings.within(own, 2)[r]
                    } else {
                        own as u32
                    }
                }));
            }
            packs.packs.push(pack);
        }
        packs
    }

    /// The free vertices with their first ring only, numbered by `order`: a vertex's neighbours then stand close to it in memory. `None`
    /// when one has more than [`MOST`].
    pub fn first_rings(s: &Shape, order: &Order) -> Option<Packs> {
        let n = s.vertices();
        let mut packs = Packs {
            packs: Vec::with_capacity(n.div_ceil(LANES)),
            places: Vec::with_capacity(n.div_ceil(LANES) * 8),
            apart: Vec::new(),
        };
        for (b, own) in order.old_of().chunks(LANES).enumerate() {
            let mut rings: [&[u32]; LANES] = [&[]; LANES];
            for (ring, &v) in rings.iter_mut().zip(own) {
                if !s.is_ripped(v as usize) {
                    *ring = s.rings.within(v as usize, 1);
                }
            }
            let rows = rings.iter().map(|r| r.len()).max().unwrap_or(0);
            if rows > MOST {
                return None;
            }
            let near = std::array::from_fn(|l| rings[l].len() as f32);
            packs.packs.push(Pack {
                near_rows: rows as u8,
                rows: rows as u8,
                start: packs.places.len() as u32,
                near,
                both: near,
            });
            for r in 0..rows {
                packs.places.push(std::array::from_fn(|l| {
                    let own = (b * LANES + l).min(n - 1) as u32;
                    rings[l].get(r).map_or(own, |&w| order.new_of()[w as usize])
                }));
            }
        }
        Some(packs)
    }

    /// The places of a pack's first `rows` rows.
    #[inline(always)]
    pub fn places(&self, pack: &Pack, rows: u8) -> &[[u32; LANES]] {
        &self.places[pack.start as usize..][..usize::from(rows)]
    }
}

/// Sixteen numbers, each by its own place.
#[inline(always)]
pub(crate) fn many(f: impl Fn(usize) -> f32) -> Many {
    let mut r = [0f32; LANES];
    for (l, r) in r.iter_mut().enumerate() {
        *r = f(l);
    }
    Many(r)
}

#[inline(always)]
pub(crate) fn dots(a: &Triple<Many>, b: &Triple<Many>) -> Many {
    a[0].mul(b[0]).add(a[1].mul(b[1])).add(a[2].mul(b[2]))
}

pub(crate) const ZERO: Many = Many([0.0; LANES]);

/// Fours of sixteen vertices, their four numbers side by side.
pub(crate) type Turned = [Many; 4];

/// The fours at sixteen places, turned.
#[inline(always)]
pub(crate) fn fetch(from: &[Four], places: &[u32; LANES]) -> Turned {
    let mut fours = [[0f32; 4]; LANES];
    for (to, &i) in fours.iter_mut().zip(places) {
        *to = from[i as usize];
    }
    turn(&fours)
}

/// Those of the sixteen vertices from `first` on; behind the last one the last again.
#[inline(always)]
pub(crate) fn fetch_own(from: &[Four], first: usize) -> Turned {
    match from[first..].first_chunk::<LANES>() {
        Some(fours) => turn(fours),
        None => turn(&std::array::from_fn(|l| {
            from[(first + l).min(from.len() - 1)]
        })),
    }
}

#[inline(always)]
fn turn(fours: &[Four; LANES]) -> Turned {
    let (mut x, mut y, mut z, mut w) = (ZERO, ZERO, ZERO, ZERO);
    for l in 0..LANES {
        x.0[l] = fours[l][0];
        y.0[l] = fours[l][1];
        z.0[l] = fours[l][2];
        w.0[l] = fours[l][3];
    }
    [x, y, z, w]
}
