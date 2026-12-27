// SPDX-License-Identifier: Apache-2.0
//! `rca-base-init` (`specs/freesurfer-small-scripts.md` §2): a base, the average head of one person's time points.

use larmorx_core::defects::FS_2080;
use larmorx_fs_core::files::path_of;
use larmorx_fs_core::{Process, Stop};

use super::To::{Commands, Log, Own, Status};
use super::{Given, Pen, head, last_part, new_subject, said, subjects, subjects_folder};
use crate::frame::{
    Frame, as_given, have, idle, installed, refuse, undefined, unrecognized, untraced, value, words,
};
use crate::shell::{date, why};

const PROGRAM: &str = "rca-base-init";
const VERSION: &str = "rca-base-init 8.2.0";
const HELP: &str = include_str!("base.txt");
/// What is said where the time points' images differ in their grids.
const OTHER_GRIDS: [&[u8]; 6] = [
    b"\n*******************************************************************************\n",
    b"WARNING: Image parameters differ across time, maybe due to aquisition changes?\n",
    b"         Consistent changes in, e.g., resolution can potentially bias a \n",
    b"         longitudinal study! You can check image parameters by running mri_info\n",
    b"         on each input image. Will continue in 10 seconds ...\n",
    b"*******************************************************************************\n\n",
];

struct Options {
    base: Vec<u8>,
    points: Vec<Vec<u8>>,
    affine: bool,
    volume: Vec<u8>,
    make: bool,
    strip: bool,
    given: Given,
}

/// The end at a time point that has the base's name.
fn named_twice(p: &mut Process) -> Stop {
    p.put_out(
        b"ERROR: you need to specify a new ID for the base/template. \n\
        It cannot be one of the time points.\nFind more info at:\n\
        http://surfer.nmr.mgh.harvard.edu/fswiki/LongitudinalProcessing\n",
    );
    Stop::Exit(1)
}

/// The shell's end at a subject that no option has named, where FreeSurfer is reproduced (FS-2080).
fn unnamed(p: &mut Process) -> Result<(), Stop> {
    let reproduce = p.mode().reproduce();
    let told = ["the options in any order", "FreeSurfer's end"];
    p.note(&FS_2080, told[usize::from(reproduce)]);
    if reproduce {
        return Err(undefined(p, "subjid"));
    }
    Ok(())
}

fn parse(p: &mut Process, args: &[Vec<u8>]) -> Result<Options, Stop> {
    let (mut base, mut affine): (Option<Vec<u8>>, _) = (None, false);
    // (each with whether it was looked at beside the base's name)
    let mut points: Vec<(Vec<u8>, bool)> = Vec::new();
    let mut volume = b"orig.mgz".to_vec();
    let (mut make, mut strip) = (true, true);
    let mut given = Given::default();
    let mut rest = args.iter();
    while let Some(flag) = rest.next() {
        match &flag[..] {
            b"-base" | b"-base-affine" => {
                let name = value(p, flag, &mut rest)?;
                base = Some(last_part(p, &name));
                affine |= flag == b"-base-affine";
            }
            b"-s" => base = Some(value(p, flag, &mut rest)?),
            b"-sd" => subjects_folder(p, flag, &mut rest)?,
            b"-tp" | b"-base-tp" => {
                let name = value(p, flag, &mut rest)?;
                let name = last_part(p, &name);
                match &base {
                    Some(base) if *base == name => return Err(named_twice(p)),
                    Some(_) => points.push((name, true)),
                    None => {
                        unnamed(p)?;
                        points.push((name, false));
                    }
                }
            }
            b"-base-invol" => volume = value(p, flag, &mut rest)?,
            b"-base-init" => make = true,
            b"-nobase-init" => make = false,
            b"-skullstrip" => strip = true,
            b"-noskullstrip" => strip = false,
            b"-debug" | b"--debug" => untraced(p, PROGRAM),
            _ if given.take(p, flag, &mut rest)? => {}
            _ => return Err(unrecognized(p, flag, args)),
        }
    }
    let Some(base) = base else {
        if points.is_empty() {
            unnamed(p)?;
        }
        return Err(refuse(p, &[b"ERROR: must spec subject"]));
    };
    if base.is_empty() {
        return Err(refuse(p, &[b"ERROR: must spec subject"]));
    }
    if points.iter().any(|(name, seen)| !seen && *name == base) {
        return Err(named_twice(p));
    }
    Ok(Options {
        base,
        // (the shell drops names that are empty)
        points: points
            .into_iter()
            .map(|(name, _)| name)
            .filter(|name| !name.is_empty())
            .collect(),
        affine,
        volume,
        make,
        strip,
        given,
    })
}

/// The program.
pub(crate) fn program(p: &mut Process, argv: &[Vec<u8>]) -> Result<i32, Stop> {
    let args = argv.get(1..).unwrap_or_default();
    let home = installed(p, false)?;
    if let Some(status) = idle(p, args, HELP, VERSION) {
        return Ok(status);
    }
    let mut o = parse(p, args)?;
    if o.points.is_empty() {
        let text = b"ERROR: must specify subjects for base subject using -base-tp";
        return Err(refuse(p, &[text]));
    }
    if o.make {
        // (the others are there)
        let several = o.points.iter().any(|name| *name != o.points[0]);
        let compared = if several { &["mri_diff"][..] } else { &[] };
        have(p, &[compared, &["mri_concatenate_lta"]].concat())?;
    }
    let (shown, subjects) = subjects(p)?;
    as_given(p, args);
    let given = std::mem::take(&mut o.given);
    given.told(p);
    let mut f = Frame::new(p, PROGRAM, "Rca-Base-Init");
    let folder = [&subjects[..], b"/", &o.base].concat();
    new_subject(f.p, &folder);
    let mut pen = Pen::new(&mut f, given, &folder, &subjects);
    let own = pen.own.clone();
    pen.f.log_named(own, PROGRAM)?;
    let args = said(pen.f.p, args);
    pen.f.begin(&head(home.as_deref(), &shown, VERSION), &args);
    let work = Work {
        o,
        subjects,
        folder,
    };
    if work.o.make {
        work.make(&mut pen)?;
    }
    if work.o.strip {
        work.strip(&mut pen)?;
    }
    pen.end(PROGRAM);
    Ok(0)
}

struct Work {
    o: Options,
    subjects: Vec<u8>,
    /// The base's folder.
    folder: Vec<u8>,
}

impl Work {
    /// A volume in a time point's `mri` folder.
    fn of(&self, point: &[u8], volume: &[u8]) -> Vec<u8> {
        [&self.subjects[..], b"/", point, b"/mri/", volume].concat()
    }

    fn each(&self, volume: &[u8]) -> Vec<Vec<u8>> {
        self.o.points.iter().map(|t| self.of(t, volume)).collect()
    }

    /// A file in the base's `mri` folder.
    fn made(&self, name: &str) -> Vec<u8> {
        [&self.folder[..], b"/mri/", name.as_bytes()].concat()
    }

    /// The transforms from the time points to the base; `kind`: `_norm`, `_affine` or nothing.
    fn transforms(&self, kind: &str) -> Vec<Vec<u8>> {
        let folder = self.made("transforms/");
        let base = &self.o.base[..];
        let of = |t: &Vec<u8>| [&folder[..], t, b"_to_", base, kind.as_bytes(), b".lta"].concat();
        self.o.points.iter().map(of).collect()
    }

    /// A command into the log, the list and the script's own log, then its run.
    fn run(&self, pen: &mut Pen, argv: Vec<Vec<u8>>) -> Result<i32, Stop> {
        pen.show(&[Log, Commands, Own], &argv);
        pen.run(&[Log, Own], &argv, true)
    }

    fn step(&self, pen: &mut Pen, argv: Vec<Vec<u8>>) -> Result<(), Stop> {
        let status = self.run(pen, argv)?;
        pen.checked(status)
    }

    /// `mri_robust_template` of the time points' volumes.
    fn template(&self, volume: &[u8]) -> Vec<Vec<u8>> {
        let mut argv = words(&["mri_robust_template", "--mov"]);
        argv.extend(self.each(volume));
        argv
    }

    fn make(&self, pen: &mut Pen) -> Result<(), Stop> {
        let dashes = format!("#{}", "-".repeat(44));
        pen.say(&[Log, Commands], &[dashes.as_bytes()]);
        let now = pen.f.p.now();
        let now = date(pen.f.p, now);
        let title = b"#@# Longitudinal Base Subject Creation ";
        pen.say(&[Status, Log, Commands, Own], &[title, &now]);
        pen.enter(&self.folder)?;
        pen.say_folder(&[Log, Own]);
        let list: Vec<u8> = self
            .o
            .points
            .iter()
            .flat_map(|t| [&t[..], b"\n"].concat())
            .collect();
        if let Err(e) = std::fs::write(path_of(&pen.here(b"base-tps")), list) {
            let why = why(&e);
            let text = format!("rm: cannot remove 'base-tps': {why}\nbase-tps: {why}.\n");
            pen.f.p.put_err(text.as_bytes());
            return Err(Stop::Exit(1));
        }
        self.compare(pen)?;
        match &self.o.points[..] {
            [_] => self.one(pen)?,
            _ => self.several(pen)?,
        }
        self.back(pen)?;
        let touched = [&self.folder[..], b"/touch/base.touch"].concat();
        let _ = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(path_of(&pen.here(&touched)))
            .or_else(|_| std::fs::File::open(path_of(&pen.here(&touched))))
            .and_then(|file| file.set_modified(std::time::SystemTime::now()));
        Ok(())
    }

    /// Whether the time points' images have one grid.
    fn compare(&self, pen: &mut Pen) -> Result<(), Stop> {
        let raw = self.each(b"rawavg.mgz");
        let mut differ = false;
        // (a time point that is named again is not compared)
        for name in raw.iter().filter(|name| **name != raw[0]) {
            let mut argv = words(&["mri_diff", "--notallow-pix", "--notallow-geo"]);
            argv.extend([name.clone(), raw[0].clone()]);
            differ |= self.run(pen, argv)? != 0;
        }
        if differ {
            // (FreeSurfer's script waits ten seconds here)
            for line in OTHER_GRIDS {
                pen.write(&[Log, Own], line);
            }
        }
        Ok(())
    }

    fn one(&self, pen: &mut Pen) -> Result<(), Stop> {
        let (point, transform) = (&self.o.points[0], self.transforms("").remove(0));
        let mut argv = words(&["make_upright"]);
        argv.push(self.of(point, b"norm.mgz"));
        argv.extend([self.made("norm_template.mgz"), transform.clone()]);
        self.step(pen, argv)?;
        let mut argv = words(&["mri_convert", "-rt", "cubic", "-at"]);
        argv.extend([
            transform,
            self.of(point, &self.o.volume),
            self.made("orig.mgz"),
        ]);
        self.step(pen, argv)
    }

    fn several(&self, pen: &mut Pen) -> Result<(), Stop> {
        // (a registration of these volumes: from which transforms it begins, which it writes, and the average's name)
        let register = |volume: &[u8], from: Option<&str>, to: &str, average: &str| {
            let mut argv = self.template(volume);
            argv.push(b"--lta".to_vec());
            argv.extend(self.transforms(to));
            if from.is_some() {
                argv.extend(words(&["--average", "1"]));
            }
            argv.extend([b"--template".to_vec(), self.made(average)]);
            if from.is_none() {
                argv.extend(words(&["--average", "1"]));
            }
            argv.extend(words(&["--sat", "4.685"]));
            if let Some(from) = from {
                argv.push(b"--ixforms".to_vec());
                argv.extend(self.transforms(from));
            }
            argv
        };
        if self.o.affine {
            self.step(
                pen,
                register(b"norm.mgz", None, "_norm", "norm1_template.mgz"),
            )?;
            let mut heads = register(b"T1.mgz", Some("_norm"), "_affine", "head_template.mgz");
            heads.push(b"--affine".to_vec());
            self.step(pen, heads)?;
            self.step(
                pen,
                register(b"norm.mgz", Some("_affine"), "", "norm_template.mgz"),
            )?;
        } else {
            self.step(pen, register(b"norm.mgz", None, "", "norm_template.mgz"))?;
        }
        let mut argv = self.template(&self.o.volume);
        argv.extend(words(&["--average", "1", "--ixforms"]));
        argv.extend(self.transforms(""));
        argv.extend(words(&["--noit", "--template"]));
        argv.push(self.made("orig.mgz"));
        self.step(pen, argv)
    }

    /// The transforms from the base to the time points.
    fn back(&self, pen: &mut Pen) -> Result<(), Stop> {
        pen.enter(&self.made("transforms"))?;
        pen.say_folder(&[Log]);
        for point in &self.o.points {
            let named = |from: &[u8], to: &[u8]| [from, b"_to_", to, b".lta"].concat();
            let mut argv = words(&["mri_concatenate_lta", "-invert1"]);
            argv.extend([named(point, &self.o.base), b"identity.nofile".to_vec()]);
            argv.push(named(&self.o.base, point));
            self.step(pen, argv)?;
        }
        Ok(())
    }

    /// The brain's mask in the base's space.
    fn strip(&self, pen: &mut Pen) -> Result<(), Stop> {
        pen.say(&[Own], &[b"Preparing for skull stripping"]);
        let mask = self.made("brainmask_template.mgz");
        let argv = if let [point] = &self.o.points[..] {
            let mut argv = words(&["mri_convert", "-at"]);
            argv.extend(self.transforms(""));
            argv.extend(words(&["-rt", "nearest"]));
            argv.extend([self.of(point, b"brainmask.mgz"), mask]);
            argv
        } else {
            let mut argv = self.template(b"brainmask.mgz");
            argv.extend(words(&["--average", "0", "--ixforms"]));
            argv.extend(self.transforms(""));
            argv.extend(words(&["--noit", "--finalnearest", "--template"]));
            argv.push(mask);
            argv
        };
        self.step(pen, argv)
    }
}
