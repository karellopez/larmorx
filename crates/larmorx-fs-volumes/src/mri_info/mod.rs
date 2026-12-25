// SPDX-License-Identifier: Apache-2.0
//! `mri_info` (`specs/mri_info.md`): prints what a volume's header says, or answers one question
//! about it.
//!
//! [`program`] reads the command line and reports each input (§1, §2); [`answers`] holds the
//! questions (§3.2), [`report`] the reports of a volume and of a warp field (§3.4, §3.5),
//! [`tags`] the tag report (§3.3), [`voxels`] the answers that need the voxels.
//! [`header`] gives the same facts as numbers, for larmorx's Python function.

mod answers;
mod header;
mod report;
mod tags;
mod voxels;

use std::io::Write;

use larmorx_core::defects::{FS_1147, FS_1148, FS_1149, FS_1150};
use larmorx_fs_core::clib::scan_d;
use larmorx_fs_core::files::path_of;
use larmorx_fs_core::io::format::{extension, type_to_string};
use larmorx_fs_core::io::ftype;
use larmorx_fs_core::mri::Mri;
use larmorx_fs_core::mri::geom::DIAG_INFO;
use larmorx_fs_core::process::codes;
use larmorx_fs_core::version::VERSION;
use larmorx_fs_core::{Process, Stop};

use crate::formats::AnyFormat;
use crate::input::Reader;
use answers::{Ask, Asked};
pub use header::{Header, header};

/// The inputs FreeSurfer has room for (FS-1149).
const MAX_INPUTS: usize = 100;
/// The intent of a volume that holds a warp field.
const INTENT_WARP: i32 = 3;

/// The command line's settings.
#[derive(Debug, Default)]
struct Options {
    asked: Asked,
    /// `--voxel`'s column, row and slice.
    voxel: [i32; 3],
    /// `--otags`, and the file after it.
    tags: Option<Option<Vec<u8>>>,
    zero_centre: bool,
    /// The format to read every input as (`-it`).
    kind: Option<i32>,
    debug: bool,
    inputs: Vec<Vec<u8>>,
}

/// Where the answers go: `--o`'s file, else standard output.
enum Answers {
    Standard,
    File(std::fs::File),
}

impl Answers {
    fn put(&mut self, p: &mut Process, text: &[u8]) {
        match self {
            Answers::Standard => p.put_out(text),
            // (as FreeSurfer, which does not look at what the system says)
            Answers::File(f) => drop(f.write_all(text)),
        }
    }
}

/// The command line.
pub(crate) fn program(p: &mut Process, argv: &[Vec<u8>]) -> Result<i32, Stop> {
    let (versions, argv) = p.handle_version_option(argv, b"mri_info");
    p.diag_init();
    let args = argv.get(1..).unwrap_or_default();
    if args.is_empty() {
        if versions > 0 {
            return Ok(0);
        }
        p.put_out(include_bytes!("usage.txt"));
        return Ok(1);
    }
    let (options, file) = parse(p, args)?;
    if options.inputs.is_empty() {
        p.put_out(b"ERROR: no input volume supplied\n");
        return Ok(1);
    }
    if options.inputs.len() > MAX_INPUTS {
        p.note(&FS_1149, "every input reported");
    }
    let mut to = Answers::Standard;
    if let Some(name) = file {
        match name.as_deref().map(|n| std::fs::File::create(path_of(n))) {
            Some(Ok(f)) => to = Answers::File(f),
            _ => {
                could_not_open(p, name.as_deref().unwrap_or(b"(null)"));
                return Ok(1);
            }
        }
    }
    let mut reader = Reader::default();
    for (i, name) in options.inputs.iter().enumerate() {
        if options.debug {
            p.put_out(&[format!("{i} ").as_bytes(), name, b" ----- \n"].concat());
        }
        input(p, &options, &mut reader, name, &mut to)?;
    }
    Ok(0)
}

fn could_not_open(p: &mut Process, name: &[u8]) {
    p.put_out(&[b"ERROR: could not open ", name, b"\n"].concat());
}

/// §1: the options, and `--o` with the file after it.
#[allow(clippy::type_complexity)]
fn parse(p: &mut Process, args: &[Vec<u8>]) -> Result<(Options, Option<Option<Vec<u8>>>), Stop> {
    let mut o = Options::default();
    let mut file = None;
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        if o.debug {
            p.put_out(&[format!("{} ", rest.len() + 1).as_bytes(), arg, b"\n"].concat());
        }
        match &arg.to_ascii_lowercase()[..] {
            b"--help" => {
                p.put_out(include_bytes!("usage.txt"));
                p.put_out(include_bytes!("help.txt"));
                return Err(Stop::Exit(1));
            }
            b"--version" => {
                p.put_out(format!("{VERSION}\n").as_bytes());
                return Err(Stop::Exit(1));
            }
            b"--debug" => o.debug = true,
            b"--diag-debug" => p.gdiag |= DIAG_INFO,
            b"--o" => file = Some(rest.next().cloned()),
            b"--otags" => o.tags = Some(rest.next().cloned()),
            b"--zero-cras" => o.zero_centre = true,
            b"-it" | b"--in_type" => o.kind = Some(format_given(p, rest.next())?),
            b"--voxel" => {
                let Some((crs, after)) = rest.as_slice().split_at_checked(3) else {
                    return Err(p.cmd_arg_n_err(arg, 3));
                };
                for (v, text) in o.voxel.iter_mut().zip(crs) {
                    *v = scan_d(text).1.unwrap_or(*v);
                }
                if p.gdiag_no > 1 {
                    let [c, r, s] = o.voxel;
                    p.put_out(format!("{c} {r} {s}\n").as_bytes());
                }
                o.asked.add(Ask::Voxel);
                rest = after.iter();
            }
            word => match answers::question(word) {
                Some(ask) => o.asked.add(ask),
                None => o.inputs.push(arg.clone()),
            },
        }
    }
    Ok((o, file))
}

/// An option without the argument it needs, where FreeSurfer crashes (FS-1150).
fn needs_argument(p: &mut Process, option: &str) -> Stop {
    p.note(&FS_1150, "an error");
    p.put_err(format!("ERROR: {option} flag needs 1 argument\n").as_bytes());
    Stop::Exit(1)
}

/// `-it`'s format. A missing name (FS-1150) and one that is no format's are errors.
fn format_given(p: &mut Process, name: Option<&Vec<u8>>) -> Result<i32, Stop> {
    let Some(name) = name else {
        return Err(needs_argument(p, "-it"));
    };
    let kind = p.string_to_type(name);
    if kind == ftype::UNKNOWN && p.mode().fix() {
        p.note(&FS_1147, "an unknown type is an error");
        p.put_err(&[b"ERROR: -it: unknown type ", &name[..], b"\n"].concat());
        return Err(Stop::Exit(1));
    }
    Ok(kind)
}

/// §2: one input's report.
fn input(
    p: &mut Process,
    o: &Options,
    reader: &mut Reader,
    name: &[u8],
    to: &mut Answers,
) -> Result<(), Stop> {
    let Some(ext) = extension(name).filter(|e| !e.is_empty()) else {
        let message = [b"mri_info: could not parse extension from ", name].concat();
        p.error_exit(codes::UNSUPPORTED, &message)?;
        return Ok(());
    };
    let named = p.mri_identify(name);
    let mut kind = named;
    if let Some(given) = o.kind.filter(|&k| k != named) {
        if p.mode().fix() {
            kind = given;
            p.note(&FS_1147, "the volume read as the type given");
        } else {
            p.note(&FS_1147, "the type given has no effect");
        }
    }
    let mut volume = None;
    if kind != ftype::MORPH {
        let read = if o.asked.needs_voxels() {
            reader.read(p, name, kind)?
        } else {
            p.read_header(name, kind)?
        };
        volume = Some(read.ok_or(Stop::Exit(1))?);
        if let Some(m) = volume.as_ref().filter(|m| m.intent == INTENT_WARP) {
            return report::warp(p, m, name, type_to_string(named));
        }
    }
    let holds = |word: &[u8]| ext.windows(3).any(|w| w == word);
    if [b"m3d", b"m3z", b"M3D", b"M3Z"].iter().any(|w| holds(*w)) {
        return morph(p, name, to);
    }
    let Some(mut m) = volume else {
        // a morph whose extension mixes cases, or one by its given type
        if p.mode().fix() {
            p.note(&FS_1148, "reported as a morph");
            return morph(p, name, to);
        }
        return mixed_case(p, o, name, to, type_to_string(named));
    };
    if o.asked.has(Ask::Format) {
        to.put(p, &[type_to_string(named), b"\n"].concat());
        return Ok(());
    }
    if o.zero_centre {
        m.geom.c = [0.0; 3];
    }
    if !o.asked.any() && o.tags.is_none() {
        return report::volume(p, &m, name, type_to_string(named), to);
    }
    if answers::answer(p, o, &m, to)? {
        return Ok(());
    }
    match &o.tags {
        Some(file) => tags::report(p, &m, file.as_deref(), to),
        None => Ok(()),
    }
}

/// §3.6: the report of a morph.
fn morph(p: &mut Process, name: &[u8], to: &mut Answers) -> Result<(), Stop> {
    to.put(p, b"Input file is a 3D morph.\n");
    let Some(g) = p.gcam_read(name)? else {
        to.put(p, &[b"Error reading ", name, b"\n"].concat());
        return Ok(());
    };
    let kind = match g.kind {
        1 => "GCAM_RAS",
        2 => "GCAM_VOX",
        _ => "UNKNOWN",
    };
    let [w, h, d] = g.grid();
    let text = format!(
        "type    : {kind}\nsize    : ({w}, {h}, {d})\nspacing : {}\n\n3D morph source geometry:\n",
        g.spacing
    );
    to.put(p, text.as_bytes());
    p.vg_print(&g.image.to_vol_geom(), false);
    to.put(p, b"\n3D morph atlas geometry:\n");
    p.vg_print(&g.atlas.to_vol_geom(), false);
    Ok(())
}

/// FS-1148 with `reproduce`: what FreeSurfer prints of such a morph before it crashes.
fn mixed_case(
    p: &mut Process,
    o: &Options,
    name: &[u8],
    to: &mut Answers,
    format: &[u8],
) -> Result<(), Stop> {
    if o.asked.has(Ask::Format) {
        to.put(p, &[format, b"\n"].concat());
        return Ok(());
    }
    p.note(&FS_1148, "an error where FreeSurfer crashes");
    if !o.asked.any() && o.tags.is_none() {
        to.put(p, &[b"Volume information for ", name, b"\n"].concat());
    }
    let what = b"ERROR: no volume was read from the morph ";
    p.put_err(&[&what[..], name, b"\n"].concat());
    Err(Stop::Exit(1))
}

/// The voxel-to-RAS matrix's inverse and its like: the end of the program where FreeSurfer
/// crashes for want of one (FS-1152).
fn inverted<T>(p: &mut Process, matrix: Option<T>, m: &Mri) -> Result<T, Stop> {
    if matrix.is_none() {
        p.note(&larmorx_core::defects::FS_1152, "an error");
        let what = b"ERROR: the voxel-to-RAS matrix cannot be inverted: ";
        p.put_err(&[&what[..], &m.geom.fname, b"\n"].concat());
    }
    matrix.ok_or(Stop::Exit(1))
}
