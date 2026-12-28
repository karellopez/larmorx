// SPDX-License-Identifier: Apache-2.0
//! `--fit`: a surface moved by its edges' forces, a repulsion and a pull back to where it began
//! (`specs/freesurfer-mris-place-surface.md` §12, `specs/mris_place_surface.md` §10.2).

use larmorx_core::cscan::{sscanf_f64, sscanf_i32};
use larmorx_core::defects::{FS_1554, FS_1558, FS_1868, FS_1869};
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::shape::{Shape, columns};
use larmorx_fs_surf::{read, write};

use super::edges::Edges;
use super::grid::{Grid, Way};
use super::position::{Held, Scale, position};
use super::pull::{Field, Terms};
use super::targets::Target;
use super::{crash, quality, refuse, text};

/// The most steps each time.
const STEPS: i32 = 10;

pub(crate) fn program(p: &mut Process, args: &[Vec<u8>], threads: usize) -> Result<i32, Stop> {
    let [
        surface,
        volume,
        _,
        location,
        hinge,
        stretch,
        repulsion,
        times,
        out,
        ..,
    ] = args
    else {
        p.put_out(b"ERROR: usage --fit inputsurf mri targsurf loc hin nzr rep iters outsurf\n");
        return Ok(1);
    };
    p.note(
        &FS_1869,
        "the target surface is not read: every vertex is pulled back to where it began",
    );
    let weight = |v: &[u8]| sscanf_f64(v).unwrap_or(0.0) as f32;
    let terms = Terms {
        intensity: 0.0,
        location: weight(location),
        curvature: 0.0,
        spring: 0.0,
        stretch: weight(stretch),
        hinge: weight(hinge),
        tangential_spring: 0.0,
        normal_spring: 0.0,
        repulsion: weight(repulsion),
        other_repulsion: 0.0,
        longest: super::options::LONGEST,
    };
    let times = match sscanf_i32(times) {
        Some(n) => n,
        None => {
            let how = if p.mode().reproduce() { "0" } else { "refused" };
            p.note(&FS_1554, how);
            if !p.mode().reproduce() {
                return Err(refuse(p, "the count of --fit's times is not a number"));
            }
            0
        }
    };
    let Some(mut surface) = read::mris_read(p, surface, true)? else {
        p.note(&FS_1868, "the surface does not read");
        return Err(crash(p, "--fit needs the surface to move"));
    };
    let brain = crate::volumes::read_whole(p, volume)?;
    let mut s = Shape::measured(p, &surface, threads)?;
    s.set_hops(p, 1)?;
    s.measure(p)?;
    // (without a volume FreeSurfer goes on, and crashes at the first positioning)
    if brain.is_none() {
        p.note(&FS_1868, "the volume does not read");
        if !p.mode().reproduce() {
            return Ok(1);
        }
    }
    quality::tell_after(p, &s, None);
    let mut before = s.at.clone();
    let edges = Edges::new(&s);
    let long = edges.resting_length(&s).unwrap_or(0.0);
    if terms.stretch > 0.0 {
        p.put_out(format!("edge len {}\n", text("%g", long.into())).as_bytes());
    }
    let edges = (edges, long);
    let targets: Vec<Target> = (s.at.iter())
        .map(|q| Target {
            value: 0.0,
            at: [q[0], q[1], q[2]],
            ..Target::NONE
        })
        .collect();
    let mut refused = vec![false; s.vertices()];
    let mut made = vec![[0.0; 4]; s.vertices()];
    let mut count = 0;
    let mut held = Held::default();
    for time in 1..=times {
        let Some(brain) = &brain else {
            return Err(crash(p, "--fit needs its volume"));
        };
        p.put_out(format!("#@# nthiter {time} ====================================\n").as_bytes());
        let g = &brain.geom;
        let field = Field {
            volume: &Grid::new(p, brain, |v| v)?,
            way: &Way::new(p, &surface.geometry, brain)?,
            voxel: g.xsize.min(g.ysize).min(g.zsize).into(),
            across: super::across(&surface.geometry),
            bounded: p.mode().reproduce(),
        };
        let scale = Scale {
            sigma: 0.0,
            averages: 0,
            steps: STEPS,
            first: time == 1,
            shorten: false,
        };
        let side = surface.hemisphere.code();
        let last = position(
            p,
            &mut s,
            &field,
            &terms,
            &targets,
            scale,
            None,
            Some(&edges),
            &mut refused,
            &mut made,
            side,
            &mut count,
            &mut held,
            None,
        )?;
        // (the hinges measure the edges at every pull, and the corners' lines take the edges as they were measured last)
        if terms.hinge > 0.0 && !last.is_empty() {
            before = last;
        }
        quality::tell_after(p, &s, Some(&before));
        before.clone_from(&s.at);
    }
    quality::tell_after(p, &s, Some(&before));
    surface.position = columns(&s.at);
    if write::mris_write(p, &surface, out)? != 0 {
        if p.mode().reproduce() {
            p.note(&FS_1558, "status 0");
            return Ok(0);
        }
        p.note(&FS_1558, "status 1");
        return Ok(1);
    }
    Ok(0)
}
