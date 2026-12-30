// SPDX-License-Identifier: Apache-2.0
//! FreeSurfer's programs as steps of a script: functions of this process, each with streams of its own.
//!
//! A step's standard output is held back as the C library holds what goes into a pipe (in blocks of 4,096 bytes, or until the program
//! flushes it: what comes after that is held again) and its standard error is not, so the lines come in the order in which a script's log
//! has them. A program that crashes loses what it held. `validation/investigations/freesurfer-cleanroom-scripts/order.py` compares the
//! order with FreeSurfer's, program by program.

use std::borrow::Cow;
use std::io::Write;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock, PoisonError, mpsc};
use std::time::{Duration, Instant};

use larmorx_core::defects::{Notice, UpstreamDefects};
use larmorx_core::parallel;
use larmorx_fs_core::env::os_bytes;
use larmorx_fs_core::files::{Here, path_of};
use larmorx_fs_core::romp::thread_count;
use larmorx_fs_core::strings::file_name_only;
use larmorx_fs_core::{Environment, Process, Stop};

use crate::{ABORTED, Body, CRASHED};

/// What a pipe's stream holds before it is written.
const BLOCK: usize = 4096;

/// Programs in the place of the clean rooms, by name.
pub type StandIns = fn(&[u8]) -> Option<Body>;

static STAND_INS: OnceLock<StandIns> = OnceLock::new();

/// From now on the scripts of this process run what `find` gives for a program's name, and the clean rooms for the others: how a test sees the
/// commands of a script whose programs take minutes.
#[doc(hidden)]
pub fn stand_in(find: StandIns) {
    let _ = STAND_INS.set(find);
}

/// The programs that write their output out at the end of every line (observed: a line of standard error stands behind all that was said before it).
const LINE_BY_LINE: [&str; 3] = [
    "mri_map_cpdat",
    "mri_robust_register",
    "mri_robust_template",
];

/// The program that writes its output out again and again in its loops, where its clean room does not do so yet: once it has, what follows is
/// passed on as it comes (held instead, its last lines would stand far from where FreeSurfer's log has them).
const OFTEN: &str = "mris_register";

/// The clean rooms a script can run.
fn body(name: &[u8]) -> Option<Body> {
    if let Some(body) = STAND_INS.get().and_then(|find| find(name)) {
        return Some(body);
    }
    let crates = [
        crate::PROGRAMS,
        larmorx_fs_cortex::PROGRAMS,
        larmorx_fs_measures::PROGRAMS,
        larmorx_fs_surfaces::PROGRAMS,
        larmorx_fs_topology::PROGRAMS,
        larmorx_fs_volumes::PROGRAMS,
    ];
    let mut all = crates.into_iter().flatten();
    all.find(|(n, _)| n.as_bytes() == name).map(|(_, b)| *b)
}

/// Whether a program has a clean room that a script can run.
pub(crate) fn known(name: &[u8]) -> bool {
    body(name).is_some()
}

/// How a step ended: its exit status (128 and a signal's number for a crash) and the defects it met.
pub(crate) struct Ended {
    pub status: i32,
    pub notices: Vec<Notice>,
}

impl Ended {
    /// The signal that ended the program.
    pub fn signal(&self) -> Option<i32> {
        matches!(self.status, CRASHED | ABORTED).then(|| self.status - 128)
    }
}

/// Which of its streams a step wrote on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Stream {
    Out,
    Err,
}

/// The text with every `folder` in it, and the separator behind it, parted by `/`.
fn parted(text: &[u8], folder: &[u8]) -> Vec<u8> {
    let mut out = text.to_vec();
    let mut from = 0;
    while let Some(at) = out[from..].windows(folder.len()).position(|w| w == folder) {
        let end = from + at + folder.len();
        let end = end + usize::from(out.get(end) == Some(&b'\\'));
        for c in out[from + at..end].iter_mut().filter(|c| **c == b'\\') {
            *c = b'/';
        }
        from = end;
    }
    out
}

/// What a step's standard output holds back.
#[derive(Clone)]
struct Pipe {
    held: Arc<Mutex<Vec<u8>>>,
    to: mpsc::Sender<(Stream, Vec<u8>)>,
    /// The folder that the program runs in, where the system parts the folders of a name otherwise than a script does (Windows, by `\`): a name that a
    /// program has made whole is told with the script's separators.
    folder: Option<Arc<[u8]>>,
}

impl Pipe {
    fn spelled<'t>(&self, text: &'t [u8]) -> Cow<'t, [u8]> {
        match &self.folder {
            Some(folder) => parted(text, folder).into(),
            None => text.into(),
        }
    }

    /// Adds to it, and lets go of what `free` says of its length then.
    fn pass(&self, b: &[u8], free: impl FnOnce(usize) -> usize) {
        let mut held = self.held.lock().unwrap_or_else(PoisonError::into_inner);
        held.extend_from_slice(&self.spelled(b));
        let free = free(held.len());
        if free > 0 {
            // (the receiver outlives the step)
            let _ = self.to.send((Stream::Out, held.drain(..free).collect()));
        }
    }
}

/// Standard output into a pipe.
struct Held {
    pipe: Pipe,
    /// Nothing is held: the program is one of [`LINE_BY_LINE`], or [`OFTEN`] after the first time.
    free: bool,
    often: bool,
}

impl Write for Held {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        let all = self.free;
        self.pipe.pass(b, |n| match n {
            n if all => n,
            n if n > BLOCK => n / BLOCK * BLOCK,
            _ => 0,
        });
        Ok(b.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.pipe.pass(b"", |n| n);
        self.free |= self.often;
        Ok(())
    }
}

/// The end of the line in which a program that draws numbers without a seed names itself: by its process's name, which is not the program's here.
const UNSEEDED: &[u8] = b" supposed to be reproducible but seed not set\n";
/// The most letters of a process's name.
const PROCESS_NAME: usize = 15;

/// Standard error into the same pipe. FreeSurfer's library writes standard output out before its own errors.
struct Told {
    pipe: Pipe,
    program: Vec<u8>,
}

impl Write for Told {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        if b.starts_with(b"error: ") {
            self.pipe.pass(b"", |n| n);
        }
        let text = if b.ends_with(UNSEEDED) {
            [&self.program[..], UNSEEDED].concat()
        } else {
            self.pipe.spelled(b).into_owned()
        };
        let _ = self.pipe.to.send((Stream::Err, text));
        Ok(b.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// Runs a program with its arguments (its name first), both its streams given to `text` as they come; `None` for a program that has no
/// clean room here.
pub(crate) fn launch(
    argv: &[Vec<u8>],
    env: &Environment,
    mode: UpstreamDefects,
    mut text: impl FnMut(Stream, &[u8]),
) -> Option<Ended> {
    let body = body(argv.first()?)?;
    let (to, pieces) = mpsc::channel();
    let (here, share) = (Here::now(), parallel::share());
    std::thread::scope(|scope| {
        let step = scope.spawn(move || {
            let pipe = Pipe {
                held: Arc::default(),
                to,
                folder: here
                    .folder()
                    .filter(|_| cfg!(windows))
                    .map(|f| os_bytes(f.as_os_str()).into()),
            };
            let mut program = file_name_only(&argv[0]);
            program.truncate(PROCESS_NAME);
            let told = Told {
                pipe: pipe.clone(),
                program,
            };
            let free = LINE_BY_LINE.iter().any(|n| n.as_bytes() == argv[0]);
            let often = OFTEN.as_bytes() == &argv[0][..];
            let out = Held { pipe, free, often };
            let mut p = Process::new(env.clone(), mode, Box::new(out), Box::new(told));
            p.progname = argv[0].clone();
            p.set_io_threads(thread_count(p.env.get("OMP_NUM_THREADS")));
            let status = parallel::sharing(share, || here.enter(|| body(&mut p, argv)))
                .unwrap_or_else(Stop::status);
            let notices = p.take_notices().into_vec();
            let ended = Ended { status, notices };
            if ended.signal().is_none() {
                p.flush();
            }
            ended
        });
        for (from, piece) in pieces {
            text(from, &piece);
        }
        Some(match step.join() {
            Ok(ended) => ended,
            Err(panic) => std::panic::resume_unwind(panic),
        })
    })
}

/// Runs these programs side by side, each on its part of the threads that `env` gives, where it gives more than one; none is run on one thread
/// (`None`: each then runs when its turn comes). They must not read what another of them writes.
pub(crate) fn together(
    all: &[&[Vec<u8>]],
    env: &Environment,
    mode: UpstreamDefects,
) -> Option<Vec<Kept>> {
    let threads = parallel::allowed(thread_count(env.get("OMP_NUM_THREADS")));
    if threads < 2 || all.len() < 2 || !all.iter().all(|argv| known(&argv[0])) {
        return None;
    }
    // (their words and their environment keep the number that the script gives)
    let part = Some((threads / all.len()).max(1));
    let here = Here::now();
    let run = |argv: &[Vec<u8>]| {
        here.enter(|| {
            let (mut said, begun) = (Vec::new(), Instant::now());
            let ended = parallel::sharing(part, || {
                launch(argv, env, mode, |from, text| {
                    said.push((from, text.to_vec()));
                })
            })?;
            let took = begun.elapsed();
            Some(Kept { said, ended, took })
        })
    };
    std::thread::scope(|scope| {
        let run = &run;
        let runs: Vec<_> = all
            .iter()
            .map(|&argv| scope.spawn(move || run(argv)))
            .collect();
        let done = runs.into_iter().map(|one| match one.join() {
            Ok(kept) => kept,
            Err(panic) => std::panic::resume_unwind(panic),
        });
        done.collect()
    })
}

/// A file as it was before a program wrote it before its turn: what a script that ends earlier leaves.
pub(crate) struct Before {
    file: PathBuf,
    held: Option<Vec<u8>>,
}

impl Before {
    pub fn of(name: &[u8]) -> Before {
        let file = path_of(name);
        let held = std::fs::read(&file).ok();
        Before { file, held }
    }

    /// The file as it was.
    pub fn back(self) {
        let _ = match self.held {
            Some(held) => std::fs::write(&self.file, held),
            None => std::fs::remove_file(&self.file),
        };
    }
}

/// [`launch`], or the turn of a program that has run already.
pub(crate) fn launch_or(
    kept: Option<Kept>,
    argv: &[Vec<u8>],
    env: &Environment,
    mode: UpstreamDefects,
    text: impl FnMut(Stream, &[u8]),
) -> Option<Ended> {
    match kept {
        Some(kept) => Some(kept.told(text)),
        None => launch(argv, env, mode, text),
    }
}

/// A program that has run before its turn: what it said, and how it ended.
pub(crate) struct Kept {
    said: Vec<(Stream, Vec<u8>)>,
    ended: Ended,
    took: Duration,
}

impl Kept {
    /// How long it ran.
    pub fn took(&self) -> Duration {
        self.took
    }

    /// Its turn: its text as it came, then its end.
    fn told(self, mut text: impl FnMut(Stream, &[u8])) -> Ended {
        for (from, piece) in self.said {
            text(from, &piece);
        }
        self.ended
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two programs at once say what each says alone, and end as it does; on one thread none is run before its turn.
    #[test]
    fn side_by_side() {
        let words = |line: &str| -> Vec<Vec<u8>> {
            line.split(' ').map(|w| w.as_bytes().to_vec()).collect()
        };
        let all = [words("fname2stem a/b.mgz"), words("fname2stem b.txt")];
        let argvs: Vec<&[Vec<u8>]> = all.iter().map(Vec::as_slice).collect();
        let env = |threads: &str| {
            let pair = |k: &str, v: &str| (k.as_bytes().to_vec(), v.as_bytes().to_vec());
            Environment::from_pairs([
                pair("OMP_NUM_THREADS", threads),
                pair("FREESURFER_HOME", "x"),
            ])
        };
        let mode = UpstreamDefects::Fix;
        assert!(together(&argvs, &env("1"), mode).is_none());
        for (kept, argv) in together(&argvs, &env("4"), mode)
            .unwrap()
            .into_iter()
            .zip(&all)
        {
            let (mut first, mut then) = (Vec::new(), Vec::new());
            let one = kept.told(|_, text| first.extend_from_slice(text));
            let two = launch(argv, &env("4"), mode, |_, text| {
                then.extend_from_slice(text)
            });
            assert_eq!((one.status, first), (two.unwrap().status, then));
        }
    }

    #[test]
    fn a_folder_of_windows() {
        let text = br"to C:\a b\c\x.gii, C:\a b\c/y\z and C:\a b";
        let told = parted(text, br"C:\a b\c");
        assert_eq!(told, br"to C:/a b/c/x.gii, C:/a b/c/y\z and C:\a b");
    }

    #[test]
    fn a_file_as_it_was() {
        let at = tempfile::tempdir().unwrap();
        let name = |n: &str| at.path().join(n).to_str().unwrap().as_bytes().to_vec();
        std::fs::write(at.path().join("old"), "held").unwrap();
        let before = [Before::of(&name("old")), Before::of(&name("new"))];
        for n in ["old", "new"] {
            std::fs::write(at.path().join(n), "written").unwrap();
        }
        before.into_iter().for_each(Before::back);
        assert_eq!(std::fs::read(at.path().join("old")).unwrap(), b"held");
        assert!(!at.path().join("new").exists());
    }
}
