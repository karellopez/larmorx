// SPDX-License-Identifier: Apache-2.0
//! The command line (`specs/defect2seg.md` §2).

use larmorx_core::defects::{FS_1506, FS_1507};
use larmorx_fs_core::{Process, Stop};

use crate::frame::{LogName, refuse, unrecognized, untraced, value};

/// A hemisphere's files: its surface before the correction, the defects' numbers by vertex, the point set that is made, what is added to a
/// defect's number.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Side {
    pub surface: Vec<u8>,
    pub defects: Vec<u8>,
    pub points: Vec<u8>,
    pub offset: Vec<u8>,
}

#[derive(Default)]
pub(super) struct Options {
    pub out: Option<Vec<u8>>,
    pub template: Option<Vec<u8>>,
    pub left: Option<Side>,
    pub right: Option<Side>,
    pub subject: Option<Vec<u8>>,
    /// The one hemisphere of the subject that is asked for (the last named).
    pub only: Option<&'static str>,
    pub cortex: bool,
    pub subjects: Option<Vec<u8>>,
    pub log: LogName,
    pub temporary: Option<Vec<u8>>,
    /// The temporary folder stays.
    pub kept: bool,
}

pub(super) fn parse(p: &mut Process, args: &[Vec<u8>]) -> Result<Options, Stop> {
    let mut o = Options::default();
    let mut rest = args.iter();
    while let Some(flag) = rest.next() {
        match &flag[..] {
            b"--o" => o.out = Some(value(p, flag, &mut rest)?),
            b"--t" => o.template = Some(value(p, flag, &mut rest)?),
            b"--lh" => o.left = Some(side(p, flag, &mut rest)?),
            b"--rh" => o.right = Some(side(p, flag, &mut rest)?),
            b"--s" | b"--subject" => o.subject = Some(value(p, flag, &mut rest)?),
            b"--lh-only" => o.only = Some("lh"),
            b"--rh-only" => o.only = Some("rh"),
            b"--cortex" => o.cortex = true,
            b"--no-cortex" => o.cortex = false,
            b"--sd" => {
                let folder = value(p, flag, &mut rest)?;
                if p.mode().reproduce() {
                    p.note(&FS_1506, "FreeSurfer's end, status 0");
                    p.put_err(b"setenv: Too many arguments.\n");
                    return Err(Stop::Exit(0));
                }
                p.note(&FS_1506, "the subjects' folder");
                o.subjects = Some(folder);
            }
            b"--log" => o.log = LogName::Given(value(p, flag, &mut rest)?),
            b"--nolog" | b"--no-log" => o.log = LogName::No,
            b"--tmp" | b"--tmpdir" => {
                o.temporary = Some(value(p, flag, &mut rest)?);
                o.kept = true;
            }
            b"--nocleanup" => o.kept = true,
            b"--cleanup" => o.kept = false,
            b"--debug" => untraced(p, "defect2seg"),
            _ => return Err(unrecognized(p, flag, args)),
        }
    }
    Ok(o)
}

/// The four words after `--lh` and `--rh`.
fn side(p: &mut Process, flag: &[u8], rest: &mut std::slice::Iter<Vec<u8>>) -> Result<Side, Stop> {
    if let [surface, defects, points, offset, ..] = rest.as_slice() {
        let side = Side {
            surface: surface.clone(),
            defects: defects.clone(),
            points: points.clone(),
            offset: offset.clone(),
        };
        rest.nth(3);
        return Ok(side);
    }
    let reproduce = p.mode().reproduce();
    let told = ["the message says four", "the message says three"];
    p.note(&FS_1507, told[usize::from(reproduce)]);
    let count: &[u8] = if reproduce { b"three" } else { b"four" };
    let parts = [
        &b"ERROR: flag "[..],
        flag,
        b" requires ",
        count,
        b" arguments",
    ];
    Err(refuse(p, &parts))
}
