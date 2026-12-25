// SPDX-License-Identifier: Apache-2.0
//! What some options do to the samples and the atlas: the ventricles white matter's samples keep away
//! from (`-vent_spacing`, `-bigvent`; `specs/mri_em_register.md` §4a) and the atlas's means taken from
//! an ex vivo image (`-exvivo`; §2b).

use larmorx_core::defects::{FS_1441, FS_1442};
use larmorx_fs_core::mri::types;
use larmorx_fs_core::mri::volume::Mri;
use larmorx_fs_core::volume::{Dst, VolOut};
use larmorx_fs_core::{Process, Stop};

use super::affine::single;
use super::cli::{Rows, Settings, f};
use super::program::{End, line};
use super::samples::Ventricles;
use super::{intensity, model};
use crate::gca::Atlas;
use crate::names::label_name;

/// The left and the right lateral ventricle.
const LATERAL: [i32; 2] = [4, 43];

/// The prior points' distances from the lateral ventricles, where white matter's samples keep away from
/// them.
pub fn ventricles(
    p: &mut Process,
    spacing: i32,
    atlas: &Atlas,
    likely: &[u32],
) -> Result<Option<Ventricles>, Stop> {
    if spacing <= 0 {
        return Ok(None);
    }
    let [nx, ny, nz] = atlas.prior_dims;
    let mut least: Option<Vec<f32>> = None;
    for label in LATERAL {
        let mut m = p.mri_alloc(nx as i32, ny as i32, nz as i32, types::SHORT, 1, true)?;
        m.geom.xsize = atlas.prior_spacing * atlas.geometry.sizes[0];
        m.geom.ysize = atlas.prior_spacing * atlas.geometry.sizes[1];
        m.geom.zsize = atlas.prior_spacing * atlas.geometry.sizes[2];
        let mut bytes = Vec::with_capacity(2 * nx * ny * nz);
        for z in 0..nz {
            for y in 0..ny {
                for x in 0..nx {
                    let l = model::label_at(atlas, likely, atlas.prior_index(x, y, z));
                    bytes.extend_from_slice(&(l as i16).to_le_bytes());
                }
            }
        }
        m.voxels = Some(bytes);
        let far = (nx + ny + nz) as f32;
        let VolOut::New(d) = p.mri_distance_transform(&mut m, Dst::New, label, far, 1, None)?
        else {
            continue;
        };
        let v = intensity::values(&d);
        least = Some(match least {
            None => v,
            Some(old) => old.iter().zip(&v).map(|(a, b)| a.min(*b)).collect(),
        });
    }
    let Some(v) = least else {
        return Ok(None);
    };
    // in the order of the atlas's points
    let mut distance = Vec::with_capacity(v.len());
    for x in 0..nx {
        for y in 0..ny {
            distance.extend((0..nz).map(|z| v[(z * ny + y) * nx + x]));
        }
    }
    Ok(Some(Ventricles {
        distance,
        least: spacing as f32,
    }))
}

/// `-exvivo`: each label's class means made the median of the input's values at the label's nodes.
pub fn update(
    p: &mut Process,
    s: &Settings,
    atlas: &mut Atlas,
    input: &Mri,
    l: &Rows,
) -> Result<(), End> {
    let of = |m: Option<Rows>| {
        m.and_then(|m| single::inverse(&m))
            .unwrap_or(single::IDENTITY)
    };
    let (stale, own) = (of(s.start), of(Some(*l)));
    if stale != own {
        p.note(
            &FS_1441,
            "-exvivo's new means from the registration's own places (FreeSurfer's from the starting transform's)",
        );
    }
    let inverse = if p.mode().reproduce() { stale } else { own };
    let g = &input.geom;
    let extent = [g.width, g.height, g.depth];
    let image = intensity::values(input);
    let likely = model::most_likely_first(atlas);
    let [nx, ny, nz] = atlas.node_dims;
    let mut values: Vec<Vec<f32>> = Vec::new();
    let mut inside = vec![false; atlas.nodes()];
    for x in 0..nx {
        for y in 0..ny {
            for z in 0..nz {
                let at = [x, y, z].map(|v| v as f32 * atlas.node_spacing);
                let v = single::place(&inverse, at);
                if (0..3).any(|a| !(v[a] >= 0.0 && v[a] <= (extent[a] - 1) as f32)) {
                    continue;
                }
                let voxel = v.map(|v| v.round());
                let there = single::place(l, voxel);
                let point = there.map(|v| (v / atlas.prior_spacing).round());
                if (0..3).any(|a| point[a] < 0.0 || point[a] >= atlas.prior_dims[a] as f32) {
                    p.note(
                        &FS_1442,
                        "-exvivo: a node whose voxel lies outside the atlas left out",
                    );
                    if p.mode().reproduce() {
                        p.flush();
                        return Err(End::Status(139));
                    }
                    continue;
                }
                inside[atlas.node_index(x, y, z)] = true;
                let q = point.map(|v| v as usize);
                let label = likely[atlas.prior_index(q[0], q[1], q[2])] as usize;
                if values.len() <= label {
                    values.resize(label + 1, Vec::new());
                }
                let [a, b, c] = voxel.map(|v| v as usize);
                let o = (c * extent[1] as usize + b) * extent[0] as usize + a;
                values[label].push(image[o]);
            }
        }
    }
    for (label, mut v) in values.into_iter().enumerate() {
        if v.is_empty() {
            continue;
        }
        v.sort_by(f32::total_cmp);
        let n = v.len();
        let median = if n % 2 == 1 {
            v[n / 2]
        } else {
            (v[n / 2 - 1] + v[n / 2]) / 2.0
        };
        line(
            p,
            format!(
                "updating label {} to use median {}",
                label_name(label as i32),
                f("%f", f64::from(median))
            ),
        );
        let n = atlas.ninputs;
        for (node, &inside) in inside.iter().enumerate() {
            let of = atlas.class_start[node] as usize..atlas.class_start[node + 1] as usize;
            for c in of {
                if inside && usize::from(atlas.class_label[c]) == label {
                    atlas.class_mean[c * n] = median;
                }
            }
        }
    }
    Ok(())
}
