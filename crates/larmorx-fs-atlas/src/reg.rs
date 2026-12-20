// SPDX-License-Identifier: Apache-2.0
//! The registration (spec §4.4 to §4.7): the energies, the gradient, the step search, the
//! descent with its switches, the folds and the schedule of levels.
//!
//! Design (FREE in the spec): positions in `f64`; every pass over the node grid runs on threads
//! over x-slabs, each slab's partial sums kept apart and added in slab order, so the result is the
//! same for any thread count (rule 5).

use std::time::Instant;

use rayon::prelude::*;

use crate::gca::Atlas;
use crate::image::{Image, convolve_axis_into, gaussian_kernel};
use crate::model::NO_CLASS;

/// A node's position.
pub type P3 = [f64; 3];

#[inline]
fn sub(a: P3, b: P3) -> P3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
#[inline]
fn cross(a: P3, b: P3) -> P3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
#[inline]
pub(crate) fn dot(a: P3, b: P3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// The classes' Gaussians as the energies use them (one input): mean, inverse variance and
/// `log det`.
#[derive(Clone, Debug)]
pub struct Gaussians {
    pub mean: Vec<f64>,
    pub ivar: Vec<f64>,
    pub logdet: Vec<f64>,
}

impl Gaussians {
    /// From the atlas's classes (one input).
    pub fn new(atlas: &Atlas) -> Gaussians {
        let n = atlas.class_label.len();
        let mut g = Gaussians {
            mean: Vec::with_capacity(n),
            ivar: Vec::with_capacity(n),
            logdet: Vec::with_capacity(n),
        };
        for c in 0..n {
            let var = atlas.class_cov[c * atlas.ncov()] as f64;
            g.mean.push(atlas.class_mean[c * atlas.ninputs] as f64);
            g.ivar.push(if var != 0.0 { 1.0 / var } else { 0.0 });
            g.logdet.push(larmorx_core::math::log(var));
        }
        g
    }
}

/// The weights and settings of one descent.
#[derive(Clone, Copy, Debug)]
pub struct Weights {
    pub l_ll: f64,
    pub l_jacobian: f64,
    pub l_smoothness: f64,
    pub l_label: f64,
    pub exp_k: f64,
    /// The length limit of every node's direction (§4.7 step 5, `-MAX_GRAD`).
    pub max_grad: f64,
}

/// §4.4's "unknown" labels: 0, 190, 191 and 255 (the likelihood's left-out neighbourhoods and the
/// skull-strip limit of §4.7 step 2).
#[inline]
pub(crate) fn is_unknown(label: u16) -> bool {
    matches!(label, 0 | 190 | 191 | 255)
}

/// Counters for the timing lines at the end of the run.
#[derive(Clone, Debug, Default)]
pub struct Counters {
    pub energy_calls: u64,
    pub energy_secs: [f64; 4],
    pub label_energy_calls: u64,
    pub gradient_calls: u64,
    pub term_secs: [f64; 4],
    pub gradient_secs: f64,
    pub label_term_calls: u64,
    pub metric_calls: u64,
    pub metric_secs: f64,
}

/// The morph being registered and everything its energies read.
pub struct Reg<'a> {
    pub dims: [usize; 3],
    pub pos: Vec<P3>,
    pub orig: Vec<P3>,
    /// The original parallelepipeds' volumes (`NaN`: the node has none).
    pub a1o: Vec<f64>,
    pub a2o: Vec<f64>,
    pub label: Vec<u16>,
    pub class: Vec<u32>,
    /// Unknown nodes (0, 190, 191, 255) whose 26 neighbours have their own label: left out of the
    /// likelihood.
    pub skip: Vec<bool>,
    /// The label term's nodes (the likelihood skips them) and their distances.
    pub label_node: Vec<bool>,
    pub label_energy: f64,
    pub gauss: Gaussians,
    pub image: &'a Image,
    pub blurred: Image,
    pub counters: Counters,
    /// The atlas the label term reads (its classes as renormalised), and the term's state.
    pub atlas: Option<Atlas>,
    pub label_term: crate::label::LabelTerm,
    pub label_dist: f64,
    pub dist: Vec<f64>,
    /// Scratch: the displacements from the original positions.
    disp: Vec<P3>,
    /// Buffers kept between calls (FREE: no fresh allocation, and so no page faults, per step):
    /// the gradient's, the Jacobian weights', the descent's saved positions, moves and trial
    /// positions.
    gpool: Vec<P3>,
    jpool: Vec<P3>,
    spool: [Vec<f32>; 2],
    pub(crate) buf_saved: Vec<P3>,
    pub(crate) buf_last: Vec<P3>,
    pub(crate) buf_delta: Vec<P3>,
    pub(crate) buf_scratch: Vec<P3>,
}

/// §4.4.1's negative node, from its volumes `a1`, `a2` and their originals (`NaN`: the node has
/// no such volume): it has a volume, one of its volumes is 0 or below, and its original area (the
/// mean of its original volumes) is above 0.
#[inline]
pub(crate) fn is_negative(a1: f64, a2: f64, o1: f64, o2: f64) -> bool {
    let area0 = match (a1.is_nan(), a2.is_nan()) {
        (false, false) => 0.5 * (o1 + o2),
        (false, true) => o1,
        (true, false) => o2,
        (true, true) => return false,
    };
    area0 > 0.0 && (a1 <= 0.0 || a2 <= 0.0)
}

/// The outcome of one energy evaluation.
#[derive(Clone, Copy, Debug, Default)]
pub struct Energy {
    pub ll: f64,
    pub jacobian: f64,
    pub smoothness: f64,
    pub label: f64,
    pub total: f64,
    pub negative: usize,
}

impl<'a> Reg<'a> {
    /// A registration state from the initial morph.
    pub fn new(
        dims: [usize; 3],
        pos: Vec<P3>,
        label: Vec<u16>,
        class: Vec<u32>,
        gauss: Gaussians,
        image: &'a Image,
    ) -> Reg<'a> {
        let n = dims[0] * dims[1] * dims[2];
        let mut r = Reg {
            dims,
            orig: pos.clone(),
            pos,
            a1o: vec![f64::NAN; n],
            a2o: vec![f64::NAN; n],
            label,
            class,
            skip: vec![false; n],
            label_node: vec![false; n],
            label_energy: 0.0,
            gauss,
            image,
            blurred: image.clone(),
            counters: Counters::default(),
            atlas: None,
            label_term: Default::default(),
            label_dist: 10.0,
            dist: vec![0.0; n],
            disp: Vec::new(),
            gpool: Vec::new(),
            jpool: Vec::new(),
            spool: [Vec::new(), Vec::new()],
            buf_saved: Vec::new(),
            buf_last: Vec::new(),
            buf_delta: Vec::new(),
            buf_scratch: Vec::new(),
        };
        r.skip = r.zero_neighbourhoods();
        r.original_volumes();
        r
    }

    #[inline]
    fn idx(&self, x: usize, y: usize, z: usize) -> usize {
        (x * self.dims[1] + y) * self.dims[2] + z
    }

    /// The unknown nodes (§4.4: 0, 190, 191, 255) whose 26 neighbours (clamped) all have the
    /// node's own label.
    fn zero_neighbourhoods(&self) -> Vec<bool> {
        let [nx, ny, nz] = self.dims;
        let mut out = vec![false; self.label.len()];
        out.par_chunks_mut(ny * nz)
            .enumerate()
            .for_each(|(x, slab)| {
                for y in 0..ny {
                    for z in 0..nz {
                        let own = self.label[self.idx(x, y, z)];
                        if !is_unknown(own) {
                            continue;
                        }
                        let mut all = true;
                        'n: for dx in -1i64..=1 {
                            for dy in -1i64..=1 {
                                for dz in -1i64..=1 {
                                    let q = self.idx(
                                        (x as i64 + dx).clamp(0, nx as i64 - 1) as usize,
                                        (y as i64 + dy).clamp(0, ny as i64 - 1) as usize,
                                        (z as i64 + dz).clamp(0, nz as i64 - 1) as usize,
                                    );
                                    if self.label[q] != own {
                                        all = false;
                                        break 'n;
                                    }
                                }
                            }
                        }
                        slab[y * nz + z] = all;
                    }
                }
            });
        out
    }

    /// The two parallelepipeds of node `(x, y, z)` at positions `p` (`NaN` where it has none).
    #[inline]
    pub(crate) fn node_volumes(&self, p: &[P3], x: usize, y: usize, z: usize) -> (f64, f64) {
        self.node_volumes_by(&|i| p[i], x, y, z)
    }

    /// [`Reg::node_volumes`] with node `i`'s position given by `at(i)`.
    #[inline(always)]
    fn node_volumes_by(
        &self,
        at: &impl Fn(usize) -> P3,
        x: usize,
        y: usize,
        z: usize,
    ) -> (f64, f64) {
        let [nx, ny, nz] = self.dims;
        let i = self.idx(x, y, z);
        let c = at(i);
        let a1 = if x + 1 < nx && y + 1 < ny && z + 1 < nz {
            let vx = sub(at(self.idx(x + 1, y, z)), c);
            let vy = sub(at(self.idx(x, y + 1, z)), c);
            let vz = sub(at(self.idx(x, y, z + 1)), c);
            dot(cross(vy, vz), vx)
        } else {
            f64::NAN
        };
        let a2 = if x > 0 && y > 0 && z > 0 {
            let vx = sub(c, at(self.idx(x - 1, y, z)));
            let vy = sub(at(self.idx(x, y - 1, z)), c);
            let vz = sub(at(self.idx(x, y, z - 1)), c);
            dot(cross(vy, vz), vx)
        } else {
            f64::NAN
        };
        (a1, a2)
    }

    /// `resetting metric properties` (§4.5 step 2): the original positions (the smoothness term's
    /// reference and the file's original positions) become the current ones. The barrier's
    /// original volumes stay those of the morph as first made (§4.4, MUST: relay 32's answer to
    /// item 210).
    pub fn reset_metric(&mut self) {
        self.orig.clone_from(&self.pos);
    }

    /// The barrier's original volumes (§4.4): the parallelepipeds at the positions the morph was
    /// made with (the affine's placement), computed once for the whole program.
    fn original_volumes(&mut self) {
        let [_, ny, nz] = self.dims;
        let vols: Vec<(f64, f64)> = (0..self.pos.len())
            .into_par_iter()
            .with_min_len(4096)
            .map(|i| self.node_volumes(&self.orig, i / (ny * nz), (i / nz) % ny, i % nz))
            .collect();
        for (i, (a, b)) in vols.into_iter().enumerate() {
            self.a1o[i] = a;
            self.a2o[i] = b;
        }
    }

    /// The energy (§4.4) at positions `p`, its terms weighted, and the negative nodes.
    pub fn energy(&mut self, p: &[P3], w: &Weights) -> Energy {
        self.energy_with(p, w, None)
    }

    /// The smoothness energy along the line `pos + dt g` as `A + 2 B dt + C dt^2` (§4.4's sum,
    /// expanded): `[A, B, C]`, the sums per x-slab added in slab order (one answer for any
    /// thread count).
    pub fn smoothness_line(&mut self, g: &[P3]) -> [f64; 3] {
        let [nx, ny, nz] = self.dims;
        let mut disp = std::mem::take(&mut self.disp);
        displacements(&self.pos, &self.orig, &mut disp);
        let this = &*self;
        let dsp = &disp;
        let offs = neighbour_offsets(ny, nz);
        let parts: Vec<[f64; 3]> = (0..nx)
            .into_par_iter()
            .map(|x| {
                let mut out = [0.0f64; 3];
                for y in 0..ny {
                    for z in 0..nz {
                        let i = this.idx(x, y, z);
                        let (d0, g0) = (dsp[i], g[i]);
                        let mut abc = [0.0f64; 3];
                        let mut add = |q: usize| {
                            let e = sub(dsp[q], d0);
                            let h = sub(g[q], g0);
                            abc[0] += dot(e, e);
                            abc[1] += dot(e, h);
                            abc[2] += dot(h, h);
                        };
                        let inner =
                            x > 0 && y > 0 && z > 0 && x + 1 < nx && y + 1 < ny && z + 1 < nz;
                        if inner {
                            for &o in &offs {
                                add((i as isize + o) as usize);
                            }
                        } else {
                            for dx in -1i64..=1 {
                                let qx = (x as i64 + dx).clamp(0, nx as i64 - 1) as usize;
                                for dy in -1i64..=1 {
                                    let qy = (y as i64 + dy).clamp(0, ny as i64 - 1) as usize;
                                    for dz in -1i64..=1 {
                                        if dx == 0 && dy == 0 && dz == 0 {
                                            continue;
                                        }
                                        let qz = (z as i64 + dz).clamp(0, nz as i64 - 1) as usize;
                                        add(this.idx(qx, qy, qz));
                                    }
                                }
                            }
                        }
                        for a in 0..3 {
                            out[a] += abc[a] / 26.0;
                        }
                    }
                }
                out
            })
            .collect();
        self.disp = disp;
        let mut t = [0.0f64; 3];
        for q in parts {
            for a in 0..3 {
                t[a] += q[a];
            }
        }
        t
    }

    /// The energy at positions `p`; with `smooth` the smoothness sum is taken as given (the
    /// line search's expansion, [`Reg::smoothness_line`]) instead of computed.
    pub fn energy_with(&mut self, p: &[P3], w: &Weights, smooth: Option<f64>) -> Energy {
        self.energy_by(|i| p[i], Some(p), w, smooth)
    }

    /// The energy at the positions `pos + dt g` (the step search's trial positions), each
    /// computed where it is read, with the smoothness sum `smooth` given (FREE: no copy of the
    /// positions; the same numbers as [`Reg::moved`] then [`Reg::energy_with`]).
    pub fn energy_line(&mut self, g: &[P3], dt: f64, w: &Weights, smooth: Option<f64>) -> Energy {
        if smooth.is_none() && w.l_smoothness != 0.0 {
            let mut scratch = std::mem::take(&mut self.buf_scratch);
            self.moved(g, dt, None, &mut scratch);
            let e = self.energy_with(&scratch, w, smooth);
            self.buf_scratch = scratch;
            return e;
        }
        let pos = std::mem::take(&mut self.pos);
        let e = {
            let pr = &pos;
            self.energy_by(
                |i| {
                    let mut v = pr[i];
                    for a in 0..3 {
                        v[a] += dt * g[i][a];
                    }
                    v
                },
                None,
                w,
                smooth,
            )
        };
        self.pos = pos;
        e
    }

    /// The energy with node `i`'s position `at(i)` (`p`: the same positions as a slice, needed
    /// for the smoothness sum when it is not given).
    fn energy_by(
        &mut self,
        at: impl Fn(usize) -> P3 + Sync,
        p: Option<&[P3]>,
        w: &Weights,
        smooth: Option<f64>,
    ) -> Energy {
        let t0 = Instant::now();
        let [nx, ny, nz] = self.dims;
        let k = w.exp_k;
        let do_smooth = w.l_smoothness != 0.0 && smooth.is_none();
        // the displacements from the original positions, once per node (the same numbers the
        // neighbour sums would compute 26 times)
        let mut disp = std::mem::take(&mut self.disp);
        if do_smooth {
            displacements(
                p.expect("positions for the smoothness sum"),
                &self.orig,
                &mut disp,
            );
        }
        let at = &at;
        let this = &*self;
        let dsp = &disp;
        let offs = neighbour_offsets(ny, nz);
        let plane = ny * nz;
        let parts: Vec<[f64; 4]> = (0..nx)
            .into_par_iter()
            .map_init(
                || (vec![0.0f64; 2 * plane], vec![0u8; 2 * plane]),
                |(eb, kind), x| {
                    let mut ll = 0.0f64;
                    let mut jac = 0.0f64;
                    let mut sm = 0.0f64;
                    let mut neg = 0.0f64;
                    for y in 0..ny {
                        for z in 0..nz {
                            let i = this.idx(x, y, z);
                            // likelihood
                            if w.l_ll != 0.0 && !this.skip[i] && !this.label_node[i] {
                                let v = this.image.sample(at(i));
                                let c = this.class[i];
                                ll += if c != NO_CLASS {
                                    let c = c as usize;
                                    let d = v - this.gauss.mean[c];
                                    d * d * this.gauss.ivar[c] + this.gauss.logdet[c]
                                } else {
                                    v * v / 4.0
                                };
                            }
                            // Jacobian barrier: each term's argument kept, its exponential taken for
                            // the whole slab at once below and the terms added in node order then
                            // (FREE: the same values in the same order as one at a time)
                            let (a1, a2) = this.node_volumes_by(at, x, y, z);
                            let (o1, o2) = (this.a1o[i], this.a2o[i]);
                            let j = 2 * (y * nz + z);
                            (eb[j], kind[j]) = barrier_arg(a1, o1, k, 0.0);
                            (eb[j + 1], kind[j + 1]) = barrier_arg(a2, o2, k, 200.0);
                            if is_negative(a1, a2, o1, o2) {
                                neg += 1.0;
                            }
                            // smoothness
                            if do_smooth {
                                let d0 = dsp[i];
                                let mut s = 0.0f64;
                                let mut cnt = 0u32;
                                let inner = x > 0
                                    && y > 0
                                    && z > 0
                                    && x + 1 < nx
                                    && y + 1 < ny
                                    && z + 1 < nz;
                                if inner {
                                    // the same 26 neighbours in the same order, without the clamps
                                    for &o in &offs {
                                        let e = sub(dsp[(i as isize + o) as usize], d0);
                                        s += dot(e, e);
                                    }
                                    cnt = 26;
                                } else {
                                    for dx in -1i64..=1 {
                                        let qx = (x as i64 + dx).clamp(0, nx as i64 - 1) as usize;
                                        for dy in -1i64..=1 {
                                            let qy =
                                                (y as i64 + dy).clamp(0, ny as i64 - 1) as usize;
                                            for dz in -1i64..=1 {
                                                if dx == 0 && dy == 0 && dz == 0 {
                                                    continue;
                                                }
                                                let qz = (z as i64 + dz).clamp(0, nz as i64 - 1)
                                                    as usize;
                                                let q = this.idx(qx, qy, qz);
                                                let e = sub(dsp[q], d0);
                                                s += dot(e, e);
                                                cnt += 1;
                                            }
                                        }
                                    }
                                }
                                if cnt > 0 {
                                    sm += s / cnt as f64;
                                }
                            }
                        }
                    }
                    larmorx_core::math::exp_in_place(eb);
                    for (&v, &c) in eb.iter().zip(kind.iter()) {
                        match c {
                            BARRIER_NONE => {}
                            BARRIER_LOW => jac += 0.0,
                            BARRIER_HIGH0 => jac += 0.0,
                            BARRIER_HIGH200 => jac += 200.0,
                            _ => jac += larmorx_core::math::log1p(v),
                        }
                    }
                    [ll, jac, sm, neg]
                },
            )
            .collect();
        self.disp = disp;
        let mut e = Energy::default();
        for q in parts {
            e.ll += q[0];
            e.jacobian += q[1];
            e.smoothness += q[2];
            e.negative += q[3] as usize;
        }
        if let Some(v) = smooth {
            e.smoothness = v;
        }
        // the label energy of the last gradient's marks, when the label term is weighted (the fold
        // descent's RMS holds none, §4.7)
        e.label = if w.l_label != 0.0 {
            self.label_energy
        } else {
            0.0
        };
        e.total =
            w.l_ll * e.ll + w.l_jacobian * e.jacobian + w.l_smoothness * e.smoothness + e.label;
        self.counters.energy_calls += 1;
        self.counters.energy_secs[0] += t0.elapsed().as_secs_f64();
        e
    }

    /// The RMS of an energy: `sqrt(E / nodes)`.
    pub fn rms(&self, e: &Energy) -> f64 {
        (e.total / self.pos.len() as f64).sqrt()
    }

    /// The descent's direction (§4.7 steps 1 to 7) at the current positions: the terms, each
    /// node's length limited, the whole smoothed with `averages`.
    pub fn gradient(&mut self, w: &Weights, averages: i32) -> Vec<P3> {
        let t0 = Instant::now();
        let [nx, ny, nz] = self.dims;
        let k = w.exp_k;
        let mut g = std::mem::take(&mut self.gpool);
        g.resize(self.pos.len(), [0.0; 3]);
        g.par_iter_mut()
            .with_min_len(4096)
            .for_each(|v| *v = [0.0; 3]);
        // the label term first (§4.7 step 1, §4.8); with its weight 0 the marks, distances and
        // energy stay as the last weighted gradient left them (§4.7's fold descent)
        let labelled = w.l_label != 0.0;
        let mut marked = if labelled {
            vec![false; self.pos.len()]
        } else {
            std::mem::take(&mut self.label_node)
        };
        let mut dist = std::mem::take(&mut self.dist);
        if labelled {
            self.label_energy = 0.0;
        }
        let tl = Instant::now();
        if labelled && let Some(atlas) = self.atlas.take() {
            let mut lt = std::mem::take(&mut self.label_term);
            self.label_energy = lt.compute(
                self,
                &atlas,
                &mut g,
                &mut dist,
                &mut marked,
                w.l_label,
                self.label_dist,
            );
            self.label_term = lt;
            self.atlas = Some(atlas);
            self.counters.label_term_calls += 1;
        }
        self.counters.term_secs[1] += tl.elapsed().as_secs_f64();
        if std::env::var_os("LARMORX_CAREG_TRACE").is_some_and(|v| !v.is_empty()) {
            // a diagnostic: the label nodes, their energy and the label part of the gradient
            let nodes = marked.iter().filter(|&&v| v).count();
            let gl: f64 = g.iter().map(|v| dot(*v, *v).sqrt()).sum();
            // the marked hippocampus nodes per side: count, mean distance, mean |distance|
            let side = |lab: u16| {
                let (mut n, mut s, mut a) = (0usize, 0.0f64, 0.0f64);
                for i in 0..marked.len() {
                    if marked[i] && self.label[i] == lab {
                        n += 1;
                        s += dist[i];
                        a += dist[i].abs();
                    }
                }
                let d = n.max(1) as f64;
                format!("{n} {:.3} {:.3}", s / d, a / d)
            };
            eprintln!(
                "trace label nodes {nodes} energy {:.3} grad {:.3} left17 {} right53 {}",
                self.label_energy,
                gl,
                side(17),
                side(53)
            );
        }
        self.dist = dist;
        self.label_node = marked;
        let mut disp = std::mem::take(&mut self.disp);
        if w.l_smoothness != 0.0 {
            displacements(&self.pos, &self.orig, &mut disp);
        }
        let dsp = &disp;
        let offs = neighbour_offsets(ny, nz);
        // the Jacobian term's weight of each node's two parallelepipeds, once (the gather below
        // reads each four times)
        // the Jacobian term's direction of every node (§4.7 step 4), slab by slab with each
        // parallelepiped computed once (FREE: the same sums in the same order as a gather that
        // recomputes them)
        let mut gjac = std::mem::take(&mut self.jpool);
        if w.l_jacobian != 0.0 {
            gjac.resize(self.pos.len(), [0.0; 3]);
            self.jacobian_term(&self.pos, k, &mut gjac);
        }
        let gjr = &gjac;
        // an experiment outside FreeSurfer's behaviour: LARMORX_CAREG_JACSCALE=<f> scales the
        // Jacobian term's direction (a sensitivity check of the folds)
        let jac_scale = std::env::var("LARMORX_CAREG_JACSCALE")
            .ok()
            .and_then(|v| v.parse::<f64>().ok())
            .unwrap_or(1.0);
        let this = &*self;
        let p = &this.pos;
        let flt_eps = f32::EPSILON as f64;
        g.par_chunks_mut(ny * nz).enumerate().for_each(|(x, slab)| {
            for y in 0..ny {
                for z in 0..nz {
                    let i = this.idx(x, y, z);
                    let mut acc = slab[y * nz + z];
                    // likelihood (§4.7 step 2)
                    if w.l_ll != 0.0 && !this.skip[i] && !this.label_node[i] {
                        let v = this.image.sample(p[i]);
                        let c = this.class[i];
                        let (mu, ivar) = if c != NO_CLASS {
                            (this.gauss.mean[c as usize], this.gauss.ivar[c as usize])
                        } else {
                            (0.0, 0.25)
                        };
                        let mut e = (mu - v).clamp(-1000.0, 1000.0) * ivar;
                        if is_unknown(this.label[i]) && v == 0.0 {
                            e = e.min(0.5);
                        }
                        // the direction (§4.7 step 2, relay 34): the gradient of the blurred
                        // input as §4.5 step 3 stores it (bytes for recon-all's input), divided
                        // by its length when that is at least FLT_EPSILON, else left as it is
                        let gr = this.blurred.gradient(p[i]);
                        let len = dot(gr, gr).sqrt();
                        let k = if len >= flt_eps { e / len } else { e };
                        for a in 0..3 {
                            acc[a] += w.l_ll * gr[a] * k;
                        }
                    }
                    // smoothness (step 3)
                    if w.l_smoothness != 0.0 {
                        let d0 = dsp[i];
                        let mut s = [0.0f64; 3];
                        let mut cnt = 0u32;
                        let inner =
                            x > 0 && y > 0 && z > 0 && x + 1 < nx && y + 1 < ny && z + 1 < nz;
                        if inner {
                            for &o in &offs {
                                let e = sub(dsp[(i as isize + o) as usize], d0);
                                for a in 0..3 {
                                    s[a] += e[a];
                                }
                            }
                            cnt = 26;
                        } else {
                            for dx in -1i64..=1 {
                                let qx = (x as i64 + dx).clamp(0, nx as i64 - 1) as usize;
                                for dy in -1i64..=1 {
                                    let qy = (y as i64 + dy).clamp(0, ny as i64 - 1) as usize;
                                    for dz in -1i64..=1 {
                                        if dx == 0 && dy == 0 && dz == 0 {
                                            continue;
                                        }
                                        let qz = (z as i64 + dz).clamp(0, nz as i64 - 1) as usize;
                                        let q = this.idx(qx, qy, qz);
                                        let e = sub(dsp[q], d0);
                                        for a in 0..3 {
                                            s[a] += e[a];
                                        }
                                        cnt += 1;
                                    }
                                }
                            }
                        }
                        if cnt > 0 {
                            for a in 0..3 {
                                acc[a] += w.l_smoothness * s[a] / cnt as f64;
                            }
                        }
                    }
                    // Jacobian (step 4)
                    if w.l_jacobian != 0.0 {
                        let gj = gjr[i];
                        for a in 0..3 {
                            acc[a] += w.l_jacobian * jac_scale * gj[a];
                        }
                    }
                    // the length limit (step 5): a longer direction scaled to `max_grad`
                    let len = dot(acc, acc).sqrt();
                    if len > w.max_grad {
                        let k = w.max_grad / len;
                        for v in &mut acc {
                            *v *= k;
                        }
                    }
                    slab[y * nz + z] = acc;
                }
            }
        });
        self.disp = disp;
        self.jpool = gjac;
        self.counters.term_secs[0] += t0.elapsed().as_secs_f64();
        // step 6: the smoothing, sigma = sqrt(2 a / pi) nodes
        if averages > 0 {
            let sigma = (2.0 * averages as f64 / std::f64::consts::PI).sqrt();
            let kern = gaussian_kernel(sigma);
            let gd = [nz, ny, nx];
            let [mut s1, mut s2] = std::mem::take(&mut self.spool);
            for a in 0..3 {
                s1.resize(g.len(), 0.0);
                s1.par_iter_mut()
                    .zip(g.par_iter())
                    .with_min_len(4096)
                    .for_each(|(c, v)| *c = v[a] as f32);
                convolve_axis_into(&s1, gd, &kern, 2, &mut s2);
                convolve_axis_into(&s2, gd, &kern, 1, &mut s1);
                convolve_axis_into(&s1, gd, &kern, 0, &mut s2);
                g.par_iter_mut()
                    .zip(s2.par_iter())
                    .with_min_len(4096)
                    .for_each(|(v, &s)| v[a] = s as f64);
            }
            self.spool = [s1, s2];
        }
        // step 7: the borders take their inner neighbour's gradient (faces z, then y, then x)
        for x in 0..nx {
            for y in 0..ny {
                let (a, b) = (self.idx(x, y, 0), self.idx(x, y, 1));
                g[a] = g[b];
                let (a, b) = (self.idx(x, y, nz - 1), self.idx(x, y, nz - 2));
                g[a] = g[b];
            }
        }
        for x in 0..nx {
            for z in 0..nz {
                let (a, b) = (self.idx(x, 0, z), self.idx(x, 1, z));
                g[a] = g[b];
                let (a, b) = (self.idx(x, ny - 1, z), self.idx(x, ny - 2, z));
                g[a] = g[b];
            }
        }
        for y in 0..ny {
            for z in 0..nz {
                let (a, b) = (self.idx(0, y, z), self.idx(1, y, z));
                g[a] = g[b];
                let (a, b) = (self.idx(nx - 1, y, z), self.idx(nx - 2, y, z));
                g[a] = g[b];
            }
        }
        self.counters.gradient_calls += 1;
        self.counters.gradient_secs += t0.elapsed().as_secs_f64();
        g
    }

    /// The Jacobian term's direction of every node (`-dE_J/dphi` over the up to eight
    /// parallelepipeds a node belongs to) into `out`: chunks of x-slabs on threads, each slab's
    /// parallelepipeds (their three edge cross products and weights) computed once and kept for
    /// the next slab.
    fn jacobian_term(&self, p: &[P3], k: f64, out: &mut [P3]) {
        let [nx, ny, nz] = self.dims;
        let plane = ny * nz;
        const CHUNK: usize = 8;
        out.par_chunks_mut(plane * CHUNK)
            .enumerate()
            .for_each(|(c, part)| {
                let x0 = c * CHUNK;
                let x1 = (x0 + CHUNK).min(nx);
                let mut a1_prev = vec![Ppd::NONE; plane];
                let mut a1_cur = vec![Ppd::NONE; plane];
                let mut a2_cur = vec![Ppd::NONE; plane];
                let mut a2_next = vec![Ppd::NONE; plane];
                let mut eb = vec![0.0f64; plane];
                if x0 > 0 {
                    self.slab_first(p, k, x0 - 1, &mut a1_prev, &mut eb);
                }
                self.slab_second(p, k, x0, &mut a2_cur, &mut eb);
                for x in x0..x1 {
                    self.slab_first(p, k, x, &mut a1_cur, &mut eb);
                    if x + 1 < nx {
                        self.slab_second(p, k, x + 1, &mut a2_next, &mut eb);
                    }
                    let o = &mut part[(x - x0) * plane..(x - x0 + 1) * plane];
                    for y in 0..ny {
                        for z in 0..nz {
                            let j = y * nz + z;
                            o[j] = jacobian_at(
                                [x, y, z],
                                self.dims,
                                &a1_prev,
                                &a1_cur,
                                &a2_cur,
                                &a2_next,
                            );
                        }
                    }
                    std::mem::swap(&mut a1_prev, &mut a1_cur);
                    std::mem::swap(&mut a2_cur, &mut a2_next);
                }
            });
    }

    /// The first parallelepipeds of slab `x` (corner `c`, nodes `c + e_x`, `c + e_y`, `c + e_z`).
    fn slab_first(&self, p: &[P3], k: f64, x: usize, out: &mut [Ppd], eb: &mut [f64]) {
        let [nx, ny, nz] = self.dims;
        for y in 0..ny {
            for z in 0..nz {
                let j = y * nz + z;
                out[j] = if x + 1 < nx && y + 1 < ny && z + 1 < nz {
                    let i = self.idx(x, y, z);
                    let c = p[i];
                    let vx = sub(p[self.idx(x + 1, y, z)], c);
                    let vy = sub(p[self.idx(x, y + 1, z)], c);
                    let vz = sub(p[self.idx(x, y, z + 1)], c);
                    let cr = [cross(vy, vz), cross(vz, vx), cross(vx, vy)];
                    let a = dot(cr[0], vx);
                    let o = self.a1o[i];
                    eb[j] = weight_arg(a, o, k);
                    Ppd {
                        cr,
                        // the original volume until the weights are made; NaN: weight 0
                        w: if o.is_nan() || o == 0.0 || a.is_nan() {
                            f64::NAN
                        } else {
                            o
                        },
                        exists: true,
                    }
                } else {
                    eb[j] = 0.0;
                    Ppd::NONE
                };
            }
        }
        weights_from_args(out, eb, k);
    }

    /// The second parallelepipeds of slab `x` (corner `c`, nodes `c - e_x`, `c - e_y`,
    /// `c - e_z`).
    fn slab_second(&self, p: &[P3], k: f64, x: usize, out: &mut [Ppd], eb: &mut [f64]) {
        let [_, ny, nz] = self.dims;
        for y in 0..ny {
            for z in 0..nz {
                let j = y * nz + z;
                out[j] = if x > 0 && y > 0 && z > 0 {
                    let i = self.idx(x, y, z);
                    let c = p[i];
                    let vx = sub(c, p[self.idx(x - 1, y, z)]);
                    let vy = sub(p[self.idx(x, y - 1, z)], c);
                    let vz = sub(p[self.idx(x, y, z - 1)], c);
                    let cr = [cross(vy, vz), cross(vz, vx), cross(vx, vy)];
                    let a = dot(cr[0], vx);
                    let o = self.a2o[i];
                    eb[j] = weight_arg(a, o, k);
                    Ppd {
                        cr,
                        // the original volume until the weights are made; NaN: weight 0
                        w: if o.is_nan() || o == 0.0 || a.is_nan() {
                            f64::NAN
                        } else {
                            o
                        },
                        exists: true,
                    }
                } else {
                    eb[j] = 0.0;
                    Ppd::NONE
                };
            }
        }
        weights_from_args(out, eb, k);
    }

    /// A gradient's buffer back for the next one.
    pub fn recycle(&mut self, g: Vec<P3>) {
        self.gpool = g;
    }

    /// Positions moved by `dt g + m` (`m` the momentum part), into `out`.
    pub fn moved(&self, g: &[P3], dt: f64, m: Option<&[P3]>, out: &mut Vec<P3>) {
        out.resize(self.pos.len(), [0.0; 3]);
        out.par_iter_mut()
            .enumerate()
            .with_min_len(4096)
            .for_each(|(i, o)| {
                let mut v = self.pos[i];
                for a in 0..3 {
                    v[a] += dt * g[i][a];
                    if let Some(m) = m {
                        v[a] += m[i][a];
                    }
                }
                *o = v;
            });
    }
}

/// `jacobian_weight`'s exponent for a parallelepiped of volume `a` and original volume `o`
/// (0 where the weight is 0).
#[inline]
fn weight_arg(a: f64, o: f64, k: f64) -> f64 {
    if o.is_nan() || o == 0.0 || a.is_nan() {
        return 0.0;
    }
    (k * a / o).min(200.0)
}

/// A slab's Jacobian weights (§4.7 step 4): `out[j].w` holds the parallelepiped's original
/// volume `o` (NaN where `jacobian_weight` gives 0) and `eb[j]` [`weight_arg`]'s exponent;
/// the exponentials are taken for the slab at once (exactly [`larmorx_core::math::exp`]'s
/// values), then `w = (k / o) / (1 + exp)`: the same numbers as `jacobian_weight` one at a
/// time.
fn weights_from_args(out: &mut [Ppd], eb: &mut [f64], k: f64) {
    larmorx_core::math::exp_in_place(eb);
    for (q, &x) in out.iter_mut().zip(eb.iter()) {
        if !q.exists {
            continue;
        }
        let o = q.w;
        q.w = if o.is_nan() { 0.0 } else { (k / o) / (1.0 + x) };
    }
}

/// The Jacobian term's weight of a parallelepiped of volume `a` and original volume `o`:
/// `(k / o) / (1 + exp(min(k a / o, 200)))`, 0 where it has none.
#[inline]
#[cfg(test)]
fn jacobian_weight(a: f64, o: f64, k: f64) -> f64 {
    if o.is_nan() || o == 0.0 || a.is_nan() {
        return 0.0;
    }
    let e = (k * a / o).min(200.0);
    (k / o) / (1.0 + larmorx_core::math::exp(e))
}

/// One parallelepiped of a node: its three edge cross products (`v_y x v_z`, `v_z x v_x`,
/// `v_x x v_y`) and its weight in the Jacobian term.
#[derive(Clone, Copy)]
struct Ppd {
    cr: [P3; 3],
    w: f64,
    exists: bool,
}

impl Ppd {
    const NONE: Ppd = Ppd {
        cr: [[0.0; 3]; 3],
        w: 0.0,
        exists: false,
    };
}

/// The Jacobian term's direction at node `(x, y, z)` from its slab's and the neighbour slabs'
/// parallelepipeds (`a1_prev`: slab `x - 1`'s first ones; `a2_next`: slab `x + 1`'s second
/// ones), added in a fixed order: its own first parallelepiped, those at `x - 1`, `y - 1`,
/// `z - 1`, its own second one, those at `x + 1`, `y + 1`, `z + 1`.
#[inline]
fn jacobian_at(
    [x, y, z]: [usize; 3],
    [nx, ny, nz]: [usize; 3],
    a1_prev: &[Ppd],
    a1_cur: &[Ppd],
    a2_cur: &[Ppd],
    a2_next: &[Ppd],
) -> P3 {
    let j = y * nz + z;
    let mut out = [0.0f64; 3];
    let add = |out: &mut P3, w: f64, d: P3| {
        for a in 0..3 {
            out[a] += w * d[a];
        }
    };
    let own = &a1_cur[j];
    if own.exists && own.w != 0.0 {
        let d = &own.cr;
        add(
            &mut out,
            -own.w,
            [
                d[0][0] + d[1][0] + d[2][0],
                d[0][1] + d[1][1] + d[2][1],
                d[0][2] + d[1][2] + d[2][2],
            ],
        );
    }
    if x > 0 && a1_prev[j].exists {
        add(&mut out, a1_prev[j].w, a1_prev[j].cr[0]);
    }
    if y > 0 && a1_cur[j - nz].exists {
        add(&mut out, a1_cur[j - nz].w, a1_cur[j - nz].cr[1]);
    }
    if z > 0 && a1_cur[j - 1].exists {
        add(&mut out, a1_cur[j - 1].w, a1_cur[j - 1].cr[2]);
    }
    let own = &a2_cur[j];
    if own.exists && own.w != 0.0 {
        let (d0, d1, d2) = (own.cr[0], own.cr[1], own.cr[2]);
        add(
            &mut out,
            own.w,
            [
                d0[0] - d1[0] - d2[0],
                d0[1] - d1[1] - d2[1],
                d0[2] - d1[2] - d2[2],
            ],
        );
    }
    if x + 1 < nx && a2_next[j].exists {
        add(&mut out, -a2_next[j].w, a2_next[j].cr[0]);
    }
    if y + 1 < ny && a2_cur[j + nz].exists {
        add(&mut out, a2_cur[j + nz].w, a2_cur[j + nz].cr[1]);
    }
    if z + 1 < nz && a2_cur[j + 1].exists {
        add(&mut out, a2_cur[j + 1].w, a2_cur[j + 1].cr[2]);
    }
    out
}

/// The index offsets of the 26 neighbours in the order of the clamped loops (x, then y, then z
/// from -1 to 1, the node itself left out).
fn neighbour_offsets(ny: usize, nz: usize) -> [isize; 26] {
    let mut o = [0isize; 26];
    let mut k = 0;
    for dx in -1isize..=1 {
        for dy in -1isize..=1 {
            for dz in -1isize..=1 {
                if dx == 0 && dy == 0 && dz == 0 {
                    continue;
                }
                o[k] = (dx * ny as isize + dy) * nz as isize + dz;
                k += 1;
            }
        }
    }
    o
}

/// `out[i] = p[i] - orig[i]`.
fn displacements(p: &[P3], orig: &[P3], out: &mut Vec<P3>) {
    out.resize(p.len(), [0.0; 3]);
    out.par_iter_mut()
        .enumerate()
        .with_min_len(4096)
        .for_each(|(i, o)| *o = sub(p[i], orig[i]));
}

/// A barrier term's kind (see [`barrier_arg`]).
const BARRIER_NONE: u8 = 0;
const BARRIER_LOW: u8 = 1;
const BARRIER_HIGH0: u8 = 2;
const BARRIER_HIGH200: u8 = 3;
const BARRIER_EXP: u8 = 4;

/// A parallelepiped's barrier term (§4.4's `E_J`) before its exponential: none (no volume or
/// original volume 0), 0 below `e = -30` (as [`barrier`]), `high` above 200 (FS-272: 0 for the
/// first parallelepiped, 200 for the second), else `log1p(exp(e))` with `e = -k a / a0` returned.
#[inline]
fn barrier_arg(a: f64, o: f64, k: f64, high: f64) -> (f64, u8) {
    if a.is_nan() || o.is_nan() || o == 0.0 {
        return (0.0, BARRIER_NONE);
    }
    let e = -k * a / o;
    if e > 200.0 {
        (
            0.0,
            if high == 0.0 {
                BARRIER_HIGH0
            } else {
                BARRIER_HIGH200
            },
        )
    } else if e < -30.0 {
        (0.0, BARRIER_LOW)
    } else {
        (e, BARRIER_EXP)
    }
}

/// `log(1 + exp(e))` (the barrier's value at `e = -k a / a0`), 0 where it is below `1e-13`.
#[inline]
fn barrier(e: f64) -> f64 {
    if e < -30.0 {
        0.0
    } else {
        larmorx_core::math::log1p(larmorx_core::math::exp(e))
    }
}

/// A diagnostic outside FreeSurfer's behaviour (`LARMORX_CAREG_BENCH=<repeats>`, relay 35): where
/// one descent step's time goes, each part timed alone on the current state (the weights `w`, the
/// averages `a`, the blur already made); printed on standard error, one line per part (ms per
/// call, the median of `repeats`).
impl Reg<'_> {
    pub fn bench(&mut self, w: &Weights, averages: i32, repeats: usize) {
        let ms = |f: &mut dyn FnMut()| -> f64 {
            let mut v: Vec<f64> = (0..repeats.max(1))
                .map(|_| {
                    let t = Instant::now();
                    f();
                    t.elapsed().as_secs_f64() * 1e3
                })
                .collect();
            v.sort_by(f64::total_cmp);
            v[v.len() / 2]
        };
        let [nx, ny, nz] = self.dims;
        let n = self.pos.len();
        let mut out: Vec<(String, f64)> = Vec::new();
        let g = self.gradient(w, averages);
        let mut scratch = Vec::new();
        let zero = |w: &Weights, keep: &str| Weights {
            l_ll: if keep == "ll" { w.l_ll } else { 0.0 },
            l_jacobian: if keep == "jac" { w.l_jacobian } else { 0.0 },
            l_smoothness: if keep == "sm" { w.l_smoothness } else { 0.0 },
            l_label: if keep == "label" { w.l_label } else { 0.0 },
            ..*w
        };
        out.push((
            "gradient (every term, smoothed)".into(),
            ms(&mut || {
                self.gradient(w, averages);
            }),
        ));
        out.push((
            "gradient (every term, unsmoothed)".into(),
            ms(&mut || {
                self.gradient(w, 0);
            }),
        ));
        for (name, keep) in [
            ("likelihood", "ll"),
            ("smoothness", "sm"),
            ("jacobian", "jac"),
            ("label", "label"),
        ] {
            let wk = zero(w, keep);
            out.push((
                format!("gradient, {name} term alone (unsmoothed)"),
                ms(&mut || {
                    self.gradient(&wk, 0);
                }),
            ));
        }
        let wn = zero(w, "none");
        out.push((
            "gradient, no term (the passes alone)".into(),
            ms(&mut || {
                self.gradient(&wn, 0);
            }),
        ));
        out.push((
            "moved (positions along the line)".into(),
            ms(&mut || {
                self.moved(&g, 0.01, None, &mut scratch);
            }),
        ));
        out.push((
            "energy at a trial step, positions computed where read (the search's)".into(),
            ms(&mut || {
                self.energy_line(&g, 0.01, w, Some(0.0));
            }),
        ));
        self.moved(&g, 0.01, None, &mut scratch);
        let p = std::mem::take(&mut scratch);
        out.push((
            "energy at a trial step (likelihood + barrier, smoothness given)".into(),
            ms(&mut || {
                self.energy_with(&p, w, Some(0.0));
            }),
        ));
        out.push((
            "energy with the smoothness sum".into(),
            ms(&mut || {
                self.energy_with(&p, w, None);
            }),
        ));
        out.push((
            "smoothness along the line (A, B, C)".into(),
            ms(&mut || {
                self.smoothness_line(&g);
            }),
        ));
        let this = &*self;
        let pp = &p;
        out.push((
            "pass: trilinear samples of the input".into(),
            ms(&mut || {
                let s: f64 = (0..nx)
                    .into_par_iter()
                    .map(|x| {
                        let mut s = 0.0;
                        for i in x * ny * nz..(x + 1) * ny * nz {
                            if !this.skip[i] {
                                s += this.image.sample(pp[i]);
                            }
                        }
                        s
                    })
                    .sum();
                std::hint::black_box(s);
            }),
        ));
        out.push((
            "pass: the two volumes per node".into(),
            ms(&mut || {
                let s: f64 = (0..nx)
                    .into_par_iter()
                    .map(|x| {
                        let mut s = 0.0;
                        for y in 0..ny {
                            for z in 0..nz {
                                let (a, b) = this.node_volumes(pp, x, y, z);
                                s += a + b;
                            }
                        }
                        s
                    })
                    .sum();
                std::hint::black_box(s);
            }),
        ));
        let k = w.exp_k;
        out.push((
            "pass: the volumes and the barrier".into(),
            ms(&mut || {
                let s: f64 = (0..nx)
                    .into_par_iter()
                    .map(|x| {
                        let mut s = 0.0;
                        for y in 0..ny {
                            for z in 0..nz {
                                let i = this.idx(x, y, z);
                                let (a1, a2) = this.node_volumes(pp, x, y, z);
                                if !a1.is_nan() && this.a1o[i] != 0.0 {
                                    s += barrier(-k * a1 / this.a1o[i]);
                                }
                                if !a2.is_nan() && this.a2o[i] != 0.0 {
                                    s += barrier(-k * a2 / this.a2o[i]);
                                }
                            }
                        }
                        s
                    })
                    .sum();
                std::hint::black_box(s);
            }),
        ));
        out.push((
            "pass: the blurred input's gradient".into(),
            ms(&mut || {
                let s: f64 = (0..nx)
                    .into_par_iter()
                    .map(|x| {
                        let mut s = 0.0;
                        for i in x * ny * nz..(x + 1) * ny * nz {
                            if !this.skip[i] {
                                s += this.blurred.gradient(this.pos[i])[0];
                            }
                        }
                        s
                    })
                    .sum();
                std::hint::black_box(s);
            }),
        ));
        let lt = self.label_term_bench(w);
        out.push(("label term alone".into(), lt));
        let image = self.image;
        out.push((
            "the input's blur (sigma 2, three passes)".into(),
            ms(&mut || {
                std::hint::black_box(crate::image::blur(image, 2.0, 0));
            }),
        ));
        let skipped = self.skip.iter().filter(|&&v| v).count();
        eprintln!("bench: {n} nodes, {skipped} left out of the likelihood, averages {averages}");
        for (name, v) in out {
            eprintln!("bench {v:>10.2} ms  {name}");
        }
    }

    fn label_term_bench(&mut self, w: &Weights) -> f64 {
        let t = Instant::now();
        let wl = Weights {
            l_ll: 0.0,
            l_jacobian: 0.0,
            l_smoothness: 0.0,
            ..*w
        };
        self.gradient(&wl, 0);
        t.elapsed().as_secs_f64() * 1e3
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The batched exponentials give the one-at-a-time values bit for bit (relay 35): the
    /// Jacobian weights and the barrier's terms, over volumes from far inverted to far expanded,
    /// 0, NaN and the original volume's edge cases.
    #[test]
    fn batched_exponentials_same_bits() {
        let k = 20.0;
        let mut cases: Vec<(f64, f64)> = Vec::new();
        for i in -400..=400 {
            let r = i as f64 / 37.0;
            for o in [1.0, 7.999, 0.5, -2.0] {
                cases.push((r * o, o));
            }
        }
        cases.extend([
            (f64::NAN, 1.0),
            (1.0, f64::NAN),
            (1.0, 0.0),
            (0.0, 1.0),
            (-0.0, 1.0),
        ]);
        let mut out: Vec<Ppd> = cases
            .iter()
            .map(|&(a, o)| Ppd {
                cr: [[0.0; 3]; 3],
                w: if o.is_nan() || o == 0.0 || a.is_nan() {
                    f64::NAN
                } else {
                    o
                },
                exists: true,
            })
            .collect();
        let mut eb: Vec<f64> = cases.iter().map(|&(a, o)| weight_arg(a, o, k)).collect();
        weights_from_args(&mut out, &mut eb, k);
        for (q, &(a, o)) in out.iter().zip(&cases) {
            assert_eq!(q.w.to_bits(), jacobian_weight(a, o, k).to_bits(), "{a} {o}");
        }
        for high in [0.0, 200.0] {
            let args: Vec<(f64, u8)> = cases
                .iter()
                .map(|&(a, o)| barrier_arg(a, o, k, high))
                .collect();
            let mut e: Vec<f64> = args.iter().map(|v| v.0).collect();
            larmorx_core::math::exp_in_place(&mut e);
            for ((&(a, o), &(arg, kind)), &x) in cases.iter().zip(&args).zip(&e) {
                let one = if a.is_nan() || o.is_nan() || o == 0.0 {
                    None
                } else {
                    let e = -k * a / o;
                    Some(if e > 200.0 { high } else { barrier(e) })
                };
                let batch = match kind {
                    BARRIER_NONE => None,
                    BARRIER_LOW | BARRIER_HIGH0 => Some(0.0),
                    BARRIER_HIGH200 => Some(200.0),
                    _ => Some(larmorx_core::math::log1p(x)),
                };
                assert_eq!(
                    one.map(f64::to_bits),
                    batch.map(f64::to_bits),
                    "{a} {o} {arg}"
                );
            }
        }
    }
}
