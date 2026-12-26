// SPDX-License-Identifier: Apache-2.0
//! The labelling (`specs/mris_ca_label.md` §4 to §7): each vertex alone, then with its neighbours, then what tidies up.
//!
//! **What is made once.** Where a vertex falls in the atlas never changes, so every region of its place knows its class
//! there from the start, and every logarithm is a number in a list. A likelihood is then a few additions; FreeSurfer
//! searches two spheres and inverts a matrix for each. The passes go through the vertices one after the other in their
//! random order, as the result depends on it; everything else runs on every thread.

use larmorx_core::math::{exp_glibc, log_glibc};
use larmorx_fs_surf::rings::Rings;
use rayon::prelude::*;

use super::gcs::{DIRECTIONS, Gcs};

/// No class.
const NONE: u32 = u32::MAX;
/// The logarithm of what never happens.
const NEVER: f64 = -10_000_000.0;
/// No region.
pub const NOTHING: i32 = -1;

/// The surface laid on the atlas.
pub struct Laid<'a> {
    pub atlas: &'a Gcs,
    pub rings: &'a Rings,
    /// The inputs, vertex by vertex.
    input: Vec<f32>,
    /// Each vertex's place (its prior node).
    pub place: &'a [u32],
    /// Per region of a place: its class, [`NONE`] without one.
    class: Vec<u32>,
    log_prior: Vec<f64>,
    log_share: Vec<f64>,
    /// Per class: half the logarithm of the determinant, and its root.
    half: Vec<f64>,
    root: Vec<f64>,
    /// Per neighbour of a vertex (places of [`Rings`]): the direction of its list.
    direction: Vec<u8>,
}

/// The likeliest region of a vertex alone.
#[derive(Clone, Copy, Debug)]
pub struct Alone {
    pub region: i32,
    /// The three numbers of `-p`.
    pub share: [f32; 3],
    /// How many regions of its place have no class.
    pub without: u32,
    /// Whether a density is 0.
    pub nowhere: bool,
}

impl<'a> Laid<'a> {
    /// `node`: each place's class node. `direction`: per neighbour, whether the edge runs along the first principal
    /// direction.
    pub fn new(
        atlas: &'a Gcs,
        rings: &'a Rings,
        inputs: &[Vec<f32>],
        place: &'a [u32],
        node: &[u32],
        direction: Vec<u8>,
    ) -> Laid<'a> {
        let n = atlas.ninputs();
        let mut input = vec![0f32; place.len() * n];
        for (k, v) in inputs.iter().enumerate() {
            for (to, &v) in input[k..].iter_mut().step_by(n).zip(v) {
                *to = v;
            }
        }
        let class = (0..atlas.start.len() - 1)
            .into_par_iter()
            .with_min_len(4096)
            .flat_map_iter(|q| {
                atlas.regions(q).map(move |e| {
                    atlas
                        .class_of(node[q] as usize, atlas.region[e])
                        .map_or(NONE, |c| c as u32)
                })
            })
            .collect();
        let logs = |v: &[f32]| -> Vec<f64> {
            v.par_iter()
                .with_min_len(4096)
                .map(|&v| log_glibc(f64::from(v)))
                .collect()
        };
        let log_share = atlas
            .share
            .par_iter()
            .with_min_len(4096)
            .map(|&q| {
                if q < f32::EPSILON {
                    NEVER
                } else {
                    log_glibc(f64::from(q))
                }
            })
            .collect();
        Laid {
            log_prior: logs(&atlas.prior),
            log_share,
            half: (atlas.determinant.iter())
                .map(|&d| 0.5 * log_glibc(f64::from(d)))
                .collect(),
            root: atlas
                .determinant
                .iter()
                .map(|&d| f64::from(d).sqrt())
                .collect(),
            atlas,
            rings,
            input,
            place,
            class,
            direction,
        }
    }

    pub fn inputs(&self, v: usize) -> &[f32] {
        let n = self.atlas.ninputs();
        &self.input[v * n..(v + 1) * n]
    }

    /// The squared distance of the inputs `x` from class `c`, in single precision.
    #[inline]
    pub fn far(&self, x: &[f32], c: usize) -> f32 {
        let a = self.atlas;
        let n = x.len();
        let mean = &a.mean[c * n..(c + 1) * n];
        let inverse = &a.inverse[c * n * n..(c + 1) * n * n];
        if n == 1 {
            let d = mean[0] - x[0];
            return d * (inverse[0] * d);
        }
        let mut far = 0f32;
        for (r, row) in inverse.chunks_exact(n).enumerate() {
            let mut s = 0f32;
            for ((i, m), x) in row.iter().zip(mean).zip(x) {
                s += i * (m - x);
            }
            far += (mean[r] - x[r]) * s;
        }
        far
    }

    /// §4: the region with the largest prior times density; `without`: those left out.
    pub fn alone(&self, v: usize, without: &[i32]) -> Alone {
        let x = self.inputs(v);
        let mut best = Alone {
            region: NOTHING,
            share: [0.0; 3],
            without: 0,
            nowhere: false,
        };
        let (mut most, mut all, mut densities, mut own) = (0f64, 0f64, 0f64, 0f64);
        for e in self.atlas.regions(self.place[v] as usize) {
            if without.contains(&self.atlas.region[e]) {
                continue;
            }
            let c = self.class[e];
            if c == NONE {
                best.without += 1;
                continue;
            }
            let c = c as usize;
            let density = exp_glibc(-0.5 * f64::from(self.far(x, c))) / self.root[c];
            best.nowhere |= density == 0.0;
            let p = f64::from(self.atlas.prior[e]) * density;
            all += p;
            densities += density;
            if best.region == NOTHING || p > most {
                (most, own) = (p, density);
                best.region = self.atlas.region[e];
                best.share[2] = self.atlas.prior[e];
            }
        }
        let over = |v: f64| if v == 0.0 { 10e10 } else { v };
        best.share[0] = (most / over(all)) as f32;
        best.share[1] = (own / over(densities)) as f32;
        best
    }

    /// What the classifier meets at vertex `v` that its messages show: the place of a region without a class, or
    /// `None` for a density of 0 (which leaves `errno` behind).
    pub fn met(&self, v: usize, without: &[i32]) -> Vec<Option<usize>> {
        let regions = self.atlas.regions(self.place[v] as usize);
        let first = regions.start;
        let x = self.inputs(v);
        regions
            .filter(|&e| !without.contains(&self.atlas.region[e]))
            .filter_map(|e| match self.class[e] {
                NONE => Some(Some(e - first)),
                c => {
                    let far = f64::from(self.far(x, c as usize));
                    (exp_glibc(-0.5 * far) == 0.0).then_some(None)
                }
            })
            .collect()
    }

    /// What the classifier makes of each region of vertex `v`'s place, for `-v`: the region's class, the squared
    /// distance, the density, the prior times it.
    pub fn told(&self, v: usize) -> Vec<(usize, Option<[f64; 3]>, Option<usize>)> {
        let x = self.inputs(v);
        self.atlas
            .regions(self.place[v] as usize)
            .map(|e| match self.class[e] {
                NONE => (e, None, None),
                c => {
                    let c = c as usize;
                    let far = f64::from(self.far(x, c));
                    let density = exp_glibc(-0.5 * far) / self.root[c];
                    let p = f64::from(self.atlas.prior[e]) * density;
                    (e, Some([far, density, p]), Some(c))
                }
            })
            .collect()
    }

    /// What vertex `u`, of region `own`, adds to a likelihood judged on the inputs `x`; its neighbours' regions from
    /// `of`.
    #[inline]
    fn part(&self, u: usize, own: i32, x: &[f32], of: impl Fn(u32) -> i32) -> f64 {
        let a = self.atlas;
        let Some(e) = a
            .regions(self.place[u] as usize)
            .find(|&e| a.region[e] == own)
        else {
            return NEVER;
        };
        let c = self.class[e];
        if c == NONE {
            return NEVER;
        }
        let c = c as usize;
        let mut sum = 0f64;
        let places = self.rings.places(u, 1);
        for (&w, &d) in (self.rings.within(u, 1).iter()).zip(&self.direction[places]) {
            let other = of(w);
            let k = DIRECTIONS * e + usize::from(d);
            let seen = a.beside[k] as usize..a.beside[k + 1] as usize;
            let mut log = NEVER;
            for i in seen {
                if a.other[i] == other {
                    log = self.log_share[i];
                    break;
                }
            }
            sum += log;
        }
        sum += self.log_prior[e];
        (-0.5 * f64::from(self.far(x, c)) - self.half[c]) + sum
    }

    /// §5.2: the likelihood of `region` at vertex `v` among its neighbours.
    pub fn likelihood(&self, labels: &[i32], v: usize, region: i32) -> f64 {
        let x = self.inputs(v);
        let of = |w: u32| {
            if w as usize == v {
                region
            } else {
                labels[w as usize]
            }
        };
        let mut sum = self.part(v, region, x, of);
        for &w in self.rings.within(v, 1) {
            sum += self.part(w as usize, labels[w as usize], x, of);
        }
        sum
    }

    /// The logarithm of region `other`'s share beside entry `e` in direction `d`.
    #[inline]
    fn beside(&self, e: usize, d: u8, other: i32) -> f64 {
        let a = self.atlas;
        let k = DIRECTIONS * e + usize::from(d);
        let seen = a.beside[k] as usize..a.beside[k + 1] as usize;
        (a.other[seen.clone()].iter())
            .position(|&o| o == other)
            .map_or(NEVER, |i| self.log_share[seen.start + i])
    }

    /// The likeliest of the regions of `v`'s place among its neighbours, its present one first.
    ///
    /// Of what a neighbour adds only the share of `v`'s own region changes with the region tried: the rest is looked
    /// up once, and added in the order of [`Laid::likelihood`], to the same bits.
    pub fn best(&self, labels: &[i32], v: usize) -> i32 {
        let near = self.rings.within(v, 1);
        let present = labels[v];
        let mut parts = [Part::NOTHING; MOST];
        if near.len() > MOST {
            return self.best_of_many(labels, v);
        }
        let x = self.inputs(v);
        for (part, &w) in parts.iter_mut().zip(near) {
            let w = w as usize;
            let around = self.rings.within(w, 1);
            if around.len() > MOST {
                return self.best_of_many(labels, v);
            }
            let regions = self.atlas.regions(self.place[w] as usize);
            let Some(e) = regions
                .into_iter()
                .find(|&e| self.atlas.region[e] == labels[w])
            else {
                continue;
            };
            let c = self.class[e];
            if c == NONE {
                continue;
            }
            let c = c as usize;
            part.entry = e as u32;
            part.own = -0.5 * f64::from(self.far(x, c)) - self.half[c];
            part.n = around.len() as u8;
            let directions = &self.direction[self.rings.places(w, 1)];
            for (k, (&u, &d)) in around.iter().zip(directions).enumerate() {
                if u as usize == v {
                    (part.at, part.direction) = (k as u8, d);
                } else {
                    part.log[k] = self.beside(e, d, labels[u as usize]);
                }
            }
        }
        let likelihood = |region: i32| -> f64 {
            let mut sum = 0f64;
            sum += self.part(v, region, x, |w| labels[w as usize]);
            for part in &parts[..near.len()] {
                sum += if part.entry == NONE {
                    NEVER
                } else {
                    let e = part.entry as usize;
                    let mut log = part.log;
                    log[usize::from(part.at)] = self.beside(e, part.direction, region);
                    let mut around = 0f64;
                    for l in &log[..usize::from(part.n)] {
                        around += l;
                    }
                    part.own + (around + self.log_prior[e])
                };
            }
            sum
        };
        self.largest(v, present, likelihood)
    }

    /// The region of `v`'s place with the largest likelihood, `present` first of equal ones.
    fn largest(&self, v: usize, present: i32, likelihood: impl Fn(i32) -> f64) -> i32 {
        let mut region = present;
        let mut most = likelihood(present);
        for e in self.atlas.regions(self.place[v] as usize) {
            let r = self.atlas.region[e];
            if r == present {
                continue;
            }
            let l = likelihood(r);
            if l > most {
                (most, region) = (l, r);
            }
        }
        region
    }

    /// [`Laid::best`] of a vertex with more neighbours than it has room for.
    fn best_of_many(&self, labels: &[i32], v: usize) -> i32 {
        self.largest(v, labels[v], |r| self.likelihood(labels, v, r))
    }
}

/// The most neighbours of a vertex that [`Laid::best`] has room for.
const MOST: usize = 12;

/// What a neighbour adds to a vertex's likelihoods.
#[derive(Clone, Copy)]
struct Part {
    /// Its region's entry; [`NONE`] for one that cannot be there.
    entry: u32,
    /// How many neighbours it has, which of them the vertex is, and in which direction.
    n: u8,
    at: u8,
    direction: u8,
    /// Its own density.
    own: f64,
    log: [f64; MOST],
}

impl Part {
    const NOTHING: Part = Part {
        entry: NONE,
        n: 0,
        at: 0,
        direction: 0,
        own: 0.0,
        log: [0.0; MOST],
    };
}

/// The surface's pieces of one region each (region 0 left out): their vertices, breadth first, from the first vertex
/// not in one yet.
pub fn pieces(labels: &[i32], rings: &Rings) -> Vec<Vec<u32>> {
    let mut seen = vec![false; labels.len()];
    let mut out = Vec::new();
    for v in 0..labels.len() {
        if seen[v] || labels[v] == 0 {
            continue;
        }
        seen[v] = true;
        let mut piece = vec![v as u32];
        let mut next = 0;
        while next < piece.len() {
            for &w in rings.within(piece[next] as usize, 1) {
                if !seen[w as usize] && labels[w as usize] == labels[v] {
                    seen[w as usize] = true;
                    piece.push(w);
                }
            }
            next += 1;
        }
        out.push(piece);
    }
    out
}

/// What a round over the islands did.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Round {
    pub pieces: usize,
    pub small: usize,
    pub changed: usize,
    /// Whether the numbers cut to whole ones choose otherwise somewhere (FS-1685).
    pub otherwise: bool,
}

/// §6: one round over the islands. `whole`: the likelihoods cut to whole numbers (FreeSurfer's).
pub fn islands(
    laid: &Laid<'_>,
    labels: &mut [i32],
    area: &[f32],
    least: f32,
    whole: bool,
) -> Round {
    let all = pieces(labels, laid.rings);
    let mut out = Round {
        pieces: all.len(),
        ..Round::default()
    };
    let sizes: Vec<f64> = all
        .iter()
        .map(|p| p.iter().map(|&v| f64::from(area[v as usize])).sum())
        .collect();
    let mut done = vec![false; all.len()];
    let mut moved = vec![false; labels.len()];
    for i in 0..all.len() {
        if done[i] {
            continue;
        }
        let region = labels[all[i][0] as usize];
        let same: Vec<usize> = (0..all.len())
            .filter(|&k| !done[k] && labels[all[k][0] as usize] == region)
            .collect();
        let largest = same.iter().fold(0f64, |a, &k| a.max(sizes[k]));
        for &k in &same {
            done[k] = true;
            if sizes[k] >= f64::from(least) * largest {
                continue;
            }
            out.small += 1;
            loop {
                let mut changed = 0;
                for &v in &all[k] {
                    let v = v as usize;
                    if moved[v] {
                        continue;
                    }
                    let mut best = [(f64::NEG_INFINITY, None); 2];
                    for &w in laid.rings.within(v, 1) {
                        let r = labels[w as usize];
                        if r == region {
                            continue;
                        }
                        let l = laid.likelihood(labels, v, r);
                        for (best, kept) in best.iter_mut().zip([l, l.trunc()]) {
                            if l > best.0 {
                                *best = (kept, Some(r));
                            }
                        }
                    }
                    let [exact, cut] = best;
                    out.otherwise |= exact.1 != cut.1;
                    let to = if whole { cut.1 } else { exact.1 };
                    if let Some(to) = to {
                        labels[v] = to;
                        moved[v] = true;
                        changed += 1;
                    }
                }
                out.changed += changed;
                if changed == 0 {
                    break;
                }
            }
        }
    }
    out
}

/// §7.2: one pass of the mode filter over the regions' table indices; how many vertices changed.
///
/// `index`: a region's place in the table; `most`: the largest index in use; `look`: the vertices to judge, on return
/// those that a next pass can change (one near a vertex that changed).
pub fn filter(
    labels: &mut [i32],
    rings: &Rings,
    index: impl Fn(i32) -> i32 + Sync,
    most: i32,
    look: &mut Vec<bool>,
) -> usize {
    let own: Vec<i32> = labels
        .par_iter()
        .with_min_len(4096)
        .map(|&l| index(l))
        .collect();
    let next: Vec<i32> = (0..labels.len())
        .into_par_iter()
        .with_min_len(1024)
        .map_init(Vec::<(i32, u32, i32)>::new, |counts, v| {
            if !look[v] {
                return labels[v];
            }
            let around = rings.within(v, rings.used(v));
            if own[v] >= 0 && around.iter().all(|&w| own[w as usize] == own[v]) {
                return labels[v];
            }
            counts.clear();
            let near = rings.within(v, rings.used(v)).iter().map(|&w| w as usize);
            for w in near.chain([v]) {
                let i = own[w];
                if i < 0 {
                    continue;
                }
                match counts.iter_mut().find(|c| c.0 == i) {
                    Some(c) => (c.1, c.2) = (c.1 + 1, labels[w]),
                    None => counts.push((i, 1, labels[w])),
                }
            }
            let mut best = (counts.iter().find(|c| c.0 == own[v])).map_or((0, 0), |c| (c.1, c.2));
            counts.sort_unstable_by_key(|c| c.0);
            for &(i, n, l) in counts.iter() {
                if (1..=most).contains(&i) && n > best.0 {
                    best = (n, l);
                }
            }
            best.1
        })
        .collect();
    let differs = |v: usize| labels[v] != next[v];
    let changed = (0..labels.len()).filter(|&v| differs(v)).count();
    *look = (0..labels.len())
        .into_par_iter()
        .with_min_len(4096)
        .map(|v| {
            let around = rings.within(v, rings.used(v));
            differs(v) || around.iter().any(|&w| differs(w as usize))
        })
        .collect();
    labels.copy_from_slice(&next);
    changed
}
