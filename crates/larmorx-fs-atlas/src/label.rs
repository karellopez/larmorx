// SPDX-License-Identifier: Apache-2.0
//! The label term (spec §4.8): at the hippocampus / white-matter boundary, each white-matter-like
//! node below a hippocampus node searches its column of the input for where its label lies, and
//! is pulled there along the row axis.
//!
//! Design (FREE): the regional classifiers are built once per node-grid point and kept; labels are
//! compared by log-density (the same order as the density); the nodes are searched on threads and
//! their results combined in node order.

use std::path::Path;

use std::collections::HashMap;

use rayon::prelude::*;

use crate::ca::table::Form;
use crate::careg::forms::RegionalOfMore;
use crate::gca::Atlas;
use crate::image::Image;
use crate::model::NO_CLASS;
use crate::reg::{P3, Reg};

fn is_wm_like(l: u16) -> bool {
    matches!(l, 2 | 41 | 7 | 46 | 186 | 187 | 251..=255 | 28 | 60)
}
fn is_hippo(l: u16) -> bool {
    matches!(l, 17 | 53)
}
fn is_csf_like(l: u16) -> bool {
    matches!(l, 4 | 5 | 43 | 44 | 14 | 15 | 24 | 122)
}
fn is_thalamus(l: u16) -> bool {
    matches!(l, 10 | 49)
}

/// A regional classifier (one input): its labels, ascending, and their densities; `NaN` for a label whose weights sum
/// to 0 (FS-276).
#[derive(Clone, Debug, Default)]
pub struct Regional {
    pub label: Vec<u16>,
    pub form: Vec<Form>,
    /// For every half step of brightness from 0 to 255 the class that wins everywhere in it ([`OPEN`]: not one alone;
    /// FREE: relay 51).
    sure: Vec<u8>,
}

/// A half step of brightness in which more than one class may win.
const OPEN: u8 = u8::MAX;
/// The half steps from 0 to 255.
const HALVES: usize = 510;

impl Regional {
    /// The regional classifier at node-grid point `c` (§4.8 step 1), with ventral DC and brain
    /// stem classes above 90 relabelled `wm`. Its sums and products in single precision.
    pub fn new(atlas: &Atlas, c: [usize; 3], wm: u16) -> Regional {
        let mut acc: Vec<(u16, [f32; 3])> = Vec::new();
        let nd = atlas.node_dims;
        for i in -1i64..=1 {
            for j in -1i64..=1 {
                for k in -1i64..=1 {
                    let q = [c[0] as i64 + i, c[1] as i64 + j, c[2] as i64 + k];
                    if (0..3).any(|a| q[a] < 0 || q[a] >= nd[a] as i64) {
                        continue;
                    }
                    let (qx, qy, qz) = (q[0] as usize, q[1] as usize, q[2] as usize);
                    let n = atlas.node_index(qx, qy, qz);
                    let pp = atlas.prior_index(
                        atlas.prior_of_node(qx, 0),
                        atlas.prior_of_node(qy, 1),
                        atlas.prior_of_node(qz, 2),
                    );
                    for cl in atlas.class_start[n] as usize..atlas.class_start[n + 1] as usize {
                        let l = atlas.class_label[cl];
                        let w = atlas.prior_weight(pp, l);
                        let m = atlas.class_mean[cl * atlas.ninputs];
                        let v = atlas.class_cov[cl * atlas.ncov()];
                        let at = acc.iter().position(|e| e.0 == l).unwrap_or_else(|| {
                            acc.push((l, [0.0; 3]));
                            acc.len() - 1
                        });
                        for (s, v) in acc[at].1.iter_mut().zip([w, w * m, w * v]) {
                            *s += v;
                        }
                    }
                }
            }
        }
        acc.sort_by_key(|e| e.0);
        let mut r = Regional::default();
        for (l, [w, sm, sv]) in acc {
            // (times the weights' reciprocal, kept in single precision: a mean's last place decides a tie)
            let share = (1.0 / f64::from(w)) as f32;
            let (m, v) = (sm * share, sv * share);
            let bright = matches!(l, 16 | 28 | 60) && m > 90.0;
            r.label.push(if bright { wm } else { l });
            r.form.push(Form::new(m, v));
        }
        r.sure = r.winners();
        r
    }

    /// [`Regional::sure`]: a class wins a half step for certain where the least of its log-densities there is above every
    /// other class's largest by more than their roundings.
    fn winners(&self) -> Vec<u8> {
        if self.form.len() >= usize::from(OPEN) {
            return Vec::new();
        }
        // (a parabola's largest and least over the step: at its top where that lies inside, else at the ends)
        let ends = |form: &Form, from: f64, to: f64| {
            let (a, b) = (form.log_density(from), form.log_density(to));
            let top = form.log_density(form.mean.clamp(from, to));
            (a.min(b), a.max(b).max(top))
        };
        let of = |k: usize| {
            let (from, to) = (0.5 * k as f64, 0.5 * (k + 1) as f64);
            let all: Vec<(f64, f64)> = self.form.iter().map(|f| ends(f, from, to)).collect();
            let sure = |i: &usize| {
                let least = all[*i].0;
                let others = all.iter().enumerate().filter(|(j, _)| j != i);
                least > -600.0
                    && others
                        .into_iter()
                        .all(|(_, o)| o.1 + 1e-4 * (1.0 + o.1.abs()) < least)
            };
            (0..all.len()).find(sure).map_or(OPEN, |i| i as u8)
        };
        (0..HALVES).map(of).collect()
    }

    /// The most likely label at `v`: the largest density over the classes in order, a later class
    /// winning ties; an undefined density never wins, unless it is the first class's (FS-276).
    /// (FREE: their logarithms are compared, the densities themselves where two are all but alike or
    /// one is too small for a number.)
    pub fn most_likely(&self, v: f64) -> u16 {
        const ALIKE: f64 = 1e-9;
        const TINY: f64 = -690.0;
        // (a brightness is not negative; NaN and everything past the table goes the long way)
        if v >= 0.0
            && let Some(&k) = self.sure.get((2.0 * v) as usize)
            && k != OPEN
        {
            return self.label[usize::from(k)];
        }
        let (mut best, mut most) = (0usize, f64::NEG_INFINITY);
        for (i, form) in self.form.iter().enumerate() {
            let log = form.log_density(v);
            if i == 0 && log.is_nan() {
                return self.label[0];
            }
            let wins = if (log - most).abs() < ALIKE || (log.max(most) < TINY && i > 0) {
                form.density(v) >= self.form[best].density(v)
            } else {
                log > most
            };
            if i == 0 || wins {
                (best, most) = (i, log);
            }
        }
        self.label.get(best).copied().unwrap_or(0)
    }
}

/// The label term's state: the regional classifiers built so far, and what it last gave: the label nodes
/// (ascending, with those the front-back check took out) and the gradient's `y` components it sets,
/// 0 at every other node. (FREE, relay 39: a gradient visits only these nodes, not the grid.)
#[derive(Default)]
pub struct LabelTerm {
    cache: HashMap<(usize, u16), Regional>,
    /// The same of several inputs.
    more: HashMap<(usize, u16), RegionalOfMore>,
    nodes: Vec<usize>,
    g: Vec<f64>,
    /// The nodes to search for these labels and this atlas, once they are looked for.
    searched: Option<Vec<Searched>>,
}

/// A node the term searches: its place, its atlas node, that one's place, the white matter it is measured by and its
/// class.
type Searched = (usize, usize, [usize; 3], u16, usize);

/// A component of the direction with a part added, kept in single precision as FreeSurfer keeps it.
fn plus(g: f64, part: f64) -> f64 {
    f64::from((g + part) as f32)
}

/// The next place of a search: a tenth of a voxel on, added in double and kept in single precision (FreeSurfer's way
/// of adding: thirty-five of its steps from -10 / 3 end a last place below what single precision alone gives).
fn a_tenth_on(t: f32) -> f32 {
    (f64::from(t) + 0.1) as f32
}

/// One searched node's result.
struct Found {
    node: usize,
    dist: f64,
    /// A point put by hand decided it.
    manual: bool,
}

impl LabelTerm {
    #[allow(clippy::too_many_arguments)]
    /// The label term (§4.8) at the current positions: the label nodes and their distances (`dist` and
    /// `marked`, those of the last call or cleared), the gradient's `y` components, and the label energy. `before`: what
    /// stands in a node's `y` component when the term comes to it.
    pub fn compute(
        &mut self,
        reg: &Reg,
        atlas: &Atlas,
        dist: &mut [f64],
        marked: &mut [bool],
        l_label: f64,
        label_dist: f64,
        before: &dyn Fn(usize) -> f64,
    ) -> f64 {
        let [nx, ny, nz] = reg.dims;
        let h = reg.image.dims[1] as f64;
        let idx = |x: usize, y: usize, z: usize| (x * ny + y) * nz + z;
        // the nodes searched (step 1)
        let find = || -> Vec<Searched> {
            (0..nx)
                .into_par_iter()
                .flat_map_iter(|x| {
                    let mut out = Vec::new();
                    for y in 1..ny.saturating_sub(1) {
                        for z in 0..nz {
                            let i = idx(x, y, z);
                            if !is_wm_like(reg.label[i]) || !is_hippo(reg.label[idx(x, y - 1, z)]) {
                                continue;
                            }
                            let c = [
                                atlas.node_of_prior(x, 0),
                                atlas.node_of_prior(y, 1),
                                atlas.node_of_prior(z, 2),
                            ];
                            let wm: u16 = if reg.label[i] == 2 { 2 } else { 41 };
                            let cn = atlas.node_index(c[0], c[1], c[2]);
                            let Some(gwm) = (atlas.class_start[cn] as usize
                                ..atlas.class_start[cn + 1] as usize)
                                .find(|&k| atlas.class_label[k] == wm)
                            else {
                                continue;
                            };
                            out.push((i, cn, c, wm, gwm));
                        }
                    }
                    out
                })
                .collect()
        };
        let cands = self.searched.take().unwrap_or_else(find);
        for &(_, cn, c, wm, _) in &cands {
            if reg.several() {
                let made = || RegionalOfMore::new(atlas, c, wm);
                self.more.entry((cn, wm)).or_insert_with(made);
            } else {
                let made = || Regional::new(atlas, c, wm);
                self.cache.entry((cn, wm)).or_insert_with(made);
            }
        }
        let (cache, more) = (&self.cache, &self.more);
        let img: &Image = reg.image;
        let found: Vec<Found> = cands
            .par_iter()
            .filter(|c| {
                let yy = reg.pos[c.0][1];
                yy != 0.0 && yy != h - 1.0
            })
            .map(|&(i, cn, _c, wm, gwm)| {
                let p = reg.pos[i];
                let lab = reg.label[i];
                let at = |yv: f64| f64::from(img.sample_single([p[0], yv, p[2]]));
                let values = |yv: f64| {
                    let mut v = Vec::new();
                    reg.values_single([p[0], yv, p[2]], &mut v);
                    v
                };
                // the region's most likely label where the image has the node's column at `yv`
                let (one, all) = (cache.get(&(cn, wm)), more.get(&(cn, wm)));
                let likely = |yv: f64| match (one, all) {
                    (Some(r), _) => r.most_likely(at(yv)),
                    (_, Some(r)) => r.most_likely(&values(yv)),
                    _ => 0,
                };
                let twm_test = |yv: f64| -> bool {
                    // (it is given the place in single precision)
                    let yv = f64::from(yv as f32);
                    let mut count = 0;
                    for k in 1..=5 {
                        let yy = yv - k as f64;
                        if yy < 0.0 {
                            break;
                        }
                        let l = likely(yy);
                        if is_wm_like(l) || is_thalamus(l) {
                            count += 1;
                        }
                    }
                    for k in 1..=5 {
                        let yy = yv + k as f64;
                        if yy < 0.0 || yy >= h {
                            break;
                        }
                        let l = likely(yy);
                        if is_wm_like(l) || is_thalamus(l) {
                            count += 1;
                        } else {
                            break;
                        }
                    }
                    count <= 3
                };
                let big = label_dist + 1.0;
                let mut best = big;
                let mut nv = 0;
                let mut above = false;
                let point = |yv: f64| {
                    let points = reg.temporal.as_ref();
                    points.is_some_and(|m| m.at([p[0], yv, p[2]]))
                };
                let mut manual = false;
                let mut t = -label_dist as f32;
                while (t as f64) <= label_dist {
                    let tt = t as f64;
                    let yv = p[1] + tt;
                    if yv >= h - 1.0 || yv <= 0.0 {
                        break;
                    }
                    if point(yv) {
                        (best, manual) = (tt, true);
                        break;
                    }
                    let l = likely(yv);
                    if tt < 0.0 {
                        if is_csf_like(l) {
                            nv += 1;
                        } else if nv < 30 {
                            nv = 0;
                        }
                    }
                    if is_csf_like(l) && nv > 20 && tt < 0.0 {
                        best = big;
                    }
                    if l == lab {
                        if tt < 0.0 {
                            above = true;
                        }
                        if tt.abs() < best.abs() && twm_test(yv) {
                            best = tt;
                        }
                    }
                    t = a_tenth_on(t);
                }
                if nv > 0 && !above {
                    best = big;
                }
                let found_by_hand = manual && best <= label_dist;
                // the refinement by the white matter's own log-density
                // (its squared distance in single precision, as every density's)
                let white = Form::new(
                    atlas.class_mean[gwm * atlas.ninputs],
                    atlas.class_cov[gwm * atlas.ncov()],
                );
                let mut refine = |from: f64, to: f64, points: bool| -> Option<f64> {
                    let mut bt: Option<(f64, f64)> = None;
                    // (both ends in single precision: from 0.0000019 the tenth place on, 1.0000019, is the last one)
                    let (mut t, to) = (from as f32, to as f32);
                    while t <= to {
                        let yv = p[1] + t as f64;
                        if yv >= h - 1.0 || yv <= 0.0 {
                            break;
                        }
                        let s = if points && point(yv) {
                            manual = true;
                            0.0
                        } else {
                            match &reg.forms {
                                Some(forms) if reg.several() => {
                                    -0.5 * (forms.logdet[gwm] + forms.squared(gwm, &values(yv)))
                                }
                                _ => white.log_density(at(yv)),
                            }
                        };
                        if bt.is_none_or(|(_, b)| s > b) {
                            bt = Some((t as f64, s));
                        }
                        t = a_tenth_on(t);
                    }
                    bt.map(|(t, _)| t)
                };
                if found_by_hand {
                } else if best > label_dist {
                    best = refine(-label_dist / 3.0, label_dist / 3.0, false).unwrap_or(0.0);
                } else if let Some(t) = refine(best - 1.0, best + 1.0, true) {
                    best = t;
                }
                Found {
                    node: i,
                    dist: best,
                    manual,
                }
            })
            .collect();
        self.searched = Some(cands);
        let mut g = std::mem::take(&mut self.g);
        g.resize(dist.len(), 0.0);
        for &i in &self.nodes {
            (dist[i], marked[i], g[i]) = (0.0, false, 0.0);
        }
        let stood = |i: usize, marked: &[bool], g: &mut [f64]| {
            if !marked[i] {
                g[i] = before(i);
            }
        };
        // the label nodes, ascending (every later step visits only them, in the same order as a
        // scan of the whole grid would)
        let mut nodes: Vec<usize> = Vec::new();
        let mut by_hand = Vec::new();
        for f in &found {
            let d = f.dist;
            if d.abs() < f32::EPSILON as f64 {
                continue;
            }
            let (x, y, z) = (f.node / (ny * nz), (f.node / nz) % ny, f.node % nz);
            stood(f.node, marked, &mut g);
            marked[f.node] = true;
            dist[f.node] = d;
            nodes.push(f.node);
            let below = idx(x, y + 1, z);
            let up = idx(x, y - 1, z);
            let beside = l_label * if f.manual { d } else { d.clamp(-1.0, 1.0) };
            if f.manual {
                by_hand.extend([f.node, up]);
            }
            if is_wm_like(reg.label[below]) {
                stood(below, marked, &mut g);
                marked[below] = true;
                dist[below] = d;
                g[below] = plus(g[below], beside);
                nodes.push(below);
            }
            stood(up, marked, &mut g);
            marked[up] = true;
            dist[up] = d;
            g[up] = plus(g[up], beside);
            nodes.push(up);
        }
        nodes.sort_unstable();
        nodes.dedup();
        // step 2: the outliers, then the fill
        let (trusted, removed_all) =
            remove_outliers(&nodes, &by_hand, marked, dist, &mut g, [nx, ny, nz]);
        let (filled, fill_passes) = fill(&nodes, marked, &trusted, dist, [nx, ny, nz]);
        // step 3: the gradient
        let area_ok = |i: usize| {
            let (x, y, z) = (i / (ny * nz), (i / nz) % ny, i % nz);
            reg.counts(i) && ((x + 1 < nx && y + 1 < ny && z + 1 < nz) || (x > 0 && y > 0 && z > 0))
        };
        for &i in &nodes {
            if marked[i] && area_ok(i) {
                g[i] = plus(g[i], l_label * dist[i].clamp(-1.0, 1.0));
            }
        }
        // a diagnostic (LARMORX_CAREG_DUMP_LABEL=<file>, relay 39): the label nodes before the check of the
        // run's first label term: x y z, the gradient's y, the distance, whether trusted
        if let Some(file) = crate::diag::switch("LARMORX_CAREG_DUMP_LABEL")
            && !Path::new(&file).exists()
        {
            let text: String = nodes
                .iter()
                .map(|&i| {
                    let (x, y, z) = (i / (ny * nz), (i / nz) % ny, i % nz);
                    format!("{x} {y} {z} {:e} {:e} {}\n", g[i], dist[i], trusted[i])
                })
                .collect();
            let _ = std::fs::write(&file, text);
        }
        front_back_check(&nodes, marked, dist, &g, [nx, ny, nz]);
        // (the energy is summed in single precision, in the grid's order: §4.4)
        let mut energy = 0f32;
        for &i in &nodes {
            if !marked[i] {
                continue;
            }
            if area_ok(i) {
                g[i] = f64::from((l_label * dist[i]) as f32);
                energy += (l_label * dist[i]).abs() as f32;
            } else {
                energy += dist[i].abs() as f32;
            }
        }
        if crate::descent::trace() {
            let left = nodes
                .iter()
                .filter(|&&i| marked[i] && reg.label[i] == 17)
                .count();
            let right = nodes
                .iter()
                .filter(|&&i| marked[i] && reg.label[i] == 53)
                .count();
            eprintln!(
                "trace labelterm searched {} nodes {} removed {removed_all} filled {} passes {fill_passes} hippo-left {left} hippo-right {right}",
                found.len(),
                nodes.len(),
                filled.iter().filter(|&&v| v).count()
            );
        }
        let _ = NO_CLASS;
        (self.nodes, self.g) = (nodes, g);
        f64::from(energy)
    }

    /// The nodes have other labels now.
    pub(crate) fn relabelled(&mut self) {
        self.searched = None;
    }

    /// Its nodes and their pulls for those of another place, whose marks and distances go with them.
    pub(crate) fn swap_nodes(&mut self, nodes: &mut Vec<usize>, g: &mut Vec<f64>) {
        std::mem::swap(&mut self.nodes, nodes);
        std::mem::swap(&mut self.g, g);
    }

    /// The gradient's `y` components as the label term leaves them, at its nodes of `slab`, a run of nodes from `from`
    /// on.
    pub fn put_in(&self, from: usize, slab: &mut [P3]) {
        let to = from + slab.len();
        let first = self.nodes.partition_point(|&i| i < from);
        for &i in self.nodes[first..].iter().take_while(|&&i| i < to) {
            slab[i - from][1] = self.g[i];
        }
    }

    /// The sum of its part's lengths (a diagnostic).
    pub fn length(&self) -> f64 {
        self.nodes.iter().map(|&i| self.g[i].abs()).sum()
    }
}

/// §4.8 step 2's outliers (rounds, at most 100): of the label nodes `nodes` (ascending), those whose
/// distance scatters most from their neighbourhood's (the first 5 %) are removed when a node near them has
/// a smaller distance of the other sign, more than 3 away: their distance 0 and what the search had added
/// to their gradient gone, with the label nodes just below and above them. Returns which nodes are
/// still trusted and how many were removed.
fn remove_outliers(
    nodes: &[usize],
    by_hand: &[usize],
    marked: &[bool],
    dist: &mut [f64],
    g: &mut [f64],
    dims: [usize; 3],
) -> (Vec<bool>, usize) {
    let [nx, ny, nz] = dims;
    let idx = |x: usize, y: usize, z: usize| (x * ny + y) * nz + z;
    let mut trusted = marked.to_vec();
    // relay 39: with the sums kept (LARMORX_CAREG_X=KEEPSUMS, a diagnostic: this crate until then) 26 of
    // ds000005-sub-01's 731 label nodes differ from FreeSurfer's, as the front-back check then sees
    // the sign of a distance that is no more; without them none does, on six heads
    let kept = f64::from(u8::from(crate::descent::experiment("KEEPSUMS")));
    let mut removed_all = 0;
    for _ in 0..100 {
        let mut sd: Vec<(f32, usize)> = Vec::new();
        for &i in nodes {
            let d = dist[i];
            if d == 0.0 {
                continue;
            }
            let (x, y, z) = (i / (ny * nz), (i / nz) % ny, i % nz);
            let mut s = 0.0f32;
            let mut c = 0;
            for dx in -2i64..=2 {
                for dy in -2i64..=2 {
                    for dz in -2i64..=2 {
                        let q = [x as i64 + dx, y as i64 + dy, z as i64 + dz];
                        if q[0] < 0
                            || q[1] < 0
                            || q[2] < 0
                            || q[0] >= nx as i64
                            || q[1] >= ny as i64
                            || q[2] >= nz as i64
                        {
                            continue;
                        }
                        let dq = dist[idx(q[0] as usize, q[1] as usize, q[2] as usize)];
                        if dq != 0.0 {
                            let e = (dq - d) as f32;
                            s += e * e;
                            c += 1;
                        }
                    }
                }
            }
            let s = (s / c as f32).sqrt();
            if (0.001..=1e10).contains(&s) {
                sd.push((s, i));
            }
        }
        sd.sort_by(|a, b| b.0.total_cmp(&a.0).then(b.1.cmp(&a.1)));
        let take = (sd.len() as f64 * 0.05).ceil() as usize;
        let mut removed = 0;
        for &(_, i) in sd.iter().take(take) {
            if !marked[i] || by_hand.contains(&i) {
                continue;
            }
            let d = dist[i];
            let (x, y, z) = (i / (ny * nz), (i / nz) % ny, i % nz);
            let mut out = false;
            'q: for dx in -2i64..=2 {
                for dy in -2i64..=2 {
                    for dz in -2i64..=2 {
                        let q = idx(
                            (x as i64 + dx).clamp(0, nx as i64 - 1) as usize,
                            (y as i64 + dy).clamp(0, ny as i64 - 1) as usize,
                            (z as i64 + dz).clamp(0, nz as i64 - 1) as usize,
                        );
                        let dq = dist[q];
                        if dq != 0.0
                            // (their difference in single precision: 2.2 and -0.8 are 3 apart, not more)
                            && (dq as f32 - d as f32).abs() > 3.0
                            && d.abs() > dq.abs()
                            && dq.signum() != d.signum()
                        {
                            out = true;
                            break 'q;
                        }
                    }
                }
            }
            if out {
                removed += 1;
                dist[i] = 0.0;
                trusted[i] = false;
                g[i] *= kept;
                for q in [y.checked_add(1).filter(|&v| v < ny), y.checked_sub(1)]
                    .into_iter()
                    .flatten()
                {
                    let qi = idx(x, q, z);
                    if marked[qi] && !by_hand.contains(&qi) {
                        dist[qi] = 0.0;
                        trusted[qi] = false;
                        g[qi] *= kept;
                    }
                }
            }
        }
        removed_all += removed;
        if removed == 0 {
            break;
        }
    }
    (trusted, removed_all)
}

/// §4.8 step 3's front-back check: over the label nodes, x from the last to the first, then y, then z, a
/// node whose gradient `g` (its y component, as the search, the outliers and step 3's first part left
/// it) points against those of both its neighbours along x, or along z, is a label node no more: neighbours
/// that are label nodes still, and along z only when those along x are.
fn front_back_check(
    nodes: &[usize],
    marked: &mut [bool],
    dist: &mut [f64],
    g: &[f64],
    dims: [usize; 3],
) {
    let [nx, ny, nz] = dims;
    let idx = |x: usize, y: usize, z: usize| (x * ny + y) * nz + z;
    let mut order = nodes.to_vec();
    order.sort_unstable_by_key(|&i| (nx - 1 - i / (ny * nz), i % (ny * nz)));
    for &i in &order {
        let (x, y, z) = (i / (ny * nz), (i / nz) % ny, i % nz);
        if !marked[i] || x == 0 || x + 1 >= nx {
            continue;
        }
        let (a, b) = (idx(x - 1, y, z), idx(x + 1, y, z));
        if !(marked[a] && marked[b]) {
            continue;
        }
        if opposed(g[i], g[a], g[b]) {
            dist[i] = 0.0;
            marked[i] = false;
        } else if z > 0 && z + 1 < nz {
            let (a, b) = (idx(x, y, z - 1), idx(x, y, z + 1));
            // (a neighbour that went before is no label node any more, relay 39)
            let label_nodes = marked[a] && marked[b] || crate::descent::experiment("KEEPSUMS");
            if label_nodes && opposed(g[i], g[a], g[b]) {
                dist[i] = 0.0;
                marked[i] = false;
            }
        }
    }
}

/// Whether a label node's gradient points against those of both its neighbours along an axis.
fn opposed(own: f64, before: f64, after: f64) -> bool {
    before * after > 0.0 && before * own < 0.0
}

/// §4.8 step 2's fill (passes, at most 100): every untrusted label node with at least one
/// trusted or already-filled node in its 3 x 3 x 3 neighbourhood (indices clamped) takes the mean
/// of their distances as they stood at the pass's start, and counts as filled from the next pass
/// (a filled node is filled again in every later pass, its own value counted); the passes stop when
/// the largest change in one is below 0.05. `nodes`: the label nodes, ascending. Returns the filled
/// nodes and the passes made.
fn fill(
    nodes: &[usize],
    marked: &[bool],
    trusted: &[bool],
    dist: &mut [f64],
    dims: [usize; 3],
) -> (Vec<bool>, usize) {
    let [nx, ny, nz] = dims;
    let idx = |x: usize, y: usize, z: usize| (x * ny + y) * nz + z;
    let mut filled = vec![false; dist.len()];
    let mut fill_passes = 0;
    // the distances as they stand at each pass's start (only the label nodes' change)
    let mut snapshot = vec![0.0f64; dist.len()];
    for _ in 0..100 {
        for &i in nodes {
            snapshot[i] = dist[i];
        }
        let mut change = 0.0f64;
        let mut newly = Vec::new();
        // every untrusted label node, the filled ones again in every pass (their values
        // relax until the largest change is below 0.05; relay 35: filling each node once moved
        // the first step's energy by 1.6e-4 on ds005454-sub-16)
        for &i in nodes {
            if !marked[i] || trusted[i] {
                continue;
            }
            let (x, y, z) = (i / (ny * nz), (i / nz) % ny, i % nz);
            let mut s = 0.0;
            let mut c = 0;
            for dx in -1i64..=1 {
                for dy in -1i64..=1 {
                    for dz in -1i64..=1 {
                        let q = idx(
                            (x as i64 + dx).clamp(0, nx as i64 - 1) as usize,
                            (y as i64 + dy).clamp(0, ny as i64 - 1) as usize,
                            (z as i64 + dz).clamp(0, nz as i64 - 1) as usize,
                        );
                        if trusted[q] || filled[q] {
                            s += snapshot[q];
                            c += 1;
                        }
                    }
                }
            }
            if c > 0 {
                let v = f64::from((s / c as f64) as f32);
                change = change.max((v - snapshot[i]).abs());
                dist[i] = v;
                newly.push(i);
            }
        }
        fill_passes += 1;
        for i in newly {
            filled[i] = true;
        }
        if change < 0.05 {
            break;
        }
    }
    (filled, fill_passes)
}

#[cfg(test)]
mod tests {
    /// The front-back check: on a line of label nodes along x the ones that point against both their
    /// neighbours go, from the last to the first; a node beside one that went stays (its neighbour is no
    /// label node any more), and so do the line's ends.
    #[test]
    fn front_back_check_order() {
        let run = |v: &[f64], marked: &mut Vec<bool>, dims: [usize; 3]| {
            let nodes: Vec<usize> = (0..v.len()).filter(|&i| marked[i]).collect();
            let mut dist: Vec<f64> = marked.iter().map(|&m| f64::from(u8::from(m))).collect();
            super::front_back_check(&nodes, marked, &mut dist, v, dims);
            for (d, m) in dist.iter().zip(marked.iter()) {
                assert!(*m || *d == 0.0);
            }
        };
        let mut marked = vec![true; 7];
        run(
            &[1.0, -0.5, 2.0, -1.0, 0.5, 0.25, -3.0],
            &mut marked,
            [7, 1, 1],
        );
        assert_eq!(marked, [true, false, true, false, true, true, true]);
        // along z when both neighbours along x are label nodes that do not oppose the node
        let dims = [3, 1, 3];
        let mut v = [-1.0; 9];
        v[4] = 1.0; // the middle node against all of its four neighbours
        v[1] = 1.0; // but one: its neighbours along x disagree
        let mut marked = vec![true; 9];
        run(&v, &mut marked, dims);
        assert!(!marked[4]);
        let mut marked = vec![true; 9];
        marked[1] = false; // no label node beside it along x: left alone, along z too
        run(&v, &mut marked, dims);
        assert!(marked[4]);
        // and along z a neighbour that went before is none: every other one of a row goes
        let mut v = [0.0; 15];
        v[..5].fill(1.0);
        v[10..].fill(-1.0);
        v[5..10].copy_from_slice(&[1.0, -1.0, 1.0, -1.0, 1.0]);
        let mut marked = vec![true; 15];
        run(&v, &mut marked, [3, 1, 5]);
        assert_eq!(marked[5..10], [true, false, true, false, true]);
    }

    /// An outlier loses its distance and what the search had added to its gradient, and so do the label
    /// nodes just below and above it (relay 39); the others keep theirs.
    #[test]
    fn outliers_lose_their_gradient() {
        let dims = [1usize, 5, 6];
        let nodes: Vec<usize> = (0..30).filter(|i| (1..4).contains(&(i / 6))).collect();
        let marked: Vec<bool> = (0..30).map(|i| nodes.contains(&i)).collect();
        let mut dist: Vec<f64> = marked.iter().map(|&m| f64::from(u8::from(m))).collect();
        let mut g = vec![1.0; 30];
        for y in 1..4 {
            dist[y * 6 + 2] = -6.0; // a column far off, of the other sign
        }
        let (trusted, removed) =
            super::remove_outliers(&nodes, &[], &marked, &mut dist, &mut g, dims);
        assert!(removed > 0);
        for &i in &nodes {
            let far = i % 6 == 2;
            assert_eq!(trusted[i], !far, "{i}");
            assert_eq!(dist[i], if far { 0.0 } else { 1.0 }, "{i}");
            assert_eq!(g[i], if far { 0.0 } else { 1.0 }, "{i}");
        }
    }

    /// A node put by hand is never an outlier, nor is the one above it; the one below goes with its column.
    #[test]
    fn nodes_put_by_hand_stay() {
        let dims = [1usize, 1, 9];
        let nodes: Vec<usize> = (1..8).collect();
        let marked: Vec<bool> = (0..9).map(|i| nodes.contains(&i)).collect();
        let far = |by_hand: &[usize]| {
            let mut dist: Vec<f64> = marked.iter().map(|&m| f64::from(u8::from(m))).collect();
            dist[4] = -6.0;
            let mut g = vec![1.0; 9];
            super::remove_outliers(&nodes, by_hand, &marked, &mut dist, &mut g, dims);
            dist[4]
        };
        assert_eq!(far(&[]), 0.0);
        assert_eq!(far(&[4]), -6.0);
    }

    /// The fill relaxes (relay 35): on a line of seven label nodes, trusted at the ends (1 and 3),
    /// the five between reach the spec's values after seven passes (each filled node filled again
    /// in every pass, not once).
    #[test]
    fn fill_relaxes() {
        let dims = [1usize, 1, 7];
        let nodes: Vec<usize> = (0..7).collect();
        let marked = vec![true; 7];
        let mut trusted = vec![false; 7];
        trusted[0] = true;
        trusted[6] = true;
        let mut dist = vec![0.0f64; 7];
        dist[0] = 1.0;
        dist[6] = 3.0;
        let (filled, passes) = super::fill(&nodes, &marked, &trusted, &mut dist, dims);
        assert_eq!(passes, 7);
        assert_eq!(filled.iter().filter(|&&v| v).count(), 5);
        let want = [
            1.0,
            1.2345679012345678,
            1.567901234567901,
            1.9999999999999996,
            2.432098765432099,
            2.765432098765432,
            3.0,
        ];
        for (a, b) in dist.iter().zip(want) {
            assert!((a - b).abs() < 1e-6, "{dist:?}");
        }
    }
}
