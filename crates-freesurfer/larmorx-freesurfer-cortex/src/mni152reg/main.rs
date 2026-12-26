// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mni152reg` (`scripts/mni152reg`, 278 lines of tcsh): `mni152reg --s <subject> [--1] [--sym] [--o <registration>]
//! [--save-vol]`: FSL's MNI152 brain (`$FSLDIR/data/standard`, the user's own: larmorx-freesurfer ships none) registered to the
//! subject with `fslregister` at 12 degrees of freedom; `--save-vol` resamples it onto the subject's `orig.mgz`
//! (`mri_vol2vol`). `bbregister --feat` runs it.
//!
//! Defects: FS-1274, FS-1277, FS-1278 as in the other scripts.

use std::io::Write;

use larmorx_freesurfer_core::run::Settings;
use larmorx_freesurfer_volumes::script::{Flow, Log, Sh};
use larmorx_freesurfer_volumes::seg2cc::main::{asks, debug_line, dollar0};

use crate::bbregister::main::{Cmd, ended, piped, words};
use crate::fslregister::main::installation;
use crate::scripts::value;

/// The script's name.
pub const NAME: &str = "mni152reg";
const VERSION: &str = "mni152reg 8.2.0";
const USAGE: &str = include_str!("usage.txt");
/// The script's version and what follows `BEGINHELP` in the installed script.
const HELP: &str = include_str!("help.txt");

/// `mni152reg`'s entry point: its original arguments (without the script's name), the settings, the two streams; the exit
/// status.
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
    res: u8,
    out: Option<String>,
    sym: bool,
    save: bool,
}

fn parse(sh: &mut Sh, args: &[String]) -> Flow<Opts> {
    let mut o = Opts {
        subject: None,
        res: 2,
        out: None,
        sym: false,
        save: false,
    };
    let mut i = 0;
    while i < args.len() {
        let flag = args[i].clone();
        i += 1;
        match flag.as_str() {
            "--s" => o.subject = Some(value(sh, args, &mut i, &flag)?),
            "--o" => o.out = Some(value(sh, args, &mut i, &flag)?),
            "--1" => o.res = 1,
            "--2" => o.res = 2,
            "--sym" => o.sym = true,
            "--save-vol" => o.save = true,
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

fn main(sh: &mut Sh, args: &[String]) -> Flow {
    for a in args {
        sh.check_name("the argument", a);
    }
    if args.is_empty() {
        let _ = sh.out.write_all(USAGE.as_bytes());
        return Err(1);
    }
    if asks(sh, args, "help") {
        let _ = sh.out.write_all(USAGE.as_bytes());
        let _ = sh.out.write_all(HELP.as_bytes());
        return Err(1);
    }
    if asks(sh, args, "version") {
        sh.say(VERSION);
        return Ok(());
    }
    let home = installation(sh)?;
    let o = parse(sh, args)?;
    let Some(subject) = o.subject.clone() else {
        return Err(refused(sh, "must spec subject"));
    };
    let subjects = sh.var_or_stop("SUBJECTS_DIR")?;
    let folder = format!("{subjects}/{subject}");
    if !sh.exists(&folder) {
        return Err(refused(sh, &format!("cannot find {subject}")));
    }
    let sym = if o.sym { "_symmetric" } else { "" };
    let fsl = sh.var_or_stop("FSLDIR")?;
    let brain = format!(
        "{fsl}/data/standard/MNI152_T1_{}mm_brain{sym}.nii.gz",
        o.res
    );
    if !sh.exists(&brain) {
        return Err(refused(sh, &format!("cannot find {brain}")));
    }
    let started = words(&sh.date()).join(" ");
    let sym = if o.sym { ".sym" } else { "" };
    let (reg, lta, log) = match &o.out {
        Some(r) => (r.clone(), format!("{r}.lta"), format!("{r}.log")),
        None => {
            let base = format!("{folder}/mri/transforms/reg.mni152.{}mm{sym}", o.res);
            (
                format!("{base}.dat"),
                format!("{base}.lta"),
                format!("{folder}/scripts/mni152reg.log"),
            )
        }
    };
    sh.rm_f(&log);
    let lf = Log {
        name: log,
        fixed: None,
    };
    sh.append_say(&lf, "Log file for mni152reg")?;
    let d = sh.date();
    sh.tee(&lf, format!("{d}\n").as_bytes());
    sh.tee_say(&lf, "");
    sh.tee_say(&lf, &format!("setenv SUBJECTS_DIR {subjects}"));
    let here = sh.pwd();
    sh.tee_say(&lf, &format!("cd {here}"));
    let mut line = vec![home.map_or_else(|| NAME.to_owned(), |h| dollar0(sh, &h, NAME))];
    line.extend(args.iter().cloned());
    sh.tee_echo(&lf, &line);
    sh.tee_say(&lf, "");
    let system = sh.uname_a();
    sh.tee(&lf, format!("{system}\n").as_bytes());

    let pid = std::process::id();
    let tmp = if sh.dir_writable("/scratch") {
        format!("/scratch/mni152reg.{pid}")
    } else {
        format!("{folder}/tmp/mni152reg.{pid}")
    };
    let mut c = Cmd::new("fslregister");
    c.add("--mov", &brain);
    c.add("--s", &subject);
    c.add("--reg", &reg);
    c.add("--dof 12 --tmp", &tmp);
    c.add("--cleanup --lta", &lta);
    step(sh, &lf, &c)?;
    if o.save {
        let mut c = Cmd::new("mri_vol2vol");
        c.add("--mov", &brain);
        c.add("--targ", &format!("{folder}/mri/orig.mgz"));
        c.add("--reg", &lta);
        c.add("--inv --o", &format!("{folder}/mri/mni152{sym}.orig.mgz"));
        c.word(true, "--no-save-reg");
        step(sh, &lf, &c)?;
    }
    let ended = words(&sh.date()).join(" ");
    sh.tee_say(&lf, &format!("Started at {started}"));
    sh.tee_say(&lf, &format!("Ended at {ended}"));
    sh.tee_say(&lf, "mni152reg done");
    Ok(())
}

fn refused(sh: &mut Sh, why: &str) -> u8 {
    sh.say(&format!("ERROR: {why}"));
    1
}

/// `echo $cmd | tee -a $LF; $cmd | tee -a $LF; if($status) exit 1;`.
fn step(sh: &mut Sh, lf: &Log, c: &Cmd) -> Flow {
    sh.tee_echo(lf, &c.0);
    let (status, t) = piped(sh, lf, c, false);
    ended(sh, status, t)
}
