// SPDX-License-Identifier: Apache-2.0
//! What an atlas says of the head's voxels (`specs/mri_watershed.md` §2.4, §3.0, §5.4): how likely each is brain or
//! cerebellum, and the region it lies in.

use larmorx_core::wide::{self, Kernel};
use larmorx_fs_atlas::gca::Atlas;
use larmorx_fs_core::maths::matrix::Matrix;
use larmorx_fs_core::mri::VolGeom;
use larmorx_fs_core::volume::cma::{is_brain, is_cerebellar_gm, is_cerebellar_wm};
use larmorx_fs_core::{Process, Stop};
use rayon::prelude::*;

use super::{Size, product};
use crate::segmentation::parallel;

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
    /// From the head's voxels to the atlas's volume, and from there to the grid: never joined into one, whose last bits are
    /// others.
    steps: [Rows; 2],
    pub brain: Vec<f32>,
    pub white_cerebellum: Vec<f32>,
    pub cerebellum: Vec<f32>,
    regions: Vec<u8>,
    /// Where on the grid each of the first two is above 0.
    pub boxes: [Reach; 2],
}

/// The first and the last place along each axis.
pub type Reach = [[usize; 2]; 3];

/// Where a map on the grid of priors is above 0.
fn reach(map: &[f32], [_, h, d]: [usize; 3]) -> Reach {
    let mut of = [[usize::MAX, 0]; 3];
    for (k, _) in map.iter().enumerate().filter(|(_, v)| **v > 0.0) {
        for (of, at) in of.iter_mut().zip([k / d / h, k / d % h, k % d]) {
            *of = [of[0].min(at), of[1].max(at)];
        }
    }
    of
}

fn apply(m: &Rows, [x, y, z]: [f32; 3]) -> [f32; 3] {
    m.map(|r| ((r[0] * x + r[1] * y) + r[2] * z) + r[3])
}

fn rows(m: &Matrix) -> Rows {
    [1, 2, 3].map(|r| [1, 2, 3, 4].map(|c| m.at(r, c)))
}

/// A voxel of the grid of priors, held in the grid, and whether it is one that FreeSurfer reads: not at the grid's first
/// faces, not beyond 128 voxels.
#[derive(Clone, Copy, Default)]
pub struct Place(u32);

impl Place {
    /// At a first face, or from 128 on when it is held in the grid.
    const EDGE: u32 = 1 << 31;
    /// Outside the grid before it was held.
    const OUTSIDE: u32 = 1 << 30;

    #[inline(always)]
    pub fn held(self) -> usize {
        (self.0 & !(Place::EDGE | Place::OUTSIDE)) as usize
    }

    #[inline(always)]
    pub fn is_within(self) -> bool {
        self.0 & Place::EDGE == 0
    }

    /// Its place; none outside the grid or at an edge.
    #[inline(always)]
    pub fn strict(self) -> Option<usize> {
        (self.0 < Place::OUTSIDE).then_some(self.0 as usize)
    }
}

/// A row of the head's voxels and the prior voxels below them.
struct Row<'a> {
    guide: &'a Guide,
    y: f32,
    z: f32,
    to: &'a mut [Place],
}

impl Kernel for Row<'_> {
    type Out = ();

    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        const LIMIT: i32 = 128;
        const PIECE: usize = 32;
        let [to_atlas, to_priors] = &self.guide.steps;
        for (first, to) in (0..).step_by(PIECE).zip(self.to.chunks_mut(PIECE)) {
            let mut at = [[0f32; PIECE]; 3];
            for (at, m) in at.iter_mut().zip(to_atlas) {
                for (i, at) in (first..).zip(at) {
                    *at = ((m[0] * i as f32 + m[1] * self.y) + m[2] * self.z) + m[3];
                }
            }
            let [xs, ys, zs] = &at;
            let mut place = [0u32; PIECE];
            let mut flags = [0u32; PIECE];
            for (m, n) in to_priors.iter().zip(self.guide.dims) {
                let n = n as i32;
                for i in 0..PIECE {
                    let v = ((m[0] * xs[i] + m[1] * ys[i]) + m[2] * zs[i]) + m[3];
                    // (the floor of a number that a whole one of 32 bits can hold)
                    let cut = v as i32;
                    let k = cut - i32::from(cut as f32 > v);
                    let held = k.clamp(0, n - 1);
                    let edge = u32::from(held <= 0 || held >= LIMIT);
                    let outside = u32::from(k != held);
                    flags[i] |= edge << 31 | outside << 30;
                    place[i] = place[i] * n as u32 + held as u32;
                }
            }
            for (i, to) in to.iter_mut().enumerate() {
                *to = Place(place[i] | flags[i]);
            }
        }
    }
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
    Ok(rows(&product(p, &from_ras, &to_ras)?))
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
        let count = atlas.priors();
        let mut g = Guide {
            dims: atlas.prior_dims,
            steps: [rows(to_atlas), to_priors],
            brain: Vec::with_capacity(count),
            white_cerebellum: Vec::with_capacity(count),
            cerebellum: Vec::with_capacity(count),
            regions: Vec::with_capacity(count),
            boxes: [[[0; 2]; 3]; 2],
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
        g.boxes = [&g.brain, &g.white_cerebellum].map(|map| reach(map, g.dims));
        Ok(g)
    }

    /// The prior voxels below a row of the head's voxels.
    pub fn row(&self, y: usize, z: usize, to: &mut [Place]) {
        wide::run(Row {
            guide: self,
            y: y as f32,
            z: z as f32,
            to,
        });
    }

    /// Whether a row of `width` of the head's voxels may come by the priors within `of`, held in the grid or not.
    pub fn meets(&self, width: usize, y: usize, z: usize, of: &Reach) -> bool {
        let ends = [0, width - 1].map(|x| {
            let at = apply(&self.steps[0], [x, y, z].map(|v| v as f32));
            apply(&self.steps[1], at)
        });
        (0..3).all(|a| {
            // (a line between its ends, and a voxel for what the numbers are rounded by)
            let held = |v: f32| v.clamp(0.0, (self.dims[a] - 1) as f32);
            let low = held(ends[0][a].min(ends[1][a]) - 1.0);
            let high = held(ends[0][a].max(ends[1][a]) + 1.0);
            low <= of[a][1] as f32 && high >= of[a][0] as f32
        })
    }

    /// §3.0: each voxel by how likely it is brain, `weight` of it kept whatever that is.
    pub fn weigh(&self, v: &mut [u8], [w, h, _]: Size, weight: f32, threads: usize) {
        let slice = |(z, slice): (usize, &mut [u8])| {
            let mut places = vec![Place(0); w];
            for (y, row) in slice.chunks_mut(w).enumerate() {
                if row.iter().fold(0, |any, v| any | v) == 0 {
                    continue;
                }
                self.row(y, z, &mut places);
                for (v, p) in row.iter_mut().zip(&places) {
                    let by = weight + (1.0 - weight) * self.brain[p.held()];
                    let new = (f64::from(f32::from(*v) * by) + 0.5) as u8;
                    *v = if p.is_within() { new } else { 0 };
                }
            }
        };
        parallel(threads, || {
            v.par_chunks_mut(w * h).enumerate().for_each(slice);
        });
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
