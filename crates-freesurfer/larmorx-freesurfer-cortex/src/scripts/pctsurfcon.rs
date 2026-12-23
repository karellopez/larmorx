// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `pctsurfcon` (`scripts/pctsurfcon`, 394 lines of tcsh, queue item 3.5-33): the contrast between
//! white and grey matter at each vertex. `pctsurfcon --s <subject> [options]`: for each hemisphere the
//! volume (`mri/rawavg.mgz`) 1 mm inside the white surface and 30 % of the thickness into the cortex
//! (`mri_vol2surf` twice), 100 times their difference over their mean (`mri_concat
//! --paired-diff-norm`) in `surf/<h>.w-g.pct.mgh`, and its statistics by the structures of `aparc`
//! (`mri_segstats`) in `stats/<h>.w-g.pct.stats`. The log, `scripts/pctsurfcon.log`, holds only the
//! run's description (the commands and what they say go to standard output).
//!
//! FreeSurfer's defects the scripts share: FS-1274, FS-1277, FS-1278. `--reg`'s subject is read as
//! `reg2subject` reads it: the `subject` line of a transform `lta_convert` can read, else the file's
//! first line.

use std::io::Write;

use larmorx_freesurfer_core::run::Settings;
use larmorx_freesurfer_volumes::csh::basename;
use larmorx_freesurfer_volumes::script::{Flow, Log, Sh};
use larmorx_freesurfer_volumes::seg2cc::main::{asks, debug_line, dollar0};

use super::{is_lta, run as program, sources, value, words};

/// The script's name.
pub const NAME: &str = "pctsurfcon";
const VERSION: &str = "pctsurfcon 8.2.0";
const USAGE: &str = include_str!("help/pctsurfcon.txt");
const HELP: &str = include_str!("help/pctsurfcon-help.txt");

/// `pctsurfcon`'s entry point.
pub fn run(args: &[String], settings: &Settings, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    let mut sh = Sh::new(NAME, settings, out, err);
    let status = match main(&mut sh, args) {
        Ok(()) => 0,
        Err(s) => s,
    };
    sh.finish(status)
}

struct Opts {
    subject: Vec<String>,
    volume: String,
    mov: Option<String>,
    reg: Option<String>,
    mask: bool,
    lh: bool,
    rh: bool,
    grey_part: Option<String>,
    grey_mm: Option<String>,
    white_mm: String,
    interp: &'static str,
    base: String,
    sign: &'static str,
    pial: bool,
    ext: &'static str,
    tmpdir: Option<String>,
    cleanup: bool,
    log: bool,
}

fn parse_args(sh: &mut Sh, args: &[String]) -> Flow<Opts> {
    let mut o = Opts {
        subject: Vec::new(),
        volume: "rawavg".into(),
        mov: None,
        reg: None,
        mask: true,
        lh: true,
        rh: true,
        grey_part: None,
        grey_mm: None,
        white_mm: "1".into(),
        interp: "trilinear",
        base: "w-g.pct".into(),
        sign: "100",
        pial: false,
        ext: "mgh",
        tmpdir: None,
        cleanup: true,
        log: true,
    };
    let mut i = 0;
    while i < args.len() {
        let flag = args[i].clone();
        i += 1;
        match flag.as_str() {
            "--s" => {
                let s = value(sh, args, &mut i, &flag)?;
                o.subject = vec![basename(&s)];
            }
            "--fsvol" => o.volume = value(sh, args, &mut i, &flag)?,
            "--mov" | "--reg" => {
                let v = value(sh, args, &mut i, &flag)?;
                if !sh.exists(&v) {
                    sh.say(&format!("ERROR: cannot find {v}"));
                    return Err(1);
                }
                if flag == "--mov" {
                    o.mov = Some(v);
                } else {
                    o.subject = subject_of(sh, &v)?;
                    o.reg = Some(v);
                }
            }
            "--b" => o.base = value(sh, args, &mut i, &flag)?,
            "--no-mask" => o.mask = false,
            "--lh-only" | "--no-rh" => o.rh = false,
            "--rh-only" | "--no-lh" => o.lh = false,
            "--gm-proj-frac" => o.grey_part = Some(value(sh, args, &mut i, &flag)?),
            "--gm-proj-abs" => o.grey_mm = Some(value(sh, args, &mut i, &flag)?),
            "--wm-proj-abs" => o.white_mm = value(sh, args, &mut i, &flag)?,
            "--mgh" => o.ext = "mgh",
            "--mgz" => o.ext = "mgz",
            "--nii.gz" => o.ext = "nii.gz",
            "--nearest" => o.interp = "nearest",
            "--trilin" | "--trilinear" => o.interp = "trilinear",
            "--neg" => o.sign = "-100",
            "--pos" => o.sign = "100",
            "--pial" => o.pial = true,
            "--tmp" | "--tmpdir" => {
                o.tmpdir = Some(value(sh, args, &mut i, &flag)?);
                o.cleanup = false;
            }
            "--nocleanup" => o.cleanup = false,
            "--debug" => debug_line(sh),
            "--nolog" => o.log = false,
            _ => {
                sh.echo(&words(&format!("ERROR: Flag {flag} unrecognized.")));
                sh.echo(args);
                return Err(1);
            }
        }
    }
    Ok(o)
}

/// `` `reg2subject --r <file>` ``: the words of the registration's subject.
fn subject_of(sh: &mut Sh, file: &str) -> Flow<Vec<String>> {
    let lta = is_lta(sh, file);
    let (_, text) = sh.cat(file);
    let text = String::from_utf8_lossy(&text).into_owned();
    let mut lines = text.split('\n').map(words);
    Ok(if lta {
        lines
            .filter(|w| w.first().is_some_and(|f| f == "subject"))
            .flat_map(|w| w.get(1).cloned())
            .collect()
    } else {
        lines.next().unwrap_or_default()
    })
}

fn main(sh: &mut Sh, args: &[String]) -> Flow {
    for a in args {
        sh.check_name("the argument", a);
    }
    if args.is_empty() {
        let _ = sh.out.write_all(USAGE.as_bytes());
        return Err(1);
    }
    if asks(sh, args, "version") {
        sh.say(VERSION);
        return Ok(());
    }
    if asks(sh, args, "help") {
        let _ = sh.out.write_all(USAGE.as_bytes());
        let _ = sh.out.write_all(HELP.as_bytes());
        return Err(1);
    }
    let home = sources(sh)?;
    let o = parse_args(sh, args)?;
    if o.subject.is_empty() {
        sh.say("ERROR: must spec a subject id");
        return Err(1);
    }
    let subject = o.subject.join(" ");
    let subjects = sh.var_or_stop("SUBJECTS_DIR")?;
    sh.check_name("SUBJECTS_DIR", &subjects);
    let of = |part: &str| format!("{subjects}/{subject}/{part}");
    if !sh.exists(&format!("{subjects}/{subject}")) {
        sh.say(&format!("ERROR: cannot find {subject} in {subjects}"));
        return Err(1);
    }
    let mov = match &o.mov {
        Some(m) => m.clone(),
        None => of(&format!("mri/{}.mgz", o.volume)),
    };
    if !sh.exists(&mov) {
        sh.say(&format!("ERROR: cannot find {mov}"));
        return Err(1);
    }
    if o.grey_part.is_some() && o.grey_mm.is_some() {
        sh.say("ERROR: cannot --gm-proj-abs and --gm-proj-frac");
        return Err(1);
    }
    let tmpdir = o
        .tmpdir
        .clone()
        .unwrap_or_else(|| of(&format!("surf/tmp.pctsurfcon.{}", std::process::id())));
    sh.mkdir_p(&tmpdir);
    let log = if o.log {
        let n = of("scripts/pctsurfcon.log");
        if sh.exists(&n) {
            sh.mv(&n, &format!("{n}.old"));
        }
        n
    } else {
        "/dev/null".into()
    };
    let lf = Log {
        name: log,
        fixed: None,
    };
    head(sh, &lf, &home, &subjects)?;
    for (h, on) in [("lh", o.lh), ("rh", o.rh)] {
        if on {
            hemisphere(sh, &o, h, &subject, &subjects, &mov, &tmpdir)?;
        }
    }
    if o.cleanup {
        sh.tee_say(&lf, "Cleaning up");
        sh.rm_r(&tmpdir);
    }
    Ok(())
}

fn head(sh: &mut Sh, lf: &Log, home: &str, subjects: &str) -> Flow {
    sh.say(&format!("Log file is {}", lf.name));
    sh.append_say(lf, "Logfile for pctsurfcon")?;
    let d = sh.date();
    sh.tee(lf, format!("{d}\n").as_bytes());
    sh.tee_say(lf, &format!("setenv SUBJECTS_DIR {subjects}"));
    let here = sh.pwd();
    sh.tee_say(lf, &format!("cd {here}"));
    let script = dollar0(sh, home, NAME);
    sh.tee_say(lf, &script);
    sh.tee_say(lf, VERSION);
    let u = sh.uname_a();
    sh.tee(lf, format!("{u}\n").as_bytes());
    sh.tee_say(lf, &format!("FREESURFER_HOME {home}"));
    Ok(())
}

/// `echo $cmd; $cmd; if($status) exit 1;`
fn step(sh: &mut Sh, cmd: &[&str]) -> Flow {
    let cmd: Vec<String> = cmd.iter().map(|s| (*s).to_owned()).collect();
    sh.echo(&cmd);
    match program(sh, &cmd[0], &cmd[1..]) {
        0 => Ok(()),
        _ => Err(1),
    }
}

fn hemisphere(
    sh: &mut Sh,
    o: &Opts,
    h: &str,
    subject: &str,
    subjects: &str,
    mov: &str,
    tmpdir: &str,
) -> Flow {
    let ext = o.ext;
    let wm = format!("{tmpdir}/{h}.wm.{ext}");
    let gm = format!("{tmpdir}/{h}.gm.{ext}");
    let head = [
        "mri_vol2surf",
        "--mov",
        mov,
        "--hemi",
        h,
        "--noreshape",
        "--interp",
        o.interp,
    ];
    let mut tail = match &o.reg {
        None => vec!["--regheader", subject],
        Some(r) => vec!["--reg", r.as_str()],
    };
    if o.mask {
        tail.push("--cortex");
    }
    if o.pial {
        tail.extend(["--surf", "pial"]);
    }
    let inside = format!("-{}", o.white_mm);
    let mut cmd = head.to_vec();
    cmd.extend(["--projdist", &inside, "--o", &wm]);
    cmd.extend(&tail);
    step(sh, &cmd)?;
    let mut cmd = head.to_vec();
    cmd.extend(["--o", &gm]);
    match (&o.grey_part, &o.grey_mm) {
        (_, Some(d)) => cmd.extend(["--projdist", d]),
        (Some(f), None) => cmd.extend(["--projfrac", f]),
        (None, None) => cmd.extend(["--projfrac", "0.3"]),
    }
    cmd.extend(&tail);
    step(sh, &cmd)?;
    let out = format!("{subjects}/{subject}/surf/{h}.{}.{ext}", o.base);
    step(
        sh,
        &[
            "mri_concat",
            &wm,
            &gm,
            "--paired-diff-norm",
            "--mul",
            o.sign,
            "--o",
            &out,
        ],
    )?;
    let sum = format!("{subjects}/{subject}/stats/{h}.{}.stats", o.base);
    step(
        sh,
        &[
            "mri_segstats",
            "--in",
            &out,
            "--annot",
            subject,
            h,
            "aparc",
            "--sum",
            &sum,
            "--snr",
        ],
    )
}
