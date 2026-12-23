// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `AntsN4BiasFieldCorrectionFs`'s `main` (`AntsN4BiasFieldCorrectionFs.cpp` 32-302): the entry
//! point [`run`] (registered as `AntsN4BiasFieldCorrectionFs` in the crate's `PROGRAMS`) and
//! [`main`].
//!
//! `AntsN4BiasFieldCorrectionFs -i <in> -o <out> [-m <mask>] [-s <shrink>] [-t <iters>...]
//! [-d float|uchar|int] [-r <offset> <scale> <remask>] [-e <threads>] [-c <target> <seg> <id>...]
//! [--rescale-only]`, read by FreeSurfer's `ArgumentParser` (its messages and statuses; `-h` the
//! help of `AntsN4BiasFieldCorrectionFs.help.xml`). Then, in the source's order:
//! - `--rescale-only` without `--rescale`: `ERROR: --rescale-only specified but --rescale options
//!   not set`, status 1; `--rescale` with fewer than 3 values: `--rescale requires at least 3
//!   options`, status 1; its target (`%lf`), segmentation (`MRIread`: status 1 when it cannot be
//!   read) and ids (`atoi`), and `Rescaling <target> <seg> <ids> `;
//! - `-e`: `threads <n> > 1 -- ITK routines may be non-deterministic` above 1 (FS-1332);
//! - `-d`, in any case: `error: unrecognized target dtype '<d>'`, status 1, for another word;
//! - the mask, then the input (`MRIread`; FS-1328 when one cannot be read);
//! - `--rescale-only`: `MRIrescaleBySeg` (FS-1329), written, `Input rescaled. Rescaling only
//!   specified, so exiting now`, `AntsN4BiasFieldCorrectionFs done`, status 0;
//! - `-r`: `Replacing zeros: offset=<f> scale=<f>`, a `float` copy (`Changing type from <t> to
//!   MRI_FLOAT`) of a volume of another type, each voxel of frame 0 at most 1e-6 (x outermost)
//!   replaced by `offset + scale * drand48()` after `srand48(53)`, `Replaced <n> voxels`;
//! - more than one frame: `error: input cannot be 4D (has <n> frames)`, status 1;
//! - the mask binarised in place (frame 0: 1 above 0, else 0), N4 on the image shrunk by `-s`
//!   (default 4) with `-t`'s levels (default 50 50 50 50) and threshold 0, the field on the full
//!   grid, the division ([`super::itk`]; ITK's exceptions: FS-1330);
//! - the output volume of `-d`'s type (default `float`) with the input's header, the corrected
//!   values stored with `MRIsetVoxVal`; with `-r`, `Remasking <n>` and the replaced voxels set to
//!   0 when the third value is not 0 (else `Not remasking`, or `No voxels to remask` when none was
//!   replaced); with `--rescale`, `MRIrescaleBySeg` on it (status 1 when it fails);
//! - `MRIwrite` (its status ends the program when not 0), `AntsN4BiasFieldCorrectionFs done`.
//!
//! **Threads.** FreeSurfer runs ITK on one thread, or on `-e`'s count, whose output then depends
//! on the count (FS-1332). The port runs its own work on `-e`'s count when it is given, else on
//! larmorx's thread count, with the one-thread output for any count.
//!
//! Defects (`larmorx_core::defects`; the mechanisms in `docs/findings/freesurfer-ants-n4.md`):
//! - **FS-1328**: an input or mask that cannot be read: FreeSurfer crashes (status 139) after the
//!   reader's message (`reproduce`); by default status 1 after it. With `--rescale-only` an
//!   unreadable mask is not used (`reproduce`).
//! - **FS-1329** (`MRIrescaleBySeg`): see `larmorx_freesurfer_volume::combine`.
//! - **FS-1330**: ITK's exceptions: the abort (status 134) and libstdc++'s message with
//!   `reproduce` (the object's address as `0x0`); by default `error: <ITK's message>`, status 1.
//! - **FS-1331**: a negative `-t` count: FreeSurfer runs that many iterations as an unsigned
//!   number (`reproduce`); by default an error, status 1.
//! - **FS-1332**: `-e` above 1: the one-thread output in both modes, noted.
//! - **FS-1335** (ITK's ANTS-40: the zero and negative voxels N4 uses stay in its log image): kept
//!   in both modes for FreeSurfer's N4, noted (rule C until its effect on recon-all's later steps
//!   is measured; the correction changed every recorded head's `nu0.mgz`); larmorx's own N4
//!   corrects it by default, and the Rust interface's `N4Settings::correct_zeros` asks for that.
//! - ANTS-38, ANTS-39 of ITK's N4 (`larmorx_image::n4`): corrected by default as in larmorx's ANTs
//!   port.

use std::io::Write;
use std::path::Path;

use larmorx_core::cfmt;
use larmorx_core::cscan::sscanf_f64;
use larmorx_core::defects::{FS_1328, FS_1330, FS_1331, FS_1332};
use larmorx_freesurfer_core::argparse::{ArgType, ArgumentParser, PLUS, Value, output_help_xml};
use larmorx_freesurfer_core::cstd::atoi;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::{self, Fatal};
use larmorx_freesurfer_core::ret::Ret;
use larmorx_freesurfer_core::romp;
use larmorx_freesurfer_core::run::{Environment, Settings};
use larmorx_freesurfer_core::system;
use larmorx_freesurfer_io::mriio::{mri_read_volume, mri_write};
use larmorx_freesurfer_mri::mri::{MGZ_INTENT_UNKNOWN, MRI_FLOAT, MRI_INT, MRI_UCHAR, Mri};
use larmorx_freesurfer_mri::mri::{mri_alloc_sequence, mri_copy_header};
use larmorx_freesurfer_mri::voxel::{mri_get_vox_val, mri_set_vox_val};
use larmorx_freesurfer_volume::arith::{Pair, mri_binarize};
use larmorx_freesurfer_volume::combine::mri_rescale_by_seg;
use larmorx_freesurfer_volume::mriset::mri_mask;
use larmorx_freesurfer_volume::resize::mri_change_type;

use super::itk::{ItkException, N4Settings, load_itk_image, n4_correct, to_itk_image};
use crate::mri_mask::main::Cout;

/// The program's name as `argv[0]` gives it (`mri_nu_correct.mni` runs it by name).
pub const NAME: &str = "AntsN4BiasFieldCorrectionFs";

/// `AntsN4BiasFieldCorrectionFs.help.xml`, the help `ArgumentParser` prints.
pub const HELP_XML: &[u8] = include_bytes!("AntsN4BiasFieldCorrectionFs.help.xml");

/// The status of a process ended by `SIGABRT` (an uncaught exception), as a shell reports it.
const ABORT: i32 = 134;
/// The status of a process ended by `SIGSEGV`, as a shell reports it.
const SEGFAULT: i32 = 139;

/// The program's streams, environment, working directory and thread count.
pub struct Run<'a, 'b> {
    pub out: &'a mut Cout,
    pub err: &'a mut dyn Write,
    pub env: &'b Environment,
    pub dir: Option<&'b Path>,
    /// larmorx's thread count (0: every logical CPU), used without `-e`.
    pub threads: usize,
}

/// `AntsN4BiasFieldCorrectionFs`'s entry point: its original arguments (without the program's
/// name), the settings, the two streams; the exit status. The notices of the run follow on
/// standard error (`larmorx: ...`).
pub fn run(args: &[String], settings: &Settings, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    let mut g = Globals::of(settings);
    g.stderr.read_write = system::stderr_read_write();
    let mut cout = Cout::new(&g);
    let status = {
        let mut terr = log::TrackedErr::new(&g, &mut *err);
        let mut r = Run {
            out: &mut cout,
            err: &mut terr,
            env: &settings.env,
            dir: settings.dir.as_deref(),
            threads: settings.threads,
        };
        match main(&mut g, &mut r, args) {
            Ok(()) => 0,
            Err(f) => f.status(),
        }
    };
    // a crash or an abort loses what the C library had not written yet
    let keep = if matches!(i32::from(status), ABORT | SEGFAULT) && g.notices.reproduce() {
        cout.kept_by_crash()
    } else {
        cout.buf.len()
    };
    let _ = out.write_all(&cout.buf[..keep]);
    let _ = out.flush();
    g.notices.print(err);
    status
}

/// `retrieve<T>(name)` of a parsed argument.
fn retrieve(
    g: &mut Globals,
    r: &mut Run,
    p: &ArgumentParser,
    name: &str,
    want: &str,
) -> Result<Value, Fatal> {
    p.retrieve(g, r.err, name, want)
}

/// An ITK exception: with `reproduce` libstdc++'s message for an uncaught exception and the abort
/// (status 134); by default `error: <ITK's message>`, status 1 (FS-1330).
pub fn itk_throw(g: &mut Globals, r: &mut Run, prog: &str, e: &ItkException) -> Fatal {
    g.notices.add(
        &FS_1330,
        format!(
            "{prog}: ITK throws: {}",
            e.plain().lines().next().unwrap_or("")
        ),
    );
    if g.notices.reproduce() {
        let _ = write!(
            r.err,
            "terminate called after throwing an instance of '{}'\n  what():  {}\n",
            e.type_name,
            e.what()
        );
        return Fatal::Exit(ABORT);
    }
    log::error(g, r.err, &e.plain());
    Fatal::Exit(1)
}

/// FS-1328: a volume FreeSurfer goes on without; status 139 with `reproduce` (its crash), else 1.
fn unread(g: &mut Globals, what: &str) -> Fatal {
    g.notices.add(
        &FS_1328,
        if g.notices.reproduce() {
            format!("{NAME}: the {what} could not be read: FreeSurfer crashes")
        } else {
            format!("{NAME}: the {what} could not be read: an error (FreeSurfer crashes)")
        },
    );
    Fatal::Exit(if g.notices.reproduce() { SEGFAULT } else { 1 })
}

fn read(g: &mut Globals, r: &mut Run, name: &str) -> Result<Option<Mri>, Fatal> {
    mri_read_volume(g, r.out, r.err, r.env, r.dir, name)
}

/// `MRIwrite(mri, name)`; its status ends the program when it is not 0.
fn write(g: &mut Globals, r: &mut Run, m: &mut Mri, name: &str) -> Result<(), Fatal> {
    let st = mri_write(
        g,
        r.out,
        r.err,
        r.env,
        r.dir,
        m,
        name,
        None,
        MGZ_INTENT_UNKNOWN,
    )?;
    if st != 0 {
        return Err(Fatal::Exit(st));
    }
    Ok(())
}

/// `main(argc, argv)` on the arguments after the program's name.
pub fn main(g: &mut Globals, r: &mut Run, args: &[String]) -> Result<(), Fatal> {
    let mut av = Vec::with_capacity(args.len() + 1);
    av.push(NAME.to_owned());
    av.extend(args.iter().cloned());
    let mut parser = ArgumentParser::new(g, r.err)?;
    parser.add_help(g, r.err, HELP_XML)?;
    parser.add_argument2(g, r.err, "-i", "--input", 1, ArgType::String, true)?;
    parser.add_argument2(g, r.err, "-o", "--output", 1, ArgType::String, true)?;
    parser.add_argument2(g, r.err, "-m", "--mask", 1, ArgType::String, false)?;
    parser.add_argument2(g, r.err, "-s", "--shrink", 1, ArgType::Int, false)?;
    parser.add_argument2(g, r.err, "-t", "--iters", PLUS, ArgType::Int, false)?;
    parser.add_argument2(g, r.err, "-d", "--dtype", 1, ArgType::String, false)?;
    parser.add_argument2(g, r.err, "-r", "--replace-zeros", 3, ArgType::Float, false)?;
    parser.add_argument2(
        g,
        r.err,
        "-e",
        "--threads-nondetermistic",
        1,
        ArgType::Int,
        false,
    )?;
    parser.add_argument2(g, r.err, "-c", "--rescale", PLUS, ArgType::String, false)?;
    parser.add_argument(g, r.err, "--rescale-only", 0, ArgType::Unknown, false)?;
    parser.parse(g, r.env, r.out, r.err, &av, output_help_xml)?;

    let inputname = match retrieve(g, r, &parser, "input", "std::string")? {
        Value::Str(s) => s,
        _ => String::new(),
    };
    let outputname = match retrieve(g, r, &parser, "output", "std::string")? {
        Value::Str(s) => s,
        _ => String::new(),
    };
    let replace0 = match retrieve(g, r, &parser, "replace-zeros", "std::vector<float>")? {
        Value::Floats(v) => v,
        _ => Vec::new(),
    };
    let rescaleopts = match retrieve(g, r, &parser, "--rescale", "std::vector<std::string>")? {
        Value::Strs(v) => v,
        _ => Vec::new(),
    };
    let rescaleonly = parser.exists(g, r.err, "rescale-only")?;
    if rescaleonly && rescaleopts.is_empty() {
        let _ = writeln!(
            r.out,
            "ERROR: --rescale-only specified but --rescale options not set"
        );
        return Err(Fatal::Exit(1));
    }

    let mut rescale = false;
    let mut rescaletarget = 0.0f64;
    let mut rescaleids: Vec<i32> = Vec::new();
    let mut segrescale: Option<Mri> = None;
    if !rescaleopts.is_empty() {
        if rescaleopts.len() < 3 {
            let _ = writeln!(r.out, "--rescale requires at least 3 options");
            return Err(Fatal::Exit(1));
        }
        rescale = true;
        if let Some(v) = sscanf_f64(rescaleopts[0].as_bytes()) {
            rescaletarget = v;
        }
        segrescale = read(g, r, &rescaleopts[1])?;
        if segrescale.is_none() {
            return Err(Fatal::Exit(1));
        }
        for o in &rescaleopts[2..] {
            rescaleids.push(atoi(o.as_bytes()));
        }
        let _ = write!(
            r.out,
            "Rescaling {} {} ",
            cfmt::f(rescaletarget, 6),
            rescaleopts[1]
        );
        for id in &rescaleids {
            let _ = write!(r.out, "{id} ");
        }
        let _ = writeln!(r.out);
    }

    // FreeSurfer's ITK runs on one thread unless -e says otherwise
    let mut threads: i32 = 1;
    let given = parser.exists(g, r.err, "threads-nondetermistic")?;
    if given && let Value::Int(n) = retrieve(g, r, &parser, "threads-nondetermistic", "int")? {
        threads = n;
    }
    if threads > 1 {
        let _ = writeln!(
            r.out,
            "threads {threads} > 1 -- ITK routines may be non-deterministic"
        );
        g.notices.add(
            &FS_1332,
            format!(
                "{NAME} --threads-nondetermistic {threads}: the one-thread output (FreeSurfer's depends on the thread count)"
            ),
        );
    }
    let port_threads = if given {
        romp::max_threads(threads.max(1) as usize)
    } else {
        romp::run_threads(r.threads)
    };

    let mut dtype = MRI_FLOAT;
    if parser.exists(g, r.err, "dtype")? {
        let d = match retrieve(g, r, &parser, "dtype", "std::string")? {
            Value::Str(s) => s,
            _ => String::new(),
        };
        let lower = d.to_ascii_lowercase();
        dtype = match lower.as_str() {
            "float" => MRI_FLOAT,
            "uchar" => MRI_UCHAR,
            "int" => MRI_INT,
            _ => {
                log::fatal(g, r.err, 1, &format!("unrecognized target dtype '{lower}'"))?;
                MRI_FLOAT
            }
        };
    }

    let has_mask = parser.exists(g, r.err, "mask")?;
    let mut mri_mask_vol: Option<Mri> = None;
    if has_mask {
        let name = match retrieve(g, r, &parser, "mask", "std::string")? {
            Value::Str(s) => s,
            _ => String::new(),
        };
        mri_mask_vol = read(g, r, &name)?;
        if mri_mask_vol.is_none() && !g.notices.reproduce() {
            return Err(unread(g, "mask"));
        }
    }

    let Some(mut mri) = read(g, r, &inputname)? else {
        return Err(unread(g, "input"));
    };
    if rescale && rescaleonly {
        let seg = segrescale.as_ref().expect("read above");
        let tmp = mri_rescale_by_seg(
            g,
            r.out,
            r.err,
            &mri,
            seg,
            &rescaleids,
            rescaletarget,
            mri_mask_vol.as_ref(),
        )?;
        let Some(mut tmp) = tmp else {
            return Err(Fatal::Exit(1));
        };
        write(g, r, &mut tmp, &outputname)?;
        let _ = writeln!(
            r.out,
            "Input rescaled. Rescaling only specified, so exiting now"
        );
        let _ = writeln!(r.out, "{NAME} done");
        return Err(Fatal::Exit(0));
    }

    let mut masknonzero: Option<Mri> = None;
    let mut nreplace: i32 = 0;
    if !replace0.is_empty() {
        let _ = writeln!(
            r.out,
            "Replacing zeros: offset={} scale={}",
            cfmt::f(f64::from(replace0[0]), 6),
            cfmt::f(f64::from(replace0[1]), 6)
        );
        if mri.mtype != MRI_FLOAT {
            let _ = writeln!(r.out, "Changing type from {} to MRI_FLOAT", mri.mtype);
            match mri_change_type(g, r.out, r.err, r.env, &mri, MRI_FLOAT, 0.0, 1.0, 1)? {
                Some(m) => mri = m,
                None => return Err(unread(g, "input (as float)")),
            }
        }
        masknonzero = match mri_binarize(g, r.out, r.err, Pair::New(&mri), 0.000001, 0.0, 1.0)? {
            Ret::New(m) => Some(m),
            _ => None,
        };
        let nz = masknonzero.as_ref().expect("a new volume");
        g.drand48.srand48(53);
        for c in 0..mri.vg.width {
            for rr in 0..mri.vg.height {
                for s in 0..mri.vg.depth {
                    if f64::from(mri_get_vox_val(g, r.err, nz, c, rr, s, 0, 0)?) > 0.5 {
                        continue;
                    }
                    let val = f64::from(replace0[0]) + f64::from(replace0[1]) * g.drand48.drand48();
                    mri_set_vox_val(g, r.err, &mut mri, c, rr, s, 0, val as f32, 0)?;
                    nreplace = nreplace.wrapping_add(1);
                }
            }
        }
        let _ = writeln!(r.out, "Replaced {nreplace} voxels");
    }

    if mri.nframes != 1 {
        log::fatal(
            g,
            r.err,
            1,
            &format!("input cannot be 4D (has {} frames)", mri.nframes),
        )?;
    }

    let input = match to_itk_image(g, r.err, &mri, 0)? {
        Ok(i) => i,
        Err(e) => return Err(itk_throw(g, r, NAME, &e)),
    };

    let mask_image = if has_mask {
        let Some(mm) = mri_mask_vol.as_mut() else {
            // FreeSurfer binarises the mask it could not read
            return Err(unread(g, "mask"));
        };
        for z in 0..mm.vg.depth {
            for y in 0..mm.vg.height {
                for x in 0..mm.vg.width {
                    let value = mri_get_vox_val(g, r.err, mm, x, y, z, 0, 0)?;
                    let target = if value > 0.0 { 1.0 } else { 0.0 };
                    mri_set_vox_val(g, r.err, mm, x, y, z, 0, target, 0)?;
                }
            }
        }
        match to_itk_image(g, r.err, mm, 0)? {
            Ok(i) => Some(i),
            Err(e) => return Err(itk_throw(g, r, NAME, &e)),
        }
    } else {
        None
    };

    let mut iterations: Vec<i32> = vec![50, 50, 50, 50];
    if parser.exists(g, r.err, "iters")?
        && let Value::Ints(v) = retrieve(g, r, &parser, "iters", "std::vector<int>")?
    {
        iterations = v;
    }
    if let Some(&n) = iterations.iter().find(|&&n| n < 0) {
        g.notices.add(
            &FS_1331,
            if g.notices.reproduce() {
                format!(
                    "{NAME} --iters {n}: {} iterations, as in FreeSurfer",
                    n as u32
                )
            } else {
                format!(
                    "{NAME} --iters {n}: an error (FreeSurfer runs {} iterations)",
                    n as u32
                )
            },
        );
        if !g.notices.reproduce() {
            log::error(
                g,
                r.err,
                &format!("--iters {n}: the number of iterations cannot be negative"),
            );
            return Err(Fatal::Exit(1));
        }
    }
    let mut shrink: i32 = 4;
    if parser.exists(g, r.err, "shrink")?
        && let Value::Int(n) = retrieve(g, r, &parser, "shrink", "int")?
    {
        shrink = n;
    }
    let settings = N4Settings {
        iterations: iterations.iter().map(|&n| n as u32).collect(),
        shrink: (shrink as u32).max(1),
        threads: port_threads,
        mode: g.notices.mode(),
        glibc: g.original_rounding(),
        correct_zeros: false,
    };
    let corrected = match n4_correct(g, &input, mask_image.as_ref(), &settings)? {
        Ok(c) => c,
        Err(e) => return Err(itk_throw(g, r, NAME, &e)),
    };
    drop(mask_image);
    drop(input);

    let mut dest = mri_alloc_sequence(
        g,
        r.out,
        r.err,
        mri.vg.width,
        mri.vg.height,
        mri.vg.depth,
        dtype,
        mri.nframes,
    )?;
    mri_copy_header(g, r.out, r.err, &mri, Some(&mut dest))?;
    load_itk_image(g, r.err, &mut dest, &corrected, 0)?;
    drop(corrected);

    if !replace0.is_empty() {
        if nreplace > 0 && replace0[2] != 0.0 {
            let _ = writeln!(r.out, "Remasking {nreplace}");
            let nz = masknonzero.as_ref().expect("made with the replacement");
            mri_mask(g, r.out, r.err, r.env, Pair::Same(&mut dest), nz, 0, 0.0)?;
        } else if nreplace > 0 {
            let _ = writeln!(r.out, "Not remasking");
        } else {
            let _ = writeln!(r.out, "No voxels to remask");
        }
    }

    if rescale {
        let seg = segrescale.as_ref().expect("read above");
        let tmp = mri_rescale_by_seg(
            g,
            r.out,
            r.err,
            &dest,
            seg,
            &rescaleids,
            rescaletarget,
            mri_mask_vol.as_ref(),
        )?;
        let Some(tmp) = tmp else {
            return Err(Fatal::Exit(1));
        };
        dest = tmp;
    }

    write(g, r, &mut dest, &outputname)?;
    let _ = writeln!(r.out, "{NAME} done");
    Ok(())
}
