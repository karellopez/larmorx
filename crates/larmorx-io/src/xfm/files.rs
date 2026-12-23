// SPDX-License-Identifier: Apache-2.0 AND LicenseRef-MNI
//! volume_io's file helpers for the `.xfm` reader and writer (`Prog_utils/files.c`,
//! `Prog_utils/string.c`): `~` and `$VAR` expansion, the default suffix, compressed inputs.
//!
//! File names are bytes, as in C (on Unix exactly; elsewhere through UTF-8). On Windows a backslash
//! separates directories (volume_io's escape would drop it: FS-79). volume_io decompresses
//! a compressed input with `gunzip -c` (then `bunzip2 -c`) through the shell into a temporary file;
//! larmorx decompresses gzip and bzip2 data in memory ([`super::defects::SHELL_DECOMPRESSION`]);
//! the older `compress` (`.Z`) and `pack` (`.z`) formats `gunzip` also reads are not decoded (their
//! files fail as an undecodable file does).

use std::io::Read;
use std::path::PathBuf;

use larmorx_core::cfmt::Streams;
use larmorx_core::defects::{self as d, Notices};

use super::Dialect;

/// volume_io's compressed endings, in its order.
const COMPRESSED_ENDINGS: [&[u8]; 3] = [b".z", b".Z", b".gz"];

/// Linux's `EISDIR`.
const EISDIR: i32 = 21;

/// A file name's bytes as a path.
pub(crate) fn to_path(name: &[u8]) -> PathBuf {
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;
        PathBuf::from(std::ffi::OsStr::from_bytes(name))
    }
    #[cfg(not(unix))]
    {
        PathBuf::from(String::from_utf8_lossy(name).into_owned())
    }
}

fn os_bytes(s: &std::ffi::OsStr) -> Vec<u8> {
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;
        s.as_bytes().to_vec()
    }
    #[cfg(not(unix))]
    {
        s.to_string_lossy().into_owned().into_bytes()
    }
}

/// C's `getenv`: the first entry of the environment that starts with `name=`; an empty name has
/// none.
pub(crate) fn getenv(name: &[u8]) -> Option<Vec<u8>> {
    if name.is_empty() {
        return None;
    }
    for (k, v) in std::env::vars_os() {
        let mut entry = os_bytes(&k);
        entry.push(b'=');
        entry.extend_from_slice(&os_bytes(&v));
        if entry.len() > name.len() && entry.starts_with(name) && entry[name.len()] == b'=' {
            return Some(entry[name.len() + 1..].to_vec());
        }
    }
    None
}

/// `get_user_home_directory`: `getpwnam(user)->pw_dir`, from the password file (`/etc/passwd`;
/// accounts known only to other name services are not found).
pub(crate) fn user_home_directory(user: &[u8]) -> Option<Vec<u8>> {
    let text = std::fs::read("/etc/passwd").ok()?;
    for line in text.split(|&c| c == b'\n') {
        let fields: Vec<&[u8]> = line.split(|&c| c == b':').collect();
        if fields.len() >= 7 && fields[0] == user {
            return Some(fields[5].to_vec());
        }
    }
    None
}

/// `expand_filename`: a `~` at the start (the home directory, or `~user`'s) and every `$NAME`
/// (the variable's value) unless escaped by a backslash; the name runs to the next `/`, `.` or the
/// end; an unknown name is copied as written; a backslash escapes the next character and is
/// dropped.
pub fn expand_filename(filename: &[u8]) -> Vec<u8> {
    expand_filename_in(filename, &super::Mni, &mut Notices::default())
}

/// [`expand_filename`] with a dialect's home directories; volume_io crashes on an expansion to
/// nothing at the start of the name (FS-75), which larmorx expands to nothing. On Windows a
/// backslash is a directory separator, not volume_io's escape (FS-79, without a notice; `reproduce` keeps the
/// escape, with one).
pub fn expand_filename_in(
    filename: &[u8],
    dialect: &dyn Dialect,
    notices: &mut Notices,
) -> Vec<u8> {
    expand_with(filename, dialect, notices, cfg!(windows))
}

/// Whether a name's backslashes are directory separators: on Windows, in the corrected mode
/// (FS-79); volume_io (and `reproduce`) takes them as escapes everywhere.
pub(crate) fn backslash_separates(windows: bool, notices: &Notices) -> bool {
    windows && notices.fix()
}

/// A directory separator of a name: `/`, and on Windows `\\` ([`backslash_separates`]).
pub(crate) fn is_separator(c: u8, backslash: bool) -> bool {
    c == b'/' || (backslash && c == b'\\')
}

/// [`expand_filename_in`] as on Windows (`windows`) or elsewhere.
pub(crate) fn expand_with(
    filename: &[u8],
    dialect: &dyn Dialect,
    notices: &mut Notices,
    windows: bool,
) -> Vec<u8> {
    // C's string ends at its first NUL.
    let filename = &filename[..filename
        .iter()
        .position(|&b| b == 0)
        .unwrap_or(filename.len())];
    let len = filename.len();
    let backslash = backslash_separates(windows, notices);
    // a Windows path's own separators, read as such, are nothing to tell the user about (the maintainers' decision of
    // 2026-12-23); that they are dropped is
    if windows && !backslash && filename.contains(&b'\\') {
        notices.add(
            &d::FS_79,
            "a backslash of a Windows file name dropped as an escape, as volume_io does",
        );
    }
    let at = |i: usize| if i < len { filename[i] } else { 0 };
    let mut out = Vec::with_capacity(len);
    let mut prev_was_backslash = false;
    let mut i = 0;
    while i < len {
        let c = filename[i];
        if !prev_was_backslash && ((i == 0 && c == b'~') || c == b'$') {
            let tilde = c == b'~';
            let mut j = i + 1;
            while !is_separator(at(j), backslash) && at(j) != b'.' && at(j) != 0 {
                j += 1;
            }
            let env = &filename[i + 1..j];
            let value = if tilde {
                if env.is_empty() {
                    getenv(b"HOME")
                } else {
                    dialect.user_home_directory(env)
                }
            } else {
                getenv(env)
            };
            match value {
                Some(v) => {
                    let end = v.iter().position(|&b| b == 0).unwrap_or(v.len());
                    if end == 0 && out.is_empty() {
                        notices.add(
                            &d::FS_75,
                            format!(
                                "{} expanded to nothing at the start of a file name (volume_io crashes)",
                                lossy(&filename[i..j])
                            ),
                        );
                    }
                    out.extend_from_slice(&v[..end]);
                    i = j;
                }
                None => {
                    out.push(c);
                    i += 1;
                }
            }
            prev_was_backslash = false;
        } else {
            if c != b'\\' || prev_was_backslash || backslash {
                out.push(c);
                prev_was_backslash = false;
            } else {
                prev_was_backslash = true;
            }
            i += 1;
        }
    }
    out
}

/// The context the helpers expand names in: a dialect, the notices and whether names follow
/// Windows' conventions (FS-79).
pub(crate) struct Ctx<'a> {
    pub dialect: &'a dyn Dialect,
    pub notices: &'a mut Notices,
    pub windows: bool,
}

impl<'a> Ctx<'a> {
    /// The context on this platform.
    pub(crate) fn new(dialect: &'a dyn Dialect, notices: &'a mut Notices) -> Ctx<'a> {
        Ctx {
            dialect,
            notices,
            windows: cfg!(windows),
        }
    }

    pub(crate) fn expand(&mut self, filename: &[u8]) -> Vec<u8> {
        expand_with(filename, self.dialect, self.notices, self.windows)
    }

    /// Whether `c` separates directories in this context's names.
    pub(crate) fn separator(&self, c: u8) -> bool {
        is_separator(c, backslash_separates(self.windows, self.notices))
    }

    /// Whether an expanded name is absolute: it starts with `/` (on Windows also with `\\` or a
    /// drive letter and `:`).
    pub(crate) fn is_absolute(&self, name: &[u8]) -> bool {
        let win = backslash_separates(self.windows, self.notices);
        match name {
            [b'/', ..] => true,
            [b'\\', ..] => win,
            [l, b':', ..] => win && l.is_ascii_alphabetic(),
            _ => false,
        }
    }

    /// `file_exists`.
    pub(crate) fn file_exists(&mut self, filename: &[u8]) -> bool {
        self.file_exists_errno(filename, &mut None)
    }

    /// `file_exists`, with the C library's `errno` as its `fopen` leaves it: a failed open sets
    /// `errno` to its code (Linux's on every platform), a successful one leaves it.
    pub(crate) fn file_exists_errno(&mut self, filename: &[u8], errno: &mut Option<i32>) -> bool {
        // fopen(name, "r"): Unix opens a folder (its reads fail), Windows refuses it; Linux's
        // answer on every platform
        let p = to_path(&self.expand(filename));
        match std::fs::File::open(&p) {
            Ok(_) => true,
            Err(_) if !cfg!(unix) && p.is_dir() => true,
            Err(e) => {
                *errno = Some(errno_of(&e));
                false
            }
        }
    }

    /// `remove_directories_from_filename`.
    pub(crate) fn remove_directories(&mut self, filename: &[u8]) -> Vec<u8> {
        let e = self.expand(filename);
        match e.iter().rposition(|&c| self.separator(c)) {
            Some(p) => e[p + 1..].to_vec(),
            None => e,
        }
    }

    /// `has_no_extension`: no `.` in the file's own name.
    pub(crate) fn has_no_extension(&mut self, filename: &[u8]) -> bool {
        !self.remove_directories(filename).contains(&b'.')
    }

    /// `extract_directory`.
    pub(crate) fn extract_directory(&mut self, filename: &[u8]) -> Vec<u8> {
        let e = self.expand(filename);
        match e.iter().rposition(|&c| self.separator(c)) {
            Some(p) => e[..=p].to_vec(),
            None => b".".to_vec(),
        }
    }

    /// `file_exists_as_compressed`: the first of `name.z`, `name.Z`, `name.gz` that exists.
    pub(crate) fn file_exists_as_compressed(&mut self, expanded: &[u8]) -> Option<Vec<u8>> {
        let e = self.expand(expanded);
        for ending in COMPRESSED_ENDINGS {
            let mut c = e.clone();
            c.extend_from_slice(ending);
            if self.file_exists(&c) {
                return Some(c);
            }
        }
        None
    }
}

/// `file_exists`: `fopen(expanded, "r")` succeeds.
pub fn file_exists(filename: &[u8]) -> bool {
    let mut n = Notices::default();
    Ctx::new(&super::Mni, &mut n).file_exists(filename)
}

/// `remove_directories_from_filename`: what follows the expanded name's last `/`.
pub fn remove_directories_from_filename(filename: &[u8]) -> Vec<u8> {
    let mut n = Notices::default();
    Ctx::new(&super::Mni, &mut n).remove_directories(filename)
}

/// `extract_directory`: the expanded name up to and including its last `/`, or `.`.
pub fn extract_directory(filename: &[u8]) -> Vec<u8> {
    let mut n = Notices::default();
    Ctx::new(&super::Mni, &mut n).extract_directory(filename)
}

fn ends_in(s: &[u8], ending: &[u8]) -> bool {
    s.len() >= ending.len() && &s[s.len() - ending.len()..] == ending
}

/// glibc's `strerror` text for an error number (the messages file operations give).
pub(crate) fn strerror(errno: i32) -> String {
    let s = match errno {
        1 => "Operation not permitted",
        2 => "No such file or directory",
        4 => "Interrupted system call",
        5 => "Input/output error",
        6 => "No such device or address",
        9 => "Bad file descriptor",
        11 => "Resource temporarily unavailable",
        12 => "Cannot allocate memory",
        13 => "Permission denied",
        14 => "Bad address",
        16 => "Device or resource busy",
        17 => "File exists",
        19 => "No such device",
        20 => "Not a directory",
        21 => "Is a directory",
        22 => "Invalid argument",
        23 => "Too many open files in system",
        24 => "Too many open files",
        26 => "Text file busy",
        27 => "File too large",
        28 => "No space left on device",
        30 => "Read-only file system",
        36 => "File name too long",
        40 => "Too many levels of symbolic links",
        75 => "Value too large for defined data type",
        95 => "Operation not supported",
        122 => "Disk quota exceeded",
        _ => return format!("Unknown error {errno}"),
    };
    s.to_string()
}

/// The C error number of an I/O error (Unix: the error itself; elsewhere: by its kind).
pub(crate) fn errno_of(e: &std::io::Error) -> i32 {
    #[cfg(unix)]
    if let Some(n) = e.raw_os_error() {
        return n;
    }
    use std::io::ErrorKind as K;
    match e.kind() {
        K::NotFound => 2,
        K::PermissionDenied => 13,
        K::AlreadyExists => 17,
        K::InvalidInput => 22,
        K::IsADirectory => 21,
        K::NotADirectory => 20,
        K::ReadOnlyFilesystem => 30,
        _ => 5,
    }
}

/// `print_system_error`.
pub(crate) fn print_system_error(
    e: &std::io::Error,
    dialect: &dyn Dialect,
    streams: &mut dyn Streams,
) {
    dialect.print_error(
        &format!("\nSystem message: {}\n", strerror(errno_of(e))),
        streams,
    );
}

/// The characters a POSIX shell splits a word at or interprets (in `gunzip -c <name> > <tmp>`).
const SHELL_SPECIAL: &[u8] = b" \t\n\"'`$\\;&|<>()*?[]#~={}!^%";

/// What [`open_file`] opens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IoType {
    Read,
    Write,
    Append,
}

/// An open file: the bytes of a file opened for reading (read whole: what C's stream gives before
/// an error or the end), or a file opened for writing.
#[derive(Debug)]
pub enum OpenFile {
    Read(Vec<u8>),
    Write(std::fs::File),
}

pub(crate) fn lossy(b: &[u8]) -> std::borrow::Cow<'_, str> {
    String::from_utf8_lossy(b)
}

/// Decompresses gzip (members one after another) and bzip2 data as `gunzip -c`, then
/// `bunzip2 -c`, would; `None` where both fail. Bytes after gzip data make gzip exit with its
/// warning status ("trailing garbage ignored"), which volume_io counts as a failure.
fn decompress(data: &[u8]) -> Option<Vec<u8>> {
    if data.len() >= 2 && data[0] == 0x1f && data[1] == 0x8b {
        return gunzip(data);
    }
    if data.len() >= 3 && &data[..3] == b"BZh" {
        let mut out = Vec::new();
        let mut d = bzip2::read::MultiBzDecoder::new(data);
        return d.read_to_end(&mut out).ok().map(|_| out);
    }
    None
}

fn gunzip(mut data: &[u8]) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    while !data.is_empty() {
        if data.len() < 2 || data[0] != 0x1f || data[1] != 0x8b {
            return None;
        }
        let mut d = flate2::bufread::GzDecoder::new(data);
        d.read_to_end(&mut out).ok()?;
        data = d.into_inner();
    }
    Some(out)
}

/// `open_file`: `~` and `$` expanded; for reading, a name ending in `.z`, `.Z` or `.gz`, or a
/// missing name whose compressed form exists, is decompressed. Failures print volume_io's
/// messages.
pub fn open_file(
    filename: &[u8],
    io: IoType,
    dialect: &dyn Dialect,
    streams: &mut dyn Streams,
    notices: &mut Notices,
) -> Result<OpenFile, ()> {
    open_file_errno(filename, io, dialect, streams, notices, &mut None)
}

/// [`open_file`], with the C library's `errno` as its own calls leave it (`None`: unchanged):
/// each failed `fopen` (the existence checks', the open's) sets it to its code, Linux's on every
/// platform; a read that fails sets it to the read's code (a folder opened for reading:
/// `EISDIR`, on every platform). The decompression's shell commands are not modelled.
pub fn open_file_errno(
    filename: &[u8],
    io: IoType,
    dialect: &dyn Dialect,
    streams: &mut dyn Streams,
    notices: &mut Notices,
    errno: &mut Option<i32>,
) -> Result<OpenFile, ()> {
    let mut ctx = Ctx::new(dialect, notices);
    let mut expanded = ctx.expand(filename);
    let mut gzipped = false;
    if io == IoType::Read {
        gzipped = COMPRESSED_ENDINGS.iter().any(|e| ends_in(&expanded, e));
        if !gzipped && !ctx.file_exists_errno(&expanded, errno) {
            // file_exists_as_compressed: one existence check per ending, in order
            let mut found = None;
            let e = ctx.expand(&expanded);
            for ending in COMPRESSED_ENDINGS {
                let mut c = e.clone();
                c.extend_from_slice(ending);
                if ctx.file_exists_errno(&c, errno) {
                    found = Some(c);
                    break;
                }
            }
            if let Some(c) = found {
                expanded = c;
                gzipped = true;
            }
        }
    }
    if gzipped && expanded.iter().any(|c| SHELL_SPECIAL.contains(c)) {
        notices.add(
            &d::FS_71,
            format!(
                "{} decompressed in memory (volume_io passes the name to the shell unquoted)",
                lossy(&expanded)
            ),
        );
    }
    let path = to_path(&expanded);
    match io {
        IoType::Read => {
            let mut file = match std::fs::File::open(&path) {
                Ok(f) => f,
                // a folder: Linux's fopen opens it and its first read fails (EISDIR); Windows
                // refuses the open, answered as on Linux
                Err(_) if !gzipped && !cfg!(unix) && path.is_dir() => {
                    *errno = Some(EISDIR);
                    return Ok(OpenFile::Read(Vec::new()));
                }
                Err(e) if !gzipped => {
                    *errno = Some(errno_of(&e));
                    dialect.print_error(
                        &format!("Error:  could not open file \"{}\".  ", lossy(&expanded)),
                        streams,
                    );
                    print_system_error(&e, dialect, streams);
                    return Err(());
                }
                Err(_) => {
                    uncompress_failed(&expanded, dialect, streams);
                    return Err(());
                }
            };
            let mut data = Vec::new();
            // A read error ends the stream where it happens, as fgetc's end of file would.
            if let Err(e) = file.read_to_end(&mut data) {
                *errno = Some(errno_of(&e));
            }
            if !gzipped {
                return Ok(OpenFile::Read(data));
            }
            match decompress(&data) {
                Some(d) => Ok(OpenFile::Read(d)),
                None => {
                    uncompress_failed(&expanded, dialect, streams);
                    Err(())
                }
            }
        }
        IoType::Write | IoType::Append => {
            let mut o = std::fs::OpenOptions::new();
            if io == IoType::Write {
                o.write(true).create(true).truncate(true);
            } else {
                o.append(true).create(true);
            }
            match o.open(&path) {
                Ok(f) => Ok(OpenFile::Write(f)),
                Err(e) => {
                    *errno = Some(errno_of(&e));
                    dialect.print_error(
                        &format!("Error:  could not open file \"{}\".  ", lossy(&expanded)),
                        streams,
                    );
                    print_system_error(&e, dialect, streams);
                    Err(())
                }
            }
        }
    }
}

fn uncompress_failed(expanded: &[u8], dialect: &dyn Dialect, streams: &mut dyn Streams) {
    dialect.print_error(
        &format!(
            "Error uncompressing {} into {} using gunzip and bunzip2\n",
            lossy(expanded),
            lossy(&dialect.temporary_name())
        ),
        streams,
    );
}

/// `open_file_with_default_suffix`: for reading, a name without an extension that does not exist
/// is tried with `.<suffix>` added; for writing, a name without an extension gets it.
pub fn open_file_with_default_suffix(
    filename: &[u8],
    default_suffix: &[u8],
    io: IoType,
    dialect: &dyn Dialect,
    streams: &mut dyn Streams,
    notices: &mut Notices,
) -> Result<OpenFile, ()> {
    open_file_with_default_suffix_errno(
        filename,
        default_suffix,
        io,
        dialect,
        streams,
        notices,
        &mut None,
    )
}

/// [`open_file_with_default_suffix`], with `errno` as [`open_file_errno`] keeps it (the default
/// suffix's existence checks included).
pub fn open_file_with_default_suffix_errno(
    filename: &[u8],
    default_suffix: &[u8],
    io: IoType,
    dialect: &dyn Dialect,
    streams: &mut dyn Streams,
    notices: &mut Notices,
    errno: &mut Option<i32>,
) -> Result<OpenFile, ()> {
    let mut ctx = Ctx::new(dialect, &mut *notices);
    let expanded = ctx.expand(filename);
    let with_suffix = || {
        let mut u = expanded.clone();
        u.push(b'.');
        u.extend_from_slice(default_suffix);
        u
    };
    let used = if io == IoType::Read {
        let mut used = expanded.clone();
        if !ctx.file_exists_errno(&expanded, errno) && ctx.has_no_extension(&expanded) {
            let u = with_suffix();
            if ctx.file_exists_errno(&u, errno) {
                used = u;
            }
        }
        used
    } else if ctx.has_no_extension(&expanded) {
        with_suffix()
    } else {
        expanded.clone()
    };
    open_file_errno(&used, io, dialect, streams, notices, errno)
}
