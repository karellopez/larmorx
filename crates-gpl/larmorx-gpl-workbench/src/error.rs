// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2014 Washington University School of Medicine (Connectome Workbench 2.2.1,
// GPL-2.0-or-later). Translated to Rust for larmorx-gpl, 2026: Copyright 2026 Karel Lopez Vilaret.
//! The errors of a command: the text Workbench prints after `ERROR: ` (`CaretException`).

use std::fmt;

use crate::fileinfo::{file_name, path_name};

/// A command's failure, with Workbench's text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Error(pub String);

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Error {}

/// What Workbench says after `ERROR: ` when a volume does not fit into the memory there is.
const OUT_OF_MEMORY: &str = "std::bad_alloc\n\nOUT OF MEMORY\n\n\
    This means that Workbench is unable to get memory that it needs.\nPossible causes:\n   \
    (1) Your computer lacks sufficient RAM.\n   (2) Swap space is too small (you might increase \
    it).\n   (3) Your computer may be using an non-English character\n       set.  Try switching to \
    the English character set.";

impl Error {
    /// There is not enough memory.
    pub fn out_of_memory() -> Error {
        Error::new(OUT_OF_MEMORY)
    }

    /// An error with this text.
    pub fn new(text: impl Into<String>) -> Error {
        Error(text.into())
    }

    /// An error about a data file (`DataFileException(name, text)`): the file's name and folder on
    /// lines of their own, then the text.
    pub fn data_file(name: &str, text: &str) -> Error {
        let mut s = String::new();
        if !name.is_empty() {
            s.push_str(&format!("NAME OF FILE: {}", file_name(name)));
            let path = path_name(name);
            if !path.is_empty() && path != "." {
                s.push_str(&format!("\nPATH TO FILE: {path}"));
            }
            s.push('\n');
        }
        if !text.is_empty() {
            s.push_str(&format!("   {text}"));
        }
        Error(s)
    }
}
