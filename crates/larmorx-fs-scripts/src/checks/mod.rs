// SPDX-License-Identifier: Apache-2.0
//! recon-all's small questions (`specs/freesurfer-small-scripts.md` §8, §9, §12, §13): whether a file must be made again, whether a file of options
//! names a program twice, whether this system and this version may be used.

mod version;

use larmorx_core::defects::FS_1806;
use larmorx_fs_core::files::path_of;
use larmorx_fs_core::{Process, Stop};

use crate::experts::{DOUBLED, Experts};
use crate::frame::{Asked, VERSION, asked, line, refuse, there, unrecognized, untraced, value};
use crate::shell::{outdated, why};

pub(crate) use version::program as fs_check_version;

/// The usage and the help of a script that marks its version with `$Id$`, or its version: the status, where that is what it is asked for.
fn idle(p: &mut Process, args: &[Vec<u8>], help: &'static str) -> Option<i32> {
    if args.is_empty() {
        let usage = help.split_once("$Id$").map_or(help, |(usage, _)| usage);
        p.put_out(usage.as_bytes());
        return Some(1);
    }
    match asked(p, args, Asked::Help)? {
        Asked::Help => {
            p.put_out(help.as_bytes());
            Some(1)
        }
        Asked::Version => {
            line(p, &[VERSION]);
            Some(0)
        }
    }
}

/// `UpdateNeeded <target> <source> ...`: 1 where the target must be made, else 0.
pub(crate) fn update_needed(p: &mut Process, argv: &[Vec<u8>]) -> Result<i32, Stop> {
    let [_, target, sources @ ..] = argv else {
        p.put_out(b"UpdateNeeded TargetFile SourceFile <SourceFile2 ...> \n");
        return Ok(1);
    };
    if sources.is_empty() {
        return update_needed(p, &argv[..1]);
    }
    let needed = outdated(target, sources);
    p.put_out(if needed { b"1\n" } else { b"0\n" });
    // (a source that is not there ends the script, unless one before it was newer already)
    let first = |name: &Vec<u8>| outdated(target, std::slice::from_ref(name));
    let failed = path_of(target).exists()
        && sources
            .iter()
            .find(|name| first(name))
            .is_some_and(|name| !path_of(name).exists());
    Ok(i32::from(failed))
}

/// `fsr-checkxopts <file>`: whether a file of expert options names a program twice.
pub(crate) fn fsr_checkxopts(p: &mut Process, argv: &[Vec<u8>]) -> Result<i32, Stop> {
    let Some(name) = argv.get(1) else {
        return Ok(0);
    };
    if !there(name) {
        return Err(refuse(p, &[b"ERROR: cannot find ", name]));
    }
    match Experts::read(name) {
        Ok(found) if found.doubled(p) => Err(refuse(p, &[DOUBLED, name])),
        Ok(_) => Ok(0),
        Err(e) => {
            let grep = [b"grep: ", &name[..], b": ", why(&e).as_bytes(), b"\n"].concat();
            p.put_err(&[&grep[..], &grep].concat());
            Ok(0)
        }
    }
}

/// The file that names a Linux system.
const SYSTEM: &str = "/etc/os-release";

/// This system's name as the script makes it: without quotes and round brackets, a dash for a blank.
fn system_name(p: &mut Process) -> Vec<u8> {
    let text = match std::fs::read(SYSTEM) {
        Ok(text) => text,
        Err(e) => {
            p.put_err(format!("grep: {SYSTEM}: {}\n", why(&e)).as_bytes());
            return Vec::new();
        }
    };
    let mut lines = text.split(|&c| c == b'\n');
    let named = lines.find_map(|l| l.strip_prefix(b"PRETTY_NAME="));
    let kept = named.unwrap_or_default().iter();
    kept.filter(|c| !b"\"()".contains(c))
        .map(|&c| if c == b' ' { b'-' } else { c })
        .collect()
}

/// `fs-check-os`: status 0 where this system may be used.
pub(crate) fn fs_check_os(p: &mut Process, argv: &[Vec<u8>]) -> Result<i32, Stop> {
    let args = argv.get(1..).unwrap_or_default();
    if let Some(status) = idle(p, args, include_str!("system.txt")) {
        return Ok(status);
    }
    let (mut check, mut told) = (None, false);
    let mut rest = args.iter();
    while let Some(flag) = rest.next() {
        match &flag[..] {
            b"--check" => check = Some(b"1".to_vec()),
            b"--no-check" => check = Some(b"0".to_vec()),
            b"--get" => {
                let name = system_name(p);
                line(p, &[&name]);
                return Ok(0);
            }
            b"--v" => told = true,
            b"--sd" => {
                let folder = value(p, flag, &mut rest)?;
                p.env.set(b"SUBJECTS_DIR", &folder);
            }
            b"--debug" => untraced(p, "fs-check-os"),
            _ => return Err(unrecognized(p, flag, args)),
        }
    }
    let check = check.or_else(|| p.env.get("FS_CHECK_OS").map(<[u8]>::to_vec));
    if check.is_none() {
        let reproduce = p.mode().reproduce();
        let what = ["the check", "FreeSurfer's end"];
        p.note(&FS_1806, what[usize::from(reproduce)]);
        if reproduce {
            p.put_err(b"setenv: Too many arguments.\n");
            return Ok(1);
        }
    }
    let Some(subjects) = p.env.get("SUBJECTS_DIR").map(<[u8]>::to_vec) else {
        return Err(refuse(p, &[b"ERROR: SUBJETS_DIR not defined"]));
    };
    let say = |p: &mut Process, parts: &[&[u8]]| {
        if told {
            line(p, &[&parts.concat()]);
        }
    };
    if check.as_deref() == Some(b"0") {
        say(p, &[b"Exiting with 0 because FS_CHECK_OS is 0"]);
        return Ok(0);
    }
    let list = [&subjects[..], b"/fs-allowed-os.txt"].concat();
    let Ok(allowed) = std::fs::read(path_of(&list)) else {
        say(p, &[b"Exiting with 0 because ", &list, b" does not exist"]);
        return Ok(0);
    };
    let name = system_name(p);
    say(p, &[b"Current OS is ", &name]);
    say(p, &[b"Allowable OSs are:"]);
    if told {
        p.put_out(&allowed);
    }
    let mut words = allowed.split(u8::is_ascii_whitespace);
    if !name.is_empty() && words.any(|w| w == name) {
        say(p, &[b"Exiting with 0 because found a match to ", &name]);
        return Ok(0);
    }
    say(
        p,
        &[b"Exiting with 1 because could not find a match to ", &name],
    );
    Ok(1)
}
