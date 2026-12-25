// SPDX-License-Identifier: Apache-2.0
//! `mri_add_xform_to_header` (`specs/mri_add_xform_to_header.md`): names a transform in a volume's
//! header, and loads it.

use larmorx_core::defects::{FS_1154, FS_1155, FS_1156, FS_1157, FS_1158};
use larmorx_fs_core::files::path_of;
use larmorx_fs_core::io::errno_of;
use larmorx_fs_core::io::xfmfile::minc_transform;
use larmorx_fs_core::mri::Mri;
use larmorx_fs_core::process::codes;
use larmorx_fs_core::sse::div32;
use larmorx_fs_core::volume::geometry::{MRI_AXIAL, MRI_CORONAL};
use larmorx_fs_core::{Process, Stop};

use crate::formats::AnyFormat;
use crate::input::Reader;
use crate::text::floats;
use crate::transform::apart;

const PROGRAM: &str = "mri_add_xform_to_header";
const HELP: &[u8] = include_bytes!("mri_add_xform_to_header.help.txt");
/// The bytes FreeSurfer has for a transform's name and for the name of a `COR-.info`.
const ROOM: usize = 1024;

#[derive(Debug, Default)]
struct Options {
    /// `-c`: the transform is named, not read.
    name_only: bool,
    verbose: bool,
}

/// The command line.
pub(crate) fn program(p: &mut Process, argv: &[Vec<u8>]) -> Result<i32, Stop> {
    let (_, argv) = p.handle_version_option(argv, PROGRAM.as_bytes());
    p.diag_init();
    let args = argv.get(1..).unwrap_or_default();
    if args.is_empty() {
        p.put_out(HELP);
        return Ok(1);
    }
    let (o, names) = parse(p, args)?;
    let missing = |p: &mut Process, what: &str| -> Result<i32, Stop> {
        let text = format!("{PROGRAM}: no {what} name specified");
        p.error_exit(codes::BAD_PARM, text.as_bytes())?;
        Ok(1)
    };
    let Some((xfm, names)) = names.split_first() else {
        return missing(p, "transform");
    };
    let Some(input) = names.first() else {
        return missing(p, "input");
    };
    run(p, &o, xfm, input, names.get(1).unwrap_or(input))
}

/// §1: the options, and the names after them.
fn parse<'a>(p: &mut Process, args: &'a [Vec<u8>]) -> Result<(Options, &'a [Vec<u8>]), Stop> {
    let mut o = Options::default();
    let mut rest = args;
    while let Some((arg, after)) = rest.split_first() {
        let Some(name) = arg.strip_prefix(b"-") else {
            break;
        };
        rest = after;
        let word = name.to_ascii_lowercase();
        let help = [&b"-help"[..], b"-usage"].contains(&&word[..]);
        match word.first() {
            _ if help => return Err(usage(p)),
            Some(b'?' | b'h' | b'u') => return Err(usage(p)),
            Some(b'c') => o.name_only = true,
            Some(b'v') => o.verbose = !o.verbose,
            Some(b'n') => rest = rest.get(1..).unwrap_or_default(),
            _ => {
                p.put_err(&[b"unknown option ", &arg[..], b"\n"].concat());
                return Err(Stop::Exit(1));
            }
        }
    }
    Ok((o, rest))
}

fn usage(p: &mut Process) -> Stop {
    p.put_out(HELP);
    Stop::Exit(1)
}

/// §2: what the program does.
fn run(p: &mut Process, o: &Options, xfm: &[u8], input: &[u8], out: &[u8]) -> Result<i32, Stop> {
    let say = |p: &mut Process, what: &[&[u8]]| {
        if o.verbose {
            p.put_err(&what.concat());
        }
    };
    say(p, &[b"reading from ", input, b"..."]);
    let (read, said, errors) = apart(p, |q| read(q, input));
    p.put_out(&said);
    p.put_err(&errors);
    let mut m = read?;
    if !o.name_only {
        load(p, &mut m, xfm, &errors);
    }
    if xfm.len() >= ROOM {
        if p.mode().reproduce() {
            p.note(&FS_1154, "FreeSurfer's abort");
            return Err(overflow(p));
        }
        p.note(&FS_1154, "the whole name written");
    }
    m.transform_fname = xfm.to_vec();
    say(p, &[b"done.\nwriting to ", out, b"..."]);
    let written = if path_of(out).is_dir() {
        write_info(p, &m, out)?
    } else {
        p.mri_write(&mut m, out, -1)? == 0
    };
    if !written {
        if p.mode().fix() {
            p.note(&FS_1155, "exit status 1");
            return Ok(1);
        }
        p.note(&FS_1155, "exit status 0");
    }
    say(p, &[b"done.\n"]);
    Ok(0)
}

/// The C library's end of a program that writes past a buffer it knows.
fn overflow(p: &mut Process) -> Stop {
    p.put_err(b"*** buffer overflow detected ***: terminated\n");
    Stop::Exit(134)
}

/// §2.2: the input, a folder's header or a whole `.mgz` or `.mgh` file.
fn read(p: &mut Process, input: &[u8]) -> Result<Mri, Stop> {
    let path = path_of(input);
    let read = if path.is_dir() {
        p.read_info(input)?
    } else if let Err(e) = std::fs::File::open(&path) {
        p.errno = errno_of(&e);
        None
    } else {
        let dot = input.iter().rposition(|&c| c == b'.');
        let extension = &input[dot.map_or(input.len(), |d| d + 1)..];
        let refuse = |p: &mut Process, what: &str| {
            let text = format!("{PROGRAM}: {what}");
            p.error_exit(codes::BAD_PARM, text.as_bytes())
        };
        if extension.is_empty() {
            refuse(p, "no extension found")?;
        }
        p.put_out(&[b"INFO: extension is ", extension, b"\n"].concat());
        if !matches!(extension, b"mgz" | b"mgh") {
            refuse(p, "currently only .mgz or .mgh saves transform name")?;
        }
        Reader::default().read_named(p, input)?
    };
    if read.is_none() {
        let text = format!("{PROGRAM}: could not open source file ");
        p.error_exit(codes::NO_FILE, &[text.as_bytes(), input].concat())?;
    }
    read.ok_or(Stop::Exit(1))
}

/// §2.3: the transform's file read into the volume. A file that fails after some transforms leaves
/// those; one that fails before leaves the volume's own, whose file may have failed the same way
/// (`errors`: what the volume's reader said).
fn load(p: &mut Process, m: &mut Mri, xfm: &[u8], errors: &[u8]) {
    let read = p.input_transform_file(xfm);
    if read.status.is_err() {
        let text = format!("{PROGRAM}: could not read xform file '");
        p.error_printf(codes::NO_FILE, &[text.as_bytes(), xfm, b"'\n"].concat());
    }
    if let Some(t) = &read.transform {
        m.transform = minc_transform(t);
    } else if m.transform.is_none() {
        let failed = b"error: error loading transform from ";
        let own = errors.split(|&c| c == b'\n').rev();
        if let Some(name) = own.filter_map(|line| line.strip_prefix(failed)).next() {
            let name = name.strip_suffix(b"\0").unwrap_or(name);
            let (left, ..) = apart(p, |q| {
                let errno = q.errno;
                let read = q.input_transform_file(name);
                q.errno = errno;
                read.transform
            });
            m.transform = left.as_ref().and_then(minc_transform);
        }
    }
    m.free_transform = 1;
}

/// §3: `<folder>/COR-.info` from the volume's header; false after the message when it cannot be
/// made.
fn write_info(p: &mut Process, m: &Mri, folder: &[u8]) -> Result<bool, Stop> {
    let name = [folder, b"/COR-.info"].concat();
    if name.len() >= ROOM {
        if p.mode().reproduce() {
            p.note(&FS_1156, "FreeSurfer's abort");
            return Err(overflow(p));
        }
        p.note(&FS_1156, "the file written");
    }
    let text = info(p, m);
    if std::fs::write(path_of(&name), text).is_ok() {
        return Ok(true);
    }
    p.errno = 0;
    let what = [
        b"MRIwriteInfo(",
        folder,
        b"): could not open ",
        &name[..],
        b".\n",
    ];
    p.error_printf(codes::BAD_FILE, &what.concat());
    Ok(false)
}

/// The lines of a `COR-.info`.
fn info(p: &mut Process, m: &Mri) -> Vec<u8> {
    let g = &m.geom;
    let plane = match p.get_slice_direction(g) {
        MRI_CORONAL => 2,
        MRI_AXIAL => 0,
        _ => 1,
    };
    let mut out = format!(
        "imnr0 {}\nimnr1 {}\nptype {plane}\nx {}\ny {}\n",
        m.imnr0, m.imnr1, g.width, g.height
    )
    .into_bytes();
    let mut thick = m.ps;
    if m.thick.to_bits() != m.ps.to_bits() {
        if p.mode().fix() {
            p.note(&FS_1157, "the slices' thickness");
            thick = m.thick;
        } else {
            p.note(&FS_1157, "the pixels' size");
        }
    }
    // lengths, in metres
    let mut metres = |name: &str, v: f32| {
        out.extend(floats(&format!("{name} %f\n"), &[div32(v, 1000.0)]));
    };
    metres("fov", m.fov);
    metres("thick", thick);
    metres("psiz", m.ps);
    out.extend(floats("locatn %f\n", &[m.location]));
    let mut metres = |name: &str, v: f32| {
        out.extend(floats(&format!("{name} %f\n"), &[div32(v, 1000.0)]));
    };
    metres("strtx", m.xstart);
    metres("endx", m.xend);
    metres("strty", m.ystart);
    metres("endy", m.yend);
    metres("strtz", m.zstart);
    metres("endz", m.zend);
    out.extend(floats("tr %f\nte %f\nti %f\n", &[m.tr, m.te, m.ti]));
    let (theirs, ours) = (m.transform.is_some(), !m.transform_fname.is_empty());
    let named = if p.mode().fix() { ours } else { theirs };
    if theirs != ours {
        p.note(
            &FS_1158,
            if p.mode().fix() {
                "the transform's line whenever it has a name"
            } else {
                "the transform's line only with a transform that was read"
            },
        );
    }
    if named {
        out.extend([b"xform ", &m.transform_fname[..], b"\n"].concat());
    }
    out.extend(format!("ras_good_flag {}\n", g.ras_good_flag).into_bytes());
    for (name, v) in [("x", g.x), ("y", g.y), ("z", g.z), ("c", g.c)] {
        out.extend(floats(&format!("{name}_ras %f %f %f\n"), &v));
    }
    out
}
