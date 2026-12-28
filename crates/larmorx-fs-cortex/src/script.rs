// SPDX-License-Identifier: Apache-2.0
//! What FreeSurfer's scripts do beside the programs they run: words of command lines, folders, the date, the system's line, `ls -l`.

use std::fs::{File, Metadata, OpenOptions};
use std::io::Write;
use std::time::UNIX_EPOCH;

use larmorx_core::defects::FS_2023;
use larmorx_fs_core::clib::strerror;
use larmorx_fs_core::files::{file_exists, is_separator, last_separator, path_of};
use larmorx_fs_core::io::errno_of;
use larmorx_fs_core::system;
use larmorx_fs_core::{Process, Stop};

/// The words of a command line.
pub(crate) fn words(texts: &[&str]) -> Vec<Vec<u8>> {
    texts.iter().map(|t| t.as_bytes().to_vec()).collect()
}

/// An option and its value.
pub(crate) fn with(args: &mut Vec<Vec<u8>>, option: &str, value: &[u8]) {
    args.push(option.as_bytes().to_vec());
    args.push(value.to_vec());
}

pub(crate) fn also(args: &mut Vec<Vec<u8>>, option: &str, when: bool) {
    if when {
        args.push(option.as_bytes().to_vec());
    }
}

/// `dirname`: the folder without the separators at its end.
pub(crate) fn folder_of(name: &[u8]) -> Vec<u8> {
    let name = bare(name);
    match last_separator(name) {
        Some(k) => bare(&name[..=k]).to_vec(),
        None => b".".to_vec(),
    }
}

/// `basename`.
pub(crate) fn last_of(name: &[u8]) -> &[u8] {
    let name = bare(name);
    match last_separator(name) {
        Some(k) if k + 1 < name.len() => &name[k + 1..],
        _ => name,
    }
}

/// A name without the separators at its end, but for the root's.
fn bare(mut name: &[u8]) -> &[u8] {
    while name.len() > 1 && last_separator(name) == Some(name.len() - 1) && !drive(name) {
        name = &name[..name.len() - 1];
    }
    name
}

/// Whether a Windows drive's root (`C:\`).
fn drive(name: &[u8]) -> bool {
    cfg!(windows) && name.len() == 3 && name[1] == b':'
}

/// FreeSurfer's folder, which every script of it asks for (FS-2023).
pub(crate) fn installed(p: &mut Process) -> Result<(), Stop> {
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

/// `mkdir -p`: every folder of the name that is not there yet.
pub(crate) fn make_folder(p: &mut Process, name: &[u8]) -> Result<(), Stop> {
    let ends = (1..name.len()).filter(|&k| is_separator(name[k]) && !is_separator(name[k - 1]));
    let folders = ends.chain([name.len()]).map(|k| &name[..k]);
    for (folder, last) in folders.map(|f| (f, f.len() == name.len())) {
        let path = path_of(folder);
        let made = match std::fs::create_dir(&path) {
            Err(_) if path.is_dir() => Ok(()),
            // (a server's name, which is no folder by itself)
            Err(_) if !last && cfg!(windows) && !path.exists() => Ok(()),
            // (a file in a folder's place)
            Err(_) if !last && path.exists() => Err("Not a directory".to_owned()),
            Err(e) => Err(strerror(errno_of(&e))),
            Ok(()) => Ok(()),
        };
        if let Err(why) = made {
            let text: [&[u8]; 5] = [
                b"mkdir: cannot create directory '",
                folder,
                b"': ",
                why.as_bytes(),
                b"\n",
            ];
            p.put_err(&text.concat());
            return Err(Stop::Exit(1));
        }
    }
    Ok(())
}

/// `date`: `Fri Dec 25 03:29:26 CET 2026`.
pub(crate) fn date(p: &mut Process, now: i64) -> Vec<u8> {
    let text = p.local_c_string(now).unwrap_or_default();
    let zone = p.localtime(now).map(|t| t.zone).unwrap_or_default();
    // (the year is the last word)
    let at = text.iter().rposition(|&c| c == b' ').unwrap_or(text.len());
    [&text[..at], b" ", &zone, &text[at..]].concat()
}

/// `uname -a`.
pub(crate) fn uname() -> Vec<u8> {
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

/// A script's log: what the script says goes there beside standard output, a call of `tee -a` each time.
#[derive(Default)]
pub(crate) struct Log {
    file: Option<File>,
    /// Why nothing can be written there, as `tee` says it.
    fault: Option<Vec<u8>>,
}

impl Log {
    pub fn append(name: &[u8]) -> Log {
        let file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(path_of(name));
        match file {
            Ok(f) => Log {
                file: Some(f),
                fault: None,
            },
            Err(e) => Log {
                file: None,
                fault: Some(
                    [
                        b"tee: ",
                        name,
                        b": ",
                        strerror(errno_of(&e)).as_bytes(),
                        b"\n",
                    ]
                    .concat(),
                ),
            },
        }
    }

    /// A call of `tee`: its own error, once.
    pub fn begin(&self, p: &mut Process) {
        if let Some(why) = &self.fault {
            p.put_err(why);
        }
    }

    /// What passes through it.
    pub fn pass(&mut self, p: &mut Process, text: &[u8]) {
        p.put_out(text);
        if let Some(f) = &mut self.file {
            let _ = f.write_all(text);
        }
    }

    /// Whether `tee` ends with an error, and with it the step it stands behind.
    pub fn failed(&self) -> bool {
        self.fault.is_some()
    }
}

/// `ls -l` of a file, in the C locale: `-rw-rw-r-- 1 user user 2583 Dec 27 05:48 <name>`.
pub(crate) fn listed(p: &mut Process, name: &[u8]) -> Vec<u8> {
    let path = path_of(name);
    let about = match std::fs::symlink_metadata(&path) {
        Ok(m) => m,
        Err(e) => {
            let why = strerror(errno_of(&e));
            return [b"ls: cannot access '", name, b"': ", why.as_bytes(), b"\n"].concat();
        }
    };
    let changed = about
        .modified()
        .ok()
        .and_then(|t| match t.duration_since(UNIX_EPOCH) {
            Ok(d) => i64::try_from(d.as_secs()).ok(),
            // (the second before, as the file system counts it)
            Err(e) => {
                let part = i64::from(e.duration().subsec_nanos() > 0);
                i64::try_from(e.duration().as_secs())
                    .ok()
                    .map(|s| -s - part)
            }
        })
        .unwrap_or_default();
    let now = p.now();
    // `Sun Dec 27 05:48:04 2026`: the month and the day, and the time of a file of the last half year or the year of another
    const HALF_A_YEAR: i64 = 31_556_952 / 2;
    let text = p.local_c_string(changed).unwrap_or_default();
    let date = match text.len() {
        24.. if now - HALF_A_YEAR < changed && changed <= now => {
            [&text[4..11], &text[11..16]].concat()
        }
        24.. => [&text[4..11], b" ", &text[20..]].concat(),
        _ => text,
    };
    let (kind, links, [user, group]) = owned(&about);
    let size = about.len();
    let head = format!("{kind} {links} ");
    let middle = format!(" {size} ");
    let mut line = [
        head.as_bytes(),
        &user,
        b" ",
        &group,
        middle.as_bytes(),
        &date,
        b" ",
        name,
    ]
    .concat();
    if about.is_symlink()
        && let Ok(to) = std::fs::read_link(&path)
    {
        line.extend_from_slice(b" -> ");
        line.extend_from_slice(&larmorx_fs_core::env::os_bytes(to.as_os_str()));
    }
    line.push(b'\n');
    line
}

/// A file's kind and rights as `ls -l` writes them, its links, its user and group.
#[cfg(unix)]
fn owned(about: &Metadata) -> (String, u64, [Vec<u8>; 2]) {
    use std::os::unix::fs::MetadataExt;
    let mode = about.mode();
    let kind = match mode & 0o170_000 {
        0o040_000 => 'd',
        0o120_000 => 'l',
        0o140_000 => 's',
        0o060_000 => 'b',
        0o020_000 => 'c',
        0o010_000 => 'p',
        _ => '-',
    };
    let mut text = String::from(kind);
    for (shift, special, runs, not) in [
        (6, 0o4000, 's', 'S'),
        (3, 0o2000, 's', 'S'),
        (0, 0o1000, 't', 'T'),
    ] {
        let bits = mode >> shift;
        text.push(if bits & 4 == 0 { '-' } else { 'r' });
        text.push(if bits & 2 == 0 { '-' } else { 'w' });
        text.push(match (bits & 1 != 0, mode & special != 0) {
            (true, true) => runs,
            (false, true) => not,
            (true, false) => 'x',
            (false, false) => '-',
        });
    }
    // (a line of the system's lists: its name, a word, its number)
    let named = |list: &str, number: u32| {
        let own = number.to_string();
        let lines = std::fs::read(list).unwrap_or_default();
        let name = lines.split(|&c| c == b'\n').find_map(|l| {
            let mut parts = l.split(|&c| c == b':');
            let name = parts.next()?;
            (parts.nth(1)? == own.as_bytes() && !name.is_empty()).then(|| name.to_vec())
        });
        name.unwrap_or(own.into_bytes())
    };
    let who = [
        named("/etc/passwd", about.uid()),
        named("/etc/group", about.gid()),
    ];
    (text, about.nlink(), who)
}

/// The same where a file has no such rights: what every program may do with it, the user of this run.
#[cfg(not(unix))]
fn owned(about: &Metadata) -> (String, u64, [Vec<u8>; 2]) {
    let kind = if about.is_dir() { 'd' } else { '-' };
    let rights = if about.permissions().readonly() {
        "r--"
    } else {
        "rw-"
    };
    let user = system::effective_user().unwrap_or_else(|| b"user".to_vec());
    (
        format!("{kind}{}", rights.repeat(3)),
        1,
        [user.clone(), user],
    )
}
