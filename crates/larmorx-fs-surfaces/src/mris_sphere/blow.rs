// SPDX-License-Identifier: Apache-2.0
//! The quick call's inflation (`specs/freesurfer-mris-sphere.md` §4.7): the surface blown up and smoothed at once, so that the rays
//! from its centre cross it once.

use larmorx_core::wide::{self, Kernel};
use larmorx_fs_surf::Mesh;
use larmorx_fs_surf::average::BLOCK;
use larmorx_fs_surf::patches::Patches;
use larmorx_fs_surf::shape::Four;
use larmorx_fs_surf::threads::{each, pieces};

/// The sphere the surface grows towards, mm, and how strongly.
const RADIUS: f64 = 200.0;
const OUTWARDS: f32 = 0.025;
pub(super) const STEPS: usize = 300;
/// The step, and what is kept of the one before.
const DT: f32 = 0.9;
const MOMENTUM: f32 = 0.9;

/// Each vertex's way outwards and into its hollow, and its smoothing beside the part along the normal.
struct Pull<'a> {
    at: &'a [Four],
    normal: &'a [Four],
    /// The mean of the vertex and its neighbours, and how many neighbours.
    mean: &'a [Four],
    near: &'a [f32],
    centre: [f32; 3],
    scale: f32,
    to: &'a mut [Four],
}

#[inline(always)]
fn dot(a: &Four, b: &Four) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

impl Kernel for Pull<'_> {
    type Out = f64;

    #[inline(always)]
    fn run<const BYTES: usize>(self) -> f64 {
        let mut along = 0f64;
        let it = self.to.iter_mut().zip(self.at).zip(self.normal);
        for (((to, p), n), (m, near)) in it.zip(self.mean.iter().zip(self.near)) {
            let x: Four = std::array::from_fn(|k| if k < 3 { p[k] - self.centre[k] } else { 0.0 });
            let r = dot(&x, &x).sqrt();
            // 0.025 (1 - r / 200) x / r
            let out = OUTWARDS * (1.0 - r / RADIUS as f32) / if r > 0.0 { r } else { 1.0 };
            // the neighbours' mean offset: the mean with the vertex itself is nearer by one place in n + 1
            let by = (near + 1.0) / near;
            let u: Four = std::array::from_fn(|k| (m[k] - p[k]) * by);
            let c = dot(n, &u);
            let hollow = if c > 0.0 { c } else { 0.0 };
            along += f64::from(self.scale * c);
            *to = std::array::from_fn(|k| x[k] * out + self.scale * u[k] + hollow * n[k]);
        }
        along
    }
}

/// The movement.
struct Move<'a> {
    pull: &'a [Four],
    normal: &'a [Four],
    mean: f32,
    moving: &'a mut [Four],
    at: &'a mut [Four],
}

impl Kernel for Move<'_> {
    type Out = ();

    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        let it = self.moving.iter_mut().zip(self.at);
        for ((o, p), (g, n)) in it.zip(self.pull.iter().zip(self.normal)) {
            let s: Four = std::array::from_fn(|k| DT * (g[k] - self.mean * n[k]) + MOMENTUM * o[k]);
            let l = dot(&s, &s).sqrt();
            let by = if l > 1.0 { 1.0 / l } else { 1.0 };
            *o = s.map(|c| c * by);
            *p = std::array::from_fn(|k| p[k] + o[k]);
        }
    }
}

/// The box around the vertices: its centre.
pub(crate) fn centre(at: &[Four]) -> [f32; 3] {
    let (mut low, mut high) = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
    for p in at {
        for k in 0..3 {
            low[k] = if p[k] < low[k] { p[k] } else { low[k] };
            high[k] = if p[k] > high[k] { p[k] } else { high[k] };
        }
    }
    std::array::from_fn(|k| (low[k] + high[k]) * 0.5)
}

/// How far the vertices are from the sphere: the root of the mean of the squares, mm.
fn off(at: &[Four], c: [f32; 3], threads: usize) -> f64 {
    let mut sums = vec![0f64; at.len().div_ceil(BLOCK)];
    each(threads, pieces(&mut sums, 1), |(k, to)| {
        for p in &at[k * BLOCK..((k + 1) * BLOCK).min(at.len())] {
            let x: [f64; 3] = std::array::from_fn(|k| f64::from(p[k] - c[k]));
            let d = RADIUS - (x[0] * x[0] + x[1] * x[1] + x[2] * x[2]).sqrt();
            to[0] += d * d;
        }
    });
    (sums.iter().sum::<f64>() / at.len() as f64).sqrt()
}

/// The surface of `mesh` at `at` (the file's order) after `steps` steps, and its distance from the sphere before the first and after
/// every fifth. `None` for a surface with a vertex that has no normal.
pub(super) fn inflate(
    mesh: &Mesh,
    at: &[Four],
    steps: usize,
    threads: usize,
) -> Option<(Vec<Four>, Vec<f64>)> {
    let mut patches = Patches::new(mesh, at, threads)?;
    let order = patches.arrangement.order.clone();
    let mut at = order.arranged(at);
    let n = at.len();
    let near: Vec<f32> = (order.old_of().iter())
        .map(|&v| mesh.neighbours().of(v as usize).len() as f32)
        .collect();
    let mut normal = vec![[0f32; 4]; n];
    let mut moving = vec![[0f32; 4]; n];
    let mut pull = vec![[0f32; 4]; n];
    let mut mean = Vec::new();
    let mut area = patches.measure(&at, &mut normal, threads)?;
    let original = area;
    let mut told = vec![off(&at, centre(&at), threads)];
    for t in 0..steps {
        mean.clone_from(&at);
        patches.arrangement.average(&mut mean, 1, threads);
        let c = centre(&at);
        let scale = (original / area).sqrt();
        let mut sums = vec![0f64; n.div_ceil(BLOCK)];
        let jobs: Vec<_> = pull.chunks_mut(BLOCK).zip(&mut sums).enumerate().collect();
        each(
            threads,
            jobs,
            |(k, (to, sum)): (usize, (&mut [Four], &mut f64))| {
                let r = k * BLOCK..k * BLOCK + to.len();
                *sum = wide::run(Pull {
                    at: &at[r.clone()],
                    normal: &normal[r.clone()],
                    mean: &mean[r.clone()],
                    near: &near[r],
                    centre: c,
                    scale,
                    to,
                });
            },
        );
        let along = (sums.iter().sum::<f64>() / n as f64) as f32;
        let jobs: Vec<_> = moving
            .chunks_mut(BLOCK)
            .zip(at.chunks_mut(BLOCK))
            .enumerate()
            .collect();
        each(
            threads,
            jobs,
            |(k, (moving, at)): (usize, (&mut [Four], &mut [Four]))| {
                let r = k * BLOCK..k * BLOCK + at.len();
                wide::run(Move {
                    pull: &pull[r.clone()],
                    normal: &normal[r],
                    mean: along,
                    moving,
                    at,
                });
            },
        );
        area = patches.measure(&at, &mut normal, threads)?;
        if (t + 1) % 5 == 0 {
            told.push(off(&at, centre(&at), threads));
        }
    }
    Some((order.restored(&at), told))
}
