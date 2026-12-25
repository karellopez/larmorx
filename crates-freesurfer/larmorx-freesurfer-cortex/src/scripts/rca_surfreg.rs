// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `rca-surfreg` (`scripts/rca-surfreg`, 385 lines of tcsh, queue item 3.5-31): each hemisphere's
//! sphere registered to fsaverage's folding pattern. `rca-surfreg --s <subject> [--lh|--rh] [--threads
//! <n>] [--long <base>] [options]`: `mris_register -curv -threads <n> <h>.sphere <atlas>
//! <h>.sphere.reg` (with `--long`: `-nosulc -norot` from the base's `<h>.sphere.reg`), then the link
//! `<h>.fsaverage.sphere.reg`, when the registration is missing or older than the hemisphere's
//! curvature, sulcal depth, smoothed white surface and sphere, or with `--force`. The log is
//! `scripts/rca-surfreg.Y<...>.log`.
//!
//! Kept: the message of a missing longitudinal base names the subject; `--o`, `--i`, `--tmp`,
//! `--cleanup` do nothing; after an error `ERROR:` alone.
//!
//! `--josa` runs `josareg`, a neural network that is not ported: the run ends there.
//!
//! FreeSurfer's defects, corrected by default: FS-2136 (`FREESURFER` and `FS_V8_XOPTS` not set, as
//! outside recon-all), FS-2137 (the v8 options' file missing: its message is taken for options);
//! FS-2138 (expert options for `mris_register` after the sphere's name, where it does not read them);
//! FS-1274, FS-1277, FS-1278 as in the other scripts.

use std::io::Write;

use larmorx_core::defects::{FS_2136, FS_2137, FS_2138};
use larmorx_freesurfer_core::run::Settings;
use larmorx_freesurfer_volumes::script::{Flow, Log, Sh, run_time_in};
use larmorx_freesurfer_volumes::seg2cc::main::{asks, debug_line, dollar0};

use super::{fsr_getxopts, link, listing, now_seconds, run_timed, stamp, value, words};

/// The script's name.
pub const NAME: &str = "rca-surfreg";
/// (the script's own: the word its version control never replaced)
const VERSION: &str = "$Id$";
const TIF: &str = "folding.atlas.acfb40.noaparc.i12.2016-08-02.tif";

/// `rca-surfreg`'s entry point.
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
    threads: String,
    tif_path: String,
    tif: String,
    josa: bool,
    hemis: Vec<&'static str>,
    base: Option<String>,
    no_neg: bool,
    run: bool,
    options: Vec<String>,
    force: bool,
    log: Option<String>,
}

/// `usage_exit`'s first part.
fn usage(sh: &mut Sh, o: &Opts) {
    for line in [
        "",
        "rca-surfreg - register surface to fsaverage (creates ?h.sphere.reg)",
        " --s subject",
        " --long longbaseid : use longitudinal options to mris_register",
        " --usenoneg : add  -remove_negative 1 to mris_register command",
        " --lh, --rh : only do one hemi (default is both)",
    ] {
        sh.say(line);
    }
    sh.say(&format!(
        " --tif-path path : path to find the tif reg target ({})",
        o.tif_path
    ));
    sh.say(&format!(
        " --tif-name name : name of reg target without hemi ({})",
        o.tif
    ));
    for line in [
        " --josa : use josareg instead of mris_register",
        " --threads threads",
        " --sdir SUBJECTS_DIR ",
        " --force : force update",
        " --dontrun",
        "",
    ] {
        sh.say(line);
    }
}

fn parse_args(sh: &mut Sh, args: &[String], o: &mut Opts) -> Flow {
    let mut i = 0;
    while i < args.len() {
        let flag = args[i].clone();
        i += 1;
        match flag.as_str() {
            "--s" | "-s" => o.subject = Some(value(sh, args, &mut i, &flag)?),
            "-sd" | "--sd" | "--sdir" => {
                let d = value(sh, args, &mut i, &flag)?;
                sh.env.set("SUBJECTS_DIR", d);
            }
            "--threads" | "-threads" => {
                o.threads = value(sh, args, &mut i, &flag)?;
                threads(sh, &o.threads);
            }
            "--tif-path" | "-tif-path" => o.tif_path = value(sh, args, &mut i, &flag)?,
            "--tif-name" | "-tif-name" => o.tif = value(sh, args, &mut i, &flag)?,
            "--josa" | "-josa" => o.josa = true,
            "--lh" | "-lh" => o.hemis = vec!["lh"],
            "--rh" | "-rh" => o.hemis = vec!["rh"],
            "-long" | "--long" => o.base = Some(value(sh, args, &mut i, &flag)?),
            "--usenoneg" | "-usenoneg" => o.no_neg = true,
            "-dontrun" | "--dontrun" => o.run = false,
            "-expert" => {
                let f = value(sh, args, &mut i, &flag)?;
                if sh.checkxopts(&f) != 0 {
                    return error_exit(sh);
                }
                // `getfullpath`
                let (_, t) = sh.run("getfullpath", &[f]);
                o.options = words(&String::from_utf8_lossy(&t));
            }
            "--force" => o.force = true,
            "--no-force" => o.force = false,
            "--log" => o.log = Some(value(sh, args, &mut i, &flag)?),
            "--nolog" | "--no-log" => o.log = Some("/dev/null".into()),
            // (used by nothing)
            "--o" | "--i" | "--tmp" | "--tmpdir" => {
                value(sh, args, &mut i, &flag)?;
            }
            "--nocleanup" | "--cleanup" => {}
            "--debug" => debug_line(sh),
            _ => {
                sh.echo(&words(&format!("ERROR: Flag {flag} unrecognized.")));
                sh.echo(args);
                return Err(1);
            }
        }
    }
    Ok(())
}

/// `setenv OMP_NUM_THREADS $threads; setenv FS_OMP_NUM_THREADS $OMP_NUM_THREADS`.
fn threads(sh: &mut Sh, n: &str) {
    sh.env.set("OMP_NUM_THREADS", n);
    sh.env.set("FS_OMP_NUM_THREADS", n);
}

fn error_exit<T>(sh: &mut Sh) -> Flow<T> {
    sh.say("ERROR:");
    Err(1)
}

/// The run's names after `check_params`.
struct Run {
    o: Opts,
    surf: String,
    /// `longbasedir`.
    base: Option<String>,
    lf: Log,
    gii: String,
    /// The options' files, in the order `fsr-getxopts` reads them.
    options: Vec<String>,
}

fn main(sh: &mut Sh, args: &[String]) -> Flow {
    for a in args {
        sh.check_name("the argument", a);
    }
    let home = sh.home(false)?;
    let v8 = sh.var("FS_V8_XOPTS").unwrap_or_else(|| "1".into());
    sh.env.set("FS_V8_XOPTS", &v8);
    let gii = sh.var("FS_GII").unwrap_or_default();
    sh.env.set("FS_GII", &gii);
    threads(sh, "1");
    let mut o = Opts {
        subject: None,
        threads: "1".into(),
        tif_path: format!("{home}/average"),
        tif: TIF.into(),
        josa: false,
        hemis: vec!["lh", "rh"],
        base: None,
        no_neg: false,
        run: true,
        options: Vec::new(),
        force: false,
        log: None,
    };
    if args.is_empty() {
        usage(sh, &o);
        return Err(1);
    }
    if asks(sh, args, "help") {
        // (nothing stands below the help's mark in the script)
        usage(sh, &o);
        sh.say(VERSION);
        return Err(1);
    }
    if asks(sh, args, "version") {
        sh.say(VERSION);
        return Ok(());
    }
    parse_args(sh, args, &mut o)?;
    let Some(subject) = o.subject.clone() else {
        sh.say("ERROR: must spec subject");
        return Err(1);
    };
    let subjects = sh.var_or_stop("SUBJECTS_DIR")?;
    sh.check_name("SUBJECTS_DIR", &subjects);
    if !sh.exists(&format!("{subjects}/{subject}")) {
        sh.say(&format!("ERROR: cannot find {subject}"));
        return Err(1);
    }
    let base = o.base.as_ref().map(|b| format!("{subjects}/{b}"));
    if let Some(b) = &base
        && !sh.exists(b)
    {
        sh.say(&format!("ERROR: cannot find {subject}"));
        return Err(1);
    }
    let mut options = v8_options(sh, &v8)?;
    let of_all = format!("{subjects}/global-expert-options.txt");
    if sh.exists(&of_all) {
        options.push(of_all);
    }
    options.extend(o.options.iter().cloned());

    let started = words(&sh.date()).join(" ");
    let t0 = now_seconds();
    let lf = Log {
        name: o.log.clone().unwrap_or_else(|| {
            format!("{subjects}/{subject}/scripts/rca-surfreg.{}.log", stamp(sh))
        }),
        fixed: None,
    };
    head(sh, &lf, &home, &subjects, args)?;
    let r = Run {
        surf: format!("{subjects}/{subject}/surf"),
        base,
        lf: lf.clone(),
        gii,
        options,
        o,
    };
    if r.o.josa {
        josa(sh, &r, &subject)?;
    } else {
        for h in r.o.hemis.clone() {
            hemisphere(sh, &r, h)?;
        }
    }
    sh.tee_say(&lf, " ");
    let ran = now_seconds() - t0;
    sh.tee_say(&lf, &format!("Started at {started} "));
    let end = sh.date();
    sh.tee_say(&lf, &format!("Ended   at {end}"));
    sh.tee_say(&lf, &format!("Rca-Surfreg-Run-Time-Sec {ran}"));
    for (unit, seconds) in [("Min", 60), ("Hours", 3600)] {
        let t = run_time_in(ran, seconds);
        sh.tee_say(&lf, &format!("Rca-Surfreg-Run-Time-{unit} {t}"));
    }
    sh.tee_say(&lf, " ");
    sh.tee_say(&lf, "rca-surfreg Done");
    Ok(())
}

/// `if($UseV8) set V8XoptsFile = $FREESURFER/etc/global-expert-options.v8.txt` (FS-2136).
fn v8_options(sh: &mut Sh, v8: &str) -> Flow<Vec<String>> {
    if v8.trim().parse::<i64>().unwrap_or(0) == 0 {
        return Ok(Vec::new());
    }
    let folder = match sh.var("FREESURFER") {
        Some(f) => f,
        None => {
            let how = if sh.reproduce() {
                "the script ends, as in FreeSurfer"
            } else {
                "FREESURFER_HOME taken for the v8 options' file (FreeSurfer ends: 'FREESURFER: Undefined variable.')"
            };
            sh.notice(&FS_2136, format!("{NAME}: FREESURFER is not set: {how}"));
            if sh.reproduce() {
                return sh.stop("FREESURFER: Undefined variable.");
            }
            sh.var("FREESURFER_HOME").unwrap_or_default()
        }
    };
    Ok(vec![format!("{folder}/etc/global-expert-options.v8.txt")])
}

/// The log's first lines.
fn head(sh: &mut Sh, lf: &Log, home: &str, subjects: &str, args: &[String]) -> Flow {
    if lf.name != "/dev/null" {
        sh.rm_f(&lf.name);
    }
    sh.append_say(lf, "Log file for rca-surfreg")?;
    let d = sh.date();
    sh.tee(lf, format!("{d}\n").as_bytes());
    sh.tee_say(lf, "");
    sh.tee_say(lf, &format!("setenv SUBJECTS_DIR {subjects}"));
    let here = sh.pwd();
    sh.tee_say(lf, &format!("cd {here}"));
    let script = dollar0(sh, home, NAME);
    let mut line = vec![script.clone()];
    line.extend(args.iter().cloned());
    sh.tee_echo(lf, &line);
    let own = listing(sh, &script);
    sh.tee(lf, own.as_bytes());
    sh.tee_say(lf, "");
    let stamp = sh.build_stamp(home);
    sh.tee(lf, &stamp);
    sh.tee_say(lf, VERSION);
    let u = sh.uname_a();
    sh.tee(lf, format!("{u}\n").as_bytes());
    sh.tee_say(lf, &format!("pid {}", std::process::id()));
    if let Some(id) = sh.var("PBS_JOBID") {
        sh.append_say(lf, &format!("pbsjob {id}"))?;
    }
    if let Some(id) = sh.var("SLURM_JOB_ID") {
        sh.append_say(lf, &format!("SLURM_JOB_ID {id}"))?;
    }
    Ok(())
}

/// `` set xopts = `fsr-getxopts <key> <files>` `` (FS-2137).
fn expert_options(sh: &mut Sh, r: &Run, key: &str) -> Flow<Vec<String>> {
    let Some(file) = r.options.iter().find(|f| !sh.exists(f)).cloned() else {
        return fsr_getxopts::options(sh, key, &r.options);
    };
    let message = format!("ERROR: cannot find {file}");
    let how = if sh.reproduce() {
        "its message given to mris_register as options, as in FreeSurfer"
    } else {
        "an error (FreeSurfer gives the message to mris_register as options)"
    };
    sh.notice(
        &FS_2137,
        format!("{NAME}: the options' file '{file}' is missing: {how}"),
    );
    if sh.reproduce() {
        return Ok(words(&message));
    }
    sh.say(&message);
    Err(1)
}

/// `echo "\n $cmd \n" |& tee -a $LF`.
fn show(sh: &mut Sh, lf: &Log, cmd: &[String]) {
    // (`echo "\n $cmd \n"`: the new lines are the script's own, whatever reads the names' backslashes)
    for line in [String::new(), format!(" {} ", cmd.join(" ")), String::new()] {
        sh.tee_echo(lf, &[line]);
    }
}

fn hemisphere(sh: &mut Sh, r: &Run, h: &str) -> Flow {
    let lf = &r.lf;
    sh.tee_say(lf, "#--------------------------------------------");
    let d = sh.date();
    sh.tee_say(lf, &format!("#@# Surf Reg {h} {d}"));
    let of = |part: &str| format!("{}/{h}.{part}", r.surf);
    let registered = of("sphere.reg");
    let from = match &r.base {
        Some(b) => format!("{b}/surf/{h}.sphere.reg"),
        None => of("sphere"),
    };
    let sources = [of("curv"), of("sulc"), of("smoothwm"), from.clone()];
    if sh.update_needed(&registered, &sources).0 != "1" && !r.o.force {
        return Ok(());
    }
    let mut cmd: Vec<String> = ["mris_register", "-curv", "-threads", &r.o.threads]
        .map(str::to_owned)
        .to_vec();
    if r.o.no_neg {
        cmd.extend(["-remove_negative".to_owned(), "1".to_owned()]);
    }
    if r.base.is_some() {
        cmd.extend(["-nosulc".to_owned(), "-norot".to_owned()]);
    }
    let extra = expert_options(sh, r, "mris_register")?;
    if !extra.is_empty() {
        let how = if sh.reproduce() {
            "after the sphere, as in FreeSurfer: mris_register takes the first for the atlas"
        } else {
            "before the sphere (FreeSurfer puts them after it, where mris_register takes the first for the atlas)"
        };
        sh.notice(
            &FS_2138,
            format!(
                "{NAME}: mris_register's expert options '{}' {how}",
                extra.join(" ")
            ),
        );
    }
    if sh.reproduce() {
        cmd.push(from);
        cmd.extend(extra);
    } else {
        cmd.extend(extra);
        cmd.push(from);
    }
    let atlas = if r.o.tif_path == "/average" {
        // the default without an installation
        sh.installed("", &format!("average/{h}.{}", r.o.tif))?
    } else {
        format!("{}/{h}.{}", r.o.tif_path, r.o.tif)
    };
    cmd.push(atlas);
    cmd.push(registered);
    show(sh, lf, &cmd);
    if !r.o.run {
        return Ok(());
    }
    let (status, t) = run_timed(sh, lf, &cmd[0], &cmd[1..]);
    if status != 0 || t != 0 {
        sh.signal_line(status);
        return error_exit(sh);
    }
    sh.pushd(&r.surf, true)?;
    let (target, name) = (
        format!("{h}.sphere.reg{}", r.gii),
        format!("{h}.fsaverage.sphere.reg{}", r.gii),
    );
    show(sh, lf, &["ln", "-sf", &target, &name].map(str::to_owned));
    let (status, text) = link(sh, &target, &name);
    let t = sh.tee(lf, &text);
    if status != 0 || t != 0 {
        return error_exit(sh);
    }
    sh.popd(true)
}

/// `--josa`: `josareg`'s command line; the program is not ported.
fn josa(sh: &mut Sh, r: &Run, subject: &str) -> Flow {
    let mut cmd: Vec<String> = [
        "josareg",
        "--s",
        subject,
        "--threads",
        &r.o.threads,
        "--no-post",
        "--links",
    ]
    .map(str::to_owned)
    .to_vec();
    if let [h] = r.o.hemis[..] {
        cmd.push(format!("--{h}"));
    }
    if r.o.force {
        cmd.push("--force".into());
    }
    cmd.extend(expert_options(sh, r, "rca-josareg")?);
    show(sh, &r.lf, &cmd);
    if !r.o.run {
        return Ok(());
    }
    let _ = writeln!(
        sh.err,
        "larmorx: {NAME}: --josa runs FreeSurfer's josareg (a neural network), which is not ported yet"
    );
    error_exit(sh)
}
