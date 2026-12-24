// SPDX-License-Identifier: Apache-2.0 AND BSD-3-Clause
//! A file read piece by piece: the header's elements are looked at in order, the voxels never.

use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::Path;

/// The first piece read, and the largest one read ahead.
const FIRST: usize = 64 << 10;
const LARGEST: usize = 1 << 20;

pub(crate) struct Window {
    file: File,
    len: u64,
    start: u64,
    bytes: Vec<u8>,
    ahead: usize,
    /// Where dcm2niix's own piece of the file ends (it reads 1,000,000 bytes at a time).
    pub edge: u64,
    /// Whether a value was asked for that passes that end.
    pub crossed: bool,
    /// Whether a number was misread for the blank before it (DCM-23).
    pub misread: bool,
    /// The first reading error.
    pub error: Option<io::Error>,
}

impl Window {
    pub fn open(path: &Path) -> io::Result<Window> {
        let file = File::open(path)?;
        let len = file.metadata()?.len();
        Ok(Window {
            file,
            len,
            start: 0,
            bytes: Vec::new(),
            ahead: FIRST,
            edge: u64::MAX,
            crossed: false,
            misread: false,
            error: None,
        })
    }

    pub fn len(&self) -> u64 {
        self.len
    }

    /// `n` bytes from `at` on; zeros past the end of the file.
    pub fn at(&mut self, at: u64, n: usize) -> &[u8] {
        if at < self.start || at + n as u64 > self.start + self.bytes.len() as u64 {
            self.load(at, n);
        }
        let from = (at - self.start) as usize;
        &self.bytes[from..from + n]
    }

    /// The bytes of a value of `n` bytes at `at` that the file holds.
    pub fn held(&mut self, at: u64, n: u64) -> usize {
        self.crossed |= at + n > self.edge;
        self.rest(at, n)
    }

    fn rest(&self, at: u64, n: u64) -> usize {
        usize::try_from(self.len.saturating_sub(at).min(n)).unwrap_or(usize::MAX)
    }

    fn load(&mut self, at: u64, n: usize) {
        let want = n.max(self.ahead);
        self.ahead = (self.ahead * 4).min(LARGEST);
        let held = self.rest(at, want as u64);
        self.start = at;
        self.bytes.clear();
        self.bytes.resize(held, 0);
        let read = self
            .file
            .seek(SeekFrom::Start(at))
            .and_then(|_| self.file.read_exact(&mut self.bytes));
        if let Err(e) = read {
            self.error.get_or_insert(e);
        }
        if held < n {
            self.bytes.resize(n, 0);
        }
    }
}

/// The `len` bytes at `at` of a file; `None` where it does not hold them all.
pub(crate) fn held(path: &Path, at: u64, len: usize) -> Option<Vec<u8>> {
    let mut file = File::open(path).ok()?;
    if file.metadata().ok()?.len() < at + len as u64 {
        return None;
    }
    file.seek(SeekFrom::Start(at)).ok()?;
    let mut bytes = vec![0; len];
    file.read_exact(&mut bytes).ok()?;
    Some(bytes)
}
