// SPDX-License-Identifier: Apache-2.0
//! An atlas of several inputs (`specs/mri_ca_label.md` §4.14): its images read into the frames of one
//! volume, the derivatives an atlas may ask for, the second image scaled (`-normpd`), and the classes'
//! densities.

use std::sync::atomic::{AtomicBool, Ordering};

use larmorx_core::defects::FS_342;
use larmorx_fs_core::Process;
use larmorx_fs_core::filter::window::Axis;
use larmorx_fs_core::maths::matrix::{MATRIX_REAL, Matrix};
use larmorx_fs_core::mri::types;
use larmorx_fs_core::mri::volume::Mri;
use larmorx_fs_core::process::codes;
use larmorx_fs_core::volume::{Dst, VolOut, cma};
use rayon::prelude::*;

use super::moved::made;
use super::table::{Form, forms};
use crate::em::cli::f as number;
use crate::em::criteria::matrix;
use crate::em::intensity;
use crate::em::program::{End, fatal};
use crate::gca::Atlas;
use crate::model::determinant;
use crate::renorm::NONE;

/// The densities of an atlas's classes, made again whenever a step has changed the means or the variances.
pub enum Densities {
    /// Of one input.
    One(Vec<Form>),
    Several(Several),
}

/// The densities of classes of several inputs, each number as FreeSurfer makes it.
pub struct Several {
    n: usize,
    /// Per class its means.
    mean: Vec<f32>,
    /// Per class the inverse of its covariance, row by row, without the directions in which the class is
    /// ten thousand times narrower than in its widest one.
    inverse: Vec<f32>,
    /// Per class what a density of one input has too: `-log(sqrt(det))` and the density's height.
    top: Vec<f64>,
    height: Vec<f64>,
    /// The classes whose covariance has no inverse, and whether one was asked for.
    singular: Vec<bool>,
    asked: AtomicBool,
}

impl Densities {
    pub fn new(p: &Process, a: &Atlas) -> Densities {
        if a.ninputs == 1 {
            return Densities::One(forms(a));
        }
        let (n, ncov) = (a.ninputs, a.ncov());
        let around = larmorx_core::math::pow_glibc(2.0 * std::f64::consts::PI, n as f64 / 2.0);
        let (env, mode) = (&p.env, p.mode());
        let every: Vec<(Vec<f32>, f64, f64, bool)> = (0..a.class_label.len())
            .into_par_iter()
            .with_min_len(256)
            .map_init(
                || Process::silent(env.clone(), mode),
                |p, c| {
                    let det = determinant(a, c);
                    let whole = matrix(&a.class_cov[c * ncov..][..ncov], n, true);
                    let inverse = wide_inverse(p, &whole, n);
                    let root = f64::from(det).sqrt();
                    let top = -larmorx_core::math::log_glibc(root);
                    (inverse, top, 1.0 / (around * root), det == 0.0)
                },
            )
            .collect();
        Densities::Several(Several {
            n,
            mean: a.class_mean.clone(),
            inverse: every.iter().flat_map(|v| v.0.iter().copied()).collect(),
            top: every.iter().map(|v| v.1).collect(),
            height: every.iter().map(|v| v.2).collect(),
            singular: every.iter().map(|v| v.3).collect(),
            asked: AtomicBool::new(false),
        })
    }

    /// The program's end where a voxel was held against a class whose covariance has no inverse.
    pub fn check(&self, p: &mut Process) -> Result<(), End> {
        match self {
            Densities::Several(s) if s.asked.load(Ordering::Relaxed) => {
                p.errno = 0;
                Err(fatal(p, codes::BAD_PARM, b"singular covariance matrix!"))
            }
            _ => Ok(()),
        }
    }
}

/// The inverse of a class's covariance of `n` inputs, row by row, without the directions in which the class is ten
/// thousand times narrower than in its widest one.
pub(crate) fn wide_inverse(p: &mut Process, covariance: &[f32], n: usize) -> Vec<f32> {
    let mut m = Matrix::zeros(n as i32, n as i32, MATRIX_REAL);
    for (k, &v) in covariance.iter().enumerate() {
        m.set((k / n) as i32 + 1, (k % n) as i32 + 1, v);
    }
    let inverse = p.matrix_svd_inverse(&m, None).ok().and_then(made);
    let at = |k: usize| {
        let of = |i: &Matrix| i.at((k / n) as i32 + 1, (k % n) as i32 + 1);
        inverse.as_ref().map_or(0.0, of)
    };
    (0..n * n).map(at).collect()
}

/// The squared length of `off(0), off(1), ...` by the inverse covariance `inverse`, in single precision.
#[inline(always)]
pub(crate) fn squared_by(inverse: &[f32], n: usize, off: impl Fn(usize) -> f32) -> f64 {
    let mut sum = 0f32;
    for (r, row) in inverse.chunks_exact(n).enumerate() {
        let mut y = 0f32;
        for (k, v) in row.iter().enumerate() {
            y += v * off(k);
        }
        sum += off(r) * y;
    }
    f64::from(sum)
}

impl Several {
    /// The squared distance of voxel `o` of `image` (its frames one after the other) from class `c`, in single
    /// precision throughout.
    pub fn squared(&self, c: usize, image: &[f32], o: usize) -> f64 {
        let n = self.n;
        if self.singular[c] {
            self.asked.store(true, Ordering::Relaxed);
        }
        let every = image.len() / n;
        let mean = &self.mean[c * n..][..n];
        let inverse = &self.inverse[c * n * n..][..n * n];
        squared_by(inverse, n, |k| mean[k] - image[o + k * every])
    }

    pub fn log_density(&self, c: usize, image: &[f32], o: usize) -> f64 {
        self.top[c] - 0.5 * self.squared(c, image, o)
    }

    pub fn density(&self, c: usize, image: &[f32], o: usize) -> f64 {
        self.height[c] * larmorx_core::math::exp_glibc(-0.5 * self.squared(c, image, o))
    }
}

/// Which derivatives an atlas's further inputs are: those of its flags.
fn axes(atlas: &Atlas) -> Vec<Axis> {
    [(2, Axis::X), (4, Axis::Y), (8, Axis::Z)]
        .into_iter()
        .filter(|(bit, _)| atlas.flags & bit != 0)
        .map(|(_, axis)| axis)
        .collect()
}

/// How many images an atlas asks for: its inputs without the derivatives.
pub fn images(atlas: &Atlas) -> usize {
    atlas.ninputs / (1 + axes(atlas).len())
}

/// A volume of `like`'s extent and header with `frames` frames of type `kind`, their values `voxels` (zeros without).
fn volume_like(
    p: &mut Process,
    like: &Mri,
    kind: i32,
    frames: usize,
    voxels: Option<Vec<u8>>,
) -> Result<Mri, End> {
    let g = &like.geom;
    let mut m = p.mri_alloc_sequence(g.width, g.height, g.depth, kind, frames as i32)?;
    p.mri_copy_header(like, Some(&mut m))?;
    if voxels.is_some() {
        m.voxels = voxels;
    }
    Ok(m)
}

/// The first frame of `v` put into frame `f` of `all` (made of the first volume for `n` images).
pub fn gather(
    p: &mut Process,
    all: Option<Mri>,
    mut v: Mri,
    f: usize,
    n: usize,
) -> Result<Mri, End> {
    let mut all = match all {
        Some(all) => all,
        None => volume_like(p, &v, v.kind, n, None)?,
    };
    p.mri_copy_frame(&mut v, Dst::Given(&mut all), 0, f as i32)?;
    Ok(all)
}

/// `m`'s images as real numbers, and after them the derivatives that `atlas` asks for: of every image, smoothed in
/// its own type.
pub fn with_derivatives(p: &mut Process, atlas: &Atlas, m: Mri) -> Result<Mri, End> {
    let axes = axes(atlas);
    if axes.is_empty() {
        return Ok(m);
    }
    let threads = rayon::current_num_threads();
    let n = m.nframes.max(1) as usize;
    if n > 1 {
        p.note(
            &FS_342,
            "the derivatives of several images (FreeSurfer crashes)",
        );
        if p.mode().reproduce() {
            p.flush();
            return Err(End::Status(139));
        }
    }
    let kernel = p.mri_gaussian_1d(1.0, 30)?;
    let one = m.voxels.as_ref().map_or(0, Vec::len) / n;
    let mut smooth = Vec::with_capacity(n);
    for f in 0..n {
        let own = m.voxels.as_ref().map(|v| v[f * one..][..one].to_vec());
        let mut image = volume_like(p, &m, m.kind, 1, own)?;
        smooth.push(
            match p.mri_convolve_gaussian(&mut image, Dst::New, &kernel, threads)? {
                VolOut::New(v) => v,
                _ => image,
            },
        );
    }
    let mut bytes: Vec<u8> = Vec::new();
    for f in 0..n {
        bytes.extend(
            intensity::frame_values(&m, f)
                .into_iter()
                .flat_map(f32::to_le_bytes),
        );
    }
    let len = bytes.len() / n;
    for axis in axes {
        for v in &mut smooth {
            if let VolOut::New(d) = p.mri_sobel_axis(v, Dst::New, axis, 0, threads)? {
                bytes.extend_from_slice(d.voxels.as_deref().unwrap_or_default());
            }
        }
    }
    let frames = bytes.len() / len.max(1);
    volume_like(p, &m, types::FLOAT, frames, Some(bytes))
}

/// `-normpd` (§5.3): the second image scaled so that its white matter has the atlas's mean.
pub fn normalize_second(p: &mut Process, atlas: &Atlas, point: &[u32], m: &mut Mri) {
    if atlas.ninputs != 2 || m.nframes != 2 {
        let text = format!(
            "GCAnormalizePD: invalid input size ({}) or gca size ({})",
            m.nframes, atlas.ninputs
        );
        p.error_printf(codes::BAD_PARM, text.as_bytes());
        return;
    }
    let values = intensity::frame_values(m, 1);
    let [_, py, pz] = atlas.prior_dims;
    let node = |p: usize| {
        let at = [p / (py * pz), p / pz % py, p % pz];
        let [x, y, z] = [0, 1, 2].map(|a| atlas.node_of_prior(at[a], a));
        atlas.node_index(x, y, z)
    };
    let (mut seen, mut meant, mut n) = (0.0f64, 0.0f64, 0usize);
    for (&v, &at) in values.iter().zip(point) {
        if at == NONE {
            continue;
        }
        let at = at as usize;
        let of = atlas.prior_start[at] as usize..atlas.prior_start[at + 1] as usize;
        let Some(e) = of
            .into_iter()
            .find(|&e| cma::is_wm(f64::from(atlas.prior_label[e])))
        else {
            continue;
        };
        if f64::from(atlas.prior_value[e]) <= 0.5 {
            continue;
        }
        if let Some(c) = atlas.class_of(node(at), atlas.prior_label[e]) {
            seen += f64::from(v);
            meant += f64::from(atlas.class_mean[c * atlas.ninputs + 1]);
            n += 1;
        }
    }
    let (seen, meant) = (seen / n as f64, meant / n as f64);
    let scale = meant / seen;
    let text = format!(
        "mean PD in volume {}, mean GCA PD {} - scaling by {}\n",
        number("%2.1f", seen),
        number("%2.1f", meant),
        number("%2.3f", scale)
    );
    p.put_out(text.as_bytes());
    intensity::multiply(m, &[1.0, scale as f32]);
}
