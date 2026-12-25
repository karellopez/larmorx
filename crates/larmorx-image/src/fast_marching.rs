// SPDX-License-Identifier: Apache-2.0
//! Fast marching with a speed image and, if asked, topology checks: ITK v5.4.5's
//! `FastMarchingImageFilterBase` and `FastMarchingExtensionImageFilterBase`
//! (`Modules/Filtering/FastMarching/include/itkFastMarching{Base,ImageFilterBase,`
//! `ExtensionImageFilterBase}.hxx`, `itkFastMarchingThresholdStoppingCriterion.h`) and ANTs
//! v2.6.5's own `FMarchingImageFilter` (`Temporary/antsFastMarchingImageFilter.hxx`).
//!
//! A front starts at the *trial* voxels and moves with each voxel's speed; the *alive* voxels are
//! behind it already. The voxel with the smallest arrival time is taken from a heap, becomes
//! alive, and its neighbours' times are computed again from their alive neighbours. The heap is
//! libstdc++'s `std::priority_queue` with `std::greater`, move for move: among voxels of the same
//! time its order decides which neighbours are alive when a time is computed.
//!
//! The two filters differ ([`Marching`]) in what stops them, in the value of a voxel the topology
//! check refuses, in a speed of 0 and at the image's border.
//!
//! # Defects (D13)
//!
//! With [`Marching::Itk`] and `fix`:
//! - **ITK-160**: `UpdateNeighbors` moves to a neighbour along an axis only from a voxel that is on
//!   neither end of that axis, so a front never leaves a voxel of the image's border along the
//!   axis it ends: corrected, every neighbour inside the image is updated.
//! - **ITK-161**: `NoHandles` compares the connected components on the two sides of a voxel, but
//!   the components are those of the alive voxels given at the start (not of the trial ones), and
//!   a voxel that becomes alive never joins one. All later voxels have component 0, so two
//!   separate fronts are taken for one and never merge: the check is nearly the strict one.
//!   Corrected, trial voxels have their components and every voxel joins its alive neighbours'.

// The loops over the axes index several arrays of one entry an axis.
#![allow(clippy::needless_range_loop)]

use crate::FilterError;
use crate::itk_math::almost_equal_f64;
use crate::volume::strides;

/// A heap's element: the arrival time and the voxel (its linear index).
#[derive(Clone, Copy, Debug)]
struct Node {
    value: f32,
    voxel: u32,
}

/// `std::priority_queue<Node, std::vector<Node>, std::greater<Node>>` as libstdc++ moves its
/// elements (`push_heap`, `pop_heap`).
#[derive(Default)]
struct MinHeap {
    c: Vec<Node>,
}

impl MinHeap {
    /// `__push_heap`: `node` rises from `hole`.
    fn rise(&mut self, mut hole: usize, node: Node) {
        while hole > 0 {
            let parent = (hole - 1) / 2;
            if self.c[parent].value > node.value {
                self.c[hole] = self.c[parent];
                hole = parent;
            } else {
                break;
            }
        }
        self.c[hole] = node;
    }

    fn push(&mut self, node: Node) {
        self.c.push(node);
        self.rise(self.c.len() - 1, node);
    }

    /// The smallest element, taken out (`__adjust_heap` puts the last one in the root's place).
    fn pop(&mut self) -> Option<Node> {
        let top = *self.c.first()?;
        let last = self.c.pop()?;
        let n = self.c.len();
        if n > 0 {
            let (mut hole, mut child) = (0, 0);
            while child < (n - 1) / 2 {
                child = 2 * (child + 1);
                if self.c[child].value > self.c[child - 1].value {
                    child -= 1;
                }
                self.c[hole] = self.c[child];
                hole = child;
            }
            if n & 1 == 0 && child == (n - 2) / 2 {
                child = 2 * child + 1;
                self.c[hole] = self.c[child];
                hole = child;
            }
            self.rise(hole, last);
        }
        Some(top)
    }
}

/// What a voxel is to the front. The numbers are both filters' label images'.
const FAR: u8 = 0;
const ALIVE: u8 = 1;
const TRIAL: u8 = 2;
const INITIAL_TRIAL: u8 = 3;
/// ITK's `Forbidden` is 4 and its `Topology` 5; ANTs' own filter has no forbidden voxels and
/// calls refused ones 4. Written nowhere by ITK's.
const TOPOLOGY: u8 = 4;

/// Which filter's rules hold.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Marching {
    /// ITK's `FastMarchingImageFilterBase`; `fix` corrects ITK-160 and ITK-161.
    Itk { fix: bool },
    /// ANTs' `FMarchingImageFilter`.
    Ants,
}

/// `FastMarchingTraitsEnums::TopologyCheck`: what the front may do to the topology of the region
/// behind it (2D and 3D images).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TopologyCheck {
    Nothing,
    /// Separate regions of the front never merge, and no handle is made.
    Strict,
    /// Separate regions may merge.
    NoHandles,
}

/// The front's state on one grid; [`Front::run`] starts it anew for each set of points.
pub struct Front<'a> {
    size: [usize; MAX],
    stride: [usize; MAX],
    /// `1 / spacing²` along each axis.
    factor: [f64; MAX],
    d: usize,
    speed: &'a [f32],
    rules: Marching,
    check: TopologyCheck,
    /// The arrival times ([`Front::unreached`] where the front did not come).
    pub time: Vec<f32>,
    /// The label image.
    pub label: Vec<u8>,
    /// `NoHandles`: the component each voxel belongs to (0: none), an index into `parent`.
    component: Vec<u32>,
    parent: Vec<u32>,
    /// The voxels whose label changed since the last start, each once.
    pub touched: Vec<u32>,
    heap: MinHeap,
    /// The extension's values, one per voxel, with [`Front::extending`].
    pub extension: Option<Vec<f32>>,
    /// Whether ITK-160 or ITK-161 changed (or would have changed) what the front did.
    pub border: bool,
    pub components: bool,
}

const MAX: usize = 4;

/// The alive neighbour with the smallest time along one axis.
#[derive(Clone, Copy)]
struct Used {
    value: f32,
    voxel: usize,
    axis: usize,
}

impl<'a> Front<'a> {
    /// A front on an image of `size` and `spacing` (2 to 4 axes) with the speed `speed`.
    pub fn new(
        size: &[usize],
        spacing: &[f64],
        speed: &'a [f32],
        rules: Marching,
        check: TopologyCheck,
    ) -> Result<Self, FilterError> {
        let d = size.len();
        let n: usize = size.iter().product();
        if !(1..=MAX).contains(&d) || spacing.len() != d {
            return Err(FilterError::invalid(
                "a front needs an image of 1 to 4 axes",
            ));
        }
        if speed.len() != n {
            return Err(FilterError::SizeMismatch {
                what: "speed",
                actual: speed.len(),
                expected: n,
            });
        }
        if n > u32::MAX as usize {
            return Err(FilterError::invalid("an image of more than 2^32 voxels"));
        }
        // `FastMarchingImageFilterBase` warns and goes on without a check in other dimensions.
        let check = if d == 2 || d == 3 {
            check
        } else {
            TopologyCheck::Nothing
        };
        let mut front = Front {
            size: [1; MAX],
            stride: [0; MAX],
            factor: [1.0; MAX],
            d,
            speed,
            rules,
            check,
            time: Vec::new(),
            label: vec![FAR; n],
            component: Vec::new(),
            parent: vec![0],
            touched: Vec::new(),
            heap: MinHeap::default(),
            extension: None,
            border: false,
            components: false,
        };
        front.time = vec![front.unreached(); n];
        if check == TopologyCheck::NoHandles {
            front.component = vec![0; n];
        }
        front.size[..d].copy_from_slice(size);
        front.stride[..d].copy_from_slice(&strides(size));
        for (f, &s) in front.factor.iter_mut().zip(spacing) {
            let inverse = 1.0 / s;
            *f = inverse * inverse;
        }
        Ok(front)
    }

    /// Carries `values` along with the front (`FastMarchingExtensionImageFilterBase`, one
    /// auxiliary value): a voxel's value is the mean of its alive neighbours' (the ones its time
    /// comes from), weighted by the differences of the times.
    pub fn extending(mut self, values: Vec<f32>) -> Self {
        assert_eq!(values.len(), self.time.len(), "voxel count mismatch");
        self.extension = Some(values);
        self
    }

    /// `m_LargeValue`: the time of a voxel the front has not reached.
    pub fn unreached(&self) -> f32 {
        match self.rules {
            Marching::Itk { .. } => f32::MAX,
            Marching::Ants => (f64::from(f32::MAX) / 2.0) as f32,
        }
    }

    fn position(&self, voxel: usize) -> [usize; MAX] {
        let mut p = [0; MAX];
        let mut rest = voxel;
        for a in (0..self.d).rev() {
            p[a] = rest / self.stride[a];
            rest %= self.stride[a];
        }
        p
    }

    fn mark(&mut self, voxel: usize, label: u8) {
        if self.label[voxel] == FAR {
            self.touched.push(voxel as u32);
        }
        self.label[voxel] = label;
    }

    /// The component `c` belongs to now (0 stays 0).
    fn root(&mut self, mut c: u32) -> u32 {
        while self.parent[c as usize] != c {
            let up = self.parent[self.parent[c as usize] as usize];
            self.parent[c as usize] = up;
            c = up;
        }
        c
    }

    /// Joins two components (0: none) and returns the one that remains.
    fn join(&mut self, a: u32, b: u32) -> u32 {
        let (a, b) = (self.root(a), self.root(b));
        if a == 0 || b == 0 {
            return a.max(b);
        }
        self.parent[a.max(b) as usize] = a.min(b);
        a.min(b)
    }

    /// The connected components (through faces) of the marked voxels `points`.
    fn label_components(&mut self, points: &[u32], alive_only: bool) {
        for &p in points {
            let p = p as usize;
            let c = self.parent.len() as u32;
            self.parent.push(c);
            let at = self.position(p);
            let mut own = c;
            for a in 0..self.d {
                for up in [false, true] {
                    let Some(q) = self.beside(p, &at, a, up) else {
                        continue;
                    };
                    let inside =
                        self.label[q] == ALIVE || (!alive_only && self.label[q] == INITIAL_TRIAL);
                    if inside && self.component[q] != 0 {
                        own = self.join(own, self.component[q]);
                    }
                }
            }
            self.component[p] = own;
        }
    }

    /// The neighbour of `voxel` (at `at`) one step up or down along `axis`, inside the image.
    #[inline]
    fn beside(&self, voxel: usize, at: &[usize; MAX], axis: usize, up: bool) -> Option<usize> {
        if up {
            (at[axis] + 1 < self.size[axis]).then(|| voxel + self.stride[axis])
        } else {
            (at[axis] > 0).then(|| voxel - self.stride[axis])
        }
    }

    /// Runs the front from the start: `alive` and `trial` (voxels, each inside the image, in the
    /// order they are given to the filter) have the time 0. It ends when no voxel is left, or at
    /// the first whose time reaches `stop` (ITK) or exceeds it (ANTs).
    pub fn run(&mut self, alive: &[u32], trial: &[u32], stop: f32) -> Result<(), FilterError> {
        let unreached = self.unreached();
        for &v in &self.touched {
            self.time[v as usize] = unreached;
            self.label[v as usize] = FAR;
            if !self.component.is_empty() {
                self.component[v as usize] = 0;
            }
        }
        self.touched.clear();
        self.parent.truncate(1);
        self.heap.c.clear();
        for &v in alive {
            self.mark(v as usize, ALIVE);
            self.time[v as usize] = 0.0;
        }
        let handles = self.check == TopologyCheck::NoHandles;
        let corrected = self.rules == Marching::Itk { fix: true };
        if handles {
            self.label_components(alive, true);
        }
        for &v in trial {
            self.mark(v as usize, INITIAL_TRIAL);
            self.time[v as usize] = 0.0;
            self.heap.push(Node {
                value: 0.0,
                voxel: v,
            });
        }
        if handles && corrected {
            self.label_components(trial, false);
        }
        while let Some(node) = self.heap.pop() {
            let voxel = node.voxel as usize;
            let now = self.time[voxel];
            match self.rules {
                Marching::Itk { .. } => {
                    if now != node.value || self.label[voxel] == ALIVE {
                        continue;
                    }
                    if node.value >= stop {
                        break;
                    }
                    if !self.may_join(voxel, f32::MAX, f32::MAX) {
                        continue;
                    }
                }
                Marching::Ants => {
                    if !almost_equal_f64(f64::from(node.value), f64::from(now))
                        || self.label[voxel] == ALIVE
                    {
                        continue;
                    }
                    if !self.may_join(voxel, -0.000_000_01, -0.0001) {
                        continue;
                    }
                    if now > stop {
                        break;
                    }
                }
            }
            self.label[voxel] = ALIVE;
            let at = self.position(voxel);
            if handles {
                self.enter_component(voxel, &at);
            }
            self.update_neighbours(voxel, &at)?;
        }
        Ok(())
    }

    /// Gives `voxel`, alive now, its component: ANTs takes the first one found in the `3^D`
    /// neighbourhood; ITK leaves it without one (ITK-161), corrected: all its alive neighbours'.
    fn enter_component(&mut self, voxel: usize, at: &[usize; MAX]) {
        match self.rules {
            Marching::Ants => {
                let count = 3usize.pow(self.d as u32);
                let found = (0..count)
                    .filter(|&n| n != count / 2)
                    .map(|n| self.component[self.clamped(at, n)])
                    .find(|&c| c > 0);
                if let Some(c) = found {
                    self.component[voxel] = c;
                }
            }
            Marching::Itk { fix: true } => {
                let mut own = self.component[voxel];
                for a in 0..self.d {
                    for up in [false, true] {
                        if let Some(q) = self.beside(voxel, at, a, up)
                            && self.label[q] == ALIVE
                        {
                            own = self.join(own, self.component[q]);
                        }
                    }
                }
                self.component[voxel] = own;
            }
            Marching::Itk { fix: false } => {}
        }
    }

    /// `UpdateNeighbors`.
    fn update_neighbours(&mut self, voxel: usize, at: &[usize; MAX]) -> Result<(), FilterError> {
        for a in 0..self.d {
            let inside = at[a] > 0 && at[a] + 1 < self.size[a];
            for up in [false, true] {
                let beside = self.beside(voxel, at, a, up);
                let neighbour = match self.rules {
                    Marching::Itk { fix } => {
                        let Some(q) = beside else { continue };
                        if !inside {
                            // ITK-160: ITK stays on the voxel itself.
                            if self.label[q] == FAR || self.label[q] == TRIAL {
                                self.border = true;
                            }
                            if !fix {
                                continue;
                            }
                        }
                        q
                    }
                    // Beyond the upper end the index stays where the step down put it.
                    Marching::Ants => match beside {
                        Some(q) => q,
                        None if up && at[a] > 0 => voxel - self.stride[a],
                        None => continue,
                    },
                };
                if matches!(self.label[neighbour], ALIVE | INITIAL_TRIAL) {
                    continue;
                }
                self.update(neighbour)?;
            }
        }
        Ok(())
    }

    /// `UpdateValue`: the time (and the extension's value) of `voxel` from its alive neighbours.
    fn update(&mut self, voxel: usize) -> Result<(), FilterError> {
        let at = self.position(voxel);
        let unreached = self.unreached();
        let mut used = [Used {
            value: unreached,
            voxel,
            axis: 0,
        }; MAX];
        // The smallest of the two neighbours along each axis, sorted: `std::sort` of fewer than 16
        // elements is an insertion sort that keeps the order of equal ones.
        for a in 0..self.d {
            let mut best = Used {
                value: unreached,
                voxel,
                axis: a,
            };
            for up in [false, true] {
                if let Some(q) = self.beside(voxel, &at, a, up)
                    && self.label[q] == ALIVE
                    && best.value > self.time[q]
                {
                    best.value = self.time[q];
                    best.voxel = q;
                }
            }
            let mut place = a;
            while place > 0 && best.value < used[place - 1].value {
                used[place] = used[place - 1];
                place -= 1;
            }
            used[place] = best;
        }
        let used = &used[..self.d];
        let time = self.solve(f64::from(self.speed[voxel]), used)? as f32;
        if time < unreached {
            self.time[voxel] = time;
            self.mark(voxel, TRIAL);
            self.heap.push(Node {
                value: time,
                voxel: voxel as u32,
            });
            if let Some(values) = &mut self.extension {
                let (mut sum, mut weights) = (0.0f64, 0.0f64);
                for u in used {
                    if time < u.value {
                        break;
                    }
                    sum += f64::from(values[u.voxel] * (time - u.value));
                    weights += f64::from(time - u.value);
                }
                values[voxel] = if weights > f64::EPSILON {
                    (sum / weights) as f32
                } else {
                    0.0
                };
            }
        }
        Ok(())
    }

    /// `Solve`: the larger root of `Σ ((t − tᵢ) / spacingᵢ)² = 1 / speed²` over the neighbours
    /// the front comes from.
    fn solve(&self, speed: f64, used: &[Used]) -> Result<f64, FilterError> {
        let (mut aa, mut bb) = (0.0f64, 0.0f64);
        let square = |v: f64| v * v;
        let (mut cc, mut solution, least) = match self.rules {
            Marching::Itk { .. } => {
                let cc = if almost_equal_f64(speed, 0.0) {
                    -square(1.0 / (speed + f64::EPSILON))
                } else {
                    -square(1.0 / speed)
                };
                (cc, f64::MAX, f64::EPSILON)
            }
            Marching::Ants => (-square(1.0 / speed), f64::from(self.unreached()), 0.0),
        };
        for u in used {
            let value = f64::from(u.value);
            // `if (solution >= value)`, a NaN solution ends the loop.
            if solution < value || solution.is_nan() {
                break;
            }
            let factor = self.factor[u.axis];
            aa += factor;
            bb += value * factor;
            cc += square(value) * factor;
            let discriminant = square(bb) - aa * cc;
            if discriminant < least {
                return Err(FilterError::invalid(
                    "Discriminant of quadratic equation is negative",
                ));
            }
            solution = (discriminant.sqrt() + bb) / aa;
        }
        Ok(solution)
    }

    /// The voxel at place `n` of the `3^D` neighbourhood of the voxel at `at`; a place outside the
    /// image is the nearest voxel inside (`ZeroFluxNeumannBoundaryCondition`).
    fn clamped(&self, at: &[usize; MAX], mut n: usize) -> usize {
        let mut voxel = 0;
        for a in 0..self.d {
            let step = n % 3;
            n /= 3;
            let c = (at[a] + step).saturating_sub(1).min(self.size[a] - 1);
            voxel += c * self.stride[a];
        }
        voxel
    }

    /// `CheckTopology`: whether `voxel` may become alive. A refused one gets the time `refused`,
    /// or `handle` where it would make a handle.
    fn may_join(&mut self, voxel: usize, refused: f32, handle: f32) -> bool {
        if self.check == TopologyCheck::Nothing {
            return true;
        }
        let at = self.position(voxel);
        let mut alive = [false; 27];
        let places = 3usize.pow(self.d as u32);
        for (n, a) in alive.iter_mut().enumerate().take(places) {
            *a = self.label[self.clamped(&at, n)] == ALIVE;
        }
        let ill = if self.d == 2 {
            !well_composed_2d(&alive)
        } else {
            !well_composed_3d(&alive)
        };
        // Whether the voxel lies between two alive ones along an axis, and has no other alive
        // neighbour through a face.
        let centre = places / 2;
        let (mut faces, mut between) = (0, 0);
        let mut first = None;
        for a in 0..self.d {
            let step = 3usize.pow(a as u32);
            let (next, previous) = (alive[centre + step], alive[centre - step]);
            faces += usize::from(next) + usize::from(previous);
            if next && previous {
                between += 1;
                first = first.or(Some(step));
            }
        }
        let strict = between > 0 && faces == 2 * between;
        let fails = match self.check {
            TopologyCheck::Strict => (ill || strict).then_some(refused),
            _ if ill => Some(refused),
            _ if strict => {
                let step = first.expect("a voxel between two alive ones");
                let next = self.component[self.clamped(&at, centre + step)];
                let previous = self.component[self.clamped(&at, centre - step)];
                if self.rules == (Marching::Itk { fix: false }) && next == 0 && previous == 0 {
                    self.components = true;
                }
                if self.root(next) == self.root(previous) {
                    Some(handle)
                } else {
                    if self.rules == (Marching::Itk { fix: true }) {
                        self.components = true;
                    }
                    self.merge(next, previous);
                    None
                }
            }
            _ => None,
        };
        if let Some(time) = fails {
            self.time[voxel] = time;
            self.mark(voxel, TOPOLOGY);
            return false;
        }
        true
    }

    /// Every voxel of the component with the larger number gets the smaller one. The smaller one is
    /// 0 where a side has none: its voxels lose theirs.
    fn merge(&mut self, a: u32, b: u32) {
        let (a, b) = (self.root(a), self.root(b));
        self.parent[a.max(b) as usize] = a.min(b);
    }
}

/// The 90-degree rotations and the reflections of a `3 × 3` neighbourhood.
const ROTATIONS: [[usize; 9]; 4] = [
    [0, 1, 2, 3, 4, 5, 6, 7, 8],
    [2, 5, 8, 1, 4, 7, 0, 3, 6],
    [8, 7, 6, 5, 4, 3, 2, 1, 0],
    [6, 3, 0, 7, 4, 1, 8, 5, 2],
];
const REFLECTIONS: [[usize; 9]; 2] = [[6, 7, 8, 3, 4, 5, 0, 1, 2], [2, 1, 0, 5, 4, 3, 8, 7, 6]];

/// `IsChangeWellComposed2D`: the region stays free of critical configurations when the centre
/// joins it.
fn well_composed_2d(alive: &[bool; 27]) -> bool {
    // `true` outside the region; the centre as after the change.
    let outside = |places: &[usize; 9]| places.map(|p| if p == 4 { alive[4] } else { !alive[p] });
    let c1 = |n: &[bool; 9]| !n[0] && n[1] && n[3] && !n[4] && !n[8];
    let c2 = |n: &[bool; 9]| !n[0] && n[1] && n[3] && !n[4] && n[8] && (n[5] || n[7]);
    let c3 = |n: &[bool; 9]| !n[0] && n[1] && n[3] && !n[4] && !n[5] && n[6] && !n[7] && n[8];
    let c4 = |n: &[bool; 9]| !n[0] && n[1] && n[3] && !n[4] && !n[5] && !n[6] && !n[7] && n[8];
    ROTATIONS
        .iter()
        .map(outside)
        .all(|n| !(c1(&n) || c2(&n) || c3(&n) || c4(&n)))
        && REFLECTIONS.iter().map(outside).all(|n| !(c3(&n) || c4(&n)))
}

const C1: [[usize; 4]; 12] = [
    [1, 13, 4, 10],
    [9, 13, 10, 12],
    [3, 13, 4, 12],
    [4, 14, 5, 13],
    [12, 22, 13, 21],
    [13, 23, 14, 22],
    [4, 16, 7, 13],
    [13, 25, 16, 22],
    [10, 22, 13, 19],
    [12, 16, 13, 15],
    [13, 17, 14, 16],
    [10, 14, 11, 13],
];

/// `m_C2Indices`: the first of each four, the others shifted by 1, 3 and 4 places.
const C2: [[usize; 8]; 2] = [[0, 13, 1, 12, 3, 10, 4, 9], [9, 22, 10, 21, 12, 19, 13, 18]];

/// `IsChangeWellComposed3D`.
fn well_composed_3d(alive: &[bool; 27]) -> bool {
    let inside = |p: usize| if p == 13 { !alive[13] } else { alive[p] };
    let edges = C1.iter().all(|places| {
        let [a, b, c, d] = places.map(inside);
        !(a && b && !c && !d || !a && !b && c && d)
    });
    edges
        && C2.iter().all(|first| {
            [0, 1, 3, 4].iter().all(|shift| {
                let n = first.map(|p| inside(p + shift));
                // Two opposite corners alone in one state.
                !(0..4).any(|i| {
                    n[2 * i] == n[2 * i + 1] && (0..8).all(|j| j / 2 == i || n[j] != n[2 * i])
                })
            })
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn front<'a>(size: &[usize], speed: &'a [f32], rules: Marching, c: TopologyCheck) -> Front<'a> {
        Front::new(size, &vec![1.0; size.len()], speed, rules, c).unwrap()
    }

    #[test]
    fn the_heap_gives_the_smallest_first() {
        let mut h = MinHeap::default();
        let values = [5.0f32, 1.0, 4.0, 1.0, 9.0, 2.0, 6.0, 5.0, 3.0, 5.0];
        for (i, &value) in values.iter().enumerate() {
            h.push(Node {
                value,
                voxel: i as u32,
            });
        }
        let out: Vec<f32> = std::iter::from_fn(|| h.pop()).map(|n| n.value).collect();
        let mut sorted = values.to_vec();
        sorted.sort_by(f32::total_cmp);
        assert_eq!(out, sorted);
    }

    #[test]
    fn a_front_leaves_the_border_when_corrected() {
        let speed = [1.0f32; 25];
        let mut f = front(
            &[5, 5],
            &speed,
            Marching::Itk { fix: true },
            TopologyCheck::Nothing,
        );
        f.run(&[], &[0], 100.0).unwrap();
        assert_eq!((f.time[4], f.time[20]), (4.0, 4.0));
        assert!(f.border);
        // ITK-160: from the corner no neighbour is reached.
        let mut f = front(
            &[5, 5],
            &speed,
            Marching::Itk { fix: false },
            TopologyCheck::Nothing,
        );
        f.run(&[], &[0], 100.0).unwrap();
        assert!(f.time[1..].iter().all(|&t| t == f32::MAX) && f.border);
        let mut f = front(&[5, 5], &speed, Marching::Ants, TopologyCheck::Nothing);
        f.run(&[], &[0], 100.0).unwrap();
        assert_eq!(f.time[4], 4.0);
    }

    #[test]
    fn the_topology_checks_keep_regions_apart() {
        // Two seeds in a row of 9 voxels between walls: the strict check stops the fronts before
        // they meet, `NoHandles` lets two components merge once.
        let size = [11, 5];
        let mut speed = [0.0f32; 55];
        speed[22 + 1..22 + 10].fill(1.0);
        let seeds = [22 + 1, 22 + 9];
        let alive = |rules, check| {
            let mut f = front(&size, &speed, rules, check);
            f.run(&[], &seeds, 1000.0).unwrap();
            (23..32).filter(|&v| f.label[v] == ALIVE).count()
        };
        let fixed = Marching::Itk { fix: true };
        assert_eq!(alive(fixed, TopologyCheck::Nothing), 9);
        assert_eq!(alive(fixed, TopologyCheck::Strict), 8);
        assert_eq!(alive(fixed, TopologyCheck::NoHandles), 9);
        // ITK-161: no component, so no merging.
        assert_eq!(
            alive(Marching::Itk { fix: false }, TopologyCheck::NoHandles),
            8
        );
    }

    #[test]
    fn a_front_starts_again_from_nothing() {
        let speed = [1.0f32; 27];
        let mut f = front(&[3, 3, 3], &speed, Marching::Ants, TopologyCheck::Strict);
        f.run(&[], &[13], 0.5).unwrap();
        let first = f.time.clone();
        f.run(&[0], &[1], 10.0).unwrap();
        f.run(&[], &[13], 0.5).unwrap();
        assert_eq!(f.time, first);
    }
}
