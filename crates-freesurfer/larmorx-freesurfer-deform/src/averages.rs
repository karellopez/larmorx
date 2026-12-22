// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The gradient's averaging, many passes at once (relay 79 of track C; speed, for
//! `mris_register`, whose first steps average 16,384 times): `MRISaverageGradients` as
//! [`props7::average_gradients`] computes it, the same bits, with the vertices in an order that
//! lets several passes run through the processor's own memory together.
//!
//! The vertices are numbered by their distance in edges from one of them ([`Averager`]): every
//! neighbour of a vertex of one level is in the level before, the same, or the next. A pass over a
//! level needs the pass before on the next level only, so one sweep over the levels can carry
//! many passes behind each other, each a level behind the one before: what a level needs is then
//! still in the nearest memory. On several threads each has its run of levels and a few of its
//! neighbours' on both sides, runs eight passes alone (the borrowed levels fewer by one each pass)
//! and then takes its neighbours' levels anew.
//!
//! A vertex's sum is made in its own list's order in every pass, so neither the numbering nor the
//! threads change a value. Values that are not numbers (their sign and bits follow SSE's rules),
//! a surface whose lists do not go both ways, a vertex without a neighbour, and the diagnostic
//! vertex are left to [`props7::average_gradients`].

use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_surf::aaa::SurfGlobals;
use larmorx_freesurfer_surf::coords::Io;
use larmorx_freesurfer_surf::mris::Mris;
use larmorx_freesurfer_surf::{par, props7};

/// The passes one sweep carries on one thread.
const SWEEP: usize = 16;
/// The passes a thread runs before it takes its neighbours' levels again (more work on the
/// levels it borrows, against fewer meetings of the threads, which cost most on a busy machine).
const ALONE: usize = 8;

/// A vector per vertex (the fourth lane 0), aligned so that the processor adds it straight from
/// memory.
#[derive(Clone, Copy, Debug, Default)]
#[repr(align(16))]
pub struct Lane(pub [f32; 4]);

/// The vertices of one level with one count of neighbours.
#[derive(Clone, Copy)]
struct Group {
    count: usize,
    /// Their first number and the number after the last; the first of their neighbours.
    lo: usize,
    hi: usize,
    nbr: usize,
}

/// A surface's vertices numbered level by level, with their neighbours.
pub struct Averager {
    /// The vertex of each number.
    vertex: Vec<u32>,
    /// The first number of each level (and the end).
    first: Vec<usize>,
    lists: Lists,
}

/// Some levels' vertices in groups of one count, with their neighbours' numbers.
struct Lists {
    groups: Vec<Group>,
    /// The first group of each level (and the end).
    first_group: Vec<usize>,
    nbr: Vec<u32>,
}

impl std::fmt::Debug for Averager {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Averager({} vertices)", self.vertex.len())
    }
}

impl Averager {
    /// The numbering of a surface's unripped vertices; `None` for one this averaging does not
    /// serve.
    pub fn of(mris: &Mris) -> Option<Averager> {
        let n = usize::try_from(mris.nvertices).ok()?;
        let rip: Vec<bool> = (0..n).map(|v| mris.vertex(v).ripflag != 0).collect();
        let nbrs = |v: usize| {
            let vt = mris.topology(v);
            let k = usize::try_from(vt.vnum).unwrap_or(0);
            vt.v.as_deref().unwrap_or(&[])[..k]
                .iter()
                .map(|&x| x as usize)
                .filter(|&x| !rip[x])
        };
        const NONE: u32 = u32::MAX;
        let mut level = vec![NONE; n];
        let mut order: Vec<u32> = Vec::with_capacity(n);
        let mut first = vec![0usize];
        for seed in 0..n {
            if rip[seed] || level[seed] != NONE {
                continue;
            }
            // (a part of the surface that no edge joins to the ones before begins a level)
            level[seed] = first.len() as u32 - 1;
            order.push(seed as u32);
            let mut from = order.len() - 1;
            while from < order.len() {
                let to = order.len();
                first.push(to);
                for k in from..to {
                    for x in nbrs(order[k] as usize) {
                        if level[x] == NONE {
                            level[x] = first.len() as u32 - 1;
                            order.push(x as u32);
                        }
                    }
                }
                from = to;
            }
        }
        let counts: Vec<u8> = (0..n)
            .map(|v| u8::try_from(if rip[v] { 0 } else { nbrs(v).count() }).unwrap_or(0))
            .collect();
        let mut number = vec![0u32; n];
        let mut groups = Vec::new();
        let mut first_group = vec![0usize];
        let mut room = 0usize;
        for l in first.windows(2) {
            let level = &mut order[l[0]..l[1]];
            level.sort_by_key(|&v| counts[v as usize]);
            let mut lo = l[0];
            while lo < l[1] {
                let count = usize::from(counts[level[lo - l[0]] as usize]);
                if count == 0 {
                    return None;
                }
                let same = level[lo - l[0]..]
                    .iter()
                    .take_while(|&&v| usize::from(counts[v as usize]) == count)
                    .count();
                groups.push(Group {
                    count,
                    lo,
                    hi: lo + same,
                    nbr: room,
                });
                room += count * same;
                lo += same;
            }
            first_group.push(groups.len());
        }
        for (k, &v) in order.iter().enumerate() {
            number[v as usize] = k as u32;
        }
        let mut nbr = Vec::with_capacity(room);
        for &v in &order {
            let own = level[v as usize];
            for x in nbrs(v as usize) {
                if level[x].abs_diff(own) > 1 {
                    return None;
                }
                nbr.push(number[x]);
            }
        }
        Some(Averager {
            vertex: order,
            first,
            lists: Lists {
                groups,
                first_group,
                nbr,
            },
        })
    }

    fn levels(&self) -> usize {
        self.first.len() - 1
    }

    /// The lists of levels `lo..hi` with their numbers counted from the first of them. (A
    /// neighbour in a level outside has no number: no pass is made over a level that has one.)
    fn part(&self, lo: usize, hi: usize) -> Lists {
        let base = self.first[lo];
        let l = &self.lists;
        let (a, b) = (l.first_group[lo], l.first_group[hi]);
        let end = |k: usize| l.groups.get(k).map_or(l.nbr.len(), |g| g.nbr);
        let room = end(a);
        Lists {
            groups: l.groups[a..b]
                .iter()
                .map(|g| Group {
                    count: g.count,
                    lo: g.lo - base,
                    hi: g.hi - base,
                    nbr: g.nbr - room,
                })
                .collect(),
            first_group: l.first_group[lo..=hi].iter().map(|g| g - a).collect(),
            nbr: l.nbr[room..end(b)]
                .iter()
                .map(|x| x.wrapping_sub(base as u32))
                .collect(),
        }
    }

    /// `num` passes from `cur` (in the averager's order), on one thread.
    fn serial(&self, cur: Vec<Lane>, num: usize) -> Vec<Lane> {
        let mut bufs = [cur.clone(), cur];
        let mut left = num;
        let all = (0, self.levels());
        while left > 0 {
            let t = left.min(SWEEP);
            self.lists.sweep(&mut bufs, all, t);
            if t % 2 == 1 {
                bufs.swap(0, 1);
            }
            left -= t;
        }
        let [a, _] = bufs;
        a
    }

    /// `num` passes from `cur` on `threads` threads.
    fn threaded(&self, cur: &mut [Lane], num: usize, threads: usize) {
        let (n, nl) = (self.vertex.len(), self.levels());
        // the threads' runs of levels, about the same number of vertices each
        let mut cuts = vec![0usize];
        for k in 1..threads {
            let l = self.first.partition_point(|&f| f < k * n / threads);
            if l > *cuts.last().expect("a cut") && l < nl {
                cuts.push(l);
            }
        }
        cuts.push(nl);
        let runs: Vec<(usize, usize)> = cuts.windows(2).map(|c| (c[0], c[1])).collect();
        let parts: Vec<(usize, usize)> = runs
            .iter()
            .map(|&(a, b)| (self.first[a], self.first[b]))
            .collect();
        // what each thread hands to its neighbours, for even and for odd turns
        let words = || -> Vec<AtomicU32> { (0..3 * n).map(|_| AtomicU32::new(0)).collect() };
        let shared = [words(), words()];
        let (shared, start) = (&shared, &*cur);
        let done = par::run_parts_barrier(&parts, runs.clone(), |_, lo, hi, (a, b), barrier| {
            let (ga, gb) = (a.saturating_sub(ALONE), (b + ALONE).min(nl));
            let (base, end) = (self.first[ga], self.first[gb]);
            let lists = self.part(ga, gb);
            let mut bufs = [start[base..end].to_vec(), start[base..end].to_vec()];
            let mut left = num;
            let mut turn = 0usize;
            while left > 0 {
                let t = left.min(ALONE);
                lists.sweep(&mut bufs, (a - ga, b - ga), t);
                if t % 2 == 1 {
                    bufs.swap(0, 1);
                }
                left -= t;
                if left == 0 {
                    break;
                }
                let out = &shared[turn % 2];
                let give = |from: usize, to: usize| {
                    for k in from..to {
                        for (w, x) in out[3 * k..3 * k + 3].iter().zip(bufs[0][k - base].0) {
                            w.store(x.to_bits(), Relaxed);
                        }
                    }
                };
                give(lo, self.first[(a + ALONE).min(b)]);
                give(self.first[b.saturating_sub(ALONE).max(a)], hi);
                barrier.wait();
                for (from, to) in [(base, lo), (hi, end)] {
                    for k in from..to {
                        for (x, w) in bufs[0][k - base].0.iter_mut().zip(&out[3 * k..3 * k + 3]) {
                            *x = f32::from_bits(w.load(Relaxed));
                        }
                    }
                }
                turn += 1;
            }
            let [mut done, _] = bufs;
            done.truncate(hi - base);
            done.drain(..lo - base);
            done
        });
        for ((lo, hi), d) in parts.into_iter().zip(done) {
            cur[lo..hi].copy_from_slice(&d);
        }
    }
}

impl Lists {
    /// One pass over level `l`: `src` to `dst`.
    #[inline]
    fn pass(&self, l: usize, src: &[Lane], dst: &mut [Lane]) {
        for g in &self.groups[self.first_group[l]..self.first_group[l + 1]] {
            let nbr = &self.nbr[g.nbr..g.nbr + g.count * (g.hi - g.lo)];
            let out = &mut dst[g.lo..g.hi];
            let own = &src[g.lo..g.hi];
            let r = 1.0 / (g.count + 1) as f32;
            match g.count {
                4 => mean::<4>(nbr, src, own, out, r),
                5 => mean::<5>(nbr, src, own, out, r),
                6 => mean::<6>(nbr, src, own, out, r),
                7 => mean::<7>(nbr, src, own, out, r),
                8 => mean::<8>(nbr, src, own, out, r),
                c => {
                    for ((o, me), l) in out.iter_mut().zip(own).zip(nbr.chunks_exact(c)) {
                        let mut s = *me;
                        for &x in l {
                            add(&mut s, &src[x as usize]);
                        }
                        *o = Lane(s.0.map(|a| a * r));
                    }
                }
            }
        }
    }

    /// `num` passes over levels `lo..hi` of `bufs`, the first pass over `num - 1` levels more on
    /// each side, each next one over one fewer; pass `k` from `bufs[k % 2]` to the other.
    fn sweep(&self, bufs: &mut [Vec<Lane>; 2], (lo, hi): (usize, usize), num: usize) {
        let grow = num - 1;
        let last = self.first_group.len() - 1;
        let from = lo.saturating_sub(grow);
        let to = (hi + grow).min(last);
        let [a, b] = bufs;
        for wave in from..to + num - 1 {
            for p in 0..num {
                let Some(l) = wave.checked_sub(p) else { break };
                let shrink = grow - p;
                if l < lo.saturating_sub(shrink) || l >= (hi + shrink).min(last) {
                    continue;
                }
                if p % 2 == 0 {
                    self.pass(l, a, b);
                } else {
                    self.pass(l, b, a);
                }
            }
        }
    }
}

#[inline(always)]
fn add(s: &mut Lane, x: &Lane) {
    for (a, b) in s.0.iter_mut().zip(&x.0) {
        *a += b;
    }
}

/// Each vertex's mean with its `C` neighbours.
#[inline]
fn mean<const C: usize>(nbr: &[u32], src: &[Lane], own: &[Lane], out: &mut [Lane], r: f32) {
    for ((o, me), l) in out.iter_mut().zip(own).zip(nbr.as_chunks::<C>().0) {
        let mut s = *me;
        for &x in l {
            add(&mut s, &src[x as usize]);
        }
        *o = Lane(s.0.map(|a| a * r));
    }
}

impl Averager {
    /// `num` passes over `grad` (one gradient per vertex of the surface, its fourth lane 0);
    /// `false`, nothing changed, where they are left to [`props7::average_gradients`].
    pub fn average(
        &self,
        g: &Globals,
        sg: &mut SurfGlobals,
        io: &Io,
        grad: &mut [Lane],
        num: i32,
    ) -> bool {
        if num <= 0 {
            return true;
        }
        if g.gdiag_no >= 0 {
            return false;
        }
        if num > 150 && sg.avg_gradients_optimize != Some(true) {
            let suppress = "FREESURFER_MRISaverageGradients_optimize_suppress";
            if sg.avg_gradients_optimize == Some(false) || io.env.get(suppress).is_some() {
                // (its line is told once, there)
                return false;
            }
            sg.avg_gradients_optimize = Some(true);
        }
        let mut cur: Vec<Lane> = self.vertex.iter().map(|&v| grad[v as usize]).collect();
        if g.threads > 1 && self.vertex.len() >= par::MIN_PARALLEL {
            self.threaded(&mut cur, num as usize, g.threads);
        } else {
            cur = self.serial(cur, num as usize);
        }
        // (a value that is not a number stays one through every pass)
        if cur.iter().any(|c| (c.0[0] + c.0[1] + c.0[2]).is_nan()) {
            return false;
        }
        for (c, &v) in cur.iter().zip(&self.vertex) {
            grad[v as usize] = *c;
        }
        true
    }
}

/// `MRISaverageGradients(mris, num_avgs)` with the numbering of an integration (`averager`), or
/// [`props7::average_gradients`] where it does not serve.
pub fn average_gradients(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    mris: &mut Mris,
    averager: Option<&Averager>,
    num_avgs: i32,
) {
    if let Some(a) = averager.filter(|_| num_avgs > 0) {
        let mut grad: Vec<Lane> = (0..usize::try_from(mris.nvertices).unwrap_or(0))
            .map(|v| {
                let v = mris.vertex(v);
                Lane([v.dx, v.dy, v.dz, 0.0])
            })
            .collect();
        if a.average(g, sg, io, &mut grad, num_avgs) {
            for &v in &a.vertex {
                let d = grad[v as usize].0;
                let v = mris.vertex_mut(v as usize);
                (v.dx, v.dy, v.dz) = (d[0], d[1], d[2]);
            }
            return;
        }
    }
    props7::average_gradients(g, sg, io, mris, num_avgs);
}
