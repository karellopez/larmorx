// SPDX-License-Identifier: Apache-2.0
//! `-surface-apply-warpfield`: a surface moved by a field of displacements
//! (`specs/wb-surface-apply-warpfield.md`).

use rayon::prelude::*;

use crate::matrix::{inverse, product};
use crate::ops::affine::Spaces;
use crate::report::{Failure, Report};
use crate::sample::{Method, Places, moved};
use crate::surface::Surface;
use crate::volume::Volume;

/// Moves every vertex by the field's displacement there, in millimetres. `fnirt`: the field is one of
/// FNIRT's, in FSL's coordinates of its own grid (the first) towards an image's (the second).
pub fn apply(
    mut surface: Surface,
    mut field: Volume,
    fnirt: Option<(&Spaces, &Spaces)>,
    _report: &mut Report,
) -> Result<Surface, Failure> {
    if field.maps.len() != 3 {
        return Err(Failure(format!(
            "volume file '{}' has the wrong number of subvolumes for a warpfield",
            field.name
        )));
    }
    if field.components != 1 {
        return Err(Failure(format!(
            "volume file '{}' has multiple components, which is not allowed in a warpfield",
            field.name
        )));
    }
    if let Some((own, forward)) = fnirt {
        in_millimetres(&mut field, own, forward);
    }
    let places = Places::new(&field.grid, &surface.points, Method::Trilinear);
    if places.outside() {
        return Err(Failure::new(
            "surface exceeds the bounding box of the warpfield",
        ));
    }
    for a in 0..3 {
        let by = places.values(field.frame(a), 0.0);
        surface
            .points
            .par_iter_mut()
            .with_min_len(1 << 14)
            .zip(by)
            .for_each(|(p, d)| p[a] += d);
    }
    Ok(surface)
}

/// Makes of FNIRT's field one of displacements in millimetres.
fn in_millimetres(field: &mut Volume, own: &Spaces, forward: &Spaces) {
    let [nx, ny, _] = field.grid.dims;
    let out = product(&forward.world, &inverse(&forward.flirt));
    let n = field.grid.voxels();
    let (x, rest) = field.values.split_at_mut(n);
    let (y, z) = rest.split_at_mut(n);
    let plane = nx * ny;
    x.par_chunks_mut(plane)
        .zip(y.par_chunks_mut(plane))
        .zip(z.par_chunks_mut(plane))
        .enumerate()
        .for_each(|(k, ((x, y), z))| {
            for i in 0..plane {
                let voxel = [(i % nx) as f32, (i / nx) as f32, k as f32];
                let from = moved(&own.flirt, voxel);
                let to = moved(&out, [from[0] + x[i], from[1] + y[i], from[2] + z[i]]);
                let here = moved(&own.world, voxel);
                [x[i], y[i], z[i]] = std::array::from_fn(|a| to[a] - here[a]);
            }
        });
}
