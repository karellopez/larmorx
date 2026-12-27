// SPDX-License-Identifier: Apache-2.0
//! `longmc` (`specs/freesurfer-small-scripts.md` §4): a time point's `orig.mgz` and `rawavg.mgz` in its base's space.

use std::fs::OpenOptions;
use std::io::Write;

use larmorx_core::defects::{FS_1504, FS_2081, FS_2084, FS_2200};
use larmorx_fs_core::files::path_of;
use larmorx_fs_core::{Environment, Process, Stop};

use super::{copied, head, last_part, said, subjects_folder, switched};
use crate::frame::{
    Frame, LogName, as_given, have, idle, installed, make_folder, refuse, there, undefined,
    unrecognized, untraced, value, words,
};
use crate::shell::{outdated, parts_of, why};

const PROGRAM: &str = "longmc";
const VERSION: &str = "longmc 8.2.0";
const HELP: &str = include_str!("longmc.txt");
/// The variable that says whether everything is made anew.
const ALWAYS: &str = "RCA_LONGMC_FORCE_UPDATE";

struct Options {
    point: Vec<u8>,
    base: Vec<u8>,
    subject: Option<Vec<u8>>,
    /// The time point's own voxels stay in `rawavg.mgz`.
    unsampled: bool,
    always: Vec<u8>,
    log: LogName,
}

fn parse(p: &mut Process, args: &[Vec<u8>]) -> Result<Options, Stop> {
    let mut o = Options {
        point: Vec::new(),
        base: Vec::new(),
        subject: None,
        unsampled: false,
        always: p.env.get(ALWAYS).unwrap_or(b"1").to_vec(),
        log: LogName::Own,
    };
    let mut rest = args.iter();
    while let Some(flag) = rest.next() {
        match &flag[..] {
            b"-long" | b"-longitudinal" => {
                (o.point, o.base) = pair(p, flag, &mut rest)?;
                o.point = last_part(p, &o.point);
                o.base = last_part(p, &o.base);
                o.subject = Some([&o.point[..], b".long.", &o.base].concat());
            }
            b"-s" | b"--s" => o.subject = Some(value(p, flag, &mut rest)?),
            b"-sd" => subjects_folder(p, flag, &mut rest)?,
            b"-conf2hires" | b"--conf2hires" => o.unsampled = true,
            b"-no-conf2hires" | b"--no-conf2hires" => o.unsampled = false,
            b"-force-update" | b"--force-update" => o.always = b"1".to_vec(),
            b"-no-force-update" | b"--no-force-update" => o.always = b"0".to_vec(),
            b"--log" => o.log = LogName::Given(value(p, flag, &mut rest)?),
            b"--nolog" | b"--no-log" => o.log = LogName::No,
            b"--tmp" | b"--tmpdir" => {
                value(p, flag, &mut rest)?;
            }
            b"--cleanup" | b"--nocleanup" => {}
            b"-debug" | b"--debug" => untraced(p, PROGRAM),
            _ => return Err(unrecognized(p, flag, args)),
        }
    }
    Ok(o)
}

/// An option's two values.
pub(super) fn pair(
    p: &mut Process,
    flag: &[u8],
    rest: &mut std::slice::Iter<Vec<u8>>,
) -> Result<(Vec<u8>, Vec<u8>), Stop> {
    let (first, second) = (rest.next(), rest.next());
    match (first, second) {
        (Some(a), Some(b)) => Ok((a.clone(), b.clone())),
        _ => Err(refuse(
            p,
            &[b"ERROR: flag ", flag, b" requires one argument"],
        )),
    }
}

/// A run of the scanner: its volume's name, and the name without the extension.
struct Run {
    volume: Vec<u8>,
    stem: Vec<u8>,
}

impl Run {
    fn beside(&self, end: &str) -> Vec<u8> {
        [&self.stem[..], end.as_bytes()].concat()
    }
}

/// The program.
pub(crate) fn program(p: &mut Process, argv: &[Vec<u8>]) -> Result<i32, Stop> {
    let args = argv.get(1..).unwrap_or_default();
    let home = installed(p, false)?;
    if let Some(status) = idle(p, args, HELP, VERSION) {
        return Ok(status);
    }
    let mut o = parse(p, args)?;
    let Some(subject) = o.subject.take() else {
        return Err(refuse(p, &[b"ERROR: must spec subject with -long"]));
    };
    let Some(subjects) = p.env.get("SUBJECTS_DIR").map(<[u8]>::to_vec) else {
        return Err(undefined(p, "SUBJECTS_DIR"));
    };
    as_given(p, args);
    let within = |name: &[u8]| [&subjects[..], b"/", name].concat();
    let work = Work {
        point: within(&o.point),
        base: within(&o.base),
        folder: within(&subject),
        to_base: [
            &within(&o.base)[..],
            b"/mri/transforms/",
            &o.point,
            b"_to_",
            &o.base,
            b".lta",
        ]
        .concat(),
        o,
        env: Environment::default(),
    };
    for (folder, name) in [(&work.point, &work.o.point), (&work.base, &work.o.base)] {
        if !there(folder) {
            return Err(refuse(p, &[b"ERROR: cannot find ", name]));
        }
    }
    let runs = work.runs(p)?;
    if !there(&work.to_base) {
        return Err(refuse(p, &[b"ERROR: cannot find ", &work.to_base]));
    }
    work.run(p, args, home.as_deref(), &subjects, &runs)
}

struct Work {
    o: Options,
    /// The folders of the time point, its base, and the subject that is made.
    point: Vec<u8>,
    base: Vec<u8>,
    folder: Vec<u8>,
    /// The transform from the time point to its base.
    to_base: Vec<u8>,
    env: Environment,
}

impl Work {
    fn made(&self, name: &str) -> Vec<u8> {
        [&self.folder[..], b"/mri/", name.as_bytes()].concat()
    }

    /// The time point's runs, each with its transform and its scale when there are several.
    fn runs(&self, p: &mut Process) -> Result<Vec<Run>, Stop> {
        let folder = [&self.point[..], b"/mri/orig"].concat();
        let mut names = Vec::new();
        if let Err(e) = volumes(&folder, &mut names) {
            let text = [b"find: '", &folder[..], b"': ", why(&e).as_bytes(), b"\n"].concat();
            p.put_err(&text);
        }
        if names.is_empty() {
            let text = [
                b"ERROR: no CROSS run data found in ",
                &folder[..],
                b". Make sure to\nhave a volume called 001.mgz there.\n\
                If you have a second run of data call it 002.mgz, etc.\n\
                See also: http://surfer.nmr.mgh.harvard.edu/fswiki/FsTutorial/Conversion\n",
            ]
            .concat();
            p.put_out(&text);
            if let LogName::Given(name) = &self.o.log {
                let mut add = OpenOptions::new();
                match add.create(true).append(true).open(path_of(name)) {
                    Ok(mut file) => {
                        let _ = file.write_all(&text);
                    }
                    Err(e) => {
                        // (a line at a time)
                        let said = [b"tee: ", &name[..], b": ", why(&e).as_bytes(), b"\n"].concat();
                        p.put_err(&said.repeat(4));
                    }
                }
            }
            return Err(Stop::Exit(1));
        }
        let mut sorted = names.clone();
        sorted.sort();
        if sorted != names {
            let reproduce = p.mode().reproduce();
            let told = [
                "the runs by their names",
                "the runs as the folder lists them",
            ];
            p.note(&FS_2081, told[usize::from(reproduce)]);
            if !reproduce {
                names = sorted;
            }
        }
        let several = names.len() > 1;
        let runs: Vec<Run> = names
            .into_iter()
            .map(|volume| Run {
                stem: volume[..volume.len() - 4].to_vec(),
                volume,
            })
            .collect();
        for run in runs.iter().filter(|_| several) {
            if !run.volume.ends_with(b".mgz") {
                let reproduce = p.mode().reproduce();
                let told = [
                    "a run in capitals is a run",
                    "FreeSurfer's end at a run in capitals",
                ];
                p.note(&FS_2084, told[usize::from(reproduce)]);
                if reproduce {
                    p.put_err(b"set: Variable name must contain alphanumeric characters.\n");
                    return Err(Stop::Exit(1));
                }
            }
            for end in [".lta", "-iscale.txt"] {
                let name = run.beside(end);
                if !there(&name) {
                    return Err(refuse(p, &[b"ERROR: cannot find ", &name]));
                }
            }
        }
        Ok(runs)
    }

    fn run(
        mut self,
        p: &mut Process,
        args: &[Vec<u8>],
        home: Option<&[u8]>,
        subjects: &[u8],
        runs: &[Run],
    ) -> Result<i32, Stop> {
        if runs.len() > 1 || self.o.unsampled {
            have(p, &["mri_concatenate_lta"])?;
        }
        let mut f = Frame::new(p, PROGRAM, "Longmc");
        for name in ["mri/orig", "mri/transforms", "scripts"] {
            make_folder(f.p, &[&self.folder[..], b"/", name.as_bytes()].concat());
        }
        match &self.o.log {
            LogName::Own => f.log_to([&self.folder[..], b"/scripts/longmc.log"].concat())?,
            LogName::Given(name) => f.log_to(name.clone())?,
            LogName::No => {}
        }
        let args = said(f.p, args);
        f.begin(&head(home, subjects, VERSION), &args);
        self.env = f.programs();
        self.env.set(b"SUBJECTS_DIR", subjects);
        if let [run] = runs {
            self.one(&mut f, run)?;
        } else {
            self.several(&mut f, runs)?;
        }
        let reproduce = f.p.mode().reproduce();
        let seconds = f.ended(Some(if reproduce { 50 } else { 60 }));
        if parts_of(seconds, 50) != parts_of(seconds, 60) {
            let told = ["minutes of 60 seconds", "minutes of 50 seconds"];
            f.p.note(&FS_1504, told[usize::from(reproduce)]);
        }
        f.done();
        Ok(0)
    }

    /// Whether a file has to be made; says so when not.
    fn needed(&self, f: &mut Frame, target: &[u8], sources: &[Vec<u8>]) -> Result<bool, Stop> {
        if switched(f.p, &self.o.always)? || outdated(target, sources) {
            return Ok(true);
        }
        f.tell(&[b"Update not needed for ", target]);
        Ok(false)
    }

    /// A command: its words, then its run.
    fn step(&self, f: &mut Frame, argv: Vec<Vec<u8>>) -> Result<(), Stop> {
        f.show(&argv);
        f.run(&argv, &self.env)
    }

    /// `mri_convert` of a run into the base's space.
    fn convert(&self, f: &mut Frame, run: &Run, whole: bool, to: Vec<u8>) -> Result<(), Stop> {
        let mut argv = words(&["mri_convert", "-at"]);
        argv.push(self.to_base.clone());
        if whole {
            argv.extend(words(&["-odt", "uchar"]));
        }
        argv.extend(words(&["-rt", "cubic"]));
        argv.extend([run.volume.clone(), to]);
        self.step(f, argv)
    }

    fn one(&self, f: &mut Frame, run: &Run) -> Result<(), Stop> {
        let sources = [self.to_base.clone(), run.volume.clone()];
        let (orig, raw) = (self.made("orig.mgz"), self.made("rawavg.mgz"));
        if self.needed(f, &orig, &sources)? {
            self.convert(f, run, true, orig)?;
        }
        if self.o.unsampled {
            return self.moved(f, run, raw);
        }
        if self.needed(f, &raw, &sources)? {
            self.convert(f, run, false, raw)?;
        }
        Ok(())
    }

    /// `rawavg.mgz` with the time point's own voxels, its header moved to the base.
    fn moved(&self, f: &mut Frame, run: &Run, raw: Vec<u8>) -> Result<(), Stop> {
        let (own, both) = (
            self.made("transforms/rawavgcross2conf.lta"),
            self.made("transforms/rawavgcross2base.lta"),
        );
        let mut sources = vec![own.clone(), run.volume.clone()];
        let asked = outdated(&raw, &sources);
        sources.push(self.to_base.clone());
        if !switched(f.p, &self.o.always)? && !asked && outdated(&raw, &sources) {
            let reproduce = f.p.mode().reproduce();
            let told = [
                "rawavg.mgz is made again: the base's transform is newer",
                "rawavg.mgz stays in its old place",
            ];
            f.p.note(&FS_2200, told[usize::from(reproduce)]);
            if reproduce {
                sources.pop();
            }
        }
        if !self.needed(f, &raw, &sources)? {
            return Ok(());
        }
        let within = |folder: &[u8], name: &str| [folder, b"/mri/", name.as_bytes()].concat();
        let given = within(&self.point, "rawavg.mgz");
        let register = f.p.make_temp_file(b".dat")?;
        let mut argv = words(&["tkregister2_cmdl", "--noedit", "--mov"]);
        argv.extend([given.clone(), b"--targ".to_vec()]);
        argv.extend([within(&self.point, "orig.mgz"), b"--regheader".to_vec()]);
        argv.extend([b"--reg".to_vec(), register.clone()]);
        argv.extend([b"--ltaout".to_vec(), own.clone()]);
        let done = self.step(f, argv);
        let _ = std::fs::remove_file(path_of(&register));
        done?;
        let mut argv = words(&["mri_concatenate_lta"]);
        argv.extend([own, self.to_base.clone(), both.clone()]);
        self.step(f, argv)?;
        let mut argv = words(&["mri_vol2vol", "--mov"]);
        argv.extend([given, b"--targ".to_vec(), within(&self.base, "orig.mgz")]);
        argv.extend([b"--reg".to_vec(), both, b"--no-resample".to_vec()]);
        argv.extend([b"--o".to_vec(), raw]);
        self.step(f, argv)
    }

    fn several(&self, f: &mut Frame, runs: &[Run]) -> Result<(), Stop> {
        let to_base = |run: &Run| run.beside("-to-base.lta");
        for run in runs {
            let from = [run.beside(".lta"), run.beside("-iscale.txt")];
            let folder = self.made("");
            let folder = &folder[..folder.len() - 1];
            let mut argv = words(&["cp"]);
            argv.extend(from.iter().cloned());
            argv.push(folder.to_vec());
            f.show(&argv);
            let mut failed = false;
            for name in &from {
                if let Err(text) = copied((name, name), (folder, folder), false) {
                    f.tee(&text);
                    failed = true;
                }
            }
            if failed {
                return Err(f.failed());
            }
            let target = to_base(run);
            if self.needed(f, &target, &[from[0].clone(), self.to_base.clone()])? {
                let mut argv = words(&["mri_concatenate_lta"]);
                argv.extend([from[0].clone(), self.to_base.clone(), target]);
                self.step(f, argv)?;
            }
        }
        let (orig, raw) = (self.made("orig.mgz"), self.made("rawavg.mgz"));
        let each = |name: &dyn Fn(&Run) -> Vec<u8>| runs.iter().map(name).collect::<Vec<_>>();
        let (volumes, transforms) = (each(&|r| r.volume.clone()), each(&to_base));
        let sources = [&volumes[..], &transforms].concat();
        if !switched(f.p, &self.o.always)? && !outdated(&orig, &sources) {
            // (this line is not logged)
            crate::frame::line(f.p, &[&[b"Update not needed for ", &orig[..]].concat()]);
            return Ok(());
        }
        let mut argv = words(&["mri_robust_template", "--mov"]);
        argv.extend(volumes);
        argv.push(b"--ixforms".to_vec());
        argv.extend(transforms);
        argv.extend(words(&["--average", "1", "--noit", "--template"]));
        argv.extend([raw.clone(), b"--iscalein".to_vec()]);
        argv.extend(each(&|r| r.beside("-iscale.txt")));
        self.step(f, argv)?;
        let mut argv = words(&["mri_convert", "-odt", "uchar"]);
        argv.extend([raw, orig]);
        self.step(f, argv)
    }
}

/// The files in a folder, and in those inside it, that three digits and `.mgz` name, as the file system lists them.
fn volumes(folder: &[u8], found: &mut Vec<Vec<u8>>) -> std::io::Result<()> {
    for entry in std::fs::read_dir(path_of(folder))?.flatten() {
        let name = larmorx_fs_core::env::os_bytes(&entry.file_name());
        let whole = [folder, b"/", &name].concat();
        let numbered = name.len() == 7
            && name[..3].iter().all(u8::is_ascii_digit)
            && name[3..].eq_ignore_ascii_case(b".mgz");
        if numbered {
            found.push(whole.clone());
        }
        if entry.file_type().is_ok_and(|t| t.is_dir()) {
            // (`find` goes on after a folder that it cannot read)
            let _ = volumes(&whole, found);
        }
    }
    Ok(())
}
