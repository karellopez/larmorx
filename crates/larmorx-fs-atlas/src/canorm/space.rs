// SPDX-License-Identifier: Apache-2.0
//! Where a voxel of the head falls in the atlas and where a point of the atlas's prior grid falls in
//! the head (`specs/mri_ca_normalize.md` §6.1), through a linear transform or a morph.

use larmorx_fs_core::io::morphs::GcaMorph;
use larmorx_fs_core::io::transform::{Map, Transform};
use larmorx_fs_core::mri::geom::VolGeom;
use larmorx_fs_core::mri::lta::lta_type;
use larmorx_fs_core::mri::volume::Mri;
use larmorx_fs_core::process::codes;
use larmorx_fs_core::{Process, Stop};

use crate::ca::moved::{made, rows};
use crate::em::affine::single;
use crate::em::cli::Rows;
use crate::em::intensity;
use crate::em::program::{End, fatal};
use crate::gca::{Atlas, c_int};

/// The way from the head to the atlas's voxels.
enum There {
    Linear(Rows),
    /// The morph's inverse: each voxel's place in the morph's grid, and the grid's spacing.
    Morph([Vec<f32>; 3], f32),
}

/// The way back.
enum Back {
    /// From a prior point to the head's voxels.
    Linear(Rows),
    /// From a prior point to the atlas's voxels; then the morph's nodes.
    Morph(Rows, Box<GcaMorph>),
}

/// Both ways between a head and an atlas.
pub struct Space {
    pub dims: [usize; 3],
    prior: [usize; 3],
    /// Each prior point's node on every axis.
    node: [Vec<u16>; 3],
    nodes: [usize; 3],
    to_prior: Rows,
    there: There,
    back: Back,
}

/// To the nearest whole number, halves away from 0.
#[inline(always)]
pub fn nint(v: f32) -> i32 {
    let v = f64::from(v);
    (if v >= 0.0 { v + 0.5 } else { v - 0.5 }) as i32
}

/// A prior point near a voxel: inside the grid, and whether it had to be moved there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Near {
    pub point: [usize; 3],
    pub outside: bool,
}

/// The error of a transform that does not go from voxels to voxels.
fn needs_voxels(p: &mut Process, who: &str) -> End {
    let text = format!("{who}: needs vox-to-vox transform");
    fatal(p, codes::BAD_PARM, text.as_bytes())
}

impl Space {
    /// The ways between `head` and `atlas` by `t`, whose inverse has been made.
    pub fn new(p: &mut Process, atlas: &Atlas, head: &Mri, t: Transform) -> Result<Space, End> {
        let g = &atlas.geometry;
        let grid = |extent: [i32; 3], by: f32| VolGeom {
            valid: 1,
            width: extent[0],
            height: extent[1],
            depth: extent[2],
            xsize: g.sizes[0] * by,
            ysize: g.sizes[1] * by,
            zsize: g.sizes[2] * by,
            x: g.cosines[0],
            y: g.cosines[1],
            z: g.cosines[2],
            c: g.centre,
            ..Default::default()
        };
        let template = grid([g.width, g.height, g.depth], 1.0);
        let points = grid(atlas.prior_dims.map(|v| v as i32), atlas.prior_spacing);
        let to_prior = Space::between(p, &template, &points, false)?;
        let to_template = Space::between(p, &points, &template, true)?;
        let extent = [head.geom.width, head.geom.height, head.geom.depth];
        let (there, back) = match t.map {
            Map::Array(array) => {
                if array.kind != lta_type::LINEAR_VOX_TO_VOX {
                    return Err(needs_voxels(p, "GCApriorToSourceVoxelFloat"));
                }
                let first = |x: &[larmorx_fs_core::mri::lta::LinearTransform]| {
                    x.first().and_then(|x| x.m_l.as_ref().map(rows))
                };
                let there = first(&array.xforms).unwrap_or(single::IDENTITY);
                let inverse = first(&array.inv_xforms).unwrap_or(single::IDENTITY);
                let m = p.matrix_multiply_d(
                    Some(&crate::ca::moved::matrix(&inverse)),
                    Some(&crate::ca::moved::matrix(&to_template)),
                    None,
                )?;
                let back = made(m).map_or(single::IDENTITY, |m| rows(&m));
                (There::Linear(there), Back::Linear(back))
            }
            Map::Morph(morph) => {
                let index = match morph.index() {
                    Some(v) => [0, 1, 2].map(|a| intensity::values(&v[a])),
                    None => [const { Vec::new() }; 3],
                };
                (
                    There::Morph(index, morph.spacing as f32),
                    Back::Morph(to_template, morph),
                )
            }
        };
        Ok(Space {
            dims: extent.map(|v| v.max(0) as usize),
            prior: atlas.prior_dims,
            node: [0, 1, 2].map(|a| {
                (0..atlas.prior_dims[a])
                    .map(|v| atlas.node_of_prior(v, a) as u16)
                    .collect()
            }),
            nodes: atlas.node_dims,
            to_prior,
            there,
            back,
        })
    }

    /// The matrix from the voxels of `a` to those of `b`; `wide`: each product summed in double precision.
    fn between(p: &mut Process, a: &VolGeom, b: &VolGeom, wide: bool) -> Result<Rows, Stop> {
        let from = p.extract_i_to_r(a)?;
        let to = p.extract_r_to_i(b)?;
        let m = if wide {
            p.matrix_multiply_d(to.as_ref(), Some(&from), None)?
        } else {
            p.matrix_multiply(to.as_ref(), Some(&from), None)?
        };
        Ok(made(m).map_or(single::IDENTITY, |m| rows(&m)))
    }

    /// The prior point nearest to a place on the head's grid, which may lie outside it.
    pub fn near_any(&self, v: [i32; 3]) -> Near {
        match &self.there {
            There::Linear(l) => self.near_place(single::place(l, v.map(|v| v as f32))),
            There::Morph(..) => {
                self.near([0, 1, 2].map(|a| v[a].clamp(0, self.dims[a] as i32 - 1) as usize))
            }
        }
    }

    /// The prior point nearest to a voxel of the head.
    #[inline(always)]
    pub fn near(&self, v: [usize; 3]) -> Near {
        self.near_place(match &self.there {
            There::Linear(l) => single::place(l, v.map(|v| v as f32)),
            There::Morph(index, spacing) => {
                let o = (v[2] * self.dims[1] + v[1]) * self.dims[0] + v[0];
                [0, 1, 2].map(|a| index[a].get(o).copied().unwrap_or(0.0) * spacing)
            }
        })
    }

    /// The prior point nearest to a place in the atlas's voxels.
    #[inline(always)]
    fn near_place(&self, at: [f32; 3]) -> Near {
        let q = single::place(&self.to_prior, at).map(nint);
        let mut near = Near {
            point: [0; 3],
            outside: false,
        };
        for a in 0..3 {
            let inside = q[a].clamp(0, self.prior[a] as i32 - 1);
            near.outside |= inside != q[a];
            near.point[a] = inside as usize;
        }
        near
    }

    /// The node of a prior point (its place in the atlas's nodes).
    #[inline(always)]
    pub fn node(&self, point: [usize; 3]) -> usize {
        let n = self.node_at(point);
        (n[0] * self.nodes[1] + n[1]) * self.nodes[2] + n[2]
    }

    #[inline(always)]
    pub fn node_at(&self, point: [usize; 3]) -> [usize; 3] {
        [0, 1, 2].map(|a| usize::from(self.node[a][point[a]]))
    }

    /// Where a prior point falls in the head, in voxels.
    pub fn place(&self, point: [i32; 3]) -> [f32; 3] {
        let v = point.map(|v| v as f32);
        match &self.back {
            Back::Linear(m) => single::place(m, v),
            Back::Morph(to_template, morph) => {
                let at = single::place(to_template, v).map(|v| c_int(f64::from(v)));
                let grid = morph.grid();
                let n = [0, 1, 2].map(|a| (at[a] / morph.spacing).min(grid[a] - 1).max(0) as usize);
                let i = (n[0] * grid[1] as usize + n[1]) * grid[2] as usize + n[2];
                morph.node(i).now.map(|v| v as f32)
            }
        }
    }

    /// The voxel a prior point falls on, where it falls between the head's first and last voxels.
    pub fn strictly(&self, point: [i32; 3]) -> Option<[i32; 3]> {
        let v = self.place(point);
        let beyond = |a: usize| v[a] < 0.0 || v[a] > self.dims[a] as f32 - 1.0;
        if beyond(0) || beyond(1) || beyond(2) {
            return None;
        }
        Some(v.map(nint))
    }

    /// The voxel nearest to a prior point, where the head has it.
    pub fn nearest(&self, point: [i32; 3]) -> Option<[i32; 3]> {
        let v = self.place(point).map(nint);
        (0..3)
            .all(|a| v[a] >= 0 && v[a] < self.dims[a] as i32)
            .then_some(v)
    }
}
