// SPDX-License-Identifier: Apache-2.0
//! FreeSurfer 8.2.0's `recon-all`, a clean room: a head's whole anatomical analysis as one command.
//!
//! In FreeSurfer it is a text for a shell that starts a program for every step it makes and for most lines that it prints. Here it is a function: it
//! reads the call ([`options`]), makes the checks and the subject's folders ([`start`]), writes the records ([`records`]) and goes through the
//! steps ([`volumes`], [`surfaces`], [`tables`]). What runs the programs is given to it ([`Programs`]).
//!
//! Written from `specs/recon-all.md` and from black-box runs of the official script with stand-ins in the place of the programs
//! (`validation/investigations/freesurfer-cleanroom-recon-all/`).
#![forbid(unsafe_code)]

mod archive;
mod batch;
mod engine;
mod files;
mod folder;
mod longitudinal;
mod options;
mod place;
mod programs;
mod records;
mod restart;
mod stage;
mod start;
mod steps;
mod surfaces;
mod system;
mod tables;
mod texts;
mod volumes;
mod words;

pub use engine::AT_ONCE;
pub use folder::{Folder, PROGRAMS};
pub use programs::{Call, Ended, Programs, Stream, Used, outside};

use std::io::Write;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use larmorx_core::defects::UpstreamDefects;
use larmorx_fs_core::{Environment, Process, Stop};

use crate::options::{Unread, parse};
use crate::words::text;

/// The usage and the help, as the script prints them.
const USAGE: &str = include_str!("usage.txt");
const HELP: &str = include_str!("help.txt");

/// The program's name.
pub const NAME: &str = "recon-all";

/// Runs recon-all with FreeSurfer's arguments: its exit status. The notices of the defects met are written on standard error at the end.
pub fn run(
    args: &[Vec<u8>],
    env: Environment,
    mode: UpstreamDefects,
    programs: &dyn Programs,
    out: Box<dyn Write + Send>,
    err: Box<dyn Write + Send>,
) -> i32 {
    let mut p = Process::new(env, mode, out, err);
    p.progname = NAME.as_bytes().to_vec();
    let mut told = Vec::new();
    let status = whole(&mut p, args, programs, &mut told).unwrap_or_else(Stop::status);
    for line in told {
        p.put_err(&text![line, b"\n"]);
    }
    let notices = p.take_notices();
    notices.print(p.err());
    p.flush();
    status
}

/// Whether the call asks for a text instead of a run: FreeSurfer looks for the letters in every argument, so in a subject's name too (FS-1274).
fn asked(p: &mut Process, args: &[Vec<u8>], word: &str) -> bool {
    let alone = args
        .iter()
        .any(|a| a == word.as_bytes() || a.strip_prefix(b"-") == Some(word.as_bytes()));
    let inside = args
        .iter()
        .any(|a| a.windows(word.len()).any(|w| w == word.as_bytes()));
    if alone == inside {
        return alone;
    }
    let reproduce = p.mode().reproduce();
    let told = if reproduce {
        format!("the end at a word that holds {word}")
    } else {
        format!("a word that holds {word} is a word")
    };
    p.note(&larmorx_core::defects::FS_1274, told);
    reproduce
}

fn whole(
    p: &mut Process,
    args: &[Vec<u8>],
    programs: &dyn Programs,
    told: &mut Vec<Vec<u8>>,
) -> Result<i32, Stop> {
    let home = p
        .env
        .non_empty("FREESURFER_HOME")
        .map(<[u8]>::to_vec)
        .unwrap_or_default();
    // (the shell parts every argument at its blanks once more, and an empty one is lost)
    let parted: Vec<Vec<u8>> = args.iter().flat_map(|a| words::split(a)).collect();
    let args = if parted == args {
        args
    } else {
        let reproduce = p.mode().reproduce();
        let told = if reproduce {
            "an argument parted at its blanks"
        } else {
            "each argument as it was given"
        };
        p.note(&larmorx_core::defects::FS_2451, told);
        if reproduce { &parted[..] } else { args }
    };
    if args.is_empty() {
        p.put_out(USAGE.as_bytes());
        return Ok(1);
    }
    let texts_only = ["-help", "-version", "-dontrun", "-onlyversions"];
    let texts_only = args
        .iter()
        .any(|a| texts_only.iter().any(|t| a.ends_with(t.as_bytes())));
    let home = match start::home(p, home, !texts_only) {
        Ok(home) => home,
        Err(missing) => {
            p.put_err(&text![b"larmorx: ", missing, b"\n"]);
            return Ok(1);
        }
    };
    if asked(p, args, "-help") {
        p.put_out(&text![USAGE, records::version(&home), b"\n", HELP]);
        return Ok(1);
    }
    if asked(p, args, "-version") {
        p.put_out(&text![records::build(&home), b"\n"]);
        return Ok(0);
    }
    if let Some(text) = start::lacking(p, args) {
        p.put_err(&text![b"larmorx: ", text, b"\n"]);
        return Ok(1);
    }
    if let Some(folder) = start::done_already(p, args) {
        let name = crate::system::last_part(&folder).to_vec();
        p.put_out(&text![
            b"Skipping ",
            name,
            b" because --skip-done specified and done file exists and error file does not exist\n"
        ]);
        return Ok(0);
    }
    if start::versions_only(p, &home, args) {
        return Ok(0);
    }
    let given = args;
    let mut args = args.to_vec();
    let more = start::given_by_folder(p, &args);
    if !more.is_empty() {
        p.put_out(&text![b"Adding options  ", more.join(&b' '), b"\n"]);
        args.splice(..0, more);
    }
    let args = &args[..];
    let home = match args.iter().rposition(|a| a == b"-csurfdir") {
        Some(k) if k + 1 < args.len() => args[k + 1].clone(),
        _ => home,
    };
    let parameters = start::parameters(p, &home, args)?;
    // (the script's own arguments: those that are no parameter)
    let left = parameters[1].as_deref().unwrap_or_default();
    let left = left.strip_suffix(b"\n").unwrap_or(left);
    let left: Vec<u8> = left
        .iter()
        .map(|&c| if c == b'\n' { b' ' } else { c })
        .collect();
    let site = start::given_by_site(p, &home);
    let words = [&site[..], args].concat();
    if let Some(text) = start::lacking_network(&words) {
        p.put_err(&text![b"larmorx: ", text, b"\n"]);
        return Ok(1);
    }
    let o = match parse(p, &words) {
        Ok(o) => o,
        Err(Unread::Stop(stop)) => return Err(stop),
        Err(Unread::Flag(flag, subject)) => {
            p.put_out(&text![
                b"ERROR: Flag ",
                flag,
                b" unrecognized.\n",
                left,
                b"\n"
            ]);
            return Err(records::early_exit(p, subject.as_deref(), None));
        }
    };
    let mut s = start::start(p, programs, o, given, home, parameters)?;
    if s.o.versions_only {
        return Ok(0);
    }
    let threads = s.together();
    let done = s.side_by_side(threads, |s| {
        s.volumes()
            .and_then(|()| s.surfaces())
            .and_then(|()| s.tables())
            .and_then(|()| s.last_scripts())
    });
    if done.is_ok() {
        s.end(given);
    }
    told.append(&mut s.running);
    let later = s.later.take();
    told.extend(
        later
            .split(|&c| c == b'\n')
            .filter(|l| !l.is_empty())
            .map(<[u8]>::to_vec),
    );
    done.map(|()| 0)
}

/// A small script's two texts and its status.
pub(crate) fn script(
    env: &Environment,
    mode: UpstreamDefects,
    script: &str,
    args: &[Vec<u8>],
) -> (Vec<u8>, Vec<u8>, i32) {
    let (out, err) = (Kept::default(), Kept::default());
    let status = larmorx_fs_scripts::run(
        script,
        args,
        env.clone(),
        mode,
        Box::new(out.clone()),
        Box::new(err.clone()),
    );
    (out.take(), err.take(), status.unwrap_or(1))
}

/// A name for a file that is taken away again.
pub(crate) fn temporary(p: &Process, what: &str) -> Vec<u8> {
    let usual = larmorx_fs_core::env::os_bytes(std::env::temp_dir().as_os_str());
    // (a system without its temporary folder: beside the subjects)
    let folder = ["FS_TMPDIR", "TMPDIR", "TMP", "TEMP"]
        .iter()
        .filter_map(|n| p.env.non_empty(n))
        .chain([&usual[..]])
        .chain(p.env.non_empty("SUBJECTS_DIR"))
        .find(|f| larmorx_fs_core::files::path_of(f).is_dir())
        .unwrap_or(b".")
        .to_vec();
    // (two runs may go on at once in one process)
    static COUNT: AtomicUsize = AtomicUsize::new(0);
    let count = COUNT.fetch_add(1, Ordering::Relaxed);
    text![
        folder,
        format!("/larmorx.{what}.{}.{count}", std::process::id())
    ]
}

/// Text that a function writes and its caller reads.
#[derive(Clone, Default)]
struct Kept(Arc<Mutex<Vec<u8>>>);

impl Kept {
    fn take(&self) -> Vec<u8> {
        std::mem::take(&mut *self.0.lock().unwrap_or_else(PoisonError::into_inner))
    }
}

impl Write for Kept {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .extend_from_slice(b);
        Ok(b.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}
