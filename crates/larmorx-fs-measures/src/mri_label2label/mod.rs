// SPDX-License-Identifier: Apache-2.0
//! `mri_label2label` (`specs/mri_label2label.md`): the label of one head on another, by their registered spheres or by a transform of
//! their volumes; and four small programs on labels that FreeSurfer keeps under the same name.
//!
//! recon-all calls it 74 times a head. What counts is the reading of four surfaces and how few vertices are looked at: only those of the target
//! that can have a vertex of the label for their nearest ([`surface`]).

use larmorx_core::defects::{FS_07, FS_1454, FS_1458, FS_1459, FS_2023};
use larmorx_fs_core::clib::printf::sprintf_f64;
use larmorx_fs_core::clib::strerror;
use larmorx_fs_core::files::path_of;
use larmorx_fs_core::io::errno_of;
use larmorx_fs_core::labels::{Label, label::coords};
use larmorx_fs_core::mri::VolGeom;
use larmorx_fs_core::process::codes;
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::{Surface, read};

use crate::held::held;

mod alone;
mod cortex;
mod mask;
mod options;
mod paths;
mod surface;
mod volume;

use options::{Asked, Method, Options, parse};

const PROGRAM: &[u8] = b"mri_label2label";
const USAGE: &[u8] = include_bytes!("usage.txt");
const HELP: &[u8] = include_bytes!("help.txt");

const EINVAL: i32 = 22;
const ENOENT: i32 = 2;

/// C's `%g`.
fn g(v: f64) -> String {
    text("%g", v)
}

fn text(format: &str, v: f64) -> String {
    String::from_utf8_lossy(&sprintf_f64(format.as_bytes(), v)).into_owned()
}

/// The command line.
pub(crate) fn program(p: &mut Process, argv: &[Vec<u8>]) -> Result<i32, Stop> {
    let (versions, left) = p.handle_version_option(argv, PROGRAM);
    if versions > 0 && left.len() == 1 {
        return Ok(0);
    }
    let _ = &FS_07;
    p.put_out(b"\n");
    let args = left.get(1..).unwrap_or_default();
    if args.is_empty() {
        p.put_out(USAGE);
        return Ok(1);
    }
    let o = match parse(p, args)? {
        Asked::Done(status) => return Ok(status),
        Asked::Mapping(o) => o,
    };
    // (what stands in the C library's buffer is lost when FreeSurfer crashes: it empties it once, after the source label)
    let (folder, source) = held(p, |p| Ok((settings(p, &o)?, source_label(p, &o)?)))?;
    p.flush();
    held(p, |p| mapped(p, &o, &folder, source))
}

/// The mapping asked for, and what it leaves.
fn mapped(p: &mut Process, o: &Options, folder: &[u8], source: Label) -> Result<i32, Stop> {
    if let Some([from, to]) = &o.direct {
        return surface::direct(p, o, folder, from, to);
    }
    let mut target = match o.method {
        Some(Method::Volume) => volume::map(p, o, &source)?,
        _ => surface::map(p, o, folder, source)?,
    };
    if o.scanner {
        target.space = b"scanner".to_vec();
    }
    finish(p, o, &mut target)
}

/// `none` as C prints a text that is not there.
fn shown(v: &Option<Vec<u8>>) -> &[u8] {
    v.as_deref().unwrap_or(b"(null)")
}

/// §2: what was asked for, printed; the subjects' folder.
fn settings(p: &mut Process, o: &Options) -> Result<Vec<u8>, Stop> {
    let line = |p: &mut Process, name: &str, v: &[u8]| {
        p.put_out(&[name.as_bytes(), b" = ", v, b"\n"].concat());
    };
    line(p, "srclabel", shown(&o.source_label));
    line(p, "srcsubject", shown(&o.source));
    line(p, "trgsubject", shown(&o.target));
    line(p, "trglabel", shown(&o.target_label));
    let surface = o.method == Some(Method::Surface);
    line(p, "regmethod", if surface { b"surface" } else { b"volume" });
    p.put_out(b"\n");
    if surface {
        line(p, "srchemi", shown(&o.source_hemisphere));
        line(p, "trghemi", shown(&o.target_hemisphere));
        line(p, "trgsurface", &o.target_surface);
        for (side, file, name) in [
            ("src", &o.source_registration_file, &o.source_registration),
            ("trg", &o.target_registration_file, &o.target_registration),
        ] {
            match file {
                Some(f) => line(p, &format!("{side}surfregfile"), f),
                None => line(
                    p,
                    &format!("{side}surfreg"),
                    name.as_ref().unwrap_or(&o.registration),
                ),
            }
        }
    }
    let ico = |s: &Option<Vec<u8>>| s.as_deref() == Some(b"ico");
    if ico(&o.source) {
        line(p, "srcicoorder", o.source_order.to_string().as_bytes());
    }
    if ico(&o.target) {
        line(p, "trgicoorder", o.target_order.to_string().as_bytes());
    }
    line(p, "usehash", if o.hash { b"1" } else { b"0" });
    if let Some(m) = &o.mask {
        p.put_out(&[b"srcmask ", &m.file[..], b", ", shown(&m.format), b" \n"].concat());
        let t = format!("srcmaskthresh {} ", g(m.threshold.into()));
        p.put_out(&[t.as_bytes(), &o.mask_sign[..], b"\n"].concat());
        p.put_out(format!("srcmaskframe {}\n", o.mask_frame).as_bytes());
    }
    let on = |v: bool| i32::from(v);
    p.put_out(
        format!(
            "Use ProjAbs  = {}, {}\nUse ProjFrac = {}, {}\nDoPaint {}\n",
            on(o.absolute.is_some()),
            g(o.projections[0].into()),
            on(o.fraction.is_some()),
            g(o.projections[1].into()),
            on(o.paint.is_some())
        )
        .as_bytes(),
    );
    if let Some((most, _)) = &o.paint {
        p.put_out(format!("PaintMax {}\n", text("%lf", *most)).as_bytes());
    }
    p.put_out(b"\n");
    let folder = o
        .folder
        .clone()
        .or_else(|| p.env.get("SUBJECTS_DIR").map(<[u8]>::to_vec));
    let Some(folder) = folder else {
        p.put_err(b"ERROR: SUBJECTS_DIR not defined in environment\n");
        return Err(Stop::Exit(1));
    };
    let home = p.env.get("FREESURFER_HOME").map(<[u8]>::to_vec);
    if home.is_none() && (p.mode().reproduce() || ico(&o.source) || ico(&o.target)) {
        p.put_err(b"ERROR: FREESURFER_HOME not defined in environment\n");
        return Err(Stop::Exit(1));
    }
    p.put_out(&[b"SUBJECTS_DIR    ", &folder[..], b"\n"].concat());
    match home {
        Some(home) => p.put_out(&[b"FREESURFER_HOME ", &home[..], b"\n"].concat()),
        None => p.note(
            &FS_2023,
            "a FreeSurfer folder asked for only where one is read",
        ),
    }
    Ok(folder)
}

/// The label of a file. FreeSurfer's message about one that does not open tells `errno` after another call has changed it
/// (`Invalid argument`; observed).
fn label_of(p: &mut Process, file: &[u8]) -> Result<Option<Label>, Stop> {
    let whole = if file.windows(6).any(|w| w == b".label") {
        file.to_vec()
    } else {
        [file, b".label"].concat()
    };
    let opened = |f: &[u8]| std::fs::File::open(path_of(f)).map_err(|e| errno_of(&e));
    match opened(&whole).or_else(|e| opened(file).map_err(|_| e)) {
        Ok(_) => p.label_read(None, file),
        Err(e) => {
            p.put_err(format!("{}\n", strerror(e)).as_bytes());
            p.errno = EINVAL;
            p.error_printf(
                codes::NO_FILE,
                &[PROGRAM, b": could not open label file ", &whole[..]].concat(),
            );
            Ok(None)
        }
    }
}

/// The source label, its points in tkregister coordinates when that is asked for.
fn source_label(p: &mut Process, o: &Options) -> Result<Label, Stop> {
    let file = o.source_label.clone().unwrap_or_default();
    let label = if o.paths {
        paths::read_label(p, &file)?
    } else {
        p.put_out(b"Loading source label.\n");
        let read = label_of(p, &file)?;
        let Some(mut label) = read else {
            p.put_err(&[b"ERROR reading ", &file[..], b"\n"].concat());
            return Err(Stop::Exit(1));
        };
        if let Some(g) = &o.to_tkregister
            && label.coords != coords::TKREG_RAS
        {
            p.put_out(b"Converting label to TkReg RAS\n");
            label = converted(p, &label, g, false)?;
        }
        if let Some(g) = &o.to_scanner
            && label.coords != coords::SCANNER_RAS
        {
            if p.mode().reproduce() {
                p.note(&FS_1454, "not converted");
            } else {
                p.note(&FS_1454, "converted");
                p.put_out(b"Converting label to scanner RAS\n");
                label = converted(p, &label, g, true)?;
            }
        }
        label
    };
    p.put_out(format!("Found {} points in source label.\n", label.n_points).as_bytes());
    p.flush();
    Ok(label)
}

/// A label in another space of coordinates, by a volume's geometry.
fn converted(p: &mut Process, label: &Label, g: &VolGeom, scanner: bool) -> Result<Label, Stop> {
    let mut m = p.mri_from_vol_geom(g, larmorx_fs_core::mri::types::UCHAR, 1, true)?;
    if scanner {
        p.label_to_scanner_ras(label, &mut m, None)
    } else {
        p.label_to_surface_ras(label, &mut m, None)
    }
}

/// §9: the label written, and the end.
fn finish(p: &mut Process, o: &Options, target: &mut Label) -> Result<i32, Stop> {
    let file = o.target_label.clone().unwrap_or_default();
    let done = [PROGRAM, b": Done\n\n"].concat();
    if o.paths {
        p.put_out(&[b"Writing path file ", &file[..], b" \n"].concat());
        if !paths::write(p, &file, target.points()) {
            p.put_err(&[b"ERROR writing ", &file[..], b"\n"].concat());
            return Ok(1);
        }
        p.put_out(&done);
        return Ok(0);
    }
    if let Some(name) = &o.sample {
        let Some(s) = read::mris_read(p, name, true)? else {
            if !path_of(name).exists() {
                p.errno = ENOENT;
            }
            if p.mode().reproduce() {
                p.note(&FS_1458, "FreeSurfer's message");
                p.error_exit(
                    codes::NO_FILE,
                    &[&name[..], b": could not load sampling surface (null)"].concat(),
                )?;
            } else {
                p.note(&FS_1458, "the program and the surface named");
                p.error_exit(
                    codes::NO_FILE,
                    &[PROGRAM, b": could not load sampling surface ", &name[..]].concat(),
                )?;
            }
            return Ok(255);
        };
        p.put_out(&[b"sampling label onto surface ", &name[..], b"...\n"].concat());
        let n = target.points().len();
        target.places[..n].iter_mut().for_each(|v| v.vno = -1);
        surface::give_vertices(p, target, &s, &s.position);
    }
    p.put_out(
        &[
            b"Writing label file ",
            &file[..],
            format!(" {}\n", target.n_points).as_bytes(),
        ]
        .concat(),
    );
    let mut status = 0;
    if p.label_write(target, &file)? != 0 {
        p.put_out(b"ERROR: writing label file\n");
        if p.mode().reproduce() {
            p.note(&FS_1459, "status 0");
        } else {
            p.note(&FS_1459, "status 1");
            status = 1;
        }
    }
    p.put_out(&done);
    Ok(status)
}

/// A surface that the program does not go on without.
fn needed(p: &mut Process, file: &[u8], standard_output: bool) -> Result<Surface, Stop> {
    if let Some(s) = read::mris_read(p, file, true)? {
        return Ok(s);
    }
    let t = [b"ERROR: could not read ", file, b"\n"].concat();
    if standard_output {
        p.put_out(&t);
    } else {
        p.put_err(&t);
    }
    Err(Stop::Exit(1))
}
