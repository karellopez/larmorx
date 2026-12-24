// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2014 Washington University School of Medicine (Connectome Workbench 2.2.1,
// GPL-2.0-or-later). Translated to Rust for larmorx-gpl, 2026: Copyright 2026 Karel Lopez Vilaret.
//! What Workbench asks of a file's name (`FileInformation` over `QFileInfo`, `DataFile`'s checks).

use std::fs::{self, File, OpenOptions};
use std::path::{Path, PathBuf};

use crate::Error;

/// Whether a character separates folders: `/`, on Windows also `\` (Qt turns it into `/`).
fn is_separator(c: char) -> bool {
    c == '/' || (cfg!(windows) && c == '\\')
}

/// The name without its folder.
pub fn file_name(name: &str) -> &str {
    match name.rfind(is_separator) {
        Some(k) => &name[k + 1..],
        None if drive(name) => &name[2..],
        None => name,
    }
}

/// The folder part of a name, `.` when it has none.
pub fn path_name(name: &str) -> String {
    let clean = |s: &str| {
        if cfg!(windows) {
            s.replace('\\', "/")
        } else {
            s.to_owned()
        }
    };
    match name.rfind(is_separator) {
        Some(0) => "/".to_owned(),
        Some(2) if drive(name) => clean(&name[..3]),
        Some(k) => clean(&name[..k]),
        None if drive(name) => name[..2].to_owned(),
        None => ".".to_owned(),
    }
}

/// Whether a name begins with a Windows drive.
fn drive(name: &str) -> bool {
    cfg!(windows) && name.len() >= 2 && name.as_bytes()[1] == b':' && name.is_char_boundary(2)
}

/// Whether the name is an address Workbench would fetch.
pub fn on_network(name: &str) -> bool {
    name.starts_with("http://") || name.starts_with("https://")
}

/// A name as a path from the call's working folder.
pub fn resolve(dir: &Path, name: &str) -> PathBuf {
    dir.join(name)
}

/// `checkFileReadability`. Workbench also reads `http://` and `https://` addresses; larmorx opens
/// no network connection and says so.
pub fn check_readable(dir: &Path, name: &str) -> Result<PathBuf, Error> {
    if name.is_empty() {
        return Err(Error::new("Name of file for reading is empty."));
    }
    if on_network(name) {
        return Err(Error::data_file(
            name,
            "larmorx does not read files from the network: download it first.",
        ));
    }
    let path = resolve(dir, name);
    let Ok(meta) = fs::metadata(&path) else {
        return Err(Error::data_file(name, "File does not exist."));
    };
    if meta.is_dir() {
        return Err(Error::data_file(
            name,
            "Filename is a directory, not a file.",
        ));
    }
    if File::open(&path).is_err() {
        return Err(Error::data_file(
            name,
            "File is not readable due its permissions.",
        ));
    }
    Ok(path)
}

/// `checkFileWritability`: an existing file must be writable and no folder.
pub fn check_writable(dir: &Path, name: &str) -> Result<PathBuf, Error> {
    if name.is_empty() {
        return Err(Error::new("Name of file for writing is empty."));
    }
    if on_network(name) {
        return Err(Error::data_file(
            name,
            &format!("Unable to open {name} for writing."),
        ));
    }
    let path = resolve(dir, name);
    if let Ok(meta) = fs::metadata(&path) {
        if meta.is_dir() {
            return Err(Error::data_file(
                name,
                "Filename is a directory, not a file.",
            ));
        }
        // opened for appending and closed: nothing is written
        if OpenOptions::new().append(true).open(&path).is_err() {
            return Err(Error::data_file(
                name,
                "File is not writable due its permissions.",
            ));
        }
    }
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names() {
        assert_eq!(
            (file_name("a.gii"), path_name("a.gii")),
            ("a.gii", ".".into())
        );
        assert_eq!((file_name("/a"), path_name("/a")), ("a", "/".into()));
        assert_eq!(
            (file_name("x/y/a"), path_name("x/y/a")),
            ("a", "x/y".into())
        );
        assert_eq!((file_name("x/"), path_name("x/")), ("", "x".into()));
    }
}
