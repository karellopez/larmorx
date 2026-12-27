// SPDX-License-Identifier: Apache-2.0
//! `mris_register` (`specs/freesurfer-mris-register.md`, the command line and every option in `specs/mris_register.md`): a cortical surface
//! spread over a sphere is moved there until its folds lie on those of an average brain (Fischl, Sereno, Tootell, Dale 1999).

use std::time::Instant;

use larmorx_core::defects::{FS_1585, FS_1589, FS_2335, FS_2336, FS_2342};
use larmorx_fs_core::process::codes;
use larmorx_fs_core::system::working_folder;
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::map::Map;
use larmorx_fs_surf::shape::{Four, Shape, columns, form, fours, set};
use larmorx_fs_surf::surface::Values;
use larmorx_fs_surf::threads::team;
use larmorx_fs_surf::{Surface, names, positions, read, values, write};

mod engine;
mod fields;
pub(crate) mod held;
mod literal;
mod options;
mod subject;
mod through;
mod told;
mod turn;

use crate::mris_inflate::log::Records;
use crate::mris_inflate::text;
use crate::mris_sphere::options::too_long;
use engine::{Outcome, ordinary};
use held::Wall;
use literal::Registration;
use options::{Options, help, parse};
use subject::unread;

const PROGRAM: &str = "mris_register";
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
    let here = working_folder();
    let mut first = format!("\ncwd {}\ncmdline ", here.to_string_lossy()).into_bytes();
    for a in argv {
        first.extend_from_slice(a);
        first.push(b' ');
    }
    first.extend_from_slice(b"\n\n");
    p.put_out(&first);
    let (o, names) = parse(p, left.get(1..).unwrap_or_default())?;
    for (k, file) in o.curvature.iter().enumerate() {
        let line = match file {
            Some(f) => [format!("{k} ").as_bytes(), &f[..], b"\n"].concat(),
            None => format!("{k} smoothwm (computed)\n").into_bytes(),
        };
        p.put_out(&line);
    }
    let [input, template, output, ..] = names else {
        return Err(help(p));
    };
    p.put_out(b"8.2.0\n  8.2.0\n");
    if names::last_part(output).len() >= options::BUFFER {
        too_long(p, &FS_1585)?;
    }
    let threads = match o.threads {
        Some(n) => n.max(1) as usize,
        None => p.io_threads(),
    };
    let shared = p.team_of(threads);
    p.flush();
    p.put_err(&[b"reading surface from ", &input[..], b"...\n"].concat());
    let Some(mut surface) = read::mris_read(p, input, true)? else {
        let t = [b"mris_register: could not read surface file ", &input[..]].concat();
        p.error_exit(codes::NO_FILE, &t)?;
        return Ok(1);
    };
    surface.commands.push(command);
    if let Some(name) = &o.transform
        && !through::turn(p, &mut surface, name)?
    {
        return Ok(1);
    }
    let wall = match &o.annotation {
        Some(name) => {
            let Some(wall) = Wall::read(p, &surface, name)? else {
                return Ok(1);
            };
            p.put_out(held::SAID);
            Some(wall)
        }
        None => None,
    };
    let out = match &o.label {
        Some(name) => match outside(p, &surface, name)? {
            Ok(out) => Some(out),
            Err(status) => return Ok(status),
        },
        None => None,
    };
    if let Some(name) = &o.source {
        // (nobody reads it: its messages are what is left)
        p.put_err(&[b"reading source curvature from ", &name[..], b"\n"].concat());
        let mut v = values_of(&surface);
        values::read_values(p, &surface, name, &mut v)?;
    }
    let read = if o.subject {
        team(shared, || subject::map(p, template, &o, shared))?
    } else {
        atlas(p, template, &o)?
    };
    let atlas = match read {
        Ok(atlas) => atlas,
        Err(status) => return Ok(status),
    };
    if !fields::fits(p, &o, &atlas)? {
        return Ok(1);
    }
    let done = team(shared, || {
        let left = Left { wall, out };
        register(p, &mut surface, &atlas, &o, &left, output, shared)
    })?;
    if let Some(status) = done {
        return Ok(status);
    }
    let hours = started.elapsed().as_secs_f64() / 3600.0;
    p.put_out(format!("registration took {} hours\n", text("%2.2f", hours)).as_bytes());
    let peak = p.vm_peak();
    p.put_out(format!("#VMPC# mris_register VmPeak  {peak}\n").as_bytes());
    let run = text("%7.4f", hours);
    p.put_out(format!("FSRUNTIME@ mris_register {run} hours {threads} threads\n").as_bytes());
    Ok(0)
}

/// The average brain's map, or the exit status after a message.
fn atlas(p: &mut Process, template: &[u8], o: &Options) -> Result<Result<Map, i32>, Stop> {
    p.put_err(
        &[
            b"reading template parameterization from ",
            template,
            b"...\n",
        ]
        .concat(),
    );
    p.flush();
    let Some(atlas) = Map::read(p, template)? else {
        let t = [b"mris_register: could not open template file ", template].concat();
        p.error_exit(codes::NO_FILE, &t)?;
        return Ok(Err(1));
    };
    if atlas.cols * atlas.rows == 0 {
        if p.mode().reproduce() {
            p.note(&FS_2336, "FreeSurfer's crash");
            return Err(Stop::Exit(139));
        }
        p.note(&FS_2336, "an error (FreeSurfer crashes)");
        let t = [
            b"mris_register: the template is neither a TIFF nor a volume: ",
            template,
        ]
        .concat();
        p.error_exit(codes::BAD_FILE, &t)?;
        return Ok(Err(1));
    }
    let (there, needed) = (atlas.frames.len(), literal::frames_needed(o));
    if there < needed {
        // (what FreeSurfer reads past them is no map: there is nothing to reproduce)
        p.note(&FS_2342, "an error");
        let t = [
            b"mris_register: the template has ",
            format!("{there} frames of the {needed} this registration reads (three a feature): ")
                .as_bytes(),
            template,
        ]
        .concat();
        p.error_exit(codes::BAD_FILE, &t)?;
        return Ok(Err(1));
    }
    Ok(Ok(atlas))
}

/// What the registration does without.
struct Left {
    /// The medial wall (`-annot`).
    wall: Option<Wall>,
    /// The vertices outside a label (`-keep-label`).
    out: Option<Vec<bool>>,
}

/// The vertices outside a label (`-keep-label`), or the exit status after a message.
fn outside(
    p: &mut Process,
    surface: &Surface,
    name: &[u8],
) -> Result<Result<Vec<bool>, i32>, Stop> {
    let Some(label) = p.label_read(None, name)? else {
        return Ok(Err(1));
    };
    let n = surface.mesh.vertices();
    let mut out = vec![true; n];
    for point in label.points() {
        if let Some(out) = usize::try_from(point.vno).ok().and_then(|v| out.get_mut(v)) {
            *out = false;
            continue;
        }
        let t = format!(
            "ERROR: MRISlabel2Mask(): label vertex {} is >= nvertices {n}\n",
            point.vno
        );
        p.put_out(t.as_bytes());
        if p.mode().reproduce() {
            p.note(&FS_1589, "FreeSurfer's crash");
            return Err(Stop::Exit(139));
        }
        p.note(&FS_1589, "status 1 (FreeSurfer crashes)");
        return Ok(Err(1));
    }
    let count = out.iter().filter(|&&out| out).count();
    let t = format!("Ripping {count} vertices from label ");
    p.put_out(&[t.as_bytes(), name, b"\n"].concat());
    Ok(Ok(out))
}

/// The base of the names `-w` gives: the output's own, after its first `.`.
fn base(output: &[u8]) -> Vec<u8> {
    let last = names::last_part(output);
    match last.iter().position(|&c| c == b'.') {
        Some(dot) => last[dot + 1..].to_vec(),
        None => b"sphere".to_vec(),
    }
}

/// No numbers yet for a surface's vertices.
fn values_of(surface: &Surface) -> Values {
    Values::none(surface.mesh.vertices())
}

/// Another surface's positions as this one's.
fn positions_of(
    p: &mut Process,
    surface: &Surface,
    name: &[u8],
) -> Result<Result<Surface, i32>, Stop> {
    let mut other = surface.clone();
    let r = positions::read_vertex_positions(p, &mut other, name)?;
    Ok(if r == 0 { Ok(other) } else { Err(r) })
}

/// The reading and the preparation (§2), the registration (§3) and the end (§6); a status when the program ends before its last lines.
fn register(
    p: &mut Process,
    surface: &mut Surface,
    atlas: &Map,
    o: &Options,
    left: &Left,
    output: &[u8],
    threads: usize,
) -> Result<Option<i32>, Stop> {
    let original = match positions_of(p, surface, &o.original)? {
        Ok(s) => s,
        Err(_) => {
            let t = [
                b"MRISreadOriginalProperties: could not read surface file ",
                &o.original[..],
            ]
            .concat();
            p.error_printf(codes::BAD_FILE, &t);
            p.put_out(b"ERROR -5 from MRISreadOriginalProperties().\n");
            return Ok(Some(1));
        }
    };
    let canonical = match positions_of(p, surface, &o.canonical)? {
        Ok(c) => Some(c),
        // (a GIFTI file that cannot be read is no error here)
        Err(1) => None,
        Err(code) => {
            let t = [
                b"mris_register: could not read canon surface ",
                &o.canonical[..],
            ]
            .concat();
            p.error_exit(code, &t)?;
            return Ok(Some(1));
        }
    };
    // (the canonical places give the sphere's radius)
    let mesh = surface.mesh.clone();
    let of = |p: &mut Process, at: Vec<Four>| {
        let there = Shape::bare(mesh.clone(), at);
        f64::from(p.nint(there.mean_radius()))
    };
    let mut radius = canonical.as_ref().map(|c| of(p, fours(&c.position)));
    if radius.is_none_or(|r| r == 100.0) && ordinary(p, o, surface, atlas) {
        match engine::register(p, surface, &original, atlas, o, threads)? {
            Outcome::Done => return end(p, surface, None, o, output),
            Outcome::Unread => return Ok(Some(unread(p))),
            Outcome::NotHere => {}
        }
    }
    let mut s = Shape::measured(p, surface, threads)?;
    if let Some(wall) = &left.wall {
        wall.leave_out(&mut s);
    }
    for (v, &out) in left.out.iter().flatten().enumerate() {
        if out {
            s.rip(v);
        }
    }
    if o.rotate.iter().any(|a| a.abs() >= f32::EPSILON) {
        let [a, b, g] = o
            .rotate
            .map(|a| (2.0 * std::f64::consts::PI * f64::from(a) / 360.0) as f32);
        s.rotate(p, a, b, g);
    }
    if o.hops > 1 {
        s.set_hops(p, o.hops)?;
    }
    s.project_onto_sphere(100.0);
    s.kind = form::PARAMETERIZED_SPHERE;
    s.measure(p)?;
    let folded = s.faces_inside_out() as i64;
    let everted = folded > i64::from(p.nint(0.8 * s.face.len() as f64));
    if everted {
        p.put_out(b"!!!!!!!!!  everted surface detected - correcting !!!!!!!!!!!!!!\n");
        s.evert();
    }
    s.take_original(p, fours(&original.position))?;
    if let Some(c) = canonical {
        let own = std::mem::replace(&mut s.at, fours(&c.position));
        s.save(p, set::CANONICAL)?;
        s.at = own;
        // (the vertices are still on a sphere of 100 mm)
        s.radius = radius.unwrap_or(s.radius);
    }
    if o.mirror {
        s.mirror(false);
        if s.any_ripped() {
            // (the canonical places are mirrored as well, those of the vertices left out are not: the sphere has another middle then)
            let mut at = s.positions(set::CANONICAL).into_owned();
            for (v, q) in at.iter_mut().enumerate() {
                if !s.is_ripped(v) {
                    q[0] = -q[0];
                }
            }
            radius = radius.map(|_| of(p, at));
            s.radius = radius.unwrap_or(s.radius);
            // (the faces between the vertices that moved and those that did not are folded now)
            s.measure(p)?;
        }
    }
    if let Some(name) = &o.start {
        let Ok(start) = positions_of(p, surface, name)? else {
            if p.mode().reproduce() {
                p.note(&FS_2335, "status 0 without a word");
                return Ok(Some(0));
            }
            p.note(
                &FS_2335,
                "the file named, status 1 (FreeSurfer ends with 0 without a word)",
            );
            let t = [
                b"mris_register: could not read the starting positions ",
                &name[..],
                b"\n",
            ]
            .concat();
            p.put_err(&t);
            return Ok(Some(1));
        };
        s.place(fours(&start.position));
    }
    let mut r = Registration::new(s, o, surface, atlas.clone(), left.wall.as_ref());
    if let Some(every) = o.every {
        let base = base(output);
        r.records = Some(Records::called(base, every, surface, &surface.name));
    }
    if !r.run(p, everted || o.mirror)? {
        return Ok(Some(unread(p)));
    }
    let (s, numbers) = r.finish(p)?;
    surface.position = columns(&s.at);
    surface.centre = s.bounds.centre;
    surface.mesh = s.mesh.clone();
    end(p, surface, Some((&s, &numbers)), o, output)
}

/// The registered surface written, and how much every vertex's area changed when that is asked for.
fn end(
    p: &mut Process,
    surface: &Surface,
    shape: Option<(&Shape, &[f32])>,
    o: &Options,
    output: &[u8],
) -> Result<Option<i32>, Stop> {
    p.put_err(&[b"writing registered surface to ", output, b"...\n"].concat());
    write::mris_write(p, surface, output)?;
    if let (Some(name), Some((s, numbers))) = (&o.jacobian, shape) {
        let by = s.totals.area / s.totals.original_area;
        let ratio: Vec<f32> = (s.area.iter().zip(&s.original_area))
            .map(|(a, was)| a / (was * by))
            .collect();
        // (a ripped vertex keeps the number it had)
        let ratio = ratio.into_iter().enumerate();
        let ratio: Vec<f32> = ratio
            .map(|(v, r)| if s.is_ripped(v) { numbers[v] } else { r })
            .collect();
        values::write_values(p, surface, &ratio, name)?;
    }
    Ok(None)
}
