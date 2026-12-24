// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mri_diff`'s command line (`parse_commandline`, `mri_diff.cpp`): every option without case,
//! anywhere among the two volumes; `--help`, `--version` and `--merge-edits` do their work and end
//! the program where they stand; and the usage and help texts.

use std::cell::Cell;

use larmorx_core::defects::FS_2102;
use larmorx_freesurfer_core::cmdargs::{cmd_arg_n_err, cmd_single_dash};
use larmorx_freesurfer_core::diag::DIAG_INFO;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::Fatal;
use larmorx_freesurfer_core::version::get_version;
use larmorx_freesurfer_io::mriio::mri_read_volume;
use larmorx_freesurfer_mri::mri::Mri;
use larmorx_freesurfer_volume::mri2ops::mri_apply_edits;

use super::main::NAME;
use crate::cmdline::{scan_d, scan_lf};
use crate::program::Run;

const USAGE: &str = include_str!("usage.txt");
const HELP: &str = include_str!("help.txt");

/// The settings the options give (`mri_diff.cpp`'s file-scope variables).
#[allow(clippy::struct_excessive_bools)]
pub struct Options {
    pub vol1: Option<String>,
    pub vol2: Option<String>,
    pub debug: bool,
    pub verbose: bool,
    pub check_opts_only: bool,
    pub pixthresh: f64,
    pub resthresh: f64,
    pub geothresh: f64,
    pub countthresh: i32,
    /// `--log`: the text file.
    pub log: Option<String>,
    pub abs_diff: bool,
    pub diff_abs: bool,
    pub diff_pct: bool,
    pub avg: Option<String>,
    pub diff_vol: Option<String>,
    pub label_vol: Option<String>,
    pub colortable: bool,
    pub imaginary: bool,
    pub res: bool,
    pub acq: bool,
    pub pix: bool,
    pub geo: bool,
    pub ori: bool,
    pub prec: bool,
    /// `--segdiff`: the label (-1 all, -2 not asked for) and the volume's name.
    pub seg: i32,
    pub seg_vol: Option<String>,
    pub exit_on_diff: bool,
    pub rss: bool,
    pub ssd: bool,
    pub rms: bool,
    /// A volume asked for could not be written (FS-2088).
    pub unwritten: Cell<bool>,
}

impl Default for Options {
    fn default() -> Options {
        Options {
            vol1: None,
            vol2: None,
            debug: false,
            verbose: false,
            check_opts_only: false,
            pixthresh: 0.0,
            resthresh: 0.0,
            geothresh: 0.0,
            countthresh: 0,
            log: None,
            abs_diff: true,
            diff_abs: false,
            diff_pct: false,
            avg: None,
            diff_vol: None,
            label_vol: None,
            colortable: false,
            imaginary: false,
            res: true,
            acq: true,
            pix: true,
            geo: true,
            ori: true,
            prec: true,
            seg: -2,
            seg_vol: None,
            exit_on_diff: true,
            rss: false,
            ssd: false,
            rms: false,
            unwritten: Cell::new(false),
        }
    }
}

/// `print_usage()`.
pub fn print_usage(g: &Globals, r: &mut Run) {
    let _ = write!(
        r.out,
        "USAGE: {} <options> vol1file vol2file <options> \n{USAGE}\n{}\n",
        g.progname,
        get_version()
    );
    let _ = r.out.flush();
    let _ = r.out.write_all(b"\n");
}

/// `--merge-edits <newauto> <oldauto> <manedits> <merged>`: `MRIapplyEdits`, written; `exit(err)`.
fn merge_edits(g: &mut Globals, r: &mut Run, names: &[String]) -> Result<Fatal, Fatal> {
    let mut vols = Vec::with_capacity(3);
    for n in &names[..3] {
        let v = mri_read_volume(g, r.out, r.err, r.env, r.dir, n)?;
        vols.push(v.ok_or(Fatal::Exit(1))?);
    }
    let size = |m: &Mri| [m.vg.width, m.vg.height, m.vg.depth, m.nframes];
    if vols.iter().any(|v| size(v) != size(&vols[0])) {
        g.notices.add(
            &FS_2102,
            format!("{NAME}: --merge-edits of volumes of different sizes: FreeSurfer takes other voxels, or memory outside a volume"),
        );
        if g.notices.fix() {
            let _ = writeln!(r.err, "{NAME}: --merge-edits needs volumes of one size");
            return Err(Fatal::Exit(1));
        }
    }
    let merged = mri_apply_edits(g, r.out, r.err, &vols[0], &vols[1], &vols[2], None)?;
    let Some(mut merged) = merged.into_new() else {
        return Err(Fatal::Exit(1));
    };
    Ok(Fatal::Exit(
        super::main::write(g, r, &mut merged, &names[3])? & 0xff,
    ))
}

/// `parse_commandline(argc, argv)`.
pub fn parse(g: &mut Globals, r: &mut Run, args: &[String]) -> Result<Options, Fatal> {
    let mut o = Options::default();
    let mut i = 0;
    while i < args.len() {
        let option = &args[i];
        if o.debug {
            let _ = writeln!(r.out, "{} {option}", args.len() - i);
        }
        let rest = &args[i + 1..];
        i += 1;
        let need = |r: &mut Run, n: usize, said: i32| {
            if rest.len() < n {
                Err(cmd_arg_n_err(r.err, option, said))
            } else {
                Ok(())
            }
        };
        match option.to_ascii_lowercase().as_str() {
            "--help" => {
                print_usage(g, r);
                let _ = r.out.write_all(HELP.as_bytes());
                return Err(Fatal::Exit(1));
            }
            "--diag-debug" => g.gdiag |= DIAG_INFO,
            "--version" => {
                let _ = writeln!(r.out, "{}", get_version());
                return Err(Fatal::Exit(1));
            }
            "--debug" => o.debug = true,
            "--verbose" => o.verbose = true,
            "--checkopts" => o.check_opts_only = true,
            "--nocheckopts" => o.check_opts_only = false,
            "--no-exit-on-diff" | "--no-exit-on-error" => o.exit_on_diff = false,
            "--notallow-res" => o.res = false,
            "--notallow-acq" => o.acq = false,
            "--notallow-geo" => o.geo = false,
            "--notallow-prec" => o.prec = false,
            // (`CheckType`, which nothing reads)
            "--notallow-type" => {}
            "--notallow-pix" => o.pix = false,
            "--notallow-ori" => o.ori = false,
            "--no-absdiff" => o.abs_diff = false,
            "--absdiff" => o.abs_diff = true,
            "--diffabs" => o.diff_abs = true,
            "--diffpct" => o.diff_pct = true,
            "--rss" => o.rss = true,
            "--ssd" => o.ssd = true,
            "--rms" => (o.rms, o.pix) = (true, true),
            "--count" => o.pix = true,
            "--diff-ctab" => o.colortable = true,
            "--diff-imag" => o.imaginary = true,
            "--qa" => (o.pix, o.geo) = (false, false),
            "--pix-only" | "--po" | "--pixonly" => {
                o.pix = true;
                (o.res, o.acq, o.geo, o.prec, o.ori) = (false, false, false, false, false);
            }
            "--v1" => {
                need(r, 1, 1)?;
                o.vol1 = Some(rest[0].clone());
                i += 1;
            }
            "--v2" => {
                need(r, 1, 1)?;
                o.vol2 = Some(rest[0].clone());
                i += 1;
            }
            "--thresh" => {
                need(r, 1, 1)?;
                o.pixthresh = scan_lf(g, &rest[0]).unwrap_or(o.pixthresh);
                i += 1;
            }
            "--count-thresh" => {
                need(r, 1, 1)?;
                o.countthresh = scan_d(g, &rest[0]).unwrap_or(o.countthresh);
                i += 1;
            }
            "--res-thresh" => {
                need(r, 1, 1)?;
                o.resthresh = scan_lf(g, &rest[0]).unwrap_or(o.resthresh);
                o.res = true;
                i += 1;
            }
            "--geo-thresh" => {
                need(r, 1, 1)?;
                o.geothresh = scan_lf(g, &rest[0]).unwrap_or(o.geothresh);
                // (the resolution's check, not the geometry's)
                o.res = true;
                i += 1;
            }
            // (`rgbthresh`, which nothing reads)
            "--rgb-thresh" => {
                need(r, 1, 1)?;
                i += 1;
            }
            "--diff-file" | "--log" => {
                need(r, 1, 1)?;
                o.log = Some(rest[0].clone());
                i += 1;
            }
            "--diff" => {
                need(r, 1, 1)?;
                o.diff_vol = Some(rest[0].clone());
                o.pix = true;
                i += 1;
            }
            "--avg-diff" => {
                need(r, 1, 1)?;
                o.avg = Some(rest[0].clone());
                i += 1;
            }
            "--diff_label_suspicious" => {
                need(r, 1, 1)?;
                o.label_vol = Some(rest[0].clone());
                i += 1;
            }
            "--merge-edits" => {
                need(r, 4, 4)?;
                return Err(merge_edits(g, r, rest)?);
            }
            "--segdiff" => {
                need(r, 2, 1)?;
                o.seg = scan_d(g, &rest[0]).unwrap_or(o.seg);
                o.seg_vol = Some(rest[1].clone());
                (o.pix, o.res, o.acq) = (false, true, true);
                (o.geo, o.prec, o.ori) = (false, true, true);
                i += 2;
            }
            _ if o.vol1.is_none() => o.vol1 = Some(option.clone()),
            _ if o.vol2.is_none() => o.vol2 = Some(option.clone()),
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
