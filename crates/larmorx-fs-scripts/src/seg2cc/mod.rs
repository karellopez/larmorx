// SPDX-License-Identifier: Apache-2.0
//! `seg2cc` (`specs/seg2cc.md`): the corpus callosum's five labels put into a subject's segmentation.
//!
//! The work is `mri_cc`'s (a clean room of `larmorx-fs-volumes`). FreeSurfer's script goes to the subject's folder and names files from there;
//! so does this one ([`Here`]: this thread's names alone start there, not the process's).

mod options;

use larmorx_core::defects::{FS_1276, FS_1279, FS_1280, FS_2023};
use larmorx_fs_core::files::{Here, path_of};
use larmorx_fs_core::temp::directory_is_writable;
use larmorx_fs_core::{Process, Stop, system};

use crate::frame::{
    Frame, Head, LogName, Logged, as_given, idle, installed, make_folder, refuse, there, undefined,
    unused, words,
};
use crate::shell::{Clocked, outdated, physical, whole, why};
use crate::steps::{Stream, launch};
use options::{Options, parse};

const PROGRAM: &str = "seg2cc";
const VERSION: &str = "seg2cc 8.2.0";
const HELP: &str = include_str!("help.txt");
/// The callosum's five labels.
const PARTS: [&str; 5] = ["251", "252", "253", "254", "255"];

/// The program.
pub(crate) fn program(p: &mut Process, argv: &[Vec<u8>]) -> Result<i32, Stop> {
    let args = argv.get(1..).unwrap_or_default();
    let home = installed(p, false)?;
    if let Some(status) = idle(p, args, HELP, VERSION) {
        return Ok(status);
    }
    let mut o = parse(p, args)?;
    let Some(subject) = o.subject.take() else {
        return Err(refuse(p, &[b"ERROR: must supply a subject name"]));
    };
    let Some(subjects) = p.env.get("SUBJECTS_DIR").map(<[u8]>::to_vec) else {
        return Err(undefined(p, "SUBJECTS_DIR"));
    };
    let folder = [&subjects[..], b"/", &subject].concat();
    let within = |name: &[u8]| [&folder[..], b"/mri/", name, b".mgz"].concat();
    let (given, norm) = (within(&o.given), within(&o.norm));
    for name in [&given, &norm] {
        if !there(name) {
            return Err(refuse(p, &[b"ERROR: cannot find ", name]));
        }
    }
    let sources = [physical(&given), physical(&norm)];
    as_given(p, args);
    if !o.force && !outdated(&within(&o.made), &sources) {
        let text: &[u8] =
            b"  seg2cc: update not needed. Run with --force-update to force an update";
        p.put_out(&[text, b"\n"].concat());
        return Ok(0);
    }
    let [given, norm] = sources;
    let work = Work {
        o,
        subject,
        subjects,
        folder,
        given,
        norm,
        temporary: Vec::new(),
    };
    work.run(p, args, home.as_deref())
}

struct Work {
    o: Options,
    subject: Vec<u8>,
    subjects: Vec<u8>,
    /// The subject's folder.
    folder: Vec<u8>,
    /// The segmentation without the callosum and the intensities: their whole names.
    given: Vec<u8>,
    norm: Vec<u8>,
    temporary: Vec<u8>,
}

/// A name of a volume in the folder the script goes to.
fn volume(name: &[u8]) -> Vec<u8> {
    [name, b".mgz"].concat()
}

impl Work {
    fn within(&self, name: &str) -> Vec<u8> {
        [&self.folder[..], b"/", name.as_bytes()].concat()
    }

    fn run(mut self, p: &mut Process, args: &[Vec<u8>], home: Option<&[u8]>) -> Result<i32, Stop> {
        let mut f = Frame::new(p, PROGRAM, "Seg2cc");
        for name in ["scripts", "mri/transforms", "mri/tmp"] {
            make_folder(f.p, &self.within(name));
        }
        self.temporary = self.o.temporary.clone().unwrap_or_else(|| {
            let own = format!("tmpdir.{PROGRAM}.{}", std::process::id());
            unused(if directory_is_writable(b"/scratch") {
                [b"/scratch/", own.as_bytes()].concat()
            } else {
                self.within(&format!("mri/tmp/{own}"))
            })
        });
        make_folder(f.p, &self.temporary);
        match &self.o.log {
            LogName::Own => f.log_to(self.within("scripts/seg2cc.log"))?,
            LogName::Given(name) => f.log_to(name.clone())?,
            LogName::No => {}
        }
        f.begin(
            &Head {
                home,
                subjects: Some(&self.subjects),
                version: Some(VERSION.as_bytes()),
                jobs: &[("PBS_JOBID", "pbsjob")],
                ..Head::default()
            },
            args,
        );
        self.told(f.p);
        let mri = self.within("mri");
        let entered = f.folders.enter(&mri).and_then(|text| {
            let there = Here::at(&mri)
                .map_err(|e| [&mri[..], b": ", why(&e).as_bytes(), b".\n"].concat())?;
            Ok((text, there))
        });
        let there = match entered {
            Ok((text, there)) => {
                f.p.put_out(&text);
                there
            }
            Err(text) => {
                f.p.put_err(&text);
                return Err(Stop::Exit(1));
            }
        };
        if f.p.mode().fix() {
            self.whole_names(&mut f);
        }
        there.enter(|| {
            if self.conformed(&mut f)? {
                self.label(&mut f)
            } else {
                self.label_unconformed(&mut f)
            }
        })?;
        let text = f.folders.leave();
        f.p.put_out(&text);
        if self.o.cleanup {
            let _ = std::fs::remove_dir_all(path_of(&self.temporary));
        }
        f.ended(None);
        f.done();
        Ok(0)
    }

    /// Notes what FreeSurfer's script reads again from the subject's folder.
    fn told(&self, p: &mut Process) {
        let reproduce = p.mode().reproduce();
        let relative = |name: &Vec<u8>| !whole(name);
        let log = matches!(&self.o.log, LogName::Given(name) if relative(name));
        let own =
            relative(&self.subjects) && (self.o.log == LogName::Own || self.o.temporary.is_none());
        if log || own || self.o.temporary.as_ref().is_some_and(relative) {
            let told = [
                "the log and the temporary folder in the folder the script starts in",
                "the log or the temporary folder read from the subject's folder",
            ];
            p.note(&FS_1279, told[usize::from(reproduce)]);
        }
        if relative(&self.subjects) {
            let told = [
                "the subjects' folder by its whole name",
                "the name as it is",
            ];
            p.note(&FS_1280, told[usize::from(reproduce)]);
        }
    }

    /// The names that were given from the folder the script starts in, whole: they hold in the subject's folder too (FS-1279, FS-1280).
    fn whole_names(&mut self, f: &mut Frame) {
        let here = system::working_directory().unwrap_or_default();
        let from_here = |name: &mut Vec<u8>| {
            if !whole(name) {
                *name = [&here[..], b"/", name].concat();
            }
        };
        from_here(&mut self.temporary);
        for name in ["SUBJECTS_DIR", "FREESURFER_HOME"] {
            if let Some(mut folder) = f.p.env.non_empty(name).map(<[u8]>::to_vec) {
                from_here(&mut folder);
                f.p.env.set(name.as_bytes(), &folder);
            }
        }
    }

    /// Whether the segmentation is a cube of voxels as small as its smallest size: `mri_info`'s answer.
    fn conformed(&self, f: &mut Frame) -> Result<bool, Stop> {
        let answer = [&self.temporary[..], b"/isconformed"].concat();
        let mut argv = words(&["mri_info", "--o"]);
        argv.extend([answer.clone(), b"--conformed-to-min".to_vec()]);
        argv.push(self.given.clone());
        let (env, mode) = (f.programs(), f.p.mode());
        f.p.flush();
        let ended = launch(&argv, &env, mode, |from, text| {
            if from == Stream::Err {
                f.p.put_err(text);
            }
        });
        for n in ended.into_iter().flat_map(|e| e.notices) {
            f.p.note(n.defect, n.detail);
        }
        let text = std::fs::read(path_of(&answer)).unwrap_or_else(|e| {
            let text = [b"cat: ", &answer[..], b": ", why(&e).as_bytes(), b"\n"].concat();
            f.p.put_err(&text);
            Vec::new()
        });
        let said: Vec<&[u8]> = text
            .split(u8::is_ascii_whitespace)
            .filter(|w| !w.is_empty())
            .collect();
        let mut line: Vec<&[u8]> = vec![b"IsConformed"];
        line.extend(&said);
        f.tell_words(&line);
        if said.len() > 1 {
            f.p.put_err(b"if: Expression Syntax.\n");
            return Err(Stop::Exit(1));
        }
        Ok(said == [b"yes"])
    }

    /// FreeSurfer's `fs_time`, which starts its steps, does not find FreeSurfer's folder from the subject's where its name is not whole.
    fn untimed(p: &mut Process) -> bool {
        let home = p.env.get("FREESURFER_HOME").unwrap_or_default();
        let file = [home, b"/sources.csh"].concat();
        if p.mode().fix() || whole(&file) || there(&file) {
            return false;
        }
        p.note(&FS_2023, "FreeSurfer's end");
        p.put_err(&[&file[..], b": No such file or directory.\n"].concat());
        true
    }

    /// A step: its command line, then the program under `fs_time`. One that fails ends the script.
    fn step(&self, f: &mut Frame, argv: &[Vec<u8>]) -> Result<(), Stop> {
        f.tell_words(&argv.iter().map(Vec::as_slice).collect::<Vec<_>>());
        let env = f.programs();
        let status = if Self::untimed(f.p) {
            1
        } else {
            let clock = Clocked::start(f.p, argv);
            f.call(argv, &env, clock, Logged::Output, None)?
        };
        if status == 0 {
            return Ok(());
        }
        Err(refuse(f.p, &[b"ERROR: ", &argv.join(&b' ')]))
    }

    /// A step where its output is missing or older than one of those it is made from, or everything is made anew.
    fn needed(
        &self,
        f: &mut Frame,
        argv: &[Vec<u8>],
        out: &[u8],
        of: &[Vec<u8>],
    ) -> Result<(), Stop> {
        if self.o.force || outdated(out, of) {
            self.step(f, argv)?;
        }
        Ok(())
    }

    /// `mri_cc` from a segmentation to one with the callosum.
    fn callosum(&self, more: &[&[u8]], given: &[u8], made: &[u8]) -> Vec<Vec<u8>> {
        let mut argv = words(&["mri_cc"]);
        argv.extend(more.iter().map(|w| w.to_vec()));
        argv.extend([
            b"-aseg".to_vec(),
            volume(given),
            b"-o".to_vec(),
            volume(made),
        ]);
        argv.extend(words(&["-lta", "transforms/cc_up.lta"]));
        for (asked, option) in [(self.o.left, "-lh"), (self.o.right, "-rh")] {
            argv.extend(asked.then(|| option.as_bytes().to_vec()));
        }
        argv.push(self.subject.clone());
        argv
    }

    /// The callosum of a conformed segmentation.
    fn label(&self, f: &mut Frame) -> Result<(), Stop> {
        let (given, made) = (volume(&self.o.given), volume(&self.o.made));
        if !self.o.force && !outdated(&made, &[given]) {
            return Ok(());
        }
        f.tell_now();
        self.step(f, &self.callosum(&[], &self.o.given, &self.o.made))?;
        f.tell_now();
        Ok(())
    }

    /// The callosum of another one: found in a volume made to conform, its labels brought back into the segmentation's own voxels one by one.
    fn label_unconformed(&self, f: &mut Frame) -> Result<(), Stop> {
        let own = |name: &[u8], end: &str| [name, end.as_bytes()].concat();
        let (norm, given) = (own(&self.o.norm, ".conf"), own(&self.o.given, ".conf"));
        let made = own(&self.o.made, ".conf");
        let (norm_file, given_file) = (volume(&norm), volume(&given));
        let mut argv = words(&["mri_convert"]);
        argv.extend([
            self.norm.clone(),
            norm_file.clone(),
            b"--conform_min".to_vec(),
        ]);
        self.needed(f, &argv, &norm_file, std::slice::from_ref(&self.norm))?;
        let laid = |from: &[u8], onto: &[u8], out: &[u8]| {
            let mut argv = words(&["mri_label2vol", "--seg"]);
            argv.extend([from.to_vec(), b"--temp".to_vec(), onto.to_vec()]);
            argv.extend(words(&["--regheader", "--o"]));
            argv.push(out.to_vec());
            argv
        };
        let argv = laid(&self.given, &norm_file, &given_file);
        self.needed(
            f,
            &argv,
            &given_file,
            &[norm_file.clone(), self.given.clone()],
        )?;
        let argv = self.callosum(&[b"-norm", &norm_file], &given, &made);
        self.needed(f, &argv, &volume(&made), &[given_file])?;
        let back = own(&self.o.made, ".noconf.mgz");
        self.step(f, &laid(&volume(&made), &self.norm, &back))?;
        let table = self.table(f)?;
        let part = [&self.temporary[..], b"/ccbin.mgh"].concat();
        let mut source = volume(&self.o.given);
        for label in PARTS {
            let mut argv = words(&["mri_binarize", "--i"]);
            argv.extend([back.clone(), b"--match".to_vec(), label.into()]);
            argv.extend([b"--o".to_vec(), part.clone()]);
            self.step(f, &argv)?;
            let mut argv = words(&["mergeseg", "--src"]);
            argv.extend([
                std::mem::replace(&mut source, volume(&self.o.made)),
                b"--merge".to_vec(),
            ]);
            argv.extend([part.clone(), b"--o".to_vec(), volume(&self.o.made)]);
            argv.extend([b"--segid".to_vec(), label.into(), b"--tmpdir".to_vec()]);
            argv.push([&self.temporary[..], b"/tmp.mergeseg"].concat());
            argv.extend([b"--ctab".to_vec(), table.clone()]);
            argv.extend(self.o.cleanup.then(|| b"--cleanup".to_vec()));
            self.step(f, &argv)?;
        }
        Ok(())
    }

    /// The colour table that `mergeseg` puts into the segmentation: FreeSurfer's, whatever `--ctab` says; larmorx takes the one that is named (FS-1276).
    fn table(&self, f: &mut Frame) -> Result<Vec<u8>, Stop> {
        let own = "FreeSurferColorLUT.txt";
        let reproduce = f.p.mode().reproduce();
        if let Some(name) = &self.o.table {
            let told = ["the table that is named", "FreeSurfer's own table"];
            f.p.note(&FS_1276, told[usize::from(reproduce)]);
            if !reproduce {
                return Ok(name.clone());
            }
        }
        if reproduce {
            let home = f.p.env.get("FREESURFER_HOME").unwrap_or_default();
            return Ok([home, b"/", own.as_bytes()].concat());
        }
        crate::outside::file(f.p, own)
    }
}
