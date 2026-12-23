// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `label-cortex` (`scripts/label-cortex`, 515 lines of tcsh, queue item 3.5-28): the cortex's label of
//! each hemisphere. `label-cortex --s <subject> [--lh|--rh] [--o <folder>] [--fix-ga] [options]`:
//! `mri_label2label --label-cortex` on `<h>.white.preaparc` and `aseg.presurf.mgz`; with `--hip-amyg`
//! first a second label without hippocampus and amygdala. With `--fix-ga` (the v8 stream) the label is
//! then joined with the medial side of gyrus ambiens: its segmentation (`entowm.mgz`, label 3201 or
//! 4201) taken alone (`mri_binarize`), sampled up to 1 mm inside the surface (`mri_vol2surf`), masked
//! where the surface's normal points to the middle and down (`mris_convert -n`, `mri_binarize` twice,
//! `fscalc`), made a label (`mri_cor2label`) and merged (`mri_mergelabels`). Each step runs when its
//! output is missing or older than its inputs, or with `--force-update`. The log is
//! `scripts/log/label-cortex.<h>.Y<...>.log`, taken away again when nothing was made.
//!
//! Kept: without `--o` the first look at whether an update is needed looks for `/<h>.cortex.label` and
//! always says yes (each step then looks at the right file); after an error the temporary folder and
//! the log stay.
//!
//! FreeSurfer's defects, corrected by default: FS-1995 (`FREESURFER` not set: `FREESURFER: Undefined
//! variable.` though only the v8 options need it), FS-1996 (the v8 options' file missing: its message is
//! taken for options); FS-1274, FS-1277, FS-1278 as in the other scripts.

use std::io::Write;

use larmorx_core::defects::{FS_1995, FS_1996};
use larmorx_freesurfer_core::run::Settings;
use larmorx_freesurfer_volumes::script::{Flow, Log, Sh, run_time_in};
use larmorx_freesurfer_volumes::seg2cc::main::{asks, debug_line, dollar0};

use super::{fsr_getxopts, listing, now_seconds, run_piped, stamp, value, words};

/// The script's name.
pub const NAME: &str = "label-cortex";
/// (the script's own: the word its version control never replaced)
const VERSION: &str = "$Id$";
const USAGE: &str = include_str!("help/label-cortex.txt");
const HELP: &str = include_str!("help/label-cortex-help.txt");
/// `asegname`, `surfname`.
const ASEG: &str = "aseg.presurf";
const SURF: &str = "white.preaparc";

/// `label-cortex`'s entry point.
pub fn run(args: &[String], settings: &Settings, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    let mut sh = Sh::new(NAME, settings, out, err);
    let status = match main(&mut sh, args) {
        Ok(()) => 0,
        Err(s) => s,
    };
    sh.finish(status)
}

struct Opts {
    outdir: Option<String>,
    subject: Option<String>,
    thresh: String,
    fix_ga: bool,
    hip_amyg: bool,
    hemis: Vec<&'static str>,
    force: bool,
    run: bool,
    log: Option<String>,
    log_passed: bool,
    tmpdir: Option<String>,
    cleanup: bool,
}

fn parse_args(sh: &mut Sh, args: &[String]) -> Flow<Opts> {
    let mut o = Opts {
        outdir: None,
        subject: None,
        thresh: "0.01".into(),
        fix_ga: false,
        hip_amyg: false,
        hemis: Vec::new(),
        force: false,
        run: true,
        log: None,
        log_passed: false,
        tmpdir: None,
        cleanup: true,
    };
    let mut i = 0;
    while i < args.len() {
        let flag = args[i].clone();
        i += 1;
        match flag.as_str() {
            "--o" => o.outdir = Some(value(sh, args, &mut i, &flag)?),
            "--s" => o.subject = Some(value(sh, args, &mut i, &flag)?),
            "--sd" => {
                let d = value(sh, args, &mut i, &flag)?;
                sh.env.set("SUBJECTS_DIR", d);
            }
            "--thresh" => o.thresh = value(sh, args, &mut i, &flag)?,
            "--fix-ga" => o.fix_ga = true,
            "--no-fix-ga" => o.fix_ga = false,
            "--hip-amyg" => o.hip_amyg = true,
            "--no-hip-amyg" => o.hip_amyg = false,
            "--gii" => sh.env.set("FS_GII", ".gii"),
            "--lh" => o.hemis = vec!["lh"],
            "--rh" => o.hemis = vec!["rh"],
            "--force-update" | "--force" => o.force = true,
            "--no-force" => o.force = false,
            "-dontrun" | "--dontrun" | "-no-run" | "--no-run" => o.run = false,
            "--log" => {
                o.log = Some(value(sh, args, &mut i, &flag)?);
                o.log_passed = true;
            }
            "--nolog" | "--no-log" => {
                o.log = Some("/dev/null".into());
                o.log_passed = true;
            }
            "--tmp" | "--tmpdir" => {
                o.tmpdir = Some(value(sh, args, &mut i, &flag)?);
                o.cleanup = false;
            }
            "--nocleanup" => o.cleanup = false,
            "--cleanup" => o.cleanup = true,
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

/// The run's names and settings after `check_params`.
struct Run {
    o: Opts,
    outdir: String,
    tmpdir: String,
    subject: String,
    sdir: String,
    aseg: String,
    entowm: Option<String>,
    lf: Log,
    v8_options: Vec<String>,
    /// `udmade`.
    made: bool,
}

fn main(sh: &mut Sh, args: &[String]) -> Flow {
    for a in args {
        sh.check_name("the argument", a);
    }
    let home = sh.var_or_stop("FREESURFER_HOME")?;
    sh.check_name("FREESURFER_HOME", &home);
    let gii = sh.var("FS_GII").unwrap_or_default();
    sh.env.set("FS_GII", &gii);
    let v8 = sh.var("FS_V8_XOPTS").unwrap_or_else(|| "0".into());
    sh.env.set("FS_V8_XOPTS", &v8);
    if args.is_empty() {
        let _ = sh.out.write_all(USAGE.as_bytes());
        return Err(1);
    }
    if asks(sh, args, "help") {
        let _ = sh.out.write_all(USAGE.as_bytes());
        sh.say(VERSION);
        let _ = sh.out.write_all(HELP.as_bytes());
        return Err(1);
    }
    if asks(sh, args, "version") {
        sh.say(VERSION);
        return Ok(());
    }
    let mut o = parse_args(sh, args)?;
    let Some(subject) = o.subject.clone() else {
        sh.say("ERROR: must spec subject");
        return Err(1);
    };
    if o.hemis.is_empty() {
        o.hemis = vec!["lh", "rh"];
    }
    let subjects = sh.var_or_stop("SUBJECTS_DIR")?;
    sh.check_name("SUBJECTS_DIR", &subjects);
    let gii = sh.var("FS_GII").unwrap_or_default();
    let of = |part: &str| format!("{subjects}/{subject}/{part}");
    let sdir = of("surf");
    let aseg = format!("{}/{ASEG}.mgz", of("mri"));
    let needed = |sh: &mut Sh, name: &str| -> Flow {
        if sh.exists(name) {
            return Ok(());
        }
        sh.say(&format!("ERROR: cannot find {name}"));
        Err(1)
    };
    needed(sh, &aseg)?;
    for h in &o.hemis {
        needed(sh, &format!("{sdir}/{h}.{SURF}{gii}"))?;
    }
    let entowm = o.fix_ga.then(|| format!("{}/entowm.mgz", of("mri")));
    if let Some(e) = &entowm {
        needed(sh, e)?;
    }
    let shown = o.outdir.clone().unwrap_or_else(|| of("label"));
    let mut view = words("fsvglrun freeview");
    for h in &o.hemis {
        view.push("-f".into());
        view.push(format!("{sdir}/{h}.{SURF}:label={shown}/{h}.cortex.label"));
    }
    let wanted = |h: &str| {
        let mut v = vec![format!("{sdir}/{h}.{SURF}"), aseg.clone()];
        v.extend(entowm.clone());
        v
    };
    let first = o.outdir.clone().unwrap_or_default();
    let update = o.hemis.iter().any(|h| {
        sh.update_needed(&format!("{first}/{h}.cortex.label"), &wanted(h))
            .0
            == "1"
    });
    if !update && !o.force {
        sh.say("Cortex label update not needed (use --force-update to rerun).");
        sh.say(" To view results, run");
        sh.echo(&view);
        sh.say("");
        return Ok(());
    }
    let started = words(&sh.date()).join(" ");
    let t0 = now_seconds();
    let which = if o.hemis.len() == 2 {
        "lhrh"
    } else {
        o.hemis[0]
    };
    let log_name = format!("label-cortex.{which}.{}.log", stamp(sh));
    let (outdir, log, tmpdir) = match &o.outdir {
        Some(d) => {
            sh.mkdir_p(&format!("{d}/log"));
            sh.pushd(d, false)?;
            let d = sh.pwd();
            sh.popd(false)?;
            (
                d.clone(),
                format!("{d}/log/{log_name}"),
                format!("{d}/tmpdir"),
            )
        }
        None => {
            sh.mkdir_p(&of("scripts/log"));
            let d = of("label");
            (
                d.clone(),
                of(&format!("scripts/log/{log_name}")),
                format!("{d}/tmpdir.label-cortex.{}", std::process::id()),
            )
        }
    };
    let tmpdir = o.tmpdir.clone().unwrap_or(tmpdir);
    sh.mkdir_p(&tmpdir);
    let v8_options = v8_options(sh, &v8)?;
    let lf = Log {
        name: o.log.clone().unwrap_or(log),
        fixed: None,
    };
    head(sh, &lf, &home, &subjects, args)?;
    let mut r = Run {
        outdir,
        tmpdir,
        subject,
        sdir,
        aseg,
        entowm,
        lf,
        v8_options,
        made: false,
        o,
    };
    for h in r.o.hemis.clone() {
        hemisphere(sh, &mut r, h)?;
    }
    let lf = r.lf.clone();
    sh.tee(&lf, b"\nTo view results, run\n");
    sh.tee_echo(&lf, &view);
    sh.tee(&lf, b"\n\n");
    if r.o.cleanup {
        let t = r.tmpdir.clone();
        sh.rm_rf(&t);
    }
    sh.tee_say(&lf, " ");
    let ran = now_seconds() - t0;
    sh.tee_say(&lf, &format!("Started at {started} "));
    let end = sh.date();
    sh.tee_say(&lf, &format!("Ended   at {end}"));
    sh.tee_say(&lf, &format!("Label-Cortex-Run-Time-Sec {ran}"));
    sh.tee_say(
        &lf,
        &format!("Label-Cortex-Run-Time-Min {}", run_time_in(ran, 60)),
    );
    sh.tee_say(
        &lf,
        &format!("Label-Cortex-Run-Time-Hours {}", run_time_in(ran, 3600)),
    );
    sh.tee_say(&lf, " ");
    sh.tee_say(&lf, "label-cortex Done");
    if !r.made {
        sh.tee_say(&lf, "INFO: label-cortex: no changes made");
        if !r.o.log_passed {
            sh.rm_f(&lf.name);
        }
    }
    Ok(())
}

/// `if($UseV8) set V8XoptsFile = $FREESURFER/etc/global-expert-options.v8.txt`: tcsh reads
/// `$FREESURFER` before it looks at the condition (FS-1995).
fn v8_options(sh: &mut Sh, v8: &str) -> Flow<Vec<String>> {
    let on = v8.trim().parse::<i64>().unwrap_or(0) != 0;
    let folder = match sh.var("FREESURFER") {
        Some(f) => f,
        None => {
            let how = if sh.reproduce() {
                "the script ends, as in FreeSurfer"
            } else {
                "FREESURFER_HOME taken where the v8 options need it (FreeSurfer ends: 'FREESURFER: Undefined variable.')"
            };
            sh.notice(&FS_1995, format!("{NAME}: FREESURFER is not set: {how}"));
            if sh.reproduce() {
                return sh.stop("FREESURFER: Undefined variable.");
            }
            sh.var("FREESURFER_HOME").unwrap_or_default()
        }
    };
    Ok(if on {
        vec![format!("{folder}/etc/global-expert-options.v8.txt")]
    } else {
        Vec::new()
    })
}

/// The log's first lines.
fn head(sh: &mut Sh, lf: &Log, home: &str, subjects: &str, args: &[String]) -> Flow {
    if lf.name != "/dev/null" {
        sh.rm_f(&lf.name);
    }
    sh.append_say(lf, "Log file for label-cortex")?;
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
    let (_, stamp) = sh.cat(&format!("{home}/build-stamp.txt"));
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

/// Whether `target` is missing or older than one of `sources`, or `--force-update`.
fn due(sh: &Sh, r: &Run, target: &str, sources: &[&str]) -> bool {
    let s: Vec<String> = sources.iter().map(|s| (*s).to_owned()).collect();
    r.o.force || sh.update_needed(target, &s).0 == "1"
}

/// `echo $cmd | tee -a $LF; if($RunIt) $cmd |& tee -a $LF; if($status) goto error_exit`: the status.
fn step(sh: &mut Sh, r: &Run, cmd: &[String]) -> u8 {
    sh.tee_echo(&r.lf, cmd);
    if !r.o.run {
        return 0;
    }
    let (status, text) = run_piped(sh, &cmd[0], &cmd[1..]);
    let t = sh.tee(&r.lf, &text);
    if t != 0 { t } else { status }
}

/// [`step`], ended by `ERROR:` and status 1 when it failed.
fn must(sh: &mut Sh, r: &mut Run, cmd: &[&str]) -> Flow {
    let cmd: Vec<String> = cmd.iter().map(|s| (*s).to_owned()).collect();
    if step(sh, r, &cmd) != 0 {
        return error_exit(sh);
    }
    r.made = true;
    Ok(())
}

/// `` set xopts = `fsr-getxopts CortexLabelHA <file>` ``: FS-1996: when the file is missing its message is
/// taken for options.
fn expert_options(sh: &mut Sh, r: &Run) -> Flow<Vec<String>> {
    let gone = r.v8_options.iter().find(|f| !sh.exists(f)).cloned();
    let Some(file) = gone else {
        return fsr_getxopts::options(sh, "CortexLabelHA", &r.v8_options);
    };
    let message = format!("ERROR: cannot find {file}");
    let how = if sh.reproduce() {
        "its message given to mri_label2label as options, as in FreeSurfer"
    } else {
        "an error (FreeSurfer gives the message to mri_label2label as options)"
    };
    sh.notice(
        &FS_1996,
        format!("{NAME}: the v8 options' file '{file}' is missing: {how}"),
    );
    if sh.reproduce() {
        return Ok(words(&message));
    }
    sh.say(&message);
    Err(1)
}

fn error_exit(sh: &mut Sh) -> Flow {
    sh.say("ERROR:");
    Err(1)
}

fn hemisphere(sh: &mut Sh, r: &mut Run, h: &str) -> Flow {
    let white = format!("{}/{h}.{SURF}", r.sdir);
    let aseg = r.aseg.clone();
    let label = format!("{}/{h}.cortex.label", r.outdir);
    let with = format!("{}/{h}.cortex+hipamyg.label", r.outdir);
    if due(sh, r, &with, &[&white, &aseg]) && r.o.hip_amyg {
        let mut cmd: Vec<String> = [
            "mri_label2label",
            "--label-cortex",
            &white,
            &aseg,
            "1",
            &with,
        ]
        .map(str::to_owned)
        .to_vec();
        cmd.extend(expert_options(sh, r)?);
        if step(sh, r, &cmd) != 0 {
            return error_exit(sh);
        }
        r.made = true;
    }
    let mut sources = vec![white.clone(), aseg.clone()];
    sources.extend(r.entowm.clone());
    if sh.update_needed(&label, &sources).0 != "1" && !r.o.force {
        return Ok(());
    }
    let t = r.tmpdir.clone();
    let plain = if r.o.fix_ga {
        format!("{t}/{h}.cortex-no-ga.label")
    } else {
        label.clone()
    };
    if due(sh, r, &plain, &[&white, &aseg]) {
        must(
            sh,
            r,
            &[
                "mri_label2label",
                "--label-cortex",
                &white,
                &aseg,
                "0",
                &plain,
            ],
        )?;
    }
    let Some(entowm) = r.entowm.clone() else {
        return Ok(());
    };
    // the segmentation of gyrus ambiens alone, on the surface
    let left = h == "lh";
    let volume = format!("{t}/gyrus-ambiens.{h}.mgz");
    if due(sh, r, &volume, &[&entowm]) {
        let id = if left { "3201" } else { "4201" };
        must(
            sh,
            r,
            &[
                "mri_binarize",
                "--match",
                id,
                "--i",
                &entowm,
                "--o",
                &volume,
            ],
        )?;
    }
    let on = format!("{t}/{h}.gyrus-ambiens.mgz");
    if due(sh, r, &on, &[&entowm]) {
        let subject = r.subject.clone();
        let made = r.made;
        must(
            sh,
            r,
            &[
                "mri_vol2surf",
                "--regheader",
                &subject,
                "--hemi",
                h,
                "--surf",
                SURF,
                "--mov",
                &volume,
                "--projdist-max",
                "-1",
                "0",
                ".1",
                "--o",
                &on,
            ],
        )?;
        // (the one step the script does not count)
        r.made = made;
    }
    // where the normals point to the middle, and down
    let normals = format!("{t}/{h}.{SURF}.nxyz.mgz");
    if due(sh, r, &normals, &[&white]) {
        must(
            sh,
            r,
            &["mris_convert", "--to-scanner", "-n", &white, &normals],
        )?;
    }
    let x = format!("{t}/{h}.nx.mask.mgz");
    let z = format!("{t}/{h}.nz.mask.mgz");
    let (up, down) = (format!("+{}", r.o.thresh), format!("-{}", r.o.thresh));
    for (mask, frame, side) in [(&x, "0", left), (&z, "2", false)] {
        if !due(sh, r, mask, &[&normals]) {
            continue;
        }
        let (option, limit) = if side {
            ("--min", &up)
        } else {
            ("--max", &down)
        };
        must(
            sh,
            r,
            &[
                "mri_binarize",
                "--frame",
                frame,
                "--i",
                &normals,
                "--mask",
                &on,
                "--o",
                mask,
                option,
                limit,
            ],
        )?;
    }
    let both = format!("{t}/{h}.gyrus-ambiens.lat.mask.mgz");
    if due(sh, r, &both, &[&x, &z]) {
        must(sh, r, &["fscalc", &x, "and", &z, "-o", &both])?;
    }
    let medial = format!("{t}/{h}.gyrus-ambiens.med.label");
    if due(sh, r, &medial, &[&both]) {
        let cmd = [
            "mri_cor2label",
            "--i",
            &both,
            "--l",
            &medial,
            "--surf-path",
            &white,
            "--id",
            "1",
            "--thresh",
            "0.5",
        ]
        .map(str::to_owned);
        if step(sh, r, &cmd) != 0 {
            let lf = r.lf.clone();
            sh.tee_say(
                &lf,
                "If the error is: found no voxels matching id 1, try rerunning with -no-fix-ga",
            );
            return error_exit(sh);
        }
        r.made = true;
    }
    if due(sh, r, &label, &[&plain, &medial]) {
        must(
            sh,
            r,
            &["mri_mergelabels", "-i", &plain, "-i", &medial, "-o", &label],
        )?;
    }
    Ok(())
}
