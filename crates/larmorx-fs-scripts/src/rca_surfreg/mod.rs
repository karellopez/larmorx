// SPDX-License-Identifier: Apache-2.0
//! `rca-surfreg` (`specs/rca-surfreg.md`): each hemisphere's sphere registered to the folding atlas.
//!
//! The work is `mris_register`'s, a clean room of `larmorx-fs-surfaces` called as a function; the rest is the script: which hemispheres
//! need it, the options that files give, the log, the link by the name `?h.fsaverage.sphere.reg`.

mod options;

use larmorx_core::defects::{FS_2136, FS_2137, FS_2138, FS_2512, FS_2513};
use larmorx_fs_core::files::path_of;
use larmorx_fs_core::{Environment, Process, Stop, system};

use crate::experts::{self, Experts};
use crate::frame::{
    Asked, Frame, LogName, VERSION, as_given, asked, installed, line, refuse, there, undefined,
};
use crate::shell::{number, outdated, whole, why};
use options::{ATLAS, Options, count, parse};

const PROGRAM: &str = "rca-surfreg";
const USAGE: &str = include_str!("usage.txt");
/// The options' file of FreeSurfer's version 8, in its folder.
const V8: &[u8] = b"/etc/global-expert-options.v8.txt";

/// The program.
pub(crate) fn program(p: &mut Process, argv: &[Vec<u8>]) -> Result<i32, Stop> {
    let args = argv.get(1..).unwrap_or_default();
    let home = installed(p)?;
    if args.is_empty() {
        usage(p, home.as_deref());
        return Ok(1);
    }
    match asked(p, args, Asked::Help) {
        Some(Asked::Help) => {
            usage(p, home.as_deref());
            line(p, &[VERSION]);
            return Ok(1);
        }
        Some(Asked::Version) => {
            line(p, &[VERSION]);
            return Ok(0);
        }
        None => {}
    }
    let o = parse(p, args)?;
    let work = Work::new(p, o, home)?;
    as_given(p, args);
    work.run(p, args)
}

fn usage(p: &mut Process, home: Option<&[u8]>) {
    let (before, after) = USAGE.split_once("$FREESURFER_HOME").unwrap_or((USAGE, ""));
    let home = home.unwrap_or(b"$FREESURFER_HOME");
    p.put_out(&[before.as_bytes(), home, after.as_bytes()].concat());
}

/// What the script has to do.
struct Work {
    o: Options,
    home: Option<Vec<u8>>,
    subject: Vec<u8>,
    subjects: Vec<u8>,
    /// The programs' threads, as their options have them.
    threads: Vec<u8>,
    /// The options that files give the program.
    more: Vec<Vec<u8>>,
}

impl Work {
    /// The checks before anything is written.
    fn new(p: &mut Process, mut o: Options, home: Option<Vec<u8>>) -> Result<Work, Stop> {
        let Some(subject) = o.subject.take() else {
            return Err(refuse(p, &[b"ERROR: must spec subject"]));
        };
        let given = o.subjects.take();
        let given = given.or_else(|| p.env.get("SUBJECTS_DIR").map(<[u8]>::to_vec));
        let Some(subjects) = given else {
            return Err(undefined(p, "SUBJECTS_DIR"));
        };
        let within = |name: &[u8]| [&subjects[..], b"/", name].concat();
        if !there(&within(&subject)) {
            return Err(refuse(p, &[b"ERROR: cannot find ", &subject]));
        }
        if let Some(base) = &o.base
            && !there(&within(base))
        {
            let reproduce = p.mode().reproduce();
            let told = ["the base is named", "the subject is named"];
            p.note(&FS_2512, told[usize::from(reproduce)]);
            let named = if reproduce { &subject } else { base };
            return Err(refuse(p, &[b"ERROR: cannot find ", named]));
        }
        let more = more(p, &mut o, home.as_deref(), &subjects)?;
        let threads = threads(p, &o)?;
        let mut work = Work {
            o,
            home,
            subject,
            subjects,
            threads,
            more,
        };
        work.atlases(p)?;
        Ok(work)
    }

    /// The atlases' folder: FreeSurfer's own when none is given.
    fn atlases(&mut self, p: &mut Process) -> Result<(), Stop> {
        if self.o.atlases.is_some() || self.o.josa {
            return Ok(());
        }
        let Some(home) = &self.home else {
            return Err(refuse(
                p,
                &[
                    b"ERROR: FREESURFER_HOME is not set: the folding atlas is read from its folder average (or from --tif-path)",
                ],
            ));
        };
        self.o.atlases = Some([&home[..], b"/average"].concat());
        Ok(())
    }

    /// The hemispheres asked for.
    fn sides(&self) -> Vec<&'static str> {
        self.o.side.map_or(vec!["lh", "rh"], |side| vec![side])
    }

    fn folder(&self, name: &[u8], part: &str) -> Vec<u8> {
        [&self.subjects[..], b"/", name, b"/", part.as_bytes()].concat()
    }

    /// A surface's file of this subject or of the base.
    fn surface(&self, name: &[u8], side: &str, surface: &str) -> Vec<u8> {
        let file = format!("/{side}.{surface}");
        [&self.folder(name, "surf")[..], file.as_bytes()].concat()
    }

    fn run(&self, p: &mut Process, args: &[Vec<u8>]) -> Result<i32, Stop> {
        let mut f = Frame::new(p, PROGRAM, "Rca-Surfreg");
        match &self.o.log {
            LogName::Own => {
                let own = [b"/rca-surfreg.", &f.log_stamp()[..]].concat();
                f.log_to([&self.folder(&self.subject, "scripts")[..], &own].concat())?;
            }
            LogName::Given(name) => f.log_to(name.clone())?,
            LogName::No => {}
        }
        f.head(self.home.as_deref(), &self.subjects, args);
        let env = self.environment(f.p);
        if self.o.josa {
            let argv = self.josa();
            f.show(&argv);
            if !self.o.dry {
                f.step(&argv, &env)?;
            }
        } else {
            for side in self.sides() {
                self.hemisphere(&mut f, side, &env)?;
            }
        }
        f.tail();
        Ok(0)
    }

    /// The programs' environment.
    fn environment(&self, p: &Process) -> Environment {
        let mut env = p.env.clone();
        env.set(b"SUBJECTS_DIR", &self.subjects);
        env.set(b"OMP_NUM_THREADS", &self.threads);
        env.set(b"FS_OMP_NUM_THREADS", &self.threads);
        // (the script's shell sets both)
        for (name, value) in [
            ("USER", system::effective_user()),
            ("HOST", system::host_name()),
        ] {
            if let Some(value) = value.filter(|_| !env.is_set(name)) {
                env.set(name.as_bytes(), &value);
            }
        }
        env
    }

    /// One hemisphere (§5).
    fn hemisphere(&self, f: &mut Frame, side: &str, env: &Environment) -> Result<(), Stop> {
        f.tell(&[b"#--------------------------------------------"]);
        let now = f.p.now();
        let now = crate::shell::date(f.p, now);
        f.tell(&[b"#@# Surf Reg ", side.as_bytes(), b" ", &now]);
        let made = self.surface(&self.subject, side, "sphere.reg");
        let from = match &self.o.base {
            Some(base) => self.surface(base, side, "sphere.reg"),
            None => self.surface(&self.subject, side, "sphere"),
        };
        let own = |name| self.surface(&self.subject, side, name);
        let sources = [own("curv"), own("sulc"), own("smoothwm"), from.clone()];
        if !self.o.force && !outdated(&made, &sources) {
            return Ok(());
        }
        let argv = self.command(f.p, side, from, made);
        f.show(&argv);
        if self.o.dry {
            return Ok(());
        }
        f.step(&argv, env)?;
        self.linked(f, side, env)
    }

    /// `mris_register`'s command line.
    fn command(&self, p: &mut Process, side: &str, from: Vec<u8>, made: Vec<u8>) -> Vec<Vec<u8>> {
        let mut argv = words(&["mris_register", "-curv", "-threads"]);
        argv.push(self.threads.clone());
        if self.o.unfold {
            argv.extend(words(&["-remove_negative", "1"]));
        }
        if self.o.base.is_some() {
            argv.extend(words(&["-nosulc", "-norot"]));
        }
        let mut more = self.more.clone();
        if p.mode().fix() || more.is_empty() {
            argv.append(&mut more);
        }
        argv.push(from);
        argv.append(&mut more);
        let atlases = self.o.atlases.as_deref().unwrap_or_default();
        let atlas = self.o.atlas.as_deref().unwrap_or(ATLAS);
        argv.push([atlases, b"/", side.as_bytes(), b".", atlas].concat());
        argv.push(made);
        argv
    }

    /// The registration by a neural network, which larmorx does not have.
    fn josa(&self) -> Vec<Vec<u8>> {
        let mut argv = words(&["josareg", "--s"]);
        argv.push(self.subject.clone());
        argv.extend(words(&["--threads"]));
        argv.push(self.threads.clone());
        argv.extend(words(&["--no-post", "--links"]));
        argv.extend(self.o.side.map(|side| format!("--{side}").into_bytes()));
        if self.o.force {
            argv.extend(words(&["--force"]));
        }
        argv.extend(self.more.iter().cloned());
        argv
    }

    /// The registered sphere by its other name, a link beside it.
    fn linked(&self, f: &mut Frame, side: &str, env: &Environment) -> Result<(), Stop> {
        let folder = self.folder(&self.subject, "surf");
        match f.folders.enter(&folder) {
            Ok(text) => f.p.put_out(&text),
            Err(text) => {
                f.p.put_err(&text);
                return Err(Stop::Exit(1));
            }
        }
        let end = env.get("FS_GII").unwrap_or_default();
        let target = [side.as_bytes(), b".sphere.reg", end].concat();
        let name = [side.as_bytes(), b".fsaverage.sphere.reg", end].concat();
        let mut argv = words(&["ln", "-sf"]);
        argv.extend([target.clone(), name.clone()]);
        f.show(&argv);
        let link = link(&folder, &target, &name);
        let text = link.as_ref().err().map_or(&b""[..], Vec::as_slice);
        let logged = f.tee(text);
        if self.scattered(f) && !logged {
            return Err(f.failed());
        }
        if link.is_err() {
            return Err(f.failed());
        }
        let text = f.folders.leave();
        f.p.put_out(&text);
        Ok(())
    }

    /// Whether the log's name leads elsewhere from the subject's folder (FS-2513).
    fn scattered(&self, f: &mut Frame) -> bool {
        let relative = match &self.o.log {
            LogName::Own => !whole(&self.subjects),
            LogName::Given(name) => !whole(name),
            LogName::No => false,
        };
        if relative {
            let told = [
                "the log in the folder the script starts in",
                "the log read from the subject's folder",
            ];
            f.p.note(&FS_2513, told[usize::from(f.p.mode().reproduce())]);
        }
        relative
    }
}

fn words(texts: &[&str]) -> Vec<Vec<u8>> {
    texts.iter().map(|t| t.as_bytes().to_vec()).collect()
}

/// The options that the options' files give the program that is run (§3).
fn more(
    p: &mut Process,
    o: &mut Options,
    home: Option<&[u8]>,
    subjects: &[u8],
) -> Result<Vec<Vec<u8>>, Stop> {
    let program = if o.josa {
        "rca-josareg"
    } else {
        "mris_register"
    };
    let mut names = Vec::new();
    let v8 = p.env.get("FS_V8_XOPTS").unwrap_or(b"1");
    let v8 = match number(v8) {
        _ if v8.is_empty() => 0,
        Ok(n) => n,
        Err(text) => {
            p.put_err(format!("{text}\n").as_bytes());
            return Err(Stop::Exit(1));
        }
    };
    if v8 != 0 {
        let folder = match (p.env.get("FREESURFER"), home) {
            (Some(own), _) => Some(own.to_vec()),
            (None, _) if p.mode().reproduce() => {
                p.note(&FS_2136, "FreeSurfer's end");
                return Err(undefined(p, "FREESURFER"));
            }
            (None, Some(home)) => {
                p.note(&FS_2136, "FREESURFER_HOME taken for FREESURFER");
                Some(home.to_vec())
            }
            // (version 8.2.0's file has no options for these programs: the script prints none)
            (None, None) => None,
        };
        names.extend(folder.map(|f| [&f[..], V8].concat()));
    }
    let everywhere = [subjects, b"/global-expert-options.txt"].concat();
    if there(&everywhere) {
        names.push(everywhere);
    }
    let mut files = Vec::new();
    for name in names {
        if !there(&name) {
            let text = [b"ERROR: cannot find ", &name[..]].concat();
            if p.mode().fix() {
                p.note(&FS_2137, "the message, status 1");
                return Err(refuse(p, &[&text]));
            }
            p.note(&FS_2137, "the message as options");
            return Ok(text.split(|&c| c == b' ').map(<[u8]>::to_vec).collect());
        }
        match Experts::read(&name) {
            Ok(found) => files.push(found),
            Err(e) => {
                let text = [b"cat: ", &name[..], b": ", why(&e).as_bytes(), b"\n"].concat();
                p.put_err(&text);
            }
        }
    }
    files.extend(o.experts.take());
    let more = experts::options(p, &files, program);
    if !more.is_empty() && !o.josa {
        let told = ["before the sphere's name", "after the sphere's name"];
        p.note(&FS_2138, told[usize::from(p.mode().reproduce())]);
    }
    Ok(more)
}

/// The programs' threads: `--threads`, or 1 (by default larmorx's own count first).
fn threads(p: &mut Process, o: &Options) -> Result<Vec<u8>, Stop> {
    if let Some(given) = &o.threads {
        if o.dry && p.mode().reproduce() {
            return Ok(given.clone());
        }
        return count(p, given).map(|n| n.to_string().into_bytes());
    }
    let own = p
        .env
        .non_empty("OMP_NUM_THREADS")
        .filter(|_| p.mode().fix());
    let own = own.and_then(|n| std::str::from_utf8(n).ok()?.parse::<u16>().ok());
    Ok(own.unwrap_or(1).max(1).to_string().into_bytes())
}

/// `ln -sf`: a link `name` in `folder` to the file `target` beside it, or what `ln` says when it cannot be made. Where links are not to
/// be had (a Windows account without the right to make them) the name gets a copy of the file.
fn link(folder: &[u8], target: &[u8], name: &[u8]) -> Result<(), Vec<u8>> {
    let mut at = path_of(folder).join(path_of(name));
    let mut shown = name.to_vec();
    if at.is_dir() {
        // (a folder of this name gets the link inside)
        at.push(path_of(target));
        shown.extend([b"/", target].concat());
    }
    let old = std::fs::symlink_metadata(&at).is_ok();
    let made = (if old {
        std::fs::remove_file(&at)
    } else {
        Ok(())
    })
    .and_then(|()| symbolic(folder, target, &at));
    made.map_err(|e| {
        let what: &[u8] = b"ln: failed to create symbolic link '";
        [what, &shown, b"': ", why(&e).as_bytes(), b"\n"].concat()
    })
}

#[cfg(unix)]
fn symbolic(_: &[u8], target: &[u8], at: &std::path::Path) -> std::io::Result<()> {
    std::os::unix::fs::symlink(path_of(target), at)
}

#[cfg(windows)]
fn symbolic(folder: &[u8], target: &[u8], at: &std::path::Path) -> std::io::Result<()> {
    std::os::windows::fs::symlink_file(path_of(target), at)
        .or_else(|_| std::fs::copy(path_of(folder).join(path_of(target)), at).map(drop))
}
