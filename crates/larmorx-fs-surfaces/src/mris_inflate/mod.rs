// SPDX-License-Identifier: Apache-2.0
//! `mris_inflate` (`specs/freesurfer-mris-inflate.md`, `specs/mris_inflate.md`): a folded surface made smooth while near vertices keep
//! their distances, and how far each vertex moved along its normal: the sulcal depth.
//!
//! Sixty steps of the same few loops. [`Inflation`] is the program as the specification words it, term by term, for every option;
//! `fast` makes recon-all's calls: the same numbers from one loop over sixteen vertices side by side.

use std::sync::Arc;
use std::time::Instant;

use larmorx_core::defects::{FS_629, FS_1883};
use larmorx_fs_core::process::codes;
use larmorx_fs_core::volume::talairach::transform_with_matrix;
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::shape::{Four, Shape, columns, fours};
use larmorx_fs_surf::threads::team;
use larmorx_fs_surf::{Hemisphere, Mesh, Surface, kind, names, read, terms, values, write};

mod explode;
mod fast;
pub(crate) mod inflation;
pub(crate) mod line;
pub(crate) mod log;
mod options;
mod sphere;
mod watch;

use inflation::Inflation;
use log::Records;
pub(crate) use options::text;
use options::{Options, parse};

const PROGRAM: &str = "mris_inflate";
const HELP: &[u8] = include_bytes!("help.txt");

/// The command line.
pub(crate) fn program(p: &mut Process, argv: &[Vec<u8>]) -> Result<i32, Stop> {
    let started = Instant::now();
    let whole: Vec<&[u8]> = argv.iter().map(Vec::as_slice).collect();
    let command = p.all_info(&whole, PROGRAM.as_bytes());
    let (versions, left) = p.handle_version_option(argv, PROGRAM.as_bytes());
    if versions > 0 && left.len() == 1 {
        return Ok(0);
    }
    p.diag_init();
    let (o, names) = parse(p, left.get(1..).unwrap_or_default())?;
    let [input, output, ..] = names else {
        p.put_out(HELP);
        return Ok(1);
    };
    if !o.save_sulc {
        p.put_out(b"Not saving sulc\n");
    }
    let threads = match o.threads {
        Some(n) => n.max(1) as usize,
        None => p.io_threads(),
    };

    p.put_out(&[b"Reading ", &input[..], b"\n"].concat());
    p.flush();
    let Some(mut surface) = read::mris_read(p, input, true)? else {
        let t = [b"mris_inflate: could not read surface file ", &input[..]].concat();
        p.error_exit(codes::NO_FILE, &t)?;
        return Ok(1);
    };
    match o.side {
        Some(0) => surface.hemisphere = Hemisphere::Left,
        Some(_) => surface.hemisphere = Hemisphere::Right,
        None => {}
    }
    let mut steps = o.steps;
    let width = surface.geometry.xsize;
    if width > 0.0 && f64::from(width) < 0.8 {
        steps = p.nint(f64::from(steps as f32 / width));
        p.put_out(format!("resetting # of iterations to {steps} for highres volume\n").as_bytes());
    }
    surface.commands.push(command);

    let whole = surface.kind != kind::QUADRANGLE && surface.ripped.is_none();
    let ordinary = plan(p, &o, steps).filter(|_| whole).and_then(|plan| {
        let at = fours(&surface.position);
        team(threads, || {
            fast::inflate(&surface.mesh, &at, &plan, threads)
        })
    });
    let (mut shape, mut depth, mut patches) = if let Some(done) = ordinary {
        let read = Shape::bare(surface.mesh.clone(), fours(&surface.position));
        tell_size(p, read.mean_radius(), done.original_area);
        p.put_out(done.progress.text.as_bytes());
        p.put_out(b"\ninflation complete.\n");
        let mut shape = Shape::bare(surface.mesh.clone(), done.at);
        shape.totals.area = done.area;
        shape.totals.original_area = done.original_area;
        (shape, done.depth, Some(done.patches))
    } else {
        let mut shape = Shape::measured(p, &surface, threads)?;
        if o.talairach {
            to_talairach(p, &surface, &mut shape)?;
        }
        tell_size(p, shape.mean_radius(), shape.totals.area);
        let mut run = Inflation::new(p, shape, &o, steps);
        run.side = surface.hemisphere;
        run.records = o
            .every
            .map(|every| Records::new(&o, every, &surface, input, output));
        run.quadrangles = surface.kind == kind::QUADRANGLE;
        run.prepare(p)?;
        if o.weights.sphere.abs() < f64::from(f32::EPSILON) || o.explode.is_some() {
            run.inflate(p)?;
        } else {
            run.make_sphere(p)?;
        }
        if run.done > 0 && o.weights.sphere.abs() < f64::from(f32::EPSILON) {
            forget_faces(&mut surface);
        }
        (run.shape, run.depth, None)
    };

    p.put_err(&[b"writing inflated surface to ", &output[..], b"\n"].concat());
    surface.face_normal = (!o.rescale).then(|| {
        // (nothing measures the surface again)
        surface.position = columns(&shape.at);
        surface.face_normal = None;
        surface.face_normals()
    });
    shape.move_centre([0.0; 3]);
    if o.rescale {
        match &mut patches {
            // (measuring again would only move a vertex that lost its normal)
            Some(patches) => {
                let t = &shape.totals;
                let by = (t.original_area / (t.area + t.negative_area)).sqrt();
                shape.scale_around_centre([by; 3]);
                if !patches.have_normals(&shape.at, threads) {
                    let mut whole = Shape::new(surface.mesh.clone(), shape.at, threads);
                    whole.measure(p)?;
                    shape = whole;
                }
            }
            None => shape.scale_to_original_area(p)?,
        }
    }
    drop(patches);
    surface.position = columns(&shape.at);
    surface.centre = shape.bounds.centre;
    let mut wrote = write::mris_write(p, &surface, output)?;
    if !o.millimetres {
        terms::zero_mean(p, &shape, &mut depth);
    }
    if o.save_sulc {
        wrote |= save_depth(p, &surface, &depth, &o, output)?;
    } else {
        p.put_out(b"Not saving sulc\n");
    }
    p.print_rusage(b"mris_inflate ");
    if let Some(file) = &o.usage {
        p.write_rusage(b"", file);
    }
    let minutes = started.elapsed().as_secs_f64() / 60.0;
    p.put_err(format!("inflation took {} minutes\n", text("%2.1f", minutes)).as_bytes());
    if wrote == 0 {
        return Ok(0);
    }
    if p.mode().reproduce() {
        p.note(&FS_1883, "status 0 though a file was not written");
        return Ok(0);
    }
    p.note(
        &FS_1883,
        "status 1: a file could not be written (FreeSurfer ends with 0)",
    );
    Ok(1)
}

/// A step makes nothing of the faces that were taken out of the surface: three times vertex 0.
fn forget_faces(surface: &mut Surface) {
    let Some(r) = surface.ripped.as_ref().filter(|r| r.any()) else {
        return;
    };
    let faces = surface.mesh.faces().iter().zip(&r.faces);
    let left = faces
        .map(|(f, &r)| if r == 0 { *f } else { [0; 3] })
        .collect();
    surface.mesh = Arc::new(Mesh::new(surface.mesh.vertices(), left));
}

/// The line about the surface's size.
fn tell_size(p: &mut Process, radius: f64, area: f32) {
    let radius = text("%2.1f", f64::from(radius as f32));
    let area = text("%2.0f", area.into());
    p.put_err(format!("avg radius = {radius} mm, total surface area = {area} mm^2\n").as_bytes());
}

/// The inflation of recon-all's calls, when the options ask for no other.
fn plan(p: &Process, o: &Options, steps: i32) -> Option<fast::Plan> {
    let w = &o.weights;
    let others = [
        w.angle.into(),
        w.area.into(),
        w.parea.into(),
        w.spring,
        w.normal_spring,
        w.tangential_spring,
        w.curvature,
        w.sphere,
    ];
    let ordinary = others.iter().all(|&l: &f64| l == 0.0)
        && w.normalized_spring.abs() >= f64::from(f32::EPSILON)
        && w.distance.is_finite()
        && o.hops == 2
        && o.smooth <= 0
        && !o.line
        && !o.talairach
        && o.explode.is_none()
        && p.gdiag == 0
        && p.gdiag_no < 0
        && !["FREESURFER_logSSE", "VDIAG1", "VDIAG2"]
            .iter()
            .any(|name| p.env.is_set(name));
    ordinary.then_some(fast::Plan {
        distance: w.distance,
        spring: w.normalized_spring,
        dt: o.dt as f32,
        momentum: o.momentum as f32,
        averages: o.averages,
        steps: steps.max(0),
        target: o.target,
    })
}

/// The sulcal depth beside the surface.
fn save_depth(
    p: &mut Process,
    surface: &Surface,
    depth: &[f32],
    o: &Options,
    output: &[u8],
) -> Result<i32, Stop> {
    let side: &[u8] = if surface.hemisphere == Hemisphere::Left {
        b"lh"
    } else {
        b"rh"
    };
    let name = [names::folder(output), b"/", side, b".", &o.sulc[..]].concat();
    let name = names::cut(p, name, "main", 245);
    p.put_err(&[b"writing sulcal depths to ", &name[..], b"\n"].concat());
    values::write_values(p, surface, depth, &name)
}

/// `-T`: the vertices moved to Talairach space (`MRIStalairachTransform`), when the surface has a transform.
pub(crate) fn to_talairach(
    p: &mut Process,
    surface: &Surface,
    shape: &mut Shape,
) -> Result<(), Stop> {
    let Some(t) = &surface.talairach else {
        return Ok(());
    };
    let Some(m) = &t.to else {
        if p.mode().reproduce() {
            p.note(&FS_629, "FreeSurfer's crash");
            return Err(Stop::Exit(139));
        }
        p.note(&FS_629, "an error");
        return p.error_exit(
            codes::BAD_PARM,
            b"MRIStalairachTransform: the surface has a Talairach transform but no matrix from surface RAS to Talairach space",
        );
    };
    let at: Vec<Four> = shape
        .at
        .iter()
        .map(|q| {
            let [x, y, z] = [q[0], q[1], q[2]].map(f64::from);
            transform_with_matrix(m, x, y, z)
                .map_or(*q, |t| [t[0] as f32, t[1] as f32, t[2] as f32, 0.0])
        })
        .collect();
    shape.place(at);
    shape.measure_bounds();
    Ok(())
}
