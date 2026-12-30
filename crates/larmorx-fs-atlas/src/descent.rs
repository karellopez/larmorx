// SPDX-License-Identifier: Apache-2.0
//! The descent (spec §4.6), the searched step and the unfolding (§4.7), and one registration's
//! schedule of levels and blurs (§4.5).

use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::Instant;

use larmorx_core::defects::FS_2327;
use larmorx_fs_core::Process;
use larmorx_fs_core::clib::printf::sprintf_f64;
use rayon::prelude::*;

use crate::reg::dot;

use crate::careg::slopes::Slopes;
use crate::careg::terms::Extra;
use crate::image::{Image, blur};
use crate::reg::{D3, Energy, P3, Reg, Weights, along};

fn f(fmt: &str, v: f64) -> String {
    String::from_utf8_lossy(&sprintf_f64(fmt.as_bytes(), v)).into_owned()
}

fn line(p: &mut Process, text: impl AsRef<[u8]>) {
    p.put_out(text.as_ref());
    p.put_out(b"\n");
}

/// One registration's settings (§4.5's table).
#[derive(Clone, Copy, Debug)]
pub struct RegSettings {
    pub tol: f64,
    pub l_smoothness_base: f64,
    pub l_label: f64,
    pub l_ll: f64,
    pub l_jacobian: f64,
    pub exp_k: f64,
    /// The folding rule (`-NONEG`): 1 no folds (retries), 0 or above unfolding, below 0 neither.
    pub noneg: i32,
    pub averages: i32,
    pub levels: i32,
    pub niterations: i32,
    pub sigma: f64,
    pub dt: f64,
    pub momentum: f64,
    pub nsmall: i32,
    pub reset_averages: i32,
    pub min_averages: i32,
    pub label_dist: f64,
    /// 0 both, 1 fixed, 2 optimal.
    pub integration: i32,
    pub spacing: i32,
    /// The gradient's length limit per node (§4.7 step 5, `-MAX_GRAD`).
    pub max_grad: f64,
    /// The program's base step that the fold descent's later rounds search from (§4.7: 1e-6 in
    /// registrations 3 and 4, 0 in 1 and 2, FS-1407).
    pub fold_dt: f64,
    /// `-scale_smoothness k` (spec §4.11): two passes; `k` 0: the smoothness weight not divided
    /// by the averages, and divided by 4 after the first pass. `None`: one pass, scaled.
    pub scale_smoothness: Option<i32>,
    /// The input's voxel type (`crate::mgh::kind`): the type each blur is stored in (§4.5 step 3).
    pub input_kind: i32,
    /// `-uncompress` (§4.12): the share of its original volume below which a cell is relieved, and the smallest of
    /// the atlas's three voxel sizes, which its steps are measured by.
    pub uncompress: Option<f64>,
    pub voxel: f64,
    /// The terms recon-all gives no weight.
    pub extra: Extra,
    /// `-RELABEL_AVGS`: the averages from which the image decides the nodes' labels, and `-RELABEL`: from a
    /// registration's start on.
    pub relabel_averages: i32,
    pub relabel_first: bool,
}

/// The weights of a level.
fn weights(s: &RegSettings, l_smoothness: f64) -> Weights {
    Weights {
        l_ll: s.l_ll,
        l_jacobian: s.l_jacobian,
        l_smoothness,
        l_label: s.l_label,
        exp_k: s.exp_k,
        max_grad: s.max_grad,
        extra: s.extra,
    }
}

impl Reg<'_> {
    /// The searched step (§4.7, relay 29's exact rounds): candidates `b, 4b, 16b, ...` up to `B`
    /// with `b = f d / 2560`, `B = f d 25600` (`f = sqrt(a) + 1`, `d` the centre), new rounds at a
    /// hundredth while the best is a round's first candidate, then the refinement and the
    /// parabola's vertex; 0 when nothing lowers the RMS. The places end with the rounding of every size tried
    /// ([`drift`]).
    pub(crate) fn searched_step(
        &mut self,
        g: &[D3],
        w: &Weights,
        centre: f64,
        averages: i32,
        rule: i32,
        known: Option<Known>,
    ) -> f64 {
        // the smoothness along the line, once: A + 2 B dt + C dt^2 (FREE: its last bits)
        let pt = crate::prof::start();
        let abc = (w.l_smoothness != 0.0 && !experiment("NOQUAD")).then(|| self.smoothness_line(g));
        crate::prof::add(4, pt);
        let pt = crate::prof::start();
        // (a move is made with its size in single precision)
        let sm = |dt: f64| {
            let dt = f64::from(dt as f32);
            abc.map(|[a, b, c]| a + 2.0 * b * dt + c * dt * dt)
        };
        // the energy where the search starts: its smoothness sum is A itself (the same sums in
        // the same order, relay 35)
        let e0 = {
            let pos = std::mem::take(&mut self.pos);
            let e = self.energy_known(&pos, w, sm(0.0), known);
            self.pos = pos;
            e
        };
        crate::prof::add(5, pt);
        let pt = crate::prof::start();
        let r_start = self.rms(&e0);
        self.near_the_middle = self.margin(&e0, w, known);
        let mut dt_best = 0.0f64;
        let fac = (averages.max(0) as f64).sqrt() + 1.0;
        let (b, big) = (fac * centre / 2560.0, fac * centre * 25600.0);
        // FREE (relay 39): the first round's best is looked for from the previous search's on, one
        // candidate up or down at a time, instead of from the smallest candidate: along the line the
        // RMS falls to one minimum and rises, so both find the same one, this one with about half the
        // candidates. So it is with the options recon-all uses; with others, and along the ventricles'
        // pull, it can rise first and fall later, or have two minima, and every candidate up to `B` is
        // tried (`every_size`, relay 49; LARMORX_CAREG_X=FULLSEARCH: always). When the way leads down to
        // the round's first candidate, or to nothing below the current RMS, the rounds are made as
        // written, with the energies already known, every candidate of them: near rest the RMS of
        // neighbouring sizes differs in its last bits alone, and which is lowest is no matter of a rise
        // (relay 50: stopping at one there took another size once in some thirty steps).
        let from_the_last = !self.every_size && !experiment("FULLSEARCH");
        let mut tried: Vec<Option<Energy>> = Vec::new();
        // every size FreeSurfer tries, in its order: each leaves its rounding in the places ([`drift`])
        let mut sizes: Vec<f64> = Vec::new();
        let found = if from_the_last && !experiment("NOBRACKET") {
            let last = (0..)
                .take_while(|&k| b * 4f64.powi(k) <= big)
                .last()
                .unwrap_or(0) as usize;
            tried.resize(last + 1, None);
            let guess = self.search_from;
            bracket(guess, last, |k| {
                let dt = b * 4f64.powi(k as i32);
                let e = *tried[k].get_or_insert_with(|| self.try_size(g, dt, w, sm(dt)));
                if e.negative > 0 && rule == 1 {
                    f64::INFINITY
                } else {
                    self.rms(&e)
                }
            })
            .filter(|&(k, r)| k > 0 && r < r_start)
        } else {
            None
        };
        // whether two sizes that compete are told apart by the last bits of their sums: then every energy
        // is computed whole, where FreeSurfer has it ([`Reg::whole_at`])
        // (as where the first look finds none: near rest)
        let mut whole = experiment("WHOLE") || (from_the_last && found.is_none());
        if let Some((k, r)) = found {
            let others = (0..tried.len()).filter(|&j| j != k);
            whole |= (others.filter_map(|j| tried[j]))
                .chain([e0])
                .any(|e| alike(self.rms(&e), r));
            whole |= near_rest(r_start, r);
            // A size that folds ends the scan (§4.7) where a larger one does not fold too: a cell with no room left at
            // the places the search starts from, which the smallest sizes turn over and larger ones do not (once in
            // some twenty thousand steps). Then the rounds are made as written.
            if rule == 1 && !whole {
                let below = &tried[..k];
                let not_tried: Vec<f64> = (0..k)
                    .filter(|&j| below[j].is_none())
                    .map(|j| b * 4f64.powi(j as i32))
                    .collect();
                whole = below.iter().flatten().any(|e| e.negative > 0)
                    || self.one_folds(&self.pos, g, &not_tried);
            }
            self.search_from = k;
            dt_best = b * 4f64.powi(k as i32);
        }
        if found.is_some() && !whole {
            let k = self.search_from;
            let known = |j: usize| match tried.get(j).copied().flatten() {
                Some(e) => Some(e.negative > 0),
                None => (j < k).then_some(false),
            };
            let pt = crate::prof::start();
            self.scanned(g, (b, big), rule, known, &mut sizes);
            crate::prof::add(15, pt);
        } else {
            let of = |r: &mut Self, dt: f64, e: Option<Energy>, _: &[f64]| {
                e.unwrap_or_else(|| r.try_size(g, dt, w, sm(dt)))
            };
            let mut made = None;
            if !whole {
                let m = self.rounds((b, big), rule, e0, &tried, of);
                whole = m.close_call || near_rest(r_start, self.rms(&m.energy));
                made = Some(m);
            }
            if whole {
                let from = self.whole_at(g, 0.0, w, &[]);
                let of = |r: &mut Self, dt: f64, _: Option<Energy>, before: &[f64]| {
                    r.whole_at(g, dt, w, before)
                };
                made = Some(self.rounds((b, big), rule, from, &[], of));
            }
            let m = made.expect("the rounds");
            (dt_best, sizes) = (m.dt, m.sizes);
        }
        if dt_best == 0.0 {
            // the refinement around 0 tries the current positions only, and no parabola is fitted
            self.drift(g, &sizes);
            crate::prof::add(6, pt);
            return 0.0;
        }
        // From here on every energy decides, by its last bits even: each is taken where FreeSurfer has it, at places
        // with the rounding of every size tried before. (A place that this rounding turns by one bit of the single
        // precision the image is sampled in, under a node far from its class's brightness, moves an RMS by up to 6e-9 of
        // itself: enough, once in some 800 steps, to turn a number the parabola reads.)
        let star = dt_best;
        let before = sizes.iter().position(|&t| t == star).unwrap_or(0);
        self.drift(g, &sizes[..before]);
        let e = self.energy_at(g, star, w, sm(star), whole);
        self.drift(g, &sizes[before..]);
        let mut r_best = self.rms(&e);
        let mut pairs = [(star, r_best); 5];
        for (j, t) in refinement_sizes(star).into_iter().enumerate() {
            let e = self.energy_at(g, t, w, sm(t), whole);
            let r = self.rms(&e);
            self.drift(g, &[t]);
            if trace_search() {
                eprintln!("trace refine {t:.6e} rms {r:.15} neg {}", e.negative);
            }
            pairs[j + 1] = (t, r);
            if r < r_best && (e.negative == 0 || rule <= 0) {
                (r_best, dt_best) = (r, t);
            }
        }
        if let Some(t) = parabola_minimum(&pairs) {
            let e = self.energy_at(g, t, w, sm(t), whole);
            let r = self.rms(&e);
            self.drift(g, &[t]);
            if trace_search() {
                eprintln!("trace vertex {t:.12e} rms {r:.15} neg {}", e.negative);
            }
            if r < r_best && (e.negative == 0 || rule <= 0) {
                dt_best = t;
            }
        }
        crate::prof::add(6, pt);
        if trace_search() {
            eprintln!("trace sizes {sizes:?} best {dt_best:.12e}");
        }
        dt_best
    }

    /// How near the middle of two single-precision numbers an RMS of the search from `e0` is made whole
    /// ([`Reg::energy_at`]), as a share of it. What a rounding turns in one squeezed cell falls with the number of nodes
    /// (4e-9 on 32 x 32 x 32 of them). The displacements' roundings add their squares to the smoothness, and more by
    /// their products with the differences, which grow with the distance from the start; `known` shows it where the
    /// search starts.
    fn margin(&self, e0: &Energy, w: &Weights, known: Option<Known>) -> f64 {
        let n = self.pos.len() as f64;
        let off = known.map_or(0.0, |k| (k.smoothness - e0.smoothness).abs());
        let rounding = self.farthest * f64::from(f32::EPSILON) * 0.3;
        let products = 2.0 * (2.0 * e0.smoothness / 26.0).sqrt() * rounding;
        let squares = 2.0 * n * rounding * rounding;
        let smoothness = w.l_smoothness * (off + products + squares) / e0.total.max(1e-30);
        1e-10 + 3e-4 / n + 8.0 * smoothness
    }

    /// The sizes a round's scan tries, `size, 4 size, ...` up to `big`: past the best one
    /// too, to the first that folds where no folds are allowed (`known(k)`: whether candidate `k` does). The search
    /// itself needs none of these energies.
    fn scanned(
        &self,
        g: &[D3],
        (size, big): (f64, f64),
        rule: i32,
        known: impl Fn(usize) -> Option<bool>,
        sizes: &mut Vec<f64>,
    ) {
        for k in 0.. {
            let dt = size * 4f64.powi(k);
            if dt > big {
                break;
            }
            sizes.push(dt);
            let folds =
                || known(k as usize).unwrap_or_else(|| self.folds(&self.pos, Some((g, dt))));
            if rule == 1 && folds() {
                break;
            }
        }
    }

    /// The search's rounds as §4.7 writes them, from the energy `e0` where it starts: the candidates `b, 4b, 16b, ...` up
    /// to `big`, new rounds at a hundredth while the best is a round's first candidate. `of`: a candidate's energy, from
    /// the one known (the first round's, `tried`) and the sizes tried before it.
    fn rounds(
        &mut self,
        (mut b, mut big): (f64, f64),
        rule: i32,
        e0: Energy,
        tried: &[Option<Energy>],
        of: impl Fn(&mut Self, f64, Option<Energy>, &[f64]) -> Energy,
    ) -> Rounds {
        let close = |a: f64, b: f64| (a - b).abs() < 1e-15;
        let mut m = Rounds {
            dt: 0.0,
            energy: e0,
            sizes: Vec::new(),
            close_call: false,
        };
        let mut best = self.rms(&e0);
        let mut all = vec![best];
        let mut known = tried.iter().copied();
        for _ in 0..11 {
            let mut dt = b;
            while dt <= big {
                let e = of(self, dt, known.next().flatten(), &m.sizes);
                let (r, neg) = (self.rms(&e), e.negative > 0);
                // 1.1: a folding first candidate lowers b tenfold and is tried again as it is
                // (the same positions, so the same energy; FS-1481)
                m.sizes.push(dt);
                while neg && close(dt, b) {
                    b /= 10.0;
                    m.sizes.push(dt);
                }
                if neg && rule == 1 {
                    break;
                }
                all.push(r);
                if r < best {
                    best = r;
                    (m.dt, m.energy) = (dt, e);
                }
                if close(m.dt, big) {
                    big *= 10.0;
                }
                dt *= 4.0;
            }
            known = [].iter().copied();
            big = 10.0 * b;
            if !close(m.dt, b) {
                break;
            }
            b /= 100.0;
            if b < 1e-15 {
                break;
            }
        }
        m.close_call = all.iter().filter(|&&r| alike(r, best)).count() > 1;
        m
    }

    /// The energy of the size `t` as FreeSurfer has it: every term at the places moved by it, from places with the
    /// rounding of the sizes tried `before` ([`drift`]).
    fn whole_at(&mut self, g: &[D3], t: f64, w: &Weights, before: &[f64]) -> Energy {
        let mut at = std::mem::take(&mut self.buf_scratch);
        at.resize(self.pos.len(), [0.0; 3]);
        let before: Vec<f32> = before.iter().map(|&t| t as f32).collect();
        // (in one pass, a piece at a time)
        const TOGETHER: usize = 1 << 10;
        (at.as_flattened_mut().par_chunks_mut(TOGETHER))
            .zip(self.pos.as_flattened().par_chunks(TOGETHER))
            .zip(g.as_flattened().par_chunks(TOGETHER))
            .with_min_len(16)
            .for_each(|((at, pos), g)| {
                at.copy_from_slice(pos);
                larmorx_core::wide::run(Drift {
                    p: at,
                    g,
                    sizes: &before,
                    then: Some(t as f32),
                });
            });
        let e = self.energy(&at, w);
        self.buf_scratch = at;
        if trace_search() {
            let r = self.rms(&e);
            eprintln!("trace whole {t:.6e} rms {r:.17} neg {}", e.negative);
        }
        e
    }

    /// The energy of the size `t` from the places as they stand, to its last bits where they matter (`whole`:
    /// everywhere). The parabola reads each RMS in single precision. FreeSurfer's smoothness sums displacements rounded to
    /// single precision, which the line's expansion `smooth` has not; so an RMS as near the middle between two
    /// single-precision numbers as that can move it (`near_the_middle`) is computed again, whole (FREE).
    fn energy_at(
        &mut self,
        g: &[D3],
        t: f64,
        w: &Weights,
        smooth: Option<f64>,
        whole: bool,
    ) -> Energy {
        if !whole {
            let e = self.energy_line(g, t, w, smooth);
            let r = self.rms(&e);
            let single = f64::from(r as f32);
            let ulp = f64::from((r as f32).next_up()) - single;
            let to_the_middle = 0.5 * ulp - (r - single).abs();
            if to_the_middle >= self.near_the_middle * r {
                return e;
            }
        }
        self.whole_at(g, t, w, &[])
    }

    /// The places as they are after `sizes` were tried ([`drift`]).
    fn drift(&mut self, g: &[D3], sizes: &[f64]) {
        let pt = crate::prof::start();
        drift(&mut self.pos, g, sizes);
        crate::prof::add(14, pt);
    }

    /// The energy at `pos + dt g` (a candidate of the step search).
    fn try_size(&mut self, g: &[D3], dt: f64, w: &Weights, smooth: Option<f64>) -> Energy {
        let e = self.energy_line(g, dt, w, smooth);
        if trace_search() {
            let r = self.rms(&e);
            eprintln!("trace try {dt:.6e} rms {r:.15} neg {}", e.negative);
        }
        e
    }

    /// The fold descent (§4.7, after an unfolding that leaves negative nodes; relay 31's exact
    /// rounds): rounds of a searched step on the Jacobian term alone (no averaging, the length
    /// limit, folds allowed in the search, the centre 0.1 in round 1 and `fold_dt` later: 0 there
    /// searches from 1e-6 with FS-1407's message) until no node is negative, the change is at most
    /// 0.01 % or 100 rounds are made. Its label weight being 0, the label term's marks, distances
    /// and energy stay as the step's own gradient left them; its RMS holds the barrier alone.
    /// Each round's move `dt g` becomes the last move `last` (§4.7, relay 32: the momentum after a
    /// fold descent). Returns whether no negative node is left.
    pub(crate) fn fold_descent(
        &mut self,
        p: &mut Process,
        w: &Weights,
        fold_dt: f64,
        last: &mut [D3],
    ) -> bool {
        let wj = Weights {
            l_ll: 0.0,
            l_jacobian: 1.0,
            l_smoothness: 0.0,
            l_label: 0.0,
            exp_k: w.exp_k,
            max_grad: w.max_grad,
            // (`-MAP` and `-LIKELIHOOD` keep their weights here too)
            extra: Extra {
                distance: 0.0,
                area: 0.0,
                ..w.extra
            },
        };
        let mut neg = self.negative_count(&self.pos);
        let rms_at = |reg: &mut Self| {
            let pos = std::mem::take(&mut reg.pos);
            let e = reg.energy(&pos, &wj);
            reg.pos = pos;
            reg.rms(&e)
        };
        let mut rms = rms_at(self);
        line(
            p,
            format!(
                "starting rms={}, neg={neg}, removing folds in lattice....",
                f("%2.3f", rms)
            ),
        );
        let mut ones = 0;
        for round in 1..=100 {
            if neg == 0 {
                break;
            }
            self.mending = true;
            let g = self.gradient(&wj, 0);
            self.mending = false;
            let centre = if round == 1 {
                0.1
            } else if fold_dt == 0.0 {
                // FS-1407: the base step 0 of registrations 1 and 2, searched from 1e-6
                p.error_printf(
                    larmorx_fs_core::process::codes::BAD_PARM,
                    b"orig dt = 0 in gcamFindOptimalTimeStep",
                );
                1e-6
            } else {
                fold_dt
            };
            let dt = self.searched_step(&g, &wj, centre, 0, 0, None);
            let gp = &g;
            self.pos
                .par_iter_mut()
                .zip(last.par_iter_mut())
                .enumerate()
                .with_min_len(4096)
                .for_each(|(i, (o, d))| {
                    *d = gp[i].map(|v| dt as f32 * v);
                    *o = along(*o, *d, 1.0);
                });
            let new_neg = self.negative_count(&self.pos);
            let new_rms = rms_at(self);
            let c = if rms.abs() < f64::from(f32::EPSILON) {
                0.0
            } else {
                100.0 * (rms - new_rms) / rms
            };
            line(
                p,
                format!(
                    "iter {round}, dt={}: new neg {new_neg}, old_neg {neg}, delta {}, rms={} ({}%)",
                    f("%2.6f", dt),
                    neg as i64 - new_neg as i64,
                    f("%2.3f", new_rms),
                    f("%2.3f", c)
                ),
            );
            ones = if neg == 1 && new_neg == 1 {
                ones + 1
            } else {
                0
            };
            if ones > 10
                && let Some(i) = self.last_negative()
            {
                // the one negative node; its flags 3 when the step's gradient marked it a label
                // node (likelihood ignored 1 + label node 2)
                let status = if self.label_node[i] { 3 } else { 0 };
                let [_, ny, nz] = self.dims;
                let (x, y, z) = (i / (ny * nz), (i / nz) % ny, i % nz);
                let (a1, a2) = self.node_volumes(&self.pos, x, y, z);
                let mean = crate::careg::terms::mean_volume;
                line(
                    p,
                    format!(
                        "neg @ ({x}, {y}, {z}): invalid = 0, status = {status}, orig_area = {}, area = {}",
                        f("%f", mean(self.a1o[i], self.a2o[i])),
                        f("%f", mean(a1, a2))
                    ),
                );
            }
            neg = new_neg;
            rms = new_rms;
            if c <= 0.01 {
                break;
            }
        }
        neg == 0
    }

    /// The energy at the places as they are.
    fn energy_here(&mut self, w: &Weights, quick: bool) -> Energy {
        if quick {
            return self.look(w);
        }
        let pos = std::mem::take(&mut self.pos);
        let e = self.energy(&pos, w);
        self.pos = pos;
        e
    }

    /// The last negative node in grid order (§4.4.1), if any.
    fn last_negative(&self) -> Option<usize> {
        let [_, ny, nz] = self.dims;
        (0..self.pos.len()).rev().find(|&i| {
            let (a1, a2) = self.node_volumes(&self.pos, i / (ny * nz), (i / nz) % ny, i % nz);
            self.counts(i) && crate::reg::is_negative(a1, a2, self.a1o[i], self.a2o[i])
        })
    }

    /// The positions `saved + delta` with `delta = dt g + momentum m` (`m` the last move, when
    /// there is one), into `self.pos`; the move into `delta`.
    fn take_step(
        &mut self,
        saved: &[P3],
        g: &[D3],
        dt: f64,
        last: Option<(&[D3], f64)>,
        delta: &mut Vec<D3>,
    ) {
        delta.resize(saved.len(), [0.0; 3]);
        self.pos
            .par_iter_mut()
            .zip(delta.par_iter_mut())
            .enumerate()
            .with_min_len(4096)
            .for_each(|(i, (o, d))| {
                *d = g[i].map(|v| dt as f32 * v);
                if let Some((m, k)) = last {
                    for a in 0..3 {
                        d[a] += k as f32 * m[i][a];
                    }
                }
                *o = along(saved[i], *d, 1.0);
            });
    }

    /// One descent at a fixed blur and averages (§4.6), with relay 29's exact rule for the
    /// switches and the end (§4.7).
    pub fn descent(&mut self, p: &mut Process, s: &RegSettings, w: &Weights, averages: i32) {
        self.clear_label_nodes();
        self.label_energy = 0.0;
        self.label_dist = s.label_dist;
        let n = self.pos.len();
        let mut last = std::mem::take(&mut self.buf_last);
        last.resize(n, [0.0; 3]);
        last.par_iter_mut()
            .with_min_len(4096)
            .for_each(|v| *v = [0.0; 3]);
        // a relief's last move stands for the last step's (§4.12)
        let mut have_last = {
            let mut g = Vec::new();
            let did = self.relieve(p, w, s, &mut g, &mut last).is_some();
            if did {
                self.recycle(g);
            }
            did
        };
        let pd = crate::prof::start();
        let pt = crate::prof::start();
        // (the quick way: `crate::quick`)
        let quick = self.quick_way(w, s);
        let e = self.energy_here(w, quick);
        crate::prof::add(10, pt);
        let mut rms_last = self.rms(&e);
        // the barrier's sum and the negative nodes of the energy at the current positions (with
        // these weights): the search's starting energy takes them (FREE: the same values)
        let mut known = Some(Known::of(&e));
        line(
            p,
            format!("GCAMRegisterLevel(): init RMS {}", f("%g", rms_last)),
        );
        if self.stops_at_several_likelihoods(p, w) {
            return;
        }
        let base = ((averages.max(0) as f64).sqrt() + 1.0) * s.dt;
        let both = s.integration == 0;
        let fixed = s.integration == 1;
        // the kind of step: searched (true) or momentum / fixed steps (false)
        let mut searched = !fixed;
        let mut mom_dt = base;
        let mut last_searched_dt = 0.0f64;
        let mut small = 0;
        let mut end_mark = 0;
        let mut good = false;
        let mut c_prev = 0.0f64;
        let mut delta = std::mem::take(&mut self.buf_delta);
        let mut saved = std::mem::take(&mut self.buf_saved);
        // the direction of a step that was taken back: the next one's (the quick way), and the energy it starts from
        let mut kept: Option<Vec<D3>> = None;
        let mut from_here = e;
        for _step in 0..s.niterations.max(0) {
            let (tol, allowance) = if both && !searched && !experiment("MOMTOL") {
                (s.tol / 2.0, 2 * s.nsmall)
            } else {
                (s.tol, s.nsmall)
            };
            let was_searched = searched;
            let mut g = match kept.take() {
                Some(g) => g,
                None if quick => {
                    let g = self.looked(w, averages);
                    from_here = self.looked_start();
                    g
                }
                None => self.gradient(w, averages),
            };
            let (mut dt, use_last) = if searched {
                let dt = if quick {
                    self.quick_search(&g, w, base, averages, s.noneg, from_here)
                } else {
                    self.searched_step(&g, w, base, averages, s.noneg, known)
                };
                (given_size().unwrap_or(dt), false)
            } else if fixed {
                (base, have_last)
            } else {
                (mom_dt, have_last)
            };
            let pt = crate::prof::start();
            let momentum = use_last.then_some(s.momentum);
            if quick {
                // (in place: the last move says where the step began)
                self.move_on(&g, dt, momentum, &mut last);
            } else {
                // the positions before the step become the saved ones (FREE: their buffers swapped
                // rather than copied; the step writes every position)
                std::mem::swap(&mut saved, &mut self.pos);
                self.pos.resize(n, [0.0; 3]);
                let last = momentum.map(|k| (&last[..], k));
                self.take_step(&saved, &g, dt, last, &mut delta);
            }
            crate::prof::add(7, pt);
            // (a retry of the step then follows the relief's last direction, §4.12)
            // (and the step's first look for folds takes the relief's last count, that of a round taken back too)
            let relief = self.relieve(p, w, s, &mut g, &mut delta);
            let pt = crate::prof::start();
            // the energy where the step leads (FREE: before its folds are looked for, relay 39): it counts
            // the negative nodes, and without one there is nothing to retry or unfold
            let e = self.energy_here(w, quick);
            let mut after = (relief.unwrap_or(e.negative) == 0 || s.noneg < 0).then_some(e);
            crate::prof::add(9, pt);
            let pt = crate::prof::start();
            let mut retries = -1i32;
            // the last step's move stands in `last` already
            let mut in_place = quick;
            if quick && after.is_none() {
                self.where_from(&last, &mut saved);
            }
            if after.is_none() && s.noneg == 1 {
                // §4.6 step 4: retried without momentum at the same size, then halved up to 51 times
                // (FREE: a size's folds looked for along the line, the step taken at the last one)
                let mut ok = false;
                let mut undone = Vec::new();
                for h in 0..=51 {
                    retries = h;
                    if h > 0 {
                        undone.push(dt);
                        dt *= 0.5;
                    }
                    if !self.folds(&saved, Some((&g, dt))) {
                        ok = true;
                        break;
                    }
                }
                // (the folding step goes back to the saved places; each retry after it is taken back from where it led)
                let mut from = std::mem::take(&mut self.buf_scratch);
                copy_par(&mut from, &saved);
                drift(&mut from, &g, &undone);
                self.take_step(&from, &g, dt, None, &mut delta);
                in_place = false;
                self.buf_scratch = from;
                if !ok {
                    // the saved positions back; the last move stays the last retry's (§4.7,
                    // "Taking a move back")
                    copy_par(&mut self.pos, &saved);
                }
                if !searched {
                    mom_dt = dt;
                }
            }
            crate::prof::add(7, pt);
            let folded = after.is_none();
            if searched {
                last_searched_dt = dt;
            }
            if !in_place {
                std::mem::swap(&mut last, &mut delta);
            }
            have_last = true;
            // a diagnostic: the negative nodes the step left (before any unfolding)
            let folds = if trace() {
                let n = self.negative_count(&self.pos);
                if n > 0 {
                    // the folded nodes' labels and how many lie within two nodes of a label node
                    let [nx, ny, nz] = self.dims;
                    let mut labels = std::collections::BTreeMap::<u16, usize>::new();
                    let mut near = 0usize;
                    for i in 0..self.pos.len() {
                        let (x, y, z) = (i / (ny * nz), (i / nz) % ny, i % nz);
                        let (a1, a2) = self.node_volumes(&self.pos, x, y, z);
                        if !crate::reg::is_negative(a1, a2, self.a1o[i], self.a2o[i]) {
                            continue;
                        }
                        *labels.entry(self.label[i]).or_default() += 1;
                        let mut hit = false;
                        for qx in x.saturating_sub(2)..(x + 3).min(nx) {
                            for qy in y.saturating_sub(2)..(y + 3).min(ny) {
                                for qz in z.saturating_sub(2)..(z + 3).min(nz) {
                                    hit |= self.label_node[(qx * ny + qy) * nz + qz];
                                }
                            }
                        }
                        near += usize::from(hit);
                    }
                    let mut top: Vec<(usize, u16)> = labels.iter().map(|(&l, &c)| (c, l)).collect();
                    top.sort_unstable_by(|a, b| b.cmp(a));
                    top.truncate(4);
                    eprintln!("trace folds {n} near-label-nodes {near} labels {top:?}");
                }
                n
            } else {
                0
            };
            if experiment("UNFOLDCLR") && s.noneg >= 0 && self.negative_count(&self.pos) > 0 {
                // an experiment: a step that folds leaves no momentum to the next one
                have_last = false;
            }
            let pt = crate::prof::start();
            if after.is_none()
                && s.noneg >= 0
                && !self.unfold(p, s.spacing)
                && !self.fold_descent(p, w, s.fold_dt, &mut last)
            {
                line(
                    p,
                    "---------- unfolding failed - restoring original position --------------------",
                );
                copy_par(&mut self.pos, &saved);
            }
            crate::prof::add(8, pt);
            let pt = crate::prof::start();
            let e = match after.take() {
                Some(e) => e,
                None => self.energy_here(w, quick),
            };
            known = Some(Known::of(&e));
            let new_rms = self.rms(&e);
            let mut c = if rms_last.abs() < f64::from(f32::EPSILON) {
                0.0
            } else {
                100.0 * (rms_last - new_rms) / rms_last
            };
            let improving = is_improving(c, c_prev);
            let mut step_rms = new_rms;
            let undone = c <= 0.0;
            if c <= 0.0 {
                // undone: the saved positions back, the end mark set to 1, the RMS there again
                if experiment("UNDOSUB") {
                    // an experiment: the step's move subtracted (the unfolding's corrections kept)
                    let lp = &last;
                    self.pos
                        .par_iter_mut()
                        .zip(lp.par_iter())
                        .with_min_len(4096)
                        .for_each(|(o, d)| {
                            for a in 0..3 {
                                o[a] -= f64::from(d[a]);
                            }
                        });
                } else if quick && !folded {
                    self.where_from(&last, &mut saved);
                    std::mem::swap(&mut self.pos, &mut saved);
                } else {
                    copy_par(&mut self.pos, &saved);
                }
                if s.uncompress.is_none() {
                    end_mark = 1;
                }
                let e = if quick {
                    // (the places the step started from: its direction is the next one's too)
                    self.looked_elsewhere();
                    from_here
                } else {
                    self.energy_here(w, false)
                };
                known = Some(Known::of(&e));
                step_rms = self.rms(&e);
            }
            crate::prof::add(9, pt);
            let mut ended = false;
            if c < tol && !improving {
                small += 1;
                if small >= allowance || c <= 0.0 {
                    if both {
                        if !good {
                            end_mark += 1;
                        }
                        if end_mark >= 2 {
                            ended = true;
                        } else {
                            if searched {
                                mom_dt = if last_searched_dt.abs() < 1e-15 || experiment("MOMBASE")
                                {
                                    base
                                } else {
                                    last_searched_dt
                                };
                                c = 0.0;
                            }
                            searched = !searched;
                            good = false;
                            small = 0;
                            have_last = false;
                            if searched && self.relieve(p, w, s, &mut g, &mut last).is_some() {
                                known = None;
                            }
                        }
                    } else {
                        ended = true;
                    }
                }
            } else if c >= tol {
                good = true;
                end_mark = 0;
                small = 0;
            }
            if trace() {
                // the mean length of the step's whole move and of its gradient part
                let (mv, gp) = last
                    .par_iter()
                    .zip(g.par_iter())
                    .map(|(d, q)| (d.map(f64::from), q.map(f64::from)))
                    .map(|(d, q)| (dot(d, d).sqrt(), dt.abs() * dot(q, q).sqrt()))
                    .reduce(|| (0.0, 0.0), |a, b| (a.0 + b.0, a.1 + b.1));
                eprintln!(
                    "trace move {:.6e} grad {:.6e}",
                    mv / n as f64,
                    gp / n as f64
                );
                eprintln!(
                    "trace step {} kind {} dt {:.12e} retries {} folds {} rms {:.6} c {:.4} undone {} small {} end {} good {} ended {}",
                    _step,
                    if was_searched { "s" } else { "m" },
                    dt,
                    retries,
                    folds,
                    new_rms,
                    c,
                    new_rms >= rms_last,
                    small,
                    end_mark,
                    good,
                    ended
                );
            }
            if let Some(folder) = crate::diag::switch("LARMORX_CAREG_DUMP_STEPS") {
                dump_positions(Path::new(&folder), &self.pos);
            }
            if quick && undone {
                kept = Some(g);
            } else {
                self.recycle(g);
            }
            c_prev = c;
            rms_last = step_rms;
            if ended {
                break;
            }
            line(p, "");
        }
        self.buf_last = last;
        self.buf_delta = delta;
        self.buf_saved = saved;
        crate::prof::add(11, pd);
    }
}

/// Whether a step whose RMS changed by `c` percent improves more than the previous step's
/// `c_prev` (§4.7, the exact rule's items 1 and 2): `c >= c_prev` and `|c| >= FLT_EPSILON`, and
/// never when `c <= 0` (such a step is undone). So an undone step that follows an undone step of
/// the other kind ends the descent (relay 34: read as improving when its `c` was not below the
/// previous undone step's, that searched step was repeated, identical and undone, up to the 500th
/// step; the positions, and so the morph, the same, the time up to five times as long).
fn is_improving(c: f64, c_prev: f64) -> bool {
    c > 0.0 && c >= c_prev && c.abs() >= f64::from(f32::EPSILON)
}

/// What is known of the energy where a search starts: the barrier's sum, the negative nodes, and the smoothness as the
/// whole energy has it.
#[derive(Clone, Copy)]
pub(crate) struct Known {
    pub jacobian: f64,
    pub negative: usize,
    pub smoothness: f64,
}

impl Known {
    pub(crate) fn of(e: &Energy) -> Known {
        Known {
            jacobian: e.jacobian,
            negative: e.negative,
            smoothness: e.smoothness,
        }
    }
}

/// What the search's rounds found: the best size (0: none lowers the RMS), its energy, every size tried in order, and
/// whether another came so near that the last bits of the sums decided.
struct Rounds {
    dt: f64,
    energy: Energy,
    sizes: Vec<f64>,
    close_call: bool,
}

/// Whether two RMS may stand in the other order with a sum's last bits.
fn alike(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-9 * b
}

/// Whether a search gains so little that its sizes are told apart by single places which the image's sampling rounds
/// the one way or the other (1e-8 of the RMS).
fn near_rest(start: f64, best: f64) -> bool {
    start - best < 1e-6 * start
}

/// The places as FreeSurfer's search leaves them (§4.7): each size tried is added to the places in double precision and
/// taken away again, and a move of thousands of voxels costs a place its last bits. The next step starts from there.
/// (FREE: all sizes in one pass over the nodes.)
fn drift(pos: &mut [P3], g: &[D3], sizes: &[f64]) {
    const TOGETHER: usize = 1 << 10;
    if sizes.is_empty() {
        return;
    }
    let sizes: Vec<f32> = sizes.iter().map(|&t| t as f32).collect();
    (pos.as_flattened_mut().par_chunks_mut(TOGETHER))
        .zip(g.as_flattened().par_chunks(TOGETHER))
        .with_min_len(16)
        .for_each(|(p, g)| {
            larmorx_core::wide::run(Drift {
                p,
                g,
                sizes: &sizes,
                then: None,
            })
        });
}

/// Numbers `p` to which `t g` was added and taken away again for each of `sizes` (`t g` in single precision), then
/// added for good for the size `then`.
struct Drift<'a> {
    p: &'a mut [f64],
    g: &'a [f32],
    sizes: &'a [f32],
    then: Option<f32>,
}

impl larmorx_core::wide::Kernel for Drift<'_> {
    type Out = ();

    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        let n = self.p.len();
        let (p, g) = (&mut self.p[..n], &self.g[..n]);
        for &t in self.sizes {
            for i in 0..n {
                let d = f64::from(t * g[i]);
                p[i] = (p[i] + d) - d;
            }
        }
        if let Some(t) = self.then {
            for i in 0..n {
                p[i] += f64::from(t * g[i]);
            }
        }
    }
}

/// `dst := src`, copied on threads.
fn copy_par(dst: &mut Vec<P3>, src: &[P3]) {
    dst.resize(src.len(), [0.0; 3]);
    dst.par_chunks_mut(1 << 14)
        .zip(src.par_chunks(1 << 14))
        .for_each(|(d, s)| d.copy_from_slice(s));
}

/// A diagnostic (`LARMORX_CAREG_STEP_SIZES=<size>,<size>,...`, relay 39): the run's searched steps
/// take these sizes in turn instead of their search's (`-` or past the end: the search's own), to
/// follow another run's path (FreeSurfer's, whose sizes `tools/step_sizes.py` finds) step by step.
fn given_size() -> Option<f64> {
    static SIZES: OnceLock<Vec<Option<f64>>> = OnceLock::new();
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let sizes = SIZES.get_or_init(|| {
        crate::diag::text("LARMORX_CAREG_STEP_SIZES")
            .map(|v| v.split(',').map(|s| s.parse().ok()).collect())
            .unwrap_or_default()
    });
    sizes.get(NEXT.fetch_add(1, Ordering::Relaxed)).copied()?
}

/// A diagnostic (`LARMORX_CAREG_DUMP_STEPS=<folder>`, relay 39): the positions after each step of the
/// run, `<folder>/step-<k>.f64` (k from 1, little-endian doubles in node order).
fn dump_positions(folder: &Path, pos: &[P3]) {
    static STEP: AtomicUsize = AtomicUsize::new(0);
    let k = STEP.fetch_add(1, Ordering::Relaxed) + 1;
    let bytes: Vec<u8> = pos.iter().flatten().flat_map(|v| v.to_le_bytes()).collect();
    if let Err(e) = std::fs::write(folder.join(format!("step-{k}.f64")), bytes) {
        eprintln!("step {k}: {e}");
    }
}

/// Whether `LARMORX_CAREG_TRACE_SEARCH` asks for a line per trial of the step search on standard
/// error (a diagnostic outside FreeSurfer's output, relay 36).
pub(crate) fn trace_search() -> bool {
    static T: OnceLock<bool> = OnceLock::new();
    *T.get_or_init(|| crate::diag::on("LARMORX_CAREG_TRACE_SEARCH"))
}

/// Whether `LARMORX_CAREG_TRACE` asks for a line per descent step on standard error (a
/// diagnostic outside FreeSurfer's output).
pub(crate) fn trace() -> bool {
    static T: OnceLock<bool> = OnceLock::new();
    *T.get_or_init(|| crate::diag::on("LARMORX_CAREG_TRACE"))
}

/// Whether the experiment `LARMORX_CAREG_X=<name>[,...]` is asked for (a diagnostic outside
/// FreeSurfer's behaviour).
pub(crate) fn experiment(name: &str) -> bool {
    static X: OnceLock<Vec<String>> = OnceLock::new();
    X.get_or_init(|| {
        crate::diag::text("LARMORX_CAREG_X")
            .map(|v| v.split(',').map(str::to_owned).collect())
            .unwrap_or_default()
    })
    .iter()
    .any(|v| v == name)
}

/// The place of the minimum of `f` over `0..=last` with its value, walking from `from` to the lower
/// neighbour until neither is lower (of equal values the first), where `f` falls to one minimum and
/// rises; `None` when it finds no finite value.
pub(crate) fn bracket(
    from: usize,
    last: usize,
    mut f: impl FnMut(usize) -> f64,
) -> Option<(usize, f64)> {
    let mut start = from.min(last);
    let mut v = f(start);
    while v == f64::INFINITY && start > 0 {
        start -= 1;
        v = f(start);
    }
    let mut k = start;
    while k < last {
        let up = f(k + 1);
        if up >= v || up.is_nan() {
            break;
        }
        (k, v) = (k + 1, up);
    }
    if k == start {
        while k > 0 {
            let down = f(k - 1);
            if down > v || down.is_nan() {
                break;
            }
            (k, v) = (k - 1, down);
        }
    }
    v.is_finite().then_some((k, v))
}

/// The refinement's four sizes around the round's best `d` (§4.7, "The searched step", item 3), in
/// double as the spec writes them: `d - 0.2 d`, `d - 0.4 d`, `d + 0.2 d`, `d + 0.4 d` (`0.8 d` and
/// the like can differ in the last bit). `LARMORX_CAREG_X=PARAB_R36`: relay 36's `0.8 d` ... `1.4 d`.
pub(crate) fn refinement_sizes(d: f64) -> [f64; 4] {
    if experiment("PARAB_R36") {
        return [0.8 * d, 0.6 * d, 1.2 * d, 1.4 * d];
    }
    [d - d * 0.2, d - d * 0.4, d + d * 0.2, d + d * 0.4]
}

/// The vertex of the least-squares parabola `r = alpha t^2 + 2 beta t + gamma` through the pairs,
/// in single precision in FreeSurfer's order (§4.7, "The fit's arithmetic", MUST since the spec's
/// relay 38): the design matrix's rows `[t^2, 2t, 1]`, each element the double product rounded
/// once to `f32`, the values rounded to `f32`; `M = X'X` and `v = X'y` as float sums of float
/// products in the pairs' order; `M`'s closed-form 3 x 3 inverse; `(alpha, beta, _) = inv M . v`;
/// then `-beta / alpha` in double. No fit when the determinant is 0 or an element of the inverse is
/// not finite, no vertex unless `alpha` is finite and `|alpha| >= 2^-23`.
///
/// The order decides the path: the vertex is often extrapolated (the five sizes within `0.6 d` to
/// `1.4 d`, the vertex beyond), where the normal equations are ill-conditioned in single precision.
/// `LARMORX_CAREG_X=PARAB_R36` restores relay 36's order (a diagnostic): the pseudo-inverse
/// `inv M X'` formed first, then its product with the values, and the vertex in single precision.
pub(crate) fn parabola_minimum(pairs: &[(f64, f64)]) -> Option<f64> {
    let r36 = experiment("PARAB_R36");
    let (alpha, beta) = parabola_fit(pairs, r36)?;
    if !alpha.is_finite() || alpha.abs() < f32::EPSILON {
        return None;
    }
    if r36 {
        return Some(f64::from(-beta / alpha));
    }
    Some(-f64::from(beta) / f64::from(alpha))
}

/// The fit of [`parabola_minimum`]: `alpha` and `beta`, with the products in FreeSurfer's order or
/// (`pseudo_inverse_first`) in relay 36's.
fn parabola_fit(pairs: &[(f64, f64)], pseudo_inverse_first: bool) -> Option<(f32, f32)> {
    use larmorx_core::vnl_fixed::{det3, inverse3};
    let rows = pairs
        .iter()
        .map(|&(t, r)| ([(t * t) as f32, (2.0 * t) as f32, 1.0f32], r as f32));
    let mut m = [[0.0f32; 3]; 3];
    let mut v = [0.0f32; 3];
    for (row, y) in rows.clone() {
        for i in 0..3 {
            for j in 0..3 {
                m[i][j] += row[i] * row[j];
            }
            v[i] += row[i] * y;
        }
    }
    if det3(&m) == 0.0 {
        return None;
    }
    let inv = inverse3(&m);
    if inv.iter().flatten().any(|e| !e.is_finite()) {
        return None;
    }
    // a float sum from 0 of float products
    let dot = |a: &[f32; 3], b: &[f32; 3]| (0..3).fold(0.0f32, |s, k| s + a[k] * b[k]);
    let p = |i: usize| {
        if pseudo_inverse_first {
            rows.clone()
                .fold(0.0f32, |s, (row, y)| s + dot(&inv[i], &row) * y)
        } else {
            dot(&inv[i], &v)
        }
    };
    Some((p(0), p(1)))
}

/// A diagnostic outside FreeSurfer's behaviour (`LARMORX_CAREG_EVAL=<morph>`, before
/// registration 4): the energies at a morph file's ORIGINAL positions (for FreeSurfer's final
/// morph: its positions at registration 4's last level, before the reset) with the weights of
/// the level of averages 1, then after the reset, then at the file's current positions; printed
/// on standard error, and the program ends.
pub fn eval_diagnostic(p: &mut Process, reg: &mut Reg, s: &RegSettings) {
    let Some(v) = crate::diag::switch("LARMORX_CAREG_EVAL") else {
        return;
    };
    let name = v.to_string_lossy();
    let Ok(Some(m)) = crate::invert::read_morph(p, name.as_bytes(), &Default::default()) else {
        eprintln!("eval: the morph does not read");
        std::process::exit(2);
    };
    reg.clear_label_nodes();
    reg.label_energy = 0.0;
    let show = |reg: &mut Reg, what: &str, w: &Weights| {
        let pos = std::mem::take(&mut reg.pos);
        let e = reg.energy(&pos, w);
        reg.pos = pos;
        eprintln!(
            "eval {what}: rms {:.6} ll {:.3} jacobian {:.3} smoothness {:.3} label {:.3} negative {}",
            reg.rms(&e),
            e.ll,
            e.jacobian,
            e.smoothness,
            e.label,
            e.negative
        );
    };
    for a in [256, 64, 16, 4, 1] {
        reg.pos.clone_from(&m.orig);
        let w = weights(s, s.l_smoothness_base / (a as f64 + 1.0));
        show(reg, &format!("orig positions, averages {a}"), &w);
    }
    reg.reset_metric();
    let w = weights(s, s.l_smoothness_base);
    show(reg, "orig positions after the reset", &w);
    reg.pos.clone_from(&m.pos);
    show(reg, "final positions after the reset", &w);
    std::process::exit(0);
}

/// A sub-level's blur of the input (§4.5 step 3): stored in the input's type. A 16-bit unsigned
/// input (FS-1486): blurred as the other integer types by default (rule A); FreeSurfer's three
/// refusals and the input unblurred under `reproduce`.
///
/// Every registration's levels blur the same input with the same two widths (2 and 0.5 voxels by
/// default), so the blurs that are bytes are `kept` (FREE: relay 38).
pub fn blur_input(
    p: &mut Process,
    image: &Image,
    sigma: f64,
    kind: i32,
    kept: &mut Vec<(f64, Arc<Image>)>,
) -> Arc<Image> {
    if kind == crate::mgh::kind::USHRT {
        if p.mode().reproduce() {
            unsupported_ushort(p);
            p.note(
                &larmorx_core::defects::FS_1486,
                "a 16-bit unsigned input is not blurred (FreeSurfer's convolution refuses the type)",
            );
            return Arc::new(image.clone().for_sampling());
        }
        p.note(
            &larmorx_core::defects::FS_1486,
            "a 16-bit unsigned input blurred as the other integer types (FreeSurfer leaves it unblurred)",
        );
    }
    if let Some((_, blurred)) = kept.iter().find(|k| k.0 == sigma) {
        return blurred.clone();
    }
    let blurred = Arc::new(blur(image, sigma, kind).for_sampling());
    if blurred.is_bytes() {
        kept.push((sigma, blurred.clone()));
    }
    blurred
}

/// FS-1486 under `reproduce`: the three passes' C-style errors of a blur refused for a 16-bit
/// unsigned volume.
pub fn unsupported_ushort(p: &mut Process) {
    p.flush();
    for _ in 0..3 {
        p.errno = 0;
        p.error_printf(
            larmorx_fs_core::process::codes::UNSUPPORTED,
            b"MRIconvolve1d: unsupported dst pixel format 10",
        );
    }
    p.flush();
}

/// One registration (§4.5): levels of averages, two blurs each, a descent at each.
pub fn register(reg: &mut Reg, p: &mut Process, image: &Image, s: &mut RegSettings) {
    let t0 = Instant::now();
    let pr = crate::prof::start();
    line(p, "Starting GCAMregister()");
    if s.relabel_first && s.averages <= s.relabel_averages {
        reg.labels_of_the_image(p);
    } else {
        reg.labels_of_the_atlas(p);
    }
    let npasses = if s.scale_smoothness.is_some() { 2 } else { 1 };
    let scaled = s.scale_smoothness.is_none_or(|k| k != 0);
    line(p, format!("npasses = {npasses}, nlevels = {}", s.levels));
    // the base smoothness weight of this registration's passes (restored at its end: a local)
    let mut base = s.l_smoothness_base;
    for pass in 0..npasses {
        line(
            p,
            format!("#pass# {} of {npasses} ************************", pass + 1),
        );
        if pass == 0 {
            line(p, "enabling zero nodes");
        }
        let ended = register_pass(reg, p, image, s, pass, base, scaled);
        if reg.failed.is_some() {
            return;
        }
        if ended {
            break;
        }
        if !scaled && pass + 1 < npasses {
            // the smoothness weight for this registration alone; FS-1484: the distance's by 16 for all that
            // follow too
            base /= 4.0;
            s.extra.distance /= 16.0;
        }
    }
    line(
        p,
        format!(
            "GCAMregister done in {} min",
            f("%g", t0.elapsed().as_secs_f64() / 60.0)
        ),
    );
    crate::prof::add(12, pr);
}

/// One pass of a registration (spec §4.5's schedule): the levels, their sub-levels and descents. Whether
/// `-MIN_AVGS` ended it (the registration's other pass is then left out too).
fn register_pass(
    reg: &mut Reg,
    p: &mut Process,
    image: &Image,
    s: &RegSettings,
    pass: i32,
    base: f64,
    scaled: bool,
) -> bool {
    let mut a = s.averages;
    for level in (0..s.levels).rev() {
        if a == s.reset_averages {
            line(p, "resetting metric properties...");
            reg.reset_metric();
        }
        let l_s = if scaled {
            base / (a as f64 + 1.0)
        } else {
            base
        };
        line(
            p,
            format!("setting smoothness cost coefficient to {}", f("%2.3f", l_s)),
        );
        let w = weights(s, l_s);
        let mut sigma = s.sigma;
        let mut sub = 0;
        let lt = Instant::now();
        loop {
            line(p, "");
            let tsec = if sub == 0 {
                0.0
            } else {
                lt.elapsed().as_secs_f64()
            };
            line(
                p,
                format!(
                    "#GCAMreg# pass {pass} level1 {level} level2 {sub} tsec {} sigma {}",
                    f("%g", tsec),
                    f("%g", sigma)
                ),
            );
            // (a weight of 0 is not named)
            let named = [
                ("map", s.extra.map),
                ("jacobian", s.l_jacobian),
                ("label", s.l_label),
                ("dist", s.extra.distance),
                ("log_likelihood", s.l_ll),
                ("smoothness", l_s),
                ("area", s.extra.area),
            ];
            let weights: String = named
                .iter()
                .filter(|(_, w)| *w != 0.0)
                .map(|(name, w)| format!("l_{name}={} ", f("%2.2f", *w)))
                .collect();
            line(p, weights);
            let kind = match s.integration {
                1 => 1,
                2 => 0,
                _ => 2,
            };
            line(
                p,
                format!(
                    "tol={}, dt={}, exp_k={}, momentum={}, levels={}, niter={}, lbl_dist={}, avgs={a}, sigma={},type={kind}, relabel={}, neg={}",
                    f("%2.2e", s.tol),
                    f("%2.2e", s.dt),
                    f("%2.1f", s.exp_k),
                    f("%2.2f", s.momentum),
                    s.levels,
                    s.niterations,
                    f("%2.2f", s.label_dist),
                    f("%2.1f", sigma),
                    i32::from(a <= s.relabel_averages),
                    match s.noneg {
                        r if r > 0 => "no",
                        0 => "yes",
                        _ => "yes+",
                    }
                ),
            );
            line(p, "");
            if a <= s.relabel_averages && level + 1 < s.levels {
                reg.labels_of_the_image(p);
            }
            if sigma.abs() < 1e-15 {
                // `-S 0`: no blur and no line; the descent reads the input itself
                reg.blurred = Arc::new(image.clone().for_sampling());
                reg.blurred_more = reg.more.iter().map(|m| Arc::new(m.clone())).collect();
            } else {
                line(
                    p,
                    format!(
                        "blurring input image with Gaussian with sigma={}...",
                        f("%2.3f", sigma)
                    ),
                );
                reg.blurred = blur_input(p, image, sigma, s.input_kind, &mut reg.blurs);
                if !(s.input_kind == crate::mgh::kind::USHRT && p.mode().reproduce()) {
                    let more = reg.more.iter();
                    let blurred = more.map(|m| Arc::new(blur(m, sigma, s.input_kind)));
                    reg.blurred_more = blurred.collect();
                }
            }
            if s.extra.likelihood != 0.0 {
                p.note(&FS_2327, "-LIKELIHOOD near the faces of the image");
                reg.slopes = Slopes::new(sigma, p.mode().reproduce());
            }
            if let Some(n) =
                crate::diag::text("LARMORX_CAREG_BENCH").and_then(|v| v.parse::<usize>().ok())
            {
                // a diagnostic outside FreeSurfer's behaviour: the parts' times, then the end
                reg.bench(&w, a, n);
                std::process::exit(0);
            }
            if reg.stops_at_a_singular_class(p) {
                return true;
            }
            reg.descent(p, s, &w, a);
            if reg.failed.is_some() {
                return true;
            }
            sigma /= 4.0;
            sub += 1;
            // at most as many sub-levels as the schedule has levels (§4.5 step 3, relay 34)
            if sigma < 0.4 || sub >= s.levels {
                break;
            }
        }
        a /= 4;
        if a < s.min_averages {
            return true;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    /// The walk to the minimum from every start finds the scan's first minimum, whatever the values past a
    /// fold (infinite), with each candidate asked for once.
    #[test]
    fn bracket_finds_the_minimum() {
        for (values, want) in [
            (vec![9.0, 8.0, 7.0, 5.0, 6.0, 8.0], 3),
            (vec![9.0, 8.0, 7.0, 5.0, 5.0, 8.0], 3),
            (vec![1.0, 2.0, 3.0], 0),
            (vec![3.0, 2.0, 1.0], 2),
            (vec![3.0, 2.0, 2.5, f64::INFINITY, f64::INFINITY], 1),
            (vec![4.0], 0),
        ] {
            for from in 0..8 {
                let mut asked = vec![0; values.len()];
                let got = super::bracket(from, values.len() - 1, |k| {
                    asked[k] += 1;
                    values[k]
                });
                let start = from.min(values.len() - 1);
                // from the right of two equal values the walk goes on to the left one
                assert_eq!(got, Some((want, values[want])), "{values:?} from {start}");
                assert!(asked.iter().all(|&n| n <= 2), "{asked:?}");
            }
        }
        let none = super::bracket(2, 3, |_| f64::INFINITY);
        assert_eq!(none, None);
        assert_eq!(super::bracket(1, 3, |_| f64::NAN), None);
    }

    /// The parabola's fit in FreeSurfer's order (§4.7, "The fit's arithmetic"): the pairs of eight
    /// searched steps of ds004173-sub-603309 (`d` and the five RMS values, a trace's digits) and
    /// the spec's exact parabola with its vertex at 5; `alpha`, `beta` and the vertex are what
    /// FreeSurfer's own float matrix functions give for them (the open tool `parabola.py`), in
    /// its order and in the pseudo-inverse's.
    #[test]
    #[allow(clippy::type_complexity)]
    fn parabola_in_freesurfers_order() {
        let cases: [(f64, [f64; 5], (u32, u32), Option<f64>, (u32, u32)); 9] = [
            (
                92.48,
                [
                    0.826922973,
                    0.836147489,
                    0.846301227,
                    0.818863721,
                    0.811977769,
                ],
                (0x35db_4000, 0xb9c7_a000),
                Some(233.085_518_814_139_1),
                (0x35db_0e00, 0xb9c7_6a80),
            ),
            (
                92.48,
                [
                    0.790429477,
                    0.795320344,
                    0.801059448,
                    0.786499271,
                    0.783394503,
                ],
                (0x35b1_4000, 0xb97a_6000),
                Some(180.806_770_098_730_6),
                (0x35b1_b400, 0xb97a_9c00),
            ),
            (
                92.48,
                [
                    0.709945933,
                    0.709994992,
                    0.710062551,
                    0.709917014,
                    0.709904408,
                ],
                (0x3348_0000, 0xb640_0000),
                None,
                (0x334e_4000, 0xb645_e000),
            ),
            (
                103.68,
                [
                    0.621120806,
                    0.621215944,
                    0.621340098,
                    0.621055070,
                    0.621015227,
                ],
                (0x3280_0000, 0xb680_0000),
                None,
                (0x328d_0000, 0xb682_6000),
            ),
            (
                32.0,
                [
                    0.564913779,
                    0.565054811,
                    0.565221325,
                    0.564798504,
                    0.564710135,
                ],
                (0x3450_0000, 0xb7b0_0000),
                Some(108.307_692_307_692_3),
                (0x3458_c000, 0xb7ad_9000),
            ),
            (
                0.32,
                [
                    0.529229656,
                    0.529243083,
                    0.529257396,
                    0.529216707,
                    0.529204767,
                ],
                (0x3a80_0000, 0x39c0_0000),
                Some(-0.375),
                (0x3a5a_8000, 0x39b6_8000),
            ),
            (
                0.08,
                [
                    0.457442130,
                    0.457472753,
                    0.457517991,
                    0.457425627,
                    0.457423420,
                ],
                (0x3d14_0000, 0xba80_0000),
                Some(0.027_027_027_027_027_03),
                (0x3d1c_9000, 0xbaac_0000),
            ),
            (
                1.28,
                [
                    0.828147312,
                    0.829162851,
                    0.830350051,
                    0.827309756,
                    0.826649012,
                ],
                (0x3aba_0000, 0xbb5b_0000),
                Some(2.354_838_709_677_419_5),
                (0x3ab9_4400, 0xbb5a_8c00),
            ),
            (
                2.0,
                [
                    2.0,
                    2.0 - 2.0 * 0.2,
                    2.0 - 2.0 * 0.4,
                    2.0 + 2.0 * 0.2,
                    2.0 + 2.0 * 0.4,
                ]
                .map(|t: f64| 0.82 - 0.004 * t + 0.0004 * t * t),
                (0x39be_0000, 0xbb05_8000),
                Some(5.621_052_631_578_947),
                (0x39bb_5800, 0xbb03_e000),
            ),
        ];
        for (d, r, bits, vertex, other) in cases {
            let t = super::refinement_sizes(d);
            let pairs = [
                (d, r[0]),
                (t[0], r[1]),
                (t[1], r[2]),
                (t[2], r[3]),
                (t[3], r[4]),
            ];
            let fit = |first| {
                let (a, b) = super::parabola_fit(&pairs, first).expect("a fit");
                (a.to_bits(), b.to_bits())
            };
            assert_eq!(fit(false), bits, "d {d}");
            assert_eq!(fit(true), other, "d {d}, the pseudo-inverse first");
            assert_eq!(super::parabola_minimum(&pairs), vertex, "d {d}");
        }
        // no fit through one point five times (determinant 0)
        assert_eq!(super::parabola_minimum(&[(0.5, 1.0); 5]), None);
    }

    /// §4.7's exact rule, items 1 and 2: a step with `c <= 0` is never improving (relay 34: an
    /// undone searched step after an undone momentum step, its `c` above the previous one's).
    #[test]
    fn undone_step_never_improving() {
        use super::is_improving;
        assert!(!is_improving(-0.0763, -0.1356));
        assert!(!is_improving(-0.0763, -0.0763));
        assert!(!is_improving(0.0, -0.1));
        assert!(!is_improving(1e-9, 0.0));
        assert!(!is_improving(0.1, 0.2));
        assert!(is_improving(0.2, 0.1));
        assert!(is_improving(0.1, 0.1));
        assert!(is_improving(0.05, -0.1));
    }

    use std::io::Write;
    use std::sync::{Arc, Mutex};

    use larmorx_core::defects::UpstreamDefects;
    use larmorx_fs_core::Environment;
    use sha2::{Digest, Sha256};

    use super::*;
    use crate::model::NO_CLASS;
    use crate::reg::Gaussians;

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

    /// A reset (§4.5 step 2) makes the current positions the original ones and keeps the
    /// barrier's original volumes those of the morph as first made (§4.4, relay 32): a lattice
    /// compressed to half its size before the reset still counts against its first volumes.
    #[test]
    fn reset_keeps_original_volumes() {
        let image = Image::new([16, 16, 16], [1.0; 3], vec![0.0; 4096]);
        let pos: Vec<P3> = (0..216)
            .map(|i| {
                [
                    2.0 * (i / 36) as f64,
                    2.0 * ((i / 6) % 6) as f64,
                    2.0 * (i % 6) as f64,
                ]
            })
            .collect();
        let gauss = Gaussians {
            mean: Vec::new(),
            var: Vec::new(),
            logdet: Vec::new(),
        };
        let mut reg = Reg::new(
            [6, 6, 6],
            pos.clone(),
            vec![0; 216],
            vec![NO_CLASS; 216],
            gauss,
            &image,
        );
        let (o1, o2) = (reg.a1o.clone(), reg.a2o.clone());
        assert!(o1.iter().chain(&o2).all(|&v| v.is_nan() || v == 8.0));
        let w = Weights {
            extra: Default::default(),
            l_ll: 0.0,
            l_jacobian: 1.0,
            l_smoothness: 0.0,
            l_label: 0.0,
            exp_k: 20.0,
            max_grad: f64::from(0.3f32),
        };
        let at = |reg: &mut Reg, p: &[P3]| reg.energy(p, &w).jacobian;
        let e_affine = at(&mut reg, &pos);
        // x compressed to 0.15 of its spacing: every cell at 0.15 of its first volume
        for v in reg.pos.iter_mut() {
            v[0] *= 0.15;
        }
        let squeezed = reg.pos.clone();
        let e_before = at(&mut reg, &squeezed);
        reg.reset_metric();
        assert_eq!(reg.orig, reg.pos);
        let same = |a: &[f32], b: &[f32]| a.iter().zip(b).all(|(u, v)| u.to_bits() == v.to_bits());
        assert!(same(&reg.a1o, &o1) && same(&reg.a2o, &o2));
        let e_after = at(&mut reg, &squeezed);
        assert_eq!(e_after.to_bits(), e_before.to_bits());
        assert!(e_after > 100.0 * e_affine);
    }

    /// The look at the sizes a search has not tried tells what a look at each of them tells, on drawn grids, and on one
    /// whose cells have no room left: the smallest size turns them over, the largest does not.
    #[test]
    fn smaller_sizes_that_fold() {
        let image = Image::new([16, 16, 16], [1.0; 3], vec![0.0; 4096]);
        let n = 9usize;
        let sizes: Vec<f64> = (0..6).map(|k| 0.00048828125 * 4f64.powi(k)).collect();
        let reg_of = |pos: Vec<P3>| {
            let gauss = Gaussians {
                mean: Vec::new(),
                var: Vec::new(),
                logdet: Vec::new(),
            };
            let nodes = n * n * n;
            let lattice = (0..nodes).map(|i| [i / (n * n), (i / n) % n, i % n].map(|v| v as f64));
            let (label, class) = (vec![0; nodes], vec![NO_CLASS; nodes]);
            let mut reg = Reg::new([n; 3], lattice.collect(), label, class, gauss, &image);
            reg.pos = pos;
            reg
        };
        let mut state = 11u64;
        let mut draw = || {
            state = state
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (state >> 40) as f64 / (1u64 << 24) as f64 - 0.5
        };
        let mut told = [0; 2];
        for run in 0..120 {
            // (cells squeezed along x, less room in every run, and moves of up to a voxel at the largest size)
            let squeezed = 0.7f64.powi(run % 24);
            let size = [1.0, 2.0, 4.0, 40.0, 400.0][run as usize % 5];
            let pos: Vec<P3> = (0..n * n * n)
                .map(|i| {
                    let at = [i / (n * n), (i / n) % n, i % n].map(|v| v as f64);
                    [at[0] * squeezed, at[1] + 0.2 * draw(), at[2] + 0.2 * draw()]
                })
                .collect();
            let g: Vec<D3> = (0..n * n * n)
                .map(|_| std::array::from_fn(|_| (size * squeezed * draw()) as f32))
                .collect();
            let reg = reg_of(pos);
            let each = |sizes: &[f64]| sizes.iter().any(|&t| reg.folds(&reg.pos, Some((&g, t))));
            for of in [&sizes[..], &sizes[..3], &sizes[..1], &[]] {
                assert_eq!(reg.one_folds(&reg.pos, &g, of), each(of), "run {run}");
            }
            told[usize::from(each(&sizes))] += 1;
        }
        assert!(told.iter().all(|&v| v > 20), "{told:?}");
        // every cell's volume is 1e-6 - t + 10 t^2 at the size t
        let along = |i: usize| [i / (n * n), (i / n) % n, i % n].map(|v| v as f64);
        let pos = (0..n * n * n).map(along).map(|[x, y, z]| [1e-6 * x, y, z]);
        let g: Vec<D3> = (0..n * n * n)
            .map(along)
            .map(|[x, y, _]| [(-x - 5.0 * y) as f32, (2.0 * x) as f32, 0.0])
            .collect();
        let reg = reg_of(pos.collect());
        let folds = |t: f64| reg.folds(&reg.pos, Some((&g, t)));
        assert!(folds(sizes[0]) && !folds(sizes[5]) && !folds(0.0));
        assert!(reg.one_folds(&reg.pos, &g, &sizes));
        assert!(!reg.one_folds(&reg.pos, &g, &sizes[5..]));
    }

    /// The unfolding (§4.7, relay 30's rounds) on a 6^3 node grid of spacing 2 with one node
    /// pushed through its neighbours: inside the grid, and next to its edge (where the mask
    /// dilated once more reaches nodes without parallelepipeds); no negative node is left, the
    /// lines' forms, and the SHA-256 of the positions and the lines (golden).
    #[test]
    fn unfolding_rounds() {
        let image = Image::new([16, 16, 16], [1.0; 3], vec![0.0; 4096]);
        let dims = [6usize, 6, 6];
        let mut hasher = Sha256::new();
        // the folds: one node far through its neighbours inside, one next to the edge, and the
        // planes x = 2 and x = 3 swapped over most of the grid (many rounds, the mask dilated)
        for case in 0..3 {
            let pos: Vec<P3> = (0..216)
                .map(|i| {
                    [
                        2.0 * (i / 36) as f64,
                        2.0 * ((i / 6) % 6) as f64,
                        2.0 * (i % 6) as f64,
                    ]
                })
                .collect();
            let gauss = Gaussians {
                mean: Vec::new(),
                var: Vec::new(),
                logdet: Vec::new(),
            };
            let mut reg = Reg::new(dims, pos, vec![0; 216], vec![NO_CLASS; 216], gauss, &image);
            let at = |x: usize, y: usize, z: usize| (x * 6 + y) * 6 + z;
            match case {
                0 => reg.pos[at(2, 2, 2)] = [9.0, 9.5, 8.75],
                1 => reg.pos[at(1, 4, 1)] = [6.5, 2.25, 7.0],
                _ => {
                    for y in 0..5 {
                        for z in 1..6 {
                            reg.pos.swap(at(2, y, z), at(3, y, z));
                        }
                    }
                }
            }
            assert!(reg.negative_count(&reg.pos) > 0);
            let out = Buf::default();
            let mut p = Process::new(
                Environment::new(),
                UpstreamDefects::Fix,
                Box::new(out.clone()),
                Box::new(Buf::default()),
            );
            assert!(reg.unfold(&mut p, 2));
            p.flush();
            assert_eq!(reg.negative_count(&reg.pos), 0);
            let text = String::from_utf8(out.0.lock().unwrap().clone()).unwrap();
            let lines: Vec<&str> = text.lines().collect();
            assert_eq!(lines.len(), 2, "{text}");
            assert!(lines[0].starts_with("iter 0, gcam->neg = "), "{text}");
            assert!(lines[1].starts_with("after ") && lines[1].contains(", nbhd size="));
            for v in &reg.pos {
                for c in v {
                    hasher.update(c.to_bits().to_le_bytes());
                }
            }
            hasher.update(text.as_bytes());
        }
        let got: String = hasher
            .finalize()
            .iter()
            .map(|v| format!("{v:02x}"))
            .collect();
        // recorded on Linux x64 (relay 50): 4 nodes in 1 round; 4 nodes in 8 rounds, the mask
        // dilated once; 40 nodes in 2 rounds
        let want = "1938cffbe0b06e01dc8a07a604a2c5c84cd7fa7a60c997393a2fb7dc79ca2c76";
        if want != "RECORD" {
            assert_eq!(got, want);
        } else {
            eprintln!("GOLDEN {got}");
        }
    }
}

#[cfg(test)]
mod fold_tests {
    use std::io::Write;
    use std::sync::{Arc, Mutex};

    use larmorx_core::defects::UpstreamDefects;
    use larmorx_fs_core::Environment;
    use sha2::{Digest, Sha256};

    use super::*;
    use crate::model::NO_CLASS;
    use crate::reg::Gaussians;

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

    /// The fold descent (§4.7) on its own, on a 6^3 node grid with one node pushed through
    /// its neighbours: its lines' forms, fewer negative nodes at its end, and the SHA-256 of the
    /// positions and the lines (golden).
    #[test]
    fn fold_descent_rounds() {
        let image = Image::new([16, 16, 16], [1.0; 3], vec![0.0; 4096]);
        let pos: Vec<P3> = (0..216)
            .map(|i| {
                [
                    2.0 * (i / 36) as f64,
                    2.0 * ((i / 6) % 6) as f64,
                    2.0 * (i % 6) as f64,
                ]
            })
            .collect();
        let gauss = Gaussians {
            mean: Vec::new(),
            var: Vec::new(),
            logdet: Vec::new(),
        };
        let mut reg = Reg::new(
            [6, 6, 6],
            pos,
            vec![0; 216],
            vec![NO_CLASS; 216],
            gauss,
            &image,
        );
        // the planes x = 2 and x = 3 swapped over most of the grid
        for y in 0..5 {
            for z in 1..6 {
                reg.pos.swap((2 * 6 + y) * 6 + z, (3 * 6 + y) * 6 + z);
            }
        }
        let before = reg.negative_count(&reg.pos);
        let out = Buf::default();
        let mut p = Process::new(
            Environment::new(),
            UpstreamDefects::Fix,
            Box::new(out.clone()),
            Box::new(Buf::default()),
        );
        let w = Weights {
            extra: Default::default(),
            l_ll: 0.2,
            l_jacobian: 1.0,
            l_smoothness: 2.0,
            l_label: 0.0,
            exp_k: 20.0,
            max_grad: f64::from(0.3f32),
        };
        let mut last = vec![[0.0; 3]; 216];
        let start = reg.pos.clone();
        let done = reg.fold_descent(&mut p, &w, 1e-6, &mut last);
        p.flush();
        let after = reg.negative_count(&reg.pos);
        assert!(after < before && done == (after == 0));
        // one round: its move `dt g` is the last move the descent's momentum continues (§4.7)
        let mut moved = 0;
        for i in 0..216 {
            for a in 0..3 {
                let d = reg.pos[i][a] - start[i][a];
                assert!((d - f64::from(last[i][a])).abs() <= 1e-12 * (1.0 + d.abs()));
                moved += usize::from(last[i][a] != 0.0);
            }
        }
        assert!(moved > 0);
        let text = String::from_utf8(out.0.lock().unwrap().clone()).unwrap();
        let lines: Vec<&str> = text.lines().collect();
        assert!(
            lines[0].starts_with("starting rms=")
                && lines[0].ends_with("removing folds in lattice....")
        );
        assert!(lines[1].starts_with("iter 1, dt=") && lines[1].contains(": new neg "));
        let mut hasher = Sha256::new();
        for v in &reg.pos {
            for c in v {
                hasher.update(c.to_bits().to_le_bytes());
            }
        }
        hasher.update(text.as_bytes());
        let got: String = hasher
            .finalize()
            .iter()
            .map(|v| format!("{v:02x}"))
            .collect();
        // recorded on Linux x64 (relay 50, the barrier in FreeSurfer's arithmetic): 40 negative
        // nodes removed in one round
        let want = "a06de822846186dd4f6cde3d67f9473c822735d0ade9f56bc43a26d76b93d30b";
        if want != "RECORD" {
            assert_eq!(got, want);
        } else {
            eprintln!("GOLDEN {got}\n{text}");
        }
    }
}
