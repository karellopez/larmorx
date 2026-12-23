// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mri_seg_diff`'s `main` (`mri_seg_diff/mri_seg_diff.cpp` 95-385), with `MRIsegDiff` and
//! `MRIsegMergeDiff` (`utils/mri2.cpp` 2994-3066).
//!
//! - `mri_seg_diff --seg1 <a> --seg2 <b> --diff <d>`: the voxels where the two segmentations differ, `b`'s
//!   label there and 256 (`Voxel-Unchanged`) elsewhere, a volume of whole numbers on `b`'s grid. When
//!   none differs, no file is written unless `--diff-force` is given.
//! - `mri_seg_diff --seg <a> --diff-in <d> --merged <m>`: `a` with every voxel of `d` that is not 256 put in.
//!
//! recon-all runs the first on a second run, when a person edited `aseg.presurf.mgz`, and the second
//! after it made the segmentation again. Only the first frame counts.
//!
//! Defects (`larmorx_core::defects`):
//! - **FS-1807**: the sizes of the two volumes are not compared: the voxels one of them does not have
//!   are read from other memory (or crash). By default an error, status 1. `reproduce` compares the
//!   voxels both have; the others, whose values FreeSurfer takes from its memory, are read as 0.
//! - **FS-1808**: a volume that cannot be written ends with status 0. By default status 1.

use std::io::Write;

use larmorx_core::defects::{FS_1807, FS_1808};
use larmorx_freesurfer_core::affine::float_to_int;
use larmorx_freesurfer_core::cmdargs::{cmd_arg_n_err, cmd_single_dash};
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::Fatal;
use larmorx_freesurfer_core::run::Settings;
use larmorx_freesurfer_core::system;
use larmorx_freesurfer_core::version::{argv2cmdline, get_version, ver_user};
use larmorx_freesurfer_cortex::program::{self, Run};
use larmorx_freesurfer_io::mriio::{mri_read_volume, mri_write};
use larmorx_freesurfer_mri::mri::{
    MGZ_INTENT_UNKNOWN, MRI_INT, Mri, mri_alloc_sequence, mri_copy_header,
};
use larmorx_freesurfer_mri::voxel::{mri_get_vox_val, mri_set_vox_val};
use larmorx_freesurfer_volume::cma::VOXEL_UNCHANGED;

/// The program's name.
pub const NAME: &str = "mri_seg_diff";
const USAGE: &str = include_str!("usage.txt");
const HELP: &str = include_str!("help.txt");

/// `mri_seg_diff`'s entry point.
pub fn run(args: &[String], settings: &Settings, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    program::run(NAME, main, args, settings, out, err)
}

/// The options (the file-scope variables of `mri_seg_diff.cpp`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Options {
    seg1: Option<String>,
    seg2: Option<String>,
    diff: Option<String>,
    diff_in: Option<String>,
    merged: Option<String>,
    force: bool,
    check_only: bool,
}

fn usage(r: &mut Run) -> Fatal {
    let _ = write!(r.out, "{}", USAGE.replace("@VERSION@", get_version()));
    Fatal::Exit(1)
}

/// `parse_commandline`.
fn parse(r: &mut Run, args: &[String]) -> Result<Options, Fatal> {
    let mut o = Options::default();
    let mut debug = false;
    let mut k = 0;
    while k < args.len() {
        let option = &args[k];
        if debug {
            let _ = writeln!(r.out, "{} {option}", args.len() - k);
        }
        k += 1;
        let mut value = |r: &mut Run| match args.get(k) {
            Some(v) => {
                k += 1;
                Ok(Some(v.clone()))
            }
            None => Err(cmd_arg_n_err(r.err, option, 1)),
        };
        match option.to_ascii_lowercase().as_str() {
            "--help" => {
                let end = usage(r);
                let _ = write!(r.out, "{HELP}");
                return Err(end);
            }
            "--version" => {
                let _ = writeln!(r.out, "{}", get_version());
                return Err(Fatal::Exit(1));
            }
            "--debug" => debug = true,
            "--checkopts" => o.check_only = true,
            "--nocheckopts" => o.check_only = false,
            "--diff-force" => o.force = true,
            "--seg1" | "--seg" => o.seg1 = value(r)?,
            "--seg2" => o.seg2 = value(r)?,
            "--diff" => o.diff = value(r)?,
            "--diff-in" => o.diff_in = value(r)?,
            "--merged" => o.merged = value(r)?,
            _ => {
                let _ = writeln!(r.err, "ERROR: Option {option} unknown");
                if cmd_single_dash(option) {
                    let _ = writeln!(r.err, "       Did you really mean -{option} ?");
                }
                return Err(Fatal::Exit(-1));
            }
        }
    }
    Ok(o)
}

/// `check_options`: what is wrong with the options.
fn wrong(o: &Options) -> Option<&'static str> {
    match (&o.seg1, &o.diff, &o.diff_in) {
        (None, _, _) => Some("need an input segmentation"),
        (_, None, None) => Some("no diff file specified"),
        (_, Some(_), Some(_)) => Some("cannot specify --diff and --diff-in"),
        (_, Some(_), None) if o.seg2.is_none() => Some("--seg2 with --diff"),
        (_, Some(_), None) if o.merged.is_some() => Some("cannot spec --merged with --diff"),
        (_, None, Some(_)) if o.merged.is_none() => Some("must spec --merged with --diff-in"),
        (_, None, Some(_)) if o.seg2.is_some() => Some("cannot spec --seg2 with --diff-in"),
        _ => None,
    }
}

/// `dump_options(stdout)`.
fn dump_options(g: &mut Globals, r: &mut Run, o: &Options, cmdline: &str) {
    let uts = system::uname(r.env);
    let (sys, node, machine) = uts.map_or_else(
        || (String::new(), String::new(), String::new()),
        |u| (u.sysname, u.nodename, u.machine),
    );
    let user = ver_user(g, r.env);
    let cwd = system::cwd(r.dir).unwrap_or_default();
    let name = |f: &Option<String>| f.clone().unwrap_or_else(|| "(null)".to_owned());
    let _ = write!(
        r.out,
        "\n{}\ncwd {cwd}\ncmdline {cmdline}\nsysname  {sys}\nhostname {node}\nmachine  {machine}\n\
         user     {user}\nSeg1     {}\nSeg2     {}\nDiff     {}\nInDiff   {}\nMerged   {}\n\
         ForceDiff {}\n",
        get_version(),
        name(&o.seg1),
        name(&o.seg2),
        name(&o.diff),
        name(&o.diff_in),
        name(&o.merged),
        i32::from(o.force)
    );
}

/// `mri_seg_diff`'s `main`.
pub fn main(g: &mut Globals, r: &mut Run, args: &[String]) -> Result<(), Fatal> {
    let rest = program::start(g, r, NAME, args)?;
    let mut argv = vec![g.progname.clone()];
    argv.extend_from_slice(&rest);
    let cmdline = argv2cmdline(&argv);
    if rest.is_empty() {
        return Err(usage(r));
    }
    let o = parse(r, &rest)?;
    if let Some(why) = wrong(&o) {
        let _ = writeln!(r.out, "ERROR: {why}");
        return Err(Fatal::Exit(1));
    }
    if o.check_only {
        return Ok(());
    }
    dump_options(g, r, &o, &cmdline);
    if r.env.get("SUBJECTS_DIR").is_none() {
        let _ = writeln!(r.out, "ERROR: SUBJECTS_DIR not defined in environment");
        return Err(Fatal::Exit(1));
    }
    let first = read(g, r, o.seg1.as_deref())?;
    let (merge, second, output) = match (&o.diff, &o.diff_in) {
        (Some(d), _) => {
            let _ = writeln!(r.out, "Computing difference between segmentations");
            (false, o.seg2.as_deref(), Some(d.as_str()))
        }
        (None, d) => {
            let _ = writeln!(r.out, "Merging difference segmentation");
            (true, d.as_deref(), o.merged.as_deref())
        }
    };
    let second = read(g, r, second)?;
    same_size(g, r, &first, &second)?;
    let mut result = if merge {
        merged(g, r, &first, &second)?
    } else {
        let (diff, differs) = difference(g, r, &first, &second)?;
        if differs {
            let _ = writeln!(r.out, "A difference found, saving.");
        } else {
            let _ = writeln!(r.out, "No difference found.");
            if !o.force {
                return Ok(());
            }
            let _ = writeln!(r.out, " ... but saving diff file anyway.");
        }
        diff
    };
    let output = output.expect("checked");
    let dir = r.dir;
    let status = mri_write(
        g,
        r.out,
        r.err,
        r.env,
        dir,
        &mut result,
        output,
        None,
        MGZ_INTENT_UNKNOWN,
    )?;
    if status != 0 {
        let how = if g.notices.reproduce() {
            "status 0, as in FreeSurfer"
        } else {
            "status 1 (FreeSurfer ends with 0)"
        };
        g.notices.add(
            &FS_1808,
            format!("{NAME}: '{output}' was not written: {how}"),
        );
        if g.notices.fix() {
            return Err(Fatal::Exit(1));
        }
    }
    Ok(())
}

fn read(g: &mut Globals, r: &mut Run, name: Option<&str>) -> Result<Mri, Fatal> {
    let dir = r.dir;
    mri_read_volume(g, r.out, r.err, r.env, dir, name.expect("checked"))?.ok_or(Fatal::Exit(1))
}

/// FS-1807: whether the two volumes have the same size.
fn same_size(g: &mut Globals, r: &mut Run, a: &Mri, b: &Mri) -> Result<(), Fatal> {
    let size = |m: &Mri| [m.width, m.height, m.depth];
    if size(a) == size(b) {
        return Ok(());
    }
    let text = |m: &Mri| size(m).map(|n| n.to_string()).join(" x ");
    let how = if g.notices.reproduce() {
        "a voxel one of them does not have is read as 0 (FreeSurfer reads its memory there, or crashes)"
    } else {
        "an error (FreeSurfer reads its memory for the voxels one of them does not have, or crashes)"
    };
    g.notices.add(
        &FS_1807,
        format!(
            "{NAME}: volumes of different sizes, {} and {}: {how}",
            text(a),
            text(b)
        ),
    );
    if g.notices.reproduce() {
        return Ok(());
    }
    let _ = writeln!(
        r.out,
        "ERROR: the two volumes have different sizes: {} and {}",
        text(a),
        text(b)
    );
    Err(Fatal::Exit(1))
}

/// `(int)MRIgetVoxVal(m, c, r, s, 0)`.
fn label(g: &mut Globals, r: &mut Run, m: &Mri, at: [i32; 3]) -> Result<i32, Fatal> {
    if at[0] >= m.width || at[1] >= m.height || at[2] >= m.depth {
        return Ok(0);
    }
    let v = mri_get_vox_val(g, r.err, m, at[0], at[1], at[2], 0, 0)?;
    Ok(if v.abs() < 2_147_483_648.0 {
        v as i32
    } else {
        float_to_int(g, f64::from(v), "a segmentation's label")
    })
}

/// A volume of whole numbers with the voxels `value` gives on `like`'s grid.
fn labelled(
    g: &mut Globals,
    r: &mut Run,
    like: &Mri,
    mut value: impl FnMut(&mut Globals, &mut Run, [i32; 3]) -> Result<i32, Fatal>,
) -> Result<Mri, Fatal> {
    let (w, h, d) = (like.width, like.height, like.depth);
    let mut to = mri_alloc_sequence(g, r.out, r.err, w, h, d, MRI_INT, 1)?;
    mri_copy_header(g, r.out, r.err, like, Some(&mut to))?;
    for z in 0..d {
        for y in 0..h {
            for x in 0..w {
                let v = value(g, r, [x, y, z])?;
                mri_set_vox_val(g, r.err, &mut to, x, y, z, 0, v as f32, 0)?;
            }
        }
    }
    Ok(to)
}

/// `MRIsegDiff(old, curr, &flag)`: the difference and whether there is one.
fn difference(g: &mut Globals, r: &mut Run, old: &Mri, curr: &Mri) -> Result<(Mri, bool), Fatal> {
    let mut differs = false;
    let diff = labelled(g, r, curr, |g, r, at| {
        let (a, b) = (label(g, r, old, at)?, label(g, r, curr, at)?);
        Ok(if a == b {
            VOXEL_UNCHANGED
        } else {
            differs = true;
            b
        })
    })?;
    Ok((diff, differs))
}

/// `MRIsegMergeDiff(old, diff)`.
fn merged(g: &mut Globals, r: &mut Run, old: &Mri, diff: &Mri) -> Result<Mri, Fatal> {
    labelled(g, r, old, |g, r, at| {
        let (a, d) = (label(g, r, old, at)?, label(g, r, diff, at)?);
        Ok(if d == VOXEL_UNCHANGED { a } else { d })
    })
}
