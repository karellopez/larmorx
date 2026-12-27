// SPDX-License-Identifier: Apache-2.0
//! `pctsurfcon` (`specs/pctsurfcon.md`): the contrast between white and grey matter at every vertex, in percent of their mean, and its
//! statistics by the regions of `aparc`.
//!
//! Four steps a hemisphere, each a clean room called as a function: `mri_vol2surf` twice (`larmorx-fs-cortex`), `mri_concat` and
//! `mri_segstats` (`larmorx-fs-volumes`).

use std::fs::OpenOptions;
use std::io::Write;

use larmorx_fs_core::files::path_of;
use larmorx_fs_core::strings::file_name_only;
use larmorx_fs_core::{Environment, Process, Stop, system};

use crate::frame::{
    Asked, as_given, asked, installed, lacking, line, make_folder, programs, refuse, there,
    undefined, unrecognized, untraced, unused, value, word, words,
};
use crate::shell::{date, uname, why};
use crate::steps::{Stream, launch};

const VERSION: &[u8] = b"pctsurfcon 8.2.0";
const USAGE: &[u8] = include_bytes!("usage.txt");
/// The help's text after the usage.
const HELP: &[u8] = include_bytes!("help.txt");

struct Options {
    /// The subject's name, by its words: a registration may give none or several.
    subject: Vec<Vec<u8>>,
    volume: Vec<u8>,
    moving: Option<Vec<u8>>,
    registration: Option<Vec<u8>>,
    name: Vec<u8>,
    mask: bool,
    left: bool,
    right: bool,
    /// How far outside the surface the grey matter is read: a part of the thickness, or millimetres.
    part: Option<Vec<u8>>,
    outside: Option<Vec<u8>>,
    inside: Vec<u8>,
    ending: &'static str,
    reading: &'static str,
    negative: bool,
    pial: bool,
    temporary: Option<Vec<u8>>,
    cleanup: bool,
    log: bool,
}

/// The program.
pub(crate) fn program(p: &mut Process, argv: &[Vec<u8>]) -> Result<i32, Stop> {
    let args = argv.get(1..).unwrap_or_default();
    if args.is_empty() {
        p.put_out(USAGE);
        return Ok(1);
    }
    match asked(p, args, Asked::Version) {
        Some(Asked::Version) => {
            line(p, &[VERSION]);
            return Ok(0);
        }
        Some(Asked::Help) => {
            p.put_out(&[USAGE, HELP].concat());
            return Ok(1);
        }
        None => {}
    }
    let home = installed(p, true)?;
    let o = parse(p, args)?;
    let run = Run::new(p, o)?;
    as_given(p, args);
    run.go(p, home.as_deref())
}

fn parse(p: &mut Process, args: &[Vec<u8>]) -> Result<Options, Stop> {
    let mut o = Options {
        subject: Vec::new(),
        volume: b"rawavg".to_vec(),
        moving: None,
        registration: None,
        name: b"w-g.pct".to_vec(),
        mask: true,
        left: true,
        right: true,
        part: None,
        outside: None,
        inside: b"1".to_vec(),
        ending: "mgh",
        reading: "trilinear",
        negative: false,
        pial: false,
        temporary: None,
        cleanup: true,
        log: true,
    };
    let mut rest = args.iter();
    while let Some(flag) = rest.next() {
        let mut given = |p: &mut Process| value(p, flag, &mut rest);
        match &flag[..] {
            b"--s" => {
                let name = given(p)?;
                let end = name.iter().rposition(|&c| c != b'/').map_or(0, |k| k + 1);
                o.subject = vec![file_name_only(&name[..end])];
            }
            b"--fsvol" => o.volume = given(p)?,
            b"--mov" => {
                let name = given(p)?;
                o.moving = Some(is_there(p, name)?);
            }
            b"--reg" => {
                let name = given(p)?;
                let name = is_there(p, name)?;
                o.subject = subject_of(&name);
                o.registration = Some(name);
            }
            b"--b" => o.name = given(p)?,
            b"--no-mask" => o.mask = false,
            b"--lh-only" | b"--no-rh" => o.right = false,
            b"--rh-only" | b"--no-lh" => o.left = false,
            b"--gm-proj-frac" => o.part = Some(given(p)?),
            b"--gm-proj-abs" => o.outside = Some(given(p)?),
            b"--wm-proj-abs" => o.inside = given(p)?,
            b"--mgh" => o.ending = "mgh",
            b"--mgz" => o.ending = "mgz",
            b"--nii.gz" => o.ending = "nii.gz",
            b"--nearest" => o.reading = "nearest",
            b"--trilin" | b"--trilinear" => o.reading = "trilinear",
            b"--neg" => o.negative = true,
            b"--pos" => o.negative = false,
            b"--pial" => o.pial = true,
            b"--tmp" | b"--tmpdir" => {
                o.temporary = Some(given(p)?);
                o.cleanup = false;
            }
            b"--nocleanup" => o.cleanup = false,
            b"--nolog" => o.log = false,
            b"--debug" => untraced(p, "pctsurfcon"),
            _ => return Err(unrecognized(p, flag, args)),
        }
    }
    Ok(o)
}

fn is_there(p: &mut Process, name: Vec<u8>) -> Result<Vec<u8>, Stop> {
    if there(&name) {
        return Ok(name);
    }
    Err(refuse(p, &[b"ERROR: cannot find ", &name]))
}

/// The subject a registration names: in a `.lta` what stands after the word `subject`, else the first line.
fn subject_of(name: &[u8]) -> Vec<Vec<u8>> {
    let text = std::fs::read(path_of(name)).unwrap_or_default();
    let words = |line: &[u8]| -> Vec<Vec<u8>> {
        let words = line.split(|&c| matches!(c, b' ' | b'\t' | b'\r'));
        words
            .filter(|w| !w.is_empty())
            .map(<[u8]>::to_vec)
            .collect()
    };
    let mut lines = text.split(|&c| c == b'\n').map(words);
    if !name.ends_with(b".lta") {
        return lines.next().unwrap_or_default();
    }
    let named = lines.filter(|l| l.first().is_some_and(|w| w == b"subject"));
    named
        .filter_map(|mut l| (l.len() > 1).then(|| l.swap_remove(1)))
        .collect()
}

/// A run after its checks.
struct Run {
    o: Options,
    subject: Vec<u8>,
    subjects: Vec<u8>,
    moving: Vec<u8>,
    log: Option<Vec<u8>>,
}

impl Run {
    fn new(p: &mut Process, mut o: Options) -> Result<Run, Stop> {
        if o.subject.len() > 1 {
            p.put_err(b"if: Expression Syntax.\n");
            return Err(Stop::Exit(1));
        }
        let Some(subject) = o.subject.pop() else {
            return Err(refuse(p, &[b"ERROR: must spec a subject id"]));
        };
        let Some(subjects) = p.env.get("SUBJECTS_DIR").map(<[u8]>::to_vec) else {
            return Err(undefined(p, "SUBJECTS_DIR"));
        };
        let own = word(&[&subjects, b"/", &subject]);
        if !there(&own) {
            return Err(refuse(
                p,
                &[b"ERROR: cannot find ", &subject, b" in ", &subjects],
            ));
        }
        let moving = match o.moving.take() {
            Some(name) => name,
            None => is_there(p, word(&[&own, b"/mri/", &o.volume, b".mgz"]))?,
        };
        if o.part.is_some() && o.outside.is_some() {
            return Err(refuse(
                p,
                &[b"ERROR: cannot --gm-proj-abs and --gm-proj-frac"],
            ));
        }
        let log = o.log.then(|| word(&[&own, b"/scripts/pctsurfcon.log"]));
        Ok(Run {
            o,
            subject,
            subjects,
            moving,
            log,
        })
    }

    fn within(&self, part: &str) -> Vec<u8> {
        word(&[&self.subjects, b"/", &self.subject, b"/", part.as_bytes()])
    }

    /// Text in the log.
    fn logged(&self, text: &[u8]) -> std::io::Result<()> {
        let Some(name) = &self.log else {
            return Ok(());
        };
        let mut options = OpenOptions::new();
        let mut file = options.create(true).append(true).open(path_of(name))?;
        file.write_all(text)
    }

    /// A line printed and logged.
    fn tell(&self, p: &mut Process, parts: &[&[u8]]) {
        let text = [&word(parts)[..], b"\n"].concat();
        p.put_out(&text);
        let _ = self.logged(&text);
    }

    fn go(&self, p: &mut Process, home: Option<&[u8]>) -> Result<i32, Stop> {
        let temporary = match &self.o.temporary {
            Some(name) => name.clone(),
            None => {
                let own = format!("surf/tmp.pctsurfcon.{}", std::process::id());
                unused(self.within(&own))
            }
        };
        make_folder(p, &temporary);
        let shown = self.log.clone().unwrap_or_else(|| b"/dev/null".to_vec());
        if let Some(name) = &self.log
            && there(name)
        {
            let old = word(&[name, b".old"]);
            let _ = std::fs::rename(path_of(name), path_of(&old));
        }
        line(p, &[&word(&[b"Log file is ", &shown])]);
        if let Err(e) = self.logged(b"Logfile for pctsurfcon\n") {
            let text = [&shown[..], b": ", why(&e).as_bytes(), b".\n"].concat();
            p.put_err(&text);
            return Err(Stop::Exit(1));
        }
        let now = p.now();
        let now = date(p, now);
        self.tell(p, &[&now]);
        self.tell(p, &[b"setenv SUBJECTS_DIR ", &self.subjects]);
        let here = system::working_directory().unwrap_or_default();
        self.tell(p, &[b"cd ", &here]);
        // (without its arguments: observed)
        let own = home.map_or_else(
            || b"pctsurfcon".to_vec(),
            |h| word(&[h, b"/bin/pctsurfcon"]),
        );
        self.tell(p, &[&own]);
        self.tell(p, &[VERSION]);
        self.tell(p, &[&uname()]);
        self.tell(p, &[b"FREESURFER_HOME ", home.unwrap_or_default()]);
        let mut env = programs(p);
        env.set(b"SUBJECTS_DIR", &self.subjects);
        for (side, wanted) in [("lh", self.o.left), ("rh", self.o.right)] {
            if wanted {
                self.hemisphere(p, side, &temporary, &env)?;
            }
        }
        if self.o.cleanup {
            self.tell(p, &[b"Cleaning up"]);
            let _ = std::fs::remove_dir_all(path_of(&temporary));
        }
        Ok(0)
    }

    fn hemisphere(
        &self,
        p: &mut Process,
        side: &str,
        temporary: &[u8],
        env: &Environment,
    ) -> Result<(), Stop> {
        let o = &self.o;
        let own =
            |name: &str| [temporary, format!("/{side}.{name}.{}", o.ending).as_bytes()].concat();
        let (white, grey) = (own("wm"), own("gm"));
        let sampled = |to: &[u8], how: [Vec<u8>; 2], first: bool| {
            let mut argv = words(&["mri_vol2surf", "--mov"]);
            argv.push(self.moving.clone());
            argv.extend(words(&[
                "--hemi",
                side,
                "--noreshape",
                "--interp",
                o.reading,
            ]));
            // (the script gives the two in another order)
            let to = [b"--o".to_vec(), to.to_vec()];
            let (a, b) = if first { (how, to) } else { (to, how) };
            argv.extend(a);
            argv.extend(b);
            match &o.registration {
                Some(name) => argv.extend([b"--reg".to_vec(), name.clone()]),
                None => argv.extend([b"--regheader".to_vec(), self.subject.clone()]),
            }
            if o.mask {
                argv.extend(words(&["--cortex"]));
            }
            if o.pial {
                argv.extend(words(&["--surf", "pial"]));
            }
            argv
        };
        let inside = [b"--projdist".to_vec(), word(&[b"-", &o.inside])];
        step(p, &sampled(&white, inside, true), env)?;
        let outside = match (&o.outside, &o.part) {
            (Some(mm), _) => [b"--projdist".to_vec(), mm.clone()],
            (None, part) => {
                let part = part.clone().unwrap_or_else(|| b"0.3".to_vec());
                [b"--projfrac".to_vec(), part]
            }
        };
        step(p, &sampled(&grey, outside, false), env)?;
        let result = [
            &self.within("surf")[..],
            b"/",
            side.as_bytes(),
            b".",
            &o.name,
            b".",
            o.ending.as_bytes(),
        ]
        .concat();
        let mut argv = vec![b"mri_concat".to_vec(), white, grey];
        let by = if o.negative { "-100" } else { "100" };
        argv.extend(words(&["--paired-diff-norm", "--mul", by, "--o"]));
        argv.push(result.clone());
        step(p, &argv, env)?;
        let table = [
            &self.within("stats")[..],
            b"/",
            side.as_bytes(),
            b".",
            &o.name,
            b".stats",
        ]
        .concat();
        let mut argv = vec![
            b"mri_segstats".to_vec(),
            b"--in".to_vec(),
            result,
            b"--annot".to_vec(),
            self.subject.clone(),
        ];
        argv.extend(words(&[side, "aparc", "--sum"]));
        argv.extend([table, b"--snr".to_vec()]);
        step(p, &argv, env)
    }
}

/// A step: its command line, then the program with the script's own streams; nothing of either is logged. One that fails ends the script.
fn step(p: &mut Process, argv: &[Vec<u8>], env: &Environment) -> Result<(), Stop> {
    let shown: Vec<&[u8]> = argv.iter().map(Vec::as_slice).collect();
    line(p, &shown);
    p.flush();
    let mode = p.mode();
    let ended = launch(argv, env, mode, |from, text| match from {
        Stream::Out => p.put_out(text),
        Stream::Err => p.put_err(text),
    });
    let Some(ended) = ended else {
        return Err(lacking(p, argv));
    };
    // (what the script's shell says of a program that crashed)
    match ended.signal() {
        Some(11) => p.put_err(b"Segmentation fault\n"),
        Some(6) => p.put_err(b"Abort\n"),
        _ => {}
    }
    for n in ended.notices {
        p.note(n.defect, n.detail);
    }
    if ended.status == 0 {
        Ok(())
    } else {
        Err(Stop::Exit(1))
    }
}
