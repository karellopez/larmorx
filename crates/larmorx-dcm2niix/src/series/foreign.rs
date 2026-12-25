// SPDX-License-Identifier: Apache-2.0 AND BSD-3-Clause
//! Files among the DICOM ones that are none: Philips' PAR/REC (`convert_parRec`,
//! `nii_dicom_batch.cpp`) and ECAT 7 (`convert_foreign`, `nii_foreign.cpp`), each an image by itself.

use std::borrow::Cow;
use std::fs::File;
use std::io::Read;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};

use larmorx_core::defects::{self, Notices};

use super::folder::fault;
use super::image::{DONE, FAILED, Told, VolumeTimes, Work, shown};
use super::name::file_name;
use super::output::Series;
use super::{Conflict, Format, Which};
use crate::message::{Messages, text};
use crate::par::{beside, with_extension};
use crate::{DicomHeader, EcatRead, Image, ParRead, read_ecat, read_par};

/// The least size of a file that may be ECAT's.
pub(super) const LEAST: u64 = 2049;

fn is(path: &Path, extension: &str) -> bool {
    let its = path.extension();
    its.is_some_and(|its| its.eq_ignore_ascii_case(extension))
}

pub(super) fn is_par(path: &Path) -> bool {
    is(path, "par")
}

/// Whether a file of a folder may be ECAT's.
pub(super) fn begins_ecat(path: &Path) -> bool {
    let mut first = [0; 6];
    let read = File::open(path).and_then(|mut file| file.read_exact(&mut first));
    read.is_ok() && first == *b"MATRIX"
}

/// Whether a file that is named by itself is taken for ECAT's.
pub(super) fn is_ecat(path: &Path) -> bool {
    is(path, "v")
}

/// The PAR file of one that is named by itself, where both of its files are there.
pub(super) fn pair(path: &Path, notices: &mut Notices) -> Option<PathBuf> {
    if !is_par(path) && !is(path, "rec") {
        return None;
    }
    let there = |names: [&str; 2]| {
        let mut its = names.map(|n| with_extension(path, n)).into_iter();
        its.find(|p| p.is_file())
    };
    let (par, rec) = (there(["PAR", "par"]), there(["REC", "rec"]));
    // The original looks for extensions of large or of small letters, and thinks to have found a PAR file
    // where it has found a REC file.
    let odd = |path: &Path| {
        let its = path.extension().unwrap_or_default();
        its != its.to_ascii_uppercase() && its != its.to_ascii_lowercase()
    };
    let meant = beside(path, "par").filter(|par| beside(par, "rec").is_some());
    if (odd(path) || par.is_none() || rec.is_none()) && meant.is_some() {
        notices.add(
            &defects::DCM_128,
            "a PAR or REC file with an extension of large and small letters",
        );
        if notices.fix() {
            return meant;
        }
    }
    rec?;
    Some(par.unwrap_or_else(|| with_extension(path, "par")))
}

impl Work<'_> {
    /// Lets the conversion of `files` with headers of their own do `what`; the headers since. `i`: the
    /// place of the first one among this folder's files.
    fn own<T>(
        &mut self,
        files: &[PathBuf],
        headers: Vec<DicomHeader>,
        i: usize,
        what: impl FnOnce(&mut Work) -> T,
    ) -> (T, Vec<DicomHeader>) {
        let mode = self.options.prefs.defects;
        let mut own = Work {
            files,
            headers,
            options: self.options,
            parent: self.parent,
            output: &mut *self.output,
            log: std::mem::take(&mut self.log),
            notices: std::mem::replace(&mut self.notices, Notices::new(mode)),
            placed: &mut *self.placed,
            alone: self.alone,
            before: self.before + i,
            told: Told::default(),
            kept: Vec::new(),
        };
        let out = what(&mut own);
        let headers = own.headers;
        (self.log, self.notices) = (own.log, own.notices);
        (out, headers)
    }

    /// Converts the PAR file `i`, whose voxels lie in a file beside it.
    pub fn par(&mut self, i: usize) -> i32 {
        let path = &self.files[i];
        let read = catch_unwind(AssertUnwindSafe(|| read_par(path, &self.options.prefs)));
        let read = read.unwrap_or_else(|cause| {
            let mut read = ParRead::default();
            read.messages.error(fault(path, &*cause));
            read
        });
        self.log.extend(read.messages);
        self.notices.extend(read.notices);
        let mut status = if read.images.is_empty() { FAILED } else { DONE };
        let files = [read.voxels];
        for image in read.images {
            let convert = |own: &mut Work| own.guarded(vec![0], &image.volumes);
            let (ended, mut headers) = self.own(&files, vec![image.header], i, convert);
            if ended != DONE {
                status = ended;
            }
            let header = headers.pop().unwrap_or_default();
            self.headers[i] = DicomHeader {
                converted_to_nii: 1,
                is_valid: false, // (no file of a DICOM series)
                ..header
            };
        }
        status
    }

    /// Converts the ECAT file `i`; `None`: it is none.
    pub fn ecat(&mut self, i: usize) -> Option<i32> {
        let path = &self.files[i];
        let read = catch_unwind(AssertUnwindSafe(|| read_ecat(path, &self.options.prefs)));
        let read = read.unwrap_or_else(|cause| {
            let mut read = EcatRead {
                is_ecat: true,
                ..EcatRead::default()
            };
            read.messages.error(fault(path, &*cause));
            read
        });
        self.log.extend(read.messages);
        self.notices.extend(read.notices);
        let Some((header, image)) = read.image else {
            return read.is_ecat.then_some(FAILED);
        };
        self.headers[i] = header;
        // The original tells the mean time between frames as the duration of each one (from memory it
        // never set: 0, as a rule).
        self.notices
            .add(&defects::DCM_122, "the frames' times of an ECAT file");
        let mut times = VolumeTimes::default();
        if self.notices.fix() {
            times.onset = read.times.iter().map(|t| t[0] / 1000.0).collect();
            times.duration = read.times.iter().map(|t| t[1]).collect();
        } else {
            times.duration = vec![0.0; read.times.len()];
        }
        Some(self.save_ecat(i, image, times))
    }

    fn save_ecat(&mut self, i: usize, image: Image, times: VolumeTimes) -> i32 {
        let options = self.options;
        let Image {
            header: mut h,
            mut voxels,
        } = image;
        // The original asks none of these options for an ECAT file.
        let several = options.volumes_apart && h.dim[4] > 1;
        let asked = options.which != Which::All || several || !options.comment.is_empty();
        if asked {
            self.notices.add(
                &defects::DCM_121,
                "an option that chooses, comments or parts, and an ECAT file",
            );
        }
        let fix = self.notices.fix();
        if fix && matches!(options.which, Which::These(_)) {
            return DONE;
        }
        if fix {
            super::image::comment(&options.comment, &mut h);
        }
        let conflict = if fix && options.which == Which::List {
            Conflict::AddLetter
        } else {
            options.conflict
        };
        let Ok((at, endings)) = self.path_of(i, conflict, true) else {
            let (log, notices) = (&mut Messages::default(), &mut Notices::default());
            let name = file_name(&self.headers[i], options, self.parent, true, log, notices).name;
            let at = self.output.path(&name);
            self.log
                .error(text!["Failed to save ECAT as '", shown(&at), "'\n"]);
            return FAILED;
        };
        if fix && options.which == Which::List {
            self.list(i, None, &at);
            return DONE;
        }
        self.log.out(text!["Saving ECAT as '", shown(&at), "'\n"]);
        let beside = self.write_sidecar(i, &h, &times, &at);
        if !options.sidecar.images() {
            return if beside.is_err() { FAILED } else { DONE };
        }
        if fix {
            self.without_scale_of(&mut h, &mut voxels);
        }
        if options.format == Format::Nrrd {
            self.notices.add(
                &defects::DCM_121,
                "the scanner and the repetition time of an ECAT file in an NRRD one",
            );
        }
        let whole = Cow::Owned(voxels);
        let saved = if fix {
            self.save(i, &at, &h, whole)
        } else {
            // (The original gives the writers an empty header.)
            let own = std::mem::take(&mut self.headers[i]);
            let saved = self.save_whole(i, &at, &h, whole, &[]);
            self.headers[i] = own;
            saved
        };
        if !options.prefs.freesurfer {
            let series = Series {
                path: at,
                endings,
                begins: i + self.before,
                files: vec![i + self.before],
                header: self.headers[i].clone(),
                times,
                gradients: None,
            };
            self.output.series(series, None);
        }
        if saved.is_err() || (fix && beside.is_err()) {
            return FAILED;
        }
        DONE
    }
}
