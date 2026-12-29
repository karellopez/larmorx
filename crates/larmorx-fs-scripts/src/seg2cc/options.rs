// SPDX-License-Identifier: Apache-2.0
//! The command line (`specs/seg2cc.md` §3).

use larmorx_core::defects::{FS_1275, FS_2511};
use larmorx_fs_core::{Process, Stop, system};

use crate::experts::{DOUBLED, Experts};
use crate::frame::{LogName, line, refuse, there, undefined, unrecognized, untraced, value};
use crate::shell::{whole, why};

pub(super) struct Options {
    pub subject: Option<Vec<u8>>,
    /// The segmentation with the callosum, that without it, the intensities: names of the subject's volumes.
    pub made: Vec<u8>,
    pub given: Vec<u8>,
    pub norm: Vec<u8>,
    /// `--ctab`: a whole name, as it is read from the subject's folder.
    pub table: Option<Vec<u8>>,
    /// `mri_cc`'s options for a head of one hemisphere.
    pub left: bool,
    pub right: bool,
    pub log: LogName,
    pub force: bool,
    pub temporary: Option<Vec<u8>>,
    pub cleanup: bool,
}

pub(super) fn parse(p: &mut Process, args: &[Vec<u8>]) -> Result<Options, Stop> {
    let mut o = Options {
        subject: None,
        made: b"aseg.auto".to_vec(),
        given: b"aseg.auto_noCCseg".to_vec(),
        norm: b"norm".to_vec(),
        table: None,
        left: false,
        right: false,
        log: LogName::Own,
        force: false,
        temporary: None,
        cleanup: true,
    };
    let mut rest = args.iter();
    while let Some(flag) = rest.next() {
        match &flag[..] {
            b"--s" => o.subject = Some(value(p, flag, &mut rest)?),
            b"--cc" => o.made = value(p, flag, &mut rest)?,
            b"--nocc" => o.given = value(p, flag, &mut rest)?,
            b"--n" => o.norm = value(p, flag, &mut rest)?,
            // (only the second path uses it)
            b"--ctab" => o.table = Some(from_here(value(p, flag, &mut rest)?)),
            b"--threads" => {
                value(p, flag, &mut rest)?;
            }
            b"--expert" => {
                let name = value(p, flag, &mut rest)?;
                expert(p, &name)?;
            }
            b"-lh" | b"-lh-only" | b"--lh-only" => o.left = true,
            b"-rh" | b"-rh-only" | b"--rh-only" => o.right = true,
            b"--log" => o.log = LogName::Given(value(p, flag, &mut rest)?),
            b"--nolog" | b"--no-log" => o.log = LogName::No,
            b"--force-update" => o.force = true,
            b"--no-force-update" => o.force = false,
            b"--tmp" | b"--tmpdir" => {
                o.temporary = Some(value(p, flag, &mut rest)?);
                o.cleanup = false;
            }
            b"--nocleanup" => o.cleanup = false,
            b"--cleanup" => o.cleanup = true,
            b"--debug" => untraced(p, "seg2cc"),
            _ => return Err(unrecognized(p, flag, args)),
        }
    }
    Ok(o)
}

/// A name with the folder the script starts in.
fn from_here(name: Vec<u8>) -> Vec<u8> {
    if whole(&name) {
        return name;
    }
    let here = system::working_directory().unwrap_or_default();
    [&here[..], b"/", &name].concat()
}

/// `--expert`: its file is looked at and used by nothing; FreeSurfer's script ends in any case (FS-1275).
fn expert(p: &mut Process, name: &[u8]) -> Result<(), Stop> {
    let reproduce = p.mode().reproduce();
    let problem = if there(name) {
        match Experts::read(name) {
            Ok(found) => found.doubled(p).then(|| [DOUBLED, name].concat()),
            Err(e) if reproduce => {
                let grep = [b"grep: ", name, b": ", why(&e).as_bytes(), b"\n"].concat();
                p.put_err(&[&grep[..], &grep].concat());
                None
            }
            Err(e) => {
                p.note(&FS_2511, "an error, status 1");
                let why = why(&e);
                let text = [b"ERROR: cannot read ", name, b": ", why.as_bytes()].concat();
                return Err(refuse(p, &[&text]));
            }
        }
    } else {
        Some([b"ERROR: cannot find ", name].concat())
    };
    if let Some(text) = &problem {
        line(p, &[text]);
    }
    if reproduce {
        p.note(&FS_1275, "FreeSurfer's end");
        let name = ["XOptsFiles", "cmd"][usize::from(problem.is_some())];
        return Err(undefined(p, name));
    }
    let told = [
        "the work without the file, which nothing uses",
        "its message alone",
    ];
    p.note(&FS_1275, told[usize::from(problem.is_some())]);
    match problem {
        Some(_) => Err(Stop::Exit(1)),
        None => Ok(()),
    }
}
