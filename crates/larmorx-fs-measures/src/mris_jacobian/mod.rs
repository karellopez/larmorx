// SPDX-License-Identifier: Apache-2.0
//! `mris_jacobian` (`specs/mris_jacobian.md`): how much a mapping of a surface, white matter to registered sphere, stretches it at each vertex.

use larmorx_core::defects::{FS_1611, FS_1612, FS_1613};
use larmorx_core::math::Libm;
use larmorx_fs_core::clib::atoi;
use larmorx_fs_core::clib::printf::sprintf_f64;
use larmorx_fs_core::mri::geom::DIAG_SHOW;
use larmorx_fs_core::process::codes;
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::positions::read_vertex_positions;
use larmorx_fs_surf::read::mris_read;
use larmorx_fs_surf::shape::Shape;
use larmorx_fs_surf::values::write_values;

use crate::on_surface;

const PROGRAM: &[u8] = b"mris_jacobian";
const HELP: &[u8] = include_bytes!("help.txt");
/// The least area, and the least ratio before a logarithm or an inverse (compared in double precision).
const LEAST: f64 = 0.00001;

#[derive(Default)]
struct Options {
    log: bool,
    invert: bool,
    unscaled: bool,
}

fn help(p: &mut Process) -> Stop {
    p.put_out(HELP);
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
        match &name[..] {
            b"-help" | b"-usage" => return Err(help(p)),
            b"-version" => {
                let line = Process::version_line(PROGRAM);
                p.put_err(&[&line[..], b"\n"].concat());
                return Err(Stop::Exit(1));
            }
            b"log" => {
                o.log = true;
                p.put_err(b"computing log of jacobian...\n");
            }
            b"invert" => {
                o.invert = true;
                p.put_err(b"computing inverse of jacobian<1 locations...\n");
            }
            _ => match name.first() {
                Some(b'n') => {
                    o.unscaled = true;
                    p.put_out(b"not scaling by total surface area\n");
                }
                Some(b'v') => {
                    let Some((v, after)) = rest.split_first() else {
                        if p.mode().reproduce() {
                            p.note(&FS_1612, "FreeSurfer's crash");
                            return Err(Stop::Exit(139));
                        }
                        p.note(&FS_1612, "an error");
                        p.put_err(b"mris_jacobian: option -v needs a vertex number\n");
                        return Err(Stop::Exit(1));
                    };
                    rest = after;
                    p.gdiag_no = atoi(v);
                }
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

/// The command line.
pub(crate) fn program(p: &mut Process, argv: &[Vec<u8>]) -> Result<i32, Stop> {
    let (versions, left) = p.handle_version_option(argv, PROGRAM);
    if versions > 0 && left.len() == 1 {
        return Ok(0);
    }
    p.gdiag |= DIAG_SHOW;
    let (o, files) = parse(p, left.get(1..).unwrap_or_default())?;
    let [original, mapped, out, ..] = files else {
        return Err(help(p));
    };
    let threads = p.io_threads();
    p.put_err(&[b"reading surface from ", &original[..], b"...\n"].concat());
    let Some(mut s) = mris_read(p, original, true)? else {
        p.error_exit(
            codes::NO_FILE,
            &[PROGRAM, b": could not read surface file ", original].concat(),
        )?;
        return Ok(1);
    };
    let before = on_surface::measured(p, &s, threads)?;
    if read_vertex_positions(p, &mut s, mapped)? != 0 {
        p.error_exit(
            codes::BAD_PARM,
            &[PROGRAM, b": could not read target surface ", mapped].concat(),
        )?;
        return Ok(1);
    }
    if let Some(v) = s
        .position
        .triples()
        .position(|q| q.iter().any(|c| !c.is_finite()))
    {
        if p.mode().reproduce() {
            p.note(&FS_1613, "FreeSurfer's crash");
            return Ok(139);
        }
        p.note(&FS_1613, "an error");
        let t = format!(" holds a coordinate that is not finite (vertex {v})\n");
        p.put_err(&[PROGRAM, b": the mapped surface ", mapped, t.as_bytes()].concat());
        return Ok(1);
    }
    let mut after = Shape::of(&s, threads);
    after.measure(p)?;
    let scale = if o.unscaled {
        1.0
    } else {
        after.totals.area / before.totals.area
    };
    let maths = Libm::new(p.mode());
    let least = |c: f32| {
        if f64::from(c) < LEAST {
            LEAST as f32
        } else {
            c
        }
    };
    let mut values = Vec::with_capacity(after.area.len());
    let mut wrong = Vec::new();
    for (v, (&own, &given)) in after.area.iter().zip(&before.area).enumerate() {
        let given = least(given);
        let c = own / (given * scale);
        if !c.is_finite() {
            wrong.push((v, own, given));
        }
        values.push(c);
    }
    for (v, own, given) in wrong {
        let f = |v: f32| String::from_utf8_lossy(&sprintf_f64(b"%2.1f", v.into())).into_owned();
        let t = format!(
            "vertex {v} not finite (area {}, origarea {}, scale {}",
            f(own),
            f(given),
            f(scale)
        );
        p.error_printf(codes::BAD_PARM, t.as_bytes());
    }
    let mut each = |p: &mut Process, of: &dyn Fn(f32) -> f32| {
        for (v, c) in values.iter_mut().enumerate() {
            *c = of(least(*c));
            if !c.is_finite() {
                p.error_printf(
                    codes::BAD_PARM,
                    format!("vertex {v} log not finite").as_bytes(),
                );
            }
        }
    };
    if o.log {
        each(p, &|c| maths.log10f(c));
        if maths.differed() {
            p.note_glibc07("log10f");
        }
    }
    if o.invert {
        each(p, &|c| if c < 1.0 { -1.0 / c } else { c });
    }
    if write_values(p, &s, &values, out)? != 0 {
        if !p.mode().reproduce() {
            p.note(&FS_1611, "status 1");
            return Ok(1);
        }
        p.note(&FS_1611, "status 0");
    }
    Ok(0)
}
