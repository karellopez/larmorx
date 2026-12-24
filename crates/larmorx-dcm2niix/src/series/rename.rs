// SPDX-License-Identifier: Apache-2.0 AND BSD-3-Clause
//! `-r`: files copied under names of their own headers, none converted (`searchDirRenameDICOM`,
//! `copyFile`, `nii_dicom_batch.cpp`).

use std::ffi::{OsStr, OsString};
use std::fs::{self, File};
use std::io;
use std::path::Path;

use larmorx_core::defects::{self, Notices};

use super::Options;
use super::folder::{below, hidden, is_dicomdir, read_guarded};
use super::image::shown;
use super::name::file_name;
use super::output::Output;
use super::sidecar::dataset;
use crate::message::{Messages, text};
use crate::{DicomHeader, Kind, Prefs, is_dicom};

/// Why the program stops: a file or a folder it cannot read or write.
pub(super) struct Stopped;

/// The copying of a folder's files.
pub(super) struct Rename<'a> {
    pub options: &'a Options,
    pub parent: &'a [u8],
    pub output: &'a mut dyn Output,
    pub log: &'a mut Messages,
    pub notices: &'a mut Notices,
}

/// What a folder holds: folders first, each kind by name.
struct Entry {
    file: bool,
    name: OsString,
}

/// How a file was copied.
enum Copied {
    Done,
    /// It could not be read, or something of that name is there.
    Left,
}

impl Rename<'_> {
    fn verbose(&self) -> bool {
        self.options.prefs.verbose != 0
    }

    /// Copies the files of `folder` and of those below it down to `depth`; how many.
    pub fn folder(&mut self, folder: &OsStr, depth: u32) -> Result<usize, Stopped> {
        let (entries, n) = self.entries(folder)?;
        if self.verbose() {
            let folder = folder.as_encoded_bytes();
            self.log.out(text!["Found ", n, " items in ", folder, "\n"]);
        }
        let mut copied = 0;
        for Entry { file, name } in entries {
            if hidden(&name) || (file && is_dicomdir(&name)) {
                continue;
            }
            let path = below(folder, &name);
            if !file {
                if depth > 0 {
                    copied += self.folder(&path, depth - 1)?;
                }
            } else if is_dicom(Path::new(&path)) != Kind::No {
                copied += self.file(Path::new(&path))?;
            }
        }
        Ok(copied)
    }

    /// A folder's files and folders, and how many things there are (`.` and `..` count).
    fn entries(&mut self, folder: &OsStr) -> Result<(Vec<Entry>, usize), Stopped> {
        let all = fs::read_dir(folder).and_then(|all| all.collect::<io::Result<Vec<_>>>());
        let Ok(all) = all else {
            return Err(self.unable(folder));
        };
        let n = all.len() + 2;
        let mut out = Vec::new();
        for entry in all {
            let name = entry.file_name();
            match fs::metadata(below(folder, &name)) {
                Ok(kind) if kind.is_dir() || kind.is_file() => out.push(Entry {
                    file: kind.is_file(),
                    name,
                }),
                Ok(_) => {}
                Err(_) => {
                    // A link that leads nowhere ends the original's search.
                    self.notices
                        .add(&defects::DCM_94, "-r and a link that leads nowhere");
                    if self.notices.reproduce() {
                        return Err(self.unable(folder));
                    }
                }
            }
        }
        out.sort_unstable_by(|a, b| (a.file, &a.name).cmp(&(b.file, &b.name)));
        Ok((out, n))
    }

    fn unable(&mut self, folder: &OsStr) -> Stopped {
        let folder = folder.as_encoded_bytes();
        if self.notices.fix() {
            self.log.error(text!["Unable to open ", folder, "\n"]);
        } else if self.verbose() {
            self.log.out(text!["Unable to open ", folder, "\n"]);
        }
        Stopped
    }

    fn file(&mut self, path: &Path) -> Result<usize, Stopped> {
        // (Read without `-v` and the other settings.)
        let mut options = self.options.clone();
        options.prefs = Prefs {
            defects: self.options.prefs.defects,
            ..Prefs::default()
        };
        let (read, _) = read_guarded(path, &options);
        self.log.extend(read.messages);
        self.notices.extend(read.notices);
        let mut d = read.header;
        if d.image_num <= 0 {
            return Ok(0);
        }
        if self.options.ignore_derived {
            let kind = if localizer(&d) {
                "localizer"
            } else if d.is_derived {
                "derived"
            } else {
                ""
            };
            if !kind.is_empty() {
                self.log
                    .out(text!["Ignoring ", kind, " ", shown(path), "\n"]);
                return Ok(0);
            }
        }
        // Siemens gives the echoes of a slice one number.
        d.is_multi_echo |= d.echo_num > 1;
        let name = file_name(&d, self.options, self.parent, true, self.log, self.notices);
        if let Some((folder, functional)) = &name.dataset {
            let files = dataset(*functional, self.notices.fix());
            let _ = self.output.dataset(Path::new(folder), &files);
        }
        let (options, conflict) = (self.options, self.options.conflict);
        let place = self
            .output
            .reserve(&name.name, conflict, options, self.log, self.notices);
        let to = place.unwrap_or_default();
        match self.copy(path, &to) {
            Ok(Copied::Done) => {}
            Ok(Copied::Left) => {
                self.notices
                    .add(&defects::DCM_93, "-r and a file that is not copied");
                if self.notices.fix() {
                    return Ok(0);
                }
            }
            Err(Stopped) => {
                self.log
                    .error(text!["Unable to rename all DICOM images.\n"]);
                return Err(Stopped);
            }
        }
        if self.verbose() {
            let line = text!["Renaming ", shown(path), " -> ", shown(&to), "\n"];
            self.log.out(line);
        }
        Ok(1)
    }

    fn copy(&mut self, from: &Path, to: &Path) -> Result<Copied, Stopped> {
        let Ok(mut source) = File::open(from) else {
            let line = "Check file permissions: Unable to open input ";
            self.log.error(text![line, shown(from), "\n"]);
            return Ok(Copied::Left);
        };
        if File::open(to).is_ok() {
            self.log.warning(text![
                "Naming conflict (duplicates?): '",
                shown(from),
                "' '",
                shown(to),
                "'\n"
            ]);
            return Ok(Copied::Left);
        }
        let Ok(mut copy) = File::create(to) else {
            let line = "Check file permission. Unable to open output ";
            self.log.error(text![line, shown(to), "\n"]);
            return Err(Stopped);
        };
        io::copy(&mut source, &mut copy).map_err(|e| {
            let line = text!["Unable to write ", shown(to), ": ", e.to_string(), "\n"];
            self.log.error(line);
            Stopped
        })?;
        Ok(Copied::Done)
    }
}

/// An image that only tells where the others lie.
fn localizer(d: &DicomHeader) -> bool {
    let sequences: [&[u8]; 3] = [b"_tfl2d1", b"_fl3d1_ns", b"_fl2d1"];
    d.is_localizer || sequences.contains(&d.sequence_name.as_bytes())
}
