// SPDX-License-Identifier: Apache-2.0
//! The registration's quick way (relay 51): what recon-all's options ask for, built for speed, by default.
//!
//! `--upstream-defects reproduce` takes FreeSurfer's own arithmetic, every sum and rounding as it makes them, and so its
//! morph to the last bit ([`Reg::searched_step`], [`Reg::energy`], [`Reg::gradient`]). Here the terms, the schedule and
//! the rules are the same, but the numbers are made the cheapest way that keeps them right to about single precision:
//!
//! - a look at the places ([`Reg::look`]) gives their energy and their direction in one pass ([`cells`], [`pull`]);
//!   a step's energy is looked for anyway, and the next step starts from the same places;
//! - a search tries several sizes in one pass, a cell's volume along the line being a cubic ([`cells::Gap`]);
//! - a direction smoothed over many nodes is made on a coarser grid ([`smoothing`]);
//! - a step taken back leaves the direction as it was.
//!
//! The morph is one for any number of threads and on every processor: each slab's sums are its own and are added in the
//! grid's order, and the lanes are the same in every copy.

pub mod cells;
mod lanes;
pub mod pull;
pub mod smoothing;

use rayon::prelude::*;

use crate::descent::{
    RegSettings, bracket, experiment, parabola_minimum, refinement_sizes, trace_search,
};
use crate::image::gaussian_kernel;
use crate::reg::{D3, Energy, P3, Pool, Reg, Weights, total};
use cells::{
    Bend, BendFill, BendTask, Cells, Displaced, Fill, FillLine, Finish, Gap, LineTask, Part, Slab,
    Task, Trial,
};
use larmorx_core::wide;
use pull::{Likely, Places, Pull, Trials};
use smoothing::Coarse;

/// What the quick way keeps between its calls.
#[derive(Default)]
pub struct Quick {
    /// Whether it is asked for.
    pub on: bool,
    cells: Option<Cells>,
    likely: Vec<Likely>,
    /// The label term where the nodes are, beside the last direction's: its nodes' marks and distances.
    marks: Vec<bool>,
    dist: Vec<f64>,
    nodes: Vec<usize>,
    pulls: Vec<f64>,
    label_energy: f64,
    /// Whether the last look was at the places as they are and its direction is not taken yet.
    ready: bool,
    /// The energy there with the label term of its own direction.
    start: Energy,
    smoothings: Vec<(i32, Smoothing)>,
    bufs: smoothing::Bufs,
    tasks: Pool<Task>,
    line_tasks: Pool<LineTask>,
    bend_tasks: Pool<BendTask>,
}

/// How the directions of a level are smoothed.
enum Smoothing {
    None,
    Coarse(Coarse),
    Plain(Vec<f32>),
}

impl Quick {
    /// The original volumes, or the nodes with a likelihood, are others now.
    pub(crate) fn forget(&mut self) {
        self.cells = None;
        self.likely = Vec::new();
        self.ready = false;
    }
}

/// The slabs of a task: few enough that the threads share the work evenly, and enough that the slab looked at twice at
/// either end of a task is a small part of it.
fn slabs_a_task(nx: usize) -> usize {
    match rayon::current_num_threads() {
        1 => nx,
        n => (nx / (3 * n)).clamp(4, 24),
    }
}

impl Reg<'_> {
    /// Whether a descent with the weights `w` can go the quick way.
    pub(crate) fn quick_way(&mut self, w: &Weights, s: &RegSettings) -> bool {
        let usual = self.quick.on
            && !experiment("SLOW")
            && !self.several()
            && !w.extra.any()
            && w.extra.likelihood == 0.0
            && self.invalid.is_empty()
            && self.drawn_to.is_empty()
            && self.pulled.is_empty()
            && self.temporal.is_none()
            && self.slopes.is_none()
            && s.uncompress.is_none()
            && w.l_ll != 0.0
            && w.l_jacobian != 0.0
            && w.l_smoothness != 0.0
            && self.dims.iter().all(|&n| n >= 3);
        if !usual {
            return false;
        }
        if self.quick.cells.as_ref().is_none_or(|c| c.k != w.exp_k) {
            self.quick.cells = Cells::new(w.exp_k, &self.a1o, &self.a2o);
        }
        if self.quick.likely.is_empty() {
            self.quick.likely = self.likelihood_lists();
        }
        self.quick.ready = false;
        self.quick.cells.is_some()
    }

    /// The energy at the places as they are, with the label term of the last direction ([`Reg::energy`]'s), and all
    /// that the next direction needs ([`Reg::looked`]).
    pub(crate) fn look(&mut self, w: &Weights) -> Energy {
        let mut q = std::mem::take(&mut self.quick);
        let labelled = w.l_label != 0.0 && self.atlas.is_some();
        let pt = crate::prof::start();
        if labelled && let Some(atlas) = self.atlas.take() {
            let mut term = std::mem::take(&mut self.label_term);
            q.marks.resize(self.pos.len(), false);
            q.dist.resize(self.pos.len(), 0.0);
            term.swap_nodes(&mut q.nodes, &mut q.pulls);
            q.label_energy = term.compute(
                self,
                &atlas,
                &mut q.dist,
                &mut q.marks,
                w.l_label,
                self.label_dist,
                &|_| 0.0,
            );
            term.swap_nodes(&mut q.nodes, &mut q.pulls);
            self.label_term = term;
            self.atlas = Some(atlas);
            self.counters.label_term_calls += 1;
        } else {
            q.label_energy = self.label_energy;
        }
        crate::prof::add(0, pt);
        let pt = crate::prof::start();
        let [nx, ny, nz] = self.dims;
        let plane = ny * nz;
        let mut spool = std::mem::take(self.spool());
        for c in &mut spool[..3] {
            c.resize(self.pos.len(), 0.0);
        }
        let marks = [
            &self.label_node[..],
            if labelled {
                &q.marks[..]
            } else {
                &self.label_node[..]
            },
        ];
        let of = Looked {
            reg: self,
            w,
            marks,
            label: labelled.then_some((&q.nodes[..], &q.pulls[..])),
            cells: q.cells.as_ref().expect("the cells"),
            likely: &q.likely,
        };
        let chunk = slabs_a_task(nx);
        let [c0, c1, c2, _] = &mut spool;
        let parts: Vec<Vec<[f64; 4]>> = c0
            .par_chunks_mut(plane * chunk)
            .zip(c1.par_chunks_mut(plane * chunk))
            .zip(c2.par_chunks_mut(plane * chunk))
            .enumerate()
            .map(|(c, ((c0, c1), c2))| {
                let mut t = q.tasks.take(Task::default);
                let sums = of.slabs(c * chunk, &mut t, [c0, c1, c2]);
                q.tasks.put(t);
                sums
            })
            .collect();
        *self.spool() = spool;
        let mut e = Energy::default();
        let (mut next, mut folded) = (0.0, 0.0);
        for [ll, ll_next, barrier, smoothness] in parts.into_iter().flatten() {
            e.ll += ll;
            next += ll_next;
            // (a folded slab's barrier comes with a sign that no barrier has)
            e.jacobian += barrier.abs();
            folded += f64::from(u8::from(barrier.is_sign_negative()));
            e.smoothness += smoothness;
        }
        if folded > 0.0 {
            e.negative = self.negative_count(&self.pos);
        }
        e.label = w.l_label * self.label_energy;
        e.total = total(w, &e);
        q.start = Energy {
            ll: next,
            label: w.l_label * q.label_energy,
            ..e
        };
        q.start.total = total(w, &q.start);
        q.ready = true;
        self.quick = q;
        self.counters.energy_calls += 1;
        crate::prof::add(2, pt);
        e
    }

    /// The direction where the last look was ([`Reg::gradient`]'s), and its label term's marks for the energies until
    /// the next one.
    pub(crate) fn looked(&mut self, w: &Weights, averages: i32) -> Vec<D3> {
        if !self.quick.ready {
            self.look(w);
        }
        let mut q = std::mem::take(&mut self.quick);
        q.ready = false;
        if w.l_label != 0.0 && self.atlas.is_some() {
            std::mem::swap(&mut self.label_node, &mut q.marks);
            std::mem::swap(&mut self.dist, &mut q.dist);
            self.label_term.swap_nodes(&mut q.nodes, &mut q.pulls);
            self.label_energy = q.label_energy;
        }
        let pt = crate::prof::start();
        let [nx, ny, nz] = self.dims;
        let spool = std::mem::take(self.spool());
        let mut g = self.direction_buffer();
        g.resize(self.pos.len(), [0.0; 3]);
        if !q.smoothings.iter().any(|(a, _)| *a == averages) {
            q.smoothings.push((averages, Smoothing::of(averages)));
        }
        let how = q.smoothings.iter().find(|(a, _)| *a == averages);
        let how = &how.expect("the level's smoothing").1;
        match how {
            Smoothing::None => {
                let [c0, c1, c2, _] = &spool;
                let plane = ny * nz;
                (g.par_chunks_mut(plane).zip(c0.par_chunks(plane)))
                    .zip(c1.par_chunks(plane).zip(c2.par_chunks(plane)))
                    .for_each(|((g, x), (y, z))| {
                        for (((v, &x), &y), &z) in g.iter_mut().zip(x).zip(y).zip(z) {
                            *v = [x, y, z];
                        }
                    });
            }
            Smoothing::Coarse(k) => {
                let [c0, c1, c2, _] = &spool;
                smoothing::smooth([c0, c1, c2], [nx, ny, nz], k, &mut q.bufs, &mut g);
            }
            Smoothing::Plain(k) => {
                let [c0, c1, c2, _] = &spool;
                smoothing::plain([c0, c1, c2], [nx, ny, nz], k, &mut q.bufs, &mut g);
            }
        }
        *self.spool() = spool;
        self.faces_as_their_neighbours(&mut g);
        self.quick = q;
        self.counters.gradient_calls += 1;
        crate::prof::add(3, pt);
        g
    }

    /// The places moved by `dt g`, and by `k` times the last move with `momentum` `k`; the whole move into `last`.
    pub(crate) fn move_on(&mut self, g: &[D3], dt: f64, momentum: Option<f64>, last: &mut [D3]) {
        const TOGETHER: usize = 1 << 12;
        let (by, k) = (dt as f32, momentum.map(|k| k as f32));
        (self.pos.as_flattened_mut().par_chunks_mut(TOGETHER))
            .zip(last.as_flattened_mut().par_chunks_mut(TOGETHER))
            .zip(g.as_flattened().par_chunks(TOGETHER))
            .with_min_len(8)
            .for_each(|((p, last), g)| wide::run(cells::Move { p, last, g, by, k }));
    }

    /// The places before the move `last`.
    pub(crate) fn where_from(&self, last: &[D3], to: &mut Vec<P3>) {
        const TOGETHER: usize = 1 << 12;
        to.resize(self.pos.len(), [0.0; 3]);
        (to.as_flattened_mut().par_chunks_mut(TOGETHER))
            .zip(self.pos.as_flattened().par_chunks(TOGETHER))
            .zip(last.as_flattened().par_chunks(TOGETHER))
            .with_min_len(8)
            .for_each(|((to, p), last)| {
                for ((to, p), &d) in to.iter_mut().zip(p).zip(last) {
                    *to = p - f64::from(d);
                }
            });
    }

    /// The places are others than the last look's now.
    pub(crate) fn looked_elsewhere(&mut self) {
        self.quick.ready = false;
    }

    /// The energy where the last look was, with the label term of its own direction.
    pub(crate) fn looked_start(&self) -> Energy {
        self.quick.start
    }

    /// The size of a searched step (§4.7) along `g` from the places as they are, whose energy is `start`: the same sizes and the
    /// same choice among them as [`Reg::searched_step`], several in a pass; 0 when nothing lowers the RMS.
    pub(crate) fn quick_search(
        &mut self,
        g: &[D3],
        w: &Weights,
        centre: f64,
        averages: i32,
        rule: i32,
        start: Energy,
    ) -> f64 {
        let pt = crate::prof::start();
        let bend = self.bend(g);
        crate::prof::add(4, pt);
        let pt = crate::prof::start();
        let mut line = Line {
            g,
            w: *w,
            start,
            bend,
            rule,
            tried: Vec::new(),
            tight: false,
        };
        let r_start = self.rms(&start);
        let fac = (averages.max(0) as f64).sqrt() + 1.0;
        let (first, big) = (fac * centre / 2560.0, fac * centre * 25600.0);
        let size = |k: usize| first * 4f64.powi(k as i32);
        let last = (0..).take_while(|&k| size(k) <= big).last().unwrap_or(0);
        // the first round's best is looked for from the last search's on (as in `searched_step`), its neighbours in the
        // same pass
        let guess = self.search_from.min(last);
        let near: Vec<f64> = (guess.saturating_sub(1)..=(guess + 1).min(last))
            .map(size)
            .collect();
        let smallest = near[0];
        line.tight = self.try_sizes(&mut line, &near);
        let mut before = guess;
        let found = bracket(guess, last, |k| {
            // (two at a time the way the walk goes)
            let on = if k >= before {
                (k + 1).min(last)
            } else {
                k.saturating_sub(1)
            };
            before = k;
            self.rms_of(&mut line, size(k), &[size(on)])
        })
        .filter(|&(k, r)| k > 0 && r < r_start);
        let mut best = (0.0, r_start);
        let mut as_written = found.is_none();
        if let Some((k, r)) = found {
            self.search_from = k;
            best = (size(k), r);
            // A size that folds ends the scan where a larger one does not fold too (`searched_step`): the rounds are made
            // as written then.
            if rule == 1 {
                let tried = |t: f64| line.tried.iter().find(|e| e.0 == t);
                let smaller: Vec<f64> = (0..k).map(size).collect();
                let folds = |t: &f64| tried(*t).is_some_and(|e| e.1.negative > 0);
                as_written = smaller.iter().any(folds);
                if !as_written && (line.tight || size(k) < smallest) {
                    let not: Vec<f64> = (smaller.iter().copied())
                        .filter(|&t| tried(t).is_none())
                        .collect();
                    as_written = self.one_folds(&self.pos, g, &not);
                }
            }
        }
        if as_written {
            best = self.rounds_as_written(&mut line, (first, big), r_start);
        }
        let (star, r_star) = best;
        if star == 0.0 {
            crate::prof::add(6, pt);
            return 0.0;
        }
        let around = refinement_sizes(star);
        let mut pairs = [(star, r_star); 5];
        for (pair, t) in pairs[1..].iter_mut().zip(around) {
            let r = self.rms_of(&mut line, t, &around);
            *pair = (t, r);
            if r < best.1 {
                best = (t, r);
            }
        }
        // (a size that folds has no RMS here where none may fold: the parabola takes what its energy says all the same)
        for pair in &mut pairs {
            if pair.1 == f64::INFINITY {
                pair.1 = self.rms(&line.energy(pair.0));
            }
        }
        if let Some(t) = parabola_minimum(&pairs) {
            let r = self.rms_of(&mut line, t, &[]);
            if r < best.1 {
                best = (t, r);
            }
        }
        crate::prof::add(6, pt);
        if trace_search() {
            eprintln!("trace quick {:?} best {:.12e}", line.tried.len(), best.0);
        }
        best.0
    }

    /// How the smoothness bends along `g`: `B` and `C` of its `A + 2 B t + C t^2`.
    fn bend(&self, g: &[D3]) -> [f64; 2] {
        let [nx, ny, nz] = self.dims;
        let plane = ny * nz;
        let chunk = slabs_a_task(nx);
        let parts: Vec<Vec<[f64; 2]>> = (0..nx.div_ceil(chunk))
            .into_par_iter()
            .map(|c| {
                let (x0, x1) = (c * chunk, ((c + 1) * chunk).min(nx));
                let mut t = self.quick.bend_tasks.take(BendTask::default);
                t.size([ny, nz]);
                let mut out = Vec::with_capacity(x1 - x0);
                for x in x0.saturating_sub(1)..=x1 {
                    if x < nx {
                        let r = x * plane..(x + 1) * plane;
                        wide::run(BendFill {
                            t: &mut t,
                            p: &self.pos[r.clone()],
                            orig: &self.orig[r.clone()],
                            g: &g[r],
                        });
                    } else {
                        t.past_the_last();
                    }
                    if x > x0 {
                        let beside = [x > 1, x < nx];
                        out.push(wide::run(Bend { t: &t, beside, ny }));
                    }
                }
                self.quick.bend_tasks.put(t);
                out
            })
            .collect();
        let mut sums = [0.0; 2];
        for s in parts.into_iter().flatten() {
            sums = [sums[0] + s[0], sums[1] + s[1]];
        }
        sums
    }

    /// §4.7's rounds as they are written, but that one ends at its first rise.
    fn rounds_as_written(
        &mut self,
        line: &mut Line,
        (mut b, mut big): (f64, f64),
        r_start: f64,
    ) -> (f64, f64) {
        let close = |a: f64, b: f64| (a - b).abs() < 1e-15;
        let mut best = (0.0, r_start);
        for _ in 0..11 {
            let mut dt = b;
            let mut before = f64::INFINITY;
            while dt <= big {
                let on = [4.0 * dt, 16.0 * dt].map(|t| if t <= big { t } else { dt });
                let r = self.rms_of(line, dt, &on);
                let folds = line.energy(dt).negative > 0;
                while folds && close(dt, b) {
                    b /= 10.0;
                }
                if folds && line.rule == 1 {
                    break;
                }
                if r < best.1 {
                    best = (dt, r);
                }
                if close(best.0, big) {
                    big *= 10.0;
                }
                if r > before {
                    break;
                }
                before = r;
                dt *= 4.0;
            }
            big = 10.0 * b;
            if !close(best.0, b) {
                break;
            }
            b /= 100.0;
            if b < 1e-15 {
                break;
            }
        }
        best
    }

    /// The RMS of the size `t`, infinite where it folds and must not; the sizes `with` are tried in the same pass where
    /// it is not known yet.
    fn rms_of(&mut self, line: &mut Line, t: f64, with: &[f64]) -> f64 {
        if !line.tried.iter().any(|e| e.0 == t) {
            let mut sizes = vec![t];
            for &t in with {
                if !sizes.contains(&t) && !line.tried.iter().any(|e| e.0 == t) {
                    sizes.push(t);
                }
            }
            self.try_sizes(line, &sizes);
        }
        let e = line.energy(t);
        if e.negative > 0 && line.rule == 1 {
            f64::INFINITY
        } else {
            self.rms(&e)
        }
    }

    /// The energies of the sizes `sizes` along the line, in one pass; whether a cell might fold before the first of
    /// them.
    fn try_sizes(&mut self, line: &mut Line, sizes: &[f64]) -> bool {
        let [nx, ny, nz] = self.dims;
        let plane = ny * nz;
        let singles: Vec<f32> = sizes.iter().map(|&t| t as f32).collect();
        let (this, g, m) = (&*self, line.g, singles.len());
        let q = &this.quick;
        let cells = q.cells.as_ref().expect("the cells");
        let chunk = slabs_a_task(nx);
        let parts: Vec<(Vec<Trial>, bool)> = (0..nx.div_ceil(chunk))
            .into_par_iter()
            .map(|c| {
                let (x0, x1) = (c * chunk, ((c + 1) * chunk).min(nx));
                let mut t = q.line_tasks.take(LineTask::default);
                t.size([ny, nz]);
                let mut out = vec![Trial::default(); m * (x1 - x0)];
                let mut ll = vec![0.0; m];
                let mut tight = false;
                let slab = |x: usize| x * plane..(x + 1) * plane;
                let fill = |t: &mut LineTask, which: usize, x: usize| {
                    let (p, g) = (&this.pos[slab(x)], &g[slab(x)]);
                    wide::run(FillLine { t, which, p, g });
                };
                fill(&mut t, 0, x0);
                for (x, out) in (x0..x1).zip(out.chunks_exact_mut(m)) {
                    wide::run(Trials {
                        nodes: &q.likely[x],
                        image: this.image,
                        places: Places {
                            pos: &this.pos[slab(x)],
                            g: Some(&g[slab(x)]),
                        },
                        marks: &this.label_node[slab(x)],
                        sizes: &singles,
                        sums: &mut ll,
                    });
                    for (out, &ll) in out.iter_mut().zip(&ll) {
                        out.ll = ll;
                    }
                    if x + 1 < nx {
                        fill(&mut t, 1, x + 1);
                        tight |= wide::run(Gap {
                            t: &mut t,
                            dims: [ny, nz],
                            x,
                            cells,
                            sizes: &singles,
                            out,
                        });
                        t.turn();
                    }
                }
                q.line_tasks.put(t);
                (out, tight)
            })
            .collect();
        let mut sums = vec![Trial::default(); m];
        let mut tight = false;
        for (out, near) in parts {
            tight |= near;
            for out in out.chunks_exact(m) {
                for (s, o) in sums.iter_mut().zip(out) {
                    s.ll += o.ll;
                    s.barrier += o.barrier;
                    s.folded |= o.folded;
                }
            }
        }
        for ((&t, single), s) in sizes.iter().zip(singles).zip(sums) {
            let dt = f64::from(single);
            let [b, c] = line.bend;
            let mut e = Energy {
                ll: s.ll,
                jacobian: s.barrier,
                smoothness: line.start.smoothness + 2.0 * b * dt + c * dt * dt,
                label: line.start.label,
                extra: 0.0,
                total: 0.0,
                negative: usize::from(s.folded),
            };
            e.total = total(&line.w, &e);
            if trace_search() {
                eprintln!(
                    "trace try {t:.6e} rms {:.15} neg {}",
                    self.rms(&e),
                    e.negative
                );
            }
            line.tried.push((t, e));
        }
        self.counters.energy_calls += m as u64;
        tight
    }
}

/// A search's line: the direction, the energy where it starts, how the smoothness bends along it, and the sizes tried.
struct Line<'a> {
    g: &'a [D3],
    w: Weights,
    start: Energy,
    bend: [f64; 2],
    rule: i32,
    tried: Vec<(f64, Energy)>,
    tight: bool,
}

impl Line<'_> {
    /// The energy of a size that was tried.
    fn energy(&self, t: f64) -> Energy {
        let found = self.tried.iter().find(|e| e.0 == t);
        found.expect("a size that was tried").1
    }
}

impl Smoothing {
    fn of(averages: i32) -> Smoothing {
        if averages <= 0 {
            return Smoothing::None;
        }
        let sigma = (2.0 * averages as f64 / std::f64::consts::PI).sqrt();
        let kernel = gaussian_kernel(sigma);
        // (a coarse node to three of the kernel's widths: the spline follows it to 3e-5)
        let step = ((sigma / 3.0) as usize).min(8);
        if step < 2 || experiment("FINE") {
            Smoothing::Plain(kernel)
        } else {
            Smoothing::Coarse(Coarse::new(&kernel, step))
        }
    }
}

/// What a look's tasks read.
struct Looked<'a, 'b> {
    reg: &'a Reg<'b>,
    w: &'a Weights,
    marks: [&'a [bool]; 2],
    /// The label term's nodes, ascending, and every node's pull along y.
    label: Option<(&'a [usize], &'a [f64])>,
    cells: &'a Cells,
    likely: &'a [Likely],
}

impl Looked<'_, '_> {
    /// The slabs from `x0` on whose directions go into `out`: each one's likelihood with either marks, its barrier
    /// (below 0 where a cell is folded) and its smoothness.
    fn slabs(&self, x0: usize, t: &mut Task, mut out: [&mut [f32]; 3]) -> Vec<[f64; 4]> {
        let reg = self.reg;
        let dims @ [nx, ny, nz] = reg.dims;
        let plane = ny * nz;
        let x1 = x0 + out[0].len() / plane;
        let mut sums = vec![[0.0f64; 4]; x1 - x0];
        let slab = |x: usize| x * plane..(x + 1) * plane;
        t.size([ny, nz]);
        let from = x0.saturating_sub(1);
        wide::run(Fill {
            t,
            which: 0,
            p: &reg.pos[slab(from)],
        });
        if x0 == 0 {
            t.nothing_before();
        }
        for x in from..=x1 {
            if x < nx {
                let part = match x {
                    x if x < x0 => Part::Before,
                    x if x < x1 => Part::Own,
                    _ => Part::After,
                };
                if part != Part::After && x + 1 < nx {
                    let p = &reg.pos[slab(x + 1)];
                    wide::run(Fill { t, which: 1, p });
                }
                let (barrier, folded) = wide::run(Slab {
                    t,
                    dims,
                    x,
                    part,
                    cells: self.cells,
                    weight: self.w.l_jacobian as f32,
                });
                if part == Part::Own {
                    sums[x - x0][2] = if folded { -barrier } else { barrier };
                }
                wide::run(Displaced {
                    t,
                    orig: &reg.orig[slab(x)],
                    dims: [ny, nz],
                });
            }
            if x > x0 {
                let done = x - 1;
                let s = &mut sums[done - x0];
                [s[0], s[1]] = self.pulls(done, t.directions());
                let r = (done - x0) * plane..(done - x0 + 1) * plane;
                s[3] = wide::run(Finish {
                    t,
                    beside: [done > 0, done + 1 < nx],
                    weight: self.w.l_smoothness,
                    longest: self.w.max_grad,
                    out: out.each_mut().map(|v| &mut v[r.clone()]),
                    nz,
                });
            }
            t.turn();
        }
        sums
    }

    /// Slab `x`'s likelihood with either marks; what it and the label term pull the nodes by, added to `out`.
    fn pulls(&self, x: usize, out: &mut [f32]) -> [f64; 2] {
        let reg = self.reg;
        let nz = reg.dims[2];
        let plane = reg.dims[1] * nz;
        let slab = x * plane..(x + 1) * plane;
        if let Some((nodes, pulls)) = self.label {
            let first = nodes.partition_point(|&i| i < slab.start);
            for &i in nodes[first..].iter().take_while(|&&i| i < slab.end) {
                let at = i - slab.start;
                // (the second component of the node's row)
                out[(3 * (at / nz) + 1) * nz + at % nz] += pulls[i] as f32;
            }
        }
        wide::run(Pull {
            nodes: &self.likely[x],
            image: reg.image,
            blurred: &reg.blurred,
            places: Places {
                pos: &reg.pos[slab.clone()],
                g: None,
            },
            marks: self.marks.map(|m| &m[slab.clone()]),
            weight: self.w.l_ll,
            out,
            nz,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::image::Image;
    use crate::reg::Gaussians;
    use wide::Width;

    fn drawn(s: &mut u64) -> f64 {
        *s ^= *s << 13;
        *s ^= *s >> 7;
        *s ^= *s << 17;
        (*s >> 12) as f64 / (1u64 << 52) as f64
    }

    /// A grid of drawn classes and places two voxels apart, moved by up to `by`, in an image of drawn bytes.
    fn registration<'a>(dims: [usize; 3], by: f64, image: &'a Image) -> Reg<'a> {
        let mut s = 0x9e37_79b9_7f4a_7c15u64;
        let [nx, ny, nz] = dims;
        let n = nx * ny * nz;
        let grid: Vec<P3> = (0..n)
            .map(|i| [i / (ny * nz), i / nz % ny, i % nz].map(|v| 2.0 * v as f64 + 0.25))
            .collect();
        let class: Vec<u32> = (0..n).map(|_| (3.0 * drawn(&mut s)) as u32).collect();
        let label: Vec<u16> = class.iter().map(|&c| [0u16, 2, 41][c as usize]).collect();
        let gauss = Gaussians {
            mean: vec![20.0, 90.0, 130.0],
            var: vec![9.0, 30.0, 25.0],
            logdet: vec![2.2, 3.4, 3.2],
        };
        let mut reg = Reg::new(dims, grid, label, class, gauss, image);
        for p in &mut reg.pos {
            for v in p {
                *v += by * (2.0 * drawn(&mut s) - 1.0);
            }
        }
        for m in reg.label_node.iter_mut().skip(3).step_by(17) {
            *m = true;
        }
        reg.quick.on = true;
        reg
    }

    fn weights() -> Weights {
        Weights {
            l_ll: 0.2,
            l_jacobian: 1.0,
            l_smoothness: 0.6,
            l_label: 0.0,
            exp_k: 20.0,
            max_grad: 0.3,
            extra: Default::default(),
        }
    }

    /// The quick way's energies, directions and sizes beside the exact functions', on drawn grids: the same to single
    /// precision, for any number of threads and in every copy to the last bit.
    #[test]
    fn as_the_exact_functions() {
        let mut s = 0x1234_5678_9abc_def1u64;
        let [w, h, d] = [44usize, 40, 60];
        let voxels = (0..w * h * d)
            .map(|_| (255.0 * drawn(&mut s)) as u8 as f32)
            .collect();
        let image = Image::new([w, h, d], [1.0; 3], voxels);
        for (dims, by, folds) in [
            ([20, 18, 29], 0.3, false),
            ([9, 11, 16], 0.3, false),
            ([12, 13, 18], 1.6, true),
        ] {
            let mut answers: Vec<Vec<u64>> = Vec::new();
            for (threads, width) in [1, 2, 3, 8]
                .into_iter()
                .flat_map(|t| wide::widths().map(move |w| (t, w)))
            {
                wide::limit(width);
                let bits = larmorx_core::parallel::with_threads(threads, || {
                    let mut reg = registration(dims, by, &image);
                    let w = weights();
                    let cells = Cells::new(w.exp_k, &reg.a1o, &reg.a2o);
                    reg.quick.cells = cells;
                    reg.quick.likely = reg.likelihood_lists();
                    let marks = reg.label_node.clone();
                    let list = |reg: &mut Reg| {
                        let plane = reg.dims[1] * reg.dims[2];
                        reg.leave_out_for_tests(plane, &marks);
                    };
                    list(&mut reg);
                    let near = |a: f64, b: f64, by: f64| {
                        assert!((a - b).abs() <= by * b.abs(), "{a} {b} {by}");
                    };
                    let q = reg.look(&w);
                    let pos = reg.pos.clone();
                    let e = reg.energy(&pos, &w);
                    near(q.ll, e.ll, 1e-6);
                    near(q.jacobian, e.jacobian, 1e-6);
                    near(q.smoothness, e.smoothness, 1e-6);
                    assert_eq!(q.negative, e.negative);
                    assert_eq!(e.negative > 0, folds);
                    let mut bits = vec![q.total.to_bits(), q.negative as u64];
                    for averages in [0, 1] {
                        reg.look(&w);
                        let g = reg.looked(&w, averages);
                        list(&mut reg);
                        let plain = reg.gradient(&w, averages);
                        for (g, p) in g.iter().zip(&plain) {
                            for a in 0..3 {
                                assert!((g[a] - p[a]).abs() < 4e-5, "{averages}: {g:?} {p:?}");
                                bits.push(u64::from(g[a].to_bits()));
                            }
                        }
                        let bend = reg.smoothness_line(&g);
                        let quick = reg.bend(&g);
                        near(quick[0], bend[1], 1e-9);
                        near(quick[1], bend[2], 1e-9);
                        let mut line = Line {
                            g: &g,
                            w,
                            start: reg.looked_start(),
                            bend: quick,
                            rule: 0,
                            tried: Vec::new(),
                            tight: false,
                        };
                        let sizes = [0.01, 0.3, 2.0, 9.0];
                        reg.try_sizes(&mut line, &sizes);
                        for t in sizes {
                            let (q, mut there) = (line.energy(t), Vec::new());
                            reg.moved(&g, t, None, &mut there);
                            let e = reg.energy(&there, &w);
                            near(q.ll, e.ll, 1e-6);
                            near(q.jacobian, e.jacobian, 1e-5);
                            near(q.smoothness, e.smoothness, 1e-6);
                            assert_eq!(q.negative > 0, e.negative > 0, "{t}");
                            bits.push(q.total.to_bits());
                        }
                    }
                    bits
                });
                answers.push(bits.expect("threads"));
            }
            wide::limit(Width::Avx512);
            assert!(answers.iter().all(|a| *a == answers[0]));
        }
    }

    /// The kernels' times on a head's grid, one thread (`--ignored --nocapture`, a release build).
    #[test]
    #[ignore = "a measure, not a test"]
    fn times() {
        let n = 256usize;
        let mut s = 0x1234_5678_9abc_def1u64;
        let voxels = (0..n * n * n)
            .map(|_| (255.0 * drawn(&mut s)) as u8 as f32)
            .collect();
        let image = Image::new([n; 3], [1.0; 3], voxels);
        larmorx_core::parallel::with_threads(1, || {
            let dims @ [nx, ny, nz] = [128usize; 3];
            let mut reg = registration(dims, 0.3, &image);
            for (i, l) in reg.label.iter_mut().enumerate() {
                *l = if (90..106).contains(&(i % 128)) {
                    *l
                } else {
                    0
                };
            }
            let label = reg.label.clone();
            let class = reg.class.clone();
            let gauss = Gaussians {
                mean: vec![20.0, 90.0, 130.0],
                var: vec![9.0, 30.0, 25.0],
                logdet: vec![2.2, 3.4, 3.2],
            };
            reg.relabel(label, class, gauss);
            let w = weights();
            let cells = Cells::new(w.exp_k, &reg.a1o, &reg.a2o).unwrap();
            let likely = reg.likelihood_lists();
            let plane = ny * nz;
            let slab = |x: usize| x * plane..(x + 1) * plane;
            let mut t = Task::default();
            t.size([ny, nz]);
            let show = |name: &str, f: &mut dyn FnMut(usize)| {
                let mut best = f64::INFINITY;
                for _ in 0..5 {
                    let t = std::time::Instant::now();
                    for x in 1..nx - 1 {
                        f(x);
                    }
                    best = best.min(t.elapsed().as_secs_f64());
                }
                eprintln!(
                    "{:7.2} ns a node  {name}",
                    best * 1e9 / ((nx - 2) * plane) as f64
                );
            };
            let mut out: [Vec<f32>; 3] = std::array::from_fn(|_| vec![0.0; plane]);
            show("fill", &mut |x| {
                wide::run(Fill {
                    t: &mut t,
                    which: 1,
                    p: &reg.pos[slab(x)],
                });
            });
            for x in [1usize, 2] {
                wide::run(Fill {
                    t: &mut t,
                    which: x - 1,
                    p: &reg.pos[slab(x)],
                });
            }
            for part in [Part::Own, Part::Before, Part::After] {
                show("cells", &mut |_| {
                    wide::run(Slab {
                        t: &mut t,
                        dims,
                        x: 1,
                        part,
                        cells: &cells,
                        weight: 1.0,
                    });
                });
            }
            show("displaced", &mut |_| {
                wide::run(Displaced {
                    t: &mut t,
                    orig: &reg.orig[slab(1)],
                    dims: [ny, nz],
                });
            });
            show("finish", &mut |_| {
                wide::run(Finish {
                    t: &mut t,
                    beside: [true; 2],
                    weight: 0.6,
                    longest: 0.3,
                    out: out.each_mut().map(|v| &mut v[..]),
                    nz,
                });
            });
            let mut pulls = vec![0.0f32; 3 * plane];
            let listed: usize = likely.iter().map(|l| l.at.len()).sum();
            show(&format!("pull ({listed} nodes)"), &mut |x| {
                wide::run(Pull {
                    nodes: &likely[x],
                    image: &image,
                    blurred: &image,
                    places: Places {
                        pos: &reg.pos[slab(x)],
                        g: None,
                    },
                    marks: [&reg.label_node[slab(x)]; 2],
                    weight: 0.2,
                    out: &mut pulls,
                    nz,
                });
            });
            for averages in [256, 64, 16, 4, 1, 0] {
                reg.quick.cells = Cells::new(w.exp_k, &reg.a1o, &reg.a2o);
                reg.quick.likely = reg.likelihood_lists();
                let mut best = f64::INFINITY;
                for _ in 0..4 {
                    reg.look(&w);
                    let t = std::time::Instant::now();
                    let g = reg.looked(&w, averages);
                    best = best.min(t.elapsed().as_secs_f64());
                    reg.recycle(g);
                }
                let n = reg.pos.len() as f64;
                eprintln!(
                    "{:7.2} ns a node  the direction smoothed, {averages} averages",
                    best * 1e9 / n
                );
            }
            let g = vec![[0.01f32, 0.02, -0.01]; plane];
            let sizes = [0.1f32, 0.4, 1.6, 6.4];
            for m in [1usize, 4] {
                let mut sums = vec![0.0; m];
                show(&format!("trials of {m}"), &mut |x| {
                    wide::run(Trials {
                        nodes: &likely[x],
                        image: &image,
                        places: Places {
                            pos: &reg.pos[slab(x)],
                            g: Some(&g),
                        },
                        marks: &reg.label_node[slab(x)],
                        sizes: &sizes[..m],
                        sums: &mut sums,
                    });
                });
                let mut l = LineTask::default();
                l.size([ny, nz]);
                show("fill the line", &mut |x| {
                    wide::run(FillLine {
                        t: &mut l,
                        which: x % 2,
                        p: &reg.pos[slab(x)],
                        g: &g,
                    });
                });
                for x in [1usize, 2] {
                    wide::run(FillLine {
                        t: &mut l,
                        which: x - 1,
                        p: &reg.pos[slab(x)],
                        g: &g,
                    });
                }
                let mut trials = vec![Trial::default(); m];
                show(&format!("gap of {m}"), &mut |_| {
                    wide::run(Gap {
                        t: &mut l,
                        dims: [ny, nz],
                        x: 1,
                        cells: &cells,
                        sizes: &sizes[..m],
                        out: &mut trials,
                    });
                });
            }
        })
        .unwrap();
    }
}
