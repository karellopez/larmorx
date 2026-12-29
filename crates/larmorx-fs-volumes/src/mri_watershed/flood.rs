// SPDX-License-Identifier: Apache-2.0
//! The flooding of the head from its brightest voxel down (`specs/mri_watershed.md` §3.5).
//!
//! Every voxel asks its six neighbours for their basins, in an order that jumps through the whole volume at every value: the
//! memory decides how long that takes. So the labels lie in small bricks ([`Bricks`]), a voxel's neighbours mostly in the
//! same piece of memory as the voxel, and a voxel comes with a bit for each neighbour that is flooded before it: the others
//! have no basin yet and are not asked. What a neighbour's basin went into is written back beside it for the next one.

use larmorx_core::pages;
use rayon::prelude::*;

use super::Size;
use super::basins::{Basin, MAIN, NONE};
use crate::segmentation::parallel;

/// A volume's side.
const SIDE: usize = 256;
/// The columns, rows and slices that are flooded.
const INNER: std::ops::Range<usize> = 2..SIDE - 2;
/// The bits of a place that hold a voxel's column, row and slice: 4 x 2 x 2 voxels to a line of memory, 8 x 8 x 8 beside
/// each other.
const BITS: [[u32; 8]; 3] = [
    [0, 1, 4, 9, 12, 13, 14, 15],
    [2, 5, 6, 10, 16, 17, 18, 19],
    [3, 7, 8, 11, 20, 21, 22, 23],
];
const PLACE: u32 = (1 << 24) - 1;
/// The bits of an axis.
const OF: [u32; 3] = {
    let mut of = [0; 3];
    let mut k = 0;
    while k < 24 {
        of[k / 8] |= 1 << BITS[k / 8][k % 8];
        k += 1;
    }
    of
};
/// So many voxels are looked at together first, so that the memory brings what they need at once.
const TOGETHER: usize = 48;
/// So many slices are ordered at once.
const SLICES: usize = 16;

/// Where the voxels lie.
struct Bricks([[u32; SIDE]; 3]);

impl Bricks {
    fn new() -> Bricks {
        Bricks(BITS.map(|bits| {
            std::array::from_fn(|v| {
                let bit = |(k, to): (usize, &u32)| (v as u32 >> k & 1) << to;
                bits.iter().enumerate().map(bit).sum()
            })
        }))
    }

    fn row(&self, y: usize, z: usize) -> u32 {
        self.0[1][y] + self.0[2][z]
    }

    /// The place of a voxel by its number in the volume.
    fn place(&self, k: usize) -> usize {
        (self.0[0][k % SIDE] + self.row(k / SIDE % SIDE, k / (SIDE * SIDE))) as usize
    }
}

/// The voxel's number in the volume.
fn number(place: u32) -> u32 {
    let mut k = 0;
    for (axis, bits) in BITS.iter().enumerate() {
        for (j, from) in bits.iter().enumerate() {
            k |= (place >> from & 1) << (8 * axis + j);
        }
    }
    k
}

/// The neighbour of a place; `s`: slice before and behind, row before and behind, column before and behind, the order in
/// which the first of equally deep basins counts.
#[inline(always)]
fn beside(place: u32, s: u32) -> usize {
    let of = OF[2 - (s as usize / 2) % 3];
    let next = if s & 1 == 0 {
        (place & of).wrapping_sub(1)
    } else {
        (place | !of).wrapping_add(1)
    };
    ((next & of) | (place & !of) & PLACE) as usize
}

/// The basin that `k` went into; the way there shortened.
#[inline(always)]
fn top(up: &mut [u32], mut k: u32) -> u32 {
    loop {
        let next = up[k as usize];
        if next == k {
            return k;
        }
        let far = up[next as usize];
        up[k as usize] = far;
        k = far;
    }
}

/// Some slices' voxels, the brightest first, those of a value as they lie in the volume: a place and the bits of the
/// neighbours flooded before.
struct Piece {
    voxels: Vec<u32>,
    /// Where each value's begin; those of the next lower one begin where they end.
    first: [usize; 256],
}

fn ordered(v: &[u8], bricks: &Bricks, slices: std::ops::Range<usize>, brightest: usize) -> Piece {
    let rows = || {
        let of = |z| INNER.map(move |y| (y, z));
        slices.clone().filter(|z| INNER.contains(z)).flat_map(of)
    };
    let row_at = |y: usize, z: usize| (y + SIDE * z) * SIDE;
    let mut counts = [0usize; 256];
    for (y, z) in rows() {
        for &v in &v[row_at(y, z)..][INNER] {
            counts[usize::from(v)] += 1;
        }
    }
    let mut first = [0; 256];
    for k in (1..brightest).rev() {
        first[k - 1] = first[k] + counts[k];
    }
    let mut next = first;
    let mut voxels: Vec<u32> = pages::zeros(first[0]);
    let mut row = [0u32; SIDE - 4];
    for (y, z) in rows() {
        let at = row_at(y, z);
        let line =
            |from: usize| -> &[u8; SIDE - 4] { v[from + 2..][..SIDE - 4].try_into().unwrap() };
        let own = line(at);
        let around = [
            line(at - SIDE * SIDE),
            line(at + SIDE * SIDE),
            line(at - SIDE),
            line(at + SIDE),
            line(at - 1),
            line(at + 1),
        ];
        let place = bricks.row(y, z);
        for (x, to) in row.iter_mut().enumerate() {
            let mut before = 0;
            for (s, line) in around.iter().enumerate() {
                // (of voxels as bright as each other the first in the volume is flooded first)
                let is = line[x] > own[x] || s % 2 == 0 && line[x] == own[x];
                before |= u32::from(is) << s;
            }
            *to = before << 24 | (place + bricks.0[0][x + 2]);
        }
        for (&v, &voxel) in own.iter().zip(&row) {
            let v = usize::from(v);
            if v > 0 && v < brightest {
                voxels[next[v]] = voxel;
                next[v] += 1;
            }
        }
    }
    Piece { voxels, first }
}

/// What the flooding leaves: each voxel's basin, the basins, and how often each value up to `least` came into the brain's.
pub(super) struct Flooded {
    pub of: Vec<u32>,
    pub basins: Vec<Basin>,
    pub values: [u64; 256],
}

/// The basins of a volume of 256 voxels a side. `main`: the voxels of the brain's basin before it, each `brightest` in `v`;
/// `height`: how much of `brightest`, in hundredths, a basin may lie deeper than where it meets another and still go into it.
pub(super) fn flood(
    v: &[u8],
    size: Size,
    main: &[usize],
    brightest: u8,
    height: u8,
    least: i32,
    threads: usize,
) -> Flooded {
    assert_eq!(size, [SIDE; 3], "a conformed volume");
    let bricks = Bricks::new();
    let mut of: Vec<u32> = pages::zeros(SIDE * SIDE * SIDE);
    main.iter().for_each(|&k| of[bricks.place(k)] = MAIN);
    let pieces: Vec<Piece> = parallel(threads, || {
        // (outside the inner region only the seeds count)
        let mut inner = v.to_vec();
        let slices = inner.par_chunks_mut(SIDE * SIDE).enumerate();
        slices.for_each(|(z, slice)| {
            for (y, row) in slice.chunks_mut(SIDE).enumerate() {
                if INNER.contains(&z) && INNER.contains(&y) {
                    row[..INNER.start].fill(0);
                    row[INNER.end..].fill(0);
                } else {
                    row.fill(0);
                }
            }
        });
        main.iter().for_each(|&k| inner[k] = brightest);
        let some = (0..SIDE / SLICES).into_par_iter();
        some.map(|k| {
            let slices = k * SLICES..(k + 1) * SLICES;
            ordered(&inner, &bricks, slices, usize::from(brightest))
        })
        .collect()
    });
    let mut up = vec![NONE, MAIN];
    let mut depth = vec![0, brightest];
    let mut sizes = vec![0u32, 0];
    let mut own = vec![0u32, 0];
    let mut values = [0u64; 256];
    let mut held = main.len() as u64;
    let limit = i32::from(height) * i32::from(brightest);
    let mut looked = 0u32;
    for value in (1..brightest).rev() {
        // (a basin at most so deep goes into a deeper one that it meets here)
        let young = |deep: u8| 100 * i32::from(deep - value) < limit;
        let mut more = 0;
        for piece in &pieces {
            let k = usize::from(value);
            let these = &piece.voxels[piece.first[k]..piece.first[k - 1]];
            for some in these.chunks(TOGETHER) {
                looked ^= some.iter().fold(0, |any, voxel| {
                    let near = |s| of[beside(voxel & PLACE, s)];
                    any ^ near(0) ^ near(1) ^ near(2) ^ near(3) ^ near(4) ^ near(5)
                });
                for voxel in some {
                    let place = voxel & PLACE;
                    let mut before = voxel >> 24;
                    let mut near = [NONE; 6];
                    let mut n = 0;
                    let (mut best, mut deep) = (NONE, 0);
                    while before != 0 {
                        let at = beside(place, before.trailing_zeros());
                        before &= before - 1;
                        let label = of[at];
                        let basin = if label == MAIN {
                            MAIN
                        } else {
                            top(&mut up, label)
                        };
                        if basin != label {
                            of[at] = basin;
                        }
                        if near[..n].contains(&basin) {
                            continue;
                        }
                        near[n] = basin;
                        n += 1;
                        let d = depth[basin as usize];
                        if best == NONE || d > deep {
                            (best, deep) = (basin, d);
                        }
                    }
                    if best == NONE {
                        best = up.len() as u32;
                        up.push(best);
                        depth.push(value);
                        sizes.push(1);
                        own.push(number(place));
                        of[place as usize] = best;
                        continue;
                    }
                    if n > 1 {
                        for &b in &near[..n] {
                            if b != best && young(depth[b as usize]) {
                                up[b as usize] = best;
                                sizes[best as usize] += sizes[b as usize];
                            }
                        }
                    }
                    of[place as usize] = best;
                    if best == MAIN {
                        more += 1;
                    } else {
                        sizes[best as usize] += 1;
                    }
                }
            }
        }
        held += more;
        if i32::from(value) <= least {
            values[usize::from(value)] = more;
        }
    }
    std::hint::black_box(looked);
    drop(pieces);
    sizes[MAIN as usize] += held as u32;
    let mut plain: Vec<u32> = pages::zeros(of.len());
    parallel(threads, || {
        let rows = plain.par_chunks_mut(SIDE).enumerate().with_min_len(SIDE);
        rows.for_each(|(k, row)| {
            let first = bricks.row(k % SIDE, k / SIDE);
            for (to, x) in row.iter_mut().zip(&bricks.0[0]) {
                *to = of[(first + x) as usize];
            }
        });
    });
    let basins = (0..up.len()).map(|k| Basin {
        up: up[k],
        depth: depth[k],
        size: sizes[k],
        own: own[k],
    });
    Flooded {
        basins: basins.collect(),
        of: plain,
        values,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn neighbours_in_the_bricks() {
        let bricks = Bricks::new();
        let steps = [-65_536, 65_536, -256, 256, -1, 1];
        for z in (2..254).step_by(9) {
            for y in (2..254).step_by(7) {
                for x in 2..254 {
                    let k = x + SIDE * (y + SIDE * z);
                    let place = bricks.place(k) as u32;
                    assert_eq!(number(place) as usize, k);
                    for (s, step) in (0..).zip(steps) {
                        let near = bricks.place(k.wrapping_add_signed(step));
                        assert_eq!(beside(place, s), near, "{x} {y} {z}, step {step}");
                    }
                }
            }
        }
    }

    /// Two hills and what lies between them: the lower one goes into the higher where they meet not far below its top, a
    /// voxel between two hills that stay apart to the higher one, the seeds' basin to the brain's.
    #[test]
    fn hills() {
        let at = |x: usize| x + SIDE * (100 + SIDE * 100);
        let of = |values: &[u8], height: u8| {
            let mut v = vec![0u8; SIDE * SIDE * SIDE];
            values
                .iter()
                .enumerate()
                .for_each(|(x, &value)| v[at(100 + x)] = value);
            let found = flood(&v, [SIDE; 3], &[at(100)], 255, height, 90, 2);
            let label = |x: usize| {
                let mut k = found.of[at(100 + x)];
                while found.basins[k as usize].up != k {
                    k = found.basins[k as usize].up;
                }
                k
            };
            let labels: Vec<u32> = (0..values.len()).map(label).collect();
            (labels, found)
        };
        let values = [255, 100, 80, 90, 120, 70, 110, 0];
        let (labels, found) = of(&values, 10);
        assert_eq!(labels, [1, 1, 1, 2, 2, 2, 3, 0]);
        assert_eq!([1, 2, 3].map(|k| found.basins[k].size), [3, 3, 1]);
        assert_eq!(found.basins[2].own as usize, at(104));
        assert_eq!((found.values[80], found.values[100]), (1, 0));
        let (labels, found) = of(&values, 20);
        assert_eq!(labels, [1, 1, 1, 1, 1, 1, 1, 0]);
        assert_eq!(found.basins[1].size, 7);
    }
}
