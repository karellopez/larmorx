// SPDX-License-Identifier: Apache-2.0
//! `-TWM <file>`: points put by hand into the temporal lobe's white matter, which the label term (§4.8) takes for
//! its border below the hippocampus; and the volume of them carried to the atlas, `twm.morphed.mgz`.

use larmorx_core::defects::FS_2322;
use larmorx_fs_core::Process;
use larmorx_fs_core::mri::{Mri, types};
use rayon::prelude::*;

use crate::ca::{map, moved};
use crate::em::affine::single;
use crate::em::cli::Rows;
use crate::em::intensity;
use crate::em::program::{End, file_name, named};
use crate::gca::Atlas;
use crate::mgh::Place;
use crate::model;
use crate::reg::P3;

/// The input's voxels that hold a point (x fastest).
pub(crate) struct Points {
    pub marked: Vec<bool>,
    pub dims: [usize; 3],
}

impl Points {
    /// Whether the voxel nearest to `v` holds one.
    pub fn at(&self, v: P3) -> bool {
        let q = v.map(|c| c.round());
        if (0..3).any(|a| q[a] < 0.0 || q[a] >= self.dims[a] as f64) {
            return false;
        }
        let [x, y, z] = q.map(|c| c as usize);
        self.marked[(z * self.dims[1] + y) * self.dims[0] + x]
    }
}

/// The points of the file `name` (none after its message where it does not open), with the program's line. `aligned`:
/// whether a transform laid the atlas on the image.
pub(crate) fn read(
    p: &mut Process,
    name: &[u8],
    input: &Mri,
    aligned: bool,
    place: &Place,
) -> Result<Points, End> {
    p.flush();
    let points = p
        .mri_read_control_points(&file_name(name, place))?
        .unwrap_or_default();
    let many = points.points.len();
    named(
        p,
        &format!("{many} temporal lobe white matter control points read from file "),
        name,
        "",
    );
    let g = &input.geom;
    let dims = [g.width, g.height, g.depth].map(|v| v.max(0) as usize);
    let to_space = if points.use_real_ras != 0 {
        p.vg_i_to_r(&g.copied())?
    } else {
        p.vox2ras_tkreg(&g.copied())?
    };
    let mut marked = vec![false; dims.iter().product()];
    if let Some(to_voxel) = moved::made(p.matrix_inverse(Some(&to_space), None)?) {
        let l = moved::rows(&to_voxel);
        for v in &points.points {
            let q = single::place(&l, v.map(|c| c as f32)).map(|c| f64::from(c).round());
            if (0..3).all(|a| q[a] >= 0.0 && q[a] < dims[a] as f64) {
                let [x, y, z] = q.map(|c| c as usize);
                marked[(z * dims[1] + y) * dims[0] + x] = true;
            }
        }
    }
    if many > 0 && !aligned {
        p.note(
            &FS_2322,
            "-TWM without -T: the atlas laid on the image as it is",
        );
        if p.mode().reproduce() {
            p.flush();
            return Err(End::Status(139));
        }
    }
    Ok(Points { marked, dims })
}

/// The first image made white matter at the points: the mean of the class that the atlas has there for the white
/// matter of the side whose labels' priors there have the larger sum (right where they are equal), 100 without one.
/// `l`: the image's voxels to the atlas's.
pub(crate) fn fill(points: &Points, input: &mut Mri, atlas: &Atlas, l: &Rows) {
    let point = map::prior_points_linear(l, points.dims, atlas);
    let white = |o: usize| -> f32 {
        let at = point[o] as usize;
        if at >= atlas.priors() {
            return 100.0;
        }
        let [_, py, pz] = atlas.prior_dims;
        let node = atlas.node_index(
            atlas.node_of_prior(at / (py * pz), 0),
            atlas.node_of_prior(at / pz % py, 1),
            atlas.node_of_prior(at % pz, 2),
        );
        let listed = atlas.prior_start[at] as usize..atlas.prior_start[at + 1] as usize;
        let sum = |of: &[u16]| -> f32 {
            let own = listed
                .clone()
                .filter(|&e| of.contains(&atlas.prior_label[e]));
            own.map(|e| atlas.prior_value[e]).sum()
        };
        let left = sum(&model::LEFT_LABELS) > sum(&model::RIGHT_LABELS);
        let side = if left { 2 } else { 41 };
        let class = atlas.class_of(node, side);
        class.map_or(100.0, |c| atlas.class_mean[c * atlas.ninputs])
    };
    let size = (input.bytes_per_vox as usize).max(1);
    if let Some(voxels) = input.voxels.as_deref_mut() {
        for (o, _) in points.marked.iter().enumerate().filter(|(_, m)| **m) {
            let mut value = Vec::new();
            intensity::store(&mut value, white(o), input.kind);
            voxels[o * size..][..size].copy_from_slice(&value[..size]);
        }
    }
}

/// The points carried to the atlas through the morph's positions `pos` (`specs/freesurfer-io.md` §157, the nearest
/// voxel), written as `twm.morphed.mgz`.
pub(crate) fn write(
    p: &mut Process,
    points: &Points,
    (pos, grid): (&[P3], [usize; 3]),
    atlas: &Atlas,
    place: &Place,
) -> Result<(), End> {
    let g = &atlas.geometry;
    let [w, h, d] = [g.width, g.height, g.depth].map(|v| v.max(0) as usize);
    let step = atlas.prior_spacing;
    let mut out = vec![0u8; w * h * d];
    out.par_chunks_mut((w * h).max(1))
        .enumerate()
        .for_each(|(z, slice)| {
            for (o, out) in slice.iter_mut().enumerate() {
                let at = [o % w, o / w, z].map(|v| v as f32 / step);
                if (0..3).any(|a| at[a] >= grid[a] as f32) {
                    continue;
                }
                let low = at.map(|v| v as usize);
                let mut to = [0.0f64; 3];
                for corner in 0..8 {
                    let up = [corner >> 2 & 1, corner >> 1 & 1, corner & 1];
                    let (mut weight, mut n) = (1.0f32, [0usize; 3]);
                    for a in 0..3 {
                        let far = at[a] - low[a] as f32;
                        weight *= if up[a] == 1 { far } else { 1.0 - far };
                        n[a] = (low[a] + up[a]).min(grid[a] - 1);
                    }
                    let v = pos[(n[0] * grid[1] + n[1]) * grid[2] + n[2]];
                    for a in 0..3 {
                        to[a] += f64::from(weight) * v[a];
                    }
                }
                let to = to.map(|v| f64::from(v as f32));
                let inside = to[0] > -1.0 && to[1] > -1.0 && to[2] > 0.0;
                if inside && points.at(to) {
                    *out = 1;
                }
            }
        });
    let mut m = p.mri_alloc_sequence(w as i32, h as i32, d as i32, types::UCHAR, 1)?;
    let v = &mut m.geom;
    [v.x, v.y, v.z] = g.cosines;
    v.c = g.centre;
    p.mri_set_resolution(&mut m, g.sizes[0], g.sizes[1], g.sizes[2])?;
    m.voxels = Some(out);
    p.mri_write(&mut m, &file_name(b"twm.morphed.mgz", place), 0)?;
    Ok(())
}
