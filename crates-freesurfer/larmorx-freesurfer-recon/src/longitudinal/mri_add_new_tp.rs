// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mri_add_new_tp <base> <time point>` (`scripts/mri_add_new_tp`, 261 lines of tcsh): a time point added to a base
//! that is already made, which stays as it is: the time point's `norm.mgz` registered to the base's
//! (`mri_robust_register`; a base made with `-base-affine`: the brains, the whole heads affinely, the brains again),
//! the median of all time points with the new one for comparison (`norm.with_<time point>.mgz`, and in `.ssd.txt` its
//! summed squared difference to the base's), its name added to `base-tps`, the transform's inverse.
//!
//! FS-2083: the base's `norm.mgz` is never looked for (the time point's is, twice). FS-2201: names ending with `/`.
//! FS-2202: the name goes into `base-tps` before the last step.

use std::io::Write;

use larmorx_core::defects::{FS_2083, FS_2201, FS_2202};
use larmorx_freesurfer_core::pathsep;
use larmorx_freesurfer_core::run::Settings;
use larmorx_freesurfer_volumes::script::{Flow, Sh, reason};

use super::words;
use crate::common::{raw, run_script, words_of, write_file};
use crate::runner;

/// The script's name.
pub const NAME: &str = "mri_add_new_tp";
const USAGE: &str = include_str!("mri_add_new_tp.usage.txt");

/// `mri_add_new_tp`'s entry point.
pub fn run(args: &[String], settings: &Settings, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    run_script(NAME, args, settings, out, err, main)
}

fn main(sh: &mut Sh, args: &[String]) -> Flow {
    let [base, tp, ..] = args else {
        raw(sh, USAGE);
        return Err(1);
    };
    for v in ["FREESURFER_HOME", "SUBJECTS_DIR"] {
        // (by default FreeSurfer's folder is not asked for: FS-2023)
        if sh.var(v).is_none() && (v == "SUBJECTS_DIR" || sh.reproduce()) {
            raw(
                sh,
                &format!(
                    "\nERROR: environment variable {v} not set\n  \
                     this can be done by setting it in the shell before executing\n\n"
                ),
            );
            return Err(1);
        }
    }
    for a in &args[..2] {
        sh.check_name("the argument", a);
    }
    let sd = sh.var("SUBJECTS_DIR").unwrap_or_default();
    sh.check_name("SUBJECTS_DIR", &sd);
    if !sh.exists(&sd) {
        return error(sh, &format!("SUBJECTS_DIR {sd} does not exist."));
    }
    sh.say(&format!("INFO: SUBJECTS_DIR is {sd}"));
    let (base, tp) = (&plain(sh, base), &plain(sh, tp));
    let (base_dir, tp_dir) = (format!("{sd}/{base}"), format!("{sd}/{tp}"));
    if !sh.exists(&base_dir) {
        return error(sh, &format!("cannot find {base_dir}"));
    }
    if !sh.exists(&tp_dir) {
        return error(
            sh,
            &format!(
                "cannot find {tp_dir}\n     Make sure, this time point is processed with recon-all\n     \
                 cross sectionally before adding it to the base/template."
            ),
        );
    }
    let list = format!("{base_dir}/base-tps");
    let points = words_of(sh, &list);
    let Some(first) = points.first() else {
        return sh.stop("BaseSubjsList: Subscript out of range.");
    };
    let transforms = format!("{base_dir}/mri/transforms");
    let affine = sh.exists(&format!("{transforms}/{first}_to_{base}_affine.lta"));
    if affine {
        sh.say("INFO: Affine Base ");
    }
    let (new, own) = (
        format!("{tp_dir}/mri/norm.mgz"),
        format!("{base_dir}/mri/norm.mgz"),
    );
    if !sh.exists(&new) {
        return error(sh, &format!("cannot find {new}"));
    }
    if !sh.exists(&own) {
        if sh.reproduce() {
            sh.notice(
                &FS_2083,
                "mri_add_new_tp: the base has no norm.mgz: goes on, as in FreeSurfer",
            );
        } else {
            sh.notice(
                &FS_2083,
                "mri_add_new_tp: the base has no norm.mgz: stops (FreeSurfer's script goes on to its first program)",
            );
            return error(sh, &format!("cannot find {own}"));
        }
    }
    if points.contains(tp) {
        return error(sh, &format!("{tp} already contained in base {base}"));
    }
    let with = format!("{base_dir}/mri/norm.with_{tp}");
    let to = |end: &str| format!("{transforms}/{tp}_to_{base}{end}.lta");
    let register = |mov: &str, dst: &str, lta: &str, from: Option<&str>| {
        let mut cmd = words("mri_robust_register --mov");
        cmd.extend([mov.to_owned(), "--dst".to_owned(), dst.to_owned()]);
        cmd.extend(words("--sat 4.685 --lta"));
        cmd.push(lta.to_owned());
        if let Some(f) = from {
            cmd.extend(["--ixform".to_owned(), f.to_owned()]);
        }
        cmd
    };
    let failed = "error running mri_robust_register";
    if affine {
        step(sh, &register(&new, &own, &to("_norm"), None), failed)?;
        let heads = [&tp_dir, &base_dir].map(|d| format!("{d}/mri/T1.mgz"));
        let mut cmd = register(&heads[0], &heads[1], &to("_affine"), Some(&to("_norm")));
        cmd.push("--affine".to_owned());
        step(sh, &cmd, &format!("{failed} --affine"))?;
        let cmd = register(&new, &own, &to(""), Some(&to("_affine")));
        step(sh, &cmd, &format!("{failed} fine tune"))?;
    } else {
        step(sh, &register(&new, &own, &to(""), None), failed)?;
    }
    let mut volumes = Vec::new();
    let mut ltas = Vec::new();
    for p in &points {
        let v = format!("{sd}/{p}/mri/norm.mgz");
        if !sh.exists(&v) {
            return error(sh, &format!("cannot find {v}"));
        }
        volumes.push(v);
        ltas.push(format!("{transforms}/{p}_to_{base}.lta"));
    }
    let mean = format!("{with}.mgz");
    let mut cmd = words("mri_robust_template --mov");
    cmd.extend(volumes);
    cmd.extend([new, "--template".to_owned(), mean.clone()]);
    cmd.push("--ixforms".to_owned());
    cmd.extend(ltas);
    cmd.extend([to(""), "--noit".to_owned()]);
    step(sh, &cmd, "error running mri_robust_template")?;
    let mut cmd = words("mri_diff --pix-only --ssd");
    cmd.extend([own, mean]);
    shown(sh, &cmd);
    // (its status is not 0 where the images differ)
    let mut printed = Vec::new();
    runner::captured(sh, &cmd[0], &cmd[1..], &mut printed);
    let printed = String::from_utf8_lossy(&printed).into_owned();
    let difference: Vec<&str> = printed
        .lines()
        .filter(|l| l.contains("sum of squared differences"))
        .filter_map(|l| l.split_whitespace().next())
        .collect();
    let difference = difference.join(" ");
    write_file(sh, &format!("{with}.ssd.txt"), &format!("{difference}\n"))?;
    sh.say(&format!(
        "Sum of squared differences to previous norm.mgz: {difference} "
    ));
    let reproduce = sh.reproduce();
    if reproduce {
        add(sh, &list, tp)?;
    }
    let back = format!("{transforms}/{base}_to_{tp}.lta");
    let cmd = ["-invert1", &to(""), "identity.nofile", &back].map(str::to_owned);
    if runner::straight(sh, "mri_concatenate_lta", &cmd) != 0 {
        sh.notice(
            &FS_2202,
            if reproduce {
                format!("mri_add_new_tp: {tp} stays in base-tps after the failure, as in FreeSurfer: the next try is refused")
            } else {
                format!("mri_add_new_tp: {tp} is not added to base-tps after the failure (FreeSurfer's script has added it: the next try is refused)")
            },
        );
        return error(sh, "error running mri_concatenate_lta");
    }
    if !reproduce {
        add(sh, &list, tp)?;
    }
    raw(
        sh,
        &format!(
            "Base patched to include new TP {tp}\nYou only need to rerun new TP long:\n\
             recon-all -long {tp} {base} -all\n\n"
        ),
    );
    Ok(())
}

/// A subject's name without the `/` that ends it.
fn plain(sh: &mut Sh, name: &str) -> String {
    let short = pathsep::trim_end_seps_str(name);
    if short.is_empty() || short.len() == name.len() {
        return name.to_owned();
    }
    if sh.reproduce() {
        sh.notice(
            &FS_2201,
            format!("mri_add_new_tp: {name}: its last / stays in the names made from it, as in FreeSurfer"),
        );
        return name.to_owned();
    }
    sh.notice(
        &FS_2201,
        format!("mri_add_new_tp: {name} taken as {short} (FreeSurfer keeps the last / in the names it makes)"),
    );
    short.to_owned()
}

/// The time point's name at the end of the base's list.
fn add(sh: &mut Sh, list: &str, tp: &String) -> Flow {
    let line = sh.echo_bytes(std::slice::from_ref(tp));
    let added = std::fs::OpenOptions::new()
        .append(true)
        .create(true)
        .open(sh.path(list))
        .and_then(|mut f| f.write_all(&line));
    match added {
        Ok(()) => Ok(()),
        Err(e) => sh.stop(&format!("{list}: {}.", reason(&e))),
    }
}

/// The script's message and its end.
fn error(sh: &mut Sh, text: &str) -> Flow {
    raw(sh, &format!("\nERROR: {text}\n\n"));
    Err(1)
}

/// `echo; echo $cmd; echo`.
fn shown(sh: &mut Sh, cmd: &[String]) {
    sh.say("");
    sh.echo(cmd);
    sh.say("");
}

/// A command, printed and run; the script's end with `failed` when it fails.
fn step(sh: &mut Sh, cmd: &[String], failed: &str) -> Flow {
    shown(sh, cmd);
    if runner::straight(sh, &cmd[0], &cmd[1..]) != 0 {
        return error(sh, failed);
    }
    Ok(())
}
