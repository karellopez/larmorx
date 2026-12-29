// SPDX-License-Identifier: Apache-2.0
//! `fslregister` (`specs/fslregister.md`): a volume registered to a subject's anatomy by FSL's FLIRT, a script of FreeSurfer's programs.
//!
//! [`options`] reads the command line; [`Script`] makes the script's steps, each a program of larmorx's clean rooms called as a function
//! ([`crate::steps`]); [`fsl`] is FLIRT and BET. What the steps pass on goes through the script's temporary folder, as in FreeSurfer, so that
//! `--tmp` leaves the same files. [`mni152reg`] is the script that registers FSL's standard brain with it.

mod fsl;
pub(crate) mod mni152reg;
mod options;
mod reversal;

use std::fs::{File, OpenOptions};
use std::io::Write;
use std::sync::{Arc, Mutex, PoisonError};

use larmorx_core::defects::{FS_1274, FS_1277, FS_2234, FS_2235, FS_2236};
use larmorx_fs_core::clib::strerror;
use larmorx_fs_core::files::path_of;
use larmorx_fs_core::io::errno_of;
use larmorx_fs_core::{Environment, Process, Stop, system};

use crate::script::{date, folder_of, installed, make_folder, uname, with, words};
use crate::steps::{Stream, launch};
use options::{Options, checked, parse};

const VERSION: &[u8] = b"fslregister 8.2.0\n";
const USAGE: &[u8] = include_bytes!("usage.txt");
const HELP: &[u8] = include_bytes!("help.txt");
/// The two schedules of FSL's that FreeSurfer has in its `bin`: a search over translations alone, a full one.
const TRANSLATIONS: &str = "fsl.5.0.2.xyztrans.sch";
const FULL: &str = "flirt.newdefault.20080811.sch";
/// What a subject's `mri` is looked through for, in this order.
const FORMS: [&str; 7] = ["mgh", "mgz", "nii", "nii.gz", "bhdr", "img", "w"];

/// A line of several parts on standard output.
fn line(p: &mut Process, parts: &[&[u8]]) {
    let mut text = parts.concat();
    text.push(b'\n');
    p.put_out(&text);
}

/// A line and exit status 1.
fn refuse(p: &mut Process, parts: &[&[u8]]) -> Stop {
    line(p, parts);
    Stop::Exit(1)
}

/// Whether a name is there, a folder's too.
fn there(name: &[u8]) -> bool {
    std::fs::metadata(path_of(name)).is_ok()
}

/// A file of FreeSurfer's `bin`.
fn file_of(p: &Process, name: &str) -> Vec<u8> {
    let home = p.env.get("FREESURFER_HOME").unwrap_or_default();
    [home, b"/bin/", name.as_bytes()].concat()
}

/// Whether the arguments ask for one of these (FS-1274: anywhere in a word with `reproduce`), the first of them first.
fn asked(p: &mut Process, args: &[Vec<u8>], these: &[&'static str]) -> Option<&'static str> {
    let find = |inside: bool| {
        these.iter().copied().find(|w| {
            let w = w.as_bytes();
            let holds = |a: &Vec<u8>| a.windows(w.len()).any(|x| x == w);
            args.iter().any(|a| a == w || (inside && holds(a)))
        })
    };
    let (meant, theirs) = (find(false), find(true));
    if meant != theirs {
        let told = [
            "the option alone is one",
            "a word that holds the option is taken for it",
        ];
        p.note(&FS_1274, told[usize::from(p.mode().reproduce())]);
    }
    if p.mode().reproduce() { theirs } else { meant }
}

/// Notes FS-1277 where the script's shell would read an argument again as something else.
fn as_given(p: &mut Process, args: &[Vec<u8>]) {
    let special = |a: &Vec<u8>| a.is_empty() || a.iter().any(|c| b" \t*?[]{}$`\"'\\".contains(c));
    if args.iter().any(special) {
        p.note(&FS_1277, "every name as given");
    }
}

/// The program.
pub(crate) fn program(p: &mut Process, argv: &[Vec<u8>]) -> Result<i32, Stop> {
    let args = argv.get(1..).unwrap_or_default();
    if args.is_empty() {
        p.put_out(USAGE);
        return Ok(1);
    }
    match asked(p, args, &["--version", "--help"]) {
        Some("--version") => {
            p.put_out(VERSION);
            return Ok(0);
        }
        Some(_) => {
            p.put_out(HELP);
            return Ok(1);
        }
        None => {}
    }
    if p.mode().reproduce() {
        installed(p)?;
    }
    let mut o = parse(p, args)?;
    let subjects = checked(p, &mut o)?;
    as_given(p, args);
    let begun = p.now();
    let begun_text = date(p, begun);
    let process = std::process::id();
    let tmp = o.tmp.clone().unwrap_or_else(|| {
        let own = format!("/tmp.fslregister.{process}");
        let name = [&folder_of(&o.mov)[..], own.as_bytes()].concat();
        // (FreeSurfer's runs are processes of their own; larmorx's may share one)
        let more = (2..).map(|k| [&name[..], format!(".{k}").as_bytes()].concat());
        let mut all = std::iter::once(name.clone()).chain(more);
        all.find(|n| !path_of(n).exists()).unwrap_or(name)
    });
    let matrix = o.matrix.clone();
    let mut env = environment(p);
    env.set(FORM.0, FORM.1);
    let mut script = Script {
        matrix: matrix.unwrap_or_else(|| [&o.reg[..], b".fsl.mat"].concat()),
        env,
        p,
        o,
        subjects,
        tmp,
        log: None,
        begun_text,
        process,
    };
    script.go(args)
}

/// The programs' environment.
fn environment(p: &Process) -> Environment {
    let mut env = p.env.clone();
    // (the script's shell sets it)
    if let Some(user) = system::effective_user().filter(|_| !env.is_set("USER")) {
        env.set(b"USER", &user);
    }
    env
}

/// The form of the files that FSL's programs write here.
const FORM: (&[u8], &[u8]) = (b"FSLOUTPUTTYPE", b"NIFTI");

struct Script<'a> {
    p: &'a mut Process,
    o: Options,
    env: Environment,
    subjects: Vec<u8>,
    tmp: Vec<u8>,
    /// FLIRT's result.
    matrix: Vec<u8>,
    log: Option<File>,
    begun_text: Vec<u8>,
    process: u32,
}

/// What a step says on both its streams, one after the other.
type Said = Arc<Mutex<Vec<u8>>>;

/// One of the streams of `lta_convert`, which writes its output out at the end of every line but this one, which goes with the next.
struct Lines {
    said: Said,
    held: Vec<u8>,
}

const WITH_THE_NEXT: &[u8] = b"INFO: This REGISTER_DAT transform is valid only";

impl Write for Lines {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        self.held.extend_from_slice(b);
        if b.starts_with(WITH_THE_NEXT) {
            return Ok(b.len());
        }
        self.flush().map(|()| b.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        let mut said = self.said.lock().unwrap_or_else(PoisonError::into_inner);
        said.append(&mut self.held);
        Ok(())
    }
}

/// The first failure of a step: what is said then.
type Failure<'a> = Option<&'a str>;

impl Script<'_> {
    /// Text on standard output and in the log.
    fn both(&mut self, text: &[u8]) {
        self.p.put_out(text);
        self.logged(text);
    }

    fn logged(&mut self, text: &[u8]) {
        if let Some(f) = &mut self.log {
            let _ = f.write_all(text);
        }
    }

    fn tell(&mut self, parts: &[&[u8]]) {
        let mut text = parts.concat();
        text.push(b'\n');
        self.both(&text);
    }

    fn within(&self, name: &str) -> Vec<u8> {
        [&self.tmp[..], b"/", name.as_bytes()].concat()
    }

    /// The copies of the volume and of the reference that FSL's programs work on.
    fn moving(&self) -> Vec<u8> {
        self.within("movvol.fslregister.nii")
    }

    fn fixed(&self) -> Vec<u8> {
        self.within("refvol.fslregister.nii")
    }

    fn here(&mut self) {
        let here = system::working_directory().unwrap_or_default();
        self.tell(&[&here]);
    }

    fn now(&mut self) {
        let now = self.p.now();
        let now = date(self.p, now);
        self.tell(&[&now]);
    }

    /// A command line, then what it runs: its exit status.
    fn shown(&mut self, argv: &[Vec<u8>]) -> i32 {
        self.tell(&[&argv.join(&b' ')]);
        self.quietly(argv)
    }

    fn quietly(&mut self, argv: &[Vec<u8>]) -> i32 {
        self.p.flush();
        let (p, log) = (&mut *self.p, &mut self.log);
        let (status, notices) = launch(argv, &self.env, p.mode(), None, |_, text| {
            p.put_out(text);
            p.flush();
            if let Some(f) = log {
                let _ = f.write_all(text);
            }
        });
        for n in notices {
            self.p.note(n.defect, n.detail);
        }
        status
    }

    /// `lta_convert`, both its streams in the order of its lines.
    fn line_by_line(&mut self, argv: &[Vec<u8>]) -> i32 {
        let said = Said::default();
        let stream = || {
            let (said, held) = (said.clone(), Vec::new());
            Box::new(Lines { said, held }) as Box<dyn Write + Send>
        };
        let (out, err) = (stream(), stream());
        let mut step = Process::new(self.env.clone(), self.p.mode(), out, err);
        step.progname.clone_from(&argv[0]);
        let of = larmorx_fs_volumes::PROGRAMS.iter();
        let body = of
            .map(|&(name, body)| (name.as_bytes(), body))
            .find(|(n, _)| *n == argv[0]);
        let status = body.map_or(127, |(_, run)| {
            run(&mut step, argv).unwrap_or_else(Stop::status)
        });
        for n in step.take_notices().into_vec() {
            self.p.note(n.defect, n.detail);
        }
        step.flush();
        let text = std::mem::take(&mut *said.lock().unwrap_or_else(PoisonError::into_inner));
        self.both(&text);
        status
    }

    /// A program of FSL's, its command line shown when `told`.
    fn by_fsl(&mut self, argv: &[Vec<u8>], told: bool) -> i32 {
        if told {
            self.tell(&[&argv.join(&b' ')]);
        }
        self.p.flush();
        let log = &mut self.log;
        fsl::run(self.p, argv, &self.env, |p, text| {
            p.put_out(text);
            if let Some(f) = log {
                let _ = f.write_all(text);
            }
        })
    }

    /// The end where a step failed.
    fn unless(&mut self, status: i32, says: Failure) -> Result<(), Stop> {
        if status == 0 {
            return Ok(());
        }
        if let Some(text) = says {
            self.tell(&[text.as_bytes()]);
        }
        Err(Stop::Exit(1))
    }

    fn go(&mut self, args: &[Vec<u8>]) -> Result<i32, Stop> {
        self.start(args)?;
        let reference = self.volumes()?;
        let turned = self.turned()?;
        self.brains()?;
        self.kept();
        let start = self.first()?;
        self.registered(start)?;
        self.results(turned)?;
        self.reversed(turned)?;
        self.refined()?;
        if let Some(name) = self.o.template.clone() {
            let argv = [b"mri_convert".to_vec(), self.moving(), name];
            let status = self.unsaid(&argv);
            self.unless(status, None)?;
        }
        if let Some(lta) = self.o.lta.clone() {
            let mut argv = words(&["lta_convert"]);
            with(&mut argv, "--inreg", &self.o.reg);
            with(&mut argv, "--outlta", &lta);
            with(&mut argv, "--src", &self.o.mov);
            with(&mut argv, "--trg", &reference);
            self.tell(&[&argv.join(&b' ')]);
            let status = self.line_by_line(&argv);
            self.unless(status, None)?;
        }
        self.end();
        Ok(0)
    }

    /// The temporary folder, the log and its first lines (§2).
    fn start(&mut self, args: &[Vec<u8>]) -> Result<(), Stop> {
        make_folder(self.p, &self.tmp.clone())?;
        if self.o.log {
            let name = [&self.o.reg[..], b".fslregister.log"].concat();
            if there(&name) {
                let old = [&name[..], b".old"].concat();
                let _ = std::fs::rename(path_of(&name), path_of(&old));
            }
            line(self.p, &[b"\nLog file is ", &name, b"\n"]);
            let mut options = OpenOptions::new();
            match options.create(true).append(true).open(path_of(&name)) {
                Ok(f) => self.log = Some(f),
                Err(e) => {
                    let why = strerror(errno_of(&e));
                    let text = [&name[..], b": ", why.as_bytes(), b".\n"].concat();
                    self.p.put_err(&text);
                    return Err(Stop::Exit(1));
                }
            }
        }
        self.logged(b"Logfile for fslregister\n");
        self.now();
        self.tell(&[&args.join(&b' ')]);
        self.both(VERSION);
        self.tell(&[&system::host_name().unwrap_or_default()]);
        self.tell(&[&uname()]);
        let times = self.o.times.clone();
        self.tell(&[b"nIters ", &times]);
        Ok(())
    }

    /// The reference and the frame as FSL's programs read them: the reference's own file.
    fn volumes(&mut self) -> Result<Vec<u8>, Stop> {
        let folder = [&self.subjects[..], b"/", &self.o.subject, b"/mri/"].concat();
        let stem = [&folder[..], &self.o.reference].concat();
        if self.o.reference == b"rawavg.cor" && self.found(&stem).is_empty() {
            self.uniform(&folder)?;
        }
        let found = self.found(&stem);
        let Some(reference) = found.first().cloned() else {
            return Err(refuse(self.p, &[b"ERROR: cannot find ", &stem]));
        };
        if found.len() > 1 {
            let text: [&[u8]; 5] = [
                b"WARNING: multiple formats found for ",
                &stem,
                b"\n  USING: ",
                &reference,
                b"\n",
            ];
            self.p.put_err(&text.concat());
        }
        let argv = [b"mri_convert".to_vec(), reference.clone(), self.fixed()];
        let status = self.ruled(&argv);
        self.unless(status, None)?;
        let mut argv = vec![b"mri_convert".to_vec(), self.o.mov.clone(), self.moving()];
        if self.o.middle {
            argv.extend(words(&["--mid-frame"]));
        } else {
            with(&mut argv, "--frame", &self.o.frame);
        }
        match self.ruled(&argv) {
            0 => Ok(reference),
            _ => Err(Stop::Exit(2)),
        }
    }

    fn ruled(&mut self, argv: &[Vec<u8>]) -> i32 {
        self.tell(&[b"--------------------------------------"]);
        self.here();
        self.shown(argv)
    }

    fn found(&self, stem: &[u8]) -> Vec<Vec<u8>> {
        let named = FORMS.map(|e| [stem, b".", e.as_bytes()].concat());
        named.into_iter().filter(|n| there(n)).collect()
    }

    /// `rawavg.cor`, which this script makes when it is asked for: the average on `orig`'s grid, its brain.
    fn uniform(&mut self, folder: &[u8]) -> Result<(), Stop> {
        let own = |name: &str| [folder, name.as_bytes()].concat();
        let made = own("rawavg.cor.mgz");
        let mut argv = words(&["mri_vol2vol"]);
        with(&mut argv, "--mov", &own("rawavg.mgz"));
        with(&mut argv, "--targ", &own("orig.mgz"));
        with(&mut argv, "--o", &made);
        argv.extend(words(&["--no-save-reg", "--regheader"]));
        let status = self.shown(&argv);
        self.unless(status, None)?;
        let argv = [
            b"mri_mask".to_vec(),
            made.clone(),
            own("brainmask.mgz"),
            made,
        ];
        let status = self.shown(&argv);
        self.unless(status, None)
    }

    /// A volume whose columns run to the right (its determinant is above 0) is turned over first: whether it was, `None` when the volume's
    /// determinant is that of a volume stored the usual way.
    fn turned(&mut self) -> Result<Option<bool>, Stop> {
        let answer = self.within("det.dat");
        let mut argv = words(&["mri_info", "--det"]);
        argv.push(self.o.mov.clone());
        with(&mut argv, "--o", &answer);
        let (p, env) = (&mut *self.p, &self.env);
        p.flush();
        let (status, notices) = launch(&argv, env, p.mode(), None, |from, text| match from {
            Stream::Out => {}
            Stream::Err => p.put_err(text),
        });
        for n in notices {
            self.p.note(n.defect, n.detail);
        }
        self.unless(status, None)?;
        let text = std::fs::read(path_of(&answer)).unwrap_or_default();
        let said = text.trim_ascii();
        self.tell(&[b"Mov determinant is ", said]);
        let above = larmorx_core::cscan::sscanf_f64(said).unwrap_or_default() > 0.0;
        if !above {
            return Ok(None);
        }
        if !self.o.swap {
            return Ok(Some(false));
        }
        self.tell(&[b"Swapping dims for pos det"]);
        let moving = self.moving();
        if self.p.mode().reproduce() {
            let ways = words(&["-x", "y", "z"]);
            let mut argv = vec![b"fslswapdim.fsl".to_vec(), moving.clone()];
            argv.extend(ways);
            argv.push(moving.clone());
            let status = self.by_fsl(&argv, false);
            self.unless(status, None)?;
            let mut argv = words(&["fslorient.fsl", "-swaporient"]);
            argv.push(moving.clone());
            let status = self.by_fsl(&argv, false);
            self.unless(status, None)?;
        } else if let Err(e) = fsl::turned(&moving) {
            let why = strerror(errno_of(&e));
            self.tell(&[b"ERROR: ", &moving, b": ", why.as_bytes()]);
            return Err(Stop::Exit(1));
        }
        let mut argv = words(&["tkregister2_cmdl"]);
        with(&mut argv, "--mov", &self.o.mov);
        with(&mut argv, "--targ", &moving);
        argv.extend(words(&["--regheader"]));
        with(&mut argv, "--reg", &self.within("swapreg.dat"));
        let status = self.quietly(&argv);
        self.unless(status, None)?;
        Ok(Some(true))
    }

    /// The brains alone.
    fn brains(&mut self) -> Result<(), Stop> {
        let (moving, fixed) = (self.moving(), self.fixed());
        if self.o.brain || self.o.brain_by_series {
            let mut argv = vec![b"bet.fsl".to_vec(), moving.clone(), moving.clone()];
            if self.o.brain_by_series {
                argv[0] = b"betfunc".to_vec();
            } else {
                with(&mut argv, "-f", &self.o.brain_part);
            }
            self.brain(&argv, "ERROR: bet mov")?;
        }
        if self.o.brain_of_reference {
            let mut argv = vec![b"bet".to_vec(), fixed.clone(), fixed];
            with(&mut argv, "-f", b".1");
            self.brain(&argv, "ERROR: bet ref")?;
        }
        Ok(())
    }

    fn brain(&mut self, argv: &[Vec<u8>], says: &str) -> Result<(), Stop> {
        // (FreeSurfer's `bet.fsl` does nothing without FSL and says that all is well; the other two are not FreeSurfer's)
        let missing = match &argv[0][..] {
            b"bet.fsl" => self.p.env.get("FSLDIR").is_none(),
            name => fsl::found(&self.env, name).is_none(),
        };
        if missing {
            let told = ["larmorx's own BET", "without BET"];
            let reproduce = self.p.mode().reproduce();
            self.p.note(&FS_2236, told[usize::from(reproduce)]);
        }
        self.now();
        self.here();
        let status = self.by_fsl(argv, true);
        self.unless(status, Some(says))
    }

    /// A registration that is there keeps a copy with the minute in its name.
    fn kept(&mut self) {
        if !there(&self.o.reg) {
            return;
        }
        let now = self.p.now();
        let Some(t) = self.p.localtime(now) else {
            return;
        };
        let (year, month) = (t.year.rem_euclid(100), t.mon + 1);
        let minute = format!(".{year:02}{month:02}{:02}{:02}{:02}", t.mday, t.hour, t.min);
        let name = [&self.o.reg[..], minute.as_bytes()].concat();
        let _ = std::fs::rename(path_of(&self.o.reg), path_of(&name));
    }

    /// FLIRT's start: a matrix of FSL's by the volumes' places in space, the one given, or none.
    fn first(&mut self) -> Result<Option<Vec<u8>>, Stop> {
        if let Some(name) = &self.o.from_matrix {
            return Ok(Some(name.clone()));
        }
        if !self.o.from_header {
            return Ok(None);
        }
        let start = [&self.matrix[..], b"0"].concat();
        let mut argv = words(&["tkregister2_cmdl"]);
        with(&mut argv, "--mov", &self.moving());
        let own = format!("reg0.{}.dat", self.process);
        with(&mut argv, "--reg", &self.within(&own));
        with(&mut argv, "--targ", &self.o.reference);
        argv.extend(words(&["--fstarg", "--regheader"]));
        with(&mut argv, "--fslregout", &start);
        with(&mut argv, "--s", &self.o.subject);
        argv.extend(words(&["--noedit"]));
        self.here();
        if self.shown(&argv) != 0 {
            line(self.p, &[b"ERROR: tkregister2_cmdl"]);
            return Err(Stop::Exit(1));
        }
        Ok(Some(start))
    }

    /// The schedule of the translations: FreeSurfer's file, else (by default) that of the user's FSL.
    fn translations(&mut self) -> Option<Vec<u8>> {
        let own = file_of(self.p, TRANSLATIONS);
        if self.p.mode().reproduce() || there(&own) {
            return Some(own);
        }
        let fsl = self.p.env.get("FSLDIR").map(<[u8]>::to_vec);
        let theirs = fsl.map(|d| [&d[..], b"/etc/flirtsch/xyztrans.sch"].concat());
        let found = theirs.filter(|f| there(f));
        if found.is_none() {
            self.p.put_err(b"larmorx: fslregister: no first run over translations alone, as neither FreeSurfer nor FSL is there with its schedule (--no-trans leaves it out)\n");
        }
        found
    }

    /// FLIRT: over translations, then the full search.
    fn registered(&mut self, mut start: Option<Vec<u8>>) -> Result<(), Stop> {
        let mut base = words(&["flirt.fsl"]);
        with(&mut base, "-ref", &self.fixed());
        with(&mut base, "-in", &self.moving());
        with(&mut base, "-bins", &self.o.bins);
        with(&mut base, "-cost", &self.o.cost);
        with(&mut base, "-dof", &self.o.parameters);
        for axis in ["-searchrx", "-searchry", "-searchrz"] {
            with(&mut base, axis, &[b"-", &self.o.angle[..]].concat());
            base.push(self.o.angle.clone());
        }
        with(&mut base, "-verbose", &self.o.verbose);
        if self.o.translations
            && let Some(schedule) = self.translations()
        {
            let mut argv = base.clone();
            let made = self.within("fslmat0.trans.mat");
            with(&mut argv, "-omat", &made);
            with(&mut argv, "-schedule", &schedule);
            if let Some(name) = &start {
                with(&mut argv, "-init", name);
            }
            self.searched(&argv)?;
            start = Some(made);
        }
        let mut argv = base;
        with(&mut argv, "-omat", &self.matrix);
        if let Some(name) = &start {
            with(&mut argv, "-init", name);
        }
        let schedule = file_of(self.p, FULL);
        if self.o.scheduled && (self.p.mode().reproduce() || there(&schedule)) {
            with(&mut argv, "-schedule", &schedule);
        }
        if self.o.out.is_some() {
            with(&mut argv, "-o", &self.within("outvol.fslregister.nii"));
        }
        self.searched(&argv)?;
        let times = larmorx_core::cscan::sscanf_f64(&self.o.times).unwrap_or(1.0);
        let mut again = argv;
        with(&mut again, "-init", &self.matrix);
        for k in (2..).take_while(|&k| f64::from(k) <= times) {
            self.tell(&[format!("Iteration {k}").as_bytes()]);
            self.searched(&again)?;
        }
        Ok(())
    }

    fn searched(&mut self, argv: &[Vec<u8>]) -> Result<(), Stop> {
        self.now();
        self.here();
        let status = self.by_fsl(argv, true);
        self.unless(status, Some("ERROR: flirt"))
    }

    /// The volume on the reference's grid, and FLIRT's matrix as a registration of FreeSurfer's.
    fn results(&mut self, turned: Option<bool>) -> Result<(), Stop> {
        if let Some(out) = self.o.out.clone() {
            let made = self.within("outvol.fslregister.nii");
            self.now();
            self.here();
            let status = self.shown(&[b"mri_convert".to_vec(), made, out]);
            self.unless(status, Some("ERROR: mri_convert of output volume"))?;
        }
        let over = turned == Some(true);
        let mut argv = words(&["tkregister2_cmdl"]);
        with(&mut argv, "--s", &self.o.subject);
        let volume = if over {
            self.moving()
        } else {
            self.o.mov.clone()
        };
        with(&mut argv, "--mov", &volume);
        with(&mut argv, "--targ", &self.o.reference);
        argv.extend(words(&["--fstarg"]));
        with(&mut argv, "--reg", &self.o.reg);
        with(&mut argv, "--fslreg", &self.matrix);
        argv.extend(words(&["--noedit"]));
        let status = self.shown(&argv);
        self.unless(status, None)?;
        if over {
            let mut argv = words(&["mri_matrix_multiply"]);
            with(&mut argv, "-im", &self.within("swapreg.dat"));
            with(&mut argv, "-im", &self.o.reg);
            with(&mut argv, "-om", &self.o.reg);
            let status = self.shown(&argv);
            self.unless(status, None)?;
        }
        Ok(())
    }

    /// Whether left and right have changed places: FreeSurfer's script asks the subject's name (FS-2234), larmorx the registration.
    fn reversed(&mut self, turned: Option<bool>) -> Result<(), Stop> {
        let theirs = reversal::by_name(&self.o.subject);
        let text = std::fs::read(path_of(&self.o.reg)).unwrap_or_default();
        let ours = reversal::by_matrix(&text, turned.is_some());
        let reproduce = self.p.mode().reproduce();
        if theirs != Ok(ours) {
            let told = ["by the registration", "by the subject's name"];
            self.p.note(&FS_2234, told[usize::from(reproduce)]);
        }
        let warned = match theirs {
            _ if !reproduce => ours,
            Ok(warned) => warned,
            Err(text) => {
                self.p.put_err(text.as_bytes());
                false
            }
        };
        if warned {
            line(self.p, &[]);
            self.tell(&[b"WARNING: possible left-right reversal"]);
            line(self.p, &[]);
        }
        Ok(())
    }

    /// `--bbr`: the registration refined by the surfaces.
    fn refined(&mut self) -> Result<(), Stop> {
        let Some(name) = self.o.refined.clone() else {
            return Ok(());
        };
        let mut argv = words(&["mri_segreg"]);
        with(&mut argv, "--reg", &self.o.reg);
        with(&mut argv, "--mov", &self.o.mov);
        with(&mut argv, "--out-reg", &name);
        with(&mut argv, "--cost", &[&name[..], b".segreg.cost"].concat());
        let fix = self.p.mode().fix();
        if !self.o.refined_masked {
            let told = ["without an effect", "given to mri_segreg"];
            self.p.note(&FS_2235, told[usize::from(fix)]);
            if fix {
                argv.extend(words(&["--no-mask"]));
            }
        }
        if self.shown(&argv) == 0 {
            return Ok(());
        }
        let told = ["the script goes on", "an error"];
        self.p.note(&FS_2235, told[usize::from(fix)]);
        self.unless(i32::from(fix), Some("ERROR: mri_segreg failed"))
    }

    /// A step that neither the script's log nor its lines tell of: its own streams pass.
    fn unsaid(&mut self, argv: &[Vec<u8>]) -> i32 {
        let p = &mut *self.p;
        p.flush();
        let (status, notices) = launch(argv, &self.env, p.mode(), None, |from, text| match from {
            Stream::Out => p.put_out(text),
            Stream::Err => p.put_err(text),
        });
        for n in notices {
            self.p.note(n.defect, n.detail);
        }
        status
    }

    fn end(&mut self) {
        if self.o.cleanup {
            self.tell(&[b"Cleaning up"]);
            let _ = std::fs::remove_dir_all(path_of(&self.tmp));
        }
        let begun = self.begun_text.clone();
        let now = self.p.now();
        let ended = date(self.p, now);
        self.tell(&[b" "]);
        self.tell(&[b"Started at ", &begun, b" "]);
        self.tell(&[b"Ended   at ", &ended]);
        self.tell(&[b" "]);
        self.tell(&[b"fslregister Done"]);
        line(self.p, &[b" "]);
        line(self.p, &[b"To check results, run:"]);
        let surface = [&self.subjects[..], b"/", &self.o.subject, b"/surf/lh.orig"].concat();
        let more: &[u8] = if there(&surface) { b"--surf orig" } else { b"" };
        let (mov, reg) = (self.o.mov.clone(), self.o.reg.clone());
        line(
            self.p,
            &[b"tkregisterfv --mov ", &mov, b" --reg ", &reg, b" ", more],
        );
        line(self.p, &[b" "]);
    }
}
