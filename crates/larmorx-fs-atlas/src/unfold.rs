// SPDX-License-Identifier: Apache-2.0
//! The local unfolding (§4.7), worked on the folded nodes and their surroundings alone.
//!
//! A step can fold a few of the grid's two million nodes, and the unfolding then makes up to a
//! thousand rounds or more. FREE (relay 38): after one look at the whole grid each round visits only
//! the nodes it moves and those whose volumes that changes, with the same results as rounds over the
//! whole grid (which this file's tests keep), node for node and bit for bit.

use larmorx_core::defects::FS_2465;
use larmorx_fs_core::Process;
use rayon::prelude::*;

use crate::reg::{P3, Reg, is_negative};

/// What a node's volumes say (§4.4.1, §4.7): it is negative; it belongs to the mask (a volume at 0 or
/// below whose original is above 0); a volume is below 0.
const NEGATIVE: u8 = 1;
const MASK: u8 = 2;
const BELOW: u8 = 4;

/// A set of nodes that grows, and the marks that say which nodes it holds (all false between uses).
struct Set<'a> {
    dims: [usize; 3],
    held: &'a mut Vec<bool>,
    nodes: Vec<u32>,
}

impl<'a> Set<'a> {
    fn new(
        dims: [usize; 3],
        held: &'a mut Vec<bool>,
        nodes: impl IntoIterator<Item = u32>,
    ) -> Set<'a> {
        let mut s = Set {
            dims,
            held,
            nodes: Vec::new(),
        };
        for i in nodes {
            s.add(i);
        }
        s
    }

    fn add(&mut self, i: u32) {
        if !std::mem::replace(&mut self.held[i as usize], true) {
            self.nodes.push(i);
        }
    }

    /// Adds the 26 neighbours inside the grid of the nodes from `from` (those before have theirs):
    /// the place the new nodes start at.
    fn grow(&mut self, from: usize) -> usize {
        let to = self.nodes.len();
        for k in from..to {
            let around = Around::new(self.nodes[k] as usize, self.dims);
            around.each(|q| self.add(q as u32));
        }
        to
    }

    /// The nodes, the marks taken back.
    fn done(self) -> Vec<u32> {
        for &i in &self.nodes {
            self.held[i as usize] = false;
        }
        self.nodes
    }
}

/// A node's 3 x 3 x 3 neighbourhood, clipped to the grid.
struct Around {
    ranges: [std::ops::Range<usize>; 3],
    dims: [usize; 3],
}

impl Around {
    fn new(i: usize, dims: [usize; 3]) -> Around {
        let [_, ny, nz] = dims;
        let at = [i / (ny * nz), (i / nz) % ny, i % nz];
        Around {
            ranges: std::array::from_fn(|a| at[a].saturating_sub(1)..(at[a] + 2).min(dims[a])),
            dims,
        }
    }

    /// `f` of each node, z slowest (the order of FreeSurfer's single-precision sums).
    #[inline(always)]
    fn each(&self, mut f: impl FnMut(usize)) {
        let [xs, ys, zs] = &self.ranges;
        for z in zs.clone() {
            for y in ys.clone() {
                for x in xs.clone() {
                    f((x * self.dims[1] + y) * self.dims[2] + z);
                }
            }
        }
    }
}

impl Reg<'_> {
    /// Local unfolding (§4.7, relay 30's exact rounds): the mask (the negative volumes, grown `h`
    /// times), the area-invalid nodes near it to their valid neighbours' mean, then the mask's nodes
    /// and every node with a volume below 0 to the 3 x 3 x 3 mean (clipped to the grid) of the
    /// positions as they stood, all at once. Returns whether no negative node is left.
    pub(crate) fn unfold(&mut self, p: &mut Process, spacing: i32) -> bool {
        if self.negative_count(&self.pos) == 0 {
            return true;
        }
        let mut held = vec![false; self.pos.len()];
        let mut flags = vec![0u8; self.pos.len()];
        // the nodes with a flag
        let mut flagged = self.flagged();
        for &i in &flagged {
            flags[i as usize] = self.flags(i);
        }
        let count = |flagged: &[u32], flags: &[u8]| {
            let negative = flagged
                .iter()
                .filter(|&&i| flags[i as usize] & NEGATIVE != 0);
            negative.count()
        };
        let mut n = count(&flagged, &flags);
        if n == 0 {
            return true;
        }
        if !self.invalid.is_empty() {
            p.note(
                &FS_2465,
                "an unfolding with an earlier morph: the grid's border",
            );
        }
        let mut say = |text: String| {
            p.put_out(text.as_bytes());
            p.put_out(b"\n");
        };
        say(format!("iter 0, gcam->neg = {n}"));
        let dims = self.dims;
        let mut h = (spacing - 2).max(0);
        let mut fewest = n;
        let mut stale = 0;
        let mut rounds = 0usize;
        loop {
            let before = n;
            // 1. the mask
            let with = |f: u8| {
                let flags = &flags;
                flagged
                    .iter()
                    .copied()
                    .filter(move |&i| flags[i as usize] & f != 0)
            };
            let mut mask = Set::new(dims, &mut held, with(MASK));
            let mut from = 0;
            for _ in 0..h {
                from = mask.grow(from);
            }
            let masked = mask.nodes.len();
            // 2. the area-invalid nodes (neither volume) inside the mask grown once more
            mask.grow(from);
            let mut near = mask.done();
            let mut moved: Vec<(u32, P3)> = near
                .iter()
                .filter(|&&i| self.area_invalid(i as usize))
                .filter_map(|&i| Some((i, self.valid_mean(i as usize)?)))
                .collect();
            for &(i, v) in &moved {
                self.pos[i as usize] = v;
            }
            // (every node passes through single precision when an unfolding starts)
            if rounds == 0 {
                (self.pos.par_iter_mut().with_min_len(4096))
                    .for_each(|v| *v = v.map(|c| f64::from(c as f32)));
            }
            // 3. the means, from the positions as they stand
            near.truncate(masked);
            let mut set = Set::new(dims, &mut held, near);
            with(BELOW).for_each(|i| set.add(i));
            let means: Vec<(u32, P3)> = set
                .done()
                .par_iter()
                .with_min_len(256)
                .map(|&i| (i, self.mean(i as usize)))
                .collect();
            for &(i, v) in &means {
                self.pos[i as usize] = v;
            }
            moved.extend(means);
            // 4. the flags again, of the nodes moved and of their neighbours, whose volumes they
            // are corners of (after the first round of all that have one: every node was rounded); the
            // count
            let mut touched = Set::new(dims, &mut held, moved.iter().map(|m| m.0));
            touched.grow(0);
            if rounds == 0 {
                let all = self.flagged();
                flagged.iter().chain(&all).for_each(|&i| touched.add(i));
            }
            let new: Vec<(u32, u8)> = touched
                .done()
                .par_iter()
                .with_min_len(256)
                .map(|&i| (i, self.flags(i)))
                .collect();
            for (i, f) in new {
                let old = std::mem::replace(&mut flags[i as usize], f);
                if old == 0 && f != 0 {
                    flagged.push(i);
                }
            }
            flagged.retain(|&i| flags[i as usize] != 0);
            n = count(&flagged, &flags);
            // 5. progress
            rounds += 1;
            if n < fewest {
                fewest = n;
                stale = 0;
            } else {
                stale += 1;
                if stale >= 6 {
                    h += 1;
                    if h > 15 {
                        h = 1;
                    }
                    fewest = n + 1;
                    stale = 0;
                }
            }
            // 6. another round while nodes remain (past 1,000 rounds only while the count falls)
            if n == 0 || (rounds >= 1000 && n >= before) {
                break;
            }
        }
        let printed = if n == 0 { rounds - 1 } else { rounds };
        say(format!(
            "after {printed} iterations, nbhd size={h}, neg = {n}"
        ));
        n == 0
    }

    /// The nodes with a flag at the current positions, ascending.
    fn flagged(&self) -> Vec<u32> {
        if self.faces_in_mask {
            let all = 0..self.pos.len() as u32;
            let all = all.into_par_iter().with_min_len(4096);
            return all.filter(|&i| self.flags(i) != 0).collect();
        }
        let mut low = self.low_nodes();
        low.retain(|&i| self.flags(i) != 0);
        low
    }

    /// Node `i`'s flags at the current positions.
    fn flags(&self, i: u32) -> u8 {
        let i = i as usize;
        let [_, ny, nz] = self.dims;
        let (a1, a2) = self.node_volumes(&self.pos, i / (ny * nz), (i / nz) % ny, i % nz);
        let (o1, o2) = (self.a1o[i], self.a2o[i]);
        // (a comparison with NaN, a volume the node does not have, is false)
        let mask = (a1 <= 0.0 && o1 > 0.0)
            || (a2 <= 0.0 && o2 > 0.0)
            || (self.faces_in_mask && self.on_a_face(i));
        let below = a1 < 0.0 || a2 < 0.0;
        let negative = self.counts(i) && is_negative(a1, a2, o1, o2);
        u8::from(negative) * NEGATIVE + u8::from(mask) * MASK + u8::from(below) * BELOW
    }

    /// Whether node `i` lies on one of the grid's six faces.
    fn on_a_face(&self, i: usize) -> bool {
        let [nx, ny, nz] = self.dims;
        let at = [(i / (ny * nz), nx), ((i / nz) % ny, ny), (i % nz, nz)];
        at.iter().any(|&(v, n)| v == 0 || v + 1 == n)
    }

    /// Whether node `i` has neither parallelepiped (§4.4.1: area-invalid).
    fn area_invalid(&self, i: usize) -> bool {
        !self.counts(i) || (self.a1o[i].is_nan() && self.a2o[i].is_nan())
    }

    /// The mean position of node `i`'s neighbours that are not area-invalid, if there is one: in double precision, as
    /// FreeSurfer has it (the means of [`Reg::mean`] are in single).
    fn valid_mean(&self, i: usize) -> Option<P3> {
        let (mut sum, mut count) = ([0.0f64; 3], 0usize);
        Around::new(i, self.dims).each(|q| {
            if q != i && !self.area_invalid(q) {
                for a in 0..3 {
                    sum[a] += self.pos[q][a];
                }
                count += 1;
            }
        });
        (count > 0).then(|| sum.map(|v| v / count as f64))
    }

    /// The mean position of node `i`'s 3 x 3 x 3 neighbourhood.
    fn mean(&self, i: usize) -> P3 {
        let (mut sum, mut count) = ([0.0f32; 3], 0usize);
        Around::new(i, self.dims).each(|q| {
            for a in 0..3 {
                sum[a] += self.pos[q][a] as f32;
            }
            count += 1;
        });
        sum.map(|v| f64::from(v / count as f32))
    }
}

#[cfg(test)]
mod tests {
    use std::io::Write;
    use std::sync::{Arc, Mutex};

    use larmorx_core::defects::UpstreamDefects;
    use larmorx_fs_core::Environment;

    use super::*;
    use crate::image::Image;
    use crate::model::NO_CLASS;
    use crate::reg::Gaussians;

    impl Reg<'_> {
        /// Local unfolding (§4.7, relay 30's exact rounds): the mask (the negative volumes, dilated
        /// `h` times), the area-invalid nodes near it to their valid neighbours' mean, then the mask's
        /// nodes and every node with a volume below 0 to the 3 x 3 x 3 mean (clipped to the grid) of
        /// the positions as they stood, all at once. Returns whether no negative node is left.
        /// The negative nodes, counted in double precision.
        fn count_negative(&self) -> usize {
            (0..self.pos.len() as u32)
                .filter(|&i| self.flags(i) & NEGATIVE != 0)
                .count()
        }

        fn unfold_whole_grid(&mut self, p: &mut Process, spacing: i32) -> bool {
            let mut n = self.count_negative();
            if n == 0 {
                return true;
            }
            say(p, format!("iter 0, gcam->neg = {n}"));
            let [nx, ny, nz] = self.dims;
            let idx = |x: usize, y: usize, z: usize| (x * ny + y) * nz + z;
            let mut h = (spacing - 2).max(0);
            let mut fewest = n;
            let mut stale = 0;
            let mut rounds = 0usize;
            let mut copy: Vec<P3> = Vec::with_capacity(self.pos.len());
            loop {
                let before = n;
                // 1. the mask, and the nodes with a volume below 0 (whatever their originals)
                let (mut mask, below): (Vec<bool>, Vec<bool>) = (0..self.pos.len())
                    .into_par_iter()
                    .with_min_len(4096)
                    .map(|i| {
                        let (a1, a2) =
                            self.node_volumes(&self.pos, i / (ny * nz), (i / nz) % ny, i % nz);
                        (
                            (!a1.is_nan() && a1 <= 0.0 && self.a1o[i] > 0.0)
                                || (!a2.is_nan() && a2 <= 0.0 && self.a2o[i] > 0.0),
                            a1 < 0.0 || a2 < 0.0,
                        )
                    })
                    .unzip();
                for _ in 0..h {
                    mask = dilate(&mask, self.dims);
                }
                // 2. the area-invalid nodes (neither volume) inside the mask dilated once more
                let near = dilate(&mask, self.dims);
                for i in 0..self.pos.len() {
                    if !near[i] || !self.area_invalid(i) {
                        continue;
                    }
                    let (x, y, z) = (i / (ny * nz), (i / nz) % ny, i % nz);
                    let mut sum = [0.0f32; 3];
                    let mut cnt = 0usize;
                    for dz in -1i64..=1 {
                        for dy in -1i64..=1 {
                            for dx in -1i64..=1 {
                                let (a, b, c) = (x as i64 + dx, y as i64 + dy, z as i64 + dz);
                                if (dx, dy, dz) == (0, 0, 0)
                                    || a < 0
                                    || b < 0
                                    || c < 0
                                    || a >= nx as i64
                                    || b >= ny as i64
                                    || c >= nz as i64
                                {
                                    continue;
                                }
                                let q = idx(a as usize, b as usize, c as usize);
                                if self.area_invalid(q) {
                                    continue;
                                }
                                for k in 0..3 {
                                    sum[k] += self.pos[q][k] as f32;
                                }
                                cnt += 1;
                            }
                        }
                    }
                    if cnt > 0 {
                        self.pos[i] = sum.map(|v| f64::from(v / cnt as f32));
                    }
                }
                // 3. the means, from a copy; every node passes through single precision at the start
                for v in self.pos.iter_mut().filter(|_| rounds == 0) {
                    *v = v.map(|c| f64::from(c as f32));
                }
                copy.clone_from(&self.pos);
                let src = &copy;
                self.pos
                    .par_iter_mut()
                    .enumerate()
                    .with_min_len(4096)
                    .filter(|(i, _)| mask[*i] || below[*i])
                    .for_each(|(i, o)| {
                        let (x, y, z) = (i / (ny * nz), (i / nz) % ny, i % nz);
                        let mut sum = [0.0f32; 3];
                        let mut cnt = 0usize;
                        for c in z.saturating_sub(1)..=(z + 1).min(nz - 1) {
                            for b in y.saturating_sub(1)..=(y + 1).min(ny - 1) {
                                for a in x.saturating_sub(1)..=(x + 1).min(nx - 1) {
                                    let q = src[idx(a, b, c)];
                                    for k in 0..3 {
                                        sum[k] += q[k] as f32;
                                    }
                                    cnt += 1;
                                }
                            }
                        }
                        *o = sum.map(|v| f64::from(v / cnt as f32));
                    });
                // 4. the count again; 5. progress
                n = self.count_negative();
                rounds += 1;
                if n < fewest {
                    fewest = n;
                    stale = 0;
                } else {
                    stale += 1;
                    if stale >= 6 {
                        h += 1;
                        if h > 15 {
                            h = 1;
                        }
                        fewest = n + 1;
                        stale = 0;
                    }
                }
                // 6. another round while nodes remain (past 1,000 rounds only while the count falls)
                if n == 0 || (rounds >= 1000 && n >= before) {
                    break;
                }
            }
            let printed = if n == 0 { rounds - 1 } else { rounds };
            say(
                p,
                format!("after {printed} iterations, nbhd size={h}, neg = {n}"),
            );
            n == 0
        }
    }

    fn say(p: &mut Process, text: String) {
        p.put_out(text.as_bytes());
        p.put_out(b"\n");
    }

    /// The node set grown by one node in every direction (26 neighbours).
    fn dilate(set: &[bool], dims: [usize; 3]) -> Vec<bool> {
        // each node gathers its 3 x 3 x 3 neighbourhood inside the grid (the same set as the nodes
        // scattering to theirs; FREE: slab by slab on threads)
        let [nx, ny, nz] = dims;
        let mut out = vec![false; set.len()];
        out.par_chunks_mut((ny * nz).max(1))
            .enumerate()
            .for_each(|(x, slab)| {
                for y in 0..ny {
                    for z in 0..nz {
                        let mut hit = false;
                        'n: for a in x.saturating_sub(1)..=(x + 1).min(nx - 1) {
                            for b in y.saturating_sub(1)..=(y + 1).min(ny - 1) {
                                for c in z.saturating_sub(1)..=(z + 1).min(nz - 1) {
                                    if set[(a * ny + b) * nz + c] {
                                        hit = true;
                                        break 'n;
                                    }
                                }
                            }
                        }
                        slab[y * nz + z] = hit;
                    }
                }
            });
        out
    }

    #[derive(Clone, Default)]
    struct Buf(Arc<Mutex<Vec<u8>>>);

    impl Write for Buf {
        fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(b);
            Ok(b.len())
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    /// The rounds on the folded nodes alone give the whole grid's: the same lines, the same positions
    /// to the last bit and the same answer, over grids of several sizes with single nodes thrown far,
    /// blocks turned over (hundreds of rounds, the mask grown), folds at the faces and corners, and
    /// original volumes that are 0 or below.
    #[test]
    fn local_rounds_are_the_whole_grids() {
        let mut s = 0x1234_5678_9abc_def1u64;
        let mut draw = move |n: usize| {
            s ^= s << 13;
            s ^= s >> 7;
            s ^= s << 17;
            (s >> 20) as usize % n
        };
        let image = Image::new([8; 3], [1.0; 3], vec![0.0; 512]);
        let mut most = 0;
        for case in 0..16 {
            let dims = [3 + draw(5), 3 + draw(5), 3 + draw(5)];
            let [nx, ny, nz] = dims;
            let n = nx * ny * nz;
            let at = |x: usize, y: usize, z: usize| (x * ny + y) * nz + z;
            let pos: Vec<P3> = (0..n)
                .map(|i| [i / (ny * nz), (i / nz) % ny, i % nz].map(|v| 2.0 * v as f64))
                .collect();
            let make = |edit: &dyn Fn(&mut Reg)| {
                let none = Gaussians {
                    mean: Vec::new(),
                    var: Vec::new(),
                    logdet: Vec::new(),
                };
                let mut r = Reg::new(
                    dims,
                    pos.clone(),
                    vec![0; n],
                    vec![NO_CLASS; n],
                    none,
                    &image,
                );
                edit(&mut r);
                r
            };
            let throws: Vec<(usize, P3)> = (0..1 + draw(4))
                .map(|_| (draw(n), std::array::from_fn(|_| draw(200) as f64 * 0.13)))
                .collect();
            let odd: Vec<(usize, f64)> = (0..draw(3)).map(|k| (draw(n), -(k as f64))).collect();
            let edit = |r: &mut Reg| {
                for &(i, v) in &throws {
                    r.pos[i] = v;
                }
                if case % 3 == 0 {
                    // a block of the grid turned over along x
                    for y in 0..ny - 1 {
                        for z in 1..nz {
                            r.pos.swap(at(0, y, z), at(nx - 1, y, z));
                            r.pos.swap(at(1, y, z), at(nx - 2, y, z));
                        }
                    }
                }
                for &(i, v) in &odd {
                    r.a1o[i] = v as f32;
                }
            };
            let run = |whole: bool| {
                let mut r = make(&edit);
                let out = Buf::default();
                let mut p = Process::new(
                    Environment::new(),
                    UpstreamDefects::Fix,
                    Box::new(out.clone()),
                    Box::new(Buf::default()),
                );
                let ok = if whole {
                    r.unfold_whole_grid(&mut p, 1 + case % 4)
                } else {
                    r.unfold(&mut p, 1 + case % 4)
                };
                p.flush();
                let text = String::from_utf8(out.0.lock().unwrap().clone()).unwrap();
                let bits: Vec<[u64; 3]> = r.pos.iter().map(|v| v.map(f64::to_bits)).collect();
                (ok, text, bits)
            };
            let (want, got) = (run(true), run(false));
            assert_eq!((got.0, &got.1), (want.0, &want.1), "case {case}, {dims:?}");
            assert!(got.2 == want.2, "case {case}, {dims:?}: {}", got.1);
            let rounds = got
                .1
                .lines()
                .last()
                .and_then(|l| l.split(' ').nth(1)?.parse().ok());
            most = most.max(rounds.unwrap_or(0));
        }
        assert!(most > 50, "at most {most} rounds");
    }
}
