// SPDX-License-Identifier: Apache-2.0
//! One file from its address: by the platform's `curl`, else `wget`, else Python, as a child process.
//! larmorx links no TLS library (pure-Rust dependencies only); the checksums, not the transport, make
//! the files trustworthy.
//!
//! What has arrived is kept in the data cache's folder `downloads` under the file's SHA-256, so that a
//! download that was stopped goes on where it ended, and is moved to its place only when it is whole
//! and right. One process at a time asks a server (a lock file for each server, which the system
//! frees when a process ends, however it ends); the others wait and then find the file there.

use std::ffi::{OsStr, OsString};
use std::fs::{self, OpenOptions, TryLockError};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, SystemTime};

use super::{Failure, Talk, sha256_file};

/// How a server wants to be asked.
#[derive(Clone, Copy, Debug)]
pub struct Manners {
    /// The time between the end of a request and the next one.
    pub pause: Duration,
    /// How often a file is asked for.
    pub tries: u32,
    /// The wait before the second try; each further one waits this much longer.
    pub wait: Duration,
    /// How long a server that refuses the connection is left alone, by every larmorx process that uses
    /// the same data cache; zero: it is asked again as after any other failure.
    pub closed: Duration,
}

/// The manners for the server `host`. FreeSurfer's shuts out a computer that asks quickly: ten requests
/// 3.6 seconds apart were enough on 2026-12-28, and it refused every connection for more than 48
/// minutes, the last 31 of them without a question.
pub fn manners(host: &str) -> Manners {
    if host == "surfer.nmr.mgh.harvard.edu" {
        Manners {
            pause: Duration::from_secs(10),
            tries: 6,
            wait: Duration::from_secs(20),
            closed: Duration::from_secs(3600),
        }
    } else {
        Manners {
            pause: Duration::ZERO,
            tries: 3,
            wait: Duration::from_secs(1),
            closed: Duration::ZERO,
        }
    }
}

/// A program that fetches an address.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Tool {
    Curl(OsString),
    Wget(OsString),
    Python(OsString),
}

/// The programs looked for, in this order. Windows 10 and later, macOS and most Linux systems have
/// `curl`; a small container may have Python alone.
pub fn tools() -> Vec<Tool> {
    vec![
        Tool::Curl("curl".into()),
        Tool::Wget("wget".into()),
        Tool::Python("python3".into()),
        Tool::Python("python".into()),
    ]
}

/// A file to fetch.
#[derive(Clone, Copy, Debug)]
pub struct Item<'a> {
    pub url: &'a str,
    pub bytes: u64,
    pub sha256: &'a str,
    /// Where it goes.
    pub to: &'a Path,
}

/// Seconds without an answer or a byte before a request is given up.
const PATIENCE: u32 = 60;

/// What has arrived of a file is thrown away when nothing was added to it for this long.
const STALE: Duration = Duration::from_secs(30 * 86400);

/// How a request ended.
#[derive(Debug, PartialEq, Eq)]
enum End {
    Whole,
    /// The server's answer was this status.
    Status(u16),
    /// The server cannot go on where the file ended.
    FromTheStart,
    /// More bytes than expected.
    TooLong,
    /// Nothing that another try would mend: what the program says.
    Hopeless(String),
    Broken(String),
    /// The server took no connection.
    Refused(String),
    Stopped,
    /// The program is not installed.
    NoSuchTool,
}

/// The name of the server in an address, with its port.
pub fn host(url: &str) -> &str {
    let rest = url.split_once("://").map_or(url, |(_, r)| r);
    rest.split('/').next().unwrap_or(rest)
}

/// Fetches `item`, what has arrived kept in `folder` meanwhile, unless it is `there` (asked once no
/// other process fetches from the same server); `finish` gets the file, whole and right, and what it
/// leaves of it is removed.
pub(super) fn fetch(
    item: &Item<'_>,
    folder: &Path,
    there: &dyn Fn() -> bool,
    finish: &mut dyn FnMut(&Path) -> Result<(), Failure>,
    tools: &[Tool],
    manners: Manners,
    talk: &mut dyn Talk,
) -> Result<(), Failure> {
    let host = host(item.url);
    let unusable =
        |p: &Path, e: io::Error| Failure::new(format!("{} cannot be written: {e}", p.display()));
    fs::create_dir_all(folder).map_err(|e| unusable(folder, e))?;
    remove_stale(folder, STALE);
    // (a server's name with its port: no colon in a file's name on Windows)
    let server = host.replace(|c: char| !c.is_ascii_alphanumeric() && c != '.', "-");
    let path = folder.join(format!("{server}.lock"));
    let lock = OpenOptions::new()
        .create(true)
        .read(true)
        .write(true)
        .truncate(false)
        .open(&path)
        .map_err(|e| unusable(&path, e))?;
    let locked = match lock.try_lock() {
        Ok(()) => true,
        Err(TryLockError::WouldBlock) => {
            let mut turns = 0;
            loop {
                match lock.try_lock() {
                    Ok(()) => break true,
                    Err(TryLockError::WouldBlock) => rest(Duration::from_millis(200), talk)?,
                    Err(TryLockError::Error(_)) => break false,
                }
                turns += 1;
                if turns == 5 {
                    talk.say(&format!(
                        "another larmorx process fetches from {host}: waiting for it"
                    ));
                }
            }
        }
        // (a file system without locks)
        Err(TryLockError::Error(_)) => false,
    };
    if there() {
        return Ok(());
    }
    // (without a lock what has arrived is this process's own)
    let own = if locked {
        String::new()
    } else {
        format!("-{}", std::process::id())
    };
    let part = folder.join(format!("{}-{server}{own}.part", item.sha256));
    let end = match closed_for(&lock, manners.closed) {
        Some(left) if fs::metadata(&part).map_or(0, |m| m.len()) < item.bytes => Err(Failure {
            goes_on: true,
            ..Failure::new(format!(
                "{host} refused this computer a while ago, as it does when it is asked too often, so it is \
                 left alone for {} minutes more; what has arrived is kept: call again then (to ask it at \
                 once, remove {})",
                left.as_secs().div_ceil(60),
                path.display()
            ))
        }),
        _ => ask(item, &part, tools, manners, &lock, talk),
    }
    .and_then(|()| finish(&part));
    match &end {
        // what a stop or a broken line left is where the next call goes on
        Err(f) if f.goes_on && locked && fs::metadata(&part).is_ok_and(|m| m.len() > 0) => {}
        _ => {
            let _ = fs::remove_file(&part);
        }
    }
    // (the lock goes with its file)
    end
}

/// The requests for one file, until it is whole and right in `part`.
fn ask(
    item: &Item<'_>,
    part: &Path,
    tools: &[Tool],
    manners: Manners,
    lock: &fs::File,
    talk: &mut dyn Talk,
) -> Result<(), Failure> {
    let (host, url) = (host(item.url), item.url);
    let length = || fs::metadata(part).map_or(0, |m| m.len());
    let mut tries = 0;
    let mut from_the_start = 0;
    loop {
        let start = match length() {
            n if n > item.bytes => {
                let _ = fs::remove_file(part);
                0
            }
            n => n,
        };
        let end = if start == item.bytes {
            End::Whole
        } else {
            since_the_last(lock, manners.pause, talk)?;
            let end = request(item, part, start, tools, lock);
            let refused = matches!(end, Ok(End::Refused(_)));
            note(lock, if refused { REFUSED } else { ASKED });
            match end? {
                // (the keyboard's signal ends the program that fetches, too)
                end if end != End::Whole && talk.stop() => End::Stopped,
                end => end,
            }
        };
        let problem = match end {
            _ if length() > item.bytes => return Err(too_long(item)),
            End::TooLong => return Err(too_long(item)),
            End::Whole if length() < item.bytes => {
                return Err(Failure::new(format!(
                    "{url} gave {} bytes, not {}",
                    length(),
                    item.bytes
                )));
            }
            End::Whole => {
                let sum = sha256_file(part)
                    .map_err(|e| Failure::new(format!("{} cannot be read: {e}", part.display())))?;
                if sum == item.sha256 {
                    return Ok(());
                }
                // (a file put together of two pieces: once more in one piece)
                if start > 0 && from_the_start == 0 {
                    from_the_start += 1;
                    let _ = fs::remove_file(part);
                    continue;
                }
                return Err(Failure::new(format!(
                    "the SHA-256 of {url} is {sum}, not {}",
                    item.sha256
                )));
            }
            End::FromTheStart if start > 0 && from_the_start < 3 => {
                from_the_start += 1;
                let _ = fs::remove_file(part);
                continue;
            }
            End::FromTheStart => "the server cannot give a part of the file".to_owned(),
            End::Hopeless(why) => return Err(Failure::new(format!("{url}: {why}"))),
            End::Stopped => return Err(Failure::stopped()),
            End::NoSuchTool => {
                return Err(Failure::new(format!(
                    "no program was found that could fetch {url}: curl, wget or python3 is needed"
                )));
            }
            // (408, 429: too long, too many requests; 403 is how some servers say it)
            End::Status(s) if (400..500).contains(&s) && ![403, 408, 429].contains(&s) => {
                return Err(Failure::new(format!("{url}: the server answers {s}")));
            }
            End::Refused(why) if !manners.closed.is_zero() => {
                return Err(Failure {
                    goes_on: true,
                    ..Failure::new(format!(
                        "{host} refuses this computer ({why}), as it does for a while when it is asked too \
                         often; what has arrived is kept: call again in {} minutes or later",
                        manners.closed.as_secs().div_ceil(60)
                    ))
                });
            }
            End::Refused(why) => why,
            End::Status(s) => format!("the server answers {s}"),
            End::Broken(why) => match length() {
                0 => why,
                n => format!("it gave {n} bytes, not {}: {why}", item.bytes),
            },
        };
        tries += 1;
        if tries >= manners.tries {
            return Err(Failure {
                goes_on: true,
                ..Failure::new(format!("{url}: {problem} (asked {tries} times)"))
            });
        }
        let wait = manners.wait * tries;
        talk.say(&format!(
            "{host}: {problem}; again in {} s ({} of {})",
            wait.as_secs_f32(),
            tries + 1,
            manners.tries
        ));
        rest(wait, talk)?;
    }
}

fn too_long(item: &Item<'_>) -> Failure {
    Failure::new(format!("{} gave more bytes, not {}", item.url, item.bytes))
}

/// One request, with the first of `tools` that is installed.
fn request(
    item: &Item<'_>,
    part: &Path,
    start: u64,
    tools: &[Tool],
    lock: &fs::File,
) -> Result<End, Failure> {
    for tool in tools {
        match tool.run(item, part, start, lock)? {
            End::NoSuchTool => {}
            end => return Ok(end),
        }
    }
    Ok(End::NoSuchTool)
}

/// Fetches an address into a file from a byte on; its last line is the server's status.
const PYTHON: &str = r#"
import sys, urllib.error, urllib.request
url, part, start, limit, agent, patience = sys.argv[1:]
start, limit = int(start), int(limit)
ask = urllib.request.Request(url, headers={"User-Agent": agent})
if start:
    ask.add_header("Range", f"bytes={start}-")
try:
    with urllib.request.urlopen(ask, timeout=float(patience)) as answer:
        go_on = start and answer.status == 206
        got = start if go_on else 0
        with open(part, "ab" if go_on else "wb") as out:
            while chunk := answer.read(1 << 20):
                got += len(chunk)
                if got > limit:
                    sys.exit(63)
                out.write(chunk)
        length = answer.headers.get("Content-Length")
        if length is not None and got - (start if go_on else 0) < int(length):
            sys.exit("the connection ended early")
except urllib.error.HTTPError as e:
    print(e.code)
    sys.exit(22)
except OSError as e:
    sys.exit(f"{type(e).__name__}: {e}")
"#;

impl Tool {
    fn run(
        &self,
        item: &Item<'_>,
        part: &Path,
        start: u64,
        lock: &fs::File,
    ) -> Result<End, Failure> {
        let agent = format!("larmorx/{}", crate::VERSION);
        let patience = PATIENCE.to_string();
        let mut c;
        match self {
            Tool::Curl(program) => {
                c = Command::new(program);
                c.args(["-fsSL", "--connect-timeout", &patience]);
                c.args(["--speed-limit", "1", "--speed-time", &patience]);
                c.args(["-A", &agent, "-w", "%{http_code}"]);
                c.args(["--max-filesize", &item.bytes.to_string()]);
                if start > 0 {
                    c.args(["-C", &start.to_string()]);
                }
                c.arg("-o").arg(part).arg(item.url);
            }
            Tool::Wget(program) => {
                c = Command::new(program);
                c.args(["-nv", "-T", &patience, "-t", "1", "-U", &agent]);
                if start > 0 {
                    c.arg("-c");
                }
                c.arg("-O").arg(part).arg(item.url);
            }
            Tool::Python(program) => {
                c = Command::new(program);
                c.args(["-I", "-c", PYTHON, item.url]).arg(part);
                c.args([
                    &start.to_string(),
                    &item.bytes.to_string(),
                    &agent,
                    &patience,
                ]);
            }
        }
        // (its input, which none of them reads, is the lock file: were this process killed, the
        // server stays taken until the program that still writes has ended)
        let input = lock.try_clone().map_or_else(|_| Stdio::null(), Stdio::from);
        let done = match c.env("LC_ALL", "C").stdin(input).output() {
            Ok(done) => done,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(End::NoSuchTool),
            Err(e) => {
                return Err(Failure::new(format!(
                    "{} could not be run: {e}",
                    self.program().display()
                )));
            }
        };
        if interrupted(done.status) {
            return Ok(End::Stopped);
        }
        if done.status.success() {
            return Ok(End::Whole);
        }
        let all = String::from_utf8_lossy(&done.stderr);
        let said = all.trim().lines().last().unwrap_or_default().to_owned();
        // (wget's and Python's words where no such server is known; curl's status 6)
        let unknown = [
            "resolve host",
            "getaddrinfo",
            "ame resolution",
            "ervice not known",
            "servname",
        ];
        if unknown.iter().any(|w| all.contains(w)) {
            return Ok(End::Hopeless(said));
        }
        // (a connection refused by the server itself, not by a proxy; Windows' number for it)
        let server = host(item.url).split(':').next().unwrap_or_default();
        let curl = matches!(self, Tool::Curl(_));
        let refused = match curl {
            true => done.status.code() == Some(7) && all.contains(server),
            false => all.contains("onnection refused") || all.contains("10061"),
        };
        if refused {
            return Ok(End::Refused(said));
        }
        let printed = String::from_utf8_lossy(&done.stdout);
        let status = |text: &str| text.trim().parse::<u16>().ok().filter(|s| *s >= 400);
        let code = done.status.code();
        Ok(match self {
            Tool::Python(_) | Tool::Curl(_) if code == Some(22) => match status(&printed) {
                // (what is there already is not a part of the server's file)
                Some(416) => End::FromTheStart,
                Some(s) => End::Status(s),
                None => End::Broken(said),
            },
            Tool::Python(_) | Tool::Curl(_) if code == Some(63) => End::TooLong,
            Tool::Curl(_) if matches!(code, Some(33 | 36)) => End::FromTheStart,
            // no such host, a wrong address, a certificate that is not trusted, a full disk
            Tool::Curl(_) if matches!(code, Some(1 | 2 | 3 | 5 | 6 | 23 | 51 | 58 | 60 | 77)) => {
                End::Hopeless(said)
            }
            // (`<address>:` and on the next line `<date> ERROR 404: Not Found.`)
            Tool::Wget(_) if code == Some(8) => {
                let number = said.split("ERROR ").nth(1).and_then(|r| r.get(..3));
                match number.and_then(status) {
                    Some(416) => End::FromTheStart,
                    Some(s) => End::Status(s),
                    None => End::Broken(said),
                }
            }
            // (its refusal to begin anew when the server gives no part of a file)
            Tool::Wget(_) if start > 0 && all.contains("Refusing to truncate") => End::FromTheStart,
            Tool::Wget(_) if matches!(code, Some(2 | 3 | 5)) => End::Hopeless(said),
            _ if said.is_empty() => End::Broken(format!(
                "{} ended with {}",
                self.program().display(),
                done.status
            )),
            _ => End::Broken(said),
        })
    }

    fn program(&self) -> &Path {
        match self {
            Tool::Curl(p) | Tool::Wget(p) | Tool::Python(p) => Path::new(p),
        }
    }
}

/// Whether a program was stopped from the keyboard, as this one is then too.
fn interrupted(status: std::process::ExitStatus) -> bool {
    #[cfg(unix)]
    return std::os::unix::process::ExitStatusExt::signal(&status) == Some(2);
    #[cfg(not(unix))]
    return status.code() == Some(0xC000_013A_u32 as i32);
}

/// What a server's lock file holds after a request; its time is the request's.
const ASKED: &str = "asked";
const REFUSED: &str = "refused";

/// Notes a request in the server's lock file.
fn note(mut lock: &fs::File, what: &str) {
    let _ = lock.set_len(0);
    let _ = lock.seek(SeekFrom::Start(0));
    let _ = lock.write_all(what.as_bytes());
    let _ = lock.set_modified(SystemTime::now());
}

/// How long a server that refused the last request is to be left alone yet, of `closed` in all.
fn closed_for(mut lock: &fs::File, closed: Duration) -> Option<Duration> {
    let mut what = String::new();
    lock.seek(SeekFrom::Start(0)).ok()?;
    lock.read_to_string(&mut what).ok()?;
    let ago = lock.metadata().ok()?.modified().ok()?.elapsed().ok()?;
    let left = closed.checked_sub(ago)?;
    (what == REFUSED && !left.is_zero()).then_some(left)
}

/// Waits until `pause` has gone by since the last request that any process made to this server.
fn since_the_last(lock: &fs::File, pause: Duration, talk: &mut dyn Talk) -> Result<(), Failure> {
    let Ok(m) = lock.metadata() else {
        return Ok(());
    };
    if pause.is_zero() || m.len() == 0 {
        return Ok(());
    }
    let ago = m.modified().ok().and_then(|t| t.elapsed().ok());
    // (a time in the future, of another computer's clock, waits the whole pause)
    rest(pause.saturating_sub(ago.unwrap_or_default()), talk)
}

/// Waits, asking now and then whether to stop.
fn rest(time: Duration, talk: &mut dyn Talk) -> Result<(), Failure> {
    let mut left = time;
    loop {
        if talk.stop() {
            return Err(Failure::stopped());
        }
        if left.is_zero() {
            return Ok(());
        }
        let step = left.min(Duration::from_millis(200));
        std::thread::sleep(step);
        left -= step;
    }
}

/// Whether a file is at `to`, whole and right.
pub(super) fn is_there(to: &Path, bytes: u64, sha256: &str) -> bool {
    fs::metadata(to).is_ok_and(|m| m.is_file() && m.len() == bytes)
        && sha256_file(to).is_ok_and(|s| s == sha256)
}

/// Moves a finished file to its place.
pub(super) fn place(from: &Path, to: &Path) -> io::Result<()> {
    if let Some(folder) = to.parent() {
        fs::create_dir_all(folder)?;
        // (what a killed run of an earlier larmorx left beside its files)
        remove_stale(folder, Duration::from_secs(86400));
    }
    if fs::rename(from, to).is_ok() {
        return Ok(());
    }
    // another file system: copied beside its place, then named
    let beside = temporary(to);
    let done = fs::copy(from, &beside).and_then(|_| fs::rename(&beside, to));
    let _ = fs::remove_file(if done.is_ok() { from } else { &beside });
    done
}

/// A name beside `to` for a file that is not finished, of this call alone.
pub(super) fn temporary(to: &Path) -> PathBuf {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNT: AtomicU64 = AtomicU64::new(0);
    let mut name = to.file_name().unwrap_or_default().to_owned();
    let count = COUNT.fetch_add(1, Ordering::Relaxed);
    name.push(format!(".{}-{count}.part", std::process::id()));
    to.with_file_name(name)
}

/// Removes the unfinished files (`*.part`) of `folder` that nothing was added to for `age`.
fn remove_stale(folder: &Path, age: Duration) {
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        let path = entry.path();
        let old = || {
            let m = entry.metadata().ok()?;
            Some(m.is_file() && m.modified().ok()?.elapsed().ok()? > age)
        };
        if path.extension() == Some(OsStr::new("part")) && old() == Some(true) {
            let _ = fs::remove_file(path);
        }
    }
}
