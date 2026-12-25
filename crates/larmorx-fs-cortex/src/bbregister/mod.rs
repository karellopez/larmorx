// SPDX-License-Identifier: Apache-2.0
//! `bbregister` (`specs/bbregister.md`): a volume registered to a subject's anatomy, a script of FreeSurfer's programs.
//!
//! [`options`] reads the command line; [`Script`] makes the script's steps, each a program of larmorx's clean rooms called as a function
//! ([`steps`]); nothing else is started. What the steps pass on goes through the script's temporary folder, as in FreeSurfer, so that
//! `--tmp` leaves the same files.

mod options;
mod steps;

use std::fs::{File, OpenOptions};
use std::io::Write;

use larmorx_core::cscan::sscanf_f64;
use larmorx_core::defects::{FS_1274, FS_1277, FS_2023, FS_2055, FS_2056, FS_2352, FS_2353};
use larmorx_fs_core::clib::strerror;
use larmorx_fs_core::files::{file_exists, last_separator, path_of};
use larmorx_fs_core::io::errno_of;
use larmorx_fs_core::io::format::extension;
use larmorx_fs_core::strings::file_name_only;
use larmorx_fs_core::system;
use larmorx_fs_core::{Process, Stop};

use options::{FIRST, First, Options, Reach, checked, parse};
use steps::{Stream, launch};

pub(crate) type Name = Option<Vec<u8>>;

const PROGRAM: &str = "bbregister";
const VERSION: &[u8] = b"bbregister 8.2.0\n";
const HELP: &[u8] = include_bytes!("help.txt");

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

/// The words of a command line.
fn words(texts: &[&str]) -> Vec<Vec<u8>> {
    texts.iter().map(|t| t.as_bytes().to_vec()).collect()
}

/// An option and its value.
fn with(args: &mut Vec<Vec<u8>>, option: &str, value: &[u8]) {
    args.push(option.as_bytes().to_vec());
    args.push(value.to_vec());
}

fn also(args: &mut Vec<Vec<u8>>, option: &str, when: bool) {
    if when {
        args.push(option.as_bytes().to_vec());
    }
}

/// A name without its last part's ending, when it is one of these.
fn without<'a>(name: &'a [u8], ends: &[&str]) -> &'a [u8] {
    ends.iter()
        .find_map(|e| name.strip_suffix(e.as_bytes()))
        .unwrap_or(name)
}

/// `dirname`.
fn folder_of(name: &[u8]) -> Vec<u8> {
    match last_separator(name) {
        Some(0) => b"/".to_vec(),
        Some(k) => name[..k].to_vec(),
        None => b".".to_vec(),
    }
}

/// The program.
pub(crate) fn program(p: &mut Process, argv: &[Vec<u8>]) -> Result<i32, Stop> {
    script(p, argv.get(1..).unwrap_or_default())
}

/// The script with its arguments.
fn script(p: &mut Process, args: &[Vec<u8>]) -> Result<i32, Stop> {
    if args.is_empty() {
        line(
            p,
            &[b"Usage: bbregister --s <subj> --mov <volid> --reg <regfile> --<contrast>"],
        );
        return Err(refuse(p, &[b"Help:  bbregister --help"]));
    }
    let is = |list: &[&str]| args.iter().any(|a| list.iter().any(|w| a == w.as_bytes()));
    let holds = |w: &str| {
        args.iter()
            .any(|a| a.windows(w.len()).any(|x| x == w.as_bytes()))
    };
    let version = is(&["-version", "--version"]);
    let inside = !version && holds("-version");
    if inside {
        let told = [
            "the version, as a word holds -version",
            "the option alone asks for the version",
        ];
        p.note(&FS_1274, told[usize::from(p.mode().fix())]);
    }
    if version || (inside && p.mode().reproduce()) {
        p.put_out(VERSION);
        return Ok(0);
    }
    if is(&["-h", "-u", "-help", "--help", "-usage", "--usage"]) {
        p.put_out(HELP);
        return Ok(1);
    }
    if p.mode().reproduce() {
        installed(p)?;
    }
    let mut o = parse(p, args)?;
    checked(p, &mut o)?;
    if let Some(x) = p.env.get("BBR_TEST_TOLERANCE").map(<[u8]>::to_vec) {
        // (FreeSurfer waits two seconds then)
        line(p, &[b"\nWARNING: using BBR_TEST_TOLERANCE ", &x, b"\n"]);
        (o.tolerance, o.line_tolerance) = (x.clone(), x);
    }
    if args
        .iter()
        .any(|a| a.is_empty() || a.iter().any(|c| b" \t*?[]{}$`\"'\\".contains(c)))
    {
        p.note(&FS_1277, "every name as given");
    }
    let mut run = Script::begin(p, o, args);
    run.go()
}

/// FreeSurfer's folder, which every script of it asks for (FS-2023).
fn installed(p: &mut Process) -> Result<(), Stop> {
    let Some(home) = p.env.get("FREESURFER_HOME").map(<[u8]>::to_vec) else {
        p.note(&FS_2023, "FreeSurfer's end");
        p.put_err(b"FREESURFER_HOME: Undefined variable.\n");
        return Err(Stop::Exit(1));
    };
    let sources = [&home[..], b"/sources.csh"].concat();
    if !file_exists(&sources) {
        p.note(&FS_2023, "FreeSurfer's end");
        p.put_err(&[&sources[..], b": No such file or directory.\n"].concat());
        return Err(Stop::Exit(1));
    }
    Ok(())
}

struct Script<'a> {
    p: &'a mut Process,
    o: Options,
    args: &'a [Vec<u8>],
    log: Option<File>,
    log_name: Vec<u8>,
    tmp: Vec<u8>,
    /// The result: a `register.dat`.
    reg: Vec<u8>,
    threads: Vec<u8>,
    template: Vec<u8>,
    /// The first registration and the first pass's.
    first: Vec<u8>,
    pass: Vec<u8>,
    begun: i64,
    begun_text: Vec<u8>,
}

impl<'a> Script<'a> {
    fn begin(p: &'a mut Process, o: Options, args: &'a [Vec<u8>]) -> Script<'a> {
        let reg = match (&o.reg, &o.lta) {
            (Some(r), _) => r.clone(),
            (None, Some(l)) => {
                let end = extension(l).map_or(0, |e| e.len() + 1);
                [&l[..l.len() - end], b".dat"].concat()
            }
            // (`--init-surf-cost-only` needs no result)
            (None, None) => Vec::new(),
        };
        let process = std::process::id();
        let tmp = o.tmp.clone().unwrap_or_else(|| {
            let folder = folder_of(&reg);
            let own = format!("/tmp.bbregister.{process}");
            let name = [&folder[..], own.as_bytes()].concat();
            // (FreeSurfer's runs are processes of their own; larmorx's may share one)
            let free = |n: &Vec<u8>| !path_of(n).exists();
            let more = (2..).map(|k| [&name[..], format!(".{k}").as_bytes()].concat());
            std::iter::once(name.clone())
                .chain(more)
                .find(free)
                .unwrap_or(name)
        });
        let threads = threads(p, &o);
        let begun = p.now();
        let begun_text = date(p, begun);
        Script {
            template: Vec::new(),
            first: Vec::new(),
            pass: Vec::new(),
            log: None,
            log_name: b"/dev/null".to_vec(),
            p,
            o,
            args,
            tmp,
            reg,
            threads,
            begun,
            begun_text,
        }
    }

    /// The script's name as its log gives it.
    fn own_name(&self) -> Vec<u8> {
        match self.p.env.get("FREESURFER_HOME") {
            Some(h) => [h, b"/bin/bbregister"].concat(),
            None => PROGRAM.as_bytes().to_vec(),
        }
    }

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

    /// A step: its command line, then its text; a step that fails ends the script. `errors`: its standard error goes to the log too.
    fn step(&mut self, program: &str, args: Vec<Vec<u8>>, errors: bool) -> Result<(), Stop> {
        let mut argv = vec![program.as_bytes().to_vec()];
        argv.extend(args);
        let shown = argv.join(&b' ');
        self.tell(&[&shown]);
        let status = self.quietly(&argv, errors);
        // (what the script's shell says of a program that crashed)
        match status {
            0 => return Ok(()),
            crate::CRASHED => self.p.put_err(b"Segmentation fault \n"),
            crate::ABORTED => self.p.put_err(b"Abort \n"),
            _ => {}
        }
        Err(Stop::Exit(1))
    }

    fn quietly(&mut self, argv: &[Vec<u8>], errors: bool) -> i32 {
        self.p.flush();
        let env = self.environment();
        let (p, log) = (&mut *self.p, &mut self.log);
        let (status, notices) = launch(argv, &env, p.mode(), |from, text| {
            if from == Stream::Err && !errors {
                p.put_err(text);
                return;
            }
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

    fn environment(&self) -> larmorx_fs_core::Environment {
        let mut env = self.p.env.clone();
        env.set(b"SUBJECTS_DIR", &self.o.subjects);
        if !env.is_set("USER")
            && let Some(user) = system::effective_user()
        {
            // (the script's shell sets it)
            env.set(b"USER", &user);
        }
        env.set(b"OMP_NUM_THREADS", &self.threads);
        env.set(b"FS_OMP_NUM_THREADS", &self.threads);
        env
    }

    fn go(&mut self) -> Result<i32, Stop> {
        self.start()?;
        if self.o.best {
            self.best()?;
        } else {
            self.prepared()?;
            if self.passes()? {
                return Ok(0);
            }
        }
        self.finished()
    }

    /// The temporary folder, the log and its first lines (§2).
    fn start(&mut self) -> Result<(), Stop> {
        make_folder(self.p, &self.tmp.clone())?;
        line(self.p, &[b"tmp ", &self.tmp]);
        if self.o.log {
            let own = file_name_only(&self.reg);
            let stem = without(&own, &[".dat", ".lta"]);
            self.log_name = [&folder_of(&self.reg)[..], b"/", stem, b".log"].concat();
            if file_exists(&self.log_name) {
                let old = [&self.log_name[..], b".old"].concat();
                let _ = std::fs::rename(path_of(&self.log_name), path_of(&old));
            }
        }
        line(self.p, &[b"Log file is ", &self.log_name]);
        if self.o.log {
            let file = OpenOptions::new()
                .create(true)
                .append(true)
                .open(path_of(&self.log_name));
            match file {
                Ok(f) => self.log = Some(f),
                Err(e) => {
                    let why = strerror(errno_of(&e));
                    let text = [&self.log_name[..], b": ", why.as_bytes(), b".\n"].concat();
                    self.p.put_err(&text);
                    return Err(Stop::Exit(1));
                }
            }
        }
        self.logged(b"Logfile for bbregister\n");
        let now = self.begun_text.clone();
        self.tell(&[&now]);
        self.tell(&[]);
        let subjects = self.o.subjects.clone();
        self.tell(&[b"setenv SUBJECTS_DIR ", &subjects]);
        let folder = system::working_directory().unwrap_or_default();
        self.tell(&[b"cd ", &folder]);
        let home = self.p.env.get("FREESURFER_HOME").map(<[u8]>::to_vec);
        let own = self.own_name();
        let args = self.args.join(&b' ');
        self.tell(&[&own, b" ", &args]);
        self.tell(&[]);
        self.both(VERSION);
        self.tell(&[&uname()]);
        self.tell(&[b"FREESURFER_HOME ", home.as_deref().unwrap_or_default()]);
        Ok(())
    }

    /// The template, the first registration, the shift map (§2).
    fn prepared(&mut self) -> Result<(), Stop> {
        let mov = self.o.mov.clone().unwrap_or_default();
        self.template = self
            .o
            .template
            .clone()
            .unwrap_or_else(|| self.within("template.mgh"));
        let mut a = vec![mov, self.template.clone()];
        if let Some(n) = &self.o.frame {
            with(&mut a, "--frame", n);
        }
        also(&mut a, "--mid-frame", self.o.middle);
        self.step("mri_convert", a, true)?;
        if let Some(mm) = self.o.fwhm.clone() {
            self.tell(&[b"Smoothing template by ", &mm]);
            let mut a = words(&["--so"]);
            with(&mut a, "--fwhm", &mm);
            with(&mut a, "--i", &self.template);
            with(&mut a, "--o", &self.template);
            self.step("mri_fwhm", a, true)?;
        }
        self.first = self.within("reg.init.dat");
        if let Some(start) = self.o.start.clone() {
            self.given(&start)?;
        } else {
            self.computed()?;
        }
        if let Some(name) = self.o.first_out.clone() {
            self.copied(&self.first.clone(), &name)?;
        }
        if let (Some(map), Some(by)) = (self.o.vsm.clone(), self.o.vsm_factor.clone()) {
            let scaled = self.within("vsm.mul.nii.gz");
            let age = |n: &[u8]| {
                std::fs::metadata(path_of(n))
                    .and_then(|m| m.modified())
                    .ok()
            };
            if age(&scaled).is_none() || age(&scaled) < age(&map) {
                let mut a = Vec::new();
                with(&mut a, "--mul", &by);
                a.push(map);
                with(&mut a, "--o", &scaled);
                self.step("mri_concat", a, true)?;
            }
            self.o.vsm = Some(scaled);
        }
        Ok(())
    }

    /// `--init-reg`: a registration that is there, an array turned into a `register.dat`.
    fn given(&mut self, start: &[u8]) -> Result<(), Stop> {
        let process = std::process::id();
        let answer = self.within(&format!("islta.{process}"));
        let probe = self.within(&format!("islta.{process}.lta"));
        let mut argv = words(&["lta_convert"]);
        with(&mut argv, "--inlta", start);
        with(&mut argv, "--outlta", &probe);
        let env = self.environment();
        let (status, _) = launch(&argv, &env, self.p.mode(), |_, _| ());
        let _ = std::fs::remove_file(path_of(&probe));
        let is = if status == 0 { "1" } else { "0" };
        self.tell(&[is.as_bytes()]);
        let _ = std::fs::write(path_of(&answer), format!("{is}\n"));
        self.first = start.to_vec();
        if status == 0 {
            self.tell(&[b"Changing from LTA to register.dat"]);
            self.first = self.within(&format!("init.reg.{process}.dat"));
            let mut a = Vec::new();
            with(&mut a, "--inlta", start);
            with(&mut a, "--outreg", &self.first);
            self.step("lta_convert", a, false)?;
        }
        Ok(())
    }

    /// The first registration computed (of the intermediate volume when there is one).
    fn computed(&mut self) -> Result<(), Stop> {
        let subject = self.o.subject.clone().unwrap_or_default();
        let (volume, reg) = match &self.o.between {
            Some(b) => (b.clone(), self.within("reg.intermediate.dat")),
            None => (self.template.clone(), self.first.clone()),
        };
        let mut a = Vec::new();
        match self.o.first {
            First::Coreg => {
                if self.o.feat.is_some() && !self.o.first_given {
                    self.p.note(&FS_2352, "without fslregister");
                }
                with(&mut a, "--s", &subject);
                with(&mut a, "--mov", &volume);
                with(&mut a, "--regdat", &reg);
                with(&mut a, "--reg", &self.within("mri_coreg.lta"));
                with(&mut a, "--nthreads", &self.threads);
                let n = self
                    .o
                    .coreg_parameters
                    .as_ref()
                    .unwrap_or(&self.o.parameters);
                with(&mut a, "--dof", n);
                a.extend(words(&[
                    "--sep",
                    "4",
                    "--ftol",
                    ".0001",
                    "--linmintol",
                    ".01",
                ]));
                let regions =
                    [&self.o.subjects[..], b"/", &subject, b"/mri/aparc+aseg.mgz"].concat();
                also(
                    &mut a,
                    "--no-ref-mask",
                    !self.o.coreg_mask || !file_exists(&regions),
                );
                self.step("mri_coreg", a, true)?;
            }
            First::Header => {
                with(&mut a, "--s", &subject);
                with(&mut a, "--mov", &volume);
                a.extend(words(&["--regheader"]));
                with(&mut a, "--reg", &reg);
                a.extend(words(&["--noedit"]));
                self.step("tkregister2_cmdl", a, true)?;
            }
            First::Rr => {
                let end = [&self.o.first_target[..], b".mgz"].concat();
                let target = [&self.o.subjects[..], b"/", &subject, b"/mri/", &end].concat();
                let array = self.within("rr.lta");
                with(&mut a, "--mov", &volume);
                with(&mut a, "--dst", &target);
                with(&mut a, "--lta", &array);
                a.extend(words(&["--cost", "NMI", "--nosym"]));
                self.step("mri_robust_register", a, true)?;
                let mut a = Vec::new();
                with(&mut a, "--mov", &volume);
                with(&mut a, "--s", &subject);
                with(&mut a, "--lta", &array);
                with(&mut a, "--reg", &reg);
                self.step("tkregister2_cmdl", a, true)?;
            }
            First::Fsl => {
                with(&mut a, "--s", &subject);
                with(&mut a, "--mov", &volume);
                with(&mut a, "--reg", &reg);
                a.extend(words(&["--niters", "1", "--maxangle", "90"]));
                with(&mut a, "--tmp", &self.within("fslregister"));
                with(&mut a, "--dof", &self.o.fsl_parameters);
                with(
                    &mut a,
                    "--fsvol",
                    &[&self.o.first_target[..], b".mgz"].concat(),
                );
                a.extend(words(&[if self.o.fsl_bet {
                    "--betmov"
                } else {
                    "--nobetmov"
                }]));
                if self.o.fsl_swap {
                    a.extend(words(&["--allow-swap", "--trans"]));
                }
                also(&mut a, "--nolog", !self.o.log);
                self.step("fslregister", a, true)?;
            }
            First::Spm => {
                with(&mut a, "--s", &subject);
                with(&mut a, "--mov", &volume);
                with(&mut a, "--reg", &reg);
                with(&mut a, "--tmp", &self.within("spmregister"));
                also(&mut a, "--nolog", !self.o.log);
                also(&mut a, "--nii", self.o.spm_nii);
                self.step("spmregister", a, true)?;
            }
        }
        if let Some(between) = self.o.between.clone() {
            let mut a = Vec::new();
            with(&mut a, "--s", &subject);
            with(&mut a, "--mov", &self.template);
            with(&mut a, "--int", &between);
            a.push(reg);
            a.extend(words(&["--noedit"]));
            with(&mut a, "--reg", &self.first);
            self.step("tkregister2_cmdl", a, true)?;
        }
        Ok(())
    }

    /// Where the volume is read in the cortex.
    fn reach(&self, a: &mut Vec<Vec<u8>>) {
        match &self.o.cortex {
            Reach::Part(x) => with(a, "--gm-proj-frac", x),
            Reach::Distance(x) => with(a, "--gm-proj-abs", x),
        }
    }

    fn contrast(&self, a: &mut Vec<Vec<u8>>, pass: usize) {
        let white = self.o.white_brighter == Some(true);
        with(
            a,
            if white { "--wm-gt-gm" } else { "--gm-gt-wm" },
            &self.o.slopes[pass],
        );
    }

    fn masks(&self, a: &mut Vec<Vec<u8>>) {
        if let Some([l, r]) = &self.o.masks {
            with(a, "--lh-mask", l);
            with(a, "--rh-mask", r);
        }
    }

    fn side(&self, a: &mut Vec<Vec<u8>>) {
        if let Some(h) = &self.o.side {
            a.push([b"--", &h[..], b"-only"].concat());
        }
    }

    /// The vertices left out by what the volume shows there, and the shift map.
    fn map(&self, a: &mut Vec<Vec<u8>>) {
        also(a, "--mask", self.o.epi_mask);
        also(a, "--no-cortex-label", !self.o.cortex_label);
        if let Some(v) = &self.o.vsm {
            with(a, "--vsm", v);
            a.push(self.o.vsm_axis.clone());
        }
        if let Some(r) = &self.o.vsm_reg {
            with(a, "--vsm-reg", r);
        }
    }

    fn label(&self, a: &mut Vec<Vec<u8>>) {
        if let Some(l) = &self.o.label {
            with(a, "--label", l);
        }
    }

    fn first_cost(&self, a: &mut Vec<Vec<u8>>, stem: bool) {
        if let Some(s) = self.o.first_surface_cost.as_ref().filter(|_| stem) {
            with(a, "--init-surf-cost", s);
        }
        also(a, "--init-surf-cost-only", self.o.first_surface_cost_only);
    }

    fn target(&self, a: &mut Vec<Vec<u8>>) {
        also(a, "--include-zero-voxels", self.o.zeros);
        if let Some(t) = &self.o.target {
            with(a, "--target-volume", t);
        }
    }

    /// The two passes (§3): whether the script ends after them.
    fn passes(&mut self) -> Result<bool, Stop> {
        let subject = self.o.subject.clone().unwrap_or_default();
        self.pass = self.within("bbr.pass1.dat");
        if self.o.first_pass {
            let mut a = Vec::new();
            with(&mut a, "--mov", &self.template);
            with(&mut a, "--init-reg", &self.first);
            with(&mut a, "--out-reg", &self.pass);
            with(&mut a, "--subsamp-brute", &self.o.first_every);
            with(&mut a, "--subsamp", &self.o.first_every);
            a.extend(words(&["--tol", "1e-4", "--tol1d", "1e-3", "--brute"]));
            let [most, step] = &self.o.grid;
            a.extend([[b"-", &most[..]].concat(), most.clone(), step.clone()]);
            with(&mut a, "--surf", &self.o.surface);
            with(&mut a, "--s", &subject);
            self.reach(&mut a);
            self.contrast(&mut a, 0);
            self.label(&mut a);
            self.masks(&mut a);
            self.side(&mut a);
            self.first_cost(&mut a, true);
            self.map(&mut a);
            self.target(&mut a);
            if let Some(x) = &self.o.random {
                with(&mut a, "--trans-rand", x);
                with(&mut a, "--rot-rand", x);
            }
            self.step("mri_segreg", a, true)?;
            if self.o.first_surface_cost_only {
                return self.only();
            }
        } else {
            self.copied(&self.first.clone(), &self.pass.clone())?;
        }
        self.second()?;
        if self.o.first_surface_cost_only {
            return self.only();
        }
        let costs =
            std::fs::read(path_of(&[&self.reg[..], b".mincost"].concat())).unwrap_or_default();
        let costs = costs
            .split(|&c| c == b'\n')
            .next()
            .unwrap_or_default()
            .to_vec();
        self.tell(&[b"MinCost: ", &costs]);
        if let Some(name) = self.o.distances.clone() {
            self.distances(&subject, &name)?;
        }
        Ok(false)
    }

    fn second(&mut self) -> Result<(), Stop> {
        let beside = |end: &str| [&self.reg[..], end.as_bytes()].concat();
        let mut a = Vec::new();
        with(&mut a, "--mov", &self.template);
        with(&mut a, "--init-reg", &self.pass);
        with(&mut a, "--out-reg", &self.reg);
        with(&mut a, "--interp", &self.o.interpolation);
        with(&mut a, "--wm-proj-abs", &self.o.white);
        with(&mut a, "--tol", &self.o.tolerance);
        with(&mut a, "--tol1d", &self.o.line_tolerance);
        with(&mut a, "--c0", &self.o.offset);
        with(&mut a, "--mincost", &beside(".mincost"));
        with(&mut a, "--dof", &self.o.parameters);
        with(&mut a, "--nmax", &self.o.most);
        with(&mut a, "--param", &beside(".param"));
        with(&mut a, "--surf", &self.o.surface);
        if self.o.second_grid {
            a.extend(words(&["--brute", "-0.1", "0.1", "0.1"]));
        }
        if self.o.keep_current {
            with(&mut a, "--cur-reg", &self.within("reg.curopt.dat"));
        }
        self.reach(&mut a);
        with(&mut a, "--nsub", &self.o.every);
        self.masks(&mut a);
        self.side(&mut a);
        self.map(&mut a);
        if let Some(out) = &self.o.out {
            with(&mut a, "--o", out);
        }
        self.label(&mut a);
        self.contrast(&mut a, 1);
        self.first_cost(&mut a, !self.o.first_pass);
        if let Some(s) = &self.o.surface_cost {
            with(&mut a, "--surf-cost", s);
        }
        if let Some(s) = &self.o.surface_contrast {
            with(&mut a, "--surf-con", s);
        }
        also(&mut a, "--penalty-abs", self.o.abs);
        if let Some(f) = &self.o.first_cost {
            with(&mut a, "--initcost", f);
        }
        if let Some(f) = &self.o.distances_of_first {
            with(&mut a, "--rms", f);
        }
        self.target(&mut a);
        self.step("mri_segreg", a, true)
    }

    /// `--init-surf-cost-only`'s end.
    fn only(&mut self) -> Result<bool, Stop> {
        self.cleaned();
        self.tell(&[b"InitSurfCostOnly requested, so exiting now"]);
        self.tell(&[b"bbregister Done"]);
        Ok(true)
    }

    fn cleaned(&self) {
        if self.o.cleanup {
            let _ = std::fs::remove_dir_all(path_of(&self.tmp));
        }
    }

    /// `--rms`: how far the registration moved the white surface.
    fn distances(&mut self, subject: &[u8], name: &[u8]) -> Result<(), Stop> {
        let answer = self.within("rh.rms");
        let sides = match &self.o.side {
            Some(h) => vec![h.clone()],
            None => vec![b"lh".to_vec(), b"rh".to_vec()],
        };
        let mut all = Vec::new();
        for h in sides {
            let mut a = Vec::new();
            with(&mut a, "--reg", &self.first);
            with(&mut a, "--reg-diff", &self.reg);
            a.extend(words(&["--sval-xyz", "white"]));
            with(&mut a, "--rms", &answer);
            with(&mut a, "--s", subject);
            with(&mut a, "--hemi", &h);
            self.step("mri_surf2surf", a, true)?;
            let text = std::fs::read(path_of(&answer)).unwrap_or_default();
            all.extend(
                text.split(u8::is_ascii_whitespace)
                    .filter(|w| !w.is_empty())
                    .map(<[u8]>::to_vec),
            );
        }
        let all = all.join(&b' ');
        self.tell(&[b"Final RMS ", &all]);
        if let Err(e) = std::fs::write(path_of(name), [&all[..], b"\n"].concat()) {
            let why = strerror(errno_of(&e));
            self.p
                .put_err(&[name, b": ", why.as_bytes(), b".\n"].concat());
            return Err(Stop::Exit(1));
        }
        Ok(())
    }

    /// `cp`.
    fn copied(&mut self, from: &[u8], to: &[u8]) -> Result<(), Stop> {
        if let Err(e) = std::fs::copy(path_of(from), path_of(to)) {
            let why = strerror(errno_of(&e));
            let text = [
                b"cp: cannot create regular file '",
                to,
                b"': ",
                why.as_bytes(),
                b"\n",
            ];
            self.p.put_err(&text.concat());
            return Err(Stop::Exit(1));
        }
        Ok(())
    }

    /// `--init-best` (§4): the script once for every way, the lowest cost kept.
    fn best(&mut self) -> Result<(), Stop> {
        let asked = self.o.best_of.clone();
        let named = |w: &First| FIRST.into_iter().find(|(x, _)| x == w);
        let ways: Vec<(First, &str)> = match asked.is_empty() {
            true => FIRST.to_vec(),
            false => asked.iter().filter_map(named).collect(),
        };
        let names = ways.iter().map(|(_, n)| *n).collect::<Vec<_>>().join(" ");
        self.tell(&[b"Finding best from init methods ", names.as_bytes()]);
        let own = file_name_only(&self.reg);
        let mut costs = Vec::new();
        for (_, way) in &ways {
            let now = self.p.now();
            let now = date(self.p, now);
            self.tell(&[b"#I# ", way.as_bytes(), b" ", &now]);
            let folder = self.within(&format!("init.{way}"));
            let reg = [&folder[..], b"/", &own].concat();
            let mut args = self.args.to_vec();
            args.extend(words(&["--no-init-best", &format!("--init-{way}")]));
            with(&mut args, "--reg", &reg);
            args.extend(words(&["--nolog"]));
            with(
                &mut args,
                "--tmpdir",
                &[&folder[..], b"/tmp.bbregister"].concat(),
            );
            let own = self.own_name();
            self.tell(&[&own, b" ", &args.join(&b' ')]);
            self.once(&args)?;
            let cost =
                std::fs::read(path_of(&[&reg[..], b".mincost"].concat())).unwrap_or_default();
            let cost = cost
                .split(u8::is_ascii_whitespace)
                .next()
                .unwrap_or_default()
                .to_vec();
            costs.push((sscanf_f64(&cost).unwrap_or(f64::INFINITY), cost, *way, reg));
        }
        costs.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.2.cmp(b.2)));
        let (_, _, way, reg) = costs[0].clone();
        self.tell(&[
            b"MM mincost ",
            way.as_bytes(),
            b" -------------------------",
        ]);
        for (_, cost, way, _) in &costs.clone() {
            self.tell(&[way.as_bytes(), b" ", cost]);
        }
        self.tell(&[b"MM mincost -------------------------"]);
        self.kept(&reg)
    }

    /// One run within the run: its standard output in the log too.
    fn once(&mut self, args: &[Vec<u8>]) -> Result<(), Stop> {
        let (status, out, err) = larmorx_fs_volumes::transform::apart(self.p, |p| script(p, args));
        self.both(&out);
        self.p.put_err(&err);
        match status {
            Ok(0) => Ok(()),
            _ => Err(Stop::Exit(1)),
        }
    }

    /// Every file whose name begins so, copied beside the result.
    fn kept(&mut self, stem: &[u8]) -> Result<(), Stop> {
        let (from, to) = (folder_of(stem), folder_of(&self.reg));
        let begin = file_name_only(stem);
        let list = std::fs::read_dir(path_of(&from)).map_err(|_| Stop::Exit(1))?;
        let mut names: Vec<Vec<u8>> = list
            .flatten()
            .map(|e| larmorx_fs_core::env::os_bytes(&e.file_name()))
            .filter(|n| n.starts_with(&begin))
            .collect();
        names.sort();
        let files: Vec<Vec<u8>> = names
            .iter()
            .map(|n| [&from[..], b"/", n].concat())
            .collect();
        self.tell(&[b"cp ", &files.join(&b' '), b" ", &to]);
        for (n, file) in names.iter().zip(&files) {
            self.copied(file, &[&to[..], b"/", n].concat())?;
        }
        Ok(())
    }

    /// `--feat`'s last step (§2): the registration by its other name, then the anatomy's to FSL's standard brain by `mni152reg`,
    /// which larmorx does not have.
    fn standard(&mut self, folder: &[u8]) -> Result<(), Stop> {
        let to = [folder, b"/reg/freesurfer/"].concat();
        self.copied(&self.reg.clone(), &[&to[..], b"register.dat"].concat())?;
        let subject = self.o.subject.clone().unwrap_or_default();
        self.tell(&[
            b"mni152reg --s ",
            &subject,
            b" --o ",
            &to,
            b"anat2std.register.dat",
        ]);
        let Some(fsl) = self.p.env.get("FSLDIR").map(<[u8]>::to_vec) else {
            self.p.put_err(b"FSLDIR: Undefined variable.\n");
            return Err(Stop::Exit(1));
        };
        let brain = [&fsl[..], b"/data/standard/MNI152_T1_2mm_brain.nii.gz"].concat();
        if !file_exists(&brain) {
            self.tell(&[b"ERROR: cannot find ", &brain]);
            return Err(Stop::Exit(1));
        }
        self.p.put_err(b"larmorx does not have a clean room of mni152reg yet, --feat's last step: the functional registration is written\n");
        Err(Stop::Exit(1))
    }

    /// The results' other forms and the last lines (§5).
    fn finished(&mut self) -> Result<i32, Stop> {
        let mov = self.o.mov.clone().unwrap_or_default();
        for (name, option) in [
            (self.o.fslmat.clone(), "--fslregout"),
            (self.o.lta.clone(), "--ltaout"),
        ] {
            let Some(name) = name else { continue };
            let mut a = Vec::new();
            with(&mut a, "--mov", &mov);
            with(&mut a, "--reg", &self.reg);
            a.extend(words(&["--noedit"]));
            with(&mut a, option, &name);
            if let Some(t) = self.o.target.clone() {
                let mut right = option == "--ltaout";
                if !right {
                    right = self.p.mode().fix();
                    let told = ["for the subject's orig", "for the target volume"];
                    self.p.note(&FS_2353, told[usize::from(right)]);
                }
                if right {
                    with(&mut a, "--targ", &t);
                }
            }
            self.step("tkregister2_cmdl", a, false)?;
        }
        if let Some(folder) = self.o.feat.clone() {
            self.standard(&folder)?;
        }
        if self.o.cleanup {
            self.tell(&[b"Cleaning up"]);
            self.cleaned();
        }
        self.tell(&[b" "]);
        let now = self.p.now();
        let (begun, ended) = (self.begun_text.clone(), date(self.p, now));
        self.tell(&[b"Started at ", &begun, b" "]);
        self.tell(&[b"Ended   at ", &ended]);
        let seconds = now - self.begun;
        self.tell(&[format!("BBR-Run-Time-Sec {seconds}").as_bytes()]);
        self.tell(&[b" "]);
        self.tell(&[b"bbregister Done"]);
        self.tell(&[b"To check results, run:"]);
        let shown = self.o.lta.clone().unwrap_or_else(|| self.reg.clone());
        let subjects = self.o.subjects.clone();
        let mov = self.o.template.clone().unwrap_or(mov);
        let side = self
            .o
            .side
            .clone()
            .map_or(Vec::new(), |h| [b"--", &h[..], b"-only"].concat());
        let first = [b"tkregisterfv --mov ", &mov[..], b" --reg ", &shown].concat();
        self.tell(&[&first, b" --surfs ", &side, b" --sd ", &subjects]);
        line(self.p, &[b" "]);
        self.judged()
    }

    /// `--cost-fail`.
    fn judged(&mut self) -> Result<i32, Stop> {
        let Some(limit) = self.o.limit.clone() else {
            return Ok(0);
        };
        let reproduce = self.p.mode().reproduce();
        if self.o.best {
            self.p.note(
                &FS_2055,
                if reproduce {
                    "never fails"
                } else {
                    "the cost kept is compared"
                },
            );
            if reproduce {
                self.p
                    .put_err(b"MinCostFile: Undefined variable.\n(standard_in) 1: syntax error\n");
                return Ok(0);
            }
        }
        let text =
            std::fs::read(path_of(&[&self.reg[..], b".mincost"].concat())).unwrap_or_default();
        let cost = text
            .split(u8::is_ascii_whitespace)
            .next()
            .unwrap_or_default()
            .to_vec();
        if !plain(&limit) {
            self.p.note(
                &FS_2056,
                if reproduce {
                    "never fails"
                } else {
                    "the number as C reads it"
                },
            );
            if reproduce {
                self.p.put_err(b"(standard_in) 1: syntax error\n");
                return Ok(0);
            }
        }
        let (Some(c), Some(l)) = (sscanf_f64(&cost), sscanf_f64(&limit)) else {
            return Ok(0);
        };
        if c <= l {
            return Ok(0);
        }
        self.tell(&[b"ERROR: bbregister ran to completion without error, but the "]);
        self.tell(&[
            b"  final cost (",
            &cost,
            b") exceed the given threshold (",
            &limit,
            b").",
        ]);
        for text in [
            "  Manually check the registration. Look for gross misregistrations,",
            "  left-right flips, or different subject identities for mov and targ.",
            "  A gross misregistration probably means the initialization failed.",
            "  If the registration is ok, rerun with a higher or no threshold.",
        ] {
            self.tell(&[text.as_bytes()]);
        }
        line(self.p, &[b" "]);
        Ok(1)
    }
}

/// A number as `bc` reads one: digits and a point, a minus before them.
fn plain(word: &[u8]) -> bool {
    let word = word.strip_prefix(b"-").unwrap_or(word);
    let points = word.iter().filter(|&&c| c == b'.').count();
    word.iter().any(u8::is_ascii_digit)
        && points <= 1
        && word.iter().all(|c| c.is_ascii_digit() || *c == b'.')
}

/// The threads of every step: `--threads`, the environment's count for FreeSurfer, or 1 (by default larmorx's own count first).
fn threads(p: &Process, o: &Options) -> Vec<u8> {
    let env = |name: &str| p.env.non_empty(name).map(<[u8]>::to_vec);
    let own = || env("OMP_NUM_THREADS").filter(|_| p.mode().fix());
    o.threads
        .clone()
        .or_else(|| env("FS_OMP_NUM_THREADS"))
        .or_else(own)
        .unwrap_or_else(|| b"1".to_vec())
}

/// `mkdir -p`.
fn make_folder(p: &mut Process, name: &[u8]) -> Result<(), Stop> {
    std::fs::create_dir_all(path_of(name)).map_err(|e| {
        let why = strerror(errno_of(&e));
        let text = [
            b"mkdir: cannot create directory \xe2\x80\x98",
            name,
            b"\xe2\x80\x99: ",
            why.as_bytes(),
            b"\n",
        ];
        p.put_err(&text.concat());
        Stop::Exit(1)
    })
}

/// `date`: `Fri Dec 25 03:29:26 CET 2026`.
fn date(p: &mut Process, now: i64) -> Vec<u8> {
    let text = p.local_c_string(now).unwrap_or_default();
    let zone = p.localtime(now).map(|t| t.zone).unwrap_or_default();
    // (the year is the last word)
    let at = text.iter().rposition(|&c| c == b' ').unwrap_or(text.len());
    [&text[..at], b" ", &zone, &text[at..]].concat()
}

/// `uname -a`.
fn uname() -> Vec<u8> {
    let machine = system::machine_type();
    let version = std::fs::read("/proc/sys/kernel/version").unwrap_or_default();
    let end = if cfg!(target_os = "linux") {
        &b"GNU/Linux"[..]
    } else {
        b""
    };
    let own = [
        system::system_name(),
        system::host_name().unwrap_or_default(),
        system::kernel_release().unwrap_or_default(),
        version.strip_suffix(b"\n").unwrap_or(&version).to_vec(),
        machine.clone(),
        machine.clone(),
        machine,
        end.to_vec(),
    ];
    own.iter()
        .filter(|w| !w.is_empty())
        .cloned()
        .collect::<Vec<_>>()
        .join(&b' ')
}
