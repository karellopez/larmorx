// SPDX-License-Identifier: Apache-2.0
//! The registration (spec §4.4 to §4.7): the energies, the gradient, the step search, the
//! descent with its switches, the folds and the schedule of levels.
//!
//! Design (FREE in the spec): positions in `f64`; every pass over the node grid runs on threads
//! over x-slabs, each slab's partial sums kept apart and added in slab order, so the result is the
//! same for any thread count (rule 5).

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::time::Instant;

use rayon::prelude::*;

use crate::barrier::{BarrierRows, DirectionBufs, Originals, Plane, Row, Slabs};
use crate::careg::forms::{Forms, Values};
use crate::careg::slopes::Slopes;
use crate::careg::terms::Extra;
use crate::descent::Known;
use crate::gca::Atlas;
use crate::image::{Image, convolve_axis_into, convolve_slowest_swapped, gaussian_kernel};
use crate::likelihood::Nodes;
use crate::quick::Quick;
use crate::quick::pull::Likely;
use crate::smooth::{Around, Fields, Sums};

/// A node's position.
pub type P3 = [f64; 3];

/// A node on the grid's border, or one whose cells have no volume, in a morph that was given; and one without
/// a place ([`Reg::given`]).
pub const AREA_INVALID: u8 = 1;
pub const PLACE_INVALID: u8 = 2;

#[inline(always)]
pub(crate) fn sub(a: P3, b: P3) -> P3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
#[inline(always)]
pub(crate) fn dot(a: P3, b: P3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// The classes' Gaussians as the energies use them (one input): mean, variance (a class without one
/// pulls nowhere) and `log det`.
#[derive(Clone, Debug)]
pub struct Gaussians {
    pub mean: Vec<f32>,
    pub var: Vec<f32>,
    pub logdet: Vec<f64>,
}

impl Gaussians {
    /// From the atlas's classes (one input).
    pub fn new(atlas: &Atlas) -> Gaussians {
        let n = atlas.class_label.len();
        let mut g = Gaussians {
            mean: Vec::with_capacity(n),
            var: Vec::with_capacity(n),
            logdet: Vec::with_capacity(n),
        };
        for c in 0..n {
            let var = atlas.class_cov[c * atlas.ncov()];
            g.mean.push(atlas.class_mean[c * atlas.ninputs]);
            g.var.push(if var != 0.0 { var } else { f32::INFINITY });
            g.logdet.push(larmorx_core::math::log(f64::from(var)));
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
    /// The terms recon-all gives no weight.
    pub extra: Extra,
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
    /// The original parallelepipeds' volumes, which the barrier measures against (`NaN`: the node has none), in single
    /// precision as FreeSurfer keeps them.
    pub a1o: Vec<f32>,
    pub a2o: Vec<f32>,
    /// The same for the barrier's energy and the count of folds, where some nodes have no part in them.
    counted: Option<[Vec<f32>; 2]>,
    /// The nodes' validity where a morph was given: 0, [`AREA_INVALID`] or [`PLACE_INVALID`] (empty: every
    /// node valid).
    pub(crate) invalid: Vec<u8>,
    pub label: Vec<u16>,
    pub class: Vec<u32>,
    /// How near the middle of two single-precision numbers a search's RMS is computed whole, as a share of it.
    pub(crate) near_the_middle: f64,
    /// The farthest a node lies from its start where the last search began.
    pub(crate) farthest: f64,
    /// Unknown nodes (0, 190, 191, 255) whose 26 neighbours have their own label: left out of the
    /// likelihood.
    pub skip: Vec<bool>,
    /// The label term's nodes (the likelihood skips them) and their distances.
    pub label_node: Vec<bool>,
    /// The nodes with a likelihood: neither `skip` nor `label_node`.
    likelihood: Nodes,
    pub label_energy: f64,
    gauss: Gaussians,
    pub image: &'a Image,
    pub blurred: Arc<Image>,
    /// The input's blurs made so far, by their width ([`crate::descent::blur_input`]).
    pub(crate) blurs: Vec<(f64, Arc<Image>)>,
    pub counters: Counters,
    /// The atlas the label term reads (its classes as renormalised), and the term's state.
    pub atlas: Option<Atlas>,
    pub label_term: crate::label::LabelTerm,
    pub label_dist: f64,
    pub dist: Vec<f64>,
    /// The inputs after the first and their blurs, and the classes' Gaussians in all of them (made for one input
    /// too where a term asks for them).
    pub(crate) more: Vec<Image>,
    pub(crate) blurred_more: Vec<Arc<Image>>,
    /// `-LIKELIHOOD`'s slopes of the image, for the blur that runs.
    pub(crate) slopes: Option<Slopes>,
    pub(crate) forms: Option<Forms>,
    /// The exit status of a registration that could not go on.
    pub(crate) failed: Option<i32>,
    /// The places the nodes are drawn to while `-align`'s new start moves them (empty: none; `NaN`: this node
    /// to none).
    pub(crate) drawn_to: Vec<[f32; 3]>,
    /// What pulls at the nodes besides the terms while `-bigventricles` registers the ventricles (empty: nothing).
    pub(crate) pulled: Vec<D3>,
    /// A step's search tries every size: the RMS along its line can have more than one minimum.
    pub(crate) every_size: bool,
    /// Folds or squeezed nodes are being undone: `-MAP`'s direction follows the image itself and leaves the label nodes
    /// out.
    pub(crate) mending: bool,
    /// With an earlier morph: an unfolding's mask holds the nodes on the grid's faces (FS-2465).
    pub(crate) faces_in_mask: bool,
    /// Whether the nodes have other labels than the atlas's own.
    pub(crate) relabelled: bool,
    /// `-TWM`'s points, and the positions of the last gradient that read them.
    pub(crate) temporal: Option<crate::careg::temporal::Points>,
    pub(crate) temporal_at: Vec<P3>,
    /// Buffers kept between calls (FREE: no fresh allocation, and so no page faults, per step):
    /// the gradient's, the Jacobian weights', the descent's saved positions, moves and trial
    /// positions.
    gpool: Vec<D3>,
    spool: [Vec<f32>; 4],
    pub(crate) buf_saved: Vec<P3>,
    pub(crate) buf_last: Vec<D3>,
    pub(crate) buf_delta: Vec<D3>,
    pub(crate) buf_scratch: Vec<P3>,
    /// Where the step search's first round starts looking: the place of the last one's best (at first
    /// the commonest place on a head).
    pub(crate) search_from: usize,
    /// Per-task buffers kept between calls: the energy's rows, the rings of the slabs' positions, the
    /// barrier's direction's rows.
    slab_pool: Pool<SlabBufs>,
    p3_pool: Pool<Vec<P3>>,
    ring_pool: Pool<Ring<Plane>>,
    fields_pool: Pool<Ring<Fields>>,
    direction_pool: Pool<DirectionBufs>,
    /// The quick way, and what it keeps.
    pub(crate) quick: Quick,
}

/// The x-slabs per task of the passes that keep neighbour slabs (at least four tasks per thread
/// for the balance, 2 to 8 slabs; the results do not depend on it).
fn slab_chunk(nx: usize) -> usize {
    (nx / (4 * rayon::current_num_threads()).max(1)).clamp(2, 8)
}

/// Buffers kept between calls (FREE: no fresh allocation, and so no page faults or filling, per
/// call): each task takes a set and gives it back. Every buffer is written before it is read.
pub(crate) struct Pool<T>(std::sync::Mutex<Vec<T>>);

impl<T> Default for Pool<T> {
    fn default() -> Self {
        Pool(std::sync::Mutex::new(Vec::new()))
    }
}

impl<T> Pool<T> {
    pub(crate) fn take(&self, make: impl FnOnce() -> T) -> T {
        let kept = self.0.lock().ok().and_then(|mut v| v.pop());
        kept.unwrap_or_else(make)
    }

    pub(crate) fn put(&self, t: T) {
        if let Ok(mut v) = self.0.lock() {
            v.push(t);
        }
    }
}

/// What a task holds of the slab it is at and of its two neighbours: their positions, or the fields
/// the smoothness sums are made of.
#[derive(Default)]
struct Ring<T>([T; 3]);

impl<T> Ring<T> {
    /// At slab `x` of `nx`, the slab before it (or the task's start) left behind: `fill(x, before, slab)` makes
    /// a slab's values, with the slab before it where that is made already.
    fn at(&mut self, x: usize, start: bool, nx: usize, fill: &impl Fn(usize, Option<&T>, &mut T)) {
        if !start {
            self.0.rotate_left(1);
        }
        let [before, at, after] = &mut self.0;
        if start {
            if x > 0 {
                fill(x - 1, None, before);
            }
            fill(x, (x > 0).then_some(&*before), at);
        }
        if x + 1 < nx {
            fill(x + 1, Some(at), after);
        }
    }

    /// Slabs `x - 1`, `x` and `x + 1` (`None` past the grid).
    fn slabs(&self, x: usize, nx: usize) -> [Option<&T>; 3] {
        let [before, at, after] = &self.0;
        [
            (x > 0).then_some(before),
            Some(at),
            (x + 1 < nx).then_some(after),
        ]
    }
}

impl Ring<Plane> {
    fn around(&self, x: usize, nx: usize) -> Slabs<'_> {
        let [prev, _, next] = self.slabs(x, nx);
        Slabs {
            prev,
            cur: &self.0[1],
            next,
        }
    }
}

/// §4.4.1's negative node, from its volumes `a1`, `a2` and their originals (`NaN`: the node has
/// no such volume): it has a volume, one of its volumes is 0 or below, and its original area (the
/// mean of its original volumes) is above 0.
#[inline]
pub(crate) fn is_negative(a1: f32, a2: f32, o1: f32, o2: f32) -> bool {
    let area0 = match (a1.is_nan(), a2.is_nan()) {
        (false, false) => 0.5 * (o1 + o2),
        (false, true) => o1,
        (true, false) => o2,
        (true, true) => return false,
    };
    area0 > 0.0 && (a1 <= 0.0 || a2 <= 0.0)
}

/// A node's direction or move, in single precision (as FreeSurfer keeps them, §4.7: a node moves by
/// `dt g` formed in single precision, added to its position in double).
pub type D3 = [f32; 3];

/// The position `p` moved by `dt g`.
#[inline(always)]
pub(crate) fn along(p: P3, g: D3, dt: f32) -> P3 {
    [
        p[0] + f64::from(dt * g[0]),
        p[1] + f64::from(dt * g[1]),
        p[2] + f64::from(dt * g[2]),
    ]
}

/// The outcome of one energy evaluation.
#[derive(Clone, Copy, Debug, Default)]
pub struct Energy {
    pub ll: f64,
    pub jacobian: f64,
    pub smoothness: f64,
    pub label: f64,
    /// The further terms' sum, weighted.
    pub extra: f64,
    pub total: f64,
    pub negative: usize,
}

/// An energy's terms, each with its weight (the further ones' sum has them already).
pub(crate) fn total(w: &Weights, e: &Energy) -> f64 {
    // (the likelihood counts once, by the larger of its two weights)
    let likelihood = w.l_ll.max(w.extra.likelihood);
    let sum =
        likelihood * e.ll + w.l_jacobian * e.jacobian + w.l_smoothness * e.smoothness + e.label;
    if e.extra == 0.0 { sum } else { sum + e.extra }
}

/// Where an energy's positions come from.
#[derive(Clone, Copy)]
enum Src<'a> {
    /// The positions themselves.
    Pos(&'a [P3]),
    /// `pos + dt g`, each computed where it is needed.
    Line { g: &'a [D3], dt: f64 },
}

/// What writes a slab of directions into the memory it is given.
type MakeSlab<'a> = &'a mut dyn FnMut(&mut [P3]);

/// One task's buffers: the barrier's rows, the smoothness's.
#[derive(Default)]
struct SlabBufs {
    barrier: BarrierRows,
    smooth: Sums,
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
            counted: None,
            invalid: Vec::new(),
            orig: pos.clone(),
            pos,
            near_the_middle: 0.0,
            farthest: 0.0,
            a1o: vec![f32::NAN; n],
            a2o: vec![f32::NAN; n],
            label,
            class,
            skip: vec![false; n],
            label_node: vec![false; n],
            likelihood: Nodes::default(),
            label_energy: 0.0,
            gauss,
            image,
            blurred: Arc::new(image.clone().for_sampling()),
            blurs: Vec::new(),
            counters: Counters::default(),
            atlas: None,
            label_term: Default::default(),
            label_dist: 10.0,
            dist: vec![0.0; n],
            more: Vec::new(),
            blurred_more: Vec::new(),
            slopes: None,
            forms: None,
            failed: None,
            drawn_to: Vec::new(),
            pulled: Vec::new(),
            every_size: false,
            faces_in_mask: false,
            mending: false,
            relabelled: false,
            temporal: None,
            temporal_at: Vec::new(),
            gpool: Vec::new(),
            spool: Default::default(),
            buf_saved: Vec::new(),
            buf_last: Vec::new(),
            buf_delta: Vec::new(),
            buf_scratch: Vec::new(),
            search_from: 7,
            slab_pool: Pool::default(),
            p3_pool: Pool::default(),
            ring_pool: Pool::default(),
            fields_pool: Pool::default(),
            direction_pool: Pool::default(),
            quick: Quick::default(),
        };
        r.skip = r.zero_neighbourhoods();
        r.list_likelihood();
        r.original_volumes();
        r
    }

    fn list_likelihood(&mut self) {
        let plane = self.dims[1] * self.dims[2];
        self.likelihood = Nodes::new(plane, &self.skip, &self.label, &self.class, &self.gauss);
        self.quick.forget();
    }

    pub(crate) fn likelihood_lists(&self) -> Vec<Likely> {
        self.likelihood.lists(self.dims[2])
    }

    /// The direction's components before they are smoothed, and a buffer beside them.
    pub(crate) fn spool(&mut self) -> &mut [Vec<f32>; 4] {
        &mut self.spool
    }

    /// The memory of a direction ([`Reg::recycle`]).
    pub(crate) fn direction_buffer(&mut self) -> Vec<D3> {
        std::mem::take(&mut self.gpool)
    }

    #[cfg(test)]
    pub(crate) fn leave_out_for_tests(&mut self, plane: usize, marks: &[bool]) {
        self.likelihood.leave_out(plane, marks);
    }

    /// Other labels and classes for the nodes, and the classes' Gaussians.
    pub(crate) fn relabel(&mut self, label: Vec<u16>, class: Vec<u32>, gauss: Gaussians) {
        (self.label, self.class, self.gauss) = (label, class, gauss);
        self.label_term.relabelled();
        self.skip = self.zero_neighbourhoods();
        for (s, &v) in self.skip.iter_mut().zip(&self.invalid) {
            *s |= v == PLACE_INVALID;
        }
        self.list_likelihood();
    }

    /// Other Gaussians for the classes (the renormalised atlas's).
    pub fn set_gaussians(&mut self, gauss: Gaussians) {
        self.gauss = gauss;
        self.list_likelihood();
    }

    /// No node left to the label term (§4.7: the marks begin empty at each descent).
    pub(crate) fn clear_label_nodes(&mut self) {
        self.label_node.fill(false);
        self.likelihood
            .leave_out(self.dims[1] * self.dims[2], &self.label_node);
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

    /// The two parallelepipeds of node `(x, y, z)` at positions `p` (`NaN` where it has none), in single precision from
    /// the edges rounded to it, as [`crate::barrier`] makes a row of them.
    #[inline]
    pub(crate) fn node_volumes(&self, p: &[P3], x: usize, y: usize, z: usize) -> (f32, f32) {
        self.volumes_of(|i| p[i], x, y, z)
    }

    /// [`Reg::node_volumes`] of the places `at(node)`.
    #[inline]
    fn volumes_of(&self, at: impl Fn(usize) -> P3, x: usize, y: usize, z: usize) -> (f32, f32) {
        let [nx, ny, nz] = self.dims;
        let i = self.idx(x, y, z);
        // (an edge from the node or to it: the same numbers, FreeSurfer's signs cancel in a product of two)
        let edge = |q: usize| -> D3 {
            let (a, b) = if q > i {
                (at(i), at(q))
            } else {
                (at(q), at(i))
            };
            std::array::from_fn(|k| (b[k] - a[k]) as f32)
        };
        let volume = |x: usize, y: usize, z: usize| -> f32 {
            let (x, y, z) = (edge(x), edge(y), edge(z));
            let across = [
                y[1] * z[2] - y[2] * z[1],
                y[2] * z[0] - y[0] * z[2],
                y[0] * z[1] - y[1] * z[0],
            ];
            across[0] * x[0] + across[1] * x[1] + across[2] * x[2]
        };
        let first = x + 1 < nx && y + 1 < ny && z + 1 < nz;
        let second = x > 0 && y > 0 && z > 0;
        let of = |is: bool, v: &dyn Fn() -> f32| if is { v() } else { f32::NAN };
        (
            of(first, &|| volume(i + ny * nz, i + nz, i + 1)),
            of(second, &|| volume(i - ny * nz, i - nz, i - 1)),
        )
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
        let vols: Vec<(f32, f32)> = (0..self.pos.len())
            .into_par_iter()
            .with_min_len(4096)
            .map(|i| self.node_volumes(&self.orig, i / (ny * nz), (i / nz) % ny, i % nz))
            .collect();
        for (i, (a, b)) in vols.into_iter().enumerate() {
            self.a1o[i] = a;
            self.a2o[i] = b;
        }
        self.quick.forget();
    }

    /// The registration of a morph that was given: where its nodes started, the volumes the barrier measures
    /// against (one for every parallelepiped, or `None`: those of the nodes' starts) and the nodes that are
    /// not valid. An area-invalid node has no part in the barrier's energy nor in the count of folds; it moves,
    /// and its parallelepipeds push their other corners. One without a place has no part in anything.
    pub(crate) fn given(&mut self, orig: Vec<P3>, volume: Option<f32>, invalid: Vec<u8>) {
        let [_, ny, nz] = self.dims;
        self.orig = orig;
        self.invalid = invalid;
        self.original_volumes();
        let placed = |i: usize| self.invalid[i] != PLACE_INVALID;
        for i in 0..self.pos.len() {
            let (x, y, z) = (i / (ny * nz), (i / nz) % ny, i % nz);
            // (a node has a volume where its three neighbours that way exist: all four must have a place)
            let volume_of = |own: f32, back: bool| {
                let to = |a: usize| {
                    let mut q = [x, y, z];
                    q[a] = if back { q[a] - 1 } else { q[a] + 1 };
                    self.idx(q[0], q[1], q[2])
                };
                if own.is_nan() || !(placed(i) && (0..3).all(|a| placed(to(a)))) {
                    f32::NAN
                } else {
                    volume.unwrap_or(own)
                }
            };
            let both = (volume_of(self.a1o[i], false), volume_of(self.a2o[i], true));
            (self.a1o[i], self.a2o[i]) = both;
        }
        let less = |o: &[f32]| -> Vec<f32> {
            let of = |(&v, &k): (&f32, &u8)| if k == 0 { v } else { f32::NAN };
            o.iter().zip(&self.invalid).map(of).collect()
        };
        self.counted = Some([less(&self.a1o), less(&self.a2o)]);
        for i in 0..self.pos.len() {
            self.skip[i] |= self.invalid[i] == PLACE_INVALID;
        }
        self.list_likelihood();
    }

    /// Whether node `i` counts among the folded ones where its volumes say so.
    #[inline]
    pub(crate) fn counts(&self, i: usize) -> bool {
        self.invalid.get(i).is_none_or(|&v| v == 0)
    }

    /// The energy (§4.4) at positions `p`, its terms weighted, and the negative nodes.
    pub fn energy(&mut self, p: &[P3], w: &Weights) -> Energy {
        self.energy_with(p, w, None)
    }

    /// The smoothness energy along the line `pos + dt g` as `A + 2 B dt + C dt^2` (§4.4's sum,
    /// expanded): `[A, B, C]`, the sums per x-slab added in slab order (one answer for any
    /// thread count).
    pub fn smoothness_line(&mut self, g: &[D3]) -> [f64; 3] {
        let [nx, ny, nz] = self.dims;
        let plane = ny * nz;
        let chunk = slab_chunk(nx);
        let this = &*self;
        // (numbers from 0 on stand in the order of their bits)
        let farthest = AtomicU64::new(0);
        let fill = |x: usize, _: Option<&Fields>, f: &mut Fields| {
            let r = x * plane..(x + 1) * plane;
            let far = f.line(&this.pos[r.clone()], &this.orig[r.clone()], &g[r]);
            farthest.fetch_max(far.to_bits(), Ordering::Relaxed);
        };
        let parts: Vec<Vec<[f64; 3]>> = (0..nx.div_ceil(chunk))
            .into_par_iter()
            .map(|c| {
                let (x0, x1) = (c * chunk, ((c + 1) * chunk).min(nx));
                let mut b = this.slab_pool.take(SlabBufs::default);
                let mut fields = this.fields_pool.take(Ring::default);
                let mut out = Vec::with_capacity(x1 - x0);
                for x in x0..x1 {
                    fields.at(x, x == x0, nx, &fill);
                    let mut s = [0.0f64; 3];
                    for y in 0..ny {
                        let row = b.smooth.line(Around::new(fields.slabs(x, nx), y, ny, nz));
                        for a in 0..3 {
                            s[a] += row[a];
                        }
                    }
                    out.push(s.map(|v| v / 26.0));
                }
                this.slab_pool.put(b);
                this.fields_pool.put(fields);
                out
            })
            .collect();
        let mut t = [0.0f64; 3];
        for q in parts.into_iter().flatten() {
            for a in 0..3 {
                t[a] += q[a];
            }
        }
        self.farthest = f64::from_bits(farthest.into_inner()).sqrt();
        t
    }

    /// The energy at positions `p`; with `smooth` the smoothness sum is taken as given (the
    /// line search's expansion, [`Reg::smoothness_line`]) instead of computed.
    pub fn energy_with(&mut self, p: &[P3], w: &Weights, smooth: Option<f64>) -> Energy {
        self.energy_by(Src::Pos(p), w, smooth, None)
    }

    /// [`Reg::energy_with`] with the barrier's sum and the negative nodes `known` (those of an
    /// energy at the same positions with the same weights: FREE, the same values as computing
    /// them again).
    pub(crate) fn energy_known(
        &mut self,
        p: &[P3],
        w: &Weights,
        smooth: Option<f64>,
        known: Option<Known>,
    ) -> Energy {
        self.energy_by(Src::Pos(p), w, smooth, known)
    }

    /// The energy at the positions `pos + dt g` (the step search's trial positions), each
    /// computed once into planes kept for the slab and its neighbours, with the smoothness sum
    /// `smooth` given (FREE: no copy of the whole positions; the same numbers as [`Reg::moved`]
    /// then [`Reg::energy_with`]).
    pub fn energy_line(&mut self, g: &[D3], dt: f64, w: &Weights, smooth: Option<f64>) -> Energy {
        if smooth.is_none() && w.l_smoothness != 0.0 {
            let mut scratch = std::mem::take(&mut self.buf_scratch);
            self.moved(g, dt, None, &mut scratch);
            let e = self.energy_with(&scratch, w, smooth);
            self.buf_scratch = scratch;
            return e;
        }
        self.energy_by(Src::Line { g, dt }, w, smooth, None)
    }

    /// The energy at the positions `src` gives (with `Src::Line` the smoothness sum must be
    /// given; with `known` the barrier's sum and the negative nodes): slab by slab, each slab's
    /// partial sums kept apart and added in slab order.
    fn energy_by(
        &mut self,
        src: Src<'_>,
        w: &Weights,
        smooth: Option<f64>,
        known: Option<Known>,
    ) -> Energy {
        let t0 = Instant::now();
        let [nx, ny, nz] = self.dims;
        let plane = ny * nz;
        let do_smooth = w.l_smoothness != 0.0 && smooth.is_none();
        let this = &*self;
        // chunks of x-slabs on threads, each with its ring of three slabs' positions
        let chunk = slab_chunk(nx);
        let (barrier, pos) = (known.is_none(), &this.pos);
        let fill = |x: usize, before: Option<&Plane>, out: &mut Plane| {
            let r = x * plane..(x + 1) * plane;
            let (p, line) = match src {
                Src::Pos(p) => (&p[r], None),
                Src::Line { g, dt } => (&pos[r.clone()], Some((&g[r], dt))),
            };
            out.fill(before, nz, p, line);
        };
        let fill_fields = |x: usize, _: Option<&Fields>, f: &mut Fields| {
            let Src::Pos(p) = src else {
                panic!("positions for the smoothness sum");
            };
            let r = x * plane..(x + 1) * plane;
            f.single(&p[r.clone()], &this.orig[r]);
        };
        let chunks: Vec<Vec<[f64; 4]>> = (0..nx.div_ceil(chunk))
            .into_par_iter()
            .map(|c| {
                let (x0, x1) = (c * chunk, ((c + 1) * chunk).min(nx));
                let mut b = this.slab_pool.take(SlabBufs::default);
                let mut ring = this.ring_pool.take(Ring::default);
                let mut fields = this.fields_pool.take(Ring::default);
                let mut out = Vec::with_capacity(x1 - x0);
                for x in x0..x1 {
                    let likely = w.l_ll != 0.0 || w.extra.likelihood != 0.0;
                    let ll = if likely && !this.several() {
                        let r = x * plane..(x + 1) * plane;
                        let (p, line) = match src {
                            Src::Pos(p) => (&p[r], None),
                            Src::Line { g, dt } => (&pos[r.clone()], Some((&g[r], dt))),
                        };
                        this.likelihood.energy(x, this.image, p, line)
                    } else {
                        0.0
                    };
                    let slabs = barrier.then(|| {
                        ring.at(x, x == x0, nx, &fill);
                        ring.around(x, nx)
                    });
                    let at = do_smooth.then(|| {
                        fields.at(x, x == x0, nx, &fill_fields);
                        fields.slabs(x, nx)
                    });
                    let [jac, sm, neg] = this.energy_slab(x, slabs, w, at, &mut b);
                    out.push([ll, jac, sm, neg]);
                }
                this.slab_pool.put(b);
                this.ring_pool.put(ring);
                this.fields_pool.put(fields);
                out
            })
            .collect();
        let mut e = Energy::default();
        for q in chunks.into_iter().flatten() {
            e.ll += q[0];
            e.jacobian += q[1];
            e.smoothness += q[2];
            e.negative += q[3] as usize;
        }
        if let Some(v) = smooth {
            e.smoothness = v;
        }
        if let Some(Known {
            jacobian: jac,
            negative: neg,
            ..
        }) = known
        {
            e.jacobian = jac;
            e.negative = neg;
        }
        // the label energy of the last gradient's marks, when the label term is weighted (the fold
        // descent's RMS holds none, §4.7)
        e.label = if w.l_label != 0.0 {
            w.l_label * self.label_energy
        } else {
            0.0
        };
        if self.several() && (w.l_ll != 0.0 || w.extra.likelihood != 0.0) {
            e.ll = match src {
                Src::Pos(p) => self.several_energy(p, None),
                Src::Line { g, dt } => self.several_energy(&self.pos, Some((g, dt))),
            };
        }
        if w.extra.any() {
            e.extra = match src {
                Src::Pos(p) => self.extra_energy(p, &w.extra),
                Src::Line { g, dt } => {
                    let mut at = Vec::new();
                    self.moved(g, dt, None, &mut at);
                    self.extra_energy(&at, &w.extra)
                }
            };
        }
        e.total = total(w, &e);
        self.counters.energy_calls += 1;
        self.counters.energy_secs[0] += t0.elapsed().as_secs_f64();
        e
    }

    /// Slab `x`'s partial sums `[barrier, smoothness, negative nodes]` (the barrier and the negative nodes
    /// 0 without the `slabs` around it, the smoothness 0 without the slabs' fields `smooth`), a row at
    /// once ([`crate::barrier`], [`crate::smooth`]).
    fn energy_slab(
        &self,
        x: usize,
        slabs: Option<Slabs>,
        w: &Weights,
        smooth: Option<[Option<&Fields>; 3]>,
        b: &mut SlabBufs,
    ) -> [f64; 3] {
        let [_, ny, nz] = self.dims;
        let mut jac = 0.0f64;
        let mut sm = 0.0f64;
        let mut neg = 0usize;
        for y in 0..ny {
            if let Some(slabs) = slabs {
                neg += b.barrier.energy(slabs, self.row(x, y), w.exp_k, &mut jac);
            }
            if let Some(fields) = smooth {
                sm += b.smooth.squares(Around::new(fields, y, ny, nz));
            }
        }
        [jac, sm / 26.0, neg as f64]
    }

    /// Row `(x, y)`'s place and what its volumes are measured against.
    fn row(&self, x: usize, y: usize) -> Row<'_> {
        let of = match &self.counted {
            Some([first, second]) => Originals { first, second },
            None => self.originals(),
        };
        of.row(x, y, [self.dims[1], self.dims[2]])
    }

    fn originals(&self) -> Originals<'_> {
        Originals {
            first: &self.a1o,
            second: &self.a2o,
        }
    }

    /// §4.4.1's negative nodes at positions `p`: chunks of x-slabs on threads, a row at once.
    pub fn negative_count(&self, p: &[P3]) -> usize {
        self.negative(p, None, usize::MAX)
    }

    /// Whether the positions `p`, or `p + dt g` with `line` `(g, dt)`, have a negative node: the
    /// threads stop once one is found.
    pub fn folds(&self, p: &[P3], line: Option<(&[D3], f64)>) -> bool {
        self.negative(p, line, 1) > 0
    }

    /// The negative nodes at `p`, or at `p + dt g`; past `enough` of them, any number that is enough.
    fn negative(&self, p: &[P3], line: Option<(&[D3], f64)>, enough: usize) -> usize {
        let [nx, ny, nz] = self.dims;
        let plane = ny * nz;
        let chunk = slab_chunk(nx);
        let fill = |x: usize, before: Option<&Plane>, out: &mut Plane| {
            let r = x * plane..(x + 1) * plane;
            let line = line.map(|(g, dt)| (&g[r.clone()], dt));
            out.fill(before, nz, &p[r], line);
        };
        let found = AtomicUsize::new(0);
        (0..nx.div_ceil(chunk)).into_par_iter().for_each(|c| {
            let (x0, x1) = (c * chunk, ((c + 1) * chunk).min(nx));
            let mut b = self.slab_pool.take(SlabBufs::default);
            let mut ring = self.ring_pool.take(Ring::default);
            for x in x0..x1 {
                if found.load(Ordering::Relaxed) >= enough {
                    break;
                }
                ring.at(x, x == x0, nx, &fill);
                let n: usize = (0..ny)
                    .map(|y| {
                        let slabs = ring.around(x, nx);
                        b.barrier.negative(slabs, self.row(x, y))
                    })
                    .sum();
                found.fetch_add(n, Ordering::Relaxed);
            }
            self.slab_pool.put(b);
            self.ring_pool.put(ring);
        });
        found.into_inner()
    }

    /// Whether one of the sizes `sizes`, ascending, has a negative node at `p + dt g`. (FREE: only the nodes are looked at
    /// whose volumes have not room enough for the largest one.)
    pub fn one_folds(&self, p: &[P3], g: &[D3], sizes: &[f64]) -> bool {
        let Some(&largest) = sizes.last() else {
            return false;
        };
        let [nx, ny, nz] = self.dims;
        let plane = ny * nz;
        let chunk = slab_chunk(nx);
        let filled = |line: Option<f64>| {
            move |x: usize, before: Option<&Plane>, out: &mut Plane| {
                let r = x * plane..(x + 1) * plane;
                out.fill(before, nz, &p[r.clone()], line.map(|dt| (&g[r], dt)));
            }
        };
        let (here, there) = (filled(None), filled(Some(largest)));
        let folds = |x: usize, y: usize, z: usize| {
            let i = self.idx(x, y, z);
            sizes.iter().any(|&dt| {
                let at = |q: usize| -> P3 {
                    std::array::from_fn(|a| p[q][a] + f64::from(dt as f32 * g[q][a]))
                };
                let (a1, a2) = self.volumes_of(at, x, y, z);
                is_negative(a1, a2, self.a1o[i], self.a2o[i])
            })
        };
        let found = AtomicUsize::new(0);
        (0..nx.div_ceil(chunk)).into_par_iter().for_each(|c| {
            let (x0, x1) = (c * chunk, ((c + 1) * chunk).min(nx));
            let mut b = self.slab_pool.take(SlabBufs::default);
            let mut from = self.ring_pool.take(Ring::default);
            let mut to = self.ring_pool.take(Ring::default);
            for x in x0..x1 {
                if found.load(Ordering::Relaxed) > 0 {
                    break;
                }
                from.at(x, x == x0, nx, &here);
                to.at(x, x == x0, nx, &there);
                for y in 0..ny {
                    let (from, to) = (from.around(x, nx), to.around(x, nx));
                    b.barrier.may_fold(from, to, self.row(x, y), |z| {
                        if folds(x, y, z) {
                            found.fetch_add(1, Ordering::Relaxed);
                        }
                    });
                }
            }
            self.slab_pool.put(b);
            self.ring_pool.put(from);
            self.ring_pool.put(to);
        });
        found.into_inner() > 0
    }

    /// The nodes that have a volume at 0 or below, ascending.
    pub(crate) fn low_nodes(&self) -> Vec<u32> {
        let [nx, ny, nz] = self.dims;
        let plane = ny * nz;
        let chunk = slab_chunk(nx);
        let fill = |x: usize, before: Option<&Plane>, out: &mut Plane| {
            out.fill(before, nz, &self.pos[x * plane..(x + 1) * plane], None);
        };
        let found: Vec<Vec<u32>> = (0..nx.div_ceil(chunk))
            .into_par_iter()
            .map(|c| {
                let (x0, x1) = (c * chunk, ((c + 1) * chunk).min(nx));
                let mut b = self.slab_pool.take(SlabBufs::default);
                let mut ring = self.ring_pool.take(Ring::default);
                let mut low = Vec::new();
                for x in x0..x1 {
                    ring.at(x, x == x0, nx, &fill);
                    for y in 0..ny {
                        let at = self.idx(x, y, 0) as u32;
                        b.barrier.low(ring.around(x, nx), self.row(x, y), |z| {
                            low.push(at + z as u32)
                        });
                    }
                }
                self.slab_pool.put(b);
                self.ring_pool.put(ring);
                low
            })
            .collect();
        found.concat()
    }

    /// The RMS of an energy: `sqrt(E / nodes)`.
    pub fn rms(&self, e: &Energy) -> f64 {
        (e.total / self.pos.len() as f64).sqrt()
    }

    /// The descent's direction (§4.7 steps 1 to 7) at the current positions: the terms, each
    /// node's length limited, the whole smoothed with `averages`.
    pub fn gradient(&mut self, w: &Weights, averages: i32) -> Vec<D3> {
        let mut g = self.gradient_inside(w, averages);
        self.faces_as_their_neighbours(&mut g);
        g
    }

    pub(crate) fn faces_as_their_neighbours(&self, g: &mut [D3]) {
        // step 7: the borders take their inner neighbour's gradient (faces z, then y, then x; the
        // first two within each slab)
        let [nx, ny, nz] = self.dims;
        let plane = ny * nz;
        g.par_chunks_mut(plane).for_each(|slab| {
            for row in slab.chunks_mut(nz) {
                row[0] = row[1];
                row[nz - 1] = row[nz - 2];
            }
            let (first, last) = ((ny - 1) * nz, (ny - 2) * nz);
            slab.copy_within(nz..2 * nz, 0);
            slab.copy_within(last..last + nz, first);
        });
        g.copy_within(plane..2 * plane, 0);
        g.copy_within((nx - 2) * plane..(nx - 1) * plane, (nx - 1) * plane);
    }

    /// [`Reg::gradient`] with the grid's faces keeping their own (steps 1 to 6).
    pub(crate) fn gradient_inside(&mut self, w: &Weights, averages: i32) -> Vec<D3> {
        let t0 = Instant::now();
        let [nx, ny, nz] = self.dims;
        let k = w.exp_k;
        let mut g = std::mem::take(&mut self.gpool);
        g.resize(self.pos.len(), [0.0; 3]);
        // the label term first (§4.7 step 1, §4.8); with its weight 0 the marks, distances and
        // energy stay as the last weighted gradient left them (§4.7's fold descent)
        let labelled = w.l_label != 0.0;
        let mut marked = std::mem::take(&mut self.label_node);
        let mut dist = std::mem::take(&mut self.dist);
        if labelled {
            self.label_energy = 0.0;
        }
        let tl = Instant::now();
        let pt = crate::prof::start();
        if labelled && self.temporal.is_some() {
            self.temporal_at.clone_from(&self.pos);
        }
        if labelled && let Some(atlas) = self.atlas.take() {
            let mut lt = std::mem::take(&mut self.label_term);
            // (`-MAP`'s pull comes before the label term, which takes it away again at its nodes)
            let before = |i: usize| self.pull_of_the_image(&atlas, i, w)[1];
            self.label_energy = lt.compute(
                self,
                &atlas,
                &mut dist,
                &mut marked,
                w.l_label,
                self.label_dist,
                &before,
            );
            self.label_term = lt;
            self.atlas = Some(atlas);
            self.counters.label_term_calls += 1;
        }
        self.counters.term_secs[1] += tl.elapsed().as_secs_f64();
        crate::prof::add(0, pt);
        let pt = crate::prof::start();
        if crate::diag::on("LARMORX_CAREG_TRACE") {
            // a diagnostic: the label nodes, their energy and the label part of the gradient
            let nodes = marked.iter().filter(|&&v| v).count();
            let gl = if labelled {
                self.label_term.length()
            } else {
                0.0
            };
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
        self.likelihood.leave_out(ny * nz, &self.label_node);
        // an experiment outside FreeSurfer's behaviour: LARMORX_CAREG_JACSCALE=<f> scales the
        // Jacobian term's direction (a sensitivity check of the folds)
        let jac_scale = crate::diag::text("LARMORX_CAREG_JACSCALE")
            .and_then(|v| v.parse::<f64>().ok())
            .unwrap_or(1.0);
        let smoothed = averages > 0;
        let [mut c0, mut c1, mut c2, mut t] = std::mem::take(&mut self.spool);
        let this = &*self;
        let (smooth, barrier) = (w.l_smoothness != 0.0, w.l_jacobian != 0.0);
        let plane = ny * nz;
        let chunk = slab_chunk(nx);
        let further = w.extra.any() || this.several();
        let drawn = !(this.drawn_to.is_empty() && this.pulled.is_empty());
        let fill = |x: usize, before: Option<&Plane>, q: &mut Plane| {
            let p = &this.pos[x * plane..(x + 1) * plane];
            q.fill(before, nz, p, None);
        };
        let fill_fields = |x: usize, _: Option<&Fields>, f: &mut Fields| {
            let r = x * plane..(x + 1) * plane;
            f.displacements(&this.pos[r.clone()], &this.orig[r]);
        };
        // slabs `x0 ..` of a task, each made in `slab(d)`'s memory and handed to `done(d)` (`d` from 0)
        let task = |x0: usize, slabs: usize, out: &mut dyn FnMut(usize, MakeSlab)| {
            let mut b = this.slab_pool.take(SlabBufs::default);
            let mut ring = this.ring_pool.take(Ring::default);
            let mut fields = this.fields_pool.take(Ring::default);
            let mut direction = this.direction_pool.take(DirectionBufs::default);
            let mut values = Values::default();
            for d in 0..slabs {
                let x = x0 + d;
                out(d, &mut |slab: &mut [P3]| {
                    if drawn {
                        for (i, g) in slab.iter_mut().enumerate() {
                            *g = this.drawn(x * plane + i);
                        }
                    } else {
                        slab.fill([0.0; 3]);
                    }
                    // `-MAP`'s pull, then the label term's part (§4.7 step 1)
                    if let Some(atlas) = this.atlas.as_ref().filter(|_| w.extra.map != 0.0) {
                        for (i, g) in slab.iter_mut().enumerate() {
                            *g = this.pull_of_the_image(atlas, x * plane + i, w);
                        }
                    }
                    if labelled {
                        this.label_term.put_in(x * plane, slab);
                    }
                    // the likelihood's part (§4.7 step 2), where it has one
                    if w.l_ll != 0.0 && !this.several() {
                        let pos = &this.pos[x * plane..(x + 1) * plane];
                        let images = [this.image, &this.blurred];
                        this.likelihood.direction(x, images, pos, w.l_ll, slab);
                    }
                    if further {
                        for (i, g) in slab.iter_mut().enumerate() {
                            this.extra_direction(x * plane + i, w, &mut values, g);
                        }
                    }
                    if smooth {
                        fields.at(x, d == 0, nx, &fill_fields);
                    }
                    if barrier {
                        ring.at(x, d == 0, nx, &fill);
                        this.barrier_direction(x, d == 0, &ring, k, &mut direction);
                    }
                    for (y, row) in slab.chunks_mut(nz).enumerate() {
                        let s = smooth.then(|| {
                            let at = Around::new(fields.slabs(x, nx), y, ny, nz);
                            (b.smooth.differences(at), w.l_smoothness)
                        });
                        let j = barrier.then(|| (direction.row(y, nz), w.l_jacobian * jac_scale));
                        crate::lanes::finish(row, s, j, w.max_grad);
                    }
                });
            }
            this.slab_pool.put(b);
            this.ring_pool.put(ring);
            this.fields_pool.put(fields);
            this.direction_pool.put(direction);
        };
        if smoothed {
            // each slab goes to single precision, by component, while it is in the cache (FREE)
            for c in [&mut c0, &mut c1, &mut c2] {
                c.resize(g.len(), 0.0);
            }
            let size = plane * chunk;
            c0.par_chunks_mut(size)
                .zip(c1.par_chunks_mut(size))
                .zip(c2.par_chunks_mut(size))
                .enumerate()
                .for_each(|(c, ((p0, p1), p2))| {
                    let mut slab = this.p3_pool.take(Vec::new);
                    slab.resize(plane, [0.0; 3]);
                    task(c * chunk, p0.len() / plane, &mut |d, make| {
                        make(&mut slab);
                        let r = d * plane..(d + 1) * plane;
                        let out = p0[r.clone()]
                            .iter_mut()
                            .zip(&mut p1[r.clone()])
                            .zip(&mut p2[r]);
                        for (((a, b), c), v) in out.zip(&slab) {
                            (*a, *b, *c) = (v[0] as f32, v[1] as f32, v[2] as f32);
                        }
                    });
                    this.p3_pool.put(slab);
                });
        } else {
            g.par_chunks_mut(plane * chunk)
                .enumerate()
                .for_each(|(c, part)| {
                    let mut slab = this.p3_pool.take(Vec::new);
                    slab.resize(plane, [0.0; 3]);
                    task(c * chunk, part.len() / plane, &mut |d, make| {
                        make(&mut slab);
                        for (g, v) in part[d * plane..(d + 1) * plane].iter_mut().zip(&slab) {
                            *g = v.map(|v| v as f32);
                        }
                    });
                    this.p3_pool.put(slab);
                });
        }
        self.counters.term_secs[0] += t0.elapsed().as_secs_f64();
        crate::prof::add(2, pt);
        let pt = crate::prof::start();
        // step 6: the smoothing, sigma = sqrt(2 a / pi) nodes
        if smoothed {
            let sigma = (2.0 * averages as f64 / std::f64::consts::PI).sqrt();
            let kern = gaussian_kernel(sigma);
            let gd = [nz, ny, nx];
            // each component smoothed along the slowest axis, then the middle one, then the fastest, and all
            // back in one pass (FREE: the same values as one component at a time)
            for c in [&mut c0, &mut c1, &mut c2] {
                convolve_slowest_swapped(c, gd, &kern, &mut t);
                convolve_slowest_swapped(&t, [gd[0], gd[2], gd[1]], &kern, c);
                convolve_axis_into(c, gd, &kern, 0, &mut t);
                std::mem::swap(c, &mut t);
            }
            g.par_chunks_mut(plane)
                .zip(c0.par_chunks(plane))
                .zip(c1.par_chunks(plane))
                .zip(c2.par_chunks(plane))
                .for_each(|(((g, a), b), c)| {
                    for (((v, &a), &b), &c) in g.iter_mut().zip(a).zip(b).zip(c) {
                        *v = [a, b, c];
                    }
                });
        }
        self.spool = [c0, c1, c2, t];
        crate::prof::add(3, pt);
        self.counters.gradient_calls += 1;
        self.counters.gradient_secs += t0.elapsed().as_secs_f64();
        g
    }

    /// The barrier's direction (§4.7 step 4: `-dE_J/dphi` over the up to eight parallelepipeds a node
    /// belongs to) of slab `x`, the slab after the one `b` was last at or a task's first (`start`).
    fn barrier_direction(
        &self,
        x: usize,
        start: bool,
        ring: &Ring<Plane>,
        k: f64,
        b: &mut DirectionBufs,
    ) {
        let [nx, ny, nz] = self.dims;
        let how = (self.originals(), [ny, nz], k);
        let at = ring.around(x, nx);
        if start {
            let before = at.prev.map(|cur| Slabs {
                prev: None,
                cur,
                next: Some(at.cur),
            });
            b.start(x, before, at, how);
        }
        let after = at.next.map(|cur| Slabs {
            prev: Some(at.cur),
            cur,
            next: None,
        });
        b.slab(x, at, after, how);
    }

    /// A gradient's buffer back for the next one.
    pub fn recycle(&mut self, g: Vec<D3>) {
        self.gpool = g;
    }

    /// Positions moved by `dt g + m` (`m` the momentum part), into `out`.
    pub fn moved(&self, g: &[D3], dt: f64, m: Option<&[D3]>, out: &mut Vec<P3>) {
        out.resize(self.pos.len(), [0.0; 3]);
        out.par_iter_mut()
            .enumerate()
            .with_min_len(4096)
            .for_each(|(i, o)| {
                let mut v = along(self.pos[i], g[i], dt as f32);
                if let Some(m) = m {
                    v = along(v, m[i], 1.0);
                }
                *o = v;
            });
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
        let wnl = Weights { l_ll: 0.0, ..*w };
        out.push((
            "energy at a trial step, positions computed where read, no likelihood".into(),
            ms(&mut || {
                self.energy_line(&g, 0.01, &wnl, Some(0.0));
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
