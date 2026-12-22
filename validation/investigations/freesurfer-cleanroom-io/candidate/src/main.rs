// SPDX-License-Identifier: Apache-2.0
//! The candidate of `specs/freesurfer-io.md` §9: larmorx's clean room of FreeSurfer's file
//! helpers (`larmorx-fs-core`'s `io` and `labels`, parts 1 to 9 and 13 to 15) behind the commands and print forms of the
//! black-box probe `fs_io_probe` (`validation/investigations/freesurfer-io-probe/README.md`),
//! so that `compare.py compare` runs both under the same commands.
//!
//! `fs-io-candidate batch <file>`: every line of the file read first; the probe's fixture made in
//! the folder `fx` of the working folder (an old one removed first) and entered; one result line
//! per line of the file, as the probe prints it (`<result> | x<standard output> x<standard
//! error>`), each line on a process state of its own, `LARMORX_UPSTREAM_DEFECTS` the mode, the
//! notices of the defects a line met added to its standard error (`upstream defect ...`); the
//! fixture removed after the last line (its unreadable file and read-only folder included).
//!
//! The commands are the crate's own test module `crates/larmorx-fs-core/tests/io_cmd/`, which the
//! golden cases run too. The fixture needs a Unix system (its modes and symbolic links).

#[path = "../../../../../crates/larmorx-fs-core/tests/io_cmd/mod.rs"]
mod io_cmd;
mod timing;

use std::io::Write;
use std::process::ExitCode;

use larmorx_core::defects::UpstreamDefects;
use larmorx_fs_core::Environment;

#[cfg(unix)]
fn set_mode(path: &str, mode: u32) {
    use std::os::unix::fs::PermissionsExt;
    let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode));
}

/// The fixture folder removed, its read-only folder made writable first.
#[cfg(unix)]
fn remove_fixture() {
    set_mode("fx/ro", 0o700);
    let _ = std::fs::remove_dir_all("fx");
}

/// The probe's fixture (README.md, "The fixture"): `f`, `d/i`, `nr` (unreadable), `ro` (read-only,
/// holding `ro/x`), `ln` -> `f`, `dln` -> `d`, `bad` -> `nowhere`; the folder `fx` entered.
#[cfg(unix)]
fn make_fixture() -> std::io::Result<()> {
    use std::os::unix::fs::DirBuilderExt;
    remove_fixture();
    std::fs::DirBuilder::new().mode(0o700).create("fx")?;
    std::env::set_current_dir("fx")?;
    std::fs::write("f", b"0123456789abcdef")?;
    std::fs::DirBuilder::new().mode(0o700).create("d")?;
    std::fs::write("d/i", b"i")?;
    std::fs::write("nr", b"nr")?;
    set_mode("nr", 0);
    std::fs::DirBuilder::new().mode(0o700).create("ro")?;
    std::fs::write("ro/x", b"x")?;
    set_mode("ro", 0o500);
    std::os::unix::fs::symlink("f", "ln")?;
    std::os::unix::fs::symlink("d", "dln")?;
    std::os::unix::fs::symlink("nowhere", "bad")?;
    Ok(())
}

#[cfg(unix)]
fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).is_some_and(|a| a == "time") {
        return timing::run(&args[2..]);
    }
    if args.len() != 3 || args[1] != "batch" {
        eprintln!("usage: fs-io-candidate batch <file>");
        return ExitCode::from(2);
    }
    let mode = UpstreamDefects::from_env().unwrap_or_default();
    let text = match std::fs::read(&args[2]) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("candidate: cannot open {}: {e}", args[2]);
            return ExitCode::from(2);
        }
    };
    let env = Environment::from_process();
    let mut lines: Vec<&[u8]> = text.split(|&b| b == b'\n').collect();
    if text.ends_with(b"\n") {
        lines.pop();
    }
    if let Err(e) = make_fixture() {
        eprintln!("candidate: cannot make the fixture: {e}");
        return ExitCode::from(2);
    }
    let mut out = std::io::BufWriter::new(std::io::stdout());
    for line in lines {
        let toks: Vec<String> = line
            .split(|&b| b == b' ' || b == b'\t')
            .filter(|t| !t.is_empty())
            .map(|t| String::from_utf8_lossy(t).into_owned())
            .collect();
        if toks.is_empty() {
            let _ = writeln!(out);
            continue;
        }
        let _ = writeln!(out, "{}", io_cmd::run_line(&toks, mode, &env));
    }
    let _ = out.flush();
    if std::env::set_current_dir("..").is_ok() {
        remove_fixture();
    }
    ExitCode::SUCCESS
}

#[cfg(not(unix))]
fn main() -> ExitCode {
    eprintln!("fs-io-candidate: the probe's fixture needs a Unix system");
    ExitCode::from(2)
}
