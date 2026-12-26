// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! A program's golden cases, for any program of this crate (larmorx's own code): the inputs written
//! into a folder, each case's status, streams and files as one text, and the command line of the
//! example with which `validation/probes/fs-blackbox-golden/golden.py` runs FreeSurfer's program on
//! the same inputs. A test hashes [`Golden::cases_text`].
#![allow(dead_code)]

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::io::{Read, Write};
use std::path::Path;

use larmorx_core::defects::UpstreamDefects;
use larmorx_freesurfer_core::run::{Environment, Settings};
use sha2::{Digest, Sha256};

/// The list of the inputs, kept beside them.
const GIVEN: &str = "given.list";

type Run = fn(&[String], &Settings, &mut dyn Write, &mut dyn Write) -> u8;

/// A program's cases.
pub struct Golden {
    pub run: Run,
    /// Each case's arguments.
    pub cases: &'static [&'static [&'static str]],
    /// The inputs: their names and bytes.
    pub inputs: fn() -> Vec<(String, Vec<u8>)>,
    /// What a run's text leaves out (times).
    pub mask: fn(&str) -> String,
}

/// The SHA-256 in hexadecimal.
pub fn sha256(b: &[u8]) -> String {
    Sha256::digest(b)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// A `.gz` file's contents, or the bytes themselves.
fn plain(b: Vec<u8>) -> Vec<u8> {
    if !b.starts_with(&[0x1f, 0x8b]) {
        return b;
    }
    let mut out = Vec::new();
    flate2::read::MultiGzDecoder::new(&b[..])
        .read_to_end(&mut out)
        .expect("a gzip stream");
    out
}

/// A gzip stream of `b`.
pub fn gz(b: &[u8]) -> Vec<u8> {
    let mut e = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
    e.write_all(b).expect("a gzip stream");
    e.finish().expect("a gzip stream")
}

/// The bytes of a file that a run's result is: an MGH volume's header and voxels (its tags hold the
/// command line and the time), a binary surface's counts, vertices and faces (its first lines hold
/// the user and the time, its tags the volume's path); any other file whole.
fn result<'a>(name: &str, b: &'a [u8]) -> &'a [u8] {
    let int = |at: usize| {
        b.get(at..at + 4)
            .map_or(0, |x| i32::from_be_bytes([x[0], x[1], x[2], x[3]]) as usize)
    };
    if name.ends_with(".mgh") || name.ends_with(".mgz") {
        let size = [1, 4, 0, 4, 2][int(20).min(4)];
        let n = 284 + int(4) * int(8) * int(12) * int(16) * size;
        return &b[..n.min(b.len())];
    }
    if name.ends_with(".fslregister.nii") && b.len() > 352 {
        // (`fslregister`'s copies: the voxels alone; the header and its extension name the files and the build)
        let at = f32::from_le_bytes([b[108], b[109], b[110], b[111]]) as usize;
        return b.get(at..).unwrap_or(b);
    }
    if b.starts_with(&[0xff, 0xff, 0xfe]) {
        let start = b.windows(2).position(|w| w == b"\n\n").map_or(3, |p| p + 2);
        let n = start + 8 + 12 * (int(start) + int(start + 4));
        return &b[start..n.min(b.len())];
    }
    b
}

/// Every file of a folder: its name (with `/`) and its bytes.
fn files(dir: &Path) -> BTreeMap<String, Vec<u8>> {
    let mut out = BTreeMap::new();
    let mut folders = vec![(dir.to_path_buf(), String::new())];
    while let Some((d, prefix)) = folders.pop() {
        for e in std::fs::read_dir(&d).expect("a folder") {
            let e = e.expect("an entry");
            let name = format!("{prefix}{}", e.file_name().to_string_lossy());
            if e.file_type().expect("a type").is_dir() {
                folders.push((e.path(), format!("{name}/")));
            } else {
                out.insert(name, std::fs::read(e.path()).expect("a file"));
            }
        }
    }
    out
}

impl Golden {
    /// Writes the inputs into `dir`.
    pub fn write_inputs(&self, dir: &Path) {
        let mut list = String::new();
        for (name, b) in (self.inputs)() {
            let p = dir.join(&name);
            std::fs::create_dir_all(p.parent().expect("a folder")).expect("a folder");
            let _ = writeln!(list, "{} {name}", sha256(&b));
            std::fs::write(p, b).expect("an input");
        }
        std::fs::write(dir.join(GIVEN), list).expect("the inputs' list");
    }

    /// The two streams and the files of a case as the golden hash takes them: larmorx's notices, the
    /// NUL bytes of FreeSurfer's messages, the folder's name and what `mask` masks left out. The
    /// files the case left are removed, the inputs it changed written again.
    pub fn text_of(&self, dir: &Path, status: i32, out: &str, err: &str) -> String {
        let own = err
            .split_inclusive('\n')
            .filter(|l| !l.starts_with("larmorx: "))
            .collect::<String>();
        let t = format!("status {status}\n{out}--\n{own}")
            .replace('\0', "")
            .replace(&format!("{}", dir.display()), "@DIR@");
        let mut t = (self.mask)(&t);
        let given = std::fs::read_to_string(dir.join(GIVEN)).expect("the inputs' list");
        let given: BTreeMap<&str, &str> = given.lines().map(|l| (&l[65..], &l[..64])).collect();
        let mut changed = false;
        for (name, b) in files(dir) {
            if name == GIVEN || given.get(name.as_str()) == Some(&sha256(&b).as_str()) {
                continue;
            }
            changed |= given.contains_key(name.as_str());
            std::fs::remove_file(dir.join(&name)).expect("an output");
            let mut b = plain(b);
            if [".sum", ".lta", ".log"].iter().any(|e| name.ends_with(e)) {
                // (a summary, a transform and a log name the machine, the time and the user)
                b = (self.mask)(&String::from_utf8_lossy(&b)).into_bytes();
            }
            let r = result(&name, &b);
            // (a process number in a name is masked as in the text)
            let name = (self.mask)(&name);
            let _ = writeln!(t, "{name}: {} bytes, {}", r.len(), sha256(r));
        }
        if changed {
            self.write_inputs(dir);
        }
        t
    }

    /// Runs the program with `args` in `dir` (which holds the inputs) with `mode`: its golden text.
    /// The environment: the folder's own `FREESURFER_HOME`, the subjects in it, a user, the folder
    /// for temporary files.
    pub fn run_args(
        &self,
        dir: &Path,
        args: &[String],
        mode: UpstreamDefects,
        threads: usize,
    ) -> String {
        self.run_args_in(dir, args, mode, threads, true)
    }

    /// [`Golden::run_args`], with `FREESURFER_HOME` set or not.
    fn run_args_in(
        &self,
        dir: &Path,
        args: &[String],
        mode: UpstreamDefects,
        threads: usize,
        home: bool,
    ) -> String {
        let mut env = Environment::from_pairs([
            ("SUBJECTS_DIR", ".".to_owned()),
            // (nothing of the machine's own: neither its user's name nor its temporary folder)
            ("USER", "golden".to_owned()),
            ("TMPDIR", dir.display().to_string()),
        ]);
        if home {
            env.set("FREESURFER_HOME", format!("{}/home", dir.display()));
        }
        let settings = Settings {
            threads,
            mode,
            env,
            dir: Some(dir.to_path_buf()),
        };
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let status = (self.run)(args, &settings, &mut out, &mut err);
        self.text_of(
            dir,
            i32::from(status),
            &String::from_utf8_lossy(&out),
            &String::from_utf8_lossy(&err),
        )
    }

    /// The default's runs without `FREESURFER_HOME` (FS-2023): each case that succeeds with it gives the
    /// same text (its `FREESURFER_HOME` lines aside) without it, or ends with a line that names it. How
    /// many gave the same, and how many needed it.
    pub fn without_installation(&self) -> (usize, usize) {
        let dir = tempfile::tempdir().expect("a folder");
        self.write_inputs(dir.path());
        let (mut same, mut needed) = (0, 0);
        for c in self.cases {
            let args: Vec<String> = c.iter().map(|a| (*a).to_owned()).collect();
            let run = |home: bool| {
                let t = self.run_args_in(dir.path(), &args, UpstreamDefects::Fix, 1, home);
                // (bbregister's own name in its log is with its folder where there is one, the log's
                // size and digest with it)
                let t = t.replace("/bin/bbregister ", "bbregister ");
                let rest = t
                    .lines()
                    .filter(|l| !l.starts_with("FREESURFER_HOME ") && !l.starts_with("out.log: "));
                rest.map(|l| format!("{l}\n")).collect::<String>()
            };
            let with = run(true);
            if !with.starts_with("status 0\n") {
                continue;
            }
            let without = run(false);
            if !without.starts_with("status 0\n") && without.contains("FREESURFER_HOME") {
                needed += 1;
                continue;
            }
            assert_eq!(with, without, "{}", args.join(" "));
            same += 1;
        }
        (same, needed)
    }

    /// Every case's golden text.
    pub fn cases_text(&self, dir: &Path, mode: UpstreamDefects, threads: usize) -> String {
        let mut t = String::new();
        for (k, c) in self.cases.iter().enumerate() {
            let args: Vec<String> = c.iter().map(|a| (*a).to_owned()).collect();
            let _ = write!(
                t,
                "case {k}\n{}\n",
                self.run_args(dir, &args, mode, threads)
            );
        }
        t
    }

    /// The SHA-256 of [`Golden::cases_text`] in a folder of its own.
    pub fn digest(&self, mode: UpstreamDefects, threads: usize) -> String {
        let dir = tempfile::tempdir().expect("a folder");
        self.write_inputs(dir.path());
        sha256(self.cases_text(dir.path(), mode, threads).as_bytes())
    }

    /// The example's command line: `inputs <dir>` writes the inputs, `cases` lists the cases (the
    /// arguments, tab-separated), `text <dir> <status> <stdout> <stderr>` prints a case's text from
    /// its streams' files and its folder, `run <dir> <fix|reproduce>` the port's.
    pub fn example(&self) {
        let a: Vec<String> = std::env::args().collect();
        let read =
            |p: &str| String::from_utf8_lossy(&std::fs::read(p).expect("a text")).into_owned();
        match (a.get(1).map(String::as_str), a.len()) {
            (Some("inputs"), 3) => self.write_inputs(Path::new(&a[2])),
            (Some("cases"), 2) => {
                for w in self.cases {
                    println!("{}", w.join("\t"));
                }
            }
            (Some("text"), 6) => {
                let status = a[3].parse().expect("a status");
                let t = self.text_of(Path::new(&a[2]), status, &read(&a[4]), &read(&a[5]));
                print!("{t}");
            }
            (Some("run"), 4) => {
                let mode = match a[3].as_str() {
                    "fix" => UpstreamDefects::Fix,
                    _ => UpstreamDefects::Reproduce,
                };
                print!("{}", self.cases_text(Path::new(&a[2]), mode, 1));
            }
            _ => {
                eprintln!(
                    "usage: inputs <dir> | cases | text <dir> <status> <out> <err> | run <dir> <mode>"
                );
                std::process::exit(2);
            }
        }
    }
}
