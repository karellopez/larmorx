// SPDX-License-Identifier: Apache-2.0
//! `mergeseg` (`specs/mergeseg.md`): one segmentation put into another where it is not 0.

use larmorx_core::defects::FS_1341;
use larmorx_fs_core::files::path_of;
use larmorx_fs_core::{Environment, Process, Stop};

use crate::frame::{
    Frame, Head, LogName, Logged, as_given, idle, installed, make_folder, output_folder, refuse,
    there, undefined, unrecognized, untraced, value, words,
};
use crate::shell::number;
use crate::temporary;

const PROGRAM: &str = "mergeseg";
const VERSION: &str = "mergeseg 8.2.0";
const HELP: &str = include_str!("help.txt");

struct Options {
    source: Option<Vec<u8>>,
    merged: Option<Vec<u8>>,
    out: Option<Vec<u8>>,
    /// The value written where the merged volume is taken.
    label: Option<Vec<u8>>,
    /// Only the merged volume's voxels of that value are taken.
    only: bool,
    erosions: Vec<u8>,
    table: Option<Vec<u8>>,
    log: LogName,
    temporary: Option<Vec<u8>>,
    cleanup: bool,
}

fn parse(p: &mut Process, args: &[Vec<u8>]) -> Result<Options, Stop> {
    let mut o = Options {
        source: None,
        merged: None,
        out: None,
        label: None,
        only: false,
        erosions: b"0".to_vec(),
        table: None,
        log: LogName::Own,
        temporary: None,
        cleanup: true,
    };
    let mut rest = args.iter();
    while let Some(flag) = rest.next() {
        match &flag[..] {
            b"--src" => o.source = Some(file(p, flag, &mut rest)?),
            b"--merge" => o.merged = Some(file(p, flag, &mut rest)?),
            b"--o" => o.out = Some(value(p, flag, &mut rest)?),
            b"--segid" | b"--i" => o.label = Some(value(p, flag, &mut rest)?),
            b"--segid-only" => {
                o.label = Some(value(p, flag, &mut rest)?);
                o.only = true;
            }
            b"--segid-erode" => o.erosions = value(p, flag, &mut rest)?,
            b"--ctab" => o.table = Some(value(p, flag, &mut rest)?),
            b"--log" => o.log = LogName::Given(value(p, flag, &mut rest)?),
            b"--nolog" | b"--no-log" => o.log = LogName::No,
            b"--tmp" | b"--tmpdir" => {
                o.temporary = Some(value(p, flag, &mut rest)?);
                o.cleanup = false;
            }
            b"--nocleanup" => o.cleanup = false,
            b"--cleanup" => o.cleanup = true,
            b"--debug" => untraced(p, PROGRAM),
            _ => return Err(unrecognized(p, flag, args)),
        }
    }
    Ok(o)
}

/// An option's file, which must be there.
fn file(
    p: &mut Process,
    flag: &[u8],
    rest: &mut std::slice::Iter<Vec<u8>>,
) -> Result<Vec<u8>, Stop> {
    let name = value(p, flag, rest)?;
    if there(&name) {
        Ok(name)
    } else {
        Err(refuse(p, &[b"ERROR: cannot find ", &name]))
    }
}

/// The program.
pub(crate) fn program(p: &mut Process, argv: &[Vec<u8>]) -> Result<i32, Stop> {
    let args = argv.get(1..).unwrap_or_default();
    if let Some(status) = idle(p, args, HELP, VERSION) {
        return Ok(status);
    }
    let home = installed(p, true)?;
    let mut o = parse(p, args)?;
    let mut needed = |given: Option<Vec<u8>>, what: &[u8]| match given {
        Some(name) => Ok(name),
        None => Err(refuse(p, &[b"ERROR: must spec ", what, b" seg"])),
    };
    let source = needed(o.source.take(), b"src")?;
    let merged = needed(o.merged.take(), b"merge")?;
    let out = needed(o.out.take(), b"out")?;
    as_given(p, args);

    let mut f = Frame::new(p, PROGRAM, "Mergeseg");
    let folder = output_folder(f.p, &out)?;
    let temporary = match &o.temporary {
        Some(name) => name.clone(),
        None => temporary::folder(f.p, &folder)?,
    };
    make_folder(f.p, &temporary);
    match &o.log {
        LogName::Own => f.log_to([&out[..], b".log"].concat())?,
        LogName::Given(name) => f.log_to(name.clone())?,
        LogName::No => {}
    }
    let subjects = f.p.env.get("SUBJECTS_DIR").map(<[u8]>::to_vec);
    if subjects.is_none() {
        let told = ["the merge without it", "FreeSurfer's end"];
        let reproduce = f.p.mode().reproduce();
        f.p.note(&FS_1341, told[usize::from(reproduce)]);
        if reproduce {
            f.dated();
            return Err(undefined(f.p, "SUBJECTS_DIR"));
        }
    }
    let head = Head {
        home: home.as_deref(),
        subjects: Some(subjects.as_deref().unwrap_or_default()),
        version: Some(VERSION.as_bytes()),
        ..Head::default()
    };
    f.begin(&head, args);
    let mut env = f.programs();
    env.set(b"FS_MRIMASK_ALLOW_DIFF_GEOM", b"0");
    let work = Work {
        o,
        source,
        merged,
        out,
        env,
        temporary,
    };
    work.run(&mut f)?;
    f.ended(None);
    f.done();
    Ok(0)
}

struct Work {
    o: Options,
    source: Vec<u8>,
    merged: Vec<u8>,
    out: Vec<u8>,
    temporary: Vec<u8>,
    env: Environment,
}

impl Work {
    fn own(&self, name: &str) -> Vec<u8> {
        [&self.temporary[..], b"/", name.as_bytes()].concat()
    }

    /// How `mri_binarize` finds the voxels that are taken.
    fn taken(&self, p: &mut Process) -> Result<Vec<Vec<u8>>, Stop> {
        let Some(label) = self.o.label.as_ref().filter(|_| self.o.only) else {
            return Ok(words(&["--min", "0.5"]));
        };
        let mut argv = vec![b"--match".to_vec(), label.clone()];
        match number(&self.o.erosions) {
            Ok(n) if n > 0 => argv.extend([b"--erode".to_vec(), self.o.erosions.clone()]),
            Ok(_) => {}
            Err(text) => {
                p.put_err(format!("{text}\n").as_bytes());
                return Err(Stop::Exit(1));
            }
        }
        Ok(argv)
    }

    fn run(&self, f: &mut Frame) -> Result<(), Stop> {
        let without = self.own("not.mergeseg.mgh");
        let mut argv = words(&["mri_binarize", "--i"]);
        argv.push(self.merged.clone());
        argv.extend(words(&["--inv", "--o"]));
        argv.push(without.clone());
        argv.extend(self.taken(f.p)?);
        self.step(f, argv)?;

        let rest = self.own("srcsegnotmerge.mgh");
        let mut argv = words(&["mri_mask"]);
        argv.extend([self.source.clone(), without.clone(), rest.clone()]);
        self.step(f, argv)?;
        if self.o.cleanup {
            let _ = std::fs::remove_file(path_of(&without));
        }

        let mut merged = self.merged.clone();
        if let Some(label) = &self.o.label {
            merged = self.own("mergeseg.mgh");
            let mut argv = words(&["mri_binarize", "--i"]);
            argv.extend([self.merged.clone(), b"--o".to_vec(), merged.clone()]);
            argv.extend([b"--binval".to_vec(), label.clone()]);
            argv.extend(self.taken(f.p)?);
            self.step(f, argv)?;
        }

        let argv = vec![
            b"fscalc".to_vec(),
            merged,
            b"sum".to_vec(),
            rest,
            b"-o".to_vec(),
            self.out.clone(),
        ];
        self.step(f, argv)?;

        if let Some(table) = &self.o.table {
            let mut argv = words(&["mri_convert"]);
            argv.extend([self.out.clone(), b"--ctab".to_vec(), table.clone()]);
            argv.push(self.out.clone());
            self.step(f, argv)?;
        }
        if self.o.cleanup {
            let _ = std::fs::remove_dir_all(path_of(&self.temporary));
        }
        Ok(())
    }

    /// A step: its command, then what it says (its errors are not logged).
    fn step(&self, f: &mut Frame, argv: Vec<Vec<u8>>) -> Result<(), Stop> {
        f.tell_words(&argv.iter().map(Vec::as_slice).collect::<Vec<_>>());
        match f.call(&argv, &self.env, None, Logged::Output, None)? {
            0 => Ok(()),
            _ => Err(f.failed()),
        }
    }
}
