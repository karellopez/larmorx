// SPDX-License-Identifier: Apache-2.0
//! `seg2cc` (`specs/seg2cc.md`): the corpus callosum's five labels put into a subject's segmentation.
//!
//! The work is `mri_cc`'s (a clean room of `larmorx-fs-volumes`). FreeSurfer's script goes to the subject's folder and names files from there;
//! here the folder of the process stays, the steps get whole names, and their texts call them as FreeSurfer's do.

mod options;

use larmorx_core::defects::{FS_1279, FS_1280, FS_2023};
use larmorx_fs_core::files::path_of;
use larmorx_fs_core::temp::directory_is_writable;
use larmorx_fs_core::{Process, Stop, system};

use crate::frame::{
    Frame, Head, LogName, Logged, as_given, idle, installed, make_folder, refuse, there, undefined,
    unused, words,
};
use crate::shell::{Clocked, outdated, physical, real, whole, why};
use crate::steps::{Name, called, known, launch_called};
use options::{Options, parse};

const PROGRAM: &str = "seg2cc";
const VERSION: &str = "seg2cc 8.2.0";
const HELP: &str = include_str!("help.txt");
/// The transform to the upright head, a name from the subject's folder.
const TRANSFORM: &[u8] = b"transforms/cc_up.lta";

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
    let [given, _] = sources;
    let work = Work {
        made: within(&o.made),
        o,
        subject,
        subjects,
        folder,
        given,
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
    /// The segmentation without the callosum, its whole name; that with it.
    given: Vec<u8>,
    made: Vec<u8>,
    temporary: Vec<u8>,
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
        match f.folders.enter(&self.within("mri")) {
            Ok(text) => f.p.put_out(&text),
            Err(text) => {
                f.p.put_err(&text);
                return Err(Stop::Exit(1));
            }
        }
        if self.conformed(&mut f)? {
            self.label(&mut f)?;
        } else {
            return Err(lacking(f.p));
        }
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

    /// A name that the script reads from the subject's folder: the whole name for a step, and what its texts call it.
    fn seen_from_there(&self, name: &[u8]) -> Name {
        let there = real(&self.within("mri"));
        ([&there[..], b"/", name].concat(), name.to_vec())
    }

    /// Whether the segmentation is a cube of voxels as small as its smallest size: `mri_info`'s answer.
    fn conformed(&self, f: &mut Frame) -> Result<bool, Stop> {
        let answer = [&self.temporary[..], b"/isconformed"].concat();
        let (file, shown) = if f.p.mode().reproduce() && !whole(&answer) {
            self.seen_from_there(&answer)
        } else {
            (answer.clone(), answer)
        };
        let mut argv = words(&["mri_info", "--o"]);
        argv.extend([file.clone(), b"--conformed-to-min".to_vec()]);
        argv.push(self.given.clone());
        let (env, mode) = (f.programs(), f.p.mode());
        f.p.flush();
        let names = [(file.clone(), shown.clone())];
        let ended = launch_called(&argv, &env, mode, &names, |from, text| {
            if from == crate::steps::Stream::Err {
                f.p.put_err(text);
            }
        });
        for n in ended.into_iter().flat_map(|e| e.notices) {
            f.p.note(n.defect, n.detail);
        }
        let text = std::fs::read(path_of(&file)).unwrap_or_else(|e| {
            let text = [b"cat: ", &shown[..], b": ", why(&e).as_bytes(), b"\n"].concat();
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
    fn untimed(&self, p: &mut Process) -> bool {
        let home = p.env.get("FREESURFER_HOME").unwrap_or_default();
        let file = [home, b"/sources.csh"].concat();
        if p.mode().fix() || whole(&file) || there(&self.seen_from_there(&file).0) {
            return false;
        }
        p.note(&FS_2023, "FreeSurfer's end");
        p.put_err(&[&file[..], b": No such file or directory.\n"].concat());
        true
    }

    /// The callosum of a conformed segmentation.
    fn label(&self, f: &mut Frame) -> Result<(), Stop> {
        if !self.o.force && !outdated(&self.made, std::slice::from_ref(&self.given)) {
            return Ok(());
        }
        f.tell_now();
        let (transform, shown) = self.seen_from_there(TRANSFORM);
        let command = |transform: Vec<u8>| {
            let volume = |name: &[u8]| [name, b".mgz"].concat();
            let mut argv = words(&["mri_cc", "-aseg"]);
            argv.extend([volume(&self.o.given), b"-o".to_vec(), volume(&self.o.made)]);
            argv.extend([b"-lta".to_vec(), transform]);
            for (asked, option) in [(self.o.left, "-lh"), (self.o.right, "-rh")] {
                argv.extend(asked.then(|| option.as_bytes().to_vec()));
            }
            argv.push(self.subject.clone());
            argv
        };
        let mut names = vec![(transform.clone(), shown.clone())];
        let mut env = f.programs();
        if !whole(&self.subjects) {
            let folder = if f.p.mode().reproduce() {
                let name = self.seen_from_there(&self.subjects);
                names.push(name.clone());
                name.0
            } else {
                let here = system::working_directory().unwrap_or_default();
                [&here[..], b"/", &self.subjects].concat()
            };
            env.set(b"SUBJECTS_DIR", &folder);
        }
        let told = command(shown);
        f.tell_words(&told.iter().map(Vec::as_slice).collect::<Vec<_>>());
        let argv = command(transform);
        let status = if self.untimed(f.p) {
            1
        } else {
            let clock = Clocked::start(f.p, &argv);
            let status = f.call(&argv, &env, clock, Logged::Output, &names)?;
            // (the transform's file names itself in its first line)
            let file = path_of(&names[0].0);
            if let Ok(text) = std::fs::read(&file) {
                let told = called(&text, &names[..1]);
                if told != text {
                    let _ = std::fs::write(&file, told);
                }
            }
            status
        };
        if status != 0 {
            return Err(refuse(f.p, &[b"ERROR: ", &told.join(&b' ')]));
        }
        f.tell_now();
        Ok(())
    }
}

/// The end at a segmentation that is not conformed: a program of its path has no clean room yet.
fn lacking(p: &mut Process) -> Stop {
    let program = "mri_label2vol";
    let why = if known(program.as_bytes()) {
        "larmorx does not have seg2cc's path for a segmentation that is not conformed yet\n"
            .to_owned()
    } else {
        format!(
            "larmorx does not have a clean room of {program} yet, which seg2cc runs for a segmentation that is not conformed\n"
        )
    };
    p.put_err(why.as_bytes());
    Stop::Exit(1)
}
