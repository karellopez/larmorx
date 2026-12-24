// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! A program's golden cases, run and hashed (the crate's programs from `mris_curvature_stats` on):
//! the cases on every platform, the exit status, both streams (larmorx's notices left out) and the
//! outputs' digests of each, as one SHA-256. The program's test and its example
//! `fs_<program>_golden` share its [`Golden`]; with the example
//! `validation/probes/fs-cortex/<program>.py --golden` runs the official program on the same
//! inputs.
#![allow(dead_code)]

use std::io::Write;
use std::path::Path;

use larmorx_core::defects::UpstreamDefects;
use larmorx_freesurfer_core::run::{Environment, Settings};
use sha2::{Digest, Sha256};

/// One case: its arguments, the files it may write, what it changes in the environment (`NAME=value`,
/// or `-NAME`: not set).
pub struct Case {
    pub args: Vec<String>,
    pub outputs: Vec<String>,
    pub env: Vec<String>,
}

impl Case {
    /// The case with its changes of the environment, separated by blanks.
    pub fn env(mut self, changes: &str) -> Case {
        self.env = changes.split_whitespace().map(str::to_owned).collect();
        self
    }
}

/// A case from its arguments and outputs, separated by blanks.
pub fn c(args: &str, outputs: &str) -> Case {
    let words = |s: &str| s.split_whitespace().map(str::to_owned).collect();
    Case {
        args: words(args),
        outputs: words(outputs),
        env: Vec::new(),
    }
}

/// A program's entry point.
pub type Entry = fn(&[String], &Settings, &mut dyn Write, &mut dyn Write) -> u8;

/// A program's golden cases.
pub struct Golden {
    pub run: Entry,
    /// The environment of every run (the probe gives the official program the same values).
    pub env: &'static [(&'static str, &'static str)],
    /// The environment only the port's runs in the test get (the official program has its own);
    /// `<case>` is the case's folder.
    pub port_env: &'static [(&'static str, &'static str)],
    /// The beginnings of the lines that differ in every run (a time, the machine): only the
    /// beginning is hashed, in the streams and in the outputs; with a `*` first, what such a line
    /// holds anywhere (only that is hashed); with a `!` first, the lines that hold it are left out;
    /// `=uname` is this machine's `uname -a` line, `=folder` a line that starts with a whole folder.
    pub volatile: &'static [&'static str],
    /// Writes the inputs into a folder (the same bytes every time).
    pub inputs: fn(&Path),
    /// The cases whose `reproduce` run must equal the official program's.
    pub cases: fn() -> Vec<Case>,
    /// The cases FreeSurfer cannot be compared on, hashed with the default only.
    pub fix_cases: fn() -> Vec<Case>,
}

fn hex(h: Sha256) -> String {
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

/// A file's digest: its bytes with the volatile parts left out (the lines of `volatile`; a triangle
/// file's `created by <user> on <date>` line; from the command-line tag on, everything but its
/// `ProgramArguments`), as SHA-256 hex; `absent` for a file the run did not write.
fn digest(path: &Path, volatile: &[&str]) -> String {
    let Ok(b) = std::fs::read(path) else {
        return "absent".to_owned();
    };
    let b = match String::from_utf8(b) {
        Ok(text) if text.starts_with("<?xml") => return digest_xml(&text),
        Ok(text) => steady(&text, volatile).into_bytes(),
        Err(e) => e.into_bytes(),
    };
    let mut h = Sha256::new();
    let mut rest: &[u8] = &b;
    if b.starts_with(&[0xff, 0xff, 0xfe])
        && let Some(k) = b.windows(2).position(|w| w == b"\n\n")
    {
        h.update(&b[..3]);
        rest = &b[k..];
    }
    if let Some(k) = rest.windows(12).position(|w| w == b"ProgramName:") {
        // the tag's 12-byte head (its number and length) and the whole line are volatile but for
        // the arguments
        let cut = k.saturating_sub(12);
        h.update(&rest[..cut]);
        let text = String::from_utf8_lossy(&rest[k..]);
        if let Some(a) = text.find("ProgramArguments:") {
            let tail = &text[a..];
            let end = tail.find("  ProgramVersion").unwrap_or(tail.len());
            h.update(&tail.as_bytes()[..end]);
        }
    } else {
        h.update(rest);
    }
    hex(h)
}

/// A GIFTI file's digest: without the values of its `UserName` and `Date`, and each command line's
/// text from its version on.
fn digest_xml(text: &str) -> String {
    let mut h = Sha256::new();
    let mut before = "";
    for l in text.split_inclusive('\n') {
        let name = before.trim();
        // (a temporary surface's name, mris_convert --upsample's)
        let temporary = l.split_once("MRISupsample.tmpsurf.").map(|x| x.0);
        if name != "<Name><![CDATA[UserName]]></Name>" && name != "<Name><![CDATA[Date]]></Name>" {
            let l = temporary.unwrap_or(l);
            h.update(l.split("  ProgramVersion").next().unwrap_or(l));
        }
        before = l;
    }
    hex(h)
}

/// `text` with each line that starts as one of `volatile` cut to that beginning.
fn steady(text: &str, volatile: &[&str]) -> String {
    let uname = volatile
        .contains(&"=uname")
        .then(|| larmorx_freesurfer_volumes::script::uname_a(&Environment::from_pairs([("", "")])));
    let mut t = String::with_capacity(text.len());
    for l in text.split_inclusive('\n') {
        let is = |v: &&&str| match (v.as_bytes().first(), &v[1..]) {
            // (a folder's name on Windows, in part with backslashes)
            (Some(b'*' | b'!'), part) if cfg!(windows) => l.replace('\\', "/").contains(part),
            (Some(b'*' | b'!'), part) => l.contains(part),
            // (a line of `pushd` or `popd`: it starts with a whole folder's name)
            (Some(b'='), "folder") => {
                l.starts_with('/') || matches!(l.as_bytes(), [_, b':', b'/' | b'\\', ..])
            }
            (Some(b'='), _) => uname.as_deref() == Some(l.trim_end()),
            _ => l.starts_with(**v),
        };
        match volatile.iter().find(is) {
            Some(v) if v.starts_with('!') => {}
            Some(v) => {
                t.push_str(v);
                t.push('\n');
            }
            None => t.push_str(l),
        }
    }
    t
}

/// The two streams as the golden hash takes them: standard output, then standard error without
/// larmorx's notices, the volatile lines cut.
fn mask(out: &str, err: &str, volatile: &[&str]) -> String {
    let mut t = steady(out, volatile);
    t.push_str("--\n");
    let own: String = err
        .split_inclusive('\n')
        .filter(|l| !l.starts_with("larmorx: "))
        .collect();
    t.push_str(&steady(&own, volatile));
    t
}

impl Golden {
    /// Runs `case` in `dir` (emptied, the inputs written again there) with
    /// `mode`: the exit status and the two streams (masked by [`mask`]).
    pub fn run_case(&self, dir: &Path, case: &Case, mode: UpstreamDefects) -> (u8, String) {
        self.run_case_on(dir, case, mode, 1)
    }

    /// [`Golden::run_case`] on `threads` threads.
    pub fn run_case_on(
        &self,
        dir: &Path,
        case: &Case,
        mode: UpstreamDefects,
        threads: usize,
    ) -> (u8, String) {
        let (status, out, err) = self.streams(dir, case, mode, threads);
        (status, mask(&out, &err, self.volatile))
    }

    /// The exit status and the two streams of `case`, as they are.
    fn streams(
        &self,
        dir: &Path,
        case: &Case,
        mode: UpstreamDefects,
        threads: usize,
    ) -> (u8, String, String) {
        // (what an earlier case wrote is not there, as in the official program's folders)
        for e in std::fs::read_dir(dir).expect("a folder").flatten() {
            let p = e.path();
            let _ = if p.is_dir() {
                std::fs::remove_dir_all(p)
            } else {
                std::fs::remove_file(p)
            };
        }
        (self.inputs)(dir);
        let folder = dir.to_string_lossy();
        let mut env = Environment::from_pairs(
            self.env
                .iter()
                .chain(self.port_env)
                .map(|(k, v)| (*k, v.replace("<case>", &folder))),
        );
        for change in &case.env {
            match (change.strip_prefix('-'), change.split_once('=')) {
                (Some(name), _) => env.remove(name),
                (None, Some((name, value))) => env.set(name, value),
                (None, None) => panic!("{change}: not NAME=value or -NAME"),
            }
        }
        let settings = Settings {
            threads,
            mode,
            env,
            dir: Some(dir.to_path_buf()),
        };
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let status = (self.run)(&case.args, &settings, &mut out, &mut err);
        let text = |b: Vec<u8>| String::from_utf8_lossy(&b).into_owned();
        (status, text(out), text(err))
    }

    /// The digest of `cases` run in `dir` with `mode`: each case's status, masked streams (without
    /// their last new lines, as the probe takes the official's) and outputs' digests.
    pub fn cases_digest(&self, dir: &Path, cases: &[Case], mode: UpstreamDefects) -> String {
        self.cases_digest_on(dir, cases, mode, 1)
    }

    /// [`Golden::cases_digest`] on `threads` threads.
    pub fn cases_digest_on(
        &self,
        dir: &Path,
        cases: &[Case],
        mode: UpstreamDefects,
        threads: usize,
    ) -> String {
        let mut h = Sha256::new();
        for (k, case) in cases.iter().enumerate() {
            let (status, text) = self.run_case_on(dir, case, mode, threads);
            h.update(format!(
                "case {k} {status}\n{}\n",
                text.trim_end_matches('\n')
            ));
            for name in &case.outputs {
                h.update(format!(
                    "{name} {}\n",
                    digest(&dir.join(name), self.volatile)
                ));
            }
        }
        hex(h)
    }

    /// `reproduce`'s value: the official program's.
    pub fn reproduce_digest(&self) -> String {
        let dir = tempfile::tempdir().expect("a folder");
        self.cases_digest(dir.path(), &(self.cases)(), UpstreamDefects::Reproduce)
    }

    /// `reproduce`'s value on `threads` threads: the same.
    pub fn reproduce_digest_on(&self, threads: usize) -> String {
        let dir = tempfile::tempdir().expect("a folder");
        self.cases_digest_on(
            dir.path(),
            &(self.cases)(),
            UpstreamDefects::Reproduce,
            threads,
        )
    }

    /// The default's value, the `fix_cases` after the cases.
    pub fn fix_digest(&self) -> String {
        let dir = tempfile::tempdir().expect("a folder");
        let mut cases = (self.cases)();
        cases.extend((self.fix_cases)());
        self.cases_digest(dir.path(), &cases, UpstreamDefects::Fix)
    }

    /// The default's runs of the script `name` without `FREESURFER_HOME` (FS-2023): each case that
    /// succeeds with it gives the same status, streams and outputs without it (but for the lines that
    /// hold the script's own name, with its folder where there is one), or ends with a line that names
    /// the variable (one of FreeSurfer's files is needed). How many gave the same, and how many needed it.
    pub fn without_installation(&self, name: &str) -> (usize, usize) {
        let dir = tempfile::tempdir().expect("a folder");
        let (mut same, mut needed) = (0, 0);
        // (label-cortex runs fscalc, whose log names itself too)
        let own = |l: &str| {
            let l = l.trim_end().replace('\\', "/");
            [name, "fscalc"].iter().any(|n| {
                l == *n || l.contains(&format!("/bin/{n}")) || l.starts_with(&format!("{n} "))
            })
        };
        let rest = |t: &str| -> String { t.split_inclusive('\n').filter(|l| !own(l)).collect() };
        for mut case in (self.cases)() {
            if case.env.iter().any(|e| e.contains("FREESURFER_HOME")) {
                continue;
            }
            let run = |case: &Case| {
                let (status, out, err) = self.streams(dir.path(), case, UpstreamDefects::Fix, 1);
                let text = mask(&rest(&out), &rest(&err), self.volatile);
                let mut files = Vec::new();
                for f in &case.outputs {
                    let p = dir.path().join(f);
                    if let Ok(t) = std::fs::read_to_string(&p) {
                        std::fs::write(&p, rest(&t)).expect("an output");
                    }
                    files.push(digest(&p, self.volatile));
                }
                (status, text, files)
            };
            let with = run(&case);
            if with.0 != 0 {
                continue;
            }
            case.env.push("-FREESURFER_HOME".to_owned());
            let without = run(&case);
            let asked = without.1.lines().find(|l| l.contains("FREESURFER_HOME"));
            if let Some(line) = asked.filter(|_| without.0 != 0) {
                println!("{}: {line}", case.args.join(" "));
                needed += 1;
                continue;
            }
            assert_eq!(with, without, "{}", case.args.join(" "));
            same += 1;
        }
        (same, needed)
    }

    /// The example's `main`: `inputs <dir>` writes the inputs, `cases` lists the cases (number,
    /// arguments, outputs; one per line, tab-separated; the default-only cases with `fix-cases`),
    /// `env` the environment of every run (`NAME=value` lines), `digest <file>` prints an output's
    /// digest, `mask <stdout> <stderr>` the streams as the golden hash takes them, `run <dir> <k>
    /// <fix|reproduce>` runs the port's case and prints its text.
    pub fn example(&self) {
        let a: Vec<String> = std::env::args().collect();
        match (a.get(1).map(String::as_str), a.len()) {
            (Some("inputs"), 3) => (self.inputs)(Path::new(&a[2])),
            (Some("digest"), 3) => println!("{}", digest(Path::new(&a[2]), self.volatile)),
            (Some("mask"), 4) => {
                let o = std::fs::read_to_string(&a[2]).expect("a text");
                let e = std::fs::read_to_string(&a[3]).expect("a text");
                print!("{}", mask(&o, &e, self.volatile));
            }
            (Some("env"), 2) => {
                for (k, v) in self.env {
                    println!("{k}={v}");
                }
            }
            (Some(which @ ("cases" | "fix-cases")), 2) => {
                let cases = if which == "cases" {
                    (self.cases)()
                } else {
                    (self.fix_cases)()
                };
                for (k, c) in cases.iter().enumerate() {
                    println!(
                        "{k}\t{}\t{}\t{}",
                        c.args.join(" "),
                        c.outputs.join(" "),
                        c.env.join(" ")
                    );
                }
            }
            (Some("run"), 5) => {
                let k: usize = a[3].parse().expect("k");
                let mode = match a[4].as_str() {
                    "fix" => UpstreamDefects::Fix,
                    _ => UpstreamDefects::Reproduce,
                };
                // (the default's own cases after the others)
                let c = (self.cases)()
                    .into_iter()
                    .chain((self.fix_cases)())
                    .nth(k)
                    .expect("a case");
                let (status, text) = self.run_case(Path::new(&a[2]), &c, mode);
                println!("case {k} {status}\n{text}");
                for name in &c.outputs {
                    println!(
                        "{name} {}",
                        digest(&Path::new(&a[2]).join(name), self.volatile)
                    );
                }
            }
            _ => {
                eprintln!(
                    "usage: inputs <dir> | digest <file> | mask <out> <err> | env | cases | fix-cases | run <dir> <k> <mode>"
                );
                std::process::exit(2);
            }
        }
    }
}
