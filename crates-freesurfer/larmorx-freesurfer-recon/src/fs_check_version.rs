// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `fs-check-version` (`scripts/fs-check-version`, 569 lines of tcsh, queue item 3.7-12): whether this
//! FreeSurfer may process a subject. `fs-check-version --o <answer file> [--s <subject>] [--sd
//! <folder>] [--log <file>]` writes `1` (yes) or `0` into the answer file; status 0 for both.
//!
//! The versions are build stamps: this installation's (`$FREESURFER_HOME/build-stamp.txt`) and the
//! subject's (`<subject>/scripts/build-stamp.txt`, made from the installation's when missing). The
//! rule comes from `REQUIRE_FS_MATCH` and `$SUBJECTS_DIR/fs-allowed-versions.txt`: without both, or
//! with 0, every version may; with 1, and with 2 when there is no such file, the subject's must be
//! this one's; with a list (`a:b:c`), and with the file, both must be in it.
//! `--require-match` and `--no-require-match` set the variable to 1 and 0. `--test` runs the
//! script's own 36 cases in a temporary folder and prints how many failed.
//!
//! The script's listing of its own file (`ls -l`) is left out: there is no such file here.

use std::io::Write;

use larmorx_freesurfer_core::run::Settings;
use larmorx_freesurfer_core::utils::make_temp_file;
use larmorx_freesurfer_volumes::script::{Flow, Log, Sh};

use crate::common::{asks_for, next_arg, raw, tee_line, words_of};

/// The script's name.
pub const NAME: &str = "fs-check-version";
/// The text after `BEGINHELP` in the script.
const HELP: &str = include_str!("fs-check-version.help.txt");

/// `fs-check-version`'s entry point.
pub fn run(args: &[String], settings: &Settings, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    crate::common::run_script(NAME, args, settings, out, err, main)
}

fn usage(sh: &mut Sh, help: bool) -> Flow {
    raw(
        sh,
        "\nfs-check-version\n --sd SUBJECTS_DIR\n --o outfile\n --s subject (optional)\n \
         --require-match, --no-require-match : set or unset REQUIRE_FS_MATCH for testing\n --test, \
         --test-debug : go through permutations\n",
    );
    if help {
        raw(sh, "$Id$\n");
        raw(sh, HELP);
    }
    Err(1)
}

#[derive(Default)]
struct Call {
    out: Option<String>,
    subject: Option<String>,
    log: Option<String>,
}

fn main(sh: &mut Sh, args: &[String]) -> Flow {
    sh.var_or_stop("FREESURFER_HOME")?;
    if args.is_empty() {
        return usage(sh, false);
    }
    if asks_for(sh, args, "-help") {
        return usage(sh, true);
    }
    if asks_for(sh, args, "-version") {
        raw(sh, "$Id$\n");
        return Ok(());
    }
    for a in args {
        sh.check_name("the argument", a);
    }
    let mut c = Call::default();
    let mut k = 0;
    while k < args.len() {
        let flag = args[k].clone();
        k += 1;
        match flag.as_str() {
            "--o" => c.out = Some(next_arg(sh, args, &mut k, &flag)?),
            "--s" => c.subject = Some(next_arg(sh, args, &mut k, &flag)?),
            "--sd" => {
                let d = next_arg(sh, args, &mut k, &flag)?;
                sh.env.set("SUBJECTS_DIR", d);
            }
            "--require-match" => sh.env.set("REQUIRE_FS_MATCH", "1"),
            "--no-require-match" => sh.env.set("REQUIRE_FS_MATCH", "0"),
            "--test" | "--test-debug" => return self_test(sh, flag == "--test-debug"),
            "--log" => c.log = Some(next_arg(sh, args, &mut k, &flag)?),
            "--debug" => crate::common::trace_note(sh),
            _ => {
                sh.say(&format!("ERROR: Flag {flag} unrecognized."));
                sh.echo(args);
                return Err(1);
            }
        }
    }
    check(sh, args, &c)
}

/// The two versions of a call: this installation's and the subject's.
struct Versions {
    current: String,
    subject: Option<(String, String)>,
}

/// What the list of allowed versions says: whether both versions are in it.
fn in_list(sh: &mut Sh, lf: &Log, v: &Versions, list: &[String], source: &str) -> bool {
    let (mut current, mut subject) = (false, false);
    for ver in list {
        if *ver == v.current {
            tee_line(
                sh,
                lf,
                "found a match with current FS version in REQUIRE_FS_MATCH",
            );
            current = true;
        }
        if v.subject.as_ref().is_some_and(|(_, s)| s == ver) {
            tee_line(
                sh,
                lf,
                "found a match with subject version in REQUIRE_FS_MATCH",
            );
            subject = true;
        }
    }
    if current && (subject || v.subject.is_none()) {
        tee_line(sh, lf, "found a match with both current and subject");
        return true;
    }
    if !current {
        tee_line(
            sh,
            lf,
            &format!("ERROR: could not find a match for current version in {source}"),
        );
    }
    if let Some((name, stamp)) = &v.subject
        && !subject
    {
        if source == "fsav" {
            tee_line(
                sh,
                lf,
                "ERROR: could not find a match for subject version in fsav",
            );
        } else {
            let n = stamp.split(' ').filter(|w| !w.is_empty()).count();
            raw(sh, &format!("ss 1 {name} {n} {stamp}\n"));
            tee_line(
                sh,
                lf,
                &format!(
                    "ERROR: ---could not find a match for {name} subject version {stamp} in \
                     REQUIRE_FS_MATCH"
                ),
            );
        }
    }
    tee_line(sh, lf, "  Options are:");
    for ver in list {
        tee_line(sh, lf, &format!("   {ver} {}", v.current));
    }
    false
}

fn check(sh: &mut Sh, args: &[String], c: &Call) -> Flow {
    // check_params
    let Some(answer) = &c.out else {
        sh.say("ERROR: must spec out file");
        return Err(1);
    };
    if let Some(s) = &c.subject {
        let d = sh.var_or_stop("SUBJECTS_DIR")?;
        if !sh.exists(&format!("{d}/{s}")) {
            sh.say(&format!("ERROR: cannot find {s}"));
            return Err(1);
        }
    }
    sh.rm_f(answer);

    let lf = Log {
        name: c.log.clone().unwrap_or_else(|| "/dev/null".to_owned()),
        fixed: None,
    };
    if lf.name != "/dev/null" {
        sh.rm_f(&lf.name);
    }
    sh.append_say(&lf, "Log file for fs-check-version")?;
    let date = sh.date();
    tee_line(sh, &lf, &date);
    tee_line(sh, &lf, "");
    let subjects = sh.var_or_stop("SUBJECTS_DIR")?;
    tee_line(sh, &lf, &format!("setenv SUBJECTS_DIR {subjects}"));
    let pwd = sh.pwd();
    tee_line(sh, &lf, &format!("cd {pwd}"));
    let home = sh.var_or_stop("FREESURFER_HOME")?;
    let mut line = vec![format!("{home}/bin/{NAME}")];
    line.extend_from_slice(args);
    sh.tee_echo(&lf, &line);
    tee_line(sh, &lf, "");
    let stamp_file = format!("{home}/build-stamp.txt");
    let (_, text) = sh.cat(&stamp_file);
    sh.tee(&lf, &text);
    tee_line(sh, &lf, "$Id$");
    let uname = sh.uname_a();
    tee_line(sh, &lf, &uname);
    tee_line(sh, &lf, &format!("pid {}", std::process::id()));
    if let Some(j) = sh.var("PBS_JOBID") {
        sh.append_say(&lf, &format!("pbsjob {j}"))?;
    }
    if let Some(j) = sh.var("SLURM_JOB_ID") {
        sh.append_say(&lf, &format!("SLURM_JOB_ID {j}"))?;
    }

    let current = words_of(sh, &stamp_file).join(" ");
    tee_line(sh, &lf, &format!("Current FS Version {current}"));
    let mut v = Versions {
        current,
        subject: None,
    };
    if let Some(s) = &c.subject {
        sh.mkdir_p(&format!("{subjects}/{s}/scripts"));
        let file = format!("{subjects}/{s}/scripts/build-stamp.txt");
        if sh.exists(&file) {
            sh.say(&format!("bstampfile exists {file}"));
        } else {
            sh.say(&format!(
                "Subject does not have a bstampfile, copying {stamp_file}"
            ));
            crate::common::cp(sh, &stamp_file, &file);
        }
        let stamp = words_of(sh, &file).join(" ");
        sh.say(&format!("Subject FS Version: {stamp}"));
        v.subject = Some((s.clone(), stamp));
    }

    let Some(ok) = decide(sh, &lf, &subjects, &v) else {
        return no_rule(sh, &lf, args, c, &subjects);
    };
    crate::common::write_file(sh, answer, if ok { "1\n" } else { "0\n" })?;
    tee_line(
        sh,
        &lf,
        &format!("#@#% fs-check-version match = {}", u8::from(ok)),
    );
    tee_line(sh, &lf, "fs-check-version Done");
    Ok(())
}

/// `REQUIRE_FS_MATCH` set to `NotSet`, the script's own word for a variable that is not set, and no
/// list: no rule applies.
fn no_rule(sh: &mut Sh, lf: &Log, args: &[String], c: &Call, subjects: &str) -> Flow {
    let date = sh.date();
    tee_line(sh, lf, &date);
    tee_line(sh, lf, "ERROR: fs-check-version should never get here");
    let home = sh.var_or_stop("FREESURFER_HOME")?;
    let subject = match &c.subject {
        Some(s) => format!("subject {s}"),
        None => "subject not specified".to_owned(),
    };
    for l in [
        format!("FREESURFER_HOME {home}"),
        format!("SUBJECTS_DIR {subjects}"),
        format!("  fs-check-verion {}", args.join(" ")),
        format!("  {subject}"),
        "  REQ = NotSet".to_owned(),
        format!("  fsav {subjects}/fs-allowed-versions.txt"),
        "  fsav does not exist".to_owned(),
    ] {
        tee_line(sh, lf, &l);
    }
    Err(1)
}

/// The rule (module documentation), with its messages; `None` where no rule applies.
fn decide(sh: &mut Sh, lf: &Log, subjects: &str, v: &Versions) -> Option<bool> {
    let list_file = format!("{subjects}/fs-allowed-versions.txt");
    let listed = sh.exists(&list_file);
    let req = sh.var("REQUIRE_FS_MATCH");
    let free = match (req.as_deref(), &v.subject) {
        (None, _) if !listed => Some("REQ=UnSet and FsVerFile=NotThere"),
        (Some("0"), _) => Some("REQ=0"),
        (Some("1"), None) => Some("REQ=1 but Subject=UnSpec"),
        (Some("2"), None) if !listed => Some("REQ=2 and fsav=NotThere and Subject=UnSpec"),
        _ => None,
    };
    if let Some(why) = free {
        tee_line(sh, lf, &format!("No constraints on version because {why}"));
        return Some(true);
    }
    Some(match req.as_deref() {
        Some("NotSet") if !listed => return None,
        Some("1") => same(sh, lf, v),
        Some("2") if !listed => same(sh, lf, v),
        None | Some("2" | "NotSet") => {
            let list = words_of(sh, &list_file);
            let mut line = vec!["FSAV".to_owned()];
            line.extend_from_slice(&list);
            tee_line(sh, lf, &line.join(" "));
            in_list(sh, lf, v, &list, "fsav")
        }
        Some(r) => {
            let list: Vec<String> = r
                .split([':', ' ', '\t'])
                .filter(|w| !w.is_empty())
                .map(str::to_owned)
                .collect();
            in_list(sh, lf, v, &list, "REQUIRE_FS_MATCH")
        }
    })
}

/// Whether the subject's version is this one's.
fn same(sh: &mut Sh, lf: &Log, v: &Versions) -> bool {
    let ok = v.subject.as_ref().is_some_and(|(_, s)| *s == v.current);
    tee_line(
        sh,
        lf,
        if ok {
            "Current FreeSurfer build stamp matches that in subject"
        } else {
            "ERROR: subject and FreeSurfer build stamps do not match and a match is required"
        },
    );
    ok
}

/// `--test`: the script's own cases, each a call of the script in a temporary subjects folder.
fn self_test(sh: &mut Sh, debug: bool) -> Flow {
    let home = sh.var_or_stop("FREESURFER_HOME")?;
    let stamp = words_of(sh, &format!("{home}/build-stamp.txt")).join(" ");
    let dir = sh.pwd();
    let env = sh.env.clone();
    let answer = make_temp_file(
        &mut sh.g,
        &env,
        Some(std::path::Path::new(&dir)),
        &mut *sh.err,
        "",
    )
    .map_err(|e| e.status())?;
    let tmp = crate::common::tmp_dir(sh);
    let subjects = format!("{tmp}/fs-check-version-test-{}", std::process::id());
    sh.env.set("SUBJECTS_DIR", &subjects);
    sh.mkdir_p(&subjects);
    let list = format!("{subjects}/fs-allowed-versions.txt");
    for subject in [
        "nosubject",
        "mysubject",
        "mysubject-match",
        "mysubject-nomatch",
    ] {
        let nomatch = subject == "mysubject-nomatch";
        for req in 0..9 {
            sh.rm_rf(&format!("{subjects}/{subject}"));
            sh.rm_f(&list);
            raw(
                sh,
                &format!("\n\n\ns = {subject} REQ = {req} ===================================\n"),
            );
            let mut listed = None;
            let (value, expected) = match req {
                0 => (Some("0".to_owned()), true),
                1 | 2 => (Some(req.to_string()), !nomatch),
                3 => (None, true),
                4 => (Some(stamp.clone()), !nomatch),
                5 => (Some("ver-nomatch".to_owned()), false),
                6 => {
                    listed = Some(stamp.as_str());
                    (None, !nomatch)
                }
                7 => {
                    listed = Some("ver-nomatch");
                    (None, false)
                }
                _ => {
                    listed = Some("ver-nomatch");
                    (Some(format!("{stamp}:ver-nomatch")), true)
                }
            };
            match value {
                Some(v) => sh.env.set("REQUIRE_FS_MATCH", v),
                None => sh.env.remove("REQUIRE_FS_MATCH"),
            }
            if let Some(l) = listed {
                crate::common::write_file(sh, &list, &format!("{l}\n"))?;
            }
            sh.rm_f(&answer);
            let mut call = vec!["--o".to_owned(), answer.clone()];
            if subject != "nosubject" {
                let scripts = format!("{subjects}/{subject}/scripts");
                sh.mkdir_p(&scripts);
                let file = format!("{scripts}/build-stamp.txt");
                if subject == "mysubject-match" {
                    crate::common::write_file(sh, &file, &format!("{stamp}\n"))?;
                }
                if nomatch {
                    crate::common::write_file(sh, &file, "ver-nomatch\n")?;
                }
                call.extend(["--s".to_owned(), subject.to_owned()]);
            }
            if debug {
                call.push("--debug".to_owned());
            }
            let kept = sh.env.clone();
            let done = main(sh, &call);
            sh.env = kept;
            done?;
            let got = words_of(sh, &answer).join(" ") == "1";
            if got != expected {
                raw(
                    sh,
                    &format!(
                        "\n\n\nTEST ERROR: s = {subject} REQ = {req} m={} mexp={}\nsetenv \
                         SUBJECTS_DIR {subjects}\nfs-check-version {}\n\n\n\n",
                        u8::from(got),
                        u8::from(expected),
                        call.join(" ")
                    ),
                );
                return Err(1);
            }
        }
    }
    raw(sh, "Found 0 errors\n");
    sh.rm_rf(&subjects);
    sh.rm_f(&answer);
    Ok(())
}
