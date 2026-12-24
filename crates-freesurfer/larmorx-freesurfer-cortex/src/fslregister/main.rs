// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `fslregister` (`scripts/fslregister`, 832 lines of tcsh; the shell model is `larmorx-freesurfer-volumes`' `script.rs`):
//! `fslregister --s <subject> --mov <volume> --reg <registration> [options]`: a volume registered to the subject's anatomy with
//! FSL's FLIRT, the result in FreeSurfer's coordinates.
//!
//! The reference (`mri/brainmask`) and one frame of the volume are converted to NIfTI (`mri_convert`); a volume whose voxels run
//! the other way round (a positive determinant) is turned over first (`fslswapdim`, `fslorient`; the change kept as a
//! registration, `tkregister2_cmdl`). FLIRT runs twice, from the scanner's coordinates (`tkregister2_cmdl`): translations alone,
//! then its whole search; `--niters` repeats the second from its own result. `tkregister2_cmdl` turns FLIRT's matrix into a
//! registration, `mri_matrix_multiply` undoes the turning over. `--bbr` refines it (`mri_segreg`), `--lta`, `--out` and
//! `--template-out` convert. Everything said goes to `<registration>.fslregister.log` too.
//!
//! The ported programs run in this process; FSL's are programs of their own ([`super::fsl`]).
//!
//! Defects (`larmorx_core::defects`; `docs/findings/freesurfer-bbregister.md` §4): FS-2234 (the warning of a left-right reversal
//! looks at the subject's name), FS-2235 (`--bbr-no-mask` has no effect and a failure of `--bbr` goes unnoticed), FS-2236 (BET
//! needs the user's own FSL: without it `--betmov` goes on with the whole head and `--betref` fails); FS-1274, FS-1277, FS-1278
//! as in the other scripts.

use std::io::Write;

use larmorx_core::defects::{FS_1274, FS_2234, FS_2235};
use larmorx_freesurfer_core::ctime;
use larmorx_freesurfer_core::run::Settings;
use larmorx_freesurfer_volumes::csh;
use larmorx_freesurfer_volumes::script::{Flow, Log, Sh};
use larmorx_freesurfer_volumes::seg2cc::main::debug_line;

use super::fsl;
use crate::bbregister::main::{Cmd, ended, piped, stem2fname, with, words};
use crate::scripts::{sources, value};

/// The script's name.
pub const NAME: &str = "fslregister";
const VERSION: &str = "fslregister 8.2.0";
const USAGE: &str = include_str!("usage.txt");
/// What follows `BEGINHELP` in the installed script.
const HELP: &str = include_str!("help.txt");
/// FreeSurfer's copies of FSL's schedules: translations alone, and FLIRT's search as FSL changed it in 2008.
const TRANSLATIONS: (&str, Option<&str>) = ("fsl.5.0.2.xyztrans.sch", Some("xyztrans.sch"));
const SEARCH: (&str, Option<&str>) = ("flirt.newdefault.20080811.sch", None);

/// `fslregister`'s entry point: its original arguments (without the script's name), the settings, the two streams; the exit
/// status.
pub fn run(args: &[String], settings: &Settings, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    let mut sh = Sh::new(NAME, settings, out, err);
    let status = match main(&mut sh, args) {
        Ok(()) => 0,
        Err(s) => s,
    };
    sh.finish(status)
}

/// `` `echo $argv | egrep -e <option> | wc -l` ``: FreeSurfer asks whether the arguments' echo holds the option; by default
/// (FS-1274) whether one of them is it.
fn asks_for(sh: &mut Sh, args: &[String], option: &str) -> bool {
    let within = args.join(" ").contains(option);
    let plain = args.iter().any(|a| a == option);
    if within == plain {
        return plain;
    }
    let name = sh.name;
    let taken = if sh.reproduce() {
        "taken as it, as in FreeSurfer"
    } else {
        "not taken as it (FreeSurfer takes it)"
    };
    sh.notice(
        &FS_1274,
        format!("{name}: an argument that holds '{option}': {taken}"),
    );
    within && sh.reproduce()
}

/// The installation the script starts with (`source $FREESURFER_HOME/sources.csh`): FreeSurfer stops without one; by default
/// (FS-2023) it is only where FSL's schedules are looked for first.
pub(crate) fn installation(sh: &mut Sh) -> Flow<Option<String>> {
    if sh.reproduce() {
        return sources(sh).map(Some);
    }
    Ok(sh.var("FREESURFER_HOME").filter(|h| !h.is_empty()))
}

#[derive(Clone, Debug)]
struct Opts {
    subject: Option<String>,
    fsvol: String,
    mov: Option<String>,
    out: Option<String>,
    dof: String,
    bins: String,
    iterations: String,
    cost: String,
    maxangle: String,
    betfunc: bool,
    betmov: bool,
    betfvalue: String,
    betref: bool,
    initxfm: bool,
    initfslmat: Option<String>,
    trans: bool,
    swap: bool,
    fslmat: Option<String>,
    template: Option<String>,
    frame: String,
    midframe: bool,
    reg: Option<String>,
    lta: Option<String>,
    bbr: Option<String>,
    bbr_mask: bool,
    tmp: Option<String>,
    schedule: bool,
    verbose: String,
    cleanup: bool,
    nolog: bool,
}

impl Default for Opts {
    fn default() -> Opts {
        Opts {
            subject: None,
            fsvol: "brainmask".into(),
            mov: None,
            out: None,
            dof: "6".into(),
            bins: "256".into(),
            iterations: "1".into(),
            cost: "corratio".into(),
            maxangle: "90".into(),
            betfunc: false,
            betmov: false,
            betfvalue: "0.1".into(),
            betref: false,
            initxfm: true,
            initfslmat: None,
            trans: true,
            swap: true,
            fslmat: None,
            template: None,
            frame: "0".into(),
            midframe: false,
            reg: None,
            lta: None,
            bbr: None,
            bbr_mask: true,
            tmp: None,
            schedule: true,
            verbose: "0".into(),
            cleanup: true,
            nolog: false,
        }
    }
}

/// `` `fname2stem <name>` ``: the name without the first of these extensions it ends with; `None` for another.
fn fname2stem(name: &str) -> Option<String> {
    let (dir, base) = (csh::dirname(name), csh::basename(name));
    let of = [
        "mgh", "mgz", "nii", "nii.gz", "img", "bhdr", "annot", "m3z", "gii",
    ];
    let stem = of.iter().find_map(|e| {
        base.strip_suffix(&format!(".{e}"))
            .filter(|s| !s.is_empty())
    })?;
    Some(if dir == "." {
        stem.to_owned()
    } else {
        format!("{dir}/{stem}")
    })
}

fn parse(sh: &mut Sh, args: &[String]) -> Flow<Opts> {
    let mut o = Opts::default();
    let mut i = 0;
    while i < args.len() {
        let flag = args[i].clone();
        i += 1;
        let mut take = |sh: &mut Sh| value(sh, args, &mut i, &flag);
        match flag.as_str() {
            "--s" => o.subject = Some(take(sh)?),
            "--fsvol" => {
                let given = take(sh)?;
                o.fsvol = fname2stem(&given).unwrap_or(given);
            }
            "--mov" => o.mov = Some(take(sh)?),
            "--out" => o.out = Some(take(sh)?),
            "--dof" => o.dof = take(sh)?,
            "--bins" => o.bins = take(sh)?,
            "--niters" => o.iterations = take(sh)?,
            "--cost" => o.cost = take(sh)?,
            "--maxangle" => o.maxangle = take(sh)?,
            "--betfunc" => (o.betfunc, o.betmov) = (true, true),
            "--betmov" => o.betmov = true,
            "--nobetmov" => o.betmov = false,
            "--betfvalue" => o.betfvalue = take(sh)?,
            "--betref" => o.betref = true,
            "--noinitxfm" => o.initxfm = false,
            "--initxfm" => o.initxfm = true,
            "--initfslmat" => {
                let m = take(sh)?;
                if !sh.exists(&m) {
                    sh.say(&format!("ERROR: cannot find {m}"));
                    return Err(1);
                }
                o.initfslmat = Some(m);
                o.initxfm = false;
            }
            "--trans" => o.trans = true,
            "--notrans" | "--no-trans" => o.trans = false,
            "--allow-swap" => o.swap = true,
            "--noallow-swap" | "--no-allow-swap" => o.swap = false,
            "--fslmat" => o.fslmat = Some(take(sh)?),
            "--template-out" => o.template = Some(take(sh)?),
            "--frame" => o.frame = take(sh)?,
            "--mid-frame" => o.midframe = true,
            "--reg" => o.reg = Some(take(sh)?),
            "--lta" => o.lta = Some(take(sh)?),
            "--bbr" | "--segreg" => o.bbr = Some(take(sh)?),
            "--bbr-mask" => o.bbr_mask = true,
            "--bbr-no-mask" => o.bbr_mask = false,
            "--tmp" => {
                o.tmp = Some(take(sh)?);
                o.cleanup = false;
            }
            "--no-new-schedule" => o.schedule = false,
            "--verbose" => o.verbose = take(sh)?,
            "--nocleanup" => o.cleanup = false,
            "--cleanup" => o.cleanup = true,
            "--no-log" | "--nolog" => o.nolog = true,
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

/// What `check_params` leaves: the names that must be there, and the schedules.
struct Run {
    o: Opts,
    subject: String,
    /// `$SUBJECTS_DIR/$subjid`.
    folder: String,
    mov: String,
    reg: String,
    translations: Option<String>,
    search: Option<String>,
    tmp: String,
    lf: Log,
}

fn check(sh: &mut Sh, mut o: Opts, home: Option<&str>) -> Flow<Run> {
    let fail = |sh: &mut Sh, text: String| {
        sh.say(&format!("ERROR: {text}"));
        Err(1)
    };
    let Some(subject) = o.subject.clone() else {
        return fail(sh, "must spec a subject id".into());
    };
    let folder = format!("{}/{subject}", sh.var_or_stop("SUBJECTS_DIR")?);
    if !sh.exists(&folder) {
        return fail(sh, format!("cannot find {folder}"));
    }
    let Some(mov) = o.mov.clone() else {
        return fail(sh, "must spec an movput vol".into());
    };
    if !sh.exists(&mov) {
        return fail(sh, format!("cannot find {mov}"));
    }
    let Some(reg) = o.reg.clone() else {
        return fail(sh, "must spec an output reg file".into());
    };
    if o.initxfm && o.initfslmat.is_some() {
        return fail(sh, "cannot specify both --initxfm and --initfslmat".into());
    }
    let mut found = [None, None];
    for (k, (copy, own), wanted) in [(0, TRANSLATIONS, o.trans), (1, SEARCH, o.schedule)] {
        if !wanted {
            continue;
        }
        found[k] = fsl::schedule(sh, home, copy, own);
        if found[k].is_some() {
            continue;
        }
        if sh.reproduce() {
            let name = home.map_or_else(|| copy.to_owned(), |h| format!("{h}/bin/{copy}"));
            return fail(sh, format!("cannot find {name}"));
        }
        // by default: the search without its file is FLIRT's own, which FSL has changed alike since; without the other the
        // run over translations alone is left out
        if k == 0 {
            o.trans = false;
            let _ = writeln!(
                sh.err,
                "larmorx: {NAME}: no first run over translations alone, so the registration may be worse: its schedule, FSL's \
                 xyztrans.sch, is neither in $FREESURFER_HOME/bin nor in $FSLDIR/etc/flirtsch"
            );
        }
    }
    let tmp = o
        .tmp
        .clone()
        .unwrap_or_else(|| format!("{}/tmp.{NAME}.{}", csh::dirname(&mov), std::process::id()));
    let [translations, search] = found;
    let log = if o.nolog {
        "/dev/null".to_owned()
    } else {
        format!("{reg}.{NAME}.log")
    };
    Ok(Run {
        subject,
        folder,
        mov,
        reg,
        translations,
        search,
        tmp,
        lf: Log {
            name: log,
            fixed: None,
        },
        o,
    })
}

impl Run {
    fn say(&self, sh: &mut Sh, line: &str) {
        sh.tee_say(&self.lf, line);
    }

    fn date(&self, sh: &mut Sh) {
        let d = sh.date();
        sh.tee(&self.lf, format!("{d}\n").as_bytes());
    }

    fn pwd(&self, sh: &mut Sh) {
        let d = sh.pwd();
        sh.tee(&self.lf, format!("{d}\n").as_bytes());
    }

    /// `$cmd |& tee -a $LF`: whether it went well.
    fn went(&self, sh: &mut Sh, cmd: &Cmd) -> bool {
        let (status, tee) = piped(sh, &self.lf, cmd, true);
        ended(sh, status, tee).is_ok()
    }

    /// `echo $cmd | tee -a $LF`, then the command; `what`: `ERROR: <what>` in the log when it fails (then status 1).
    fn step(&self, sh: &mut Sh, cmd: &Cmd, what: Option<&str>) -> Flow {
        sh.tee_echo(&self.lf, &cmd.0);
        if self.went(sh, cmd) {
            return Ok(());
        }
        if let Some(w) = what {
            self.say(sh, &format!("ERROR: {w}"));
        }
        Err(1)
    }

    /// The same after the day and the folder.
    fn dated(&self, sh: &mut Sh, cmd: &Cmd, what: &str) -> Flow {
        self.date(sh);
        self.pwd(sh);
        self.step(sh, cmd, Some(what))
    }

    fn tmp(&self, name: &str) -> String {
        format!("{}/{name}", self.tmp)
    }
}

fn main(sh: &mut Sh, args: &[String]) -> Flow {
    for a in args {
        sh.check_name("the argument", a);
    }
    if args.is_empty() {
        let _ = sh.out.write_all(USAGE.as_bytes());
        return Err(1);
    }
    if asks_for(sh, args, "--version") {
        sh.say(VERSION);
        return Ok(());
    }
    if asks_for(sh, args, "--help") {
        let _ = sh.out.write_all(USAGE.as_bytes());
        let _ = sh.out.write_all(HELP.as_bytes());
        return Err(1);
    }
    let home = installation(sh)?;
    let o = parse(sh, args)?;
    let r = check(sh, o, home.as_deref())?;
    sh.env.set("FSLOUTPUTTYPE", "NIFTI");
    sh.mkdir_p(&r.tmp);
    if !r.o.nolog {
        let name = r.lf.name.clone();
        if sh.exists(&name) {
            sh.mv(&name, &format!("{name}.old"));
        }
        sh.say("");
        sh.say(&format!("Log file is {name}"));
        sh.say("");
    }
    sh.append_say(&r.lf, "Logfile for fslregister")?;
    r.date(sh);
    sh.tee_echo(&r.lf, args);
    r.say(sh, VERSION);
    let system = sh.uname_a();
    let host = system.split(' ').nth(1).unwrap_or("").to_owned();
    sh.tee(&r.lf, format!("{host}\n").as_bytes());
    sh.tee(&r.lf, format!("{system}\n").as_bytes());
    r.say(sh, &format!("nIters {}", r.o.iterations));
    let started = words(&sh.date()).join(" ");
    let day = day_stamp(sh);

    let (refvol, refimg, movimg) = volumes(sh, &r)?;
    let (swapped, positive) = turned_over(sh, &r, &movimg)?;
    brains(sh, &r, &refimg, &movimg)?;
    if sh.exists(&r.reg) {
        sh.mv(&r.reg, &format!("{}.{day}", r.reg));
    }
    let fslmat = r.o.fslmat.clone().unwrap_or(format!("{}.fsl.mat", r.reg));
    flirt(sh, &r, &refimg, &movimg, &fslmat)?;
    registration(sh, &r, &movimg, &fslmat, swapped.as_deref(), positive)?;
    last(sh, &r, &refvol, &movimg, &started)
}

/// `date '+%y%m%d%H%M'`.
fn day_stamp(sh: &Sh) -> String {
    let t = ctime::localtime(&sh.env, ctime::now());
    format!(
        "{:02}{:02}{:02}{:02}{:02}",
        t.year % 100,
        t.mon + 1,
        t.mday,
        t.hour,
        t.min
    )
}

/// The reference and the volume's frame as NIfTI: the reference's own name, the two copies'.
fn volumes(sh: &mut Sh, r: &Run) -> Flow<(String, String, String)> {
    let mri = format!("{}/mri", r.folder);
    if r.o.fsvol == "rawavg.cor" {
        // the scan itself on the conformed grid, made and masked once
        let to = format!("{mri}/rawavg.cor.mgz");
        if !sh.exists(&to) {
            let mut c = Cmd::new("mri_vol2vol");
            c.add("--mov", &format!("{mri}/rawavg.mgz"));
            c.add("--targ", &format!("{mri}/orig.mgz"));
            c.add("--o", &to);
            c.word(true, "--no-save-reg --regheader");
            r.step(sh, &c, None)?;
            let c = Cmd(vec![
                "mri_mask".into(),
                to.clone(),
                format!("{mri}/brainmask.mgz"),
                to,
            ]);
            r.step(sh, &c, None)?;
        }
    }
    let (found, refvol) = stem2fname(sh, &format!("{mri}/{}", r.o.fsvol));
    if found != 0 || !sh.exists(&refvol) {
        sh.say(&format!("ERROR: cannot find {mri}/{}", r.o.fsvol));
        return Err(1);
    }
    let refimg = r.tmp("refvol.fslregister.nii");
    let movimg = r.tmp("movvol.fslregister.nii");
    let line = "--------------------------------------";
    r.say(sh, line);
    r.pwd(sh);
    let c = Cmd(vec!["mri_convert".into(), refvol.clone(), refimg.clone()]);
    r.step(sh, &c, None)?;
    let mut c = Cmd(vec!["mri_convert".into(), r.mov.clone(), movimg.clone()]);
    if r.o.midframe {
        c.word(true, "--mid-frame");
    } else {
        c.add("--frame", &r.o.frame);
    }
    r.say(sh, line);
    r.pwd(sh);
    r.step(sh, &c, None).map_err(|_| 2)?;
    Ok((refvol, refimg, movimg))
}

/// A volume of a positive determinant turned over from left to right for FLIRT: the registration between the two, or `None`;
/// and whether the determinant is positive.
fn turned_over(sh: &mut Sh, r: &Run, movimg: &str) -> Flow<(Option<String>, bool)> {
    let to = r.tmp("det.dat");
    let args = ["--det", "--o", &to, &r.mov].map(str::to_owned);
    let (mut out, mut err) = (Vec::new(), Vec::new());
    with(sh, "mri_info", &args, &mut out, &mut err);
    let _ = sh.out.write_all(&out);
    let _ = sh.err.write_all(&err);
    let (_, text) = sh.cat(&to);
    let det = words(&String::from_utf8_lossy(&text)).join(" ");
    r.say(sh, &format!("Mov determinant is {det}"));
    let positive = det.parse::<f64>().is_ok_and(|d| d > 0.0);
    if !r.o.swap || !positive {
        return Ok((None, positive));
    }
    r.say(sh, "Swapping dims for pos det");
    let mut c = Cmd(vec!["fslswapdim.fsl".into(), movimg.to_owned()]);
    c.add("-x y z", movimg);
    if !r.went(sh, &c) {
        return Err(1);
    }
    let mut c = Cmd::new("fslorient.fsl");
    c.add("-swaporient", movimg);
    if !r.went(sh, &c) {
        return Err(1);
    }
    let reg = r.tmp("swapreg.dat");
    let mut c = Cmd::new("tkregister2_cmdl");
    c.add("--mov", &r.mov);
    c.add("--targ", movimg);
    c.add("--regheader --reg", &reg);
    if !r.went(sh, &c) {
        return Err(1);
    }
    Ok((Some(reg), positive))
}

/// `--betmov`, `--betfunc`, `--betref`: the brains alone.
fn brains(sh: &mut Sh, r: &Run, refimg: &str, movimg: &str) -> Flow {
    if r.o.betmov {
        let mut c = if r.o.betfunc {
            Cmd::new("betfunc")
        } else {
            Cmd::new("bet.fsl")
        };
        c.add("", movimg);
        c.add("", movimg);
        if !r.o.betfunc {
            c.add("-f", &r.o.betfvalue);
        }
        r.dated(sh, &c, "bet mov")?;
    }
    if r.o.betref {
        let mut c = Cmd::new("bet");
        c.add("", refimg);
        c.add("", refimg);
        c.word(true, "-f .1");
        r.dated(sh, &c, "bet ref")?;
    }
    Ok(())
}

/// FLIRT from the scanner's coordinates (or the matrix given): translations alone, the whole search, `--niters`.
fn flirt(sh: &mut Sh, r: &Run, refimg: &str, movimg: &str, fslmat: &str) -> Flow {
    let o = &r.o;
    let mut first: Option<String> = None;
    if o.initxfm {
        let to = format!("{fslmat}0");
        let reg0 = r.tmp(&format!("reg0.{}.dat", std::process::id()));
        let mut c = Cmd::new("tkregister2_cmdl");
        c.add("--mov", movimg);
        c.add("--reg", &reg0);
        c.add("--targ", &o.fsvol);
        c.add("--fstarg --regheader --fslregout", &to);
        c.add("--s", &r.subject);
        c.word(true, "--noedit");
        r.pwd(sh);
        sh.tee_echo(&r.lf, &c.0);
        if !r.went(sh, &c) {
            sh.say("ERROR: tkregister2_cmdl");
            return Err(1);
        }
        first = Some(to);
    }
    if let Some(m) = &o.initfslmat {
        first = Some(m.clone());
    }
    let mut base = Cmd::new("flirt.fsl");
    base.add("-ref", refimg);
    base.add("-in", movimg);
    base.add("-bins", &o.bins);
    base.add("-cost", &o.cost);
    base.add("-dof", &o.dof);
    for axis in ["-searchrx", "-searchry", "-searchrz"] {
        base.add(axis, &format!("-{}", o.maxangle));
        base.add("", &o.maxangle);
    }
    base.add("-verbose", &o.verbose);
    if o.trans {
        let to = r.tmp("fslmat0.trans.mat");
        let mut c = Cmd(base.0.clone());
        c.add("-omat", &to);
        c.add_if("-schedule", r.translations.as_ref());
        c.add_if("-init", first.as_ref());
        r.dated(sh, &c, "flirt")?;
        first = Some(to);
    }
    let mut c = base;
    c.add("-omat", fslmat);
    c.add_if("-init", first.as_ref());
    c.add_if("-schedule", r.search.as_ref());
    if o.out.is_some() {
        c.add("-o", &r.tmp("outvol.fslregister.nii"));
    }
    r.dated(sh, &c, "flirt")?;
    let turns = o.iterations.parse::<i64>().unwrap_or(1);
    for k in 2..=turns {
        r.say(sh, &format!("Iteration {k}"));
        let mut c = Cmd(c.0.clone());
        c.add("-init", fslmat);
        r.dated(sh, &c, "flirt")?;
    }
    Ok(())
}

/// The resliced volume, FLIRT's matrix as a registration, the turning over undone, the warning, `--bbr`.
fn registration(
    sh: &mut Sh,
    r: &Run,
    movimg: &str,
    fslmat: &str,
    swapped: Option<&str>,
    positive: bool,
) -> Flow {
    if let Some(to) = &r.o.out {
        let c = Cmd(vec![
            "mri_convert".into(),
            r.tmp("outvol.fslregister.nii"),
            to.clone(),
        ]);
        r.dated(sh, &c, "mri_convert of output volume")?;
    }
    let mut c = Cmd::new("tkregister2_cmdl");
    c.add("--s", &r.subject);
    c.add("--mov", if swapped.is_some() { movimg } else { &r.mov });
    c.add("--targ", &r.o.fsvol);
    c.add("--fstarg --reg", &r.reg);
    c.add("--fslreg", fslmat);
    c.word(true, "--noedit");
    r.step(sh, &c, Some("tkregister2_cmdl"))?;
    if let Some(s) = swapped {
        let mut c = Cmd::new("mri_matrix_multiply");
        c.add("-im", s);
        c.add("-im", &r.reg);
        c.add("-om", &r.reg);
        r.step(sh, &c, None)?;
    }
    let (_, text) = sh.cat(&r.reg);
    if reversed(sh, &words(&String::from_utf8_lossy(&text)), positive) {
        sh.say("");
        r.say(sh, "WARNING: possible left-right reversal");
        sh.say("");
    }
    let Some(to) = &r.o.bbr else {
        return Ok(());
    };
    let mut c = Cmd::new("mri_segreg");
    c.add("--reg", &r.reg);
    c.add("--mov", &r.mov);
    c.add("--out-reg", to);
    c.add("--cost", &format!("{to}.segreg.cost"));
    if !r.o.bbr_mask {
        let what = if sh.reproduce() {
            "has no effect, as in FreeSurfer"
        } else {
            "given to mri_segreg as --no-mask (FreeSurfer's script adds it after the program has run)"
        };
        sh.notice(&FS_2235, format!("{NAME}: --bbr-no-mask {what}"));
        c.word(!sh.reproduce(), "--no-mask");
    }
    sh.tee_echo(&r.lf, &c.0);
    if r.went(sh, &c) {
        return Ok(());
    }
    if sh.reproduce() {
        // (the `if` that follows sets the status to 0 again)
        sh.notice(
            &FS_2235,
            format!("{NAME}: mri_segreg failed and the script goes on, as in FreeSurfer"),
        );
        return Ok(());
    }
    sh.notice(
        &FS_2235,
        format!("{NAME}: mri_segreg failed: the script ends (FreeSurfer's goes on)"),
    );
    r.say(sh, "ERROR: mri_segreg failed");
    Err(1)
}

/// FreeSurfer's test for a left-right reversal: `bc` asked whether the registration's first word is below 0; but that word is
/// the subject's name, an expression to `bc` (FS-2234: `sub-01` is `sub` less 1, below 0). By default the matrix's first number:
/// above 0 for a volume of a negative determinant, below 0 for one of a positive determinant (`positive`), whose columns
/// FreeSurfer's coordinates count from the other side.
fn reversed(sh: &mut Sh, reg: &[String], positive: bool) -> bool {
    let name = reg.first().map_or("", String::as_str);
    let asked = below_zero(name);
    // (the subject, two voxel sizes and the intensity come before the matrix)
    let meant = reg
        .get(4)
        .and_then(|x| x.parse::<f64>().ok())
        .is_some_and(|x| (x < 0.0) != positive);
    if asked != Some(meant) {
        let what = if sh.reproduce() {
            "as in FreeSurfer"
        } else {
            "larmorx looks at the matrix"
        };
        sh.notice(
            &FS_2234,
            format!("{NAME}: a left-right reversal is looked for in the subject's name ('{name}'): {what}"),
        );
    }
    if !sh.reproduce() {
        return meant;
    }
    if asked.is_none() {
        let _ = writeln!(sh.err, "(standard_in) 1: syntax error");
    }
    asked.unwrap_or(false)
}

/// `echo <name> < 0 | bc -l` for a subject's name: names are variables (0), digits and capital letters up to F numbers, `-`,
/// `+` and `*` their signs; `None` for what `bc` does not read.
fn below_zero(name: &str) -> Option<bool> {
    if name.contains("--") {
        return None; // (bc's decrement, of nothing it can decrement)
    }
    let mut sum = 0.0_f64;
    let mut product: Option<f64> = None;
    let mut sign = 1.0;
    let c: Vec<char> = name.chars().collect();
    let mut i = 0;
    while i < c.len() {
        // one operand, with the minus sign before it
        if c[i] == '-' {
            sign = -sign;
            i += 1;
        }
        let from = i;
        let number = |x: char| x.is_ascii_digit() || x == '.' || ('A'..='F').contains(&x);
        let value = if i < c.len() && number(c[i]) {
            while i < c.len() && number(c[i]) {
                i += 1;
            }
            if c[from..i].iter().filter(|&&x| x == '.').count() > 1 {
                return None;
            }
            // (a capital letter alone is its value, among others a 9)
            let alone = i - from == 1;
            let text: String = c[from..i]
                .iter()
                .map(|&x| match x {
                    'A'..='F' if alone => (x as u32 - 'A' as u32 + 10).to_string(),
                    'A'..='F' => "9".into(),
                    x => x.to_string(),
                })
                .collect();
            if text == "." { 0.0 } else { text.parse().ok()? }
        } else if i < c.len() && c[i].is_ascii_lowercase() {
            while i < c.len() && (c[i].is_ascii_lowercase() || c[i].is_ascii_digit() || c[i] == '_')
            {
                i += 1;
            }
            0.0
        } else {
            return None;
        };
        let value = product.take().map_or(value, |p| p * value);
        match c.get(i) {
            Some('*') => product = Some(value),
            Some('+' | '-') | None => {
                sum += sign * value;
                sign = if c.get(i) == Some(&'-') { -1.0 } else { 1.0 };
            }
            _ => return None,
        }
        if i < c.len() {
            i += 1;
            if i == c.len() {
                return None;
            }
        }
    }
    (!name.is_empty()).then_some(sum < 0.0)
}

/// `--template-out`, `--lta`, the clean-up, the last lines.
fn last(sh: &mut Sh, r: &Run, refvol: &str, movimg: &str, started: &str) -> Flow {
    if let Some(to) = &r.o.template {
        let args = [movimg.to_owned(), to.clone()];
        let status = crate::scripts::run(sh, "mri_convert", &args);
        ended(sh, status, 0)?;
    }
    if let Some(to) = &r.o.lta {
        let mut c = Cmd::new("lta_convert");
        c.add("--inreg", &r.reg);
        c.add("--outlta", to);
        c.add("--src", &r.mov);
        c.add("--trg", refvol);
        r.step(sh, &c, None)?;
    }
    if r.o.cleanup {
        r.say(sh, "Cleaning up");
        sh.rm_r(&r.tmp);
    }
    r.say(sh, " ");
    r.say(sh, &format!("Started at {started} "));
    let d = sh.date();
    r.say(sh, &format!("Ended   at {d}"));
    r.say(sh, " ");
    r.say(sh, "fslregister Done");
    sh.say(" ");
    let surf = if sh.exists(&format!("{}/surf/lh.orig", r.folder)) {
        "--surf orig"
    } else {
        ""
    };
    sh.say("To check results, run:");
    sh.say(&format!(
        "tkregisterfv --mov {} --reg {} {surf}",
        r.mov, r.reg
    ));
    sh.say(" ");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `echo "<name> < 0" | bc -l` (GNU bc 1.07.1).
    #[test]
    fn a_subjects_name_is_an_expression_to_bc() {
        for (name, answer) in [
            ("sub-01", Some(true)),
            ("sub-A", Some(true)),
            ("bert", Some(false)),
            ("sub01", Some(false)),
            ("s_1", Some(false)),
            ("fsaverage", Some(false)),
            ("A", Some(false)),
            ("01", Some(false)),
            ("1-2", Some(true)),
            ("12-3", Some(false)),
            ("AB-100", Some(true)),
            ("a-b-c", Some(false)),
            ("s-1+2", Some(false)),
            ("Bert", None),
            ("x.y", None),
            ("sub-", None),
            ("s--1", None),
            ("-1", Some(true)),
            ("1.2.3", None),
        ] {
            assert_eq!(below_zero(name), answer, "{name}");
        }
    }

    #[test]
    fn a_volumes_stem() {
        for (name, stem) in [
            ("brain.mgz", Some("brain")),
            ("a/b.nii.gz", Some("a/b")),
            ("T1", None),
            (".mgz", None),
        ] {
            assert_eq!(fname2stem(name).as_deref(), stem, "{name}");
        }
    }
}
