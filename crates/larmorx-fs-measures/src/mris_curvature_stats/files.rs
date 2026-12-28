// SPDX-License-Identifier: Apache-2.0
//! The files of a run (`specs/mris_curvature_stats.md` §6): the table, added to a file or on standard output, and the histograms'.

use std::fs::{File, OpenOptions};
use std::io::Write;

use larmorx_core::defects::FS_1630;
use larmorx_fs_core::files::path_of;
use larmorx_fs_core::io::errno_of;
use larmorx_fs_core::process::codes;
use larmorx_fs_core::{Process, Stop};

use super::PROGRAM;
use super::options::Options;

/// A file with what waits to be written into it.
struct Open {
    what: &'static str,
    file: File,
    text: Vec<u8>,
}

/// The open files.
pub(super) struct Written {
    table: Option<Open>,
    histograms: Vec<Open>,
}

impl Written {
    /// The files made, or none after the message about one that is not; `curvatures`: whether curvature files are to be read.
    pub fn open(
        p: &mut Process,
        o: &Options,
        side: &[u8],
        curvatures: bool,
    ) -> Result<Option<Written>, Stop> {
        let mut out = Written {
            table: None,
            histograms: Vec::new(),
        };
        let Some(stem) = &o.stem else {
            return Ok(Some(out));
        };
        let opened = OpenOptions::new()
            .append(true)
            .create(true)
            .open(path_of(stem));
        match opened {
            Ok(file) => {
                out.table = Some(Open {
                    what: "",
                    file,
                    text: Vec::new(),
                });
            }
            Err(e) => {
                refuse(p, stem, "appending", &e)?;
                return Ok(None);
            }
        }
        if o.bins.is_none() {
            return Ok(Some(out));
        }
        let scaled = o.scale.is_some() || o.low.is_some() && o.high.is_some();
        let mut names = Vec::new();
        if o.normalize {
            names.push("norm");
        }
        if o.own {
            names.extend(["K", "H", "K1", "K2", "S", "C", "BE", "SI", "FI"]);
        }
        if scaled {
            names.push("scaled");
        }
        if curvatures && !o.normalize && !scaled && p.mode().fix() {
            names.push("raw");
        }
        for what in names {
            let name = [
                &stem[..],
                b".",
                side,
                b".",
                &o.surface,
                b".",
                what.as_bytes(),
                b".hist",
            ]
            .concat();
            match File::create(path_of(&name)) {
                Ok(file) => out.histograms.push(Open {
                    what,
                    file,
                    text: Vec::new(),
                }),
                Err(_) if what == "SI" && !o.shape_index => {}
                Err(e) => {
                    refuse(p, &name, "writing", &e)?;
                    return Ok(None);
                }
            }
        }
        Ok(Some(out))
    }

    /// Lines of the table.
    pub fn log(&mut self, p: &mut Process, text: &[u8]) {
        match &mut self.table {
            Some(f) => f.text.extend_from_slice(text),
            None => p.put_out(text),
        }
    }

    /// A map's histogram: into its file; a curvature file's into the last step's (FS-1630).
    pub fn histogram(&mut self, p: &mut Process, map: &str, text: &[u8]) {
        if self.table.is_none() {
            return;
        }
        let to = if map == "raw" {
            if p.mode().reproduce() {
                p.note(&FS_1630, "no file");
                return;
            }
            p.note(&FS_1630, "the last step's file");
            let last = ["norm", "scaled", "raw"];
            last.into_iter()
                .find(|w| self.histograms.iter().any(|h| h.what == *w))
        } else {
            Some(map)
        };
        let file = self.histograms.iter_mut().find(|h| Some(h.what) == to);
        if let Some(h) = file {
            h.text.extend_from_slice(text);
        }
    }

    /// What waits is written, or `lost`; whether all of it was.
    pub fn end(&mut self, _: &mut Process, lost: bool) -> bool {
        let files = self.table.iter_mut().chain(&mut self.histograms);
        let mut done = true;
        for f in files {
            if !lost {
                done &= f.file.write_all(&f.text).is_ok();
            }
        }
        done
    }
}

fn refuse(p: &mut Process, name: &[u8], what: &str, e: &std::io::Error) -> Result<(), Stop> {
    p.errno = errno_of(e);
    let t = [
        PROGRAM,
        b": Could not open file '",
        name,
        b"' for ",
        what.as_bytes(),
        b".\n",
    ]
    .concat();
    p.error_exit(codes::NO_FILE, &t)
}
