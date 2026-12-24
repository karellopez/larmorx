// SPDX-License-Identifier: Apache-2.0
//! Targets from elsewhere than the image's borders: a segmentation the surface shall lie around (`--cover-seg`), the darkest place along
//! each normal (`--cbv-zero`): `specs/freesurfer-mris-place-surface.md` §15.3, §15.4.

use larmorx_fs_core::mri::{Mri, VolGeom, types};
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::shape::Shape;
use larmorx_fs_surf::threads::{each, pieces};

use super::grid::{Grid, Voxel, Way};
use super::inside;
use super::options::Kind;
use super::targets::Target;
use super::text;

/// How far the distances go, voxels.
const FAR: f32 = 20.0;
/// What a voxel's distance is made larger by, so that its slope is one a border of the image could have.
const STEEP: [f64; 2] = [100.0, 5.0];
/// The places along a normal, mm.
const FIRST: f64 = -2.0;
const LAST: f64 = 5.0;

/// The labels of one side that a surface of its hemisphere has inside it, and those of both.
const LEFT: [i32; 12] = [2, 10, 11, 12, 13, 28, 4, 25, 26, 78, 81, 30];
const RIGHT: [i32; 12] = [41, 49, 50, 51, 52, 60, 43, 57, 58, 79, 82, 62];
const BOTH: [i32; 3] = [16, 14, 77];

/// The signed distances to what the surface shall hold, below 0 inside, as the volume its targets are looked for in.
pub(crate) fn around(
    p: &mut Process,
    labels: &Mri,
    side: i32,
    kind: Kind,
    surface: &VolGeom,
) -> Result<(Grid<f32>, Way), Stop> {
    let which = if kind == Kind::White { 1 } else { 2 };
    p.put_out(
        format!("MRIScoverSeg(): hemi={side}, surftype={which}\n  Creating distance transform volume from segmentation\n")
            .as_bytes(),
    );
    let (own, cortex) = if side == 0 { (LEFT, 3) } else { (RIGHT, 42) };
    let held =
        |l: i32| own.contains(&l) || BOTH.contains(&l) || (kind == Kind::Pial && l == cortex);
    let g = &labels.geom;
    let mut m = p.mri_alloc(g.width, g.height, g.depth, types::UCHAR, 1, true)?;
    p.mri_copy_header(labels, Some(&mut m))?;
    m.ct = None;
    let seen = Grid::new(p, labels, |v| v)?;
    m.voxels = Some(
        seen.voxels
            .iter()
            .map(|&v| u8::from(held(v as i32)))
            .collect(),
    );
    let mut map = inside::from_label(p, surface, &mut m, 1, FAR)?;
    let steep = (STEEP[usize::from(kind == Kind::Pial)] / f64::from(g.xsize)) as f32;
    for v in &mut map.grid.voxels {
        *v *= steep;
    }
    map.grid.outside = FAR.into();
    Ok((map.grid, map.way))
}

/// Every vertex free, its target where the volume is nearest to 0 along its normal, and the value 0.
pub(crate) fn darkest<T: Voxel>(
    p: &mut Process,
    s: &mut Shape,
    volume: &Grid<T>,
    way: &Way,
    voxel: f32,
    targets: &mut [Target],
) {
    s.release_all();
    let step = f64::from(voxel) / 2.0;
    let mut places = Vec::new();
    let mut d = FIRST;
    while d <= LAST {
        places.push(d);
        d += step;
    }
    let shown = text("%g", step);
    p.put_out(
        format!("Forcing CBV to be 0\nCBVplaceConst(): dmin -2 dmax 5 dstep {shown}\nMRISsampleProfile(): -2 5 {shown} -1 1 {}\n", places.len())
            .as_bytes(),
    );
    let s = &*s;
    each(s.threads, pieces(targets, 1024), |(first, targets)| {
        for (i, t) in targets.iter_mut().enumerate() {
            let (at, n) = (&s.at[first + i], &s.normal[first + i]);
            let mut least = f32::INFINITY;
            *t = Target {
                value: 0.0,
                ..Target::NONE
            };
            for &d in &places {
                let q = std::array::from_fn(|k| f64::from(at[k]) + d * f64::from(n[k]));
                let v = (volume.at(way.of(q)) as f32).abs();
                if v < least {
                    least = v;
                    t.distance = d as f32;
                    t.at = q.map(|c| c as f32);
                }
            }
        }
    });
}
