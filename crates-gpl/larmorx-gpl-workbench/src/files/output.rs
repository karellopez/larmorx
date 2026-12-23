// SPDX-License-Identifier: GPL-3.0-or-later
// Part of larmorx-gpl (GNU GPL; see crates-gpl/LICENSE). Copyright 2026 Karel Lopez Vilaret.
//! Writing a file whole or not at all: under another name in the same folder, then renamed.

use std::fs::{self, File};
use std::io::{self, BufWriter, Write};
use std::path::Path;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

static COUNTER: AtomicU32 = AtomicU32::new(0);

/// Writes `path` with `write`. A failure leaves an existing file as it was.
pub fn write(path: &Path, write: impl FnOnce(&mut dyn Write) -> io::Result<()>) -> io::Result<()> {
    make(path, |path| {
        let mut out = BufWriter::with_capacity(1 << 16, File::create(path)?);
        write(&mut out)?;
        out.flush()
    })
}

/// [`write()`] for a writer that opens the file itself, by the name it is given.
pub fn make(path: &Path, make: impl FnOnce(&Path) -> io::Result<()>) -> io::Result<()> {
    // something that is no plain file (a pipe, /dev/stdout) is written in place
    if fs::metadata(path).is_ok_and(|m| !m.is_file()) {
        return make(path);
    }
    let folder = path.parent().filter(|p| !p.as_os_str().is_empty());
    let temporary = folder.unwrap_or(Path::new(".")).join(format!(
        ".larmorx-{}-{}.tmp",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::Relaxed)
    ));
    let result = File::create_new(&temporary)
        .map(drop)
        .and_then(|()| make(&temporary))
        .and_then(|()| rename(&temporary, path));
    if result.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    result
}

/// A rename that waits a little for a reader on Windows, where an open file cannot be replaced.
fn rename(from: &Path, to: &Path) -> io::Result<()> {
    let tries = if cfg!(windows) { 20 } else { 1 };
    let mut result = fs::rename(from, to);
    for _ in 1..tries {
        if result.is_ok() {
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
        result = fs::rename(from, to);
    }
    result
}
