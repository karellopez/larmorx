// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mri_cor2label`'s command line (`parse_commandline`, `check_options`, `print_usage`,
//! `print_help`, `print_version`, `argnerr`).

use std::io::Write;

use larmorx_core::defects::{FS_1955, FS_1956, FS_1957, FS_1961};
use larmorx_freesurfer_core::cmdargs::{cmd_arg_n_err, cmd_is_flag};
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::Fatal;
use larmorx_freesurfer_core::run::Environment;
use larmorx_freesurfer_core::version::get_version;

use super::main::NAME;
use crate::cmdline::{scan_d, scan_lf};
use crate::program::Run;

const USAGE: &str = include_str!("usage.txt");
const HELP: &str = include_str!("help.txt");
/// `surfpath[2000]`.
pub const PATH_ROOM: usize = 2000;

/// The call's settings.
pub struct Options {
    pub input: Option<String>,
    pub label: Option<String>,
    pub volume: Option<String>,
    pub id: i32,
    pub stat: bool,
    pub thresh: Option<f64>,
    /// `DoSurf`.
    pub do_surf: bool,
    pub subject: Option<String>,
    pub hemi: Option<String>,
    pub surf_name: String,
    /// `surfpath`.
    pub surf_path: String,
    pub mask: Option<String>,
    /// `maskbval`.
    pub mask_value: i32,
    /// `--opt`: the target, the step, the values' map.
    pub opt: Option<(f64, f64, String)>,
    pub dilate: i32,
    pub erode: i32,
    pub ring: i32,
    pub clean: bool,
    pub verbose: bool,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            input: None,
            label: None,
            volume: None,
            id: -1,
            stat: false,
            thresh: None,
            do_surf: false,
            subject: None,
            hemi: None,
            surf_name: "white".to_owned(),
            surf_path: String::new(),
            mask: None,
            mask_value: 1,
            opt: None,
            dilate: 0,
            erode: 0,
            ring: 0,
            clean: false,
            verbose: false,
        }
    }
}

/// `usage_exit()`: the usage, status 1.
pub fn usage_exit(r: &mut Run) -> Fatal {
    let _ = r.out.write_all(USAGE.as_bytes());
    Fatal::Exit(1)
}

/// A line on standard output, then status 1.
pub fn fail(r: &mut Run, text: &str) -> Fatal {
    let _ = writeln!(r.out, "{text}");
    Fatal::Exit(1)
}

/// `strcpy(surfpath, name)`, `sprintf(surfpath, ...)`: FS-1961, a name of 2,000 bytes or more ends
/// FreeSurfer (its checked buffer); larmorx keeps the whole name by default.
pub fn fits(g: &mut Globals, r: &mut Run, name: String) -> Result<String, Fatal> {
    if name.len() < PATH_ROOM {
        return Ok(name);
    }
    g.notices.add(
        &FS_1961,
        format!("{NAME}: a surface's name of {} bytes, {PATH_ROOM} or more, does not fit FreeSurfer's buffer", name.len()),
    );
    if g.notices.reproduce() {
        return Err(r.overflow());
    }
    Ok(name)
}

/// `parse_commandline(argc, argv)`: every option in turn; one that lacks its values ends with
/// status 255, an unknown one too; a number that cannot be read leaves its setting as it was.
pub fn parse(
    g: &mut Globals,
    r: &mut Run,
    env: &mut Environment,
    args: &[String],
) -> Result<Options, Fatal> {
    let mut o = Options::default();
    // `nargs`: the arguments an option takes with itself, kept from one to the next
    let mut nargs = 0usize;
    let mut rest = args;
    while let Some(option) = rest.first().map(String::as_str) {
        let left = rest.len();
        let need = |r: &mut Run, n: usize, say: i32| {
            if left < n {
                Err(cmd_arg_n_err(r.err, option, say))
            } else {
                Ok(())
            }
        };
        if option.eq_ignore_ascii_case("--help") {
            let _ = r.out.write_all(USAGE.as_bytes());
            let _ = write!(r.out, "\n{}\n\n{HELP}", get_version());
            return Err(Fatal::Exit(1));
        }
        if option.eq_ignore_ascii_case("--version") {
            let _ = writeln!(r.err, "{}", get_version());
            return Err(Fatal::Exit(1));
        }
        match option {
            "--c" | "--i" => {
                need(r, 2, 1)?;
                o.input = Some(rest[1].clone());
                nargs = 2;
            }
            "--l" => {
                need(r, 2, 1)?;
                o.label = Some(rest[1].clone());
                nargs = 2;
            }
            "--m" => {
                need(r, 3, 2)?;
                o.mask_value = scan_d(g, &rest[2]).unwrap_or(o.mask_value);
                let _ = writeln!(r.out, "{} {}", rest[1], o.mask_value);
                o.mask = Some(rest[1].clone());
                nargs = 3;
            }
            "--v" => {
                need(r, 2, 1)?;
                o.volume = Some(rest[1].clone());
                nargs = 2;
            }
            "--id" => {
                need(r, 2, 1)?;
                o.id = scan_d(g, &rest[1]).unwrap_or(o.id);
                nargs = 2;
            }
            "--thresh" => {
                need(r, 2, 1)?;
                o.thresh = Some(scan_lf(g, &rest[1]).or(o.thresh).unwrap_or(0.0));
                o.id = 1;
                nargs = 2;
            }
            "--stat" => {
                o.stat = true;
                nargs = 1;
            }
            "--surf" => {
                need(r, 2, 3)?;
                if left < 3 {
                    // FS-1956: the hemisphere is a NULL
                    g.notices.add(
                        &FS_1956,
                        format!("{NAME}: --surf {} without a hemisphere", rest[1]),
                    );
                    if !g.notices.reproduce() {
                        return Err(cmd_arg_n_err(r.err, option, 2));
                    }
                }
                o.subject = Some(rest[1].clone());
                o.hemi = rest.get(2).cloned();
                nargs = 3;
                if let Some(name) = rest.get(3).filter(|a| !cmd_is_flag(a)) {
                    o.surf_name.clone_from(name);
                    nargs = 4;
                }
                o.do_surf = true;
            }
            "--sd" => {
                need(r, 2, 1)?;
                env.set("SUBJECTS_DIR", rest[1].clone());
                nargs = 2;
            }
            "--surf-path" => {
                let Some(name) = rest.get(1).cloned() else {
                    g.notices.add(
                        &FS_1956,
                        format!("{NAME}: --surf-path without its value: FreeSurfer copies a NULL and crashes"),
                    );
                    if g.notices.reproduce() {
                        return Err(r.crash());
                    }
                    return Err(cmd_arg_n_err(r.err, option, 1));
                };
                o.surf_path = fits(g, r, name)?;
                o.subject = Some(String::new());
                o.do_surf = true;
                if nargs != 2 {
                    // FS-1955: `nargs` is the option's before
                    g.notices.add(
                        &FS_1955,
                        format!("{NAME}: --surf-path after an option of {} values: FreeSurfer goes on {nargs} arguments after it, not 2", nargs.saturating_sub(1)),
                    );
                    if !g.notices.reproduce() {
                        nargs = 2;
                    } else if nargs == 0 {
                        let _ = writeln!(
                            r.err,
                            "{NAME}: --surf-path as the first option (FreeSurfer reads it for ever)"
                        );
                        return Err(Fatal::Exit(1));
                    }
                }
            }
            "--opt" => {
                need(r, 4, 3)?;
                let old = o.opt.take().unwrap_or_default();
                o.opt = Some((
                    scan_lf(g, &rest[1]).unwrap_or(old.0),
                    scan_lf(g, &rest[2]).unwrap_or(old.1),
                    rest[3].clone(),
                ));
                o.id = 1;
                nargs = 4;
            }
            "--dilate" | "--erode" | "--ring" => {
                need(r, 2, 1)?;
                let to = match option {
                    "--dilate" => &mut o.dilate,
                    "--erode" => &mut o.erode,
                    _ => &mut o.ring,
                };
                *to = scan_d(g, &rest[1]).unwrap_or(*to);
                nargs = 2;
            }
            "--remove-holes-islands" => {
                o.clean = true;
                nargs = 1;
            }
            "--synthlabel" => nargs = 1,
            "--verbose" => {
                o.verbose = true;
                nargs = 1;
            }
            _ => {
                let _ = writeln!(r.err, "ERROR: Option {option} unknown");
                return Err(Fatal::Exit(255));
            }
        }
        rest = &rest[nargs.min(left)..];
    }
    Ok(o)
}

/// `check_options()`.
pub fn check(g: &mut Globals, r: &mut Run, o: &Options) -> Result<(), Fatal> {
    let stop = |r: &mut Run, text: &str| {
        let _ = writeln!(r.err, "{text}");
        Err(Fatal::Exit(1))
    };
    if o.input.is_none() {
        return stop(r, "ERROR: must supply an input");
    }
    if o.label.is_none() && o.volume.is_none() {
        return stop(r, "ERROR: must supply a label or volume file");
    }
    if o.id == -1 && !o.stat {
        return stop(r, "ERROR: must supply a label id or --stat or --thresh");
    }
    if o.id != -1 && o.stat {
        return stop(r, "ERROR: cannot supply both label id and --stat");
    }
    if o.do_surf {
        return Ok(());
    }
    for (asked, option) in [
        (o.dilate != 0, "--dilate"),
        (o.erode != 0, "--erode"),
        (o.clean, "--remove-holes-islands"),
    ] {
        if asked {
            return Err(fail(r, &format!("ERROR: {option} requires a surface")));
        }
    }
    // FS-1957: FreeSurfer does nothing for these two
    for (asked, option) in [(o.ring > 0, "--ring"), (o.mask.is_some(), "--m")] {
        if asked {
            g.notices.add(
                &FS_1957,
                format!("{NAME}: {option} without a surface is ignored by FreeSurfer"),
            );
            if !g.notices.reproduce() {
                return Err(fail(r, &format!("ERROR: {option} requires a surface")));
            }
        }
    }
    Ok(())
}
