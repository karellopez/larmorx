// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mris_volmask`'s command line: `mris_volmask/cmd_line_interface.cpp` (`CCmdLineInterface`) with the
//! options `mris_volmask.cpp`'s `IoParams` gives it (328-476).
//!
//! The arguments that start with `--` come first, each compared exactly; the first argument that
//! does not is the subject, and what follows it is not looked at. An unknown option prints ` !!!
//! unknown option <name>` with the help and ends with status 1; `--help` and `--usage` print the help,
//! the rest is still read, then the program ends with status 0; no argument at all: the help, 0.

use std::io::Write;

use larmorx_core::defects::{FS_1699, FS_1902, FS_1903, FS_1904};
use larmorx_freesurfer_core::cstd::{atof, atoi};
use larmorx_freesurfer_core::fsenv::fsenv_get_subjects_dir;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::help_xml::output_help_xml;
use larmorx_freesurfer_core::log::Fatal;

use super::main::NAME;
use crate::program::{self, Run};

/// `mris_volmask.help.xml`, the text `PrintHelp` renders (`outputHelpXml`).
pub const HELP_XML: &[u8] = include_bytes!("mris_volmask.help.xml");

/// `IoParams`.
#[derive(Clone, Debug)]
pub struct Params {
    pub subject: String,
    pub subjects_dir: String,
    pub surf_white_root: String,
    pub surf_pial_root: String,
    pub aseg_name: String,
    pub out_root: String,
    pub label_background: u8,
    pub label_left_white: u8,
    pub label_left_ribbon: u8,
    pub label_right_white: u8,
    pub label_right_ribbon: u8,
    pub cap_value: f32,
    pub save_distance: bool,
    pub save_ribbon: bool,
    pub edit_aseg: bool,
    pub lh_only: bool,
    pub rh_only: bool,
    pub parallel: bool,
    /// FreeSurfer never gives this member its first value: false here (FS-1909).
    pub verbose: bool,
}

/// The labels, in the order `IoParams::parse` lists their options, and the fields they fill.
const LABELS: [&str; 5] = [
    "label_background",
    "label_left_white",
    "label_left_ribbon",
    "label_right_white",
    "label_right_ribbon",
];

/// `PrintHelp()`.
fn print_help(g: &mut Globals, r: &mut Run) {
    output_help_xml(g, r.out, r.err, Some(HELP_XML));
}

/// Whether C's `atoi` reads the whole text as one number.
fn whole_number(s: &str) -> bool {
    let t = s.trim_start_matches(|c: char| c.is_ascii_whitespace() || c == '\x0b');
    let t = t.strip_prefix(['+', '-']).unwrap_or(t);
    !t.is_empty() && t.bytes().all(|b| b.is_ascii_digit())
}

/// An error in an option's value (rule B): on standard error, status 1.
fn refuse(r: &mut Run, message: &str) -> Fatal {
    let _ = writeln!(r.err, "{NAME}: {message}");
    Fatal::Exit(1)
}

/// `IoParams()` and `IoParams::parse(ac, av)`: the arguments after the program's name.
pub fn parse(g: &mut Globals, r: &mut Run, args: &[String]) -> Result<Params, Fatal> {
    let mut p = Params {
        subject: String::new(),
        subjects_dir: fsenv_get_subjects_dir(r.env, r.out).unwrap_or_default(),
        surf_white_root: "white".to_owned(),
        surf_pial_root: "pial".to_owned(),
        aseg_name: "aseg".to_owned(),
        out_root: "ribbon".to_owned(),
        label_background: 0,
        label_left_white: 20,
        label_left_ribbon: 10,
        label_right_white: 120,
        label_right_ribbon: 110,
        cap_value: 3.0,
        save_distance: false,
        save_ribbon: false,
        edit_aseg: false,
        lh_only: false,
        rh_only: false,
        parallel: false,
        verbose: false,
    };
    if args.is_empty() {
        print_help(g, r);
        return Err(Fatal::Exit(0));
    }
    let mut labels = [0, 20, 10, 120, 110];
    let mut show_help = false;
    let mut at = 0;
    while let Some(opt) = args.get(at).and_then(|a| a.strip_prefix("--")) {
        at += 1;
        let label = LABELS.iter().position(|l| *l == opt);
        let text = match opt {
            "surf_white" => Some(&mut p.surf_white_root),
            "surf_pial" => Some(&mut p.surf_pial_root),
            "aseg_name" => Some(&mut p.aseg_name),
            "out_root" => Some(&mut p.out_root),
            "sd" => Some(&mut p.subjects_dir),
            _ => None,
        };
        if label.is_some() || opt == "cap_distance" {
            let Some(v) = args.get(at) else {
                // `atoi(NULL)`, `atof(NULL)`
                return Err(program::missing_value(
                    g,
                    r,
                    &FS_1904,
                    NAME,
                    &format!("--{opt}"),
                    "a number",
                ));
            };
            at += 1;
            match label {
                Some(k) => labels[k] = label_value(g, r, opt, v)?,
                None => p.cap_value = cap_value(g, r, v)?,
            }
        } else if let Some(text) = text {
            let Some(v) = args.get(at) else {
                return Err(missing_text(g, r, opt));
            };
            at += 1;
            text.clone_from(v);
        } else {
            match opt {
                "help" | "usage" => {
                    show_help = true;
                    print_help(g, r);
                }
                "save_distance" => p.save_distance = true,
                "lh-only" => p.lh_only = true,
                "rh-only" => p.rh_only = true,
                "parallel" => p.parallel = true,
                "verbose" => p.verbose = true,
                "edit_aseg" => p.edit_aseg = true,
                "save_ribbon" => p.save_ribbon = true,
                _ => {
                    let _ = write!(
                        r.out,
                        " !!! unknown option {opt} \n\n currently available command-line arguments are \n"
                    );
                    print_help(g, r);
                    let _ = write!(r.out, " \n ---- \n this application will now exit\n");
                    return Err(Fatal::Exit(1));
                }
            }
        }
    }
    if let Some(s) = args.get(at) {
        p.subject.clone_from(s);
    }
    if show_help {
        return Err(Fatal::Exit(0));
    }
    // (unsigned char)
    let [b, lw, lr, rw, rr] = labels.map(|v| v as u8);
    p.label_background = b;
    p.label_left_white = lw;
    p.label_left_ribbon = lr;
    p.label_right_white = rw;
    p.label_right_ribbon = rr;
    if p.lh_only && p.rh_only {
        g.notices.add(
            &FS_1699,
            format!("{NAME}: --lh-only with --rh-only: FreeSurfer takes the right hemisphere only (with --edit_aseg: neither)"),
        );
        if !g.notices.reproduce() {
            return Err(refuse(r, "--lh-only and --rh-only exclude each other"));
        }
    }
    Ok(p)
}

/// A label: FreeSurfer keeps `atoi`'s number modulo 256 (FS-1902).
fn label_value(g: &mut Globals, r: &mut Run, opt: &str, v: &str) -> Result<i32, Fatal> {
    let n = atoi(v.as_bytes());
    if !whole_number(v) || !(0..=255).contains(&n) {
        g.notices.add(
            &FS_1902,
            format!(
                "{NAME}: --{opt} {v}: FreeSurfer writes the label {}",
                n as u8
            ),
        );
        if !g.notices.reproduce() {
            return Err(refuse(
                r,
                &format!("--{opt} needs a whole number from 0 to 255, not '{v}'"),
            ));
        }
    }
    Ok(n)
}

/// The distances' limit: FreeSurfer takes any number, also none (`atof`'s 0) and those not above 0
/// (FS-1903).
fn cap_value(g: &mut Globals, r: &mut Run, v: &str) -> Result<f32, Fatal> {
    let x = atof(v.as_bytes()) as f32;
    if x > 0.0 && x.is_finite() {
        return Ok(x);
    }
    g.notices.add(
        &FS_1903,
        format!("{NAME}: --cap_distance {v}: with a limit of {x} FreeSurfer writes a mask without the surfaces"),
    );
    if g.notices.reproduce() {
        return Ok(x);
    }
    Err(refuse(
        r,
        &format!("--cap_distance needs a number above 0, not '{v}'"),
    ))
}

/// A text option without its text: FreeSurfer's `std::string` of a `NULL` throws, which its `main`
/// catches (status 1).
fn missing_text(g: &mut Globals, r: &mut Run, opt: &str) -> Fatal {
    g.notices.add(
        &FS_1904,
        format!("{NAME}: option '--{opt}' without its value: FreeSurfer's message is that of a string made from nothing"),
    );
    if g.notices.reproduce() {
        let _ = r.out.flush();
        let _ = write!(
            r.err,
            " Exception caught while parsing the command-line\nbasic_string::_M_construct null not valid\n"
        );
        return Fatal::Exit(1);
    }
    refuse(r, &format!("option --{opt} needs a value"))
}
