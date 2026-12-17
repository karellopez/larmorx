// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The loops of `mri_ca_register`'s energies and gradient terms over the morph's nodes, on
//! threads (track A's relay 65; wave 3.3; speed only, the values unchanged).
//!
//! FreeSurfer runs these loops over `x` on its OpenMP threads, each node computed from the
//! unchanged positions and written only to its own fields. Here the columns of `x` are taken in
//! chunks of at most [`SLAB_CHUNK`]; a round of chunks (one per thread) is computed from the
//! unchanged morph, then each chunk's result is applied in `x` order before the next round, so the
//! memory a loop adds stays a few chunks wide, and every value is the one the serial loop gives.
//!
//! [`Window`] holds one node value per node of the columns `lo - 1 ..= hi` padded on every side by
//! the clamped neighbours' values (FreeSurfer's `gcamSmoothnessEnergy_new` buffer, gcamorph.cpp
//! 6466-6576): a node's 26 neighbours, clamped to the grid as FreeSurfer clamps them, are then at
//! fixed offsets.

use crate::gcam::{GCAM_POSITION_INVALID, Gcam, GcamNode};

/// The most `x` columns one task computes before its result is applied.
pub const SLAB_CHUNK: i32 = 16;

/// Runs `work(gcam, lo, hi)` for the chunks `lo..hi` of `0..width`, `threads` chunks at a time on
/// scoped threads, then `apply(gcam, lo, hi, result)` for each chunk of the round in `x` order.
pub(crate) fn slab_rounds<C: Sync + ?Sized, R: Send>(
    threads: usize,
    width: i32,
    ctx: &mut C,
    work: impl Fn(&C, i32, i32) -> R + Sync,
    mut apply: impl FnMut(&mut C, i32, i32, R),
) {
    let width = width.max(0);
    let chunks: Vec<(i32, i32)> = (0..width)
        .step_by(SLAB_CHUNK as usize)
        .map(|lo| (lo, (lo + SLAB_CHUNK).min(width)))
        .collect();
    let nt = threads.clamp(1, 64);
    for round in chunks.chunks(nt) {
        let view: &C = ctx;
        let results: Vec<R> = if round.len() == 1 {
            vec![work(view, round[0].0, round[0].1)]
        } else {
            let work = &work;
            std::thread::scope(|sc| {
                let hs: Vec<_> = round
                    .iter()
                    .map(|&(lo, hi)| sc.spawn(move || work(view, lo, hi)))
                    .collect();
                hs.into_iter()
                    .map(|h| h.join().expect("a morph thread"))
                    .collect()
            })
        };
        for (&(lo, hi), r) in round.iter().zip(results) {
            apply(ctx, lo, hi, r);
        }
    }
}

/// One value per node of the columns `lo - 1 ..= hi` (clamped into the grid), padded by one row
/// and one plane of clamped neighbours on every side; position-invalid nodes marked.
pub(crate) struct Window<T> {
    vals: Vec<T>,
    valid: Vec<bool>,
    /// no node of the window is position-invalid
    all_valid: bool,
    lo: i32,
    /// `(height + 2) * (depth + 2)`
    pub area: usize,
    /// `depth + 2`
    pub pd: usize,
}

impl<T: Copy + Default> Window<T> {
    /// The window of the columns `lo..hi` of `gcam` with `f(node)` at each node.
    pub fn new(gcam: &Gcam, lo: i32, hi: i32, f: impl Fn(&GcamNode) -> T) -> Window<T> {
        let (w, h, d) = (gcam.width, gcam.height, gcam.depth);
        if w <= 0 || h <= 0 || d <= 0 || hi <= lo {
            return Window {
                vals: Vec::new(),
                valid: Vec::new(),
                all_valid: true,
                lo,
                area: 0,
                pd: 0,
            };
        }
        let (ph, pd) = (h as usize + 2, d as usize + 2);
        let area = ph * pd;
        let n = (hi - lo + 2) as usize * area;
        let mut vals = vec![T::default(); n];
        let mut valid = vec![false; n];
        let mut all_valid = true;
        let hd = h as usize * d as usize;
        for xm in lo - 1..hi + 1 {
            let xn = xm.clamp(0, w - 1) as usize;
            for ym in -1..h + 1 {
                let yn = ym.clamp(0, h - 1) as usize;
                let row = &gcam.nodes[xn * hd + yn * d as usize..][..d as usize];
                let base = (xm - (lo - 1)) as usize * area + (ym + 1) as usize * pd;
                for zm in -1..d + 1 {
                    let node = &row[zm.clamp(0, d - 1) as usize];
                    if node.invalid == GCAM_POSITION_INVALID {
                        all_valid = false;
                        continue;
                    }
                    let i = base + (zm + 1) as usize;
                    vals[i] = f(node);
                    valid[i] = true;
                }
            }
        }
        Window {
            vals,
            valid,
            all_valid,
            lo,
            area,
            pd,
        }
    }

    /// The values of every node, when no node of the window is position-invalid (`None`
    /// otherwise).
    #[inline]
    pub fn values(&self) -> Option<&[T]> {
        self.all_valid.then_some(&self.vals[..])
    }

    /// FS-1351: FreeSurfer's smoothness energy (`gcamSmoothnessEnergy_new`) fills each padded
    /// row `(x, y)` of its buffer starting with the row's clamped node at `z = 0`; when that node
    /// is position-invalid, the rest of the row is skipped, so every node of the column is left
    /// out, as a centre and as a neighbour. Whether that leaves out a node that is not
    /// position-invalid (the energy changes); with `apply` the window takes FreeSurfer's rows
    /// (`reproduce`).
    pub fn rows_with_invalid_first(&mut self, gcam: &Gcam, apply: bool) -> bool {
        let (w, h, d) = (gcam.width, gcam.height, gcam.depth);
        if self.area == 0 || w <= 0 || h <= 0 || d <= 0 {
            return false;
        }
        let nx = self.vals.len() / self.area;
        let hd = h as usize * d as usize;
        let mut dropped = false;
        for k in 0..nx {
            let xn = (self.lo - 1 + k as i32).clamp(0, w - 1) as usize;
            for ym in -1..h + 1 {
                let yn = ym.clamp(0, h - 1) as usize;
                if gcam.nodes[xn * hd + yn * d as usize].invalid != GCAM_POSITION_INVALID {
                    continue;
                }
                let base = k * self.area + (ym + 1) as usize * self.pd;
                for i in base..base + self.pd {
                    if self.valid[i] {
                        dropped = true;
                        if apply {
                            self.valid[i] = false;
                        }
                    }
                }
            }
        }
        dropped
    }

    /// The index of node `(x, y, z)` (`x` in the window's columns).
    #[inline]
    pub fn index(&self, x: i32, y: i32, z: i32) -> usize {
        (x - (self.lo - 1)) as usize * self.area + (y + 1) as usize * self.pd + (z + 1) as usize
    }

    /// The value at index `i`, `None` for a position-invalid node.
    #[inline]
    pub fn get(&self, i: usize) -> Option<T> {
        if self.valid[i] {
            Some(self.vals[i])
        } else {
            None
        }
    }

    /// The offsets of the first nodes of the 3 x 3 x 3 block's nine rows of three consecutive
    /// nodes around a node (`x`, then `y` from -1 to 1; each row `z` from -1 to 1).
    pub fn block_rows(&self) -> [isize; 9] {
        let (a, p) = (self.area as isize, self.pd as isize);
        std::array::from_fn(|k| (k as isize / 3 - 1) * a + (k as isize % 3 - 1) * p - 1)
    }

    /// The offsets of the 27 nodes of the 3 x 3 x 3 block around a node (`x`, then `y`, then
    /// `z` from -1 to 1; the node itself the 14th).
    pub fn block(&self) -> [isize; 27] {
        let (a, p) = (self.area as isize, self.pd as isize);
        std::array::from_fn(|k| {
            let (dx, dy, dz) = (
                k as isize / 9 - 1,
                (k as isize / 3) % 3 - 1,
                k as isize % 3 - 1,
            );
            dx * a + dy * p + dz
        })
    }
}

/// Runs `f(first, part)` on `items` cut into at most `threads` consecutive parts of whole `unit`s
/// of items (`first`: the part's first item), the first part on the calling thread and the others
/// on scoped threads; the results in the parts' order (relay 70: the node scans of the energies
/// and terms, speed only: each part reads and writes its own items).
pub(crate) fn parts_mut<T: Send, R: Send>(
    threads: usize,
    items: &mut [T],
    unit: usize,
    f: impl Fn(usize, &mut [T]) -> R + Sync,
) -> Vec<R> {
    let unit = unit.max(1);
    let units = items.len().div_ceil(unit);
    let nt = threads.clamp(1, units.max(1));
    if nt == 1 {
        return vec![f(0, items)];
    }
    let per = units.div_ceil(nt) * unit;
    let f = &f;
    std::thread::scope(|s| {
        let mut it = items.chunks_mut(per).enumerate();
        let (_, first) = it.next().expect("a part");
        let hs: Vec<_> = it
            .map(|(k, part)| s.spawn(move || f(k * per, part)))
            .collect();
        let mut out = vec![f(0, first)];
        out.extend(hs.into_iter().map(|h| h.join().expect("a morph thread")));
        out
    })
}

/// [`parts_mut`] for items only read.
pub(crate) fn parts<T: Sync, R: Send>(
    threads: usize,
    items: &[T],
    unit: usize,
    f: impl Fn(usize, &[T]) -> R + Sync,
) -> Vec<R> {
    let unit = unit.max(1);
    let units = items.len().div_ceil(unit);
    let nt = threads.clamp(1, units.max(1));
    if nt == 1 {
        return vec![f(0, items)];
    }
    let per = units.div_ceil(nt) * unit;
    let f = &f;
    std::thread::scope(|s| {
        let mut it = items.chunks(per).enumerate();
        let (_, first) = it.next().expect("a part");
        let hs: Vec<_> = it
            .map(|(k, part)| s.spawn(move || f(k * per, part)))
            .collect();
        let mut out = vec![f(0, first)];
        out.extend(hs.into_iter().map(|h| h.join().expect("a morph thread")));
        out
    })
}
