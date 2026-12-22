// SPDX-License-Identifier: Apache-2.0
//! The file-name helpers (§5) and the file tests (§6). FS-168: `fio_dirname` of one character is
//! `.` in both modes; FS-169: `fio_DirIsWritable` of a name of 2,000 bytes or more uses the whole
//! name in both modes.

use larmorx_core::defects::{FS_168, FS_169};

use super::cstream::CFile;
use crate::files::{is_separator, last_separator, path_of};
use crate::process::Process;

/// The name `fio_DirIsWritable` makes and removes.
pub const JUNK: &[u8] = b".junk.54_-_sdfklj";

/// The longest name FreeSurfer makes there without overflowing its buffer (FS-169).
const NAME_BUFFER: usize = 2000;

/// The name without its trailing slashes.
fn trimmed(name: &[u8]) -> &[u8] {
    let mut n = name.len();
    while n > 0 && is_separator(name[n - 1]) {
        n -= 1;
    }
    &name[..n]
}

impl Process {
    /// `fio_dirname(name)`: trailing slashes removed; empty gives `/`, one character `.` (FS-168),
    /// else everything before the last slash as it is (`/` when that is empty), or `.` without
    /// a slash. `None` gives `None`.
    pub fn fio_dirname(&mut self, name: Option<&[u8]>) -> Option<Vec<u8>> {
        let t = trimmed(name?);
        if t.is_empty() {
            return Some(b"/".to_vec());
        }
        if t.len() == 1 {
            self.note(
                &FS_168,
                "fio_dirname of one character: '.' (FreeSurfer decides it from memory it has just freed)",
            );
            return Some(b".".to_vec());
        }
        match last_separator(t) {
            None => Some(b".".to_vec()),
            Some(0) => Some(b"/".to_vec()),
            Some(i) => Some(t[..i].to_vec()),
        }
    }

    /// `fio_basename(name, ext)`: `ext` removed from the end when the name ends with it and is
    /// longer than it; trailing slashes removed; empty gives `/`, one character itself, else
    /// everything after the last slash. `None` gives `None`.
    pub fn fio_basename(&mut self, name: Option<&[u8]>, ext: Option<&[u8]>) -> Option<Vec<u8>> {
        let mut s = name?;
        if let Some(e) = ext
            && s.len() > e.len()
            && s.ends_with(e)
        {
            s = &s[..s.len() - e.len()];
        }
        let t = trimmed(s);
        if t.is_empty() {
            return Some(b"/".to_vec());
        }
        if t.len() == 1 {
            return Some(t.to_vec());
        }
        match last_separator(t) {
            None => Some(t.to_vec()),
            Some(i) => Some(t[i + 1..].to_vec()),
        }
    }

    /// `fio_extension(name)`: what follows the last `.` (slashes included); `None` without a `.`,
    /// with the `.` last, or for `None`.
    pub fn fio_extension(&mut self, name: Option<&[u8]>) -> Option<Vec<u8>> {
        let s = name?;
        let i = s.iter().rposition(|&b| b == b'.')?;
        if i + 1 == s.len() {
            return None;
        }
        Some(s[i + 1..].to_vec())
    }

    /// `fio_FileExistsReadable(f)`: 1 when the file opens for reading (a directory does), else 0
    /// with `errno` set by the failure.
    pub fn fio_file_exists_readable(&mut self, f: &[u8]) -> i32 {
        match CFile::open(f, b"r") {
            Ok(_) => 1,
            Err(e) => {
                self.errno = e;
                0
            }
        }
    }

    /// `fio_IsDirectory(f)`: 1 when it opens for reading and is a directory, else 0 (`errno` set
    /// when it does not open).
    pub fn fio_is_directory(&mut self, f: &[u8]) -> i32 {
        match CFile::open(f, b"r") {
            Ok(fp) => i32::from(fp.is_dir()),
            Err(e) => {
                self.errno = e;
                0
            }
        }
    }

    /// `fio_DirIsWritable(d, fname)`: `<d>/.junk.54_-_sdfklj` (`fname` 0) or
    /// `<d>.junk.54_-_sdfklj` opened for writing (created, or truncated), closed and removed: 1;
    /// 0 when it cannot be opened (`errno` set; nothing left behind). FS-169 for a name of 2,000
    /// bytes or more: the whole name in both modes.
    pub fn fio_dir_is_writable(&mut self, d: &[u8], fname: i32) -> i32 {
        let mut name = d.to_vec();
        if fname == 0 {
            name.push(b'/');
        }
        name.extend_from_slice(JUNK);
        if name.len() >= NAME_BUFFER {
            self.note(
                &FS_169,
                format!(
                    "fio_DirIsWritable: the whole name of {} bytes used (FreeSurfer's buffer of 2,000 overflows: it aborts)",
                    name.len()
                ),
            );
        }
        match CFile::open(&name, b"w") {
            Ok(fp) => {
                let _ = fp.close();
                let _ = std::fs::remove_file(path_of(&name));
                1
            }
            Err(e) => {
                self.errno = e;
                0
            }
        }
    }
}
