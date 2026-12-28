// SPDX-License-Identifier: Apache-2.0
//! `rca-long-tp-init` (`specs/freesurfer-small-scripts.md` §3): a time point's new subject, begun from its base.

use larmorx_core::defects::FS_2080;
use larmorx_fs_core::files::path_of;
use larmorx_fs_core::{Process, Stop};

use super::To::{Commands, Log};
use super::longmc::pair;
use super::{
    Given, Pen, copied, head, last_part, new_subject, said, subjects, subjects_folder, switched,
};
use crate::checks::fsr_checkxopts;
use crate::experts::{Experts, options};
use crate::frame::{
    Frame, as_given, have, idle, installed, printed, refuse, there, undefined, unrecognized,
    untraced, value, words,
};
use crate::shell::{outdated, physical, why};

const PROGRAM: &str = "rca-long-tp-init";
const VERSION: &str = "rca-long-tp-init 8.2.0";
const HELP: &str = include_str!("point.txt");
/// Copies are made whatever their age; they keep it.
const ALWAYS: &str = "FS_RCA_LONG_TP_INIT_CP_FORCE";
const KEPT: &str = "FS_RCA_LONG_TP_INIT_CP_FP";

struct Options {
    subject: Vec<u8>,
    point: Vec<u8>,
    base: Vec<u8>,
    /// Only the surfaces are taken from the base (`-long-samseg`).
    surfaces: bool,
    sides: Vec<&'static str>,
    /// The control points stay those of the base.
    base_points: bool,
    unsampled: bool,
    expert: Option<Vec<u8>>,
    force: bool,
    dry: bool,
    always: Vec<u8>,
    kept: bool,
    given: Given,
}

fn parse(p: &mut Process, args: &[Vec<u8>]) -> Result<Options, Stop> {
    let set = |name| p.env.get(name).unwrap_or(b"0").to_vec();
    let mut o = Options {
        subject: Vec::new(),
        point: Vec::new(),
        base: Vec::new(),
        surfaces: false,
        sides: vec!["lh", "rh"],
        base_points: false,
        unsampled: false,
        expert: None,
        force: false,
        dry: false,
        always: set(ALWAYS),
        kept: false,
        given: Given::default(),
    };
    let mut kept = set(KEPT);
    let mut subject = None;
    let mut rest = args.iter();
    while let Some(flag) = rest.next() {
        match &flag[..] {
            b"-long" | b"-longitudinal" => {
                let (point, base) = pair(p, flag, &mut rest)?;
                (o.point, o.base) = (last_part(p, &point), last_part(p, &base));
                subject = Some([&o.point[..], b".long.", &o.base].concat());
            }
            b"-long-samseg" => {
                let (base, name) = pair(p, flag, &mut rest)?;
                o.base = last_part(p, &base);
                subject = Some(name);
                o.surfaces = true;
            }
            b"-s" | b"-subject" | b"-subjid" | b"-sid" => {
                let name = value(p, flag, &mut rest)?;
                subject = Some(last_part(p, &name));
            }
            b"-sb" => subject = Some(value(p, flag, &mut rest)?),
            b"-sd" => subjects_folder(p, flag, &mut rest)?,
            b"-hemi" => {
                let side = value(p, flag, &mut rest)?;
                o.sides = match &side[..] {
                    b"lh" => vec!["lh"],
                    b"rh" => vec!["rh"],
                    _ => {
                        let text = [b"ERROR: hemi = ", &side[..], b", must be either lh or rh"];
                        refuse(p, &text);
                        return Err(refuse(p, &[b"ERROR:"]));
                    }
                };
            }
            b"-uselongbasectrlvol" => o.base_points = true,
            b"-conf2hires" => o.unsampled = true,
            b"-expert" => {
                let name = value(p, flag, &mut rest)?;
                expert(p, &name)?;
                o.expert = Some(name);
            }
            b"--force-update" => o.force = true,
            b"-dontrun" => o.dry = true,
            b"-cp-force" => o.always = b"1".to_vec(),
            b"-no-cp-force" => o.always = b"0".to_vec(),
            b"-cp-fp" => kept = b"1".to_vec(),
            b"-no-cp-fp" => kept = b"0".to_vec(),
            b"-debug" | b"--debug" => untraced(p, PROGRAM),
            _ if o.given.take(p, flag, &mut rest)? => {}
            _ => return Err(unrecognized(p, flag, args)),
        }
    }
    let Some(subject) = subject else {
        let reproduce = p.mode().reproduce();
        let told = ["the script's own message", "FreeSurfer's end"];
        p.note(&FS_2080, told[usize::from(reproduce)]);
        return Err(if reproduce {
            undefined(p, "subjid")
        } else {
            refuse(p, &[b"ERROR: must spec -long"])
        });
    };
    o.subject = subject;
    o.kept = switched(p, &kept)?;
    Ok(o)
}

/// The check of a file of expert options.
fn expert(p: &mut Process, name: &[u8]) -> Result<(), Stop> {
    let argv = [b"fsr-checkxopts".to_vec(), name.to_vec()];
    match fsr_checkxopts(p, &argv).unwrap_or_else(Stop::status) {
        0 => Ok(()),
        _ => Err(refuse(p, &[b"ERROR:"])),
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
    if o.unsampled && !o.surfaces && !o.dry {
        // (longmc's, before anything is written)
        have(p, &["mri_concatenate_lta"])?;
    }
    let (shown, subjects) = subjects(p)?;
    as_given(p, args);
    let given = std::mem::take(&mut o.given);
    given.told(p);
    let mut f = Frame::new(p, PROGRAM, "Rca-Long-Tp-Init");
    let within = |name: &[u8]| [&subjects[..], b"/", name].concat();
    let folder = within(&o.subject);
    new_subject(f.p, &folder);
    let mut pen = Pen::new(&mut f, given, &folder, &subjects);
    let own = pen.own.clone();
    // (the log has the other script's name, and says it)
    pen.f.log_named(own, "rca-base-init")?;
    let args = said(pen.f.p, args);
    pen.f.begin(&head(home.as_deref(), &shown, VERSION), &args);
    let work = Work {
        point: within(&o.point),
        base: within(&o.base),
        o,
        folder,
    };
    if !work.o.surfaces {
        work.names(&mut pen)?;
        work.images(&mut pen)?;
        work.volumes(&mut pen)?;
    }
    work.surfaces(&mut pen)?;
    pen.end(PROGRAM);
    Ok(0)
}

struct Work {
    o: Options,
    /// The folders of the time point, the base and the new subject.
    point: Vec<u8>,
    base: Vec<u8>,
    folder: Vec<u8>,
}

impl Work {
    /// A file of the new subject.
    fn made(&self, name: &str) -> Vec<u8> {
        [&self.folder[..], b"/", name.as_bytes()].concat()
    }

    /// The names of the time point and its base, and the control points moved into the base's space.
    fn names(&self, pen: &mut Pen) -> Result<(), Stop> {
        let list = [&self.base[..], b"/base-tps"].concat();
        let to = self.made("scripts/long.base-tps");
        if let Err(text) = copied((&list, &list), (&to, &to), false) {
            pen.f.p.put_err(&text);
        }
        for (name, text) in [("base", &self.o.base), ("cross", &self.o.point)] {
            write(
                pen.f.p,
                &self.made(&format!("scripts/long.{name}")),
                &[text],
            )?;
        }
        let theirs = [&self.point[..], b"/tmp/control.dat"].concat();
        if self.o.base_points || !there(&theirs) {
            return Ok(());
        }
        let own = self.made("tmp/control.dat");
        let transform = [
            &self.base[..],
            b"/mri/transforms/",
            &self.o.point,
            b"_to_",
            &self.o.base,
            b".lta",
        ]
        .concat();
        if !self.o.force && !outdated(&own, &[theirs.clone(), transform.clone()]) {
            pen.say(&[Log], &[b"Long control.dat update not needed"]);
            return Ok(());
        }
        let argv = vec![
            b"mri_map_cpdat".to_vec(),
            b"-in".to_vec(),
            theirs,
            b"-lta".to_vec(),
            transform,
            b"-out".to_vec(),
            own,
        ];
        // (one line, with an empty one in it)
        let line = printed(pen.f.p, &[&[b" ", &argv.join(&b' ')[..], b" "].concat()]);
        pen.write(&[Log, Commands], &[&line[..], b"\n"].concat());
        if self.o.dry {
            return pen.unrun(&[Log]);
        }
        have(pen.f.p, &["mri_map_cpdat"])?;
        let status = pen.run(&[Log], &argv, false)?;
        pen.checked(status)
    }

    /// `longmc`: the time point's images in the base's space.
    fn images(&self, pen: &mut Pen) -> Result<(), Stop> {
        let mut argv = words(&["longmc", "-long"]);
        argv.extend([self.o.point.clone(), self.o.base.clone()]);
        argv.extend([b"-s".to_vec(), self.o.subject.clone()]);
        if self.o.unsampled {
            argv.push(b"-conf2hires".to_vec());
        }
        if let Some(name) = &self.o.expert {
            let file = Experts::read(name).unwrap_or_else(|e| {
                let name = physical(name);
                let text = [b"cat: ", &name[..], b": ", why(&e).as_bytes(), b"\n"].concat();
                pen.f.p.put_err(&text);
                Experts::none()
            });
            argv.extend(options(pen.f.p, &[file], "longmc"));
        }
        // (the shell drops names that are empty)
        argv.retain(|word| !word.is_empty());
        pen.say(&[Log], &[&argv.join(&b' ')]);
        if self.o.dry {
            return Ok(());
        }
        let status = pen.run(&[Log], &argv, true)?;
        pen.checked(status)?;
        self.touch(pen, "longmc", &argv)
    }

    /// A file in `touch` with the command that was run.
    fn touch(&self, pen: &mut Pen, name: &str, argv: &[Vec<u8>]) -> Result<(), Stop> {
        let name = self.made(&format!("touch/{name}.touch"));
        let words: Vec<&[u8]> = argv.iter().map(Vec::as_slice).collect();
        write(pen.f.p, &pen.f.folders.here_named(&name), &words)
    }

    /// Copies a file of the base when it is newer than the subject's: the command, `None` where nothing is needed. `told`: with its lines.
    fn copy(
        &self,
        pen: &mut Pen,
        from: &str,
        to: Vec<u8>,
        told: bool,
    ) -> Result<Option<Vec<Vec<u8>>>, Stop> {
        let from = [&self.base[..], b"/", from.as_bytes()].concat();
        if !switched(pen.f.p, &self.o.always)? && !outdated(&pen.here(&to), &[pen.here(&from)]) {
            return Ok(None);
        }
        let mut argv = words(if self.o.kept {
            &["cp", "-f", "-p"]
        } else {
            &["cp"]
        });
        argv.extend([from, to]);
        if told {
            pen.show(&[Log, Commands], &argv);
        }
        if self.o.dry {
            pen.unrun(&[Log])?;
        } else {
            let status = pen.copy(&[Log], &argv);
            pen.checked(status)?;
        }
        Ok(Some(argv))
    }

    /// The base's masks, segmentation and Talairach transform.
    fn volumes(&self, pen: &mut Pen) -> Result<(), Stop> {
        let beside = |name: &str| [name.as_bytes(), b"_", &self.o.base, b".mgz"].concat();
        pen.enter(&self.made("mri"))?;
        pen.say_folder(&[Log]);
        self.copy(pen, "mri/brainmask.mgz", beside("./brainmask"), true)?;
        pen.say_folder(&[Log]);
        let name = "transforms/talairach.lta";
        let made = self.copy(pen, &format!("mri/{name}"), name.into(), true)?;
        if let Some(argv) = made {
            self.touch(pen, "em_register", &argv)?;
        }
        self.copy(pen, "mri/aseg.mgz", beside("aseg"), true)?;
        Ok(())
    }

    /// The base's surfaces, from which the time point's begin.
    fn surfaces(&self, pen: &mut Pen) -> Result<(), Stop> {
        for side in &self.o.sides {
            pen.enter(&self.made("scripts"))?;
            pen.say_folder(&[Log]);
            for (from, to) in [
                ("white", "orig"),
                ("white", "orig_white"),
                ("pial", "orig_pial"),
            ] {
                let to = self.made(&format!("surf/{side}.{to}"));
                self.copy(pen, &format!("surf/{side}.{from}"), to, true)?;
            }
        }
        for side in &self.o.sides {
            pen.say_folder(&[Log]);
            let name = format!("surf/{side}.sphere");
            let made = self.copy(pen, &name, self.made(&name), false)?;
            if let Some(argv) = made {
                self.touch(pen, &format!("{side}.sphmorph"), &argv)?;
            }
        }
        for side in self.o.sides.iter().filter(|_| !self.o.unsampled) {
            pen.say_folder(&[Log]);
            let to = self.made(&format!("surf/{side}.orig_pial"));
            if !there(&pen.here(&to)) {
                self.copy(pen, &format!("surf/{side}.pial"), to, true)?;
            }
        }
        Ok(())
    }
}

/// A line of these words as a file's text; a file that cannot be made ends the script.
fn write(p: &mut Process, name: &[u8], words: &[&[u8]]) -> Result<(), Stop> {
    let text = printed(p, words);
    std::fs::write(path_of(name), text).map_err(|e| {
        let text = [name, b": ", why(&e).as_bytes(), b".\n"].concat();
        p.put_err(&text);
        Stop::Exit(1)
    })
}
