// SPDX-License-Identifier: Apache-2.0
//! `mni152reg` (`specs/fslregister.md` §3): FSL's standard brain registered to a subject's anatomy, by [`fslregister`](super).

use std::fs::{File, OpenOptions};
use std::io::Write;

use larmorx_fs_core::clib::strerror;
use larmorx_fs_core::files::{file_exists, path_of};
use larmorx_fs_core::io::errno_of;
use larmorx_fs_core::temp::directory_is_writable;
use larmorx_fs_core::{Environment, Process, Stop, system};

use super::{as_given, asked, environment, line, refuse};
use crate::script::{date, installed, make_folder, uname, with, words};
use crate::steps::{Stream, launch};

const VERSION: &[u8] = b"mni152reg 8.2.0\n";
const USAGE: &[u8] = include_bytes!("mni_usage.txt");
const HELP: &[u8] = include_bytes!("mni_help.txt");

struct Options {
    subject: Vec<u8>,
    size: &'static str,
    symmetric: bool,
    reg: Option<Vec<u8>>,
    volume: bool,
}

fn parse(p: &mut Process, args: &[Vec<u8>]) -> Result<Options, Stop> {
    let mut o = Options {
        subject: Vec::new(),
        size: "2",
        symmetric: false,
        reg: None,
        volume: false,
    };
    let mut rest = args.iter();
    while let Some(flag) = rest.next() {
        let mut given = |p: &mut Process| {
            let value = rest.next().cloned();
            value.ok_or_else(|| refuse(p, &[b"ERROR: flag ", flag, b" requires one argument"]))
        };
        match &flag[..] {
            b"--s" => o.subject = given(p)?,
            b"--o" => o.reg = Some(given(p)?),
            b"--1" => o.size = "1",
            b"--2" => o.size = "2",
            b"--sym" => o.symmetric = true,
            b"--save-vol" => o.volume = true,
            b"--debug" => p.put_err(
                b"larmorx: mni152reg --debug: the shell's trace of its commands is not given\n",
            ),
            _ => {
                line(p, &[b"ERROR: Flag ", flag, b" unrecognized."]);
                return Err(refuse(p, &[&args.join(&b' ')]));
            }
        }
    }
    Ok(o)
}

/// The program.
pub(crate) fn program(p: &mut Process, argv: &[Vec<u8>]) -> Result<i32, Stop> {
    let args = argv.get(1..).unwrap_or_default();
    if args.is_empty() {
        p.put_out(USAGE);
        return Ok(1);
    }
    // (with one dash or two)
    match asked(p, args, &["-help", "-version"]) {
        Some("-help") => {
            p.put_out(HELP);
            return Ok(1);
        }
        Some(_) => {
            p.put_out(VERSION);
            return Ok(0);
        }
        None => {}
    }
    if p.mode().reproduce() {
        installed(p)?;
    }
    let o = parse(p, args)?;
    if o.subject.is_empty() {
        return Err(refuse(p, &[b"ERROR: must spec subject"]));
    }
    let mut needed = |name: &str| {
        let value = p.env.get(name).map(<[u8]>::to_vec);
        value.ok_or_else(|| {
            p.put_err(format!("{name}: Undefined variable.\n").as_bytes());
            Stop::Exit(1)
        })
    };
    let subjects = needed("SUBJECTS_DIR")?;
    let own = [&subjects[..], b"/", &o.subject].concat();
    if !file_exists(&own) {
        return Err(refuse(p, &[b"ERROR: cannot find ", &o.subject]));
    }
    let fsl = p.env.get("FSLDIR").map(<[u8]>::to_vec);
    let Some(fsl) = fsl else {
        p.put_err(b"FSLDIR: Undefined variable.\n");
        return Err(Stop::Exit(1));
    };
    let ending = if o.symmetric { "_symmetric" } else { "" };
    let name = format!("/data/standard/MNI152_T1_{}mm_brain{ending}.nii.gz", o.size);
    let brain = [&fsl[..], name.as_bytes()].concat();
    if !file_exists(&brain) {
        return Err(refuse(p, &[b"ERROR: cannot find ", &brain]));
    }
    as_given(p, args);
    let env = environment(p);
    let begun = p.now();
    let mut run = Run {
        begun: date(p, begun),
        p,
        o,
        env,
        own,
        log: None,
    };
    run.go(&subjects, &brain, args)
}

struct Run<'a> {
    p: &'a mut Process,
    o: Options,
    env: Environment,
    /// The subject's folder.
    own: Vec<u8>,
    log: Option<File>,
    begun: Vec<u8>,
}

impl Run<'_> {
    fn within(&self, name: &str) -> Vec<u8> {
        [&self.own[..], b"/", name.as_bytes()].concat()
    }

    fn tell(&mut self, parts: &[&[u8]]) {
        let mut text = parts.concat();
        text.push(b'\n');
        self.p.put_out(&text);
        if let Some(f) = &mut self.log {
            let _ = f.write_all(&text);
        }
    }

    fn go(&mut self, subjects: &[u8], brain: &[u8], args: &[Vec<u8>]) -> Result<i32, Stop> {
        let end = if self.o.symmetric { ".sym" } else { "" };
        let (reg, lta, log) = match &self.o.reg {
            Some(r) => (
                r.clone(),
                [&r[..], b".lta"].concat(),
                [&r[..], b".log"].concat(),
            ),
            None => {
                let stem = format!("mri/transforms/reg.mni152.{}mm{end}", self.o.size);
                (
                    self.within(&format!("{stem}.dat")),
                    self.within(&format!("{stem}.lta")),
                    self.within("scripts/mni152reg.log"),
                )
            }
        };
        let _ = std::fs::remove_file(path_of(&log));
        let mut options = OpenOptions::new();
        match options.create(true).append(true).open(path_of(&log)) {
            Ok(mut f) => {
                let _ = f.write_all(b"Log file for mni152reg\n");
                self.log = Some(f);
            }
            Err(e) => {
                let why = strerror(errno_of(&e));
                let text = [&log[..], b": ", why.as_bytes(), b".\n"].concat();
                self.p.put_err(&text);
                return Err(Stop::Exit(1));
            }
        }
        let begun = self.begun.clone();
        self.tell(&[&begun]);
        self.tell(&[]);
        self.tell(&[b"setenv SUBJECTS_DIR ", subjects]);
        let here = system::working_directory().unwrap_or_default();
        self.tell(&[b"cd ", &here]);
        let home = self.p.env.get("FREESURFER_HOME");
        let name = home.map_or_else(
            || b"mni152reg".to_vec(),
            |h| [h, b"/bin/mni152reg"].concat(),
        );
        self.tell(&[&name, b" ", &args.join(&b' ')]);
        self.tell(&[]);
        self.tell(&[&uname()]);

        let own = format!("mni152reg.{}", std::process::id());
        let tmp = if directory_is_writable(b"/scratch") {
            [b"/scratch/", own.as_bytes()].concat()
        } else {
            self.within(&format!("tmp/{own}"))
        };
        make_folder(self.p, &tmp)?;
        let mut argv = words(&["fslregister"]);
        with(&mut argv, "--mov", brain);
        with(&mut argv, "--s", &self.o.subject);
        with(&mut argv, "--reg", &reg);
        with(&mut argv, "--dof", b"12");
        with(&mut argv, "--tmp", &tmp);
        argv.extend(words(&["--cleanup"]));
        with(&mut argv, "--lta", &lta);
        self.step(&argv)?;
        if self.o.volume {
            let mut argv = words(&["mri_vol2vol"]);
            with(&mut argv, "--mov", brain);
            with(&mut argv, "--targ", &self.within("mri/orig.mgz"));
            with(&mut argv, "--reg", &lta);
            argv.extend(words(&["--inv"]));
            with(
                &mut argv,
                "--o",
                &self.within(&format!("mri/mni152{end}.orig.mgz")),
            );
            argv.extend(words(&["--no-save-reg"]));
            self.step(&argv)?;
        }
        let now = self.p.now();
        let ended = date(self.p, now);
        self.tell(&[b"Started at ", &begun]);
        self.tell(&[b"Ended at ", &ended]);
        self.tell(&[b"mni152reg done"]);
        Ok(0)
    }

    /// A step: its command line, then its standard output, in the log too; its standard error passes.
    fn step(&mut self, argv: &[Vec<u8>]) -> Result<(), Stop> {
        self.tell(&[&argv.join(&b' ')]);
        self.p.flush();
        let (p, log) = (&mut *self.p, &mut self.log);
        let (status, notices) = launch(argv, &self.env, p.mode(), None, |from, text| match from {
            Stream::Err => p.put_err(text),
            Stream::Out => {
                p.put_out(text);
                p.flush();
                if let Some(f) = log {
                    let _ = f.write_all(text);
                }
            }
        });
        for n in notices {
            self.p.note(n.defect, n.detail);
        }
        match status {
            0 => Ok(()),
            _ => Err(Stop::Exit(1)),
        }
    }
}
