// SPDX-License-Identifier: Apache-2.0
//! What an atlas says of the head's voxels (`specs/mri_watershed.md` §2.4, §3.0, §5.4): how likely each is brain or
//! cerebellum, and the region it lies in.

use larmorx_fs_atlas::gca::Atlas;
use larmorx_fs_core::maths::Returned;
use larmorx_fs_core::maths::matrix::Matrix;
use larmorx_fs_core::mri::VolGeom;
use larmorx_fs_core::volume::cma::{is_brain, is_cerebellar_gm, is_cerebellar_wm};
use larmorx_fs_core::{Process, Stop};
use rayon::prelude::*;

use super::Size;

/// A matrix's rows: three products and the translation, in single precision.
pub type Rows = [[f32; 4]; 3];

/// The regions beside the whole brain, in FreeSurfer's order.
pub mod region {
    pub const WHOLE: u8 = 0;
    pub const RIGHT_CEREBELLUM: u8 = 1;
    pub const LEFT_CEREBELLUM: u8 = 2;
    pub const RIGHT: u8 = 3;
    pub const LEFT: u8 = 4;
    pub const OTHER: u8 = 5;
    /// The atlas says nothing there.
    pub const NONE: u8 = 6;
    pub const COUNT: usize = 6;
}

/// Labels of either side.
const EITHER: [u16; 11] = [14, 15, 16, 21, 22, 23, 24, 72, 77, 80, 85];
/// The left's from 40 on.
const LEFT: [u16; 6] = [73, 75, 78, 81, 83, 96];

fn region_of(label: u16) -> u8 {
    let l = f64::from(label);
    let brain = is_brain(l);
    let left = brain && !EITHER.contains(&label) && (label < 40 || LEFT.contains(&label));
    let right = brain && !EITHER.contains(&label) && !left;
    if is_cerebellar_wm(l) || is_cerebellar_gm(l) {
        return if right {
            region::RIGHT_CEREBELLUM
        } else {
            region::LEFT_CEREBELLUM
        };
    }
    match (right, left) {
        (true, _) => region::RIGHT,
        (_, true) => region::LEFT,
        _ => region::OTHER,
    }
}

/// An atlas's maps on its grid of priors, and the way there from the head's voxels.
pub struct Guide {
    dims: [usize; 3],
    /// From the head's voxels to the grid at once, and in two steps through the atlas's volume.
    whole: Rows,
    steps: [Rows; 2],
    pub brain: Vec<f32>,
    pub white_cerebellum: Vec<f32>,
    pub cerebellum: Vec<f32>,
    regions: Vec<u8>,
}

fn apply(m: &Rows, [x, y, z]: [f32; 3]) -> [f32; 3] {
    m.map(|r| ((r[0] * x + r[1] * y) + r[2] * z) + r[3])
}

fn rows(m: &Matrix) -> Rows {
    [1, 2, 3].map(|r| [1, 2, 3, 4].map(|c| m.at(r, c)))
}

/// `a b` in single precision, each sum from its first product on.
fn times(a: &Rows, b: &Rows) -> Rows {
    let last = [0.0, 0.0, 0.0, 1.0];
    let of = |r: usize, c: usize| match r {
        3 => last[c],
        _ => b[r][c],
    };
    a.map(|a| {
        std::array::from_fn(|c| {
            ((a[0] * of(0, c) + a[1] * of(1, c)) + a[2] * of(2, c)) + a[3] * of(3, c)
        })
    })
}

/// The matrix from the voxels of an atlas's volume to those of its grid of priors.
fn to_priors(p: &mut Process, atlas: &Atlas, volume: &VolGeom) -> Result<Rows, Stop> {
    let s = atlas.prior_spacing;
    let [w, h, d] = atlas.prior_dims.map(|n| n as i32);
    let grid = VolGeom {
        width: w,
        height: h,
        depth: d,
        xsize: volume.xsize * s,
        ysize: volume.ysize * s,
        zsize: volume.zsize * s,
        ..volume.clone()
    };
    let to_ras = p.extract_i_to_r(volume)?;
    let from_ras = p.extract_i_to_r(&grid)?;
    let from_ras = p.inverse_of(&from_ras)?.ok_or(Stop::Exit(1))?;
    match p.matrix_multiply(Some(&from_ras), Some(&to_ras), None)? {
        Returned::New(m) => Ok(rows(&m)),
        _ => Err(Stop::Exit(1)),
    }
}

impl Guide {
    /// `to_atlas`: the transform's matrix, from the head's voxels to the atlas's; `volume` the atlas's geometry.
    pub fn of(
        p: &mut Process,
        atlas: &Atlas,
        volume: &VolGeom,
        to_atlas: &Matrix,
    ) -> Result<Guide, Stop> {
        let to_priors = to_priors(p, atlas, volume)?;
        let to_atlas = rows(to_atlas);
        let count = atlas.priors();
        let mut g = Guide {
            dims: atlas.prior_dims,
            whole: times(&to_priors, &to_atlas),
            steps: [to_atlas, to_priors],
            brain: Vec::with_capacity(count),
            white_cerebellum: Vec::with_capacity(count),
            cerebellum: Vec::with_capacity(count),
            regions: Vec::with_capacity(count),
        };
        for k in 0..count {
            let of = atlas.prior_start[k] as usize..atlas.prior_start[k + 1] as usize;
            let (labels, priors) = (&atlas.prior_label[of.clone()], &atlas.prior_value[of]);
            let mut sums = [0f32; 3];
            let first = labels
                .first()
                .is_some_and(|&l| is_cerebellar_wm(f64::from(l)));
            let mut best = (0.0, None);
            for (&label, &prior) in labels.iter().zip(priors) {
                let l = f64::from(label);
                let white = is_cerebellar_wm(l);
                let is = [is_brain(l), first && white, white || is_cerebellar_gm(l)];
                for (sum, is) in sums.iter_mut().zip(is) {
                    *sum += prior * f32::from(u8::from(is));
                }
                if best.1.is_none() || prior > best.0 {
                    best = (prior, Some(label));
                }
            }
            g.brain.push(sums[0]);
            g.white_cerebellum.push(sums[1]);
            g.cerebellum.push(sums[2]);
            g.regions.push(best.1.map_or(region::NONE, region_of));
        }
        Ok(g)
    }

    /// The place on the grid of the prior voxel below a head's voxel, held in the grid; none at its first faces.
    #[inline]
    fn below(&self, at: [f32; 3]) -> (usize, bool) {
        const LIMIT: i32 = 128;
        let mut place = 0;
        let mut within = true;
        for (v, n) in apply(&self.whole, at).into_iter().zip(self.dims) {
            let k = (v.floor() as i32).clamp(0, n as i32 - 1);
            within &= k > 0 && k < LIMIT;
            place = place * n + k as usize;
        }
        (place, within)
    }

    /// The value of one of the maps at a head's voxel; 0 outside the grid and at its first faces.
    pub fn within(&self, map: &[f32], [x, y, z]: [usize; 3]) -> f64 {
        const LIMIT: f32 = 128.0;
        let mut place = 0;
        for (v, n) in apply(&self.whole, [x as f32, y as f32, z as f32])
            .into_iter()
            .zip(self.dims)
        {
            let k = v.floor();
            if !(k > 0.0 && k < LIMIT && k < n as f32) {
                return 0.0;
            }
            place = place * n + k as usize;
        }
        f64::from(map[place])
    }

    /// The value of one of the maps at a head's voxel, held in the grid.
    pub fn at(&self, map: &[f32], [x, y, z]: [usize; 3]) -> f32 {
        map[self.below([x as f32, y as f32, z as f32]).0]
    }

    /// §3.0: each voxel by how likely it is brain, `weight` of it kept whatever that is.
    pub fn weigh(&self, v: &mut [u8], [w, h, _]: Size, weight: f32, threads: usize) {
        let row = |(k, row): (usize, &mut [u8])| {
            let (y, z) = ((k % h) as f32, (k / h) as f32);
            for (x, v) in row.iter_mut().enumerate().filter(|(_, v)| **v != 0) {
                let (place, within) = self.below([x as f32, y, z]);
                *v = if within {
                    let by = weight + (1.0 - weight) * self.brain[place];
                    (f32::from(*v) * by).round().clamp(0.0, 255.0) as u8
                } else {
                    0
                };
            }
        };
        crate::segmentation::parallel(threads, || v.par_chunks_mut(w).enumerate().for_each(row));
    }

    /// §5.4: the region of a head's voxel.
    pub fn region(&self, at: [i32; 3]) -> u8 {
        let at = apply(&self.steps[0], at.map(|v| v as f32));
        let mut place = 0;
        for (v, n) in apply(&self.steps[1], at).into_iter().zip(self.dims) {
            let k = v.round();
            if !(k >= 0.0 && k < n as f32) {
                return region::NONE;
            }
            place = place * n + k as usize;
        }
        self.regions[place]
    }
}
