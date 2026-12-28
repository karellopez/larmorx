// SPDX-License-Identifier: Apache-2.0
//! The registration (spec §4.4 to §4.7): the energies, the gradient, the step search, the
//! descent with its switches, the folds and the schedule of levels.
//!
//! Design (FREE in the spec): positions in `f64`; every pass over the node grid runs on threads
//! over x-slabs, each slab's partial sums kept apart and added in slab order, so the result is the
//! same for any thread count (rule 5).

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

use rayon::prelude::*;

use crate::barrier::{BarrierRows, DirectionBufs, Originals, Plane, Row, Slabs, Start};
use crate::careg::forms::Forms;
use crate::careg::slopes::Slopes;
use crate::careg::terms::Extra;
use crate::gca::Atlas;
use crate::image::{Image, convolve_axis_into, convolve_slowest_swapped, gaussian_kernel};
use crate::likelihood::Nodes;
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
pub(crate) fn cross(a: P3, b: P3) -> P3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
#[inline(always)]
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
    /// The original parallelepipeds' volumes (`NaN`: the node has none).
    pub a1o: Vec<f64>,
    /// The nodes' mean volumes when the morph was made, where `-align`'s start has moved the ones above.
    pub(crate) area_start: Vec<f64>,
    pub a2o: Vec<f64>,
    /// The grid the morph was made with, and what the barrier measures against (from the two above).
    start: Start,
    originals: Originals,
    /// The same for the barrier's energy and the count of folds, where some nodes have no part in them.
    counted: Option<Originals>,
    /// The nodes' validity where a morph was given: 0, [`AREA_INVALID`] or [`PLACE_INVALID`] (empty: every
    /// node valid).
    pub(crate) invalid: Vec<u8>,
    pub label: Vec<u16>,
    pub class: Vec<u32>,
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
}

/// The x-slabs per task of the passes that keep neighbour slabs (at least four tasks per thread
/// for the balance, 2 to 8 slabs; the results do not depend on it).
fn slab_chunk(nx: usize) -> usize {
    (nx / (4 * rayon::current_num_threads()).max(1)).clamp(2, 8)
}

/// Buffers kept between calls (FREE: no fresh allocation, and so no page faults or filling, per
/// call): each task takes a set and gives it back. Every buffer is written before it is read.
struct Pool<T>(std::sync::Mutex<Vec<T>>);

impl<T> Default for Pool<T> {
    fn default() -> Self {
        Pool(std::sync::Mutex::new(Vec::new()))
    }
}

impl<T> Pool<T> {
    fn take(&self, make: impl FnOnce() -> T) -> T {
        let kept = self.0.lock().ok().and_then(|mut v| v.pop());
        kept.unwrap_or_else(make)
    }

    fn put(&self, t: T) {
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
    /// At slab `x` of `nx`, the slab before it (or the task's start) left behind: `fill(x, slab)` makes
    /// a slab's values.
    fn at(&mut self, x: usize, start: bool, nx: usize, fill: &impl Fn(usize, &mut T)) {
        if start {
            if x > 0 {
                fill(x - 1, &mut self.0[0]);
            }
            fill(x, &mut self.0[1]);
        } else {
            self.0.rotate_left(1);
        }
        if x + 1 < nx {
            fill(x + 1, &mut self.0[2]);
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
    fn around<'a>(&'a self, start: &'a Start, x: usize, nx: usize) -> Slabs<'a> {
        let [prev, _, next] = self.slabs(x, nx);
        Slabs {
            start,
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
pub(crate) fn is_negative(a1: f64, a2: f64, o1: f64, o2: f64) -> bool {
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
fn total(w: &Weights, e: &Energy) -> f64 {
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
            start: Start::of(&pos, dims),
            originals: Originals::default(),
            counted: None,
            invalid: Vec::new(),
            orig: pos.clone(),
            pos,
            a1o: vec![f64::NAN; n],
            area_start: Vec::new(),
            a2o: vec![f64::NAN; n],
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
        };
        r.skip = r.zero_neighbourhoods();
        r.list_likelihood();
        r.original_volumes();
        r
    }

    fn list_likelihood(&mut self) {
        let plane = self.dims[1] * self.dims[2];
        self.likelihood = Nodes::new(plane, &self.skip, &self.label, &self.class, &self.gauss);
    }

    /// Other labels and classes for the nodes, and the classes' Gaussians.
    pub(crate) fn relabel(&mut self, label: Vec<u16>, class: Vec<u32>, gauss: Gaussians) {
        (self.label, self.class, self.gauss) = (label, class, gauss);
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

    /// The nodes' present positions as those they started from, the barrier's original volumes made anew at them
    /// (`-align`'s new start alone does this, §4.13).
    pub(crate) fn start_here(&mut self) {
        if self.area_start.is_empty() {
            let both = self.a1o.iter().zip(&self.a2o);
            self.area_start = both
                .map(|(&a, &b)| crate::careg::terms::mean_volume(a, b))
                .collect();
        }
        self.reset_metric();
        self.start = Start::of(&self.orig, self.dims);
        self.original_volumes();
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
        self.originals = Originals::new(&self.start, &self.orig, self.dims, &self.a1o, &self.a2o);
    }

    /// The registration of a morph that was given: where its nodes started, the volumes the barrier measures
    /// against (one for every parallelepiped, or `None`: those of the nodes' starts) and the nodes that are
    /// not valid. An area-invalid node has no part in the barrier's energy nor in the count of folds; it moves,
    /// and its parallelepipeds push their other corners. One without a place has no part in anything.
    pub(crate) fn given(&mut self, orig: Vec<P3>, volume: Option<f64>, invalid: Vec<u8>) {
        let [_, ny, nz] = self.dims;
        self.start = Start::of(&orig, self.dims);
        self.orig = orig;
        self.invalid = invalid;
        self.original_volumes();
        let placed = |i: usize| self.invalid[i] != PLACE_INVALID;
        for i in 0..self.pos.len() {
            let (x, y, z) = (i / (ny * nz), (i / nz) % ny, i % nz);
            // (a node has a volume where its three neighbours that way exist: all four must have a place)
            let volume_of = |own: f64, back: bool| {
                let to = |a: usize| {
                    let mut q = [x, y, z];
                    q[a] = if back { q[a] - 1 } else { q[a] + 1 };
                    self.idx(q[0], q[1], q[2])
                };
                if own.is_nan() || !(placed(i) && (0..3).all(|a| placed(to(a)))) {
                    f64::NAN
                } else {
                    volume.unwrap_or(own)
                }
            };
            let both = (volume_of(self.a1o[i], false), volume_of(self.a2o[i], true));
            (self.a1o[i], self.a2o[i]) = both;
        }
        self.originals = Originals::per_node(nz, &self.a1o, &self.a2o);
        let less = |o: &[f64]| -> Vec<f64> {
            let of = |(&v, &k): (&f64, &u8)| if k == 0 { v } else { f64::NAN };
            o.iter().zip(&self.invalid).map(of).collect()
        };
        self.counted = Some(Originals::per_node(nz, &less(&self.a1o), &less(&self.a2o)));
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

    /// The barrier's table from the original volumes as they stand, whatever the grid.
    #[cfg(test)]
    pub(crate) fn originals_per_node(&mut self) {
        self.originals = Originals::per_node(self.dims[2], &self.a1o, &self.a2o);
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
        let fill = |x: usize, f: &mut Fields| {
            let r = x * plane..(x + 1) * plane;
            f.line(&this.pos[r.clone()], &this.orig[r.clone()], &g[r]);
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
        known: Option<(f64, usize)>,
    ) -> Energy {
        self.energy_by(Src::Pos(p), w, smooth, known)
    }

    /// The energy at positions `p` where all of it is `known` but the smoothness sum's last bits (the step
    /// search's energy there took them from the line's sums): the same value as [`Reg::energy`].
    pub(crate) fn energy_smoothness(&mut self, p: &[P3], w: &Weights, known: Energy) -> Energy {
        if w.l_smoothness == 0.0 {
            return known;
        }
        let only = Weights {
            l_ll: 0.0,
            extra: Extra::default(),
            ..*w
        };
        let e = self.energy_by(
            Src::Pos(p),
            &only,
            None,
            Some((known.jacobian, known.negative)),
        );
        let mut e = Energy {
            ll: known.ll,
            extra: known.extra,
            ..e
        };
        e.total = total(w, &e);
        e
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
        known: Option<(f64, usize)>,
    ) -> Energy {
        let t0 = Instant::now();
        let [nx, ny, nz] = self.dims;
        let plane = ny * nz;
        let do_smooth = w.l_smoothness != 0.0 && smooth.is_none();
        let this = &*self;
        // chunks of x-slabs on threads, each with its ring of three slabs' positions
        let chunk = slab_chunk(nx);
        let (barrier, pos) = (known.is_none(), &this.pos);
        let fill = |x: usize, out: &mut Plane| {
            let r = x * plane..(x + 1) * plane;
            let (p, line) = match src {
                Src::Pos(p) => (&p[r], None),
                Src::Line { g, dt } => (&pos[r.clone()], Some((&g[r], dt))),
            };
            out.fill(&this.start, x, nz, p, line);
        };
        let fill_fields = |x: usize, f: &mut Fields| {
            let Src::Pos(p) = src else {
                panic!("positions for the smoothness sum");
            };
            let r = x * plane..(x + 1) * plane;
            f.displacements(&p[r.clone()], &this.orig[r]);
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
                        ring.around(&this.start, x, nx)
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
        if let Some((jac, neg)) = known {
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
        let table = self.counted.as_ref().unwrap_or(&self.originals);
        table.row(x, y, [self.dims[1], self.dims[2]])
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
        let fill = |x: usize, out: &mut Plane| {
            let r = x * plane..(x + 1) * plane;
            let line = line.map(|(g, dt)| (&g[r.clone()], dt));
            out.fill(&self.start, x, nz, &p[r], line);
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
                        let slabs = ring.around(&self.start, x, nx);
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

    /// The RMS of an energy: `sqrt(E / nodes)`.
    pub fn rms(&self, e: &Energy) -> f64 {
        (e.total / self.pos.len() as f64).sqrt()
    }

    /// The descent's direction (§4.7 steps 1 to 7) at the current positions: the terms, each
    /// node's length limited, the whole smoothed with `averages`.
    pub fn gradient(&mut self, w: &Weights, averages: i32) -> Vec<D3> {
        let mut g = self.gradient_inside(w, averages);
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
        g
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
            self.label_energy = lt.compute(
                self,
                &atlas,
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
        let further = (w.extra.any()
            || this.several()
            || !(this.drawn_to.is_empty() && this.pulled.is_empty()))
        .then(|| this.extra_direction(w));
        let fill = |x: usize, q: &mut Plane| {
            let p = &this.pos[x * plane..(x + 1) * plane];
            q.fill(&this.start, x, nz, p, None);
        };
        let fill_fields = |x: usize, f: &mut Fields| {
            let r = x * plane..(x + 1) * plane;
            f.displacements(&this.pos[r.clone()], &this.orig[r]);
        };
        // slabs `x0 ..` of a task, each made in `slab(d)`'s memory and handed to `done(d)` (`d` from 0)
        let task = |x0: usize, slabs: usize, out: &mut dyn FnMut(usize, MakeSlab)| {
            let mut b = this.slab_pool.take(SlabBufs::default);
            let mut ring = this.ring_pool.take(Ring::default);
            let mut fields = this.fields_pool.take(Ring::default);
            let mut direction = this.direction_pool.take(DirectionBufs::default);
            for d in 0..slabs {
                let x = x0 + d;
                out(d, &mut |slab: &mut [P3]| {
                    slab.fill([0.0; 3]);
                    // the label term's part first (§4.7 step 1)
                    if labelled {
                        this.label_term.add_to(x * plane, slab);
                    }
                    // the likelihood's part (§4.7 step 2), where it has one
                    if w.l_ll != 0.0 && !this.several() {
                        let pos = &this.pos[x * plane..(x + 1) * plane];
                        let images = [this.image, &this.blurred];
                        this.likelihood.direction(x, images, pos, w.l_ll, slab);
                    }
                    if let Some(all) = &further {
                        for (g, v) in slab.iter_mut().zip(&all[x * plane..]) {
                            for a in 0..3 {
                                g[a] += v[a];
                            }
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
        let how = (&self.originals, [ny, nz], k);
        let at = ring.around(&self.start, x, nx);
        if start {
            let before = at.prev.map(|cur| Slabs {
                prev: None,
                cur,
                next: Some(at.cur),
                ..at
            });
            b.start(x, before, at, how);
        }
        let after = at.next.map(|cur| Slabs {
            prev: Some(at.cur),
            cur,
            next: None,
            ..at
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
        for (stage, name) in [
            (0, "pass: the barrier's arguments alone (volumes, kinds)"),
            (1, "pass: the barrier's arguments and their exponentials"),
            (
                2,
                "pass: the barrier whole (arguments, exponentials, log1p)",
            ),
        ] {
            out.push((
                name.into(),
                ms(&mut || {
                    let s: f64 = (0..nx)
                        .into_par_iter()
                        .map_init(
                            || (vec![0.0f64; 2 * ny * nz], vec![0u8; 2 * ny * nz]),
                            |(eb, kind), x| {
                                let mut s = 0.0;
                                for y in 0..ny {
                                    for z in 0..nz {
                                        let i = this.idx(x, y, z);
                                        let (a1, a2) = this.node_volumes(pp, x, y, z);
                                        let j = 2 * (y * nz + z);
                                        (eb[j], kind[j]) = barrier_arg(a1, this.a1o[i], k, 0.0);
                                        (eb[j + 1], kind[j + 1]) =
                                            barrier_arg(a2, this.a2o[i], k, 200.0);
                                    }
                                }
                                if stage >= 1 {
                                    larmorx_core::math::exp_in_place(eb);
                                }
                                for (&v, &c) in eb.iter().zip(kind.iter()) {
                                    if c == BARRIER_EXP {
                                        s += if stage >= 2 {
                                            larmorx_core::math::log1p(v)
                                        } else {
                                            v
                                        };
                                    }
                                }
                                s
                            },
                        )
                        .sum();
                    std::hint::black_box(s);
                }),
            ));
        }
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
