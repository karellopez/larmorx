// SPDX-License-Identifier: Apache-2.0
//! `-atlas` (`specs/mri_normalize.md` §2.6): the voxels that an atlas says are not brain, which
//! cannot be control points.

use larmorx_core::parallel::with_threads;
use larmorx_fs_atlas::gca::Atlas;
use larmorx_fs_core::io::transform::{Map, Transform};
use larmorx_fs_core::mri::lta::lta_type;
use larmorx_fs_core::mri::{Mri, VolGeom, types};
use larmorx_fs_core::process::codes;
use larmorx_fs_core::sse::{add32, mul32};
use larmorx_fs_core::volume::Dst;
use larmorx_fs_core::volume::cma::is_brain;
use larmorx_fs_core::{Process, Stop};
use rayon::prelude::*;

/// An atlas, the transform from the head to it, and how far from the brain a control point may lie.
pub(super) struct Brain {
    pub atlas: Atlas,
    pub transform: Transform,
    pub distance: i32,
}

/// A matrix's rows: three products and the translation, in single precision.
type Rows = [[f32; 4]; 3];

fn apply(m: &Rows, [x, y, z]: [f32; 3]) -> [f32; 3] {
    m.map(|r| {
        let s = add32(mul32(r[0], x), mul32(r[1], y));
        add32(add32(s, mul32(r[2], z)), r[3])
    })
}

impl Brain {
    /// 1 where the atlas has no brain, or does not reach.
    pub(super) fn outside(
        &mut self,
        p: &mut Process,
        src: &Mri,
        threads: usize,
    ) -> Result<Mri, Stop> {
        let to_atlas = match &self.transform.map {
            Map::Array(a) if self.transform.kind == lta_type::LINEAR_VOX_TO_VOX => {
                let m = a.xforms.first().and_then(|t| t.m_l.as_ref());
                m.map(|m| [1, 2, 3].map(|r| [1, 2, 3, 4].map(|c| m.at(r, c))))
            }
            Map::Array(_) => {
                p.error_exit(
                    codes::BAD_PARM,
                    b"GCAsourceVoxelToPrior: needs vox-to-vox transform",
                )?;
                None
            }
            Map::Morph(_) => None,
        };
        let to_prior = self.to_prior(p)?;
        let size = self.atlas.prior_dims;
        let brain: Vec<bool> = (0..self.atlas.priors())
            .map(|k| {
                let labels =
                    self.atlas.prior_start[k] as usize..self.atlas.prior_start[k + 1] as usize;
                self.atlas.prior_label[labels]
                    .iter()
                    .any(|&l| is_brain(f64::from(l)))
            })
            .collect();
        let out = |at: [f32; 3]| {
            let mut place = 0;
            for (v, n) in apply(&to_prior, at).into_iter().zip(size) {
                let k = f64::from(v).round();
                if !(k >= 0.0 && k < n as f64) {
                    return 1;
                }
                place = place * n + k as usize;
            }
            u8::from(!brain[place])
        };
        let mut mask = crate::voxels::like(p, src, types::UCHAR, 1)?;
        let (w, h) = (
            src.geom.width.max(1) as usize,
            src.geom.height.max(1) as usize,
        );
        let voxels = mask.voxels.as_deref_mut().unwrap_or_default();
        let place = |k: usize, x: usize| [x, k % h, k / h].map(|n| n as f32);
        if let Some(m) = &to_atlas {
            let row = |(k, line): (usize, &mut [u8])| {
                for (x, v) in line.iter_mut().enumerate() {
                    *v = out(apply(m, place(k, x)));
                }
            };
            let mut all = || voxels.par_chunks_mut(w).enumerate().for_each(row);
            if with_threads(threads, &mut all).is_err() {
                all();
            }
        } else {
            for (k, line) in voxels.chunks_mut(w).enumerate() {
                for (x, v) in line.iter_mut().enumerate() {
                    let at = [x, k % h, k / h].map(|n| n as i32);
                    let (_, to) = p.transform_source_voxel_to_atlas(&mut self.transform, at)?;
                    *v = to.map_or(1, |to| out(to.map(|v| v as f32)));
                }
            }
        }
        for _ in 1..self.distance {
            p.mri_erode(&mut mask, Dst::Src)?;
        }
        Ok(mask)
    }

    /// From the atlas volume's voxels to its grid of priors.
    fn to_prior(&self, p: &mut Process) -> Result<Rows, Stop> {
        let g = &self.atlas.geometry;
        let whole = VolGeom {
            valid: 1,
            ras_good_flag: 1,
            width: g.width,
            height: g.height,
            depth: g.depth,
            xsize: g.sizes[0],
            ysize: g.sizes[1],
            zsize: g.sizes[2],
            x: g.cosines[0],
            y: g.cosines[1],
            z: g.cosines[2],
            c: g.centre,
            ..VolGeom::default()
        };
        let s = self.atlas.prior_spacing;
        let [w, h, d] = self.atlas.prior_dims.map(|n| n as i32);
        let grid = VolGeom {
            width: w,
            height: h,
            depth: d,
            xsize: whole.xsize * s,
            ysize: whole.ysize * s,
            zsize: whole.zsize * s,
            ..whole.clone()
        };
        let to_ras = p.extract_i_to_r(&whole)?;
        let from_ras = p.extract_i_to_r(&grid)?;
        let from_ras = p.inverse_of(&from_ras)?;
        let m = match from_ras {
            Some(inv) => p.matrix_multiply(Some(&inv), Some(&to_ras), None)?,
            None => return Err(Stop::Exit(1)),
        };
        let larmorx_fs_core::maths::Returned::New(m) = m else {
            return Err(Stop::Exit(1));
        };
        Ok([1, 2, 3].map(|r| [1, 2, 3, 4].map(|c| m.at(r, c))))
    }
}
