// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mri_compile_edits [-sdir <folder>] <subject> [<output>]` (`mri_compile_edits.cpp`): one volume
//! that shows every edit made by hand to a subject's volumes: the voxels a user turned off or on
//! (values 1 and 255) in `brain.mgz`, `wm.mgz` and `brain.finalsurfs.mgz`, and those where
//! `brainmask.mgz` and `aseg.mgz` differ from their `.auto.mgz`; a later kind covers an earlier one.
//! A volume that is not there is passed over (with its reader's message). With at least one edit:
//! the volume (default `edits.mgz`, bytes, with a colour table of the eight kinds), the table as
//! text in `mri/mri_compile_edits_LUT` and on standard output. Status 0.
//!
//! recon-all: `-show-edits` looks for `mri_compile_edits_found` in what it prints.
//!
//! Defects (`larmorx_core::defects`; `docs/findings/freesurfer-longitudinal.md`): FS-2088 (an
//! output that cannot be written), FS-2090 (`-sdir` without a folder), FS-2091 (long names).

use std::io::Write;

use larmorx_core::defects::{FS_2088, FS_2090, FS_2091};
use larmorx_freesurfer_core::cname::STRLEN;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::{self, ERROR_BADPARM, Fatal};
use larmorx_freesurfer_core::run::Settings;
use larmorx_freesurfer_core::utils::stricmp;
use larmorx_freesurfer_io::cfile::CFile;
use larmorx_freesurfer_io::colortab::{ctab_alloc, ctab_print_ascii, ctab_print_ascii_stdout};
use larmorx_freesurfer_io::mriio::{mri_read_volume, mri_write};
use larmorx_freesurfer_mri::ctab::ColorTableEntry;
use larmorx_freesurfer_mri::mri::{MGZ_INTENT_UNKNOWN, Mri};
use larmorx_freesurfer_mri::voxel::mri_set_vox_val;
use larmorx_freesurfer_volume::arith::mri_clone;

use crate::program::{self, Run, missing_value, start};
use crate::values::Rows;

/// The program's name as `argv[0]` gives it.
pub const NAME: &str = "mri_compile_edits";

/// The entry point ([`program::run`]).
pub fn run(args: &[String], settings: &Settings, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    program::run(NAME, main, args, settings, out, err)
}

/// `WM_EDITED_OFF_VAL`, `WM_EDITED_ON_VAL` (`include/mri.h`).
const OFF: f32 = 1.0;
const ON: f32 = 255.0;

/// The kinds of edits, by their number in the volume: name and colour.
const KINDS: [(&str, [i32; 3]); 9] = [
    ("Unknown", [0, 0, 0]),
    ("wm-OFF", [0, 0, 255]),
    ("wm-ON", [255, 0, 0]),
    ("brain-OFF", [0, 255, 255]),
    ("brain-ON", [255, 255, 0]),
    ("brainmask-CHANGED", [0, 64, 255]),
    ("brain.finalsurf-OFF", [0, 128, 255]),
    ("brain.finalsurfs-ON", [255, 128, 0]),
    ("aseg-CHANGED", [255, 255, 128]),
];

fn usage(g: &Globals, r: &mut Run, status: i32) -> Fatal {
    let _ = write!(
        r.out,
        "usage: {} [options] <subject name> <output volume>\nprogram to create a single volume showing\nall the volumetric edits made to a subject\n",
        g.progname
    );
    Fatal::Exit(status)
}

fn read(g: &mut Globals, r: &mut Run, name: &str) -> Result<Option<Mri>, Fatal> {
    mri_read_volume(g, r.out, r.err, r.env, r.dir, name)
}

/// `MRIcheckVolDims(a, b)`: volumes of other sizes end the program.
fn check_dims(g: &mut Globals, r: &mut Run, a: &Mri, b: &Mri) -> Result<(), Fatal> {
    for (what, x, y) in [
        ("height", a.vg.height, b.vg.height),
        ("width", a.vg.width, b.vg.width),
        ("depth", a.vg.depth, b.vg.depth),
    ] {
        if x != y {
            let m = format!(
                "ERROR: {}-MRIcheckVolDims: volume1 {what}={x} != volume2 {what}={y}.\n",
                g.progname
            );
            log::error_exit(g, r.err, ERROR_BADPARM, &m)?;
        }
    }
    Ok(())
}

/// `MRIsetVoxelsWithValue` and `MRIsetDifferentVoxelsWithValue`: `edits` given `kind` at every
/// voxel of `a` that `marks` says (its value and `b`'s, when there is one); how many.
fn mark(
    g: &mut Globals,
    r: &mut Run,
    a: &Mri,
    b: Option<&Mri>,
    edits: &mut Mri,
    kind: u8,
    marks: impl Fn(f32, f32) -> bool,
) -> Result<i32, Fatal> {
    check_dims(g, r, a, edits)?;
    if let Some(b) = b {
        check_dims(g, r, b, edits)?;
    }
    let n = a.vg.width.max(0) as usize;
    let (mut va, mut vb) = (vec![0f32; n], vec![0f32; n]);
    let (ra, rb) = (Rows::new(a, 0), b.map(|b| Rows::new(b, 0)));
    let mut count = 0;
    for z in 0..a.vg.depth {
        for y in 0..a.vg.height {
            ra.row(g, r.err, [0, y, z, 0], &mut va)?;
            if let Some(rb) = &rb {
                rb.row(g, r.err, [0, y, z, 0], &mut vb)?;
            }
            for (x, (p, q)) in (0i32..).zip(va.iter().zip(&vb)) {
                if marks(*p, *q) {
                    mri_set_vox_val(g, r.err, edits, x, y, z, 0, f32::from(kind), 0)?;
                    count += 1;
                }
            }
        }
    }
    Ok(count)
}

fn found(r: &mut Run, n: i32, what: &str, file: &str) {
    if n != 0 {
        let _ = writeln!(r.out, "Found {n} {what}edits in {file}.mgz");
    }
}

/// The edits' volume, made like the first volume read.
fn like<'a>(
    g: &mut Globals,
    r: &mut Run,
    edits: &'a mut Option<Mri>,
    first: &Mri,
) -> Result<&'a mut Mri, Fatal> {
    if edits.is_none() {
        *edits = mri_clone(g, r.out, r.err, first, None)?.into_new();
    }
    Ok(edits.as_mut().expect("made just above"))
}

/// The end of an output that cannot be written, which FreeSurfer passes over (or crashes on).
fn unwritten(g: &mut Globals, r: &mut Run, name: &str, crash: bool) -> Result<(), Fatal> {
    let what = if crash {
        "crashes there (status 139)"
    } else {
        "goes on as if it were (status 0)"
    };
    g.notices.add(
        &FS_2088,
        format!("{NAME}: {name} is not written: FreeSurfer {what}"),
    );
    if g.notices.fix() {
        if crash {
            let _ = writeln!(r.err, "{NAME}: could not write {name}");
        }
        return Err(Fatal::Exit(1));
    }
    if crash { Err(r.crash()) } else { Ok(()) }
}

fn main(g: &mut Globals, r: &mut Run, args: &[String]) -> Result<(), Fatal> {
    let args = start(g, r, NAME, args)?;
    let mut sdir = String::new();
    let mut i = 0;
    while let Some(arg) = args.get(i).filter(|a| a.starts_with('-')) {
        let option = arg[1..].to_owned();
        if stricmp(g, &option, "sdir") == 0 {
            let Some(v) = args.get(i + 1) else {
                return Err(missing_value(g, r, &FS_2090, NAME, arg, "a folder"));
            };
            sdir.clone_from(v);
            let _ = writeln!(r.out, "using {sdir} as SUBJECTS_DIR");
            i += 2;
        } else if matches!(option.bytes().next(), Some(b'?' | b'u' | b'U')) {
            return Err(usage(g, r, 0));
        } else {
            let _ = writeln!(r.err, "unknown option {arg}");
            return Err(Fatal::Exit(1));
        }
    }
    let Some(subject) = args.get(i).cloned() else {
        return Err(usage(g, r, 1));
    };
    if sdir.is_empty() {
        let Some(v) = r.env.get("SUBJECTS_DIR") else {
            let m = format!(
                "{}: SUBJECTS_DIR must be defined in the env or on cmdline with -sdir",
                g.progname
            );
            log::error_exit(g, r.err, ERROR_BADPARM, &m)?;
            unreachable!("ErrorExit returns only for code 0");
        };
        sdir = v.to_string_lossy().into_owned();
    }
    let output = args
        .get(i + 1)
        .cloned()
        .unwrap_or_else(|| "edits.mgz".to_owned());
    let _ = writeln!(r.out, "Compiling volume edits for subject {subject}...");
    let _ = r.out.flush();
    let mdir = cut(g, r, format!("{sdir}/{subject}/mri"), 111);
    let mut edits: Option<Mri> = None;
    let mut total = 0;
    // (the last two numbers: the source's lines where the names are made)
    for (file, auto, kinds, [line, auto_line]) in [
        ("brain", false, [3, 4], [119, 0]),
        ("wm", false, [1, 2], [147, 0]),
        ("brainmask", true, [5, 5], [173, 181]),
        ("brain.finalsurfs", false, [6, 7], [204, 0]),
        ("aseg", true, [8, 8], [231, 239]),
    ] {
        let name = cut(g, r, format!("{mdir}/{file}.mgz"), line);
        if g.notices.reproduce() && mdir.len() == STRLEN - 1 {
            // (the folder's own name was cut: the volumes' reader has no room for such a name)
            return Err(r.overflow());
        }
        let Some(mri) = read(g, r, &name)? else {
            continue;
        };
        let to = like(g, r, &mut edits, &mri)?;
        if auto {
            let name = cut(g, r, format!("{mdir}/{file}.auto.mgz"), auto_line);
            let Some(before) = read(g, r, &name)? else {
                continue;
            };
            let n = mark(g, r, &mri, Some(&before), to, kinds[0], |a, b| a != b)?;
            total += n;
            found(r, n, "", file);
        } else {
            for (kind, value, what) in [(kinds[0], OFF, "OFF "), (kinds[1], ON, "ON ")] {
                let n = mark(g, r, &mri, None, to, kind, |a, _| a == value)?;
                total += n;
                found(r, n, what, file);
            }
        }
        let _ = r.out.flush();
    }
    let Some(edits) = edits.as_mut() else {
        let _ = r.out.write_all(b"0 mri_compile_edits_found\n");
        return Ok(());
    };
    let mut ct = ctab_alloc(g, r.env, r.out, r.err, KINDS.len() as i32)?;
    edits.vg.fname.strcpy_bytes(NAME.as_bytes());
    if let Some(ct) = &mut ct {
        for (entry, (name, rgb)) in ct.entries.iter_mut().zip(KINDS) {
            let Some(e) = entry else { continue };
            set_entry(e, name, rgb);
        }
    }
    edits.ct = ct;
    if total == 0 {
        let _ = r.out.write_all(b"0 mri_compile_edits_found\n");
        return Ok(());
    }
    let _ = writeln!(
        r.out,
        "{total} mri_compile_edits_found, saving results to {output}"
    );
    let written = mri_write(
        g,
        r.out,
        r.err,
        r.env,
        r.dir,
        edits,
        &output,
        None,
        MGZ_INTENT_UNKNOWN,
    )?;
    if written != 0 {
        unwritten(g, r, &output, false)?;
    }
    let lut = cut(g, r, format!("{mdir}/mri_compile_edits_LUT"), 349);
    if let Some(ct) = &edits.ct {
        let _ = writeln!(r.out, "Colortable saved to {lut} :");
        ctab_print_ascii_stdout(g, r.out, ct);
        match CFile::open(r.dir, &lut, "w") {
            Ok(mut fp) => {
                ctab_print_ascii(g, r.out, ct, &mut fp);
                fp.close();
            }
            Err(_) => unwritten(g, r, &lut, true)?,
        }
    }
    let _ = writeln!(
        r.out,
        "Edits can be viewed with command:\ntkmedit {subject} T1.mgz -segmentation {output} {lut}"
    );
    Ok(())
}

/// `snprintf` into a name of 1,024 bytes (source line `line`): FreeSurfer cuts a longer one, says so
/// on standard error and goes on with it; kept whole by default (FS-2091).
fn cut(g: &mut Globals, r: &mut Run, name: String, line: u32) -> String {
    if name.len() < STRLEN {
        return name;
    }
    g.notices.add(
        &FS_2091,
        if g.notices.reproduce() {
            format!(
                "{NAME}: a name of {} bytes is cut at 1,023, as in FreeSurfer",
                name.len()
            )
        } else {
            format!(
                "{NAME}: a name of {} bytes kept whole (FreeSurfer cuts it at 1,023)",
                name.len()
            )
        },
    );
    if g.notices.fix() {
        return name;
    }
    g.stderr.mark_cxx_message();
    let _ = writeln!(r.err, "main: Truncation on line {line}");
    String::from_utf8_lossy(&name.as_bytes()[..STRLEN - 1]).into_owned()
}

/// An entry of the edits' colour table (opaque; its `float` colours over 255).
fn set_entry(e: &mut ColorTableEntry, name: &str, [red, green, blue]: [i32; 3]) {
    #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
    let part = |v: i32| (f64::from(v as f32) / 255.0) as f32;
    e.name = name.as_bytes().to_vec();
    (e.ri, e.gi, e.bi, e.ai) = (red, green, blue, 255);
    (e.rf, e.gf, e.bf, e.af) = (part(red), part(green), part(blue), part(255));
}
