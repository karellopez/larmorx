// SPDX-License-Identifier: Apache-2.0
//! What recon-all asks of its shell and of the system's small programs, answered without either (`specs/seg2cc.md` §2, `specs/recon-all.md` §4).

use std::time::{Instant, SystemTime};

use larmorx_fs_core::clib::strerror;
use larmorx_fs_core::env::os_bytes;
use larmorx_fs_core::files::{is_separator, last_separator, path_of};
use larmorx_fs_core::io::errno_of;
use larmorx_fs_core::{Process, system};

use crate::programs::Ended;
use crate::words::text;

/// The system's words for an error of a file.
pub(crate) fn why(e: &std::io::Error) -> String {
    strerror(errno_of(e))
}

/// `date`: `Fri Dec 25 03:29:26 CET 2026`.
pub(crate) fn date(p: &mut Process, now: i64) -> Vec<u8> {
    let text = p.local_c_string(now).unwrap_or_default();
    let zone = p.localtime(now).map(|t| t.zone).unwrap_or_default();
    // (a system that names no zone, as Windows, gives the time of this one)
    let zone = if zone.is_empty() {
        b"UTC".to_vec()
    } else {
        zone
    };
    // (the year is the last word)
    let at = text.iter().rposition(|&c| c == b' ').unwrap_or(text.len());
    text![text[..at], b" ", zone, text[at..]]
}

/// `date +%y%m%d%H%M`.
pub(crate) fn minute(p: &mut Process) -> String {
    let now = p.now();
    let Some(t) = p.localtime(now) else {
        return String::new();
    };
    let (year, month) = ((i64::from(t.year) + 1900) % 100, t.mon + 1);
    format!("{year:02}{month:02}{:02}{:02}{:02}", t.mday, t.hour, t.min)
}

/// `uname -a`, as Ubuntu's prints it on Linux; elsewhere what is known.
pub(crate) fn uname() -> Vec<u8> {
    let machine = system::machine_type();
    let version = std::fs::read("/proc/sys/kernel/version").unwrap_or_default();
    let linux = cfg!(target_os = "linux");
    let own = [
        system::system_name(),
        system::host_name().unwrap_or_default(),
        system::kernel_release().unwrap_or_default(),
        version.strip_suffix(b"\n").unwrap_or(&version).to_vec(),
        machine.clone(),
        machine.clone(),
        machine,
        if linux {
            b"GNU/Linux".to_vec()
        } else {
            Vec::new()
        },
    ];
    let own: Vec<Vec<u8>> = own.into_iter().filter(|w| !w.is_empty()).collect();
    own.join(&b' ')
}

/// The lines of a small text file of the system's, nothing where it is not there.
pub(crate) fn file(name: &str) -> Vec<u8> {
    std::fs::read(name).unwrap_or_default()
}

/// The shell's `limit`: what the system lets a program use.
pub(crate) fn limits() -> Vec<u8> {
    let table = String::from_utf8_lossy(&file("/proc/self/limits")).into_owned();
    if table.is_empty() {
        return Vec::new();
    }
    let soft = |name: &str| -> Option<u64> {
        let line = table.lines().find(|l| l.starts_with(name))?;
        line[name.len()..].split_whitespace().next()?.parse().ok()
    };
    // (the shell's name, the system's, and how many of the system's units one of the shell's holds)
    let rows: [(&str, &str, u64, &str); 16] = [
        ("cputime", "Max cpu time", 0, ""),
        ("filesize", "Max file size", 1024, "kbytes"),
        ("datasize", "Max data size", 1024, "kbytes"),
        ("stacksize", "Max stack size", 1024, "kbytes"),
        ("coredumpsize", "Max core file size", 1024, "kbytes"),
        ("memoryuse", "Max resident set", 1024, "kbytes"),
        ("vmemoryuse", "Max address space", 1024, "kbytes"),
        ("descriptors", "Max open files", 1, ""),
        ("memorylocked", "Max locked memory", 1024, "kbytes"),
        ("maxproc", "Max processes", 1, ""),
        ("maxlocks", "Max file locks", 1, ""),
        ("maxsignal", "Max pending signals", 1, ""),
        ("maxmessage", "Max msgqueue size", 1, ""),
        ("maxnice", "Max nice priority", 1, ""),
        ("maxrtprio", "Max realtime priority", 1, ""),
        ("maxrttime", "Max realtime timeout", 1, "usec"),
    ];
    let mut out = String::new();
    for (name, theirs, unit, word) in rows {
        let value = match soft(theirs) {
            None => "unlimited".to_owned(),
            Some(n) if unit == 0 => format!("{}:{:02}", n / 60, n % 60),
            Some(n) => format!("{} {word}", n / unit),
        };
        out.push_str(&format!("{name:<13}{value}\n"));
    }
    out.push('\n');
    out.into_bytes()
}

/// `free -h`: the machine's memory.
pub(crate) fn memory() -> Vec<u8> {
    let table = String::from_utf8_lossy(&file("/proc/meminfo")).into_owned();
    if table.is_empty() {
        return Vec::new();
    }
    let kib = |name: &str| -> u64 {
        let line = table.lines().find(|l| l.starts_with(name));
        let word = line.and_then(|l| {
            l[name.len()..]
                .trim_start_matches(':')
                .split_whitespace()
                .next()
                .map(str::to_owned)
        });
        word.and_then(|w| w.parse().ok()).unwrap_or(0)
    };
    let short = |kib: u64| -> String {
        let (mut value, mut unit) = (kib as f64, 0);
        while value >= 1024.0 && unit < 4 {
            value /= 1024.0;
            unit += 1;
        }
        let unit = ["Ki", "Mi", "Gi", "Ti", "Pi"][unit];
        if value < 9.95 {
            format!("{value:.1}{unit}")
        } else {
            format!("{}{unit}", value as u64)
        }
    };
    let (total, free) = (kib("MemTotal"), kib("MemFree"));
    let cache = kib("Buffers") + kib("Cached") + kib("SReclaimable");
    let used = total.saturating_sub(free + cache);
    let mut out = format!(
        "{:>20}{:>12}{:>12}{:>12}{:>12}{:>12}\n",
        "total", "used", "free", "shared", "buff/cache", "available"
    );
    let row = |name: &str, values: &[u64]| {
        let values: String = values
            .iter()
            .map(|&v| format!("{:>12}", short(v)))
            .collect();
        format!("{name:<8}{values}\n")
    };
    out.push_str(&row(
        "Mem:",
        &[total, used, free, kib("Shmem"), cache, kib("MemAvailable")],
    ));
    let (total, free) = (kib("SwapTotal"), kib("SwapFree"));
    out.push_str(&row("Swap:", &[total, total.saturating_sub(free), free]));
    out.into_bytes()
}

/// A file's line of `ls -l`; `None` for a file that is not there, and where files have no owners.
#[cfg(unix)]
pub(crate) fn listed(p: &mut Process, name: &[u8]) -> Option<Vec<u8>> {
    use std::os::unix::fs::MetadataExt;
    /// Half of a year's seconds: an older date is given with its year.
    const RECENT: i64 = 31_556_952 / 2;
    let m = std::fs::symlink_metadata(path_of(name)).ok()?;
    let letter = |k: u32| {
        if m.mode() >> k & 1 == 1 {
            ['x', 'w', 'r'][k as usize % 3]
        } else {
            '-'
        }
    };
    let mode: String = (0..9).rev().map(letter).collect();
    let named = |table: &str, id: u32| {
        let text = String::from_utf8_lossy(&file(table)).into_owned();
        let found = text.lines().find_map(|l| {
            let mut parts = l.split(':');
            let name = parts.next()?.to_owned();
            (parts.nth(1)?.parse() == Ok(id)).then_some(name)
        });
        found.unwrap_or_else(|| id.to_string())
    };
    let (at, now) = (m.mtime(), p.now());
    let day = p.local_c_string(at)?;
    let time = p.localtime(at)?;
    let recent = at <= now && at > now - RECENT;
    let clock = if recent {
        format!("{:02}:{:02}", time.hour, time.min)
    } else {
        format!(" {}", i64::from(time.year) + 1900)
    };
    let kind = if m.is_dir() { 'd' } else { '-' };
    let (owner, group) = (named("/etc/passwd", m.uid()), named("/etc/group", m.gid()));
    Some(text![
        format!("{kind}{mode} {} {owner} {group} {} ", m.nlink(), m.size()),
        day.get(4..10)?,
        format!(" {clock} "),
        name
    ])
}

#[cfg(not(unix))]
pub(crate) fn listed(_: &mut Process, _: &[u8]) -> Option<Vec<u8>> {
    None
}

/// Whether a name says its whole way from the top.
pub(crate) fn whole(name: &[u8]) -> bool {
    name.first() == Some(&b'/') || path_of(name).is_absolute()
}

/// The real name of a folder, every link followed; as it was given when it is not there.
pub(crate) fn real(folder: &[u8]) -> Vec<u8> {
    let Ok(real) = std::fs::canonicalize(path_of(folder)) else {
        return folder.to_vec();
    };
    let real = os_bytes(real.as_os_str());
    // (Windows gives a name that begins with `\\?\`)
    let drive = |r: &&[u8]| r.get(1) == Some(&b':');
    let short = real.strip_prefix(br"\\?\").filter(drive);
    short.map_or_else(|| real.clone(), <[u8]>::to_vec)
}

/// `basename`: a name's last part.
pub(crate) fn last_part(name: &[u8]) -> &[u8] {
    let Some(end) = name.iter().rposition(|&c| !is_separator(c)) else {
        return &name[..name.len().min(1)];
    };
    let name = &name[..=end];
    last_separator(name).map_or(name, |k| &name[k + 1..])
}

/// `getfullpath` of a name: the real name of its folder (every link followed), then its own last part.
pub(crate) fn physical(name: &[u8]) -> Vec<u8> {
    let end = name
        .iter()
        .rposition(|&c| !is_separator(c))
        .map_or(0, |k| k + 1);
    let (name, at) = (&name[..end], last_separator(&name[..end]));
    let (folder, last) = at.map_or((&b"."[..], name), |k| (&name[..k.max(1)], &name[k + 1..]));
    if path_of(folder).exists() {
        text![real(folder), b"/", last]
    } else {
        name.to_vec()
    }
}

/// When a file was changed last.
pub(crate) fn age(name: &[u8]) -> Option<SystemTime> {
    std::fs::metadata(path_of(name))
        .and_then(|m| m.modified())
        .ok()
}

/// `UpdateNeeded`: whether a file must be made (again): it, or one of those it is made from, is not there, or one of those is newer.
pub(crate) fn outdated(target: &[u8], sources: &[Vec<u8>]) -> bool {
    let Some(made) = age(target) else {
        return true;
    };
    sources
        .iter()
        .any(|s| age(s).is_none_or(|changed| changed > made))
}

/// Seconds as hours with three decimals.
pub(crate) fn hours(seconds: i64) -> String {
    let thousandths = (seconds.max(0) * 1000 + 1800) / 3600;
    format!("{}.{:03}", thousandths / 1000, thousandths % 1000)
}

/// `fs_time` around a step: the clock at its start.
pub(crate) struct Clocked {
    who: Vec<u8>,
    first: Vec<u8>,
    begun: Instant,
    loads: bool,
}

impl Clocked {
    /// Starts; `None` where the script's steps run without it: `FS_TIME_ALLOW=0`, and on other systems than Linux.
    pub fn start(p: &mut Process, argv: &[Vec<u8>]) -> Option<Clocked> {
        if p.env.get("FS_TIME_ALLOW") == Some(b"0") || !cfg!(target_os = "linux") {
            return None;
        }
        let name = argv.first().cloned().unwrap_or_default();
        Some(Clocked {
            who: text![name, format!(" N {} ", argv.len().saturating_sub(1))],
            first: stamp(p).into_bytes(),
            begun: Instant::now(),
            loads: p.env.get("FSTIME_LOAD") != Some(b"0"),
        })
    }

    /// Its lines at the end: how the program ended when it failed, then the time, the memory and the machine's load.
    pub fn stop(self, p: &mut Process, ended: &Ended) -> Vec<u8> {
        let failed = match (ended.signal, ended.status) {
            (Some(n), _) => format!("Command terminated by signal {n}\n"),
            (None, 0) => String::new(),
            (None, n) => format!("Command exited with non-zero status {n}\n"),
        };
        let elapsed = self.begun.elapsed().as_secs_f64();
        let u = &ended.used;
        let share = if elapsed > 0.0 {
            ((u.user + u.system) * 100.0 / elapsed) as i64
        } else {
            0
        };
        let elapsed = (elapsed * 100.0).floor() / 100.0;
        let [major, minor, read, written, taken, willing] = u.counts;
        let used = format!(
            "e {elapsed:.2} S {:.2} U {:.2} P {share}% M {} F {major} R {minor} W 0 c {taken} w {willing} I {read} O {written} ",
            u.system, u.user, u.memory
        );
        let mut out = text![failed, b"@#@FSTIME  ", self.first, b" ", self.who, used];
        if self.loads {
            let loads = loads();
            out.extend(text![
                b"L ",
                loads,
                b"\n@#@FSLOADPOST ",
                stamp(p),
                b" ",
                self.who,
                loads
            ]);
        }
        out.push(b'\n');
        out
    }
}

/// `date '+%Y:%m:%d:%H:%M:%S'`.
fn stamp(p: &mut Process) -> String {
    let now = p.now();
    let Some(t) = p.localtime(now) else {
        return String::new();
    };
    let (year, month) = (i64::from(t.year) + 1900, t.mon + 1);
    format!(
        "{year}:{month:02}:{:02}:{:02}:{:02}:{:02}",
        t.mday, t.hour, t.min, t.sec
    )
}

/// The machine's load over 1, 5 and 15 minutes.
fn loads() -> Vec<u8> {
    let text = file("/proc/loadavg");
    let words = text.split(u8::is_ascii_whitespace).take(3);
    words.collect::<Vec<_>>().join(&b' ')
}
