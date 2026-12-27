// SPDX-License-Identifier: Apache-2.0
//! `mris_expand`: a surface moved outwards by a distance, or by a share of the cortex's thickness, without passing through itself
//! (`specs/mris_expand.md`). fMRIPrep's surface in the middle of the cortex is made with it.
//!
//! Every vertex is drawn towards a target of its own, in some hundred steps with ever shorter averages of the pull. A step's terms are the
//! library's; its moves, one vertex after the other and no face through another, are `mris_place_surface`'s ([`moves`]): what could be in a
//! vertex's way is found for all faces at once, and only those few are looked at in FreeSurfer's order. With a share of the thickness the
//! targets come first ([`aim`]): the point of the outer surface that belongs to each vertex, found by moving the vertices over the sphere until
//! the lines to it run side by side.

mod aim;
mod hold;
mod options;
mod push;
mod shares;
mod steps;

use std::time::Instant;

use larmorx_core::defects::{FS_2063, FS_2064};
use larmorx_fs_core::process::codes;
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::shape::{Four, Shape, columns, fours};
use larmorx_fs_surf::surface::Values;
use larmorx_fs_surf::threads::team;
use larmorx_fs_surf::{Surface, names, positions, read, values, write};

use crate::mris_curvature::text;
use options::{Call, Options, Shares, failed, parse, refused};

const PROGRAM: &str = "mris_expand";

pub(crate) fn program(p: &mut Process, argv: &[Vec<u8>]) -> Result<i32, Stop> {
    let (versions, left) = p.handle_version_option(argv, PROGRAM.as_bytes());
    if versions > 0 && left.len() == 1 {
        return Ok(0);
    }
    p.diag_init();
    let call = parse(p, left.get(1..).unwrap_or_default())?;
    let started = Instant::now();
    let threads = p.io_threads().max(1);
    team(threads, || expand(p, &call, threads, started))
}

/// What the program says it is about to do.
fn tell(p: &mut Process, c: &Call) {
    let o = &c.options;
    let how = match &o.shares {
        Some(Shares::Map(name)) => [b"by percentages in ", &name[..]].concat(),
        Some(Shares::Drawn(..)) => b"by percentages in random".to_vec(),
        None if o.share => {
            let of = text("%2.1f", 100.0 * f64::from(c.distance));
            format!("by {of}% of thickness").into_bytes()
        }
        None => format!("by {} mm", text("%2.1f", c.distance.into())).into_bytes(),
    };
    p.put_out(
        &[
            b"expanding surface ",
            c.surface,
            b" ",
            &how,
            b" and writing it to ",
            c.output,
            b"\n",
        ]
        .concat(),
    );
}

/// The surface to a file; FreeSurfer goes on when it cannot be written.
fn save(p: &mut Process, surface: &mut Surface, s: &Shape, file: &[u8]) -> Result<(), Stop> {
    p.put_out(&[b"writing expanded surface to ", file, b"...\n"].concat());
    surface.position = columns(&s.at);
    // (the middle of the box as it was last measured, before the last step)
    surface.centre = s.bounds.centre;
    if write::mris_write(p, surface, file)? != 0 {
        if p.mode().reproduce() {
            p.note(&FS_2064, "status 0 all the same");
        } else {
            p.note(&FS_2064, "status 1");
            return Err(Stop::Exit(1));
        }
    }
    Ok(())
}

fn expand(p: &mut Process, c: &Call, threads: usize, started: Instant) -> Result<i32, Stop> {
    let o = &c.options;
    tell(p, c);
    let Some(mut surface) = read::mris_read(p, c.surface, true)? else {
        return Err(failed(
            p,
            codes::NO_FILE,
            &[b"MRISread(", c.surface, b") failed"],
        ));
    };
    let mut s = Shape::measured(p, &surface, threads)?;
    if let Some(label) = &o.label {
        leave_out(&mut s, label.points().iter().map(|l| l.vno));
    }
    if o.hops > 1 {
        s.set_hops(p, o.hops)?;
    }
    let share = if o.share {
        Some(share(p, o, &surface, &mut s, c.distance)?)
    } else {
        None
    };
    if let Some(name) = &o.original {
        original(p, &surface, &mut s, name)?;
    } else {
        s.measure(p)?;
        s.store();
    }
    if o.surfaces <= 0 {
        if !p.mode().reproduce() {
            p.note(&FS_2063, "refused");
            return Err(refused(
                p,
                &format!("-n {} asks for no surface", o.surfaces),
            ));
        }
        p.note(&FS_2063, "status 0");
    }
    if surface.geometry.valid == 0
        && let Some(i) = &o.intensity
    {
        surface.geometry = i.volume.geom.clone();
    }
    steps::expand(p, o, &mut surface, &mut s, share, c)?;
    if o.surfaces == 1 {
        save(p, &mut surface, &s, c.output)?;
    }
    let seconds = started.elapsed().as_secs_f64().round() as u64;
    p.put_out(
        format!(
            "surface expansion took {} minutes and {} seconds.\n",
            seconds / 60,
            seconds % 60
        )
        .as_bytes(),
    );
    Ok(0)
}

/// What a share of the thickness is taken of: the outer surface and the sphere.
struct Share {
    pial: Vec<Four>,
    sphere: Vec<Four>,
    /// The width of the voxels its faces are looked for in, mm.
    wide: f32,
    /// Each vertex's own share.
    shares: Option<Vec<f32>>,
    /// The vertices outside the label.
    outside: Option<Vec<bool>>,
}

fn share(
    p: &mut Process,
    o: &Options,
    surface: &Surface,
    s: &mut Shape,
    distance: f32,
) -> Result<Share, Stop> {
    p.put_out(&[b"reading thickness ", &o.thickness[..], b"...\n"].concat());
    let mut thickness = Values::none(surface.mesh.vertices());
    if values::read_values(p, surface, &o.thickness, &mut thickness)? != 0 {
        return Err(failed(
            p,
            codes::NO_FILE,
            &[b"could not load thickness file"],
        ));
    }
    let mut other = surface.clone();
    if positions::read_vertex_positions(p, &mut other, &o.pial)? != 0 {
        return Err(failed(
            p,
            codes::NO_FILE,
            &[b"could not read pial vertex positions\n"],
        ));
    }
    let pial = fours(&other.position);
    let mut other = surface.clone();
    let read = positions::read_vertex_positions(p, &mut other, b"sphere")? == 0;
    let sphere = if read {
        fours(&other.position)
    } else {
        vec![[0.0; 4]; pial.len()]
    };
    let g = &surface.geometry;
    let outside = s.left_out();
    for (v, q) in pial.iter().enumerate() {
        if (0..3).all(|k| (s.at[v][k] - q[k]).abs() < f32::EPSILON) {
            s.rip(v);
        }
    }
    let wide = ((g.xsize + g.ysize) + g.zsize) / 3.0;
    let shares = shares::shares(p, o, s, distance)?;
    Ok(Share {
        pial,
        sphere,
        wide,
        shares,
        outside,
    })
}

/// The vertices that are not among some left out, and the faces that have one of them.
fn leave_out(s: &mut Shape, kept: impl Iterator<Item = i32>) {
    let mut there = vec![false; s.vertices()];
    for v in kept {
        if let Some(t) = usize::try_from(v).ok().and_then(|v| there.get_mut(v)) {
            *t = true;
        }
    }
    let mesh = s.mesh.clone();
    for v in (0..there.len()).filter(|&v| !there[v]) {
        s.rip(v);
    }
    for (f, face) in mesh.faces().iter().enumerate() {
        if face.iter().any(|&v| !there[v as usize]) {
            s.rip_face(f);
        }
    }
}

/// `-o`: the areas and angles of another surface kept as the original ones (`MRISreadOriginalProperties`, `specs/freesurfer-surfio.md`
/// §124.7).
fn original(p: &mut Process, surface: &Surface, s: &mut Shape, name: &[u8]) -> Result<(), Stop> {
    let mut other = surface.clone();
    let kind = s.kind;
    s.kind = larmorx_fs_surf::shape::form::PATCH;
    if positions::read_vertex_positions(p, &mut other, name)? != 0 {
        let t = [
            b"MRISreadOriginalProperties: could not read surface file ",
            name,
        ]
        .concat();
        p.error_printf(codes::BAD_FILE, &t);
        // (the surface stays a patch, and has no original measures)
        return Ok(());
    }
    let at = s.at.clone();
    s.place(fours(&other.position));
    s.measure(p)?;
    s.measure_triangles(p);
    s.store();
    s.kind = kind;
    s.place(at);
    s.measure(p)?;
    s.measure_triangles(p);
    s.totals.original_area = s.totals.area;
    Ok(())
}

/// The name of one of several surfaces: `<lh|rh>.<b><number>`.
fn numbered(surface: &Surface, output: &[u8], k: i32) -> Vec<u8> {
    let last = names::last_part(output);
    let dot = last.iter().position(|&b| b == b'.');
    let base = dot.map_or(&b"expanded"[..], |i| &last[i + 1..]);
    [
        surface.hemisphere.prefix(),
        base,
        format!("{k:03}").as_bytes(),
    ]
    .concat()
}
