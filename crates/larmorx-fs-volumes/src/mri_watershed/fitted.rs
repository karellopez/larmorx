// SPDX-License-Identifier: Apache-2.0
//! The template deformation (`specs/mri_watershed.md` §5): the brain as what a sphere holds that was fitted to the basins,
//! then to the tissues.

use larmorx_fs_core::mri::VolGeom;
use larmorx_fs_core::{Process, Stop};

use super::balloon::{Balloon, Grid, Until, along, held, reach, three};
use super::basins::Watershed;
use super::guide::Guide;
use super::options::{Options, Template};
use super::tissues;
use super::{Size, error};
use crate::text::doubles;

/// The brain of the input by the last surface: 1 inside.
#[allow(clippy::too_many_arguments)]
pub fn fitted(
    p: &mut Process,
    o: &Options,
    found: &Watershed,
    [input, weighted]: [&[u8]; 2],
    size: Size,
    geometry: &VolGeom,
    guide: Option<&Guide>,
    threads: usize,
) -> Result<Vec<u8>, Stop> {
    let mut source = input.to_vec();
    if found.scale != 1.0 {
        for v in &mut source {
            *v = (found.scale * f32::from(*v)).min(255.0) as u8;
        }
    }
    if let (Some(guide), true, Some(weight)) = (guide, o.weighted, o.weight) {
        p.put_out(b"Weighting the input with prior template \n");
        guide.weigh(&mut source, size, weight, threads);
    }
    p.put_out(b"\n****************TEMPLATE DEFORMATION****************\n");
    let grid = Grid::of(p, geometry, o.surface_ras)?;
    let mut coarse = Balloon::read(p, "ic4.tri", grid.clone())?;
    let brain = found.brain();
    let (mut centre, mut radius) = reach(p, &brain, size)?;
    if radius < 30 {
        let w = &found.white;
        if w.value == 110 && w.max == 110 && w.variance == 5 {
            return Err(error(p, "\n Watershed Error !\n"));
        }
        let text = "\n Watershed Error... Try with the T1-weighted volume\n";
        return Err(error(p, text));
    }
    let [x, y, z] = centre.map(|v| v as i32);
    p.put_out(
        format!("\n      second estimation of the COG coord: x={x},y={y}, z={z}, r={radius}")
            .as_bytes(),
    );
    if let Some([x, y, z]) = o.centre {
        centre = [x, y, z].map(f64::from);
        p.put_out(format!("\n      modification of the brain COG: x={x} y={y} z={z}").as_bytes());
    }
    if let Some(r) = o.radius {
        radius = r;
        p.put_out(format!("\n      modification of the brain radius to {r}").as_bytes());
    }
    let middle = to_surface(&grid, centre);
    let scale = (0.8 * f64::from(radius)) as f32;
    coarse.place([scale; 3], middle);
    let until = Until {
        measure: 5.0,
        least: 20,
        most: 150,
        more: 9,
    };
    let inside = |b: &Balloon, at: [f32; 3]| b.grid.value(&brain, at) != 0;
    let passes = coarse.fit(
        p,
        &until,
        |b, v, around, _| {
            let (x, n) = (three(&b.shape.at[v]), three(&b.shape.normal[v]));
            let out = (1..=10).rev().any(|h| inside(b, along(x, h as f32, n)));
            let within = (1..15).all(|h| inside(b, along(x, -(h as f32), n)));
            let a = if out { 0.0 } else { -1.0 };
            let f = 0.2 * a + (f64::from(u8::from(within)) - 0.1);
            let t = held(around.tangent);
            [0, 1, 2].map(|k| {
                (0.8 * f64::from(t[k]) + 0.7 * f64::from(around.normal[k]) + f * f64::from(n[k]))
                    as f32
            })
        },
        |_, _, _| Ok(()),
    )?;
    p.put_out(format!("{passes} iterations").as_bytes());
    if o.template == Template::First {
        return Ok(held_by(p, &coarse, input, geometry));
    }
    let split = guide.filter(|_| o.regions);
    let regions = tissues::regions(p, &coarse, split);
    let basins = found.counts(weighted);
    let (tissues, csf) = tissues::measure(
        p,
        o,
        &coarse,
        &source,
        found,
        &basins,
        &regions,
        split.is_some(),
    )?;
    let outside = coarse.outside(0.0);
    outside.places().for_each(|k| source[k] = 0);
    p.put_out(b"\n      mri_strip_skull: done peeling brain");
    let _ = (tissues, csf);
    Ok(brain)
}

/// What a surface holds, and how much (§5.0.3).
fn held_by(p: &mut Process, b: &Balloon, input: &[u8], g: &VolGeom) -> Vec<u8> {
    let outside = b.outside(0.0);
    p.put_out(b"\n      mri_strip_skull: done peeling brain");
    let mut on = vec![1u8; input.len()];
    outside.places().for_each(|k| on[k] = 0);
    let n = on.iter().filter(|&&v| v != 0).count();
    let voxel = f64::from(g.xsize * g.ysize * g.zsize);
    p.put_out(&doubles(
        &format!("\n\nBrain Size = {n} voxels, voxel volume = %2.3f mm3\n           = %.0f mmm3 = %.3f cm3\n"),
        &[voxel, n as f64 * voxel, f64::from(n as f32 / 1000.0) * voxel],
    ));
    on
}

/// A place in voxels as the surface's coordinates.
fn to_surface(grid: &Grid, at: [f64; 3]) -> [f64; 3] {
    let [x, y, z] = at.map(|v| v as f32);
    grid.to_surface
        .map(|r| f64::from(((r[0] * x + r[1] * y) + r[2] * z) + r[3]))
}
