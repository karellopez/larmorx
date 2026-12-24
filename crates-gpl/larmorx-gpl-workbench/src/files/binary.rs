// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2014 Washington University School of Medicine (Connectome Workbench 2.2.1,
// GPL-2.0-or-later). Translated to Rust for larmorx-gpl, 2026: Copyright 2026 Karel Lopez Vilaret.
//! Binary files, compressed when their name ends in `.gz` (`CaretBinaryFile`).

use std::fs::{self, File};
use std::io::{self, Read, Seek, SeekFrom};
use std::path::Path;

use larmorx_io::znz::{GzFile, Whence};

use crate::Error;
use crate::log::Events;

enum Source {
    Plain(File),
    Compressed(Box<GzFile>),
}

/// A file being read.
pub struct BinaryFile {
    name: String,
    source: Source,
}

/// The largest read zlib is asked for at once.
const CHUNK: usize = 1 << 26;

impl BinaryFile {
    /// Opens a file to read it. zlib passes one through that is not compressed.
    pub fn open(dir: &Path, name: &str) -> Result<BinaryFile, Error> {
        let path = dir.join(name);
        let compressed = name.ends_with(".gz");
        let source = if compressed {
            GzFile::open(path.to_string_lossy().as_bytes(), b"rb")
                .map(|f| Source::Compressed(Box::new(f)))
        } else if path.is_dir() {
            None
        } else {
            File::open(&path).ok().map(Source::Plain)
        };
        let Some(source) = source else {
            let what = if compressed {
                "compressed file"
            } else {
                "file"
            };
            let why = if name.is_empty() || fs::metadata(&path).is_err() {
                ", file does not exist, or folder permissions prevent seeing it"
            } else {
                ""
            };
            return Err(Error::new(format!("failed to open {what} '{name}'{why}")));
        };
        Ok(BinaryFile {
            name: name.to_owned(),
            source,
        })
    }

    /// The file's name, as it was given.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The file's size, unless it is compressed.
    pub fn size(&self) -> Option<u64> {
        match &self.source {
            Source::Plain(f) => f.metadata().ok().map(|m| m.len()),
            Source::Compressed(_) => None,
        }
    }

    /// Fills `into`, or says why it cannot.
    pub fn read(&mut self, into: &mut [u8]) -> Result<(), Error> {
        let name = &self.name;
        let mut done = 0;
        match &mut self.source {
            Source::Plain(f) => {
                while done < into.len() {
                    match f.read(&mut into[done..]) {
                        Ok(0) => {
                            return Err(Error::new(format!("premature end of file in '{name}'")));
                        }
                        Ok(n) => done += n,
                        Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                        Err(_) => {
                            return Err(Error::new(format!("error while reading file '{name}'")));
                        }
                    }
                }
            }
            Source::Compressed(z) => {
                while done < into.len() {
                    let end = into.len().min(done + CHUNK);
                    let n = z.gzread(&mut into[done..end]);
                    if n < 1 {
                        return Err(Error::new(if n < 0 {
                            format!("error while reading compressed file '{name}'")
                        } else {
                            format!("premature end of file in compressed file '{name}'")
                        }));
                    }
                    done += n as usize;
                }
            }
        }
        Ok(())
    }

    /// Goes to a place counted from the file's beginning.
    pub(crate) fn seek(&mut self, to: i64) -> Result<(), Error> {
        let name = &self.name;
        match &mut self.source {
            Source::Plain(f) => {
                let to = u64::try_from(to).unwrap_or(u64::MAX);
                match f.seek(SeekFrom::Start(to)) {
                    Ok(_) => Ok(()),
                    Err(_) => Err(Error::new(format!("seek failed in file '{name}'"))),
                }
            }
            Source::Compressed(z) => {
                if z.gztell() == to || z.gzseek(to, Whence::Set) == to {
                    Ok(())
                } else {
                    Err(Error::new(format!(
                        "seek failed in compressed file '{name}'"
                    )))
                }
            }
        }
    }

    /// Closes the file. zlib says here that a compressed file ends before its data do; Workbench
    /// reports it and goes on with what it read.
    pub fn close(self, events: &mut Events) {
        if let Source::Compressed(z) = self.source
            && z.gzclose() != 0
        {
            events.severe(
                format!("error closing compressed file '{}'", self.name),
                "virtual caret::ZFileImpl::~ZFileImpl()",
                "CaretBinaryFile.cxx:279",
            );
        }
    }
}
