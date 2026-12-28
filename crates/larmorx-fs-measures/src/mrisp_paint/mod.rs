// SPDX-License-Identifier: Apache-2.0
//! `mrisp_paint` (`specs/mrisp_paint.md`): a frame of a map on the sphere, an atlas's mean curvature, seen from a surface's own sphere: a
//! number per vertex.

mod chart;

use larmorx_core::defects::{FS_1616, FS_1617, FS_1618, FS_1619, FS_1620, FS_1621};
use larmorx_fs_core::clib::atoi;
use larmorx_fs_core::clib::printf::sprintf_f64;
use larmorx_fs_core::maths::histo::DIAG_WRITE;
use larmorx_fs_core::process::codes;
use larmorx_fs_core::sse::{add32, div32, mul32, sqrt32, sub32};
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::fundamental::normalize;
use larmorx_fs_surf::map::sample;
use larmorx_fs_surf::positions::read_vertex_positions;
use larmorx_fs_surf::read::mris_read;
use larmorx_fs_surf::shape::{Shape, columns, fours};
use larmorx_fs_surf::surface::Values;
use larmorx_fs_surf::values::{read_values, write_values};
use larmorx_fs_surf::write::mris_write;
use larmorx_fs_surf::{Mesh, Surface};

use crate::held::Apart;
use chart::Chart;

const PROGRAM: &[u8] = b"mrisp_paint";
const HELP: &[u8] = include_bytes!("help.txt");
/// The bytes that FreeSurfer has for a name.
const ROOM: usize = 1024;

/// A subject's fields that a map may be compared with: the file, and whether it holds distances. The first and the third are no files of
/// numbers but surfaces, whose curvature is meant.
const FIELDS: [(&str, bool); 16] = [
    ("inflated", false),
    ("sulc", false),
    ("smoothwm", false),
    ("graymid", false),
    ("T1mid", false),
    ("T2mid", false),
    ("PDmid", false),
    ("amygdala_dist", true),
    ("hippocampus_dist", true),
    ("pallidum_dist", true),
    ("putamen_dist", true),
    ("caudate_dist", true),
    ("latventricle_dist", true),
    ("inflatventricle_dist", true),
    ("overlay", false),
    ("distance_transform", true),
];
const SURFACES: [usize; 2] = [0, 2];

/// What the map's three first frames are positions of.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Place {
    White,
    Pial,
}

/// The field that the map is compared with.
struct Compared {
    subject: Vec<u8>,
    side: Vec<u8>,
    field: usize,
}

#[derive(Default)]
struct Options {
    averages: i32,
    frame: i32,
    normalize: bool,
    root: bool,
    place: Option<Place>,
    subjects: Option<Vec<u8>>,
    compared: Option<Compared>,
}

fn help(p: &mut Process) -> Stop {
    p.put_out(HELP);
    Stop::Exit(1)
}

/// FS-1617: an option whose value is missing.
fn lacking(p: &mut Process, option: &[u8], what: &str) -> Stop {
    if p.mode().reproduce() {
        p.note(&FS_1617, "FreeSurfer's crash");
        return Stop::Exit(139);
    }
    p.note(&FS_1617, "an error");
    p.put_err(
        &[
            PROGRAM,
            b": option ",
            option,
            b" needs ",
            what.as_bytes(),
            b"\n",
        ]
        .concat(),
    );
    Stop::Exit(1)
}

fn parse<'a>(p: &mut Process, args: &'a [Vec<u8>]) -> Result<(Options, &'a [Vec<u8>]), Stop> {
    let mut o = Options::default();
    let mut rest = args;
    while let Some((arg, after)) = rest.split_first()
        && arg.starts_with(b"-")
    {
        rest = after;
        let name = arg[1..].to_ascii_lowercase();
        let mut value = |p: &mut Process, what: &str| -> Result<&'a Vec<u8>, Stop> {
            let Some((v, after)) = rest.split_first() else {
                return Err(lacking(p, arg, what));
            };
            rest = after;
            Ok(v)
        };
        match &name[..] {
            b"-help" | b"-usage" => return Err(help(p)),
            b"-version" => {
                let line = Process::version_line(PROGRAM);
                p.put_err(&[&line[..], b"\n"].concat());
                return Err(Stop::Exit(1));
            }
            b"coords" => {
                let v = value(p, "white or pial")?;
                let (place, k) = match &v.to_ascii_lowercase()[..] {
                    b"white" => (Place::White, 9),
                    b"pial" => (Place::Pial, 7),
                    _ => {
                        let t = [b"Unknown coords value ", &v[..]].concat();
                        p.error_exit(codes::UNSUPPORTED, &t)?;
                        return Err(Stop::Exit(1));
                    }
                };
                o.place = Some(place);
                let t = format!(" ({k}) into parameterizaton\n");
                p.put_out(&[b"writing coords ", &v[..], t.as_bytes()].concat());
            }
            b"sdir" => {
                let v = value(p, "a folder")?;
                o.subjects = Some(fitting(p, v)?);
                p.put_out(&[b"using ", &v[..], b" as subjects directory\n"].concat());
            }
            b"nframes" => {
                let n = atoi(value(p, "a number")?);
                p.put_out(format!("writing out {n} frames - NOT IMPLEMENTED YET\n").as_bytes());
                return Err(Stop::Exit(1));
            }
            b"variance" => {
                o.compared = Some(compared(p, arg, &mut rest)?);
            }
            _ => match name.first() {
                Some(b'a') => {
                    o.averages = atoi(value(p, "a number")?);
                    let t = format!("averaging curvature patterns {} times...\n", o.averages);
                    p.put_err(t.as_bytes());
                }
                Some(b'f') => {
                    o.frame = atoi(value(p, "a number")?);
                    p.put_out(format!("writing out frame {}\n", o.frame).as_bytes());
                }
                Some(b'n') => {
                    o.normalize = true;
                    p.put_err(b"normalizing curvature by variance.\n");
                }
                Some(b's') => {
                    o.root = true;
                    p.put_out(b"taking sqrt before writing...\n");
                }
                Some(b'v') => p.gdiag_no = atoi(value(p, "a vertex number")?),
                Some(b'w') => p.gdiag |= DIAG_WRITE,
                Some(b'?' | b'h' | b'u') => return Err(help(p)),
                _ => {
                    p.put_err(&[b"unknown option ", &arg[..], b"\n"].concat());
                    return Err(Stop::Exit(1));
                }
            },
        }
    }
    Ok((o, rest))
}

/// A folder's name as FreeSurfer keeps it (FS-1621: one that has no room).
fn fitting(p: &mut Process, name: &[u8]) -> Result<Vec<u8>, Stop> {
    if name.len() >= ROOM {
        if p.mode().reproduce() {
            p.note(&FS_1621, "FreeSurfer's abort");
            p.put_err(b"*** buffer overflow detected ***: terminated\n");
            return Err(Stop::Exit(134));
        }
        p.note(&FS_1621, "the whole name");
    }
    Ok(name.to_vec())
}

/// `-variance <subject> <hemi> <field>`.
fn compared(p: &mut Process, option: &[u8], rest: &mut &[Vec<u8>]) -> Result<Compared, Stop> {
    let given = *rest;
    if given.len() < 3 {
        let what = "a subject, a hemisphere and a field's number";
        if given.len() == 2 || p.mode().fix() {
            return Err(lacking(p, option, what));
        }
        // (the words that follow the arguments in memory are the environment's; a number is not among them)
        p.note(&FS_1617, "the help");
        let null = &b"(null)"[..];
        let first = |p: &Process| p.env.iter().next().map(|(k, v)| [k, b"=", v].concat());
        let (subject, side) = match given {
            [s, ..] => (&s[..], null.to_vec()),
            _ => (null, first(p).unwrap_or_default()),
        };
        p.put_err(
            &[
                b"generating variance map for with field 0 (",
                subject,
                b"/surf/",
                &side,
                b".(null)) \n",
            ]
            .concat(),
        );
        return Err(help(p));
    }
    let number = atoi(&given[2]);
    let Ok(field) = usize::try_from(number) else {
        p.put_err(b"Incorrect Field Number\n");
        return Err(Stop::Exit(255));
    };
    let Some((name, _)) = FIELDS.get(field) else {
        p.put_err(b"\nERROR: unknown field\n");
        return Err(Stop::Exit(255));
    };
    let name = if SURFACES.contains(&field) {
        "(null)"
    } else {
        name
    };
    let c = Compared {
        subject: given[0].clone(),
        side: given[1].clone(),
        field,
    };
    let t = [
        format!("generating variance map for with field {field} (").as_bytes(),
        &c.subject,
        b"/surf/",
        &c.side,
        b".",
        name.as_bytes(),
        b") \n",
    ]
    .concat();
    p.put_err(&t);
    *rest = &given[3..];
    Ok(c)
}

/// The command line.
pub(crate) fn program(p: &mut Process, argv: &[Vec<u8>]) -> Result<i32, Stop> {
    let (versions, left) = p.handle_version_option(argv, PROGRAM);
    if versions > 0 && left.len() == 1 {
        return Ok(0);
    }
    let (mut o, files) = parse(p, left.get(1..).unwrap_or_default())?;
    let [template, sphere, out, ..] = files else {
        return Err(help(p));
    };
    p.put_err(&[b"reading surface from ", &sphere[..], b"...\n"].concat());
    let Some(s) = mris_read(p, sphere, true)? else {
        let t = [PROGRAM, b": could not read surface file ", sphere].concat();
        p.error_exit(codes::NO_FILE, &t)?;
        return Ok(1);
    };
    let mut template = &template[..];
    if let Some(k) = template.iter().position(|&b| b == b'#') {
        o.frame = atoi(&template[k + 1..]);
        template = &template[..k];
    }
    p.put_err(
        &[
            b"reading template parameterization from ",
            template,
            b"...\n",
        ]
        .concat(),
    );
    let Some(map) = Chart::read(p, template)? else {
        let t = [PROGRAM, b": could not open template file ", template].concat();
        p.error_exit(codes::NO_FILE, &t)?;
        return Ok(1);
    };
    match o.place {
        Some(Place::White) => return positions(p, s, &map, out),
        Some(Place::Pial) => {
            let t = b"MRIScoordsToParameterizationBarycentric: unsupported which_vertices 7";
            p.error_exit(codes::UNSUPPORTED, t)?;
            return Ok(1);
        }
        None => {}
    }
    let mut shape = Shape::bare(s.mesh.clone(), fours(&s.position));
    shape.threads = p.io_threads();
    let mut values = painted(p, &mut shape, &map, o.frame, o.normalize)?;
    average(&s.mesh, &mut values, o.averages);
    if let Some(c) = &o.compared {
        compare(p, &s, &mut shape, &map, &o, c, &mut values)?;
    }
    p.put_err(&[b"writing curvature file to ", &out[..], b"...\n"].concat());
    if o.root {
        for v in &mut values {
            // (a negative one stays)
            *v = if *v > 0.0 { v.sqrt() } else { *v };
        }
    }
    if write_values(p, &s, &values, out)? != 0 {
        return Ok(unwritten(p));
    }
    Ok(0)
}

/// FS-1620: the status of a run whose result was not written.
fn unwritten(p: &mut Process) -> i32 {
    if p.mode().reproduce() {
        p.note(&FS_1620, "status 0");
        return 0;
    }
    p.note(&FS_1620, "status 1");
    1
}

/// FS-1616: a vertex that has no place on the map.
fn placed(p: &mut Process, s: &mut Shape, what: &str) -> Result<(), Stop> {
    let Some(v) = chart::without_angles(s) else {
        return Ok(());
    };
    if p.mode().reproduce() {
        p.note(&FS_1616, "FreeSurfer's crash");
        return Err(Stop::Exit(139));
    }
    p.note(&FS_1616, "an error");
    p.put_err(format!("{what}: vertex {v} has no angle on the sphere (its position or the mean radius is not usable)\n").as_bytes());
    Err(Stop::Exit(1))
}

/// `EDOM`.
const EDOM: i32 = 33;

/// A frame at the surface's vertices; `normalized`: over the root of the next one, a variance.
fn painted(
    p: &mut Process,
    s: &mut Shape,
    map: &Chart,
    frame: i32,
    normalized: bool,
) -> Result<Vec<f32>, Stop> {
    let what = if normalized {
        "MRISnormalizeFromParameterization"
    } else {
        "MRISfromParameterization"
    };
    let one = map.frame(p, frame, what)?;
    let next = if normalized {
        Some(map.frame(p, frame.wrapping_add(1), what)?)
    } else {
        None
    };
    placed(p, s, what)?;
    let mut values = sample(p, s, &one, 0);
    if let Some(next) = next {
        // (what is said of the sphere's place is said once)
        let mut quiet = Apart::new(p);
        let spread = sample(&mut quiet.process, s, &next, 0);
        for (v, d) in values.iter_mut().zip(spread) {
            let d = if d.abs() < f32::EPSILON { 0.00001 } else { d };
            if d < 0.0 {
                // (the C library's root says so, and an error told later names it)
                p.errno = EDOM;
            }
            *v = div32(*v, sqrt32(d));
        }
    }
    Ok(values)
}

/// Each vertex's number with those of its neighbours, averaged, `times` times.
fn average(mesh: &Mesh, values: &mut Vec<f32>, times: i32) {
    let ring = mesh.neighbours();
    for _ in 0..times {
        let next = (0..values.len())
            .map(|v| {
                let near = ring.of(v);
                let sum = near
                    .iter()
                    .fold(values[v], |sum, &u| add32(sum, values[u as usize]));
                div32(sum, near.len() as f32 + 1.0)
            })
            .collect();
        *values = next;
    }
}

/// The map's three first frames as the surface's positions.
fn positions(p: &mut Process, mut s: Surface, map: &Chart, out: &[u8]) -> Result<i32, Stop> {
    let what = "MRIScoordsFromParameterization";
    let mut shape = Shape::bare(s.mesh.clone(), fours(&s.position));
    shape.threads = p.io_threads();
    let mut at = vec![[0f32; 4]; shape.vertices()];
    for k in 0..3 {
        let frame = map.frame(p, k, what)?;
        placed(p, &mut shape, what)?;
        for (to, v) in at.iter_mut().zip(sample(p, &mut shape, &frame, 0)) {
            to[k as usize] = v;
        }
    }
    s.position = columns(&at);
    shape.place(at);
    shape.measure_bounds();
    s.centre = shape.bounds.centre;
    p.put_out(&[b"writing surface to ", out, b"\n"].concat());
    if mris_write(p, &s, out)? != 0 {
        return Ok(unwritten(p));
    }
    Ok(0)
}

/// The map's frame beside a subject's own field, both without their means and in units of their deviations: the mean square of what is left,
/// in units of the map's variance (its next frame).
fn compare(
    p: &mut Process,
    s: &Surface,
    shape: &mut Shape,
    map: &Chart,
    o: &Options,
    c: &Compared,
    values: &mut [f32],
) -> Result<(), Stop> {
    let subjects = match &o.subjects {
        Some(d) => d.clone(),
        None => match p.env.get("SUBJECTS_DIR").map(<[u8]>::to_vec) {
            Some(d) => fitting(p, &d)?,
            None => {
                let t = [PROGRAM, b": SUBJECTS_DIR not defined in environment"].concat();
                p.error_exit(codes::BAD_PARM, &t)?;
                return Err(Stop::Exit(1));
            }
        },
    };
    let (name, distance) = FIELDS[c.field];
    let mut file = [
        &subjects[..],
        b"/",
        &c.subject,
        b"/surf/",
        &c.side,
        b".",
        name.as_bytes(),
    ]
    .concat();
    let computed = SURFACES.contains(&c.field);
    if file.len() >= ROOM {
        let line = if computed { 199 } else { 187 };
        p.put_err(format!("main: Truncation on line {line}\n").as_bytes());
        file.truncate(ROOM - 1);
    }
    let mut own = if computed {
        bent(p, s, &file, o.averages)?
    } else {
        let mut read = Values::none(s.mesh.vertices());
        (read_values(p, s, &file, &mut read)? == 0).then_some(read.curvature)
    };
    let Some(own) = &mut own else {
        if p.mode().reproduce() {
            p.note(&FS_1619, "FreeSurfer's crash");
            return Err(Stop::Exit(139));
        }
        p.note(&FS_1619, "an error");
        let t = [PROGRAM, b": could not load file ", &file].concat();
        p.error_exit(codes::BAD_PARM, &t)?;
        return Err(Stop::Exit(1));
    };
    for v in [&mut own[..], values] {
        if distance {
            largest_one(p, v);
        } else {
            normalize(p, shape, v);
        }
    }
    let variance = painted(p, shape, map, o.frame.wrapping_add(1), false)?;
    let mut sum = 0f32;
    for ((&a, &b), &d) in own.iter().zip(values.iter()).zip(&variance) {
        let far = sub32(a, b);
        let d = if d < 0.01 { 0.01 } else { d };
        sum = add32(sum, div32(mul32(far, far), d));
    }
    let error = sqrt32(div32(sum, own.len() as f32));
    let line = b"XXXXXXXXXXXXXXXXXXX\n\n";
    let said = [
        &line[..],
        b"The SSE for this field is ",
        &sprintf_f64(b"%f", error.into()),
        b"\n\n",
        line,
    ]
    .concat();
    p.put_err(&said);
    Ok(())
}

/// Distances over the largest of them.
fn largest_one(p: &mut Process, v: &mut [f32]) {
    let largest = v.iter().fold(0f32, |m, &x| if x > m { x } else { m });
    if largest.abs() < f32::EPSILON {
        return;
    }
    let t = [
        b"normalizing max ",
        &sprintf_f64(b"%2.1f", largest.into())[..],
        b" to be in [0 1]\n",
    ]
    .concat();
    p.put_out(&t);
    v.iter_mut().for_each(|x| *x = div32(*x, largest));
}

/// The mean curvature of a subject's surface, averaged over neighbours (FS-1618: FreeSurfer's own way fails).
fn bent(
    p: &mut Process,
    s: &Surface,
    file: &[u8],
    averages: i32,
) -> Result<Option<Vec<f32>>, Stop> {
    let mut other = s.clone();
    if read_vertex_positions(p, &mut other, file)? != 0 {
        return Ok(None);
    }
    if p.mode().reproduce() {
        p.note(&FS_1618, "FreeSurfer's failed assertion");
        return Err(Stop::Exit(139));
    }
    p.note(&FS_1618, "the surface's mean curvature");
    let mut shape = Shape::of(&other, p.io_threads());
    shape.reset_hops(p, -1)?;
    shape.measure(p)?;
    let mut mean = shape
        .curvatures(p)?
        .map_or_else(|| vec![0.0; shape.vertices()], |c| c.mean);
    average(&s.mesh, &mut mean, averages);
    Ok(Some(mean))
}
