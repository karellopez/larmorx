// SPDX-License-Identifier: Apache-2.0
//! `mris_inflate` (`specs/freesurfer-mris-inflate.md`, `specs/mris_inflate.md`): a folded surface made smooth while near vertices keep
//! their distances, and how far each vertex moved along its normal: the sulcal depth.
//!
//! Sixty steps of the same few loops. [`Inflation`] is the program as the specification words it, term by term, for every option;
//! `fast` makes recon-all's calls: the same numbers from one loop over sixteen vertices side by side.

use std::time::Instant;

use larmorx_core::defects::FS_629;
use larmorx_fs_core::process::codes;
use larmorx_fs_core::volume::talairach::transform_with_matrix;
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::shape::{Four, Shape, columns};
use larmorx_fs_surf::{Hemisphere, Surface, names, read, terms, values, write};

mod inflation;
mod line;
mod options;
mod sphere;

use inflation::Inflation;
use options::{Options, parse, text};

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
    if o.explode.is_some() || o.snapshots.is_some() {
        let what = if o.explode.is_some() { "-explode" } else { "-w" };
        return Err(Inflation::not_yet(p, what));
    }
    let base = o.base.clone().unwrap_or_else(|| base_of(output));
    if !o.save_sulc {
        p.put_out(b"Not saving sulc\n");
    }
    let threads = match o.threads {
        Some(n) => n.max(1) as usize,
        None => p.io_threads(),
    };

    p.put_out(&[b"Reading ", &input[..], b"\n"].concat());
    p.flush();
    let Some((mut surface, mut shape)) = read::read_shape(p, input, true, threads)? else {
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
    if o.talairach {
        to_talairach(p, &surface, &mut shape)?;
    }
    let radius = f64::from(shape.mean_radius() as f32);
    p.put_err(
        format!(
            "avg radius = {} mm, total surface area = {} mm^2\n",
            text("%2.1f", radius),
            text("%2.0f", shape.totals.area.into())
        )
        .as_bytes(),
    );

    let mut run = Inflation::new(shape, &o, steps, base);
    run.prepare(p)?;
    if o.weights.sphere.abs() < f64::from(f32::EPSILON) || o.explode.is_some() {
        run.inflate(p)?;
    } else {
        run.to_sphere(p)?;
    }
    let Inflation { mut shape, mut depth, .. } = run;

    p.put_err(&[b"writing inflated surface to ", &output[..], b"\n"].concat());
    shape.move_centre([0.0; 3]);
    if o.rescale {
        shape.scale_to_original_area(p)?;
    }
    surface.position = columns(&shape.at);
    write::mris_write(p, &surface, output)?;
    if !o.millimetres {
        terms::zero_mean(p, &shape, &mut depth);
    }
    if o.save_sulc {
        save_depth(p, &surface, &depth, &o, output)?;
    } else {
        p.put_out(b"Not saving sulc\n");
    }
    p.print_rusage(b"mris_inflate ");
    if let Some(file) = &o.usage {
        p.write_rusage(b"mris_inflate ", file);
    }
    let minutes = started.elapsed().as_secs_f64() / 60.0;
    p.put_err(format!("inflation took {} minutes\n", text("%2.1f", minutes)).as_bytes());
    Ok(0)
}

/// The snapshots' name when none was given: what follows the output's first dot.
fn base_of(output: &[u8]) -> Vec<u8> {
    let last = names::last_part(output);
    match last.iter().position(|&b| b == b'.') {
        Some(i) => last[i + 1..].to_vec(),
        None => b"inflated".to_vec(),
    }
}

/// The sulcal depth beside the surface.
fn save_depth(
    p: &mut Process,
    surface: &Surface,
    depth: &[f32],
    o: &Options,
    output: &[u8],
) -> Result<(), Stop> {
    let side: &[u8] = if surface.hemisphere == Hemisphere::Left {
        b"lh"
    } else {
        b"rh"
    };
    let name = [names::folder(output), b"/", side, b".", &o.sulc[..]].concat();
    let name = names::cut(p, name, "main", 245);
    p.put_err(&[b"writing sulcal depths to ", &name[..], b"\n"].concat());
    values::write_values(p, surface, depth, &name)?;
    Ok(())
}

/// `-T`: the vertices moved to Talairach space (`MRIStalairachTransform`), when the surface has a transform.
fn to_talairach(p: &mut Process, surface: &Surface, shape: &mut Shape) -> Result<(), Stop> {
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
