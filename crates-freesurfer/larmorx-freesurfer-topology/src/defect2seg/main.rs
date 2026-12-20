// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `defect2seg`'s script (`scripts/defect2seg`, 387 lines of tcsh): the program's entry point
//! [`run`] (registered as `defect2seg` in the crate's `PROGRAMS`) and [`main`].
//!
//! `defect2seg --o <seg> --t <template> [--lh <surf> <defect_labels> <pointset> <offset>] [--rh
//! ...] [options]`, or `defect2seg --s <subject> [--lh-only | --rh-only] [--cortex]`, turns the
//! surface defects `mris_fix_topology` found into a segmentation and point sets: for each
//! hemisphere, with `--cortex` first `mri_label2label --label-cortex <surf> <aseg> 0 <label>` (the
//! cortex of the uncorrected surface), then `mri_label2vol --defects <surf> <defect_labels>
//! <template> <offset> <merge> <seg> [<label>]` (the left hemisphere into a zeroed template, the
//! right merged into the left's output) and `mris_defects_pointset -s <surf> -d <defect_labels> -o
//! <pointset> [--label <label>]`. `--s` names everything from the subject's folder
//! (`mri/orig.mgz`, `mri/surface.defects.mgz` (`lh.` or `rh.` before it with one hemisphere),
//! `surf/?h.orig.nofix$FS_GII`, `surf/?h.defect_labels$FS_GII`, `surf/?h.defects.pointset`,
//! offsets 1000 and 2000, `mri/aseg.presurf.mgz`, `label/?h.nofix.cortex.label`, the log
//! `scripts/defect2seg.log`). The steps' command lines and their two streams on standard output
//! and in the log (`--log`, `--nolog`); a temporary folder (`fs_temp_dir` in the output's folder;
//! `--tmp`) removed at the end unless `--nocleanup` or `--tmp`.
//!
//! The ported programs run in this process ([`Sh::run_merged_in`]: this crate's and the volumes
//! crate's). FreeSurfer's defects, corrected by default (`reproduce`: FreeSurfer's behaviour):
//! - **FS-1274**: an argument holding `-help` (`-version`) anywhere prints the usage (the
//!   version); **FS-1277**: names read again as shell words (not reproduced: a notice);
//!   **FS-1278**: printed lines through tcsh's `echo` (the volumes crate's shell).
//! - **FS-1503**: `--cortex` without `--s` gives `mri_label2label` no segmentation (no option
//!   names one): its arguments shifted, it fails; corrected: a clear error first.
//! - **FS-1504**: `Defect2seg-Run-Time-Min` is the seconds divided by 50; corrected: by 60.
//! - **FS-1505**: without `--s` and `SUBJECTS_DIR` the script stops at its log's `setenv
//!   SUBJECTS_DIR` line (`Undefined variable.`); corrected: the line left empty.
//! - **FS-1506**: `--sd <dir>` always ends the script (`setenv: Too many arguments.`, status 0,
//!   nothing done); corrected: `SUBJECTS_DIR` set to `<dir>`.
//! - **FS-1507**: `--lh` and `--rh` without their four words say `requires three arguments`;
//!   corrected: `four`.
//! - **FS-1508**: `--log` and `--nolog` are ignored with `--s`; corrected: honoured.
//!
//! Not reproduced (both modes alike): `--debug`'s trace of every tcsh command (a line says so),
//! `sources.csh`'s macOS branch, the texts of `date` and `printf` in locales other than C.

use larmorx_core::defects::{FS_1503, FS_1504, FS_1505, FS_1506, FS_1507, FS_1508};
use larmorx_freesurfer_core::run::{Program, Settings};
use larmorx_freesurfer_volumes::csh;
use larmorx_freesurfer_volumes::script::{Flow, Log, Sh, run_time_hours, run_time_in};
use larmorx_freesurfer_volumes::seg2cc::main::{asks, debug_line, dollar0};

use std::io::Write;

/// The program's name as `argv[0]` gives it (recon-all runs it by name).
pub const NAME: &str = "defect2seg";
const VERSION: &str = "defect2seg 8.2.0";
/// What the script prints after its usage with `--help`: its lines after `BEGINHELP`.
const HELP: &str = include_str!("help.txt");

/// The programs the script runs: this crate's (`mri_label2label`, `mris_defects_pointset`) and
/// the volumes crate's (`mri_label2vol`).
const TABLES: [&[Program]; 2] = [crate::PROGRAMS, larmorx_freesurfer_volumes::PROGRAMS];

/// One hemisphere's words: the surface, its defect numbers, the point set, the offset.
#[derive(Clone, Debug)]
struct Hemi {
    surf: String,
    defects: String,
    pointset: String,
    offset: String,
}

/// The options and the script's variables.
#[derive(Clone, Debug)]
struct Opts {
    outputseg: Option<String>,
    subject: Option<String>,
    lh: Option<Hemi>,
    rh: Option<Hemi>,
    template: Option<String>,
    do_lh: bool,
    do_rh: bool,
    cortex: bool,
    lhlabel: Option<String>,
    rhlabel: Option<String>,
    aseg: Option<String>,
    tmpdir: Option<String>,
    cleanup: bool,
    lf: Option<String>,
}

impl Default for Opts {
    fn default() -> Opts {
        Opts {
            outputseg: None,
            subject: None,
            lh: None,
            rh: None,
            template: None,
            do_lh: true,
            do_rh: true,
            cortex: false,
            lhlabel: None,
            rhlabel: None,
            aseg: None,
            tmpdir: None,
            cleanup: true,
            lf: None,
        }
    }
}

/// `defect2seg`'s entry point: its original arguments (without the program's name), the
/// settings, the two streams; the exit status. The notices of the run follow on standard error.
pub fn run(args: &[String], settings: &Settings, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    let mut sh = Sh::new(NAME, settings, out, err);
    let status = match main(&mut sh, args) {
        Ok(()) => 0,
        Err(s) => s,
    };
    sh.finish(status)
}

fn usage(sh: &mut Sh, help: bool) {
    for l in [
        "",
        "defect2seg",
        "  --o outputseg",
        "  --t template",
        "  --lh lh_surf lh_defect_labels lh_pointset lhoffset",
        "  --rh rh_surf rh_defect_labels rh_pointset rhoffset",
        "  --s subject",
        "     sets template to orig.mgz",
        "     sets output to surface.defects.mgz",
        "     sets lh.orig lh.defect_labels lh.defects.pointset 1000",
        "     sets rh.orig rh.defect_labels rh.defects.pointset 2000",
        "  --lh-only, --rh-only",
        "  --cortex : constrain to defects within cortex (also --no-cortex)",
        "    Note: does not renumber the defects",
        "  These only apply to --s. Changes the ouutput to ?h.surface.defects.mgz",
        "",
        "",
    ] {
        sh.say(l);
    }
    if help {
        sh.echo(&[VERSION.to_owned()]);
        let _ = sh.out.write_all(HELP.as_bytes());
    }
}

/// `bc -l` and `printf %5.2f` of the run's minutes: the seconds divided by 50 as FreeSurfer
/// divides them (FS-1504), else by 60.
pub fn run_time_minutes(seconds: i64, reproduce: bool) -> String {
    run_time_in(seconds, if reproduce { 50 } else { 60 })
}

/// The script on `args`.
pub fn main(sh: &mut Sh, args: &[String]) -> Flow {
    for a in args {
        sh.check_name("the argument", a);
    }
    // if(-e $FREESURFER_HOME/sources.csh) source ...: nothing on Linux
    let fsh = sh.var_or_stop("FREESURFER_HOME")?;
    sh.check_name("FREESURFER_HOME", &fsh);
    // if($?FS_GII == 0) setenv FS_GII ""
    let fs_gii = match sh.var("FS_GII") {
        Some(v) => v,
        None => {
            sh.env.set("FS_GII", "");
            String::new()
        }
    };
    if !fs_gii.is_empty() {
        sh.check_name("FS_GII", &fs_gii);
    }
    if args.is_empty() {
        usage(sh, false);
        return Err(1);
    }
    if asks(sh, args, "help") {
        usage(sh, true);
        return Err(1);
    }
    if asks(sh, args, "version") {
        sh.echo(&[VERSION.to_owned()]);
        return Err(0);
    }
    let mut o = Opts::default();
    parse_args(sh, args, &mut o)?;
    check_params(sh, &mut o, &fs_gii)?;
    // FS-1503: --cortex without --s: no segmentation for the cortex label
    if o.cortex && o.subject.is_none() {
        if sh.reproduce() {
            sh.notice(
                &FS_1503,
                "defect2seg --cortex without --s: mri_label2label gets no segmentation (its arguments shifted), as in FreeSurfer",
            );
        } else {
            sh.notice(
                &FS_1503,
                "defect2seg --cortex without --s: refused (FreeSurfer runs mri_label2label without a segmentation, which fails)",
            );
            sh.say(
                "ERROR: --cortex needs --s: no option names the segmentation the cortex label is made from",
            );
            return Err(1);
        }
    }
    let start_time = sh.date();
    let t_start = larmorx_freesurfer_core::ctime::now();
    // set outdir = `dirname $outputseg`; mkdir -p; pushd; set outdir = `pwd`; popd
    let Some(outputseg) = o.outputseg.clone() else {
        // the substitution fails (outdir empty), then `mkdir -p` and `pushd` of no word
        let _ = writeln!(sh.err, "outputseg: Undefined variable.");
        let _ = writeln!(sh.err, "mkdir: missing operand");
        let _ = writeln!(sh.err, "Try 'mkdir --help' for more information.");
        return sh.stop("pushd: No other directory.");
    };
    let outdir = csh::dirname(&outputseg);
    sh.mkdir_p(&outdir);
    sh.pushd(&outdir, false)?;
    let outdir = sh.pwd();
    sh.check_name("the output's folder", &outdir);
    sh.popd(false)?;
    let tmpdir = match &o.tmpdir {
        Some(t) => t.clone(),
        None => {
            let (st, d) = sh.fs_temp_dir(&outdir);
            if st != 0 {
                // `set tmpdir = ...` of no words: `mkdir -p` of nothing
                let _ = writeln!(sh.err, "mkdir: missing operand");
                let _ = writeln!(sh.err, "Try 'mkdir --help' for more information.");
                String::new()
            } else {
                d
            }
        }
    };
    if !tmpdir.is_empty() {
        sh.mkdir_p(&tmpdir);
    }
    if o.cortex && o.subject.is_none() {
        o.lhlabel = Some(format!("{tmpdir}/lh.nofix.cortex.label"));
        o.rhlabel = Some(format!("{tmpdir}/rh.nofix.cortex.label"));
    }
    let lf = Log {
        name: o
            .lf
            .clone()
            .unwrap_or_else(|| format!("{outdir}/defect2seg.log")),
        fixed: None,
    };
    if lf.name != "/dev/null" {
        let n = lf.name.clone();
        sh.rm_f(&n);
    }
    sh.append_say(&lf, "Log file for defect2seg")?;
    let d = sh.date();
    sh.tee_say(&lf, &d);
    sh.tee_say(&lf, "");
    // FS-1505: `echo "setenv SUBJECTS_DIR $SUBJECTS_DIR"` without SUBJECTS_DIR ends the script
    let sd = match sh.var("SUBJECTS_DIR") {
        Some(v) => v,
        None if sh.reproduce() => {
            sh.notice(
                &FS_1505,
                "defect2seg: SUBJECTS_DIR is not set: 'Undefined variable.', as in FreeSurfer",
            );
            return sh.stop("SUBJECTS_DIR: Undefined variable.");
        }
        None => {
            sh.notice(
                &FS_1505,
                "defect2seg: SUBJECTS_DIR is not set: its log line left empty (FreeSurfer stops with 'Undefined variable.')",
            );
            String::new()
        }
    };
    sh.tee_say(&lf, &format!("setenv SUBJECTS_DIR {sd}"));
    let pwd = sh.pwd();
    sh.tee_say(&lf, &format!("cd {pwd}"));
    let mut words = vec![dollar0(sh, &fsh, NAME)];
    words.extend(args.iter().cloned());
    sh.tee_echo(&lf, &words);
    sh.tee_say(&lf, "");
    let (_, stamp) = sh.cat(&format!("{fsh}/build-stamp.txt"));
    sh.tee(&lf, &stamp);
    sh.tee_echo(&lf, &[VERSION.to_owned()]);
    let u = sh.uname_a();
    sh.tee_say(&lf, &u);
    let pid = std::process::id();
    sh.tee_say(&lf, &format!("pid {pid}"));
    if let Some(job) = sh.var("PBS_JOBID") {
        sh.append_say(&lf, &format!("pbsjob {job}"))?;
    }
    let template = o.template.clone().unwrap_or_default();
    let aseg: Vec<String> = o.aseg.iter().cloned().collect();
    if let Some(h) = o.lh.clone() {
        let label: Vec<String> = o.lhlabel.iter().cloned().collect();
        if o.cortex {
            let mut cmd = vec![
                "mri_label2label".into(),
                "--label-cortex".into(),
                h.surf.clone(),
            ];
            cmd.extend(aseg.iter().cloned());
            cmd.push("0".into());
            cmd.extend(label.iter().cloned());
            step(sh, &lf, &cmd)?;
        }
        let mut cmd: Vec<String> = vec![
            "mri_label2vol".into(),
            "--defects".into(),
            h.surf.clone(),
            h.defects.clone(),
            template.clone(),
            h.offset.clone(),
            "0".into(),
            outputseg.clone(),
        ];
        cmd.extend(label.iter().cloned());
        step(sh, &lf, &cmd)?;
        let mut cmd: Vec<String> = vec![
            "mris_defects_pointset".into(),
            "-s".into(),
            h.surf.clone(),
            "-d".into(),
            h.defects.clone(),
            "-o".into(),
            h.pointset.clone(),
        ];
        if o.cortex {
            cmd.push("--label".into());
            cmd.extend(label.iter().cloned());
        }
        step(sh, &lf, &cmd)?;
    }
    if let Some(h) = o.rh.clone() {
        let label: Vec<String> = o.rhlabel.iter().cloned().collect();
        if o.cortex {
            let mut cmd = vec![
                "mri_label2label".into(),
                "--label-cortex".into(),
                h.surf.clone(),
            ];
            cmd.extend(aseg.iter().cloned());
            cmd.push("0".into());
            cmd.extend(label.iter().cloned());
            step(sh, &lf, &cmd)?;
        }
        let (src, merge) = if o.lh.is_some() {
            (outputseg.clone(), "1")
        } else {
            (template.clone(), "0")
        };
        let mut cmd: Vec<String> = vec![
            "mri_label2vol".into(),
            "--defects".into(),
            h.surf.clone(),
            h.defects.clone(),
            src,
            h.offset.clone(),
            merge.into(),
            outputseg.clone(),
        ];
        cmd.extend(label.iter().cloned());
        step(sh, &lf, &cmd)?;
        let mut cmd: Vec<String> = vec![
            "mris_defects_pointset".into(),
            "-s".into(),
            h.surf.clone(),
            "-d".into(),
            h.defects.clone(),
            "-o".into(),
            h.pointset.clone(),
        ];
        if o.cortex {
            cmd.push("--label".into());
            cmd.extend(label.iter().cloned());
        }
        step(sh, &lf, &cmd)?;
    }
    if o.cleanup && !tmpdir.is_empty() {
        sh.rm_rf(&tmpdir);
    }
    let secs = larmorx_freesurfer_core::ctime::now() - t_start;
    sh.tee_say(&lf, " ");
    sh.tee_say(&lf, &format!("Started at {start_time} "));
    let d = sh.date();
    sh.tee_say(&lf, &format!("Ended   at {d}"));
    sh.tee_say(&lf, &format!("Defect2seg-Run-Time-Sec {secs}"));
    let reproduce = sh.reproduce();
    let minutes = run_time_minutes(secs, reproduce);
    if minutes != run_time_minutes(secs, !reproduce) {
        sh.notice(
            &FS_1504,
            if reproduce {
                format!(
                    "defect2seg: Defect2seg-Run-Time-Min {minutes}: the seconds divided by 50, as in FreeSurfer"
                )
            } else {
                format!(
                    "defect2seg: Defect2seg-Run-Time-Min {minutes}: the seconds divided by 60 (FreeSurfer divides by 50)"
                )
            },
        );
    }
    sh.tee_say(&lf, &format!("Defect2seg-Run-Time-Min {minutes}"));
    sh.tee_say(
        &lf,
        &format!("Defect2seg-Run-Time-Hours {}", run_time_hours(secs)),
    );
    sh.tee_say(&lf, " ");
    let subject = o.subject.clone().unwrap_or_default();
    sh.say(&format!("tkmeditfv {subject} brain.finalsurfs.mgz -defect"));
    sh.tee_say(&lf, "defect2seg Done");
    Ok(())
}

/// `echo "$cmd" |& tee -a $LF; $cmd |& tee -a $LF; if($status) goto error_exit;` (`error_exit`:
/// `ERROR:`, status 1; the pipeline's status the last failing command's).
fn step(sh: &mut Sh, lf: &Log, cmd: &[String]) -> Flow {
    sh.tee_say(lf, &cmd.join(" "));
    let (st, bytes) = sh.run_merged_in(&TABLES, &cmd[0], &cmd[1..]);
    let t = sh.tee(lf, &bytes);
    sh.signal_line(st);
    if st != 0 || t != 0 {
        sh.say("ERROR:");
        return Err(1);
    }
    Ok(())
}

/// The words of an option that takes `n` of them, or its message (FS-1507 for four).
fn take(sh: &mut Sh, args: &[String], i: &mut usize, flag: &str, n: usize) -> Flow<Vec<String>> {
    if args.len() - *i < n {
        let count = match n {
            1 => "one argument",
            _ if sh.reproduce() => {
                sh.notice(
                    &FS_1507,
                    format!("defect2seg {flag}: 'requires three arguments', as in FreeSurfer"),
                );
                "three arguments"
            }
            _ => {
                sh.notice(
                    &FS_1507,
                    format!("defect2seg {flag}: 'requires four arguments' (FreeSurfer says three)"),
                );
                "four arguments"
            }
        };
        sh.say(&format!("ERROR: flag {flag} requires {count}"));
        return Err(1);
    }
    let w = args[*i..*i + n].to_vec();
    *i += n;
    Ok(w)
}

fn parse_args(sh: &mut Sh, args: &[String], o: &mut Opts) -> Flow {
    let mut i = 0;
    while i < args.len() {
        let flag = args[i].clone();
        i += 1;
        match flag.as_str() {
            "--o" => o.outputseg = Some(take(sh, args, &mut i, &flag, 1)?.remove(0)),
            "--s" | "--subject" => o.subject = Some(take(sh, args, &mut i, &flag, 1)?.remove(0)),
            "--lh-only" => {
                o.do_lh = true;
                o.do_rh = false;
            }
            "--rh-only" => {
                o.do_lh = false;
                o.do_rh = true;
            }
            "--lh" | "--rh" => {
                let w = take(sh, args, &mut i, &flag, 4)?;
                let h = Hemi {
                    surf: w[0].clone(),
                    defects: w[1].clone(),
                    pointset: w[2].clone(),
                    offset: w[3].clone(),
                };
                if flag == "--lh" {
                    o.lh = Some(h);
                } else {
                    o.rh = Some(h);
                }
            }
            "--cortex" => o.cortex = true,
            "--no-cortex" => o.cortex = false,
            "--t" => o.template = Some(take(sh, args, &mut i, &flag, 1)?.remove(0)),
            "--sd" => {
                let v = take(sh, args, &mut i, &flag, 1)?.remove(0);
                // FS-1506: `setenv SUBJECTS_DIR = $argv[1]; shift;`: three words for setenv;
                // tcsh runs the rest of the line (`shift`) and ends with its status, 0
                if sh.reproduce() {
                    sh.notice(
                        &FS_1506,
                        "defect2seg --sd: 'setenv: Too many arguments.' and status 0, nothing done, as in FreeSurfer",
                    );
                    let _ = writeln!(sh.err, "setenv: Too many arguments.");
                    return Err(0);
                }
                sh.notice(
                    &FS_1506,
                    format!(
                        "defect2seg --sd: SUBJECTS_DIR set to '{v}' (FreeSurfer ends with 'setenv: Too many arguments.' and status 0, nothing done)"
                    ),
                );
                sh.env.set("SUBJECTS_DIR", &v);
            }
            "--log" => o.lf = Some(take(sh, args, &mut i, &flag, 1)?.remove(0)),
            "--nolog" | "--no-log" => o.lf = Some("/dev/null".into()),
            "--tmp" | "--tmpdir" => {
                o.tmpdir = Some(take(sh, args, &mut i, &flag, 1)?.remove(0));
                o.cleanup = false;
            }
            "--nocleanup" => o.cleanup = false,
            "--cleanup" => o.cleanup = true,
            "--debug" => debug_line(sh),
            _ => {
                let words: Vec<String> = ["ERROR:", "Flag", &flag, "unrecognized."]
                    .iter()
                    .map(|s| s.to_string())
                    .collect();
                sh.echo(&words);
                sh.echo(args);
                return Err(1);
            }
        }
    }
    Ok(())
}

/// `check_params`: `--s`'s names, then the checks of the surfaces, the template and the files.
fn check_params(sh: &mut Sh, o: &mut Opts, fs_gii: &str) -> Flow {
    if let Some(subject) = o.subject.clone() {
        let sdir = sh.var_or_stop("SUBJECTS_DIR")?;
        sh.check_name("SUBJECTS_DIR", &sdir);
        if !sh.exists(&format!("{sdir}/{subject}")) {
            sh.say(&format!("ERROR: cannot find {subject}"));
            return Err(1);
        }
        let sd = format!("{sdir}/{subject}");
        // FS-1508: the subject's log replaces --log and --nolog
        match &o.lf {
            Some(given) if !sh.reproduce() => {
                let given = given.clone();
                sh.notice(
                    &FS_1508,
                    format!(
                        "defect2seg --s: the log '{given}' kept (FreeSurfer writes <subject>/scripts/defect2seg.log)"
                    ),
                );
            }
            given => {
                if given.is_some() {
                    sh.notice(
                        &FS_1508,
                        "defect2seg --s: --log and --nolog ignored (<subject>/scripts/defect2seg.log), as in FreeSurfer",
                    );
                }
                o.lf = Some(format!("{sd}/scripts/defect2seg.log"));
            }
        }
        o.template = Some(format!("{sd}/mri/orig.mgz"));
        o.outputseg = Some(if o.do_lh && !o.do_rh {
            format!("{sd}/mri/lh.surface.defects.mgz")
        } else if o.do_rh && !o.do_lh {
            format!("{sd}/mri/rh.surface.defects.mgz")
        } else {
            format!("{sd}/mri/surface.defects.mgz")
        });
        let hemi = |h: &str, offset: &str| Hemi {
            surf: format!("{sd}/surf/{h}.orig.nofix{fs_gii}"),
            defects: format!("{sd}/surf/{h}.defect_labels{fs_gii}"),
            pointset: format!("{sd}/surf/{h}.defects.pointset"),
            offset: offset.into(),
        };
        if o.do_lh {
            o.lh = Some(hemi("lh", "1000"));
        }
        if o.do_rh {
            o.rh = Some(hemi("rh", "2000"));
        }
        if o.cortex {
            o.aseg = Some(format!("{sd}/mri/aseg.presurf.mgz"));
            o.lhlabel = Some(format!("{sd}/label/lh.nofix.cortex.label"));
            o.rhlabel = Some(format!("{sd}/label/rh.nofix.cortex.label"));
        }
    }
    if o.lh.is_none() && o.rh.is_none() {
        sh.say("ERROR: must spec at least one surf");
        return Err(1);
    }
    let Some(template) = o.template.clone() else {
        sh.say("ERROR: must spec template");
        return Err(1);
    };
    let mut names: Vec<String> = Vec::new();
    for h in [&o.lh, &o.rh].into_iter().flatten() {
        names.push(h.surf.clone());
        names.push(h.defects.clone());
    }
    // the order of `foreach fname ($lhsurf $lhdefects $rhsurf $rhdefects $template $aseg)`
    names.push(template);
    names.extend(o.aseg.iter().cloned());
    for f in names {
        if !sh.exists(&f) {
            sh.say(&format!("ERROR: cannot find {f}"));
            return Err(1);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn minutes_as_bc_and_printf_print_them() {
        // measured: `printf %5.2f $(echo <s>/50 | bc -l)` (and /60) in the C locale
        for (secs, m50, m60) in [
            (0, "0.00", "0.00"),
            (1, "0.02", "0.02"),
            (19, "0.38", "0.32"),
            (20, "0.40", "0.33"),
            (29, "0.58", "0.48"),
            (30, "0.60", "0.50"),
            (31, "0.62", "0.52"),
            (49, "0.98", "0.82"),
            (61, "1.22", "1.02"),
            (125, "2.50", "2.08"),
            (3599, "71.98", "59.98"),
            (100000, "2000.00", "1666.67"),
        ] {
            assert_eq!(run_time_minutes(secs, true), m50, "{secs} s");
            assert_eq!(run_time_minutes(secs, false), m60, "{secs} s");
        }
    }
}
