// SPDX-License-Identifier: Apache-2.0
//! What runs the programs of the clean room of FreeSurfer's `recon-all`: workers, processes of larmorx's own program that run one clean room after
//! another.
//!
//! recon-all goes from folder to folder and names its files from there, and two hemispheres may run side by side: each worker has a folder of its own, so
//! that a program is called with recon-all's own words, and its texts and the tags of its files are those of a call by hand. A program that crashes ends
//! its worker, not the run. And memory that a program held goes back to the system: a worker that still holds much when its program has ended is
//! replaced by a new one. A worker is started once and used again, as starting larmorx through Python takes longer than many of the steps.
//!
//! A worker is this program with [`WORKER`] set: it reads calls from its standard input and writes what the programs say, and how they ended, to its
//! standard output, in pieces that each begin with a letter and their length.

use std::ffi::OsString;
use std::fs::File;
use std::io::{self, BufReader, BufWriter, Read, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::{Arc, Mutex, PoisonError};

use larmorx_core::defects::{self, UpstreamDefects};
use larmorx_fs_core::Environment;
use larmorx_fs_core::files::path_of;
use larmorx_fs_core::usage::{ResourceUsage, resource_usage};
use larmorx_fs_recon::{Call, Ended, Programs, Stream, Used};

use crate::freesurfer::{self, Run};

/// Set for a worker.
const WORKER: &str = "LARMORX_RECON_ALL_WORKER";
/// How this program is started again, its words parted by [`PARTED`]: what larmorx's Python package gives, where the process is Python's.
pub const PROGRAM: &str = "LARMORX_PROGRAM";
const PARTED: char = '\u{1f}';
/// A worker that holds more than this many KiB when a program has ended is replaced: small beside what FreeSurfer's largest program takes (2 GiB).
const HELD: i64 = 200 << 10;
/// Where the system does not tell what a process holds, a worker is replaced after this many programs.
const CALLS: usize = 12;
/// How a line begins that tells a defect of the original.
const NOTICE: &[u8] = b"larmorx: upstream defect ";

/// The clean room of recon-all, or a worker of one.
pub(crate) fn run(
    run: &Run,
    mode: UpstreamDefects,
    out: Box<dyn Write + Send>,
    mut err: Box<dyn Write + Send>,
) -> i32 {
    if std::env::var_os(WORKER).is_some() {
        return i32::from(work().is_err());
    }
    let args: Vec<Vec<u8>> = run.args.iter().map(|a| a.as_bytes().to_vec()).collect();
    let mut env = run.env.clone();
    let command = match env
        .get(PROGRAM)
        .map(|p| String::from_utf8_lossy(p).into_owned())
    {
        Some(words) => words.split(PARTED).map(OsString::from).collect(),
        None => match std::env::current_exe() {
            Ok(program) => vec![program.into_os_string()],
            Err(e) => {
                let _ = writeln!(err, "larmorx: recon-all cannot find its own program: {e}");
                return 1;
            }
        },
    };
    if let Some(folder) = &run.dir {
        // (a process has one folder: a run elsewhere is a process of its own)
        return elsewhere(&command, &args, &env, folder, out, err).unwrap_or(1);
    }
    env.remove(PROGRAM.as_bytes());
    if let Some(folder) = std::env::var_os(larmorx_fs_recon::PROGRAMS) {
        // (a test of recon-all's own work, with stand-ins)
        let folder = larmorx_fs_recon::Folder::new(std::path::Path::new(&folder));
        return larmorx_fs_recon::run(&args, env, mode, &folder, out, err);
    }
    let workers = Workers {
        command,
        idle: Mutex::default(),
    };
    larmorx_fs_recon::run(&args, env, mode, &workers, out, err)
}

/// This program started again in another folder, its texts passed on.
fn elsewhere(
    command: &[OsString],
    args: &[Vec<u8>],
    env: &Environment,
    folder: &std::path::Path,
    mut out: Box<dyn Write + Send>,
    mut err: Box<dyn Write + Send>,
) -> io::Result<i32> {
    let mut program = Command::new(&command[0]);
    program.args(&command[1..]).args(WORDS);
    program.args(args.iter().map(|a| path_of(a)));
    program.env_clear();
    program.envs(
        SYSTEM
            .iter()
            .filter_map(|n| Some((n, std::env::var_os(n)?))),
    );
    program.envs(env.iter().map(|(k, v)| (path_of(k), path_of(v))));
    program.current_dir(folder).stdin(Stdio::null());
    program.stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut process = program.spawn()?;
    let (mut said, mut told) = (process.stdout.take(), process.stderr.take());
    std::thread::scope(|scope| {
        scope.spawn(|| told.as_mut().map(|t| io::copy(t, &mut err)));
        said.as_mut().map(|s| io::copy(s, &mut out))
    });
    let status = process.wait()?;
    Ok(status.code().unwrap_or(1))
}

/// What a process needs of the system to start, and to name its user and its temporary folder.
const SYSTEM: [&str; 12] = [
    "PATH",
    "SYSTEMROOT",
    "SYSTEMDRIVE",
    "WINDIR",
    "LD_LIBRARY_PATH",
    "DYLD_LIBRARY_PATH",
    "USER",
    "USERNAME",
    "LOGNAME",
    "TMPDIR",
    "TMP",
    "TEMP",
];

/// The words after this program's own that start recon-all.
const WORDS: [&str; 4] = [
    "--implementation",
    "clean-room",
    "freesurfer",
    larmorx_fs_recon::NAME,
];

/// The workers of a run that wait for a program.
struct Workers {
    command: Vec<OsString>,
    idle: Mutex<Vec<Worker>>,
}

struct Worker {
    process: Child,
    calls: ChildStdin,
    texts: BufReader<ChildStdout>,
    used: usize,
}

impl Workers {
    fn start(&self) -> io::Result<Worker> {
        let mut command = Command::new(&self.command[0]);
        command.args(&self.command[1..]).args(WORDS);
        command
            .env(WORKER, "1")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped());
        let mut process = command.spawn()?;
        let missing = || io::Error::other("a worker without its pipes");
        let calls = process.stdin.take().ok_or_else(missing)?;
        let texts = BufReader::new(process.stdout.take().ok_or_else(missing)?);
        Ok(Worker {
            process,
            calls,
            texts,
            used: 0,
        })
    }
}

impl Programs for Workers {
    fn has(&self, program: &str) -> bool {
        program != larmorx_fs_recon::NAME && freesurfer::has_clean_room(program)
    }

    fn run(&self, call: &Call, text: &mut dyn FnMut(Stream, &[u8])) -> io::Result<Ended> {
        if !self.has(&String::from_utf8_lossy(&call.argv[0])) {
            return outside(call, text);
        }
        let waiting = self
            .idle
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .pop();
        let mut worker = match waiting {
            Some(worker) => worker,
            None => self.start()?,
        };
        worker.used += 1;
        send(&mut worker.calls, call)?;
        loop {
            let Some((kind, piece)) = receive(&mut worker.texts)? else {
                // (the program took its worker with it)
                return worker.ended();
            };
            match kind {
                b'O' => text(Stream::Out, &piece),
                b'E' => text(Stream::Err, &piece),
                _ => {
                    let (ended, held) = Ended::read(&piece);
                    let kept = held.map_or(worker.used < CALLS, |kib| kib < HELD);
                    if kept {
                        self.idle
                            .lock()
                            .unwrap_or_else(PoisonError::into_inner)
                            .push(worker);
                    }
                    return Ok(ended);
                }
            }
        }
    }
}

/// A program of the user's own (`-termscript`).
fn outside(call: &Call, text: &mut dyn FnMut(Stream, &[u8])) -> io::Result<Ended> {
    let mut program = Command::new(path_of(&call.argv[0]));
    program.args(call.argv[1..].iter().map(|a| path_of(a)));
    program.envs(call.env.iter().map(|(k, v)| (path_of(k), path_of(v))));
    program.current_dir(path_of(call.folder));
    let done = program.stdin(Stdio::null()).output()?;
    text(Stream::Out, &done.stdout);
    text(Stream::Err, &done.stderr);
    Ok(Ended {
        status: done.status.code().unwrap_or(1),
        ..Ended::default()
    })
}

impl Worker {
    /// How a worker ended that did not say so.
    fn ended(mut self) -> io::Result<Ended> {
        let status = self.process.wait()?;
        #[cfg(unix)]
        if let Some(signal) = std::os::unix::process::ExitStatusExt::signal(&status) {
            return Ok(Ended {
                status: 128 + signal,
                signal: Some(signal),
                ..Ended::default()
            });
        }
        Ok(Ended {
            status: status.code().filter(|c| *c != 0).unwrap_or(1),
            ..Ended::default()
        })
    }
}

impl Drop for Worker {
    /// A worker ends when nothing more can come.
    fn drop(&mut self) {
        // (its input is closed first: a pipe to nowhere takes its place)
        let _ = self.calls.flush();
        let _ = self.process.kill();
        let _ = self.process.wait();
    }
}

fn number(to: &mut dyn Write, n: usize) -> io::Result<()> {
    to.write_all(&u32::try_from(n).map_err(io::Error::other)?.to_le_bytes())
}

fn words<'a>(to: &mut dyn Write, words: impl ExactSizeIterator<Item = &'a [u8]>) -> io::Result<()> {
    number(to, words.len())?;
    for word in words {
        number(to, word.len())?;
        to.write_all(word)?;
    }
    Ok(())
}

fn send(to: &mut ChildStdin, call: &Call) -> io::Result<()> {
    let mut to = BufWriter::new(to);
    words(&mut to, call.argv.iter().map(Vec::as_slice))?;
    let threads = call.threads.unwrap_or(0).to_string();
    words(&mut to, [call.folder, threads.as_bytes()].into_iter())?;
    let mode: &[u8] = if call.mode.reproduce() {
        b"reproduce"
    } else {
        b"fix"
    };
    let mut env = call.env.clone();
    if call.threads.is_some() {
        // (a program that takes its number of threads from here has its share of it; its words keep the run's)
        for name in ["OMP_NUM_THREADS", "ITK_GLOBAL_DEFAULT_NUMBER_OF_THREADS"] {
            env.set(name.as_bytes(), threads.as_bytes());
        }
    }
    let env: Vec<&[u8]> = env
        .iter()
        .flat_map(|(k, v)| [k, v])
        .chain([defects::ENV.as_bytes(), mode])
        .collect();
    words(&mut to, env.into_iter())?;
    to.flush()
}

/// A number of four bytes; `None` at the end of the stream.
fn read_number(from: &mut dyn Read) -> io::Result<Option<usize>> {
    let mut bytes = [0; 4];
    match from.read_exact(&mut bytes) {
        Ok(()) => Ok(Some(u32::from_le_bytes(bytes) as usize)),
        Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => Ok(None),
        Err(e) => Err(e),
    }
}

fn read_words(from: &mut dyn Read) -> io::Result<Option<Vec<Vec<u8>>>> {
    let Some(n) = read_number(from)? else {
        return Ok(None);
    };
    let mut all = Vec::with_capacity(n);
    for _ in 0..n {
        let long = read_number(from)?.ok_or(io::ErrorKind::UnexpectedEof)?;
        let mut word = vec![0; long];
        from.read_exact(&mut word)?;
        all.push(word);
    }
    Ok(Some(all))
}

/// A piece of a worker's text: its letter and its bytes.
fn receive(from: &mut dyn Read) -> io::Result<Option<(u8, Vec<u8>)>> {
    let mut kind = [0];
    if from.read(&mut kind)? == 0 {
        return Ok(None);
    }
    let Some(long) = read_number(from)? else {
        return Ok(None);
    };
    let mut piece = vec![0; long];
    match from.read_exact(&mut piece) {
        Ok(()) => Ok(Some((kind[0], piece))),
        Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => Ok(None),
        Err(e) => Err(e),
    }
}

// ---------------------------------------------------------------------- the worker's side

/// A worker's output, which its program's two streams share: the process's own, by a handle of its own, as the command line holds the standard one.
type Pipe = Arc<Mutex<File>>;

#[cfg(unix)]
fn own_output() -> io::Result<File> {
    use std::os::fd::AsFd;
    Ok(File::from(io::stdout().as_fd().try_clone_to_owned()?))
}

#[cfg(windows)]
fn own_output() -> io::Result<File> {
    use std::os::windows::io::AsHandle;
    Ok(File::from(io::stdout().as_handle().try_clone_to_owned()?))
}

fn pass(pipe: &Pipe, kind: u8, piece: &[u8]) -> io::Result<()> {
    let mut whole = Vec::with_capacity(piece.len() + 5);
    whole.push(kind);
    number(&mut whole, piece.len())?;
    whole.extend_from_slice(piece);
    pipe.lock()
        .unwrap_or_else(PoisonError::into_inner)
        .write_all(&whole)
}

/// Reads calls and runs them until there are no more.
fn work() -> io::Result<()> {
    let mut calls = BufReader::new(io::stdin());
    let pipe: Pipe = Arc::new(Mutex::new(own_output()?));
    while let Some(argv) = read_words(&mut calls)? {
        let mut place = read_words(&mut calls)?.unwrap_or_default().into_iter();
        let folder = place.next().ok_or(io::ErrorKind::UnexpectedEof)?;
        // (its share of the run's threads: the program's words name all of them)
        let share = place
            .next()
            .map(|n| String::from_utf8_lossy(&n).into_owned());
        larmorx_core::parallel::at_most(share.and_then(|n| n.parse().ok()).filter(|&n| n > 0));
        let env = read_words(&mut calls)?.ok_or(io::ErrorKind::UnexpectedEof)?;
        let env = Environment::from_pairs(env.as_chunks::<2>().0.iter().map(|p| (&p[0], &p[1])));
        let mut args = argv.iter().map(|a| String::from_utf8_lossy(a).into_owned());
        let tool = args.next().unwrap_or_default();
        let args: Vec<String> = args.collect();
        let before = resource_usage();
        let (mut out, mut err) = (
            Passed {
                kind: b'O',
                pipe: &pipe,
            },
            Told {
                pipe: &pipe,
                line: Vec::new(),
                notices: Vec::new(),
            },
        );
        let status = match std::env::set_current_dir(path_of(&folder)) {
            Ok(()) => freesurfer::run(
                &tool,
                &Run {
                    args: &args,
                    env,
                    dir: None,
                    atlases: None,
                },
                &mut out,
                &mut err,
            ),
            Err(e) => {
                writeln!(err, "{}: {e}", String::from_utf8_lossy(&folder))?;
                Some(1)
            }
        };
        err.end()?;
        let ended = Ended {
            status: i32::from(status.unwrap_or(1)),
            signal: None,
            used: used(before),
            notices: err.notices,
        };
        pass(&pipe, b'X', ended.write(held()).as_bytes())?;
    }
    Ok(())
}

/// What the process holds of the machine's memory, KiB.
fn held() -> Option<i64> {
    let text = std::fs::read_to_string("/proc/self/status").ok()?;
    let line = text.lines().find_map(|l| l.strip_prefix("VmRSS:"))?;
    line.split_whitespace().next()?.parse().ok()
}

fn used(before: ResourceUsage) -> Used {
    let now = resource_usage();
    let count = |k: usize| now.counters[k] - before.counters[k];
    Used {
        user: now.utime - before.utime,
        system: now.stime - before.stime,
        memory: now.counters[0],
        counts: [count(5), count(4), count(7), count(8), count(13), count(12)],
    }
}

/// How a program ended, as a line between the two processes.
trait Message: Sized {
    fn write(&self, held: Option<i64>) -> String;
    fn read(text: &[u8]) -> (Self, Option<i64>);
}

impl Message for Ended {
    fn write(&self, held: Option<i64>) -> String {
        let u = &self.used;
        let counts: Vec<String> = u.counts.iter().map(i64::to_string).collect();
        let first = format!(
            "{} {} {} {} {} {}",
            self.status,
            held.unwrap_or(-1),
            u.user,
            u.system,
            u.memory,
            counts.join(" ")
        );
        [vec![first], self.notices.clone()].concat().join("\n")
    }

    fn read(text: &[u8]) -> (Ended, Option<i64>) {
        let text = String::from_utf8_lossy(text);
        let mut lines = text.lines();
        let first: Vec<f64> = lines
            .next()
            .unwrap_or_default()
            .split(' ')
            .map(|w| w.parse().unwrap_or(0.0))
            .collect();
        let at = |k: usize| first.get(k).copied().unwrap_or(0.0);
        let mut counts = [0; 6];
        for (k, c) in counts.iter_mut().enumerate() {
            *c = at(5 + k) as i64;
        }
        let used = Used {
            user: at(2),
            system: at(3),
            memory: at(4) as i64,
            counts,
        };
        // (a crash that the clean room reproduces has the shell's number for it)
        let status = at(0) as i32;
        let signal = matches!(status, 134 | 139).then(|| status - 128);
        let held = at(1) as i64;
        (
            Ended {
                status,
                signal,
                used,
                notices: lines.map(str::to_owned).collect(),
            },
            (held >= 0).then_some(held),
        )
    }
}

/// A program's standard output in a worker.
struct Passed<'a> {
    kind: u8,
    pipe: &'a Pipe,
}

impl Write for Passed<'_> {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        pass(self.pipe, self.kind, b)?;
        Ok(b.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// A program's standard error in a worker: the lines that tell its defects are kept for the run's end.
struct Told<'a> {
    pipe: &'a Pipe,
    /// The beginning of a line that may be such a one.
    line: Vec<u8>,
    notices: Vec<String>,
}

impl Told<'_> {
    fn end(&mut self) -> io::Result<()> {
        let rest = std::mem::take(&mut self.line);
        if rest.is_empty() {
            Ok(())
        } else {
            pass(self.pipe, b'E', &rest)
        }
    }
}

impl Write for Told<'_> {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        self.line.extend_from_slice(b);
        let mut through = Vec::new();
        while let Some(end) = self.line.iter().position(|&c| c == b'\n') {
            let line: Vec<u8> = self.line.drain(..=end).collect();
            if line.starts_with(NOTICE) {
                self.notices
                    .push(String::from_utf8_lossy(&line[..end]).into_owned());
            } else {
                through.extend(line);
            }
        }
        // (a line that goes on is passed on at once, unless it begins as a notice does)
        let common = self.line.len().min(NOTICE.len());
        if self.line[..common] != NOTICE[..common] {
            through.append(&mut self.line);
        }
        if !through.is_empty() {
            pass(self.pipe, b'E', &through)?;
        }
        Ok(b.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
