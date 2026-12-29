// SPDX-License-Identifier: Apache-2.0
//! `mri_convert` (`specs/mri_convert.md`): a volume read in one format, changed as the options say
//! and written in another.
//!
//! [`options`] reads the command line; [`input`] reads the volume and changes its voxels, [`grid`]
//! its header and the template's, [`moved`] applies a transform and resamples it onto the
//! template's grid, [`after`] does what follows, [`output`] writes it. [`tables`] holds the tables
//! of statistics.

mod after;
mod gauss;
mod grid;
mod input;
mod moved;
mod options;
mod outlines;
mod output;
mod reduce;
mod retype;
mod seg;
mod tables;

use larmorx_core::defects::{FS_1042, FS_1052};
use larmorx_fs_core::io::ftype;
use larmorx_fs_core::romp::thread_count;
use larmorx_fs_core::{Process, Stop};

use crate::text::floats;
use options::Options;

const PROGRAM: &str = "mri_convert";
const HELP: &[u8] = include_bytes!("help.txt");
/// `sqrt(log(256))`, which is `sqrt(8 log(2))` too.
const SQRT_LOG_256: f64 = 2.354_820_045_030_949_3;

/// The command line.
pub(crate) fn program(p: &mut Process, argv: &[Vec<u8>]) -> Result<i32, Stop> {
    p.diag_init();
    let mut line: Vec<u8> = argv.iter().flat_map(|a| [&a[..], b" "].concat()).collect();
    line.push(b'\n');
    p.put_out(&line);
    // (before what the reader says on the other stream)
    p.flush();
    if argv.iter().any(|a| a == b"--debug") {
        debugger_file(p, argv);
    }
    if argv.len() < 2 {
        p.put_out(HELP);
        return Ok(1);
    }
    let words: Vec<&[u8]> = argv.iter().map(Vec::as_slice).collect();
    let command = p.all_info(&words, PROGRAM.as_bytes());
    let (versions, words) = p.handle_version_option(argv, PROGRAM.as_bytes());
    if versions > 0 && words.len() <= 1 {
        return Ok(0);
    }
    let o = options::parse(p, words.get(1..).unwrap_or_default())?;
    let Some(formats) = check(p, &o)? else {
        return Ok(0);
    };
    run(p, o, &formats, &command)
}

/// `--debug`: a file for gdb in the working folder.
fn debugger_file(p: &mut Process, argv: &[Vec<u8>]) {
    let mut text = b"# source this file in gdb to debug\nfile ".to_vec();
    text.extend_from_slice(&argv[0]);
    text.extend_from_slice(b" \nrun ");
    for a in argv[1..].iter().filter(|a| *a != b"--debug") {
        text.extend_from_slice(a);
        text.push(b' ');
    }
    text.push(b'\n');
    if std::fs::write(larmorx_fs_core::files::path_of(b"debug.gdb"), text).is_err() {
        p.note(&FS_1042, "no debug.gdb");
    }
}

fn say(p: &mut Process, what: &str) {
    p.put_out(format!("{what}\n").as_bytes());
}

/// A line of several parts on standard output.
fn say_all(p: &mut Process, parts: &[&[u8]]) {
    let mut line = parts.concat();
    line.push(b'\n');
    p.put_out(&line);
}

/// The hint to the help.
fn hint(p: &mut Process) {
    say(p, &format!("\ntype {PROGRAM} -u for usage\n"));
}

/// A line on standard error, exit status 1.
fn failed(p: &mut Process, parts: &[&[u8]]) -> Stop {
    let mut line = parts.concat();
    line.push(b'\n');
    p.put_err(&line);
    Stop::Exit(1)
}

/// FS-1052: a step that gives no volume.
fn no_volume(p: &mut Process, step: &str) -> Stop {
    p.note(&FS_1052, "an error");
    let text = format!("{PROGRAM}: {step} gave no volume (FreeSurfer crashes here)");
    failed(p, &[text.as_bytes()])
}

/// The files' formats that the command line gives; `None` where the names say them.
struct Formats {
    /// The input's name without its format and its frames.
    input_name: Vec<u8>,
    input: Option<i32>,
    template: Option<i32>,
    /// The output's forced format.
    forced: Option<i32>,
    /// The output's, forced or by its name.
    output: i32,
}

/// The checks before the input is read (§2.4); none where the program ends well there.
fn check(p: &mut Process, o: &Options) -> Result<Option<Formats>, Stop> {
    let sizes = [(&o.from, "in"), (&o.to, "out")];
    let named = sizes.iter().flat_map(|(axes, side)| {
        let of = axes.sizes.iter().zip(["i", "j", "k"]);
        of.filter_map(move |(s, axis)| s.map(|s| (format!("{side} {axis} size"), s)))
    });
    let bad: Vec<(String, f32)> = named.filter(|(_, s)| *s <= 0.0).collect();
    if !bad.is_empty() {
        let mut text = format!("\n{PROGRAM}: voxel sizes must be greater than zero\n").into_bytes();
        for (name, s) in bad {
            text.extend(floats(&format!("{name} = %g\n"), &[s]));
        }
        p.put_err(&text);
        hint(p);
        return Err(Stop::Exit(1));
    }
    if o.input.is_empty() {
        return Err(options::wrong(p, b"missing input volume name"));
    }
    if o.output.is_empty() && !o.read_only && !o.no_write {
        return Err(options::wrong(p, b"missing output volume name"));
    }
    if o.out_table && o.like.is_none() {
        let what = b"pass example (or empty) stats-table with --like to specify measure, column and row headers";
        return Err(options::wrong(p, what));
    }
    p.set_strip_pound(!o.keep_pound);
    let input_name = p.mri_get_volume_name(&o.input);
    let forced = |p: &mut Process, what: &str, name: &[u8]| -> Result<Option<i32>, Stop> {
        if name.is_empty() {
            return Ok(None);
        }
        let kind = p.string_to_type(name);
        if kind == ftype::UNKNOWN && !(what == "output" && o.ascii.is_some()) {
            let head = format!("unknown {what} volume type ");
            return Err(options::wrong(p, &[head.as_bytes(), name].concat()));
        }
        Ok(Some(kind))
    };
    let mut formats = Formats {
        input: forced(p, "input", &o.in_type)?,
        template: forced(p, "template", &o.template_type)?,
        forced: forced(p, "output", &o.out_type)?,
        output: ftype::UNKNOWN,
        input_name,
    };
    if o.ascii.is_some() || o.out_table {
        formats.forced.get_or_insert(ftype::UNKNOWN);
    }
    if o.read_only {
        let warn = |p: &mut Process, what: &[u8]| {
            let head = format!("{PROGRAM}: warning: read only flag is set; ");
            p.put_err(&[head.as_bytes(), what, b"\n"].concat());
        };
        if !o.output.is_empty() {
            warn(p, &[b"nothing will be written to ", &o.output[..]].concat());
        }
        if o.reports.out_info || o.reports.out_matrix {
            warn(p, b"no output information will be printed");
        }
    } else {
        formats.output = match formats.forced {
            Some(kind) => kind,
            None => p.mri_identify(&o.output),
        };
        if formats.output == ftype::UNKNOWN && formats.forced.is_none() {
            let text = format!("{PROGRAM}: can't determine type of output volume");
            return Err(failed(p, &[text.as_bytes()]));
        }
    }
    if o.parse_only {
        report(p, o, &formats);
        return Ok(None);
    }
    if formats.output == ftype::GDF && o.image_stem.is_none() {
        let text = format!("{PROGRAM}: GDF output type, but no GDF image file stem");
        return Err(failed(p, &[text.as_bytes()]));
    }
    Ok(Some(formats))
}

/// `--parse_only`: what was read of the command line.
fn report(p: &mut Process, o: &Options, formats: &Formats) {
    let on = |b: bool| u8::from(b).to_string().into_bytes();
    let conformed = o.conform.on || formats.output == ftype::COR;
    let r = &o.reports;
    let mut rows: Vec<(&str, Vec<u8>)> = vec![
        ("input volume name: ", o.input.clone()),
        ("input name only: ", formats.input_name.clone()),
        ("output volume name: ", o.output.clone()),
        ("parse_only_flag = ", on(true)),
        ("conform_flag = ", on(conformed)),
        ("conform_size = ", floats("%f", &[o.conform_size])),
        ("in_info_flag = ", on(r.in_info)),
        ("out_info_flag = ", on(r.out_info)),
        ("in_matrix_flag = ", on(r.in_matrix)),
        ("out_matrix_flag = ", on(r.out_matrix)),
    ];
    if let Some(kind) = formats.input {
        rows.push(("input type is ", kind.to_string().into_bytes()));
    }
    if let Some(kind) = formats.forced {
        rows.push(("output type is ", kind.to_string().into_bytes()));
    }
    if let Some(name) = &o.subject {
        rows.push(("subject name is ", name.clone()));
    }
    if o.invert_contrast >= 0.0 {
        let value = floats("%g", &[o.invert_contrast]);
        rows.push(("inversion, value is ", value));
    }
    if let Some([a, b, c]) = o.reorder {
        rows.push((
            "reordering, values are ",
            format!("{a} {b} {c}").into_bytes(),
        ));
    }
    if let Some([a, b, c, d]) = o.reorder4 {
        let text = format!("{a} {b} {c} {d}").into_bytes();
        rows.push(("reordering, values are ", text));
    }
    let labels = if o.no_translation { "off" } else { "on" };
    rows.push(("translation of otl labels is ", labels.into()));
    for (name, value) in rows {
        say_all(p, &[name.as_bytes(), &value]);
    }
}

/// From the input to the output (§4).
fn run(p: &mut Process, mut o: Options, formats: &Formats, command: &[u8]) -> Result<i32, Stop> {
    o.conform.on |= formats.output == ftype::COR;
    let threads = thread_count(p.env.get("OMP_NUM_THREADS"));
    let Some(read) = input::read(p, &o, formats)? else {
        return Ok(0);
    };
    let mut m = read.volume;
    let kept = input::change(p, &o, read.outlines, read.like, &mut m, threads, command)?;
    grid::from_options(p, &o, &mut m)?;
    let mut transform = moved::read(p, &o, &m)?;
    let mut template = grid::template(p, &o, formats, &m, transform.as_mut())?;
    if o.read_only {
        return Ok(0);
    }
    moved::onto(
        p,
        &o,
        &mut m,
        &mut template,
        transform,
        read.labels,
        threads,
    )?;
    after::change(p, &o, &mut m, kept.colours, threads)?;
    output::write(p, &o, formats, &mut m, kept.original)
}
