// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! FSL's programs for FreeSurfer's scripts. FreeSurfer ships copies of some (`flirt.fsl`, `fslorient.fsl`: programs;
//! `bet.fsl`, `fslswapdim.fsl`: scripts that start others in the user's `$FSLDIR/bin`) under FSL's licence; larmorx-freesurfer
//! holds none of them and never links one: each is a program of its own, looked for by default as
//!
//! 1. FreeSurfer's copy in `PATH` (`flirt.fsl`; the two scripts only where `FSLDIR` is set),
//! 2. the user's own FSL (`flirt` in `$FSLDIR/bin`, then in `PATH`),
//! 3. larmorx's replica (`larmorx-nc fsl flirt`: `LARMORX_NC_BIN`, else beside this program, else in `PATH`),
//! 4. larmorx's clean room (`larmorx fsl flirt`: `LARMORX_BIN`, else beside this program, else in `PATH`),
//!
//! with `reproduce` by the name the script says, in `PATH`, and nothing else. The schedules of the search are FSL's files too:
//! FreeSurfer's copies, else the user's FSL's.
//!
//! FS-2236: without the user's FSL `bet.fsl` does nothing and reports success (`fslregister --betmov` goes on with the whole
//! head), and `--betref` asks for `bet` by a name FreeSurfer does not ship.

use larmorx_core::defects::FS_2236;
use larmorx_freesurfer_volumes::script::Sh;

use crate::bbregister::main::which;

/// The programs a script may ask for, by their names in FSL: whether FreeSurfer's copy starts others of the user's FSL,
/// whether larmorx has it.
const TOOLS: [(&str, bool, bool); 4] = [
    ("flirt", false, true),
    ("bet", true, true),
    ("fslorient", false, false),
    ("fslswapdim", true, false),
];

/// A larmorx program: the one its variable names, else the one beside this program, else the first in `PATH`.
fn larmorx(sh: &mut Sh, variable: &str, name: &str) -> Option<String> {
    if let Some(p) = sh.var(variable).filter(|p| !p.is_empty()) {
        return Some(p);
    }
    let beside = std::env::current_exe().ok().and_then(|here| {
        let p = here
            .parent()?
            .join(format!("{name}{}", std::env::consts::EXE_SUFFIX));
        p.is_file().then(|| p.to_string_lossy().into_owned())
    });
    beside.or_else(|| which(sh, name))
}

/// Where a program of FSL's was found.
pub enum Found {
    /// The program, and the words it takes before the original's arguments.
    At(String, Vec<String>),
    /// By the name the script says, in `PATH` (`reproduce`; a name that is none of FSL's).
    ByName,
    /// Nowhere (FreeSurfer's `bet.fsl` alone, which does nothing without FSL, counts for nothing: FS-2236).
    Nowhere,
}

/// The program for `prog` (`flirt.fsl`, `bet`, ...).
pub fn program(sh: &mut Sh, prog: &str) -> Found {
    let base = prog.strip_suffix(".fsl").unwrap_or(prog);
    let Some(&(tool, needs, ours)) = TOOLS.iter().find(|t| t.0 == base) else {
        return Found::ByName;
    };
    if sh.reproduce() {
        return Found::ByName;
    }
    let fsl = sh.var("FSLDIR").is_some_and(|d| !d.is_empty());
    if tool == "bet" && (!fsl || prog == tool) {
        let what = if fsl {
            "asked for by a name FreeSurfer does not ship"
        } else {
            "FreeSurfer's copy does nothing without FSL (FSLDIR)"
        };
        sh.notice(&FS_2236, format!("{prog}: {what}"));
    }
    if (fsl || !needs)
        && let Some(p) = which(sh, &format!("{tool}.fsl"))
    {
        return Found::At(p, Vec::new());
    }
    let home = sh
        .var("FSLDIR")
        .filter(|d| !d.is_empty())
        .map(|d| format!("{d}/bin/{tool}{}", std::env::consts::EXE_SUFFIX))
        .filter(|p| sh.path(p).is_file());
    if let Some(p) = home.or_else(|| which(sh, tool)) {
        return Found::At(p, Vec::new());
    }
    if !ours {
        return Found::ByName;
    }
    for (variable, name) in [("LARMORX_NC_BIN", "larmorx-nc"), ("LARMORX_BIN", "larmorx")] {
        if let Some(p) = larmorx(sh, variable, name) {
            return Found::At(p, vec!["fsl".to_owned(), tool.to_owned()]);
        }
    }
    Found::Nowhere
}

/// A schedule file of FSL's: FreeSurfer's copy (`$FREESURFER_HOME/bin/<copy>`), else by default the one of the user's FSL
/// (`$FSLDIR/etc/flirtsch/<own>`) when it has one.
pub fn schedule(sh: &Sh, home: Option<&str>, copy: &str, own: Option<&str>) -> Option<String> {
    let first = home.map(|h| format!("{h}/bin/{copy}"));
    if let Some(p) = first.filter(|p| sh.exists(p)) {
        return Some(p);
    }
    if sh.reproduce() {
        return None;
    }
    let dir = sh.var("FSLDIR").filter(|d| !d.is_empty())?;
    own.map(|o| format!("{dir}/etc/flirtsch/{o}"))
        .filter(|p| sh.exists(p))
}
