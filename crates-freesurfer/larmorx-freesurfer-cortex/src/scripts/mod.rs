// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! Wave 3.5's tcsh scripts, on the shell model of `larmorx-freesurfer-volumes` (`script.rs`, `csh.rs`):
//! `fsr-getxopts` (queue item 3.5-35), `mri_mergelabels` (3.5-30), `vertexvol` (3.5-32).
//!
//! What they share: the programs they run, in this process ([`run`], [`run_piped`]), and the first
//! lines of each (`sources.csh`).
//!
//! FreeSurfer's defects the scripts share with `seg2cc`, `mergeseg` and `fscalc`: FS-1274 (`-help` and
//! `-version` inside an argument), FS-1277 (names read again as shell words; not reproduced: a notice),
//! FS-1278 (lines through tcsh's `echo`).

use std::path::PathBuf;

use larmorx_freesurfer_core::run::{Program, Settings};
use larmorx_freesurfer_volumes::script::{Flow, Sh};

pub mod fsr_getxopts;
pub mod mri_mergelabels;
pub mod vertexvol;

/// The programs a script runs by name: this crate's, the volume programs, the topology crate's.
fn tables() -> [&'static [Program]; 3] {
    [
        crate::PROGRAMS,
        larmorx_freesurfer_volumes::PROGRAMS,
        larmorx_freesurfer_topology::PROGRAMS,
    ]
}

/// `prog args`: a program run by name with the script's own streams; its status (tcsh's `<name>:
/// Command not found.` and 1 for a name that is none of the ported programs).
pub fn run(sh: &mut Sh, prog: &str, args: &[String]) -> u8 {
    let mut env = sh.env.clone();
    env.set("PWD", sh.cwd.as_os_str());
    let settings = Settings {
        threads: sh.threads,
        mode: sh.g.notices.mode(),
        env,
        dir: Some(PathBuf::from(sh.pwd())),
    };
    let found = tables()
        .into_iter()
        .flatten()
        .find(|p| p.name == prog)
        .map(|p| p.run);
    let status = match found {
        Some(f) => f(args, &settings, &mut *sh.out, &mut *sh.err),
        None => {
            return sh
                .stop::<()>(&format!("{prog}: Command not found."))
                .err()
                .unwrap_or(1);
        }
    };
    let _ = sh.out.flush();
    let _ = sh.err.flush();
    status
}

/// `prog args |& ...`: [`Sh::run_merged_in`] with the same programs.
pub fn run_piped(sh: &mut Sh, prog: &str, args: &[String]) -> (u8, Vec<u8>) {
    let t = tables();
    sh.run_merged_in(&t, prog, args)
}

/// `source $FREESURFER_HOME/sources.csh` (nothing of it matters on Linux): the installation's folder,
/// or tcsh's message and the end of the script.
pub fn sources(sh: &mut Sh) -> Flow<String> {
    let home = sh.var_or_stop("FREESURFER_HOME")?;
    sh.check_name("FREESURFER_HOME", &home);
    let file = format!("{home}/sources.csh");
    if !sh.exists(&file) {
        return sh.stop(&format!("{file}: No such file or directory."));
    }
    Ok(home)
}

/// `set <name> = $argv[1]; shift`: the option's value, or `ERROR: flag <flag> requires one argument`
/// and status 1.
pub fn value(sh: &mut Sh, args: &[String], at: &mut usize, flag: &str) -> Flow<String> {
    match args.get(*at) {
        Some(v) => {
            *at += 1;
            Ok(v.clone())
        }
        None => {
            sh.say(&format!("ERROR: flag {flag} requires one argument"));
            Err(1)
        }
    }
}

/// The words of `text` (`$v` unquoted).
pub fn words(text: &str) -> Vec<String> {
    text.split_whitespace().map(str::to_owned).collect()
}
