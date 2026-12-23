// SPDX-License-Identifier: Apache-2.0
//! The inflation recon-all asks for, made fast: a closed surface moved by momentum steps, pulled towards its original distances and
//! by its normalized springs (`specs/freesurfer-mris-inflate.md` §3). Every number is [`super::inflation`]'s.
//!
//! **One pass over the neighbours a step.** The offset to a neighbour and its length are the same in the distance, the pull, the
//! springs (the first ring) and the height, so [`Around`] makes all of them at once, for sixteen vertices side by side
//! ([`larmorx_fs_surf::patches`]). The metric properties are the normals and the whole area, the only ones the inflation reads.
//!
//! **The height** is a sum over two million quotients in one order that is printed with three decimals and compared with the target:
//! it is made in single precision beside the pull, with a bound on what that can change, and exactly where the bound leaves a decimal open.
//!
//! **Anything unusual** (a vertex without a normal or a neighbour, a number that is none) ends it with `None` before the surface was
//! touched or a word printed; the general way then does it all.

use larmorx_core::wide::{self, Kernel};
use larmorx_fs_surf::average::BLOCK;
use larmorx_fs_surf::lanes::{LANES, Many, Number, less};
use larmorx_fs_surf::patches::{Pack, Patch, Patches, gather};
use larmorx_fs_surf::shape::Four;
use larmorx_fs_surf::threads::{each, pieces};
use larmorx_fs_surf::Mesh;

use super::inflation::Progress;

/// `FLT_EPSILON`.
const SMALL: f32 = f32::EPSILON;
/// What the height in single precision can be off by: over ten times the largest seen (§ the module's page).
const OFF: f64 = 1e-5;

/// What the inflation is given beside the surface.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Plan {
    pub distance: f32,
    pub spring: f64,
    pub dt: f32,
    pub momentum: f32,
    pub averages: i32,
    pub steps: i32,
    pub target: f64,
}

/// A height, and what it may be off by.
#[derive(Clone, Copy, Debug, Default)]
struct Height {
    sum: f64,
    count: f64,
    /// A neighbour so near that single precision cannot say whether it counts.
    close: bool,
}

/// What a patch's neighbours give at the positions as they are.
struct Around<'a> {
    patch: &'a Patch,
    normal: &'a [Four],
    original: &'a [[f32; LANES]],
    /// How much longer the original distances were on a surface of the same area.
    scale: f32,
    /// One over the mean number of neighbours.
    share: f32,
    pull: &'a mut [Four],
    spring: &'a mut [Four],
}

/// The places of a pack's vertices; one that is not there is the first.
#[inline(always)]
fn own_places(p: &Pack) -> [u16; LANES] {
    std::array::from_fn(|l| (p.first + if (l as u32) < p.count { l as u32 } else { 0 }) as u16)
}

#[inline(always)]
fn three(a: [Many; 3], b: [Many; 3], f: impl Fn(Many, Many) -> Many) -> [Many; 3] {
    [f(a[0], b[0]), f(a[1], b[1]), f(a[2], b[2])]
}

/// The sums of a pack over the rows of neighbours seen so far.
struct Sums {
    pull: [Many; 3],
    spring: [Many; 3],
    height: Many,
    count: Many,
    close: [u32; LANES],
}

impl Around<'_> {
    /// Some rows of neighbours, of the first ring or beyond it.
    #[inline(always)]
    fn rows<const FIRST: bool>(
        &self,
        rows: std::ops::Range<usize>,
        p: [Many; 3],
        n: [Many; 3],
        s: &mut Sums,
    ) {
        let near = &self.patch.near[rows.clone()];
        for (near, original) in near.iter().zip(&self.original[rows]) {
            let y = less(gather(&self.patch.at, near), p);
            if FIRST {
                s.spring = three(s.spring, y, Number::add);
            }
            let square = y[0].mul(y[0]).add(y[1].mul(y[1])).add(y[2].mul(y[2]));
            let far = square.sqrt();
            let along = y[0].mul(n[0]).add(y[1].mul(n[1])).add(y[2].mul(n[2]));
            let (mut by, mut e) = ([0f32; LANES], [0f32; LANES]);
            for i in 0..LANES {
                let l = far.0[i];
                let inverse = 1.0 / if l < SMALL { 1.0 } else { l };
                // (a neighbour at no distance, and a place without one, pulls nowhere)
                by[i] = if f64::from(square.0[i]) < 1e-15 { 0.0 } else { inverse };
                e[i] = l - original[i] / self.scale;
                let t = along.0[i] * inverse;
                let there = square.0[i] >= SMALL;
                s.height.0[i] += if there { t * t } else { 0.0 };
                s.count.0[i] += if there { 1.0 } else { 0.0 };
                s.close[i] |= u32::from(square.0[i] > 0.9 * SMALL) & u32::from(square.0[i] < 1.1 * SMALL);
            }
            let (by, e) = (Many(by), Many(e));
            s.pull = [
                y[0].mul(by).mul(e).add(s.pull[0]),
                y[1].mul(by).mul(e).add(s.pull[1]),
                y[2].mul(by).mul(e).add(s.pull[2]),
            ];
        }
    }
}

impl Kernel for Around<'_> {
    type Out = Height;

    #[inline(always)]
    fn run<const BYTES: usize>(self) -> Height {
        let none = Many([0.0; LANES]);
        let mut all = Height::default();
        for pack in &self.patch.packs {
            let own = own_places(pack);
            let p = gather(&self.patch.at, &own);
            let n = gather(self.normal, &own);
            let mut s = Sums {
                pull: [none; 3],
                spring: [none; 3],
                height: none,
                count: none,
                close: [0; LANES],
            };
            let at = pack.at as usize;
            let (ring, end) = (at + pack.near as usize, at + pack.rows as usize);
            self.rows::<true>(at..ring, p, n, &mut s);
            self.rows::<false>(ring..end, p, n, &mut s);
            let pull = s.pull.map(|c| c.times(self.share));
            let along = n[0].mul(pull[0]).add(n[1].mul(pull[1])).add(n[2].mul(pull[2]));
            let back = along.times(-1.0);
            let pull = three(pull, n, |c, n| c.add(n.mul(back)));
            let (first, count) = (pack.first as usize, pack.count as usize);
            for l in 0..count {
                self.pull[first + l] = [pull[0].0[l], pull[1].0[l], pull[2].0[l], 0.0];
                let s = &s.spring;
                self.spring[first + l] = [s[0].0[l], s[1].0[l], s[2].0[l], 0.0];
            }
            let sum = |v: &Many| v.0.iter().map(|&c| f64::from(c)).sum::<f64>();
            all.sum += sum(&s.height);
            all.count += sum(&s.count);
            all.close |= s.close.iter().any(|&c| c != 0);
        }
        all
    }
}

/// The distances to a patch's neighbours.
struct Lengths<'a> {
    patch: &'a Patch,
    to: &'a mut [[f32; LANES]],
}

impl Kernel for Lengths<'_> {
    /// Whether a neighbour lies at no distance.
    type Out = bool;

    #[inline(always)]
    fn run<const BYTES: usize>(self) -> bool {
        let (mut none, mut empty) = (0u32, 0u32);
        for pack in &self.patch.packs {
            let p = gather(&self.patch.at, &own_places(pack));
            let rows = pack.at as usize..(pack.at + pack.rows) as usize;
            for (near, to) in self.patch.near[rows.clone()].iter().zip(&mut self.to[rows]) {
                let y = less(p, gather(&self.patch.at, near));
                let square = y[2].mul(y[2]).add(y[1].mul(y[1]).add(y[0].mul(y[0])));
                *to = square.sqrt().0;
                for (l, (d, &w)) in to.iter().zip(near).enumerate() {
                    none += u32::from(f64::from(*d) < 1e-15);
                    empty += u32::from(u32::from(w) == pack.first + if (l as u32) < pack.count { l as u32 } else { 0 });
                }
            }
        }
        none != empty
    }
}

/// The springs joined to the gradient: each vertex's part along its normal beside it.
struct Springs<'a> {
    spring: &'a [Four],
    normal: &'a [Four],
    near: &'a [f32],
    scale: f32,
    weight: f64,
    gradient: &'a mut [Four],
}

impl Kernel for Springs<'_> {
    type Out = ();

    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        let whole = self.weight == 1.0;
        for (((d, s), n), near) in self
            .gradient
            .iter_mut()
            .zip(self.spring)
            .zip(self.normal)
            .zip(self.near)
        {
            let by = self.scale / near;
            let s = s.map(|c| c * by);
            let along = (n[0] * s[0] + n[1] * s[1]) + n[2] * s[2];
            // (a sum of two floats in double, rounded once more, is the sum in single precision)
            *d = if whole {
                std::array::from_fn(|k| d[k] + s[k])
            } else {
                std::array::from_fn(|k| (f64::from(d[k]) + self.weight * f64::from(s[k])) as f32)
            };
            d[3] = along;
        }
    }
}

/// The step of a vertex: the gradient times `dt`, and `momentum` of the last step, cut to 1 mm.
#[inline(always)]
fn momentum(d: Four, last: Four, dt: f64, momentum: f32) -> Four {
    let mut o: Four =
        std::array::from_fn(|k| (dt * f64::from(d[k]) + f64::from(momentum * last[k])) as f32);
    let length = f64::from(((o[0] * o[0] + o[1] * o[1]) + o[2] * o[2]).sqrt());
    if length > 1.0 {
        let by = 1.0 / length;
        o = o.map(|c| (f64::from(c) * by) as f32);
    }
    o
}

/// The step made: the gradient less the mean of the springs' part along the normals, joined with the last step, cut to 1 mm.
struct Move<'a> {
    gradient: &'a [Four],
    normal: &'a [Four],
    mean: f32,
    dt: f64,
    momentum: f32,
    moving: &'a mut [Four],
    at: &'a mut [Four],
    depth: &'a mut [f32],
}

impl Kernel for Move<'_> {
    type Out = ();

    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        for ((((d, n), o), p), depth) in self
            .gradient
            .iter()
            .zip(self.normal)
            .zip(self.moving)
            .zip(self.at)
            .zip(self.depth)
        {
            let d = [
                d[0] - self.mean * n[0],
                d[1] - self.mean * n[1],
                d[2] - self.mean * n[2],
                0.0,
            ];
            *o = momentum(d, *o, self.dt, self.momentum);
            *p = std::array::from_fn(|k| p[k] + o[k]);
            *depth += (o[0] * n[0] + o[1] * n[1]) + o[2] * n[2];
        }
    }
}

/// A surface on its way, its vertices by the arrangement's numbers.
struct Run {
    patches: Patches,
    threads: usize,
    at: Vec<Four>,
    normal: Vec<Four>,
    moving: Vec<Four>,
    depth: Vec<f32>,
    pull: Vec<Four>,
    spring: Vec<Four>,
    original: Vec<Vec<[f32; LANES]>>,
    /// How many neighbours the first ring has.
    near: Vec<f32>,
    original_area: f32,
    area: f32,
}

impl Run {
    fn measure(&mut self) -> Option<()> {
        self.area = self
            .patches
            .measure(&self.at, &mut self.normal, self.threads)?;
        (self.area > 0.0).then_some(())
    }

    /// The scale of the original distances and of the springs.
    fn scale(&self) -> f32 {
        (self.original_area / self.area).sqrt()
    }

    /// The pull, the springs and the height at the positions as they are.
    fn look_around(&mut self) -> Option<Height> {
        let (scale, share) = (self.scale(), 1.0 / self.patches.mean_neighbours);
        let mut heights = vec![Height::default(); self.patches.patches.len()];
        let jobs = (self.patches.patches.iter())
            .zip(&self.original)
            .zip(self.normal.chunks(BLOCK))
            .zip(self.pull.chunks_mut(BLOCK))
            .zip(self.spring.chunks_mut(BLOCK))
            .zip(&mut heights)
            .collect();
        type Job<'a> = (
            (
                (((&'a Patch, &'a Vec<[f32; LANES]>), &'a [Four]), &'a mut [Four]),
                &'a mut [Four],
            ),
            &'a mut Height,
        );
        each(
            self.threads,
            jobs,
            |(((((patch, original), normal), pull), spring), height): Job| {
                *height = wide::run(Around {
                    patch,
                    normal,
                    original,
                    scale,
                    share,
                    pull,
                    spring,
                });
            },
        );
        let mut all = Height::default();
        for h in heights {
            all.sum += h.sum;
            all.count += h.count;
            all.close |= h.close;
        }
        all.sum.is_finite().then_some(all)
    }

    /// The height in FreeSurfer's order and precision (`MRISrmsTPHeight`).
    fn exact_height(&self) -> f64 {
        let order = &self.patches.arrangement.order;
        // where each vertex's pack is, by the arrangement's numbers
        let mut pack_of = vec![(0u32, 0u32, 0u32); self.at.len()];
        for (k, patch) in self.patches.patches.iter().enumerate() {
            for (i, p) in patch.packs.iter().enumerate() {
                for l in 0..p.count {
                    pack_of[k * BLOCK + (p.first + l) as usize] = (k as u32, i as u32, l);
                }
            }
        }
        let (mut sum, mut n) = (0f64, 0i64);
        for &v in order.new_of() {
            let v = v as usize;
            let (k, i, l) = pack_of[v];
            let patch = &self.patches.patches[k as usize];
            let pack = &patch.packs[i as usize];
            let (p, normal) = (self.at[v], self.normal[v].map(f64::from));
            for near in &patch.near[pack.at as usize..(pack.at + pack.rows) as usize] {
                let q = patch.at[usize::from(near[l as usize])];
                let x: [f64; 3] = std::array::from_fn(|k| f64::from(q[k] - p[k]));
                let far = (x[0] * x[0] + x[1] * x[1]) + x[2] * x[2];
                if far.abs() < f64::from(SMALL) {
                    continue;
                }
                let t = (x[0] * normal[0] + x[1] * normal[1]) + x[2] * normal[2];
                sum += t * t / far;
                n += 1;
            }
        }
        (sum / n as f64).sqrt()
    }

    /// A height as far as it is needed: the same digits printed, the same side of the target.
    fn height(&self, h: Height, target: f64) -> f64 {
        let near = (h.sum / h.count).sqrt();
        let same = |a: f64, b: f64| {
            Progress::digits(a) == Progress::digits(b) && (a < target) == (b < target)
        };
        if !h.close && near > OFF && same(near - OFF, near + OFF) {
            near
        } else {
            self.exact_height()
        }
    }

    /// One step along the gradient `d`, which the averages have been made of.
    fn step(&mut self, mut d: Vec<Four>, plan: &Plan) -> Option<Vec<Four>> {
        let scale = self.scale();
        let size = self.at.len().div_ceil(self.threads * 4).max(1);
        let jobs = pieces(&mut d, size);
        each(self.threads, jobs, |(first, gradient)| {
            let r = first..first + gradient.len();
            wide::run(Springs {
                spring: &self.spring[r.clone()],
                normal: &self.normal[r.clone()],
                near: &self.near[r],
                scale,
                weight: plan.spring,
                gradient,
            });
        });
        // the mean along the normals, in the file's order
        let mut sum = 0.0;
        if plan.spring != 0.0 {
            for &v in self.patches.arrangement.order.new_of() {
                sum += plan.spring * f64::from(d[v as usize][3]);
            }
        }
        let mean = (sum / d.len() as f64) as f32;
        let jobs = (d.chunks(size).zip(self.normal.chunks(size)))
            .zip(self.moving.chunks_mut(size))
            .zip(self.at.chunks_mut(size))
            .zip(self.depth.chunks_mut(size))
            .collect();
        type Job<'a> = (
            (((&'a [Four], &'a [Four]), &'a mut [Four]), &'a mut [Four]),
            &'a mut [f32],
        );
        each(
            self.threads,
            jobs,
            |((((gradient, normal), moving), at), depth): Job| {
                wide::run(Move {
                    gradient,
                    normal,
                    mean,
                    dt: plan.dt.into(),
                    momentum: plan.momentum,
                    moving,
                    at,
                    depth,
                });
            },
        );
        self.measure()?;
        Some(d)
    }
}

/// What an inflation gives, in the file's order.
pub(crate) struct Inflated {
    pub at: Vec<Four>,
    pub depth: Vec<f32>,
    pub original_area: f32,
    pub area: f32,
    pub progress: Progress,
    pub patches: Patches,
}

/// The surface of `mesh` at the positions `at` inflated; `None` when it is not an ordinary one.
pub(crate) fn inflate(mesh: &Mesh, at: &[Four], plan: &Plan, threads: usize) -> Option<Inflated> {
    let n = at.len();
    let mut patches = Patches::new(mesh, at, threads)?;
    let order = patches.arrangement.order.clone();
    let at = order.arranged(at);
    let mut normal = vec![[0f32; 4]; n];
    let area = patches.measure(&at, &mut normal, threads)?;
    let near = order
        .old_of()
        .iter()
        .map(|&v| mesh.neighbours().of(v as usize).len() as f32)
        .collect();
    let mut original: Vec<Vec<[f32; LANES]>> = (patches.patches.iter())
        .map(|p| vec![[0.0; LANES]; p.near.len()])
        .collect();
    let jobs = patches.patches.iter().zip(&mut original).collect();
    let touching = std::sync::atomic::AtomicBool::new(false);
    each(threads, jobs, |(patch, to): (&Patch, &mut Vec<[f32; LANES]>)| {
        if wide::run(Lengths { patch, to }) {
            touching.store(true, std::sync::atomic::Ordering::Relaxed);
        }
    });
    // (the program reports neighbours at no distance)
    if touching.into_inner() {
        return None;
    }
    let mut run = Run {
        patches,
        threads,
        at,
        normal,
        moving: vec![[0.0; 4]; n],
        depth: vec![0.0; n],
        pull: vec![[0.0; 4]; n],
        spring: vec![[0.0; 4]; n],
        original,
        near,
        original_area: area,
        area,
    };
    let mut progress = Progress::new(plan.target);
    let h = run.look_around()?;
    let mut height = run.height(h, plan.target);
    progress.tell(0, height);
    let mut work = vec![[0f32; 4]; n];
    let mut averages = plan.averages;
    let mut done = 0;
    while averages >= 0 {
        let weight = (f64::from(plan.distance) * f64::from(averages).sqrt()) as f32;
        for t in done..done + plan.steps {
            let pulled = f64::from(weight).abs() >= 1e-15;
            if pulled {
                let size = n.div_ceil(threads * 4).max(1);
                each(threads, pieces(&mut work, size), |(first, d)| {
                    for (d, p) in d.iter_mut().zip(&run.pull[first..]) {
                        *d = p.map(|c| 0.0 + weight * c);
                    }
                });
                if averages > 0 {
                    run.patches
                        .arrangement
                        .average(&mut work, averages as usize, threads);
                }
            } else {
                work.fill([0.0; 4]);
            }
            work = run.step(work, plan)?;
            let h = run.look_around()?;
            height = run.height(h, plan.target);
            if (t + 1) % 5 == 0 {
                progress.tell(t + 1, height);
            }
            if height < plan.target {
                break;
            }
        }
        done += plan.steps;
        if averages == 0 || height < plan.target {
            break;
        }
        averages /= 2;
    }
    let area = run.area;
    let good = run.at.iter().flatten().all(|c| c.is_finite())
        && run.depth.iter().all(|c| c.is_finite());
    good.then(|| Inflated {
        at: order.restored(&run.at),
        depth: order.restored(&run.depth),
        original_area: run.original_area,
        area,
        progress,
        patches: run.patches,
    })
}
