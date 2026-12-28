// SPDX-License-Identifier: Apache-2.0
//! `label-cortex` (`specs/label-cortex.md`): the label of each hemisphere's cortex.
//!
//! The work is `mri_label2label`'s (a clean room of `larmorx-fs-measures`); with `--fix-ga` a chain of programs adds the gyrus ambiens.
//! What is newer than what it is made from is not made again.

mod options;

use std::cell::Cell;

use larmorx_core::defects::{FS_1995, FS_1996, FS_2514};
use larmorx_fs_core::files::path_of;
use larmorx_fs_core::{Environment, Process, Stop};

use crate::experts::{self, Experts};
use crate::frame::{
    Asked, Frame, LogName, VERSION, as_given, asked, installed, line, make_folder, refuse, there,
    undefined, words,
};
use crate::shell::{number, outdated, physical, why};
use crate::steps;
use options::{Options, parse};

const PROGRAM: &str = "label-cortex";
/// The usage, the version, the help's text.
const HELP: &str = include_str!("help.txt");
const V8: &[u8] = b"/etc/global-expert-options.v8.txt";
/// The programs that `--fix-ga` runs after the first.
const CHAIN: [&str; 6] = [
    "mri_binarize",
    "mri_vol2surf",
    "mris_convert",
    "fscalc",
    "mri_cor2label",
    "mri_mergelabels",
];

/// The program.
pub(crate) fn program(p: &mut Process, argv: &[Vec<u8>]) -> Result<i32, Stop> {
    let args = argv.get(1..).unwrap_or_default();
    let home = installed(p, false)?;
    let (usage, _) = HELP.split_once("$Id$").unwrap_or((HELP, ""));
    if args.is_empty() {
        p.put_out(usage.as_bytes());
        return Ok(1);
    }
    match asked(p, args, Asked::Help) {
        Some(Asked::Help) => {
            p.put_out(HELP.as_bytes());
            return Ok(1);
        }
        Some(Asked::Version) => {
            line(p, &[VERSION]);
            return Ok(0);
        }
        None => {}
    }
    let o = parse(p, args)?;
    let mut work = Work::new(p, o)?;
    as_given(p, args);
    work.run(p, args, home.as_deref())
}

/// What the script has to do.
struct Work {
    o: Options,
    subject: Vec<u8>,
    subjects: Vec<u8>,
    /// The hemispheres asked for.
    sides: Vec<&'static str>,
    /// The labels' folder as it was given, and its whole name.
    shown: Vec<u8>,
    out: Vec<u8>,
    temporary: Vec<u8>,
    /// The options that a file gives `mri_label2label` for the label with the hippocampus.
    more: Vec<Vec<u8>>,
    /// Something was made (the sampling on the surface does not count).
    made: Cell<bool>,
}

impl Work {
    /// The checks before anything is written.
    fn new(p: &mut Process, mut o: Options) -> Result<Work, Stop> {
        let Some(subject) = o.subject.take() else {
            return Err(refuse(p, &[b"ERROR: must spec subject"]));
        };
        let given = o.subjects.take();
        let given = given.or_else(|| p.env.get("SUBJECTS_DIR").map(<[u8]>::to_vec));
        let Some(subjects) = given else {
            return Err(undefined(p, "SUBJECTS_DIR"));
        };
        let sides = o.side.map_or(vec!["lh", "rh"], |side| vec![side]);
        let shown = match &o.out {
            Some(out) => out.clone(),
            None => [&subjects[..], b"/", &subject, b"/label"].concat(),
        };
        let w = Work {
            o,
            subject,
            subjects,
            sides,
            out: shown.clone(),
            shown,
            temporary: Vec::new(),
            more: Vec::new(),
            made: Cell::new(false),
        };
        let mut needed = vec![w.volume("aseg.presurf")];
        let end = if w.o.gifti {
            b".gii"
        } else {
            p.env.get("FS_GII").unwrap_or_default()
        };
        needed.extend(
            w.sides
                .iter()
                .map(|side| [&w.white(side)[..], end].concat()),
        );
        if w.o.ambiens {
            needed.push(w.volume("entowm"));
        }
        if let Some(missing) = needed.iter().find(|name| !there(name)) {
            return Err(refuse(p, &[b"ERROR: cannot find ", missing]));
        }
        Ok(w)
    }

    fn within(&self, part: &str) -> Vec<u8> {
        [
            &self.subjects[..],
            b"/",
            &self.subject,
            b"/",
            part.as_bytes(),
        ]
        .concat()
    }

    fn volume(&self, name: &str) -> Vec<u8> {
        self.within(&format!("mri/{name}.mgz"))
    }

    fn white(&self, side: &str) -> Vec<u8> {
        self.within(&format!("surf/{side}.white.preaparc"))
    }

    /// A label in the labels' folder.
    fn label(&self, side: &str, name: &str) -> Vec<u8> {
        [&self.out[..], format!("/{side}.{name}.label").as_bytes()].concat()
    }

    /// What a hemisphere's cortex label is made from.
    fn sources(&self, side: &str) -> Vec<Vec<u8>> {
        let mut sources = vec![self.white(side), self.volume("aseg.presurf")];
        if self.o.ambiens {
            sources.push(self.volume("entowm"));
        }
        sources
    }

    /// Whether the labels in the folder of `--o` are all there and newer than what they are made from.
    fn finished(&self, p: &mut Process) -> bool {
        if self.o.out.is_none() || self.o.force {
            return false;
        }
        let old = |name: &str| {
            self.sides
                .iter()
                .any(|side| outdated(&self.label(side, name), &self.sources(side)))
        };
        if old("cortex") {
            return false;
        }
        if self.o.whole && old("cortex+hipamyg") {
            let told = [
                "the label with the hippocampus is made",
                "the label with the hippocampus is not made",
            ];
            p.note(&FS_2514, told[usize::from(p.mode().reproduce())]);
            return p.mode().reproduce();
        }
        true
    }

    /// The viewer's command for the results.
    fn view(&self) -> Vec<Vec<u8>> {
        let mut argv = words(&["fsvglrun", "freeview"]);
        for side in &self.sides {
            let label = format!("/{side}.cortex.label");
            argv.push(b"-f".to_vec());
            argv.push(
                [
                    &self.white(side)[..],
                    b":label=",
                    &self.shown,
                    label.as_bytes(),
                ]
                .concat(),
            );
        }
        argv
    }

    fn run(&mut self, p: &mut Process, args: &[Vec<u8>], home: Option<&[u8]>) -> Result<i32, Stop> {
        if self.finished(p) {
            line(
                p,
                &[b"Cortex label update not needed (use --force-update to rerun)."],
            );
            line(p, &[b" To view results, run"]);
            let view = self.view();
            line(p, &view.iter().map(Vec::as_slice).collect::<Vec<_>>());
            line(p, &[]);
            return Ok(0);
        }
        if self.o.ambiens
            && !self.o.dry
            && let Some(missing) = CHAIN.iter().find(|name| !steps::known(name.as_bytes()))
        {
            p.put_err(
                format!(
                    "larmorx does not have a clean room of {missing} yet, which --fix-ga runs\n"
                )
                .as_bytes(),
            );
            return Err(Stop::Exit(1));
        }
        let mut f = Frame::new(p, PROGRAM, "Label-Cortex");
        let logs = self.folders(f.p)?;
        self.more = self.options(f.p, home)?;
        match &self.o.log {
            LogName::Own => {
                let sides = self.sides.concat();
                let name = [
                    &logs[..],
                    b"/label-cortex.",
                    sides.as_bytes(),
                    b".",
                    &f.log_stamp(),
                ];
                f.log_to(name.concat())?;
            }
            LogName::Given(name) => f.log_to(name.clone())?,
            LogName::No => {}
        }
        f.head(home, &self.subjects, args);
        let mut env = f.programs();
        env.set(b"SUBJECTS_DIR", &self.subjects);
        if self.o.gifti {
            env.set(b"FS_GII", b".gii");
        }
        for side in self.sides.clone() {
            self.hemisphere(&mut f, side, &env)?;
        }
        f.tell(&[]);
        f.tell(&[b"To view results, run"]);
        let view = self.view();
        f.tell_words(&view.iter().map(Vec::as_slice).collect::<Vec<_>>());
        f.tell(&[]);
        f.tell(&[]);
        if self.o.cleanup {
            let _ = std::fs::remove_dir_all(path_of(&self.temporary));
        }
        f.tail();
        if !self.made.get() {
            f.tell(&[b"INFO: label-cortex: no changes made"]);
            if self.o.log == LogName::Own {
                f.unlogged();
            }
        }
        Ok(0)
    }

    /// The folders made: the labels', the logs' (which is returned) and the temporary one.
    fn folders(&mut self, p: &mut Process) -> Result<Vec<u8>, Stop> {
        make_folder(p, &self.shown);
        if self.o.out.is_some() {
            self.out = physical(&self.shown);
        }
        let logs = match self.o.out {
            Some(_) => [&self.out[..], b"/log"].concat(),
            None => self.within("scripts/log"),
        };
        make_folder(p, &logs);
        self.temporary = match (&self.o.temporary, &self.o.out) {
            (Some(name), _) => name.clone(),
            (None, Some(_)) => [&self.out[..], b"/tmpdir"].concat(),
            (None, None) => {
                let own = format!("/tmpdir.label-cortex.{}", std::process::id());
                crate::frame::unused([&self.out[..], own.as_bytes()].concat())
            }
        };
        make_folder(p, &self.temporary);
        Ok(logs)
    }

    /// The options of version 8 for the label with the hippocampus (FreeSurfer's file has them under a name of their own).
    fn options(&self, p: &mut Process, home: Option<&[u8]>) -> Result<Vec<Vec<u8>>, Stop> {
        let own = p.env.get("FREESURFER").map(<[u8]>::to_vec);
        if own.is_none() && p.mode().reproduce() {
            p.note(&FS_1995, "FreeSurfer's end");
            return Err(undefined(p, "FREESURFER"));
        }
        let v8 = p.env.get("FS_V8_XOPTS").unwrap_or(b"0");
        let v8 = match number(v8) {
            _ if v8.is_empty() => 0,
            Ok(n) => n,
            Err(text) => {
                p.put_err(format!("{text}\n").as_bytes());
                return Err(Stop::Exit(1));
            }
        };
        if own.is_none() && home.is_some() {
            p.note(&FS_1995, "FREESURFER_HOME taken for FREESURFER");
        }
        if v8 == 0 || !self.o.whole {
            return Ok(Vec::new());
        }
        let Some(folder) = own.or_else(|| home.map(<[u8]>::to_vec)) else {
            return Err(refuse(
                p,
                &[b"ERROR: FREESURFER_HOME is not set: FS_V8_XOPTS asks for the options of its file", V8],
            ));
        };
        let name = [&folder[..], V8].concat();
        if !there(&name) {
            let text = [b"ERROR: cannot find ", &name[..]].concat();
            if p.mode().fix() {
                p.note(&FS_1996, "the message, status 1");
                return Err(refuse(p, &[&text]));
            }
            p.note(&FS_1996, "the message as options");
            return Ok(text.split(|&c| c == b' ').map(<[u8]>::to_vec).collect());
        }
        let file = Experts::read(&name).unwrap_or_else(|e| {
            p.put_err(&[b"cat: ", &name[..], b": ", why(&e).as_bytes(), b"\n"].concat());
            Experts::none()
        });
        Ok(experts::options(p, &[file], "CortexLabelHA"))
    }

    /// A step when what it makes is missing or older than what it is made from.
    fn step(
        &self,
        f: &mut Frame,
        env: &Environment,
        made: &[u8],
        sources: &[Vec<u8>],
        argv: Vec<Vec<u8>>,
    ) -> Result<bool, Stop> {
        if !self.o.force && !outdated(made, sources) {
            return Ok(false);
        }
        let words: Vec<&[u8]> = argv.iter().map(Vec::as_slice).collect();
        f.tell_words(&words);
        if !self.o.dry {
            f.run(&argv, env)?;
        }
        Ok(true)
    }

    /// One hemisphere (§2, step 3).
    fn hemisphere(&self, f: &mut Frame, side: &str, env: &Environment) -> Result<(), Stop> {
        let (white, aseg, entowm) = (
            self.white(side),
            self.volume("aseg.presurf"),
            self.volume("entowm"),
        );
        let both = [white.clone(), aseg.clone()];
        let cortex = |whole: &[u8], label: &[u8]| {
            let mut argv = words(&["mri_label2label", "--label-cortex"]);
            argv.extend([white.clone(), aseg.clone(), whole.to_vec(), label.to_vec()]);
            argv
        };
        let count = |made: bool| self.made.set(self.made.get() || made);
        if self.o.whole {
            let label = self.label(side, "cortex+hipamyg");
            let mut argv = cortex(b"1", &label);
            argv.extend(self.more.iter().cloned());
            count(self.step(f, env, &label, &both, argv)?);
        }
        let label = self.label(side, "cortex");
        if !self.o.force && !outdated(&label, &self.sources(side)) {
            return Ok(());
        }
        if !self.o.ambiens {
            count(self.step(f, env, &label, &both, cortex(b"0", &label))?);
            return Ok(());
        }
        let own = |name: &str| [&self.temporary[..], b"/", name.as_bytes()].concat();
        let hemi = |name: &str| own(&format!("{side}.{name}"));
        let left = side == "lh";
        let made = |f: &mut Frame, to: &[u8], from: &[Vec<u8>], argv: Vec<Vec<u8>>| {
            self.step(f, env, to, from, argv)
        };

        let without = hemi("cortex-no-ga.label");
        count(made(f, &without, &both, cortex(b"0", &without))?);

        let gyrus = own(&format!("gyrus-ambiens.{side}.mgz"));
        let mut argv = words(&[
            "mri_binarize",
            "--match",
            if left { "3201" } else { "4201" },
            "--i",
        ]);
        argv.extend([entowm.clone(), b"--o".to_vec(), gyrus.clone()]);
        count(made(f, &gyrus, std::slice::from_ref(&entowm), argv)?);

        let there = hemi("gyrus-ambiens.mgz");
        let mut argv = words(&["mri_vol2surf", "--regheader"]);
        argv.push(self.subject.clone());
        argv.extend(words(&[
            "--hemi",
            side,
            "--surf",
            "white.preaparc",
            "--mov",
        ]));
        argv.push(gyrus);
        argv.extend(words(&["--projdist-max", "-1", "0", ".1", "--o"]));
        argv.push(there.clone());
        made(f, &there, &[entowm], argv)?;

        let normals = hemi("white.preaparc.nxyz.mgz");
        let mut argv = words(&["mris_convert", "--to-scanner", "-n"]);
        argv.extend([white.clone(), normals.clone()]);
        count(made(f, &normals, std::slice::from_ref(&white), argv)?);

        // (the gyrus faces the middle and lies below)
        let (above, below) = (
            [b"+", &self.o.threshold[..]].concat(),
            [b"-", &self.o.threshold[..]].concat(),
        );
        let across = if left {
            ("--min", above)
        } else {
            ("--max", below.clone())
        };
        let masks = [
            ("0", hemi("nx.mask.mgz"), across),
            ("2", hemi("nz.mask.mgz"), ("--max", below)),
        ];
        for (frame, mask, (option, limit)) in &masks {
            let mut argv = words(&["mri_binarize", "--frame", frame, "--i"]);
            argv.extend([
                normals.clone(),
                b"--mask".to_vec(),
                there.clone(),
                b"--o".to_vec(),
                mask.clone(),
            ]);
            argv.extend([option.as_bytes().to_vec(), limit.clone()]);
            count(made(f, mask, std::slice::from_ref(&normals), argv)?);
        }
        let [(_, first, _), (_, second, _)] = masks;

        let faces = hemi("gyrus-ambiens.lat.mask.mgz");
        let argv = vec![
            b"fscalc".to_vec(),
            first.clone(),
            b"and".to_vec(),
            second.clone(),
            b"-o".to_vec(),
            faces.clone(),
        ];
        count(made(f, &faces, &[first, second], argv)?);

        let medial = hemi("gyrus-ambiens.med.label");
        let mut argv = vec![
            b"mri_cor2label".to_vec(),
            b"--i".to_vec(),
            faces.clone(),
            b"--l".to_vec(),
            medial.clone(),
            b"--surf-path".to_vec(),
            white,
        ];
        argv.extend(words(&["--id", "1", "--thresh", "0.5"]));
        let found = made(f, &medial, &[faces], argv);
        if found.is_err() {
            line(f.p, &[b"If the error is: found no voxels matching id 1, try rerunning with -no-fix-ga"]);
        }
        count(found?);

        let argv = vec![
            b"mri_mergelabels".to_vec(),
            b"-i".to_vec(),
            without.clone(),
            b"-i".to_vec(),
            medial.clone(),
            b"-o".to_vec(),
            label.clone(),
        ];
        count(made(f, &label, &[without, medial], argv)?);
        Ok(())
    }
}
