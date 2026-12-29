// SPDX-License-Identifier: Apache-2.0
//! `mris_preproc` (`specs/mris_preproc.md`): a map of each subject taken to a common surface, all of them in one file for a group's
//! statistics; a script of FreeSurfer's programs.
//!
//! [`options`] reads the command line, [`sessions`] finds FS-FAST's volumes; [`Script`] makes the script's steps, each a program of
//! larmorx's clean rooms called as a function ([`crate::steps`]); nothing else is started. The subjects' maps go through the script's
//! temporary folder, as in FreeSurfer, so that `--nocleanup` leaves the same files.

mod options;
mod sessions;

use std::collections::{BTreeMap, HashSet};
use std::fs::OpenOptions;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, mpsc};
use std::time::SystemTime;

use larmorx_core::defects::{
    Defect, FS_1274, FS_1277, FS_2375, FS_2394, FS_2395, FS_2396, FS_2397, FS_2398, UpstreamDefects,
};
use larmorx_fs_core::clib::strerror;
use larmorx_fs_core::files::{Here, path_of};
use larmorx_fs_core::io::errno_of;
use larmorx_fs_core::romp::thread_count;
use larmorx_fs_core::version::BUILD_STAMP;
use larmorx_fs_core::{Environment, Process, Stop, system};

use crate::script::{
    Log, also, date, folder_of, installed, listed, make_folder, uname, with, words,
};
use crate::shared::Shared;
use crate::speech::{refuse, say, told};
use crate::steps::{Notices, launch};
use options::{Kind, Options, PAIRS, parse};

const PROGRAM: &str = "mris_preproc";
const VERSION: &[u8] = b"mris_preproc 8.2.0\n";
const USAGE: &[u8] = include_bytes!("usage.txt");
const HELP: &[u8] = include_bytes!("help.txt");

/// The lines between the script's steps.
const RULE: &[u8] = b"-----------------------";
const LONG_RULE: &[u8] = b"---------------------------------------------------";

/// The program.
pub(crate) fn program(p: &mut Process, argv: &[Vec<u8>]) -> Result<i32, Stop> {
    let args = argv.get(1..).unwrap_or_default();
    if args.is_empty() {
        p.put_out(USAGE);
        return Ok(1);
    }
    if asked(p, args, "--help") {
        p.put_out(USAGE);
        p.put_out(HELP);
        return Ok(1);
    }
    if asked(p, args, "--version") {
        p.put_out(VERSION);
        return Ok(0);
    }
    if p.mode().reproduce() {
        installed(p)?;
    }
    let mut o = parse(p, args)?;
    let people = checked(p, &mut o)?;
    if args
        .iter()
        .any(|a| a.is_empty() || a.iter().any(|c| b" \t*?[]{}$`\"'\\".contains(c)))
    {
        p.note(&FS_1277, "every name as given");
    }
    Script::begin(p, &o, args, &people)?.go()
}

/// Whether the usage or the version is asked for: by the option, in FreeSurfer's script by any word that holds it.
fn asked(p: &mut Process, args: &[Vec<u8>], option: &str) -> bool {
    let option = option.as_bytes();
    if args.iter().any(|a| a == option) {
        return true;
    }
    let inside = |a: &Vec<u8>| a.windows(option.len()).any(|w| w == option);
    args.iter().any(inside)
        && told(
            p,
            &FS_1274,
            "a word that holds the option taken for it",
            "the option alone",
        )
}

/// A subject, or a subject's mirrored self, and its file of values where it is a measure or made before.
struct Person {
    name: Vec<u8>,
    file: Option<Vec<u8>>,
}

/// The script's checks (§1), and the subjects in their order.
fn checked(p: &mut Process, o: &mut Options) -> Result<Vec<Person>, Stop> {
    sessions::taken(p, o)?;
    let volumes = !o.volumes.is_empty();
    let measured = o.measure.is_some() || o.cached.is_some();
    let surfaces = measured || !o.files.is_empty() || o.surface.is_some();
    let along = o.part.is_some() || o.most.is_some() || o.mean_along.is_some();
    let mut held = |wrong: bool, text: &str| match wrong {
        true => Err(refuse(p, &[b"ERROR: ", text.as_bytes()])),
        false => Ok(()),
    };
    held(o.listed && volumes, "do not use both --f and --iv ")?;
    held(o.listed && o.grouped, "do not use both --f and --fsgd ")?;
    held(volumes && o.grouped, "do not use both --iv and --fsgd ")?;
    held(o.subjects.is_empty(), "no subjects specified")?;
    held(o.source_side.is_none(), "no source hemi specified")?;
    held(o.target_side.is_none(), "no  hemi specified")?;
    held(!o.cache_only && o.out.is_none(), "no output specified")?;
    let folder = match &o.folder {
        Some(f) if !f.is_empty() => f.clone(),
        given => {
            // (the script's shell)
            p.put_err(match given {
                None => b"SUBJECTS_DIR: Undefined variable.\n",
                Some(_) => b"if: Missing file name.\n",
            });
            return Err(Stop::Exit(1));
        }
    };
    if !path_of(&folder).exists() {
        return Err(refuse(p, &[b"ERROR: cannot find ", &folder]));
    }
    if !path_of(&[&folder[..], b"/", &o.target].concat()).exists() {
        let text: [&[u8]; 4] = [b"ERROR: cannot find ", &o.target, b" in ", &folder];
        return Err(refuse(p, &text));
    }
    let mut held = |wrong: bool, text: &str| match wrong {
        true => Err(refuse(p, &[b"ERROR: ", text.as_bytes()])),
        false => Ok(()),
    };
    held(!volumes && !surfaces, "no input specified")?;
    held(
        volumes && surfaces,
        "cannot use both surface and volume sources",
    )?;
    held(
        along && !volumes,
        "can only use projfrac with volume-based sources",
    )?;
    held(o.mean && o.spread, "cannot specify both --mean and --std")?;
    held(
        measured && !o.files.is_empty(),
        "cannot specify both --meas and --is",
    )?;
    held(
        o.measure.is_some() && o.cached.is_some(),
        "cannot specify both --meas and --cache-in",
    )?;
    let many = o.subjects.len();
    let given = o.volumes.len();
    let text =
        format!("number of input volumes ({given}) does not equal number of subjects ({many})");
    held(volumes && given != many, &text)?;
    let files = o.files.len();
    let text = format!("number of input surfaces ({files}) does not equal number of subjects");
    held(files > 0 && files != many, &text)?;
    held(
        o.pairs[0] && !o.mirrored && many % 2 == 1,
        "need an even number of subjects with --paired-diff",
    )?;
    let people = present(p, o, &folder)?;
    let mut held = |wrong: bool, text: &str| match wrong {
        true => Err(refuse(p, &[b"ERROR: ", text.as_bytes()])),
        false => Ok(()),
    };
    held(
        o.source_fwhm.is_some() && o.source_steps.is_some(),
        "cannot specify both --fwhm-src and --niters-src",
    )?;
    held(
        o.fwhm.is_some() && o.steps.is_some(),
        "cannot specify both --fwhm-targ and --niters-targ",
    )?;
    let ways = [
        ("--projfrac", o.part.is_some()),
        ("--projfrac-max", o.most.is_some()),
        ("--projfrac-avg", o.mean_along.is_some()),
    ];
    for (a, b) in [(0, 1), (0, 2), (1, 2)] {
        let text = format!("cannot specify {} and {}", ways[a].0, ways[b].0);
        held(ways[a].1 && ways[b].1, &text)?;
    }
    let resized: [&[u8]; 4] = [b"area", b"area.mid", b"area.pial", b"volume"];
    if o.measure
        .as_ref()
        .is_some_and(|m| resized.contains(&&m[..]))
        && !o.no_jacobian
    {
        say(p, &[b"INFO: turning on jacobican correction"]);
        o.jacobian = true;
    }
    Ok(people)
}

/// The subjects, each with its folder and what is read of it there.
fn present(p: &mut Process, o: &Options, folder: &[u8]) -> Result<Vec<Person>, Stop> {
    let mirrored = |s: &[u8]| [s, b"/xhemi"].concat();
    let right_first = o.source_side.as_deref() == Some(b"rh");
    let names: Vec<Vec<u8>> = o
        .subjects
        .iter()
        .flat_map(|s| match (o.mirrored, o.mirrored_only) {
            (false, _) => vec![s.clone()],
            (_, true) => vec![mirrored(s)],
            _ if right_first => vec![mirrored(s), s.clone()],
            _ => vec![s.clone(), mirrored(s)],
        })
        .collect();
    say(p, &[format!("nsubjects = {}", names.len()).as_bytes()]);
    let given = o.volumes.len().max(o.files.len());
    let short = given > 0 && given < names.len();
    if short
        && !told(
            p,
            &FS_2375,
            "the shell's end where they run out",
            "an error",
        )
    {
        let text: &[u8] = match o.volumes.is_empty() {
            true => b"ERROR: --xhemi needs a file of --is for each subject and for its mirrored self, in the order of the subjects",
            false => b"ERROR: --xhemi cannot be used with volumes: a volume's registration is the subject's, not its mirrored self's",
        };
        return Err(refuse(p, &[text]));
    }
    let side = o.source_side.as_deref().unwrap_or_default();
    let mut people = Vec::new();
    for (k, name) in names.into_iter().enumerate() {
        let own = [folder, b"/", &name].concat();
        if !path_of(&own).exists() {
            return Err(refuse(p, &[b"ERROR: cannot find ", &own]));
        }
        let mut file = None;
        if let Some(m) = &o.measure {
            let from = o.measures.as_ref().unwrap_or(&o.surfaces);
            let own = [&own[..], b"/", from, b"/", side, b".", m].concat();
            file = Some(own);
        } else if let Some(m) = &o.cached {
            let parts: [&[u8]; 8] = [&own, b"/", &o.surfaces, b"/", side, b".", m, b"."];
            file = Some([&parts.concat()[..], o.ending.as_bytes()].concat());
        }
        if let Some(name) = &file
            && !path_of(name).exists()
        {
            let other = match o.codes && o.cached.is_none() {
                true => ending_found(p, name),
                false => None,
            };
            if other.is_none() {
                return Err(refuse(p, &[b"ERROR: cannot find ", name]));
            }
            file = other;
        }
        if let Some(v) = o.volumes.get(k) {
            if v.subject != name {
                let number = format!("ERROR: subject mismatch for input {} (", k + 1);
                let text: [&[u8]; 5] = [number.as_bytes(), &v.subject, b" vs ", &name, b")"];
                return Err(refuse(p, &text));
            }
        } else if !o.volumes.is_empty() {
            p.put_err(b"irplist: Subscript out of range.\n");
            return Err(Stop::Exit(1));
        }
        people.push(Person { name, file });
    }
    Ok(people)
}

/// A label's codes under the names the usage promises (FS-2398).
fn ending_found(p: &mut Process, name: &[u8]) -> Option<Vec<u8>> {
    let names = ["annot", "mgz"].map(|e| [name, b".", e.as_bytes()].concat());
    let found = names.into_iter().find(|n| path_of(n).exists())?;
    (!told(p, &FS_2398, "its file not found", "its file found")).then_some(found)
}

/// A step of the script: a program with its arguments, or a file copied.
struct Step {
    argv: Vec<Vec<u8>>,
}

/// What a step gave.
struct Done {
    status: i32,
    text: Vec<u8>,
    notices: Notices,
}

/// Something the script does for a subject.
enum Item {
    /// A line on standard output and in the log.
    Tell(Vec<u8>),
    /// A subject's first line: it ends with the date.
    Subject(Vec<u8>),
    /// A line on standard output alone.
    Say(Vec<u8>),
    /// The shell's own words.
    Shell(Vec<u8>),
    Note(&'static Defect, &'static str),
    Step(Step),
    /// The script's end, status 1.
    End,
}

/// What is said and made of a subject, known before the first step is made.
#[derive(Default)]
struct Plan {
    items: Vec<Item>,
    /// The files its steps write.
    made: Vec<Vec<u8>>,
    /// Its map.
    map: Option<Vec<u8>>,
}

impl Plan {
    fn apart(&mut self) {
        self.items.push(Item::Tell(b"\n\n".to_vec()));
    }

    fn step(&mut self, step: Step, to: Vec<u8>) {
        self.items.push(Item::Step(step));
        self.made.push(to);
    }

    /// The steps made, up to one that fails.
    fn done(
        &self,
        env: &Environment,
        mode: UpstreamDefects,
        shared: &Shared,
        between: &Between,
    ) -> Vec<Done> {
        let mut all = Vec::new();
        for item in &self.items {
            let Item::Step(step) = item else { continue };
            let mut text = Vec::new();
            let step = between.step(step);
            let (status, notices) = made(&step, env, mode, shared, |piece| {
                text.extend_from_slice(piece)
            });
            all.push(Done {
                status,
                text: between.said(text),
                notices,
            });
            if status != 0 {
                break;
            }
        }
        all
    }
}

/// A file as it was before a step that writes it.
struct Before {
    name: Vec<u8>,
    held: Option<(Vec<u8>, Option<SystemTime>)>,
}

impl Before {
    fn of(name: &[u8]) -> Before {
        let path = path_of(name);
        let when = || std::fs::metadata(&path).and_then(|m| m.modified()).ok();
        Before {
            name: name.to_vec(),
            held: std::fs::read(&path).ok().map(|text| (text, when())),
        }
    }

    /// The file made what it was.
    fn again(self) {
        let path = path_of(&self.name);
        let Some((text, when)) = self.held else {
            let _ = std::fs::remove_file(path);
            return;
        };
        if std::fs::write(&path, text).is_ok()
            && let (Some(when), Ok(file)) = (when, OpenOptions::new().append(true).open(&path))
        {
            let _ = file.set_modified(when);
        }
    }
}

/// Whether no subject's steps write what another's read or write (`own`: the file between, which each has for itself).
fn independent(plans: &[Plan], people: &[Person], o: &Options, own: &[u8]) -> bool {
    let read = people
        .iter()
        .filter_map(|p| p.file.as_ref())
        .chain(&o.files);
    let read: HashSet<&Vec<u8>> = read.collect();
    let mut written = HashSet::new();
    let mut made = plans.iter().flat_map(|p| &p.made).filter(|n| *n != own);
    made.all(|n| !read.contains(n) && written.insert(n))
}

/// The file between a volume and its map, by the name every subject's has in FreeSurfer's script: beside other subjects each has one of its
/// own, which gets that name in its turn.
struct Between {
    public: Vec<u8>,
    own: Vec<u8>,
}

impl Between {
    fn new(public: &[u8], k: usize) -> Between {
        let end = public
            .iter()
            .rposition(|&c| c == b'.')
            .unwrap_or(public.len());
        let number = format!(".of-{k}");
        Between {
            public: public.to_vec(),
            own: [&public[..end], number.as_bytes(), &public[end..]].concat(),
        }
    }

    /// A step with its own file.
    fn step(&self, step: &Step) -> Step {
        let named = |w: &Vec<u8>| {
            if *w == self.public {
                self.own.clone()
            } else {
                w.clone()
            }
        };
        Step {
            argv: step.argv.iter().map(named).collect(),
        }
    }

    /// A step's text with the name it is to have.
    fn said(&self, text: Vec<u8>) -> Vec<u8> {
        let mut to = Vec::with_capacity(text.len());
        let mut rest = &text[..];
        while let Some(at) = rest.windows(self.own.len()).position(|w| w == self.own) {
            to.extend_from_slice(&rest[..at]);
            to.extend_from_slice(&self.public);
            rest = &rest[at + self.own.len()..];
        }
        to.extend_from_slice(rest);
        to
    }

    /// The file given its name.
    fn named(&self) {
        let _ = std::fs::rename(path_of(&self.own), path_of(&self.public));
    }

    fn removed(&self) {
        let _ = std::fs::remove_file(path_of(&self.own));
    }
}

struct Script<'a> {
    p: &'a mut Process,
    o: &'a Options,
    args: &'a [Vec<u8>],
    people: &'a [Person],
    folder: Vec<u8>,
    log: Log,
    /// The temporary folder, whether the run made it, and the files the run left there.
    tmp: Vec<u8>,
    tmp_made: bool,
    left: Vec<Vec<u8>>,
    threads: usize,
    shared: Arc<Shared>,
}

impl<'a> Script<'a> {
    /// The folders and the log (§3, point 1).
    fn begin(
        p: &'a mut Process,
        o: &'a Options,
        args: &'a [Vec<u8>],
        people: &'a [Person],
    ) -> Result<Script<'a>, Stop> {
        let out = o.out.clone().unwrap_or_default();
        let place = folder_of(&out);
        if !o.cache_only {
            let kind = if out.ends_with(b".img") {
                Some("analyze")
            } else if out.ends_with(b".nii") || out.ends_with(b".nii.gz") {
                Some("nifti")
            } else {
                None
            };
            if let (Some(kind), false) = (kind, o.reshape) {
                let text = format!("INFO: output detected as {kind}, turning on reshaping");
                say(p, &[text.as_bytes()]);
            }
            created(p, &place)?;
        }
        let tmp = o.tmp.clone().unwrap_or_else(|| free_name(&place));
        say(p, &[b"tmpdir is ", &tmp]);
        let here = system::working_directory().unwrap_or_default();
        say(p, &[&here]);
        let tmp_made = !path_of(&tmp).exists();
        created(p, &tmp)?;
        let name = if !o.logged {
            b"/dev/null".to_vec()
        } else if let Some(name) = &o.log {
            name.clone()
        } else {
            let name = if o.cache_only {
                let what: &[u8] = if o.volumes.is_empty() {
                    b"surface"
                } else {
                    b"volume"
                };
                let side = o.target_side.as_deref().unwrap_or_default();
                [b"mris_preproc.", what, b".", side, b".log"].concat()
            } else {
                [&o.stem[..], b".mris_preproc.log"].concat()
            };
            if path_of(&name).exists() {
                let old = [&name[..], b".bak"].concat();
                let _ = std::fs::rename(path_of(&name), path_of(&old));
            }
            name
        };
        say(p, &[b"Log file is ", &name]);
        let log = match o.logged {
            true => Log::append(&name),
            false => Log::default(),
        };
        let folder = o.folder.clone().unwrap_or_default();
        let shared = Shared::new(&folder, &o.target);
        let threads = p.env.get("OMP_NUM_THREADS").map(<[u8]>::to_vec);
        Ok(Script {
            folder,
            p,
            o,
            args,
            people,
            log,
            tmp,
            tmp_made,
            left: Vec::new(),
            threads: thread_count(threads.as_deref()),
            shared: Arc::new(shared),
        })
    }

    /// Lines on standard output and in the log.
    fn tell(&mut self, parts: &[&[u8]]) {
        let mut text = parts.concat();
        text.push(b'\n');
        self.log.begin(self.p);
        self.log.pass(self.p, &text);
    }

    fn apart(&mut self) {
        self.tell(&[b"\n\n"]);
    }

    fn date(&mut self) -> Vec<u8> {
        let now = self.p.now();
        date(self.p, now)
    }

    fn go(&mut self) -> Result<i32, Stop> {
        self.head();
        let maps = self.subjects()?;
        self.apart();
        if !self.o.cache_only {
            self.together(&maps)?;
        }
        if self.o.cleanup {
            self.cleaned()?;
        }
        let now = self.date();
        self.tell(&[&now]);
        self.tell(&[b"mris_preproc done"]);
        Ok(0)
    }

    /// The log's first lines (§3, point 2).
    fn head(&mut self) {
        let home = self.p.env.get("FREESURFER_HOME").map(<[u8]>::to_vec);
        let own = match &home {
            Some(h) => [&h[..], b"/bin/mris_preproc"].concat(),
            None => PROGRAM.as_bytes().to_vec(),
        };
        let stamp = home
            .and_then(|h| std::fs::read(path_of(&[&h[..], b"/build-stamp.txt"].concat())).ok())
            .map(|t| t.strip_suffix(b"\n").unwrap_or(&t).to_vec())
            .unwrap_or_else(|| BUILD_STAMP.as_bytes().to_vec());
        let here = system::working_directory().unwrap_or_default();
        let (now, o) = (self.date(), self.o);
        let (folder, tmp, args) = (self.folder.clone(), self.tmp.clone(), self.args.join(&b' '));
        let side = |s: &Option<Vec<u8>>| s.clone().unwrap_or_default();
        self.tell(&[&now]);
        self.tell(&[b"setenv SUBJECTS_DIR ", &folder]);
        self.tell(&[b"cd ", &here]);
        self.tell(&[&own, b" ", &args]);
        self.tell(&[]);
        self.tell(&[&uname()]);
        self.tell(&[&VERSION[..VERSION.len() - 1]]);
        self.tell(&[&stamp]);
        self.tell(&[b"tmpdir is ", &tmp]);
        self.tell(&[b"Src ", &side(&o.source_side), b" ", &o.source_sphere]);
        self.tell(&[b"Trg ", &side(&o.target_side), b" ", &o.target_sphere]);
        self.tell(&[]);
    }

    /// The environment of the programs.
    fn environment(&self) -> Environment {
        let mut env = self.p.env.clone();
        env.set(b"SUBJECTS_DIR", &self.folder);
        if !env.is_set("USER")
            && let Some(user) = system::effective_user()
        {
            // (the script's shell sets it)
            env.set(b"USER", &user);
        }
        env
    }

    /// A step told and made; one that fails ends the script. `done`: what it gave, where it was made before its turn.
    fn step(&mut self, step: &Step, done: Option<Done>) -> Result<(), Stop> {
        self.tell(&[RULE]);
        self.tell(&[&step.argv.join(&b' ')]);
        self.log.begin(self.p);
        self.p.flush();
        let (status, notices) = if self.o.dry {
            (0, Notices::new())
        } else if let Some(done) = done {
            self.log.pass(self.p, &done.text);
            (done.status, done.notices)
        } else {
            let (env, mode) = (self.environment(), self.p.mode());
            let (p, log) = (&mut *self.p, &mut self.log);
            made(step, &env, mode, &self.shared, |text| {
                log.pass(p, text);
                p.flush();
            })
        };
        for n in notices {
            self.p.note(n.defect, n.detail);
        }
        match status == 0 && !self.log.failed() {
            true => Ok(()),
            false => Err(Stop::Exit(1)),
        }
    }

    /// What was planned of a subject said and made. `done`: its steps' answers, where they were made before their turn.
    fn carried_out(&mut self, plan: &Plan, done: Vec<Done>) -> Result<(), Stop> {
        let mut done = done.into_iter();
        for item in &plan.items {
            match item {
                Item::Tell(text) => self.tell(&[text]),
                Item::Subject(head) => {
                    let now = self.date();
                    self.tell(&[head, b" ", &now, b" --------------"]);
                }
                Item::Say(text) => say(self.p, &[text]),
                Item::Shell(text) => self.p.put_err(text),
                Item::Note(defect, what) => self.p.note(defect, *what),
                Item::Step(step) => self.step(step, done.next())?,
                Item::End => return Err(Stop::Exit(1)),
            }
        }
        Ok(())
    }

    /// Each subject's map on the common surface: their files (§3, point 3).
    fn subjects(&mut self) -> Result<Vec<Vec<u8>>, Stop> {
        let mut maps = Vec::new();
        let people = self.people;
        let many = self.threads.min(people.len());
        if many > 1 && !self.o.dry {
            let plans: Vec<Plan> = (0..people.len()).map(|k| self.plan(k)).collect();
            if independent(&plans, people, self.o, &self.sampled()) {
                self.side_by_side(&plans, many)?;
                return Ok(plans.into_iter().filter_map(|p| p.map).collect());
            }
        }
        for k in 0..people.len() {
            let plan = self.plan(k);
            self.left.extend_from_slice(&plan.made);
            self.carried_out(&plan, Vec::new())?;
            maps.extend(plan.map);
        }
        Ok(maps)
    }

    /// The subjects' steps on as many threads, a subject on each; their lines in the subjects' order. Where one fails, what those after it
    /// had made is taken back: FreeSurfer's script never comes to them.
    fn side_by_side(&mut self, plans: &[Plan], many: usize) -> Result<(), Stop> {
        let mut env = self.environment();
        // (a volume on one thread is read as a stream: many of them at once take no more memory than one whole)
        let each = match self.o.volumes.is_empty() {
            true => (self.threads / many).max(1),
            false => 1,
        }
        .to_string();
        let sampled = self.sampled();
        env.set(b"OMP_NUM_THREADS", each.as_bytes());
        let mode = self.p.mode();
        let shared = Arc::clone(&self.shared);
        let (next, over) = (AtomicUsize::new(0), AtomicBool::new(false));
        let (send, receive) = mpsc::channel();
        let here = Here::now();
        let (status, turn, before) = std::thread::scope(|scope| {
            for _ in 0..many {
                let (send, env, shared, sampled) = (send.clone(), &env, &shared, &sampled);
                let (next, over, here) = (&next, &over, here.clone());
                scope.spawn(move || {
                    here.stay();
                    while !over.load(Ordering::Relaxed) {
                        let k = next.fetch_add(1, Ordering::Relaxed);
                        let Some(plan) = plans.get(k) else { break };
                        let kept = plan.made.iter().filter(|n| *n != sampled);
                        let before: Vec<Before> = kept.map(|n| Before::of(n)).collect();
                        let done = plan.done(env, mode, shared, &Between::new(sampled, k));
                        // (the receiver outlives the subjects)
                        let _ = send.send((k, before, done));
                    }
                });
            }
            drop(send);
            let mut waiting = BTreeMap::new();
            let mut before = BTreeMap::new();
            let mut status = Ok(());
            let mut turn = 0;
            for (k, own, done) in &receive {
                waiting.insert(k, done);
                before.insert(k, own);
                while let Some(done) = waiting.remove(&turn).filter(|_| status.is_ok()) {
                    self.left.extend_from_slice(&plans[turn].made);
                    status = self.carried_out(&plans[turn], done);
                    Between::new(&sampled, turn).named();
                    turn += 1;
                }
                if status.is_err() {
                    over.store(true, Ordering::Relaxed);
                }
            }
            (status, turn, before)
        });
        if status.is_err() {
            before
                .into_iter()
                .filter(|(k, _)| *k >= turn)
                .for_each(|(k, files)| {
                    files.into_iter().for_each(Before::again);
                    Between::new(&sampled, k).removed();
                });
        }
        status
    }

    /// The file between a subject's volume and its map.
    fn sampled(&self) -> Vec<u8> {
        [&self.tmp[..], b"/subjsurfvals.", self.o.ending.as_bytes()].concat()
    }

    /// What is to be said and made of a subject.
    fn plan(&mut self, k: usize) -> Plan {
        let person = &self.people[k];
        let mut plan = Plan::default();
        plan.apart();
        plan.items.push(Item::Tell(LONG_RULE.to_vec()));
        let head = format!("#@# {}/{} ", k + 1, self.people.len());
        plan.items
            .push(Item::Subject([head.as_bytes(), &person.name].concat()));
        plan.map = self.subject(k, person, &mut plan);
        plan
    }

    /// The same of its map: the file; none where the plan ends or the map is there.
    fn subject(&mut self, k: usize, person: &Person, plan: &mut Plan) -> Option<Vec<u8>> {
        let o = self.o;
        let etiv = match o.etiv {
            true => Some(self.cranial(&person.name, plan)?),
            false => None,
        };
        let cache = o.cache.as_ref().map(|c| self.cache_of(&person.name, c));
        if let (true, Some((bare, whole))) = (o.update, &cache)
            && self.kept(bare, whole, plan)
        {
            return None;
        }
        let map = match (&o.cached, &person.file) {
            (Some(_), Some(file)) => file.clone(),
            _ => self.resampled(k, person, etiv, plan)?,
        };
        if let Some((_, to)) = cache {
            let step = self.smoothed(&map, &to).unwrap_or_else(|| Step {
                argv: [b"cp".to_vec(), map.clone(), to.clone()].to_vec(),
            });
            plan.step(step, to);
            plan.apart();
        }
        Some(map)
    }

    /// The intracranial volume of a subject, as its statistics' file writes it.
    fn cranial(&self, name: &[u8], plan: &mut Plan) -> Option<Vec<u8>> {
        let file = [&self.folder[..], b"/", name, b"/stats/aseg.stats"].concat();
        let Ok(text) = std::fs::read(path_of(&file)) else {
            // (not in the log)
            let text: [&[u8]; 3] = [b"ERROR: cannot find ", &file, b", needed for --etiv"];
            plan.items.push(Item::Say(text.concat()));
            plan.items.push(Item::End);
            return None;
        };
        let of = |line: &[u8]| {
            let words = line.split(|c| b" \t".contains(c)).filter(|w| !w.is_empty());
            let word = words.skip(8).map(<[u8]>::to_vec).next().unwrap_or_default();
            word.into_iter().filter(|c| *c != b',').collect::<Vec<u8>>()
        };
        let named = b"EstimatedTotalIntraCranialVol";
        let found: Vec<Vec<u8>> = text
            .split(|&c| c == b'\n')
            .filter(|l| l.windows(named.len()).any(|w| w == named))
            .map(of)
            .filter(|w| !w.is_empty())
            .collect();
        let etiv = found.join(&b' ');
        plan.items
            .push(Item::Tell([name, b" ETIV = ", &etiv].concat()));
        Some(etiv)
    }

    /// Where a subject's map is kept (`--cache-out`): the name without its ending, and with it.
    fn cache_of(&self, name: &[u8], cache: &[u8]) -> (Vec<u8>, Vec<u8>) {
        let o = self.o;
        let (from, to) = (&o.source_side, &o.target_side);
        let mut side = to.clone().unwrap_or_default();
        if from != to {
            side.push(b'.');
            side.extend_from_slice(from.as_deref().unwrap_or_default());
        }
        let parts: [&[u8]; 8] = [
            &self.folder,
            b"/",
            name,
            b"/",
            &o.surfaces,
            b"/",
            &side,
            b".",
        ];
        let bare = [&parts.concat()[..], cache].concat();
        let whole = [&bare[..], b".", o.ending.as_bytes()].concat();
        (bare, whole)
    }

    /// `--cache-out-update`: whether a subject's map is there (FS-2397).
    fn kept(&self, bare: &[u8], whole: &[u8], plan: &mut Plan) -> bool {
        let (bare, whole) = (path_of(bare).exists(), path_of(whole).exists());
        if bare == whole {
            return bare;
        }
        let corrected = "the map's own name looked for";
        match self.told(
            plan,
            &FS_2397,
            "the name without its ending looked for",
            corrected,
        ) {
            true => bare,
            false => whole,
        }
    }

    /// The notice of a defect in its place: whether FreeSurfer's behaviour is reproduced.
    fn told(
        &self,
        plan: &mut Plan,
        defect: &'static Defect,
        reproduced: &'static str,
        corrected: &'static str,
    ) -> bool {
        let reproduce = self.p.mode().reproduce();
        let what = if reproduce { reproduced } else { corrected };
        plan.items.push(Item::Note(defect, what));
        reproduce
    }

    /// A subject's values on the common surface.
    fn resampled(
        &mut self,
        k: usize,
        person: &Person,
        etiv: Option<Vec<u8>>,
        plan: &mut Plan,
    ) -> Option<Vec<u8>> {
        let o = self.o;
        let side = |s: &Option<Vec<u8>>| s.clone().unwrap_or_default();
        let ending = o.ending.as_bytes();
        let mut from = person.file.clone().or_else(|| o.files.get(k).cloned());
        if let Some(v) = o.volumes.get(k) {
            let own = self.sampled();
            let mut a = words(&["mri_vol2surf"]);
            with(&mut a, "--src", &v.file);
            with(&mut a, "--srcreg", &v.registration);
            with(&mut a, "--hemi", &side(&o.source_side));
            with(&mut a, "--out", &own);
            self.along(&mut a, plan);
            also(&mut a, "--cortex", o.masked);
            if o.noise {
                with(&mut a, "--srcsynth", b"-1");
            }
            self.shaped(&mut a);
            plan.step(Step { argv: a }, own.clone());
            from = Some(own);
        } else if let Some(file) = &person.file {
            let mut line = listed(self.p, file);
            line.pop();
            plan.items.push(Item::Tell(line));
        } else if o.files.is_empty() {
            // a surface's areas or places alone
            if self.told(
                plan,
                &FS_2394,
                "a file without a name looked for",
                "measured",
            ) {
                let place = o.measures.as_ref().unwrap_or(&o.surfaces);
                let own: [&[u8]; 8] = [
                    b"ERROR: cannot find ",
                    &self.folder,
                    b"/",
                    &person.name,
                    b"/",
                    place,
                    b"/",
                    &side(&o.source_side),
                ];
                plan.items
                    .push(Item::Tell([&own.concat()[..], b"."].concat()));
                plan.items.push(Item::End);
                return None;
            }
        } else if from.is_none() {
            let text = b"isplist: Subscript out of range.\n";
            plan.items.push(Item::Shell(text.to_vec()));
            plan.items.push(Item::End);
            return None;
        }
        let point = |&c: &u8| if c == b'/' { b'.' } else { c };
        let name: Vec<u8> = person.name.iter().map(point).collect();
        let number = format!(".{}.", k + 1);
        let map = [&self.tmp[..], b"/", &name, number.as_bytes(), ending].concat();
        let mut a = words(&["mri_surf2surf"]);
        if o.codes {
            with(&mut a, "--mapmethod", b"nnf");
        }
        with(&mut a, "--srcsubject", &person.name);
        with(&mut a, "--srchemi", &side(&o.source_side));
        with(&mut a, "--srcsurfreg", &o.source_sphere);
        with(&mut a, "--trgsubject", &o.target);
        with(&mut a, "--trghemi", &side(&o.target_side));
        with(&mut a, "--trgsurfreg", &o.target_sphere);
        also(&mut a, "--dual-hemi", o.two_sides);
        if let Some(v) = &etiv {
            with(&mut a, "--div", v);
        }
        with(&mut a, "--tval", &map);
        match &o.surface {
            Some((s, Kind::Area)) => with(&mut a, "--sval-area", s),
            Some((s, Kind::Places)) => with(&mut a, "--sval-tal-xyz", s),
            None => with(&mut a, "--sval", from.as_deref().unwrap_or_default()),
        }
        also(&mut a, "--jac", o.jacobian);
        if let (Some(f), None) = (&o.format, &o.surface) {
            with(&mut a, "--sfmt", f);
        }
        also(&mut a, "--synth", o.noise && o.volumes.is_empty());
        if let Some(mm) = &o.source_fwhm {
            with(&mut a, "--fwhm-src", mm);
        }
        if let Some(n) = &o.source_steps {
            with(&mut a, "--nsmooth-in", n);
        }
        self.shaped(&mut a);
        also(&mut a, "--nohash", o.no_hash);
        self.cortical(&mut a);
        plan.step(Step { argv: a }, map.clone());
        Some(map)
    }

    /// Where between the surfaces a volume is read.
    fn along(&self, a: &mut Vec<Vec<u8>>, plan: &mut Plan) {
        let o = self.o;
        if let Some(x) = &o.part {
            with(a, "--projfrac", x);
        }
        if let Some(r) = &o.most {
            a.push(b"--projfrac-max".to_vec());
            a.extend_from_slice(r);
            let wrong = self.told(plan, &FS_2395, "an option too much", "as asked");
            also(a, "--projfrac-avg", wrong);
        }
        if let Some(r) = &o.mean_along
            && !self.told(plan, &FS_2395, "on the white surface", "as asked")
        {
            a.push(b"--projfrac-avg".to_vec());
            a.extend_from_slice(r);
        }
    }

    fn shaped(&self, a: &mut Vec<Vec<u8>>) {
        let out = self.o.out.as_deref().unwrap_or_default();
        let kinds: [&[u8]; 3] = [b".img", b".nii", b".nii.gz"];
        let by_output = !self.o.cache_only && kinds.iter().any(|k| out.ends_with(k));
        let on = self.o.reshape || by_output;
        a.extend(words(&[if on { "--reshape" } else { "--noreshape" }]));
    }

    fn cortical(&self, a: &mut Vec<Vec<u8>>) {
        a.extend(words(&[if self.o.cortex {
            "--cortex"
        } else {
            "--no-cortex"
        }]));
    }

    /// A map smoothed on the common surface, where that is asked for.
    fn smoothed(&self, from: &[u8], to: &[u8]) -> Option<Step> {
        let o = self.o;
        if o.fwhm.is_none() && o.steps.is_none() {
            return None;
        }
        let mut a = words(&["mri_surf2surf"]);
        with(
            &mut a,
            "--hemi",
            o.target_side.as_deref().unwrap_or_default(),
        );
        with(&mut a, "--s", &o.target);
        with(&mut a, "--sval", from);
        with(&mut a, "--tval", to);
        if let Some(mm) = &o.fwhm {
            with(&mut a, "--fwhm-trg", mm);
        }
        if let Some(n) = &o.steps {
            with(&mut a, "--nsmooth-out", n);
        }
        self.shaped(&mut a);
        self.cortical(&mut a);
        Some(Step { argv: a })
    }

    /// The maps in one file (§3, point 4).
    fn together(&mut self, maps: &[Vec<u8>]) -> Result<(), Stop> {
        let o = self.o;
        let out = o.out.clone().unwrap_or_default();
        let mut a = words(&["mri_concat"]);
        a.extend_from_slice(maps);
        with(&mut a, "--o", &out);
        let asked = PAIRS.iter().copied().zip(o.pairs);
        for (option, on) in asked.chain([("--mean", o.mean), ("--std", o.spread)]) {
            if on {
                a.extend(words(&[option, "--prune"]));
            }
        }
        also(&mut a, "--no-prune", o.no_prune);
        self.step(&Step { argv: a }, None)?;
        self.apart();
        if let Some(step) = self.smoothed(&out, &out) {
            self.step(&step, None)?;
            self.apart();
        }
        Ok(())
    }

    /// The temporary folder removed; what was in it before stays (FS-2396).
    fn cleaned(&mut self) -> Result<(), Stop> {
        self.tell(&[b"Cleaning up"]);
        self.tell(&[RULE]);
        let tmp = self.tmp.clone();
        self.tell(&[b"rm -r ", &tmp]);
        self.log.begin(self.p);
        let folder = path_of(&tmp);
        if self.tmp_made
            || told(
                self.p,
                &FS_2396,
                "the folder removed with what it held before",
                "the run's own files removed, the folder and what it held before kept",
            )
        {
            let _ = std::fs::remove_dir_all(folder);
        } else {
            for name in &self.left {
                let _ = std::fs::remove_file(path_of(name));
            }
        }
        match self.log.failed() {
            true => Err(Stop::Exit(1)),
            false => Ok(()),
        }
    }
}

/// `mkdir -p`, and the script's word where it fails.
fn created(p: &mut Process, name: &[u8]) -> Result<(), Stop> {
    make_folder(p, name).map_err(|_| refuse(p, &[b"ERROR: creating ", name]))
}

/// A temporary folder's name beside the output. (FreeSurfer's runs are processes of their own; larmorx's may share one.)
fn free_name(place: &[u8]) -> Vec<u8> {
    let own = format!("/tmp.mris_preproc.{}", std::process::id());
    let name = [place, own.as_bytes()].concat();
    let more = (2..).map(|k| [&name[..], format!(".{k}").as_bytes()].concat());
    let free = |n: &Vec<u8>| !path_of(n).exists();
    let names = std::iter::once(name.clone()).chain(more);
    names.take(1000).find(free).unwrap_or(name)
}

/// A step made: its status and the notices of the defects it met; its text, both streams as they come, given to `text`.
fn made(
    step: &Step,
    env: &Environment,
    mode: UpstreamDefects,
    shared: &Shared,
    mut text: impl FnMut(&[u8]),
) -> (i32, Notices) {
    if step.argv[0] == b"cp" {
        let [_, from, to] = &step.argv[..] else {
            return (1, Notices::new());
        };
        return match copied(from, to) {
            Ok(()) => (0, Notices::new()),
            Err(why) => {
                text(&why);
                (1, Notices::new())
            }
        };
    }
    let (status, notices) = launch(&step.argv, env, mode, Some(shared), |_, piece| text(piece));
    match status {
        crate::CRASHED => text(b"Segmentation fault\n"),
        crate::ABORTED => text(b"Abort\n"),
        _ => {}
    }
    (status, notices)
}

/// `cp`, or what it says.
fn copied(from: &[u8], to: &[u8]) -> Result<(), Vec<u8>> {
    let place = |n: &[u8]| -> Option<PathBuf> { std::fs::canonicalize(path_of(n)).ok() };
    if place(from).is_some_and(|f| place(to) == Some(f)) {
        return Err([b"cp: '", from, b"' and '", to, b"' are the same file\n"].concat());
    }
    let done = std::fs::copy(path_of(from), path_of(to));
    done.map(|_| ()).map_err(|e| {
        let why = strerror(errno_of(&e));
        [
            b"cp: cannot create regular file '",
            to,
            b"': ",
            why.as_bytes(),
            b"\n",
        ]
        .concat()
    })
}
