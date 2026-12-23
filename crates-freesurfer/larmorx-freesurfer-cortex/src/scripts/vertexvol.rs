// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `vertexvol` (`scripts/vertexvol`, 228 lines of tcsh, queue item 3.5-32): the cortex's volume at each
//! vertex of one hemisphere. `vertexvol --s <subject> --lh|--rh [--o <file>] [--th3|--no-th3]`, in the
//! subject's `surf` folder: `<h>.area.mid` = (`<h>.area` + `<h>.area.pial`) / 2 (`mris_calc`, twice)
//! when it is missing or older than either; then the volume, `mris_convert --volume` (the volume
//! between the white and the pial surface, in tetrahedra) when the output is missing or older than the
//! two surfaces and the cortex label, or with `--no-th3` always `<h>.area.mid` x `<h>.thickness`. The
//! output is `<h>.volume`. `--log`, `--nolog`, `--tmp`, `--tmpdir`, `--cleanup` and `--nocleanup` are
//! read and do nothing. `FS_GII` (`.gii`) is added to the overlays' names.
//!
//! The volume of `mris_convert` goes to a name with the hemisphere before it (`--o my.vol`:
//! `lh.my.vol`), so such an output is made again at every run (kept).
//!
//! FreeSurfer's defects, corrected by default: FS-1976 (a relative `SUBJECTS_DIR`: `mris_convert` runs
//! in the `surf` folder and does not find the subject), FS-1977 (`FS_GII` with `--no-th3`: the default
//! output is `<h>.volume.gii.gii`); FS-1274, FS-1277, FS-1278 as in the other scripts.

use std::io::Write;

use larmorx_core::defects::{FS_1976, FS_1977};
use larmorx_freesurfer_core::run::Settings;
use larmorx_freesurfer_volumes::csh;
use larmorx_freesurfer_volumes::script::{Flow, Sh, canonical};
use larmorx_freesurfer_volumes::seg2cc::main::{asks, debug_line};

use super::{run as program, sources, value};

/// The script's name.
pub const NAME: &str = "vertexvol";
const VERSION: &str = "vertexvol 8.2.0";
const USAGE: &str = include_str!("help/vertexvol.txt");

/// `vertexvol`'s entry point.
pub fn run(args: &[String], settings: &Settings, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    let mut sh = Sh::new(NAME, settings, out, err);
    let status = match main(&mut sh, args) {
        Ok(()) => 0,
        Err(s) => s,
    };
    sh.finish(status)
}

struct Opts {
    subject: Option<String>,
    hemi: Option<&'static str>,
    outfile: Option<String>,
    th3: bool,
}

fn parse_args(sh: &mut Sh, args: &[String]) -> Flow<Opts> {
    let mut o = Opts {
        subject: None,
        hemi: None,
        outfile: None,
        th3: true,
    };
    let mut i = 0;
    while i < args.len() {
        let flag = args[i].clone();
        i += 1;
        match flag.as_str() {
            "--o" => o.outfile = Some(value(sh, args, &mut i, &flag)?),
            "--s" => o.subject = Some(value(sh, args, &mut i, &flag)?),
            "--log" | "--tmp" | "--tmpdir" => {
                value(sh, args, &mut i, &flag)?;
            }
            "--th3" => o.th3 = true,
            "--no-th3" => o.th3 = false,
            "--lh" => o.hemi = Some("lh"),
            "--rh" => o.hemi = Some("rh"),
            "--nolog" | "--no-log" | "--nocleanup" | "--cleanup" => {}
            "--debug" => debug_line(sh),
            _ => {
                sh.echo(&words(&format!("ERROR: Flag {flag} unrecognized.")));
                sh.echo(args);
                return Err(1);
            }
        }
    }
    Ok(o)
}

fn words(line: &str) -> Vec<String> {
    line.split(' ').map(str::to_owned).collect()
}

fn main(sh: &mut Sh, args: &[String]) -> Flow {
    for a in args {
        sh.check_name("the argument", a);
    }
    let gii = sh.var("FS_GII").unwrap_or_default();
    sh.env.set("FS_GII", &gii);
    if args.is_empty() {
        let _ = sh.out.write_all(USAGE.as_bytes());
        return Err(1);
    }
    if asks(sh, args, "help") {
        let _ = sh.out.write_all(USAGE.as_bytes());
        sh.say(VERSION);
        return Err(1);
    }
    if asks(sh, args, "version") {
        sh.say(VERSION);
        return Ok(());
    }
    sources(sh)?;
    let o = parse_args(sh, args)?;
    let Some(subject) = o.subject else {
        sh.say("ERROR: must spec subject");
        return Err(1);
    };
    let Some(hemi) = o.hemi else {
        sh.say("ERROR: must spec hemi");
        return Err(1);
    };
    let subjects = sh.var_or_stop("SUBJECTS_DIR")?;
    sh.check_name("SUBJECTS_DIR", &subjects);
    if !sh.exists(&format!("{subjects}/{subject}")) {
        sh.say(&format!("ERROR: cannot find {subject}"));
        return Err(1);
    }
    let subjects = absolute(sh, subjects);
    let default = format!("{hemi}.volume{gii}");
    let subjdir = format!("{subjects}/{subject}");
    enter(sh, &format!("{subjdir}/surf"))?;
    let here = sh.pwd();
    sh.say(&here);
    let mid = format!("{hemi}.area.mid{gii}");
    let area = format!("{hemi}.area{gii}");
    let pial = format!("{hemi}.area.pial{gii}");
    if sh.update_needed(&mid, &[area.clone(), pial.clone()]).0 == "1" {
        step(sh, &["mris_calc", "-o", &mid, &area, "add", &pial])?;
        step(sh, &["mris_calc", "-o", &mid, &mid, "div", "2"])?;
    }
    if !o.th3 {
        let mut out = format!("{}{gii}", o.outfile.as_ref().unwrap_or(&default));
        if o.outfile.is_none() && !gii.is_empty() {
            let how = if sh.reproduce() {
                format!("written to '{out}', as in FreeSurfer")
            } else {
                format!("written to '{default}' (FreeSurfer: '{out}')")
            };
            sh.notice(&FS_1977, format!("{NAME} --no-th3 with FS_GII: {how}"));
            if !sh.reproduce() {
                out = default;
            }
        }
        let thick = format!("{hemi}.thickness{gii}");
        step(sh, &["mris_calc", "-o", &out, &mid, "mul", &thick])?;
        for f in ["mri", "surf"] {
            let d = format!("{subjdir}/{f}/.xdebug_mris_calc");
            if sh.exists(&d) {
                sh.rm_f(&d);
            }
        }
    } else {
        let out = o.outfile.unwrap_or(default);
        let sources = [
            format!("{subjdir}/surf/{hemi}.white"),
            format!("{subjdir}/surf/{hemi}.pial"),
            format!("{subjdir}/label/{hemi}.cortex.label"),
        ];
        if sh.update_needed(&out, &sources).0 == "1" {
            let to = format!("{subjdir}/surf/{out}");
            step(sh, &["mris_convert", "--volume", &subject, hemi, &to])?;
        }
    }
    sh.say(" ");
    sh.say("vertexvol Done");
    Ok(())
}

/// The subjects folder as the programs run from the `surf` folder need it (FS-1976).
fn absolute(sh: &mut Sh, subjects: String) -> String {
    if subjects.starts_with('/') || std::path::Path::new(&subjects).is_absolute() {
        return subjects;
    }
    if sh.reproduce() {
        sh.notice(
            &FS_1976,
            format!("{NAME}: the relative SUBJECTS_DIR '{subjects}' read again from the subject's surf folder, as in FreeSurfer"),
        );
        return subjects;
    }
    let full = canonical(&sh.cwd, &subjects).to_string_lossy().into_owned();
    sh.notice(
        &FS_1976,
        format!("{NAME}: the relative SUBJECTS_DIR '{subjects}' taken from the folder the script starts in: {full} (FreeSurfer reads it again from the subject's surf folder)"),
    );
    sh.env.set("SUBJECTS_DIR", &full);
    full
}

/// `cd <folder>`.
fn enter(sh: &mut Sh, folder: &str) -> Flow {
    match csh::enter(&sh.cwd, folder) {
        Ok(_) => {
            sh.cwd = canonical(&sh.cwd, folder);
            Ok(())
        }
        Err(line) => sh.stop(&line),
    }
}

/// `echo "$cmd"; $cmd; if($status) goto error_exit`.
fn step(sh: &mut Sh, cmd: &[&str]) -> Flow {
    let line = cmd.join(" ");
    sh.say(&line);
    let args: Vec<String> = cmd[1..].iter().map(|s| (*s).to_owned()).collect();
    if program(sh, cmd[0], &args) == 0 {
        return Ok(());
    }
    let date = sh.date();
    let _ = writeln!(sh.out, "{date}");
    sh.say("ERROR: vertexvol");
    let all: Vec<String> = cmd.iter().map(|s| (*s).to_owned()).collect();
    sh.echo(&all);
    Err(1)
}
