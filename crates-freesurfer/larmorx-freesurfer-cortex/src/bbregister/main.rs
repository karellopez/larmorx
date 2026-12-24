// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `bbregister` (`scripts/bbregister`, 1,224 lines of tcsh; the shell model is `larmorx-freesurfer-volumes`'
//! `script.rs`): `bbregister --s <subject> --mov <volume> --reg <registration> --<contrast> [options]`.
//!
//! One frame of the volume is taken (`mri_convert`), a first registration made (`mri_coreg`; the scanner's
//! coordinates, `tkregister2_cmdl`; `mri_robust_register`; FSL's or SPM's; or the one given, `lta_convert`), then
//! improved by `mri_segreg` twice: a search over a grid with every hundredth vertex, and the fine one with all.
//! `--rms` measures how far the surfaces moved (`mri_surf2surf`), `--lta` and `--fslmat` convert the result
//! (`tkregister2_cmdl`). `--init-best` runs the whole script once for each first registration and keeps the one of
//! the lowest cost. Everything said goes to `<registration>.log` too.
//!
//! The ported programs run in this process ([`Script::run`]). `tkregister2_cmdl` has another licence and is a
//! program of its own, never linked: larmorx's (`larmorx-nc-tkregister2`: `LARMORX_NC_TKREGISTER2_BIN`, else beside this
//! program, else in `PATH`), else the `tkregister2_cmdl` in `PATH`;
//! `fslregister` and `mni152reg` (`--init-fsl`, `--feat`) are this crate's too and start FSL's programs
//! ([`crate::fslregister::fsl`]); `spmregister` (`--init-spm`) is taken from `PATH`: all it does is start MATLAB with SPM.
//! FreeSurfer's small scripts `IsLTA`, `reg2subject` and `stem2fname` are functions here.
//!
//! Kept: `--feat` asks for FSL's first registration but leaves `mri_coreg`'s on, whose result is the one used;
//! the left hemisphere's displacements are written into `rh.rms` too; a failed step leaves the temporary
//! folder.
//!
//! Defects (`larmorx_core::defects`; `docs/findings/freesurfer-bbregister.md`): FS-2054 to FS-2056; FS-1274,
//! FS-1277, FS-1278 as in the other scripts.

use std::cell::RefCell;
use std::io::{Read, Write};
use std::path::PathBuf;

use larmorx_core::defects::FS_2056;
use larmorx_freesurfer_core::ctime;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::run::{Program, Settings};
use larmorx_freesurfer_volumes::csh;
use larmorx_freesurfer_volumes::script::{Flow, Log, Sh};
use larmorx_freesurfer_volumes::seg2cc::main::{asks, dollar0};

use super::options::{self, Options};
use crate::fslregister::fsl::Found;

/// The script's name.
pub const NAME: &str = "bbregister";
const VERSION: &str = "bbregister 8.2.0";
/// What follows `BEGINHELP` in the installed script.
const HELP: &str = include_str!("help.txt");

/// `bbregister`'s entry point: its original arguments (without the script's name), the settings, the two
/// streams; the exit status.
pub fn run(args: &[String], settings: &Settings, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    let mut sh = Sh::new(NAME, settings, out, err);
    let status = match main(&mut sh, args) {
        Ok(()) => 0,
        Err(s) => s,
    };
    sh.finish(status)
}

/// The words of `text`.
pub fn words(text: &str) -> Vec<String> {
    text.split_whitespace().map(str::to_owned).collect()
}

/// `usage_exit`: the usage, or with `help` the script's text after `BEGINHELP`; status 1.
pub fn usage(sh: &mut Sh, help: bool) -> u8 {
    if help {
        let _ = sh.out.write_all(HELP.as_bytes());
    } else {
        sh.say("Usage: bbregister --s <subj> --mov <volid> --reg <regfile> --<contrast>");
        sh.say("Help:  bbregister --help");
    }
    1
}

/// `` `stem2fname <stem>` ``: the first of the stem's volumes that exists; its error and status 1.
pub fn stem2fname(sh: &mut Sh, stem: &str) -> (u8, String) {
    let nii = sh.var("FSF_OUTPUT_FORMAT").is_some_and(|f| f == "nii.gz");
    let all = if nii {
        ["mgh", "mgz", "nii.gz", "nii", "bhdr", "img", "w"]
    } else {
        ["mgh", "mgz", "nii", "nii.gz", "bhdr", "img", "w"]
    };
    let have: Vec<String> = all
        .iter()
        .map(|f| format!("{stem}.{f}"))
        .filter(|f| sh.exists(f))
        .collect();
    let Some(first) = have.first() else {
        return (1, format!("ERROR: could not determine file for {stem}"));
    };
    if have.len() > 1 {
        let _ = writeln!(
            sh.err,
            "WARNING: multiple formats found for {stem}\n  USING: {first}"
        );
    }
    (0, first.clone())
}

/// `` `IsLTA --r <file>` ``: whether `lta_convert` can read it.
fn is_lta(sh: &mut Sh, file: &str) -> bool {
    let mut g = Globals::new(sh.g.notices.mode());
    let here = PathBuf::from(sh.pwd());
    let folder = larmorx_freesurfer_core::utils::make_temp_dir(
        &mut g,
        &sh.env,
        Some(&here),
        &mut std::io::sink(),
    );
    let Ok(folder) = folder else {
        return false;
    };
    let args = ["--inlta", file, "--outlta", &format!("{folder}/x.lta")].map(str::to_owned);
    let nobody = &mut std::io::sink();
    let status = with(sh, "lta_convert", &args, nobody, &mut std::io::sink());
    let _ = std::fs::remove_dir_all(sh.path(&folder));
    status == 0
}

/// `` `reg2subject --r <file>` ``: the subject a registration names (an LTA's `subject` line, a
/// `register.dat`'s first one); `None` when it names none.
pub fn reg2subject(sh: &mut Sh, file: &str) -> Option<String> {
    let lta = is_lta(sh, file);
    let (_, text) = sh.cat(file);
    let text = String::from_utf8_lossy(&text);
    let found: Vec<String> = if lta {
        text.lines()
            .filter_map(|l| {
                let mut w = l.split_whitespace();
                (w.next() == Some("subject")).then(|| w.next().unwrap_or("").to_owned())
            })
            .collect()
    } else {
        words(text.lines().next().unwrap_or(""))
    };
    let name = found.join(" ");
    let name = name.trim();
    (!name.is_empty()).then(|| name.to_owned())
}

/// The programs run by name in this process: this crate's, the volume programs, the classic stream's.
pub(crate) fn tables() -> [&'static [Program]; 3] {
    [
        crate::PROGRAMS,
        larmorx_freesurfer_volumes::PROGRAMS,
        larmorx_freesurfer_classic::PROGRAMS,
    ]
}

fn is_ported(prog: &str) -> bool {
    tables().into_iter().flatten().any(|p| p.name == prog)
}

/// A ported program with these streams, in the script's folder and environment: its status.
pub(crate) fn with(
    sh: &Sh,
    prog: &str,
    args: &[String],
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> u8 {
    let mut env = sh.env.clone();
    env.set("PWD", sh.cwd.as_os_str());
    let settings = Settings {
        threads: sh.threads,
        mode: sh.g.notices.mode(),
        env,
        dir: Some(PathBuf::from(sh.pwd())),
    };
    if sh.trace {
        let _ = writeln!(err, "larmorx: {}: {prog} {}", sh.name, args.join(" "));
    }
    let p = tables().into_iter().flatten().find(|p| p.name == prog);
    p.map_or(1, |p| (p.run)(args, &settings, out, err))
}

/// One of the two ends of a pipe that holds its text in the order it is written.
struct Both<'a>(&'a RefCell<Vec<u8>>);

impl Write for Both<'_> {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        self.0.borrow_mut().extend_from_slice(b);
        Ok(b.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// `lta_convert`'s standard output in a pipe it shares with its standard error (the pipe's text, what the program still
/// holds): the C++ stream passes on the lines about its options and the transform's type at once, the C library's lines wait.
struct LtaOut<'a>(&'a RefCell<(Vec<u8>, Vec<u8>)>);
struct LtaErr<'a>(&'a RefCell<(Vec<u8>, Vec<u8>)>);

impl Write for LtaOut<'_> {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        let (text, held) = &mut *self.0.borrow_mut();
        held.extend_from_slice(b);
        if held.ends_with(b"\n") {
            let line = held[..held.len() - 1].rsplit(|&c| c == b'\n').next();
            let line = line.unwrap_or_default();
            if line.is_empty() || line.starts_with(b"--") || line.starts_with(b" LTA read") {
                text.append(held);
            }
        }
        Ok(b.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl Write for LtaErr<'_> {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        self.0.borrow_mut().0.extend_from_slice(b);
        Ok(b.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// larmorx's notice lines, and the rest.
fn without_notices(text: &[u8]) -> (Vec<u8>, Vec<u8>) {
    let (notes, rest): (Vec<&[u8]>, Vec<&[u8]>) = text
        .split_inclusive(|&b| b == b'\n')
        .partition(|l| l.starts_with(b"larmorx: "));
    (notes.concat(), rest.concat())
}

/// A program of `PATH` (on Windows also `<name>.exe`).
pub(crate) fn which(sh: &mut Sh, prog: &str) -> Option<String> {
    let mut names = vec![prog.to_owned()];
    if cfg!(windows) {
        names.push(format!("{prog}.exe"));
    }
    names.iter().find_map(|n| {
        let (found, full) = sh.which_line(n);
        found.then_some(full)
    })
}

/// larmorx's program for `tkregister2_cmdl`: the one `LARMORX_NC_TKREGISTER2_BIN` names, else the one beside this program,
/// else the first in `PATH`; and the words it takes before the original's arguments. `None`: FreeSurfer's own, if any.
fn tkregister2(sh: &mut Sh) -> Option<(String, Vec<String>)> {
    const OURS: &str = "larmorx-nc-tkregister2";
    let named = sh
        .var("LARMORX_NC_TKREGISTER2_BIN")
        .filter(|p| !p.is_empty());
    let beside = || {
        let here = std::env::current_exe().ok()?;
        let p = here
            .parent()?
            .join(format!("{OURS}{}", std::env::consts::EXE_SUFFIX));
        p.is_file().then(|| p.to_string_lossy().into_owned())
    };
    let path = named.or_else(beside).or_else(|| which(sh, OURS))?;
    let mode = if sh.reproduce() { "reproduce" } else { "fix" };
    let words = ["--upstream-defects", mode, "freesurfer", "tkregister2_cmdl"];
    Some((path, words.map(str::to_owned).to_vec()))
}

/// A program of another licence or that is not ported, in a process of its own: its status and its output, with
/// `merged` its two streams in one pipe, else its standard error to the script's.
pub(crate) fn outside(sh: &mut Sh, prog: &str, args: &[String], merged: bool) -> (u8, Vec<u8>) {
    sh.starts(prog, args);
    let missing = |sh: &mut Sh| {
        let line = format!("{prog}: Command not found.\n").into_bytes();
        if merged {
            return (1, line);
        }
        let _ = sh.err.write_all(&line);
        (1, Vec::new())
    };
    let ours = if prog == "tkregister2_cmdl" {
        tkregister2(sh)
    } else {
        match crate::fslregister::fsl::program(sh, prog) {
            Found::At(path, before) => Some((path, before)),
            Found::ByName => None,
            Found::Nowhere => return missing(sh),
        }
    };
    let found = ours.or_else(|| which(sh, prog).map(|p| (p, Vec::new())));
    let Some((path, before)) = found else {
        return missing(sh);
    };
    let mut c = std::process::Command::new(sh.path(&path));
    c.args(before)
        .args(args)
        .env_clear()
        .envs(sh.env.iter())
        .env("PWD", sh.cwd.as_os_str())
        .current_dir(sh.pwd())
        .stdin(std::process::Stdio::null());
    let Ok((mut from, to)) = std::io::pipe() else {
        return missing(sh);
    };
    let (mut errors, err_to) = match (merged, std::io::pipe()) {
        (true, _) | (_, Err(_)) => (None, None),
        (false, Ok((a, b))) => (Some(a), Some(b)),
    };
    match err_to {
        Some(e) => c.stderr(e),
        None => match to.try_clone() {
            Ok(t) => c.stderr(t),
            Err(_) => c.stderr(std::process::Stdio::null()),
        },
    };
    c.stdout(to);
    let child = c.spawn();
    // (the parent's ends of the pipes closed, so that reading ends with the program)
    drop(c);
    let Ok(mut child) = child else {
        return missing(sh);
    };
    let (mut out, mut err) = (Vec::new(), Vec::new());
    std::thread::scope(|s| {
        if let Some(e) = &mut errors {
            s.spawn(|| e.read_to_end(&mut err));
        }
        let _ = from.read_to_end(&mut out);
    });
    // (larmorx's own notices are not part of the log)
    let (notes, out) = without_notices(&out);
    let _ = sh.err.write_all(&notes);
    let _ = sh.err.write_all(&err);
    let status = child.wait().map_or(1, |s| {
        #[cfg(unix)]
        if let Some(n) = std::os::unix::process::ExitStatusExt::signal(&s) {
            return (128 + n) as u8;
        }
        s.code().unwrap_or(1) as u8
    });
    (status, out)
}

/// A command's words.
pub(crate) struct Cmd(pub Vec<String>);

impl Cmd {
    pub(crate) fn new(text: &str) -> Cmd {
        Cmd(words(text))
    }

    /// `set cmd = ($cmd <option> $value)`.
    pub(crate) fn add(&mut self, option: &str, value: &str) {
        self.0.extend(words(option));
        if !value.is_empty() {
            self.0.push(value.to_owned());
        }
    }

    pub(crate) fn add_if(&mut self, option: &str, value: Option<&String>) {
        if let Some(v) = value {
            self.add(option, v);
        }
    }

    pub(crate) fn word(&mut self, when: bool, word: &str) {
        if when {
            self.0.extend(words(word));
        }
    }
}

/// The script once its settings are read.
struct Script {
    o: Options,
    lf: Log,
    tmpdir: String,
    subject: String,
    subjects: String,
    mov: String,
    /// `$outreg` (empty with `--init-surf-cost-only` alone).
    outreg: String,
    args: Vec<String>,
}

/// A command's end: its line when a signal ended it, the script's end when it (or `tee`) failed.
pub(crate) fn ended(sh: &mut Sh, status: u8, tee: u8) -> Flow {
    if status >= 128 {
        sh.signal_line(status);
    }
    if status != 0 || tee != 0 {
        return Err(1);
    }
    Ok(())
}

/// `$cmd |& tee -a $LF` (`merged`; else `$cmd | tee -a $LF`): the program's status and `tee`'s. A ported program runs in
/// this process; scripts and `mri_robust_register`'s C++ streams follow each other in the pipe as they are written.
pub(crate) fn piped(sh: &mut Sh, lf: &Log, cmd: &Cmd, merged: bool) -> (u8, u8) {
    let (prog, args) = (cmd.0[0].clone(), &cmd.0[1..]);
    let as_written = ["mri_robust_register", "fslregister", "mni152reg"].contains(&prog.as_str());
    if merged && prog == "lta_convert" {
        let pipe = RefCell::new((Vec::new(), Vec::new()));
        let status = with(sh, &prog, args, &mut LtaOut(&pipe), &mut LtaErr(&pipe));
        let (mut text, held) = pipe.into_inner();
        text.extend(held);
        let (notes, text) = without_notices(&text);
        let _ = sh.err.write_all(&notes);
        return (status, sh.tee(lf, &text));
    }
    if merged && is_ported(&prog) && !as_written {
        return sh.tee_merged(lf, &tables(), &prog, args, false);
    }
    let (status, text) = if !is_ported(&prog) {
        outside(sh, &prog, args, merged)
    } else if merged {
        let pipe = RefCell::new(Vec::new());
        let status = with(sh, &prog, args, &mut Both(&pipe), &mut Both(&pipe));
        let (notes, text) = without_notices(&pipe.into_inner());
        let _ = sh.err.write_all(&notes);
        (status, text)
    } else {
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let status = with(sh, &prog, args, &mut out, &mut err);
        let _ = sh.err.write_all(&err);
        (status, out)
    };
    let t = sh.tee(lf, &text);
    (status, t)
}

impl Script {
    /// `echo $cmd | tee -a $LF; $cmd |& tee -a $LF; if($status) exit 1;` (`merged`; else `$cmd | tee`).
    fn run(&self, sh: &mut Sh, cmd: &Cmd, merged: bool) -> Flow {
        sh.tee_echo(&self.lf, &cmd.0);
        let (status, t) = piped(sh, &self.lf, cmd, merged);
        ended(sh, status, t)
    }

    fn tee(&self, sh: &mut Sh, line: &str) {
        sh.tee_say(&self.lf, line);
    }

    fn tmp(&self, name: &str) -> String {
        format!("{}/{name}", self.tmpdir)
    }
}

/// `cp from to` (GNU cp): its message and status 1 when it fails.
fn cp(sh: &mut Sh, from: &str, to: &str) -> u8 {
    let (src, mut dst) = (sh.path(from), sh.path(to));
    if std::fs::metadata(&dst).is_ok_and(|m| m.is_dir()) {
        dst = dst.join(csh::basename(from));
    }
    let why = |e: &std::io::Error| larmorx_freesurfer_volumes::script::reason(e);
    let message = match std::fs::metadata(&src) {
        Err(e) => format!("cp: cannot stat '{from}': {}", why(&e)),
        Ok(_) => match std::fs::read(&src).and_then(|b| std::fs::write(&dst, b)) {
            Ok(()) => return 0,
            Err(e) => format!("cp: cannot create regular file '{to}': {}", why(&e)),
        },
    };
    let _ = writeln!(sh.err, "{message}");
    1
}

fn main(sh: &mut Sh, args: &[String]) -> Flow {
    for a in args {
        sh.check_name("the argument", a);
    }
    let threads = sh.var("FS_OMP_NUM_THREADS").unwrap_or_else(|| "1".into());
    sh.env.set("OMP_NUM_THREADS", threads);
    if args.is_empty() {
        return Err(usage(sh, false));
    }
    if asks(sh, args, "version") {
        sh.say(VERSION);
        return Ok(());
    }
    let home = sh.var_or_stop("FREESURFER_HOME")?;
    sh.check_name("FREESURFER_HOME", &home);
    let file = format!("{home}/sources.csh");
    if !sh.exists(&file) {
        return sh.stop(&format!("{file}: No such file or directory."));
    }
    let mut o = options::parse(sh, args)?;
    options::check(sh, &mut o)?;
    let started = words(&sh.date()).join(" ");
    let begun = ctime::now();
    let outreg = o.outreg.clone().unwrap_or_default();
    let outdir = csh::dirname(if outreg.is_empty() {
        o.initsurfcost.as_deref().unwrap_or("")
    } else {
        &outreg
    });
    let tmpdir = o
        .tmpdir
        .clone()
        .unwrap_or_else(|| format!("{outdir}/tmp.bbregister.{}", std::process::id()));
    sh.mkdir_p(&tmpdir);
    sh.echo(&["tmp".into(), tmpdir.clone()]);
    let log = if o.nolog {
        "/dev/null".to_owned()
    } else {
        let base = csh::basename(&outreg);
        let cut = |b: &str, end: &str| match b.strip_suffix(end) {
            Some(s) if !s.is_empty() => s.to_owned(),
            _ => b.to_owned(),
        };
        let name = format!("{outdir}/{}.log", cut(&cut(&base, ".dat"), ".lta"));
        if sh.exists(&name) {
            sh.mv(&name, &format!("{name}.old"));
        }
        name
    };
    let mut s = Script {
        lf: Log {
            name: log,
            fixed: None,
        },
        tmpdir,
        subject: o.subject.clone().unwrap_or_default(),
        subjects: sh.var("SUBJECTS_DIR").unwrap_or_default(),
        mov: o.mov.clone().unwrap_or_default(),
        outreg,
        args: args.to_vec(),
        o,
    };
    head(sh, &s, &home, args)?;
    if s.o.init_best {
        best(sh, &s)?;
    } else if registration(sh, &mut s)? {
        return Ok(());
    }
    last(sh, &s, &started, begun)
}

/// The log's first lines.
fn head(sh: &mut Sh, s: &Script, home: &str, args: &[String]) -> Flow {
    let lf = &s.lf;
    sh.say(&format!("Log file is {}", lf.name));
    sh.append_say(lf, "Logfile for bbregister")?;
    let d = sh.date();
    sh.tee(lf, format!("{d}\n").as_bytes());
    s.tee(sh, "");
    s.tee(sh, &format!("setenv SUBJECTS_DIR {}", s.subjects));
    let here = sh.pwd();
    s.tee(sh, &format!("cd {here}"));
    let mut line = vec![dollar0(sh, home, NAME)];
    line.extend(args.iter().cloned());
    sh.tee_echo(lf, &line);
    s.tee(sh, "");
    s.tee(sh, VERSION);
    let u = sh.uname_a();
    sh.tee(lf, format!("{u}\n").as_bytes());
    s.tee(sh, &format!("FREESURFER_HOME {home}"));
    Ok(())
}

/// `--init-best`: the script once for each first registration, the one of the lowest cost kept.
fn best(sh: &mut Sh, s: &Script) -> Flow {
    let list = &s.o.init_best_list;
    s.tee(
        sh,
        &format!("Finding best from init methods {}", list.join(" ")),
    );
    let costs = s.tmp("mincost.dat");
    sh.rm_f(&costs);
    let base = csh::basename(&s.outreg);
    let mut all: Vec<(String, String)> = Vec::new();
    for init in list {
        let d = sh.date();
        s.tee(sh, &format!("#I# {init} {d}"));
        let dir = s.tmp(&format!("init.{init}"));
        let reg = format!("{dir}/{base}");
        let mut cmd = Cmd(vec![NAME.to_owned()]);
        cmd.0.extend(s.args.iter().cloned());
        cmd.add(&format!("--no-init-best --init-{init} --reg"), &reg);
        cmd.add("--nolog --tmpdir", &format!("{dir}/tmp.bbregister"));
        s.run(sh, &cmd, false)?;
        let (_, text) = sh.cat(&format!("{reg}.mincost"));
        let Some(cost) = words(&String::from_utf8_lossy(&text)).first().cloned() else {
            return sh.stop("mincost: Subscript out of range.");
        };
        let line = format!("{init} {cost}\n");
        let _ = std::fs::OpenOptions::new()
            .append(true)
            .create(true)
            .open(sh.path(&costs))
            .and_then(|mut f| f.write_all(line.as_bytes()));
        all.push((init.clone(), cost));
    }
    // `sort -n -k 2`: by the cost, then by the whole line
    all.sort_by(|a, b| {
        let of = |c: &str| c.parse::<f64>().unwrap_or(0.0);
        of(&a.1)
            .total_cmp(&of(&b.1))
            .then_with(|| (&a.0, &a.1).cmp(&(&b.0, &b.1)))
    });
    let sorted: String = all.iter().map(|(i, c)| format!("{i} {c}\n")).collect();
    let _ = std::fs::write(sh.path(&s.tmp("mincost.sort.dat")), &sorted);
    let winner = &all[0].0;
    s.tee(
        sh,
        &format!("MM mincost {winner} -------------------------"),
    );
    sh.tee(&s.lf, sorted.as_bytes());
    s.tee(sh, "MM mincost -------------------------");
    let dir = s.tmp(&format!("init.{winner}"));
    let to = csh::dirname(&s.outreg);
    let mut names: Vec<String> = std::fs::read_dir(sh.path(&dir))
        .map(|d| {
            d.filter_map(Result::ok)
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .filter(|n| n.starts_with(base.as_str()))
                .collect()
        })
        .unwrap_or_default();
    names.sort();
    let mut cmd = Cmd::new("cp");
    for n in &names {
        cmd.add("", &format!("{dir}/{n}"));
    }
    cmd.add("", &to);
    sh.tee_echo(&s.lf, &cmd.0);
    for n in names {
        if cp(sh, &format!("{dir}/{n}"), &to) != 0 {
            return Err(1);
        }
    }
    Ok(())
}

/// The first registration, from a program or the file given; its name.
fn first(sh: &mut Sh, s: &Script, template: &str) -> Flow<String> {
    let o = &s.o;
    if let Some(given) = &o.init_reg {
        let lta = is_lta(sh, given);
        let answer = format!("{}\n", i32::from(lta));
        sh.tee(&s.lf, answer.as_bytes());
        let pid = std::process::id();
        let _ = std::fs::write(sh.path(&s.tmp(&format!("islta.{pid}"))), &answer);
        if !lta {
            return Ok(given.clone());
        }
        s.tee(sh, "Changing from LTA to register.dat");
        let to = s.tmp(&format!("init.reg.{pid}.dat"));
        let mut cmd = Cmd::new("lta_convert");
        cmd.add("--inlta", given);
        cmd.add("--outreg", &to);
        s.run(sh, &cmd, false)?;
        return Ok(to);
    }
    let (vol, reg) = match &o.intvol {
        Some(v) => (v.clone(), s.tmp("reg.intermediate.dat")),
        None => (template.to_owned(), s.tmp("reg.init.dat")),
    };
    if o.init.fsl {
        let mut cmd = Cmd::new("fslregister");
        cmd.add("--s", &s.subject);
        cmd.add("--mov", &vol);
        cmd.add("--reg", &reg);
        cmd.add("--niters 1 --maxangle 90 --tmp", &s.tmp("fslregister"));
        cmd.add("--dof", &o.fsl_dof);
        cmd.add("--fsvol", &format!("{}.mgz", o.fsvol));
        cmd.word(
            true,
            if o.fsl_bet_mov {
                "--betmov"
            } else {
                "--nobetmov"
            },
        );
        cmd.word(o.fsl_swap_trans, "--allow-swap --trans");
        cmd.word(o.nolog, "--nolog");
        s.run(sh, &cmd, true)?;
    }
    if o.init.spm {
        let mut cmd = Cmd::new("spmregister");
        cmd.add("--s", &s.subject);
        cmd.add("--mov", &vol);
        cmd.add("--reg", &reg);
        cmd.add("--tmp", &s.tmp("spmregister"));
        cmd.word(o.nolog, "--nolog");
        cmd.word(o.spm_nii, "--nii");
        s.run(sh, &cmd, true)?;
    }
    if o.init.coreg {
        let mut cmd = Cmd::new("mri_coreg");
        cmd.add("--s", &s.subject);
        cmd.add("--mov", &vol);
        cmd.add("--regdat", &reg);
        cmd.add("--reg", &s.tmp("mri_coreg.lta"));
        cmd.add("--nthreads", &sh.var("OMP_NUM_THREADS").unwrap_or_default());
        cmd.add("--dof", &o.coreg_dof);
        cmd.word(true, "--sep 4 --ftol .0001 --linmintol .01");
        let apas = format!("{}/{}/mri/aparc+aseg.mgz", s.subjects, s.subject);
        cmd.word(!o.coreg_ref_mask || !sh.exists(&apas), "--no-ref-mask");
        s.run(sh, &cmd, true)?;
    }
    if o.init.rr {
        let lta = s.tmp("rr.lta");
        let mut cmd = Cmd::new("mri_robust_register");
        cmd.add("--mov", &vol);
        let dst = format!("{}/{}/mri/{}.mgz", s.subjects, s.subject, o.fsvol);
        cmd.add("--dst", &dst);
        cmd.add("--lta", &lta);
        cmd.word(true, "--cost NMI --nosym");
        s.run(sh, &cmd, true)?;
        let mut cmd = Cmd::new("tkregister2_cmdl");
        cmd.add("--mov", &vol);
        cmd.add("--s", &s.subject);
        cmd.add("--lta", &lta);
        cmd.add("--reg", &reg);
        s.run(sh, &cmd, true)?;
    }
    if o.init.header {
        let mut cmd = Cmd::new("tkregister2_cmdl");
        cmd.add("--s", &s.subject);
        cmd.add("--mov", &vol);
        cmd.add("--regheader --reg", &reg);
        cmd.word(true, "--noedit");
        s.run(sh, &cmd, true)?;
    }
    if let Some(int) = &o.intvol {
        let to = s.tmp("reg.init.dat");
        let mut cmd = Cmd::new("tkregister2_cmdl");
        cmd.add("--s", &s.subject);
        cmd.add("--mov", template);
        cmd.add("--int", int);
        cmd.add("", &reg);
        cmd.add("--noedit --reg", &to);
        s.run(sh, &cmd, true)?;
        return Ok(to);
    }
    Ok(reg)
}

/// The options both calls of `mri_segreg` take at the same place in FreeSurfer's lists.
fn contrast(o: &Options, slope: &str) -> (&'static str, String) {
    if o.contrast == Some(-1) {
        ("--wm-gt-gm", slope.to_owned())
    } else {
        ("--gm-gt-wm", slope.to_owned())
    }
}

/// The template, the first registration, the two passes, the displacement. `true` when the script ends here
/// (`--init-surf-cost-only`).
fn registration(sh: &mut Sh, s: &mut Script) -> Flow<bool> {
    let o = s.o.clone();
    let template = o
        .template_out
        .clone()
        .unwrap_or_else(|| s.tmp("template.mgh"));
    let mut cmd = Cmd(vec!["mri_convert".into(), s.mov.clone(), template.clone()]);
    cmd.add_if("--frame", o.frame.as_ref());
    cmd.word(o.mid_frame, "--mid-frame");
    s.run(sh, &cmd, true)?;
    if let Some(fwhm) = &o.fwhm {
        s.tee(sh, &format!("Smoothing template by {fwhm}"));
        let mut cmd = Cmd::new("mri_fwhm --so");
        cmd.add("--fwhm", fwhm);
        cmd.add("--i", &template);
        cmd.add("--o", &template);
        s.run(sh, &cmd, true)?;
    }
    let init = first(sh, s, &template)?;
    if let Some(to) = &o.init_reg_out {
        cp(sh, &init, to);
    }
    let mut vsm = o.vsm.clone();
    if let (Some(v), Some(by)) = (&o.vsm, &o.vsm_mul) {
        let to = s.tmp("vsm.mul.nii.gz");
        if sh.update_needed(&to, std::slice::from_ref(v)).0 == "1" {
            let mut cmd = Cmd::new("mri_concat");
            cmd.add("--mul", by);
            cmd.add("", v);
            cmd.add("--o", &to);
            s.run(sh, &cmd, true)?;
        }
        vsm = Some(to);
    }
    let pass1 = s.tmp("bbr.pass1.dat");
    if o.pass1 {
        let cmd = first_pass(s, &template, &init, &pass1, vsm.as_ref());
        s.run(sh, &cmd, true)?;
        if o.init_surf_cost_only {
            return only_cost(sh, s);
        }
    } else {
        cp(sh, &init, &pass1);
    }
    let cmd = second_pass(s, &template, &pass1, vsm.as_ref());
    s.run(sh, &cmd, true)?;
    if o.init_surf_cost_only {
        return only_cost(sh, s);
    }
    let (_, cost) = sh.cat(&format!("{}.mincost", s.outreg));
    let cost = words(&String::from_utf8_lossy(&cost)).join(" ");
    // (`echo "MinCost: `cat ...`"`: the file's own blanks, its new line taken off)
    s.tee(sh, &format!("MinCost: {cost} "));
    if let Some(rms) = &o.rms {
        displacement(sh, s, &init, rms)?;
    }
    Ok(false)
}

/// `--init-surf-cost-only`'s end.
fn only_cost(sh: &mut Sh, s: &Script) -> Flow<bool> {
    if s.o.cleanup {
        sh.rm_r(&s.tmpdir);
    }
    s.tee(sh, "InitSurfCostOnly requested, so exiting now");
    s.tee(sh, "bbregister Done");
    Ok(true)
}

/// Pass 1: a grid of 4 mm and 4 degrees, then a rough minimisation, with every hundredth vertex.
fn first_pass(s: &Script, template: &str, init: &str, to: &str, vsm: Option<&String>) -> Cmd {
    let o = &s.o;
    let mut c = Cmd::new("mri_segreg");
    c.add("--mov", template);
    c.add("--init-reg", init);
    c.add("--out-reg", to);
    c.add("--subsamp-brute", &o.subsamp1);
    c.add("--subsamp", &o.subsamp1);
    c.word(true, "--tol 1e-4 --tol1d 1e-3 --brute");
    c.0.push(format!("-{}", o.brute1max));
    c.0.push(o.brute1max.clone());
    c.0.push(o.brute1delta.clone());
    c.add("--surf", &o.surf);
    c.add("--s", &s.subject);
    c.add_if("--gm-proj-frac", o.gm_frac.as_ref());
    c.add_if("--gm-proj-abs", o.gm_abs.as_ref());
    let (option, slope) = contrast(o, &o.slope1);
    c.add(option, &slope);
    c.add_if("--label", o.label.as_ref());
    if let Some((l, r)) = &o.masks {
        c.add("--lh-mask", l);
        c.add("--rh-mask", r);
    }
    c.word(o.lh_only, "--lh-only");
    c.word(o.rh_only, "--rh-only");
    c.add_if("--init-surf-cost", o.initsurfcost.as_ref());
    c.word(o.init_surf_cost_only, "--init-surf-cost-only");
    c.word(o.epi_mask, "--mask");
    c.word(!o.cortex_label, "--no-cortex-label");
    if let Some(v) = vsm {
        c.add("--vsm", v);
        c.add("", &o.pedir);
    }
    c.add_if("--vsm-reg", o.vsm_reg.as_ref());
    c.word(o.include_zeros, "--include-zero-voxels");
    c.add_if("--target-volume", o.targetvol.as_ref());
    if let Some(x) = &o.rand_init {
        c.add("--trans-rand", x);
        c.add("--rot-rand", x);
    }
    c
}

/// Pass 2: every vertex, the tolerances asked for.
fn second_pass(s: &Script, template: &str, init: &str, vsm: Option<&String>) -> Cmd {
    let o = &s.o;
    let out = &s.outreg;
    let mut c = Cmd::new("mri_segreg");
    c.add("--mov", template);
    c.add("--init-reg", init);
    c.add("--out-reg", out);
    c.add("--interp", o.interp);
    c.add("--wm-proj-abs", &o.wm_abs);
    c.add("--tol", &o.tolf);
    c.add("--tol1d", &o.tol1d);
    c.add("--c0", &o.offset2);
    c.add("--mincost", &format!("{out}.mincost"));
    c.add("--dof", &o.dof.to_string());
    c.add("--nmax", &o.nmax);
    c.add("--param", &format!("{out}.param"));
    c.add("--surf", &o.surf);
    c.word(o.brute2, "--brute -0.1 0.1 0.1");
    if o.save_cur_reg {
        c.add("--cur-reg", &s.tmp("reg.curopt.dat"));
    }
    c.add_if("--gm-proj-frac", o.gm_frac.as_ref());
    c.add_if("--gm-proj-abs", o.gm_abs.as_ref());
    c.add("--nsub", &o.nsub);
    if let Some((l, r)) = &o.masks {
        c.add("--lh-mask", l);
        c.add("--rh-mask", r);
    }
    c.word(o.lh_only, "--lh-only");
    c.word(o.rh_only, "--rh-only");
    c.word(o.epi_mask, "--mask");
    c.word(!o.cortex_label, "--no-cortex-label");
    if let Some(v) = vsm {
        c.add("--vsm", v);
        c.add("", &o.pedir);
    }
    c.add_if("--vsm-reg", o.vsm_reg.as_ref());
    c.add_if("--o", o.outvol.as_ref());
    c.add_if("--label", o.label.as_ref());
    let (option, slope) = contrast(o, &o.slope2);
    c.add(option, &slope);
    if !o.pass1 {
        c.add_if("--init-surf-cost", o.initsurfcost.as_ref());
    }
    c.word(o.init_surf_cost_only, "--init-surf-cost-only");
    c.add_if("--surf-cost", o.surfcost.as_ref());
    c.add_if("--surf-con", o.surfcon.as_ref());
    c.word(o.abs, "--penalty-abs");
    c.add_if("--initcost", o.initcost.as_ref());
    c.add_if("--rms", o.rms0.as_ref());
    c.word(o.include_zeros, "--include-zero-voxels");
    c.add_if("--target-volume", o.targetvol.as_ref());
    c
}

/// `--rms`: how far the registration moved each white surface from the first one.
fn displacement(sh: &mut Sh, s: &Script, init: &str, to: &str) -> Flow {
    let file = s.tmp("rh.rms");
    let mut all: Vec<String> = Vec::new();
    for (h, without) in [("lh", s.o.rh_only), ("rh", s.o.lh_only)] {
        if without {
            continue;
        }
        let mut c = Cmd::new("mri_surf2surf");
        c.add("--reg", init);
        c.add("--reg-diff", &s.outreg);
        c.add("--sval-xyz white --rms", &file);
        c.add("--s", &s.subject);
        c.add("--hemi", h);
        s.run(sh, &c, true)?;
        let (_, text) = sh.cat(&file);
        all.extend(words(&String::from_utf8_lossy(&text)));
    }
    let line = sh.echo_bytes(&all);
    if let Err(e) = std::fs::write(sh.path(to), &line) {
        let why = larmorx_freesurfer_volumes::script::reason(&e);
        return sh.stop(&format!("{to}: {why}."));
    }
    let mut w = words("Final RMS");
    w.extend(all);
    sh.tee_echo(&s.lf, &w);
    Ok(())
}

/// From `final:` on: the conversions, the clean-up, the last lines, `--cost-fail`.
fn last(sh: &mut Sh, s: &Script, started: &str, begun: i64) -> Flow {
    let o = &s.o;
    if let Some(to) = &o.outfsl {
        let mut c = Cmd::new("tkregister2_cmdl");
        c.add("--mov", &s.mov);
        c.add("--reg", &s.outreg);
        c.add("--noedit --fslregout", to);
        s.run(sh, &c, false)?;
    }
    if let Some(to) = &o.outlta {
        let mut c = Cmd::new("tkregister2_cmdl");
        c.add("--mov", &s.mov);
        c.add("--reg", &s.outreg);
        c.add("--noedit --ltaout", to);
        c.add_if("--targ", o.targetvol.as_ref());
        s.run(sh, &c, false)?;
    }
    if let Some(d) = &o.featdir {
        let folder = format!("{d}/reg/freesurfer");
        cp(sh, &s.outreg, &format!("{folder}/register.dat"));
        let mut c = Cmd::new("mni152reg");
        c.add("--s", &s.subject);
        c.add("--o", &format!("{folder}/anat2std.register.dat"));
        s.run(sh, &c, false)?;
    }
    if o.cleanup {
        s.tee(sh, "Cleaning up");
        sh.rm_r(&s.tmpdir);
    }
    let ran = ctime::now() - begun;
    s.tee(sh, " ");
    s.tee(sh, &format!("Started at {started} "));
    let d = sh.date();
    s.tee(sh, &format!("Ended   at {d}"));
    s.tee(sh, &format!("BBR-Run-Time-Sec {ran}"));
    s.tee(sh, " ");
    s.tee(sh, "bbregister Done");
    s.tee(sh, "To check results, run:");
    let reg = o.outlta.as_ref().unwrap_or(&s.outreg);
    let hemi = if o.lh_only {
        "--lh-only"
    } else if o.rh_only {
        "--rh-only"
    } else {
        ""
    };
    let mov = o.template_out.as_ref().unwrap_or(&s.mov);
    s.tee(
        sh,
        &format!(
            "tkregisterfv --mov {mov} --reg {reg} --surfs {hemi} --sd {}",
            s.subjects
        ),
    );
    sh.say(" ");
    match &o.cost_fail {
        Some(t) => cost_fail(sh, s, t),
        None => Ok(()),
    }
}

/// `--cost-fail`: an error when the final cost is above the threshold. FS-2055, FS-2056.
fn cost_fail(sh: &mut Sh, s: &Script, threshold: &str) -> Flow {
    if s.o.init_best && sh.reproduce() {
        let _ = writeln!(sh.err, "MinCostFile: Undefined variable.");
        return bc_error(sh);
    }
    let (_, text) = sh.cat(&format!("{}.mincost", s.outreg));
    let cost = words(&String::from_utf8_lossy(&text))
        .first()
        .cloned()
        .unwrap_or_default();
    // `bc -l` reads digits and a point, with a sign before them
    let plain = |t: &str| {
        let d = t.strip_prefix('-').unwrap_or(t);
        d.chars().all(|c| c.is_ascii_digit() || c == '.')
            && d.chars().any(|c| c.is_ascii_digit())
            && d.matches('.').count() <= 1
    };
    let mut limit = threshold.parse::<f64>().ok();
    if !plain(threshold) {
        sh.notice(
            &FS_2056,
            format!("{NAME}: --cost-fail {threshold}: FreeSurfer's bc does not read it"),
        );
        if sh.reproduce() || limit.is_none() {
            if !sh.reproduce() {
                sh.say(&format!("ERROR: --cost-fail {threshold} is not a number"));
                return Err(1);
            }
            limit = None;
        }
    }
    let Some(limit) = limit else {
        return bc_error(sh);
    };
    if !cost.parse::<f64>().is_ok_and(|c| c > limit) {
        return Ok(());
    }
    for line in [
        "ERROR: bbregister ran to completion without error, but the ".to_owned(),
        format!("  final cost ({cost}) exceed the given threshold ({threshold})."),
        "  Manually check the registration. Look for gross misregistrations,".into(),
        "  left-right flips, or different subject identities for mov and targ.".into(),
        "  A gross misregistration probably means the initialization failed.".into(),
        "  If the registration is ok, rerun with a higher or no threshold.".into(),
    ] {
        s.tee(sh, &line);
    }
    sh.say(" ");
    Err(1)
}

/// `bc`'s message for a text it does not read; its empty answer is no failure to tcsh.
fn bc_error(sh: &mut Sh) -> Flow {
    let _ = writeln!(sh.err, "(standard_in) 1: syntax error");
    Ok(())
}
