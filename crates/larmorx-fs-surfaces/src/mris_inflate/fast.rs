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
use larmorx_fs_surf::Mesh;
use larmorx_fs_surf::around::{Height, Lengths};
use larmorx_fs_surf::patches::Patches;
use larmorx_fs_surf::shape::Four;
use larmorx_fs_surf::threads::{each, pieces};

use super::inflation::Progress;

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
    original: Lengths,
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
        let h = self.patches.look_around(
            &self.normal,
            &self.original,
            self.scale(),
            &mut self.pull,
            &mut self.spring,
            self.threads,
        );
        h.sum.is_finite().then_some(h)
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
            self.patches.exact_height(&self.normal)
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
    // (the program reports neighbours at no distance)
    let original = patches.lengths(threads)?;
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
    let good =
        run.at.iter().flatten().all(|c| c.is_finite()) && run.depth.iter().all(|c| c.is_finite());
    good.then(|| Inflated {
        at: order.restored(&run.at),
        depth: order.restored(&run.depth),
        original_area: run.original_area,
        area,
        progress,
        patches: run.patches,
    })
}
