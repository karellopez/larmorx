// SPDX-License-Identifier: Apache-2.0 AND BSD-3-Clause
//! A folder's DICOM files, found, read and converted (`nii_loadDir`, `nii_loadDirCore`,
//! `nii_loadDirOneDirAtATime`, `singleDICOM`, `searchDirForDICOM`, `nii_dicom_batch.cpp`).

use std::any::Any;
use std::collections::HashSet;
use std::ffi::{OsStr, OsString};
use std::fs;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};

use larmorx_core::defects::{self, Notice, Notices};
use larmorx_core::parallel::with_threads;
use rayon::prelude::*;

use super::foreign;
use super::group::Grouping;
use super::image::{DONE, FAILED, Work};
use super::order::{by_number, scales_vary};
use super::output::Output;
use super::progress::Progress;
use super::rename::{Rename, Stopped};
use super::{Options, Search, Sidecar};
use crate::message::{Messages, text};
use crate::{DicomHeader, HeaderRead, Kind, Volumes, is_dicom, read_header};

/// How the program ends besides: nothing to convert, a folder that is none, some images failed.
const NO_FILES: i32 = 2;
const NO_FOLDER: i32 = 5;
const NO_OUTPUT: i32 = 6;
const NO_WRITING: i32 = 7;
const SOME_FAILED: i32 = 8;
const NOT_RENAMED: i32 = 9;

/// Headers read side by side at a time; their files' order decides what comes first.
const AT_ONCE: usize = 512;

/// The order in which a folder's files are taken.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FileOrder {
    /// By name, folder by folder: the same on every machine.
    #[default]
    ByName,
    /// As the disk lists them, like the original (DCM-44).
    AsListed,
}

/// What a conversion gives beside its images.
#[derive(Clone, Debug, Default)]
pub struct Converted {
    /// What the program would print.
    pub messages: Messages,
    pub notices: Vec<Notice>,
    /// The program's exit status.
    pub status: i32,
    /// The DICOM files found, in the order they were taken ([`super::Series::files`] counts in it).
    pub files: Vec<PathBuf>,
    /// Their headers, with what the conversion told since.
    pub headers: Vec<DicomHeader>,
}

/// The names in a folder, each with its place in the disk's list.
fn names(folder: &OsStr, order: FileOrder) -> Vec<(OsString, usize)> {
    let entries = fs::read_dir(folder).into_iter().flatten().flatten();
    let mut names: Vec<(OsString, usize)> = entries.map(|e| e.file_name()).zip(0..).collect();
    if order == FileOrder::ByName {
        names.sort_unstable();
    }
    names
}

pub(super) fn below(folder: &OsStr, name: &OsStr) -> OsString {
    let mut path = OsString::from(folder);
    path.push(std::path::MAIN_SEPARATOR_STR);
    path.push(name);
    path
}

pub(super) fn hidden(name: &OsStr) -> bool {
    name.as_encoded_bytes().first() == Some(&b'.')
}

/// The list of a disk's files, which holds no image.
pub(super) fn is_dicomdir(name: &OsStr) -> bool {
    name.eq_ignore_ascii_case("DICOMDIR")
}

/// A folder's files, each with its places in the disk's lists from the folder down.
type Found = Vec<(PathBuf, Vec<usize>)>;

/// The files of a folder and those below it down to `depth`, hidden ones and `DICOMDIR` left out.
/// `others`: those that are neither DICOM nor PAR files, but large enough for ECAT.
fn search(
    folder: &OsStr,
    depth: u32,
    order: FileOrder,
    at: &[usize],
    found: &mut Found,
    others: &mut Vec<PathBuf>,
) {
    for (name, place) in names(folder, order) {
        let path = below(folder, &name);
        let Ok(kind) = fs::metadata(&path) else {
            continue;
        };
        if hidden(&name) {
            continue;
        }
        let at = [at, &[place]].concat();
        if kind.is_dir() && depth > 0 {
            search(&path, depth - 1, order, &at, found, others);
        } else if kind.is_file() && !is_dicomdir(&name) {
            let path = PathBuf::from(path);
            if is_dicom(&path) != Kind::No || foreign::is_par(&path) {
                found.push((path, at));
            } else if kind.len() >= foreign::LEAST {
                others.push(path);
            }
        }
    }
}

/// A path from its bytes.
fn path_of(bytes: &[u8]) -> PathBuf {
    #[cfg(unix)]
    return <OsStr as std::os::unix::ffi::OsStrExt>::from_bytes(bytes).into();
    #[cfg(not(unix))]
    return String::from_utf8_lossy(bytes).into_owned().into();
}

/// The files a text file lists, one a line.
fn listed(path: &Path, log: &mut Messages) -> Result<Vec<PathBuf>, i32> {
    let text = fs::read(path).map_err(|_| FAILED)?;
    if text.is_empty() {
        return Err(NO_FILES);
    }
    let text = text.strip_suffix(b"\n").unwrap_or(&text);
    let lines = text.split(|&b| b == b'\n');
    let files = lines.map(|line| path_of(line.strip_suffix(b"\r").unwrap_or(line)));
    all_there(files.collect(), path.as_os_str(), log)
}

/// Files that were named, where each is one. `name`: the list's.
fn all_there(files: Vec<PathBuf>, name: &OsStr, log: &mut Messages) -> Result<Vec<PathBuf>, i32> {
    if let Some(file) = files.iter().find(|file| !file.is_file()) {
        let file = file.as_os_str().as_encoded_bytes();
        log.error(text!["Problem with file '", file, "'\n"]);
        return Err(FAILED);
    }
    let name = name.as_encoded_bytes();
    log.out(text!["Found ", files.len(), " files in '", name, "'\n"]);
    Ok(files)
}

/// The last part of a path.
pub(super) fn last_part(path: &OsStr) -> &[u8] {
    let bytes = path.as_encoded_bytes();
    let cut = bytes.iter().rposition(|b| b"/\\".contains(b));
    &bytes[cut.map_or(0, |at| at + 1)..]
}

/// Converts the DICOM files of a folder (or of the folder a file is in; the file alone with
/// [`Options::single_file`]; the files a `.txt` lists) and hands each image to `output`. The files are
/// taken by name, or, where the defects are reproduced, as the disk lists them.
pub fn convert(input: &Path, options: &Options, output: &mut dyn Output) -> Converted {
    run(options, output, |run| run.input(input))
}

/// [`convert`] for files given one by one, in their order. `name`: what the list is called where the
/// program tells its file; the images go beside the first file unless `output` has a folder.
pub fn convert_files(
    files: &[PathBuf],
    name: &OsStr,
    options: &Options,
    output: &mut dyn Output,
) -> Converted {
    run(options, output, |run| run.list(files, name))
}

fn run(
    options: &Options,
    output: &mut dyn Output,
    what: impl FnOnce(&mut Run) -> i32 + Send,
) -> Converted {
    let order = if options.prefs.defects.reproduce() {
        FileOrder::AsListed
    } else {
        FileOrder::ByName
    };
    let mut run = Run {
        options,
        output,
        order,
        log: Messages::default(),
        notices: Notices::new(options.prefs.defects),
        found: Vec::new(),
        headers: Vec::new(),
        placed: HashSet::new(),
        alone: false,
    };
    let status = with_threads(options.n_threads, || what(&mut run));
    let status = status.unwrap_or_else(|e| {
        run.log.error(text![e.to_string(), "\n"]);
        FAILED
    });
    Converted {
        messages: run.log,
        notices: run.notices.into_vec(),
        status,
        files: run.found,
        headers: run.headers,
    }
}

struct Run<'a> {
    options: &'a Options,
    output: &'a mut (dyn Output + Send),
    order: FileOrder,
    log: Messages,
    notices: Notices,
    found: Vec<PathBuf>,
    headers: Vec<DicomHeader>,
    placed: HashSet<PathBuf>,
    /// Whether one file is converted, not its folder.
    alone: bool,
}

impl Run<'_> {
    fn input(&mut self, input: &Path) -> i32 {
        if input.as_os_str().is_empty() {
            self.log.out(text!["No input\n"]);
            return FAILED;
        }
        let file = input.is_file();
        let mut folder: OsString = input.into();
        if file {
            let above = input.parent().unwrap_or(Path::new(""));
            folder = if above.as_os_str().is_empty() {
                std::env::current_dir().map_or_else(|_| ".".into(), Into::into)
            } else {
                above.into()
            };
        }
        // The last separator goes, one of them.
        if let Some(path) = folder.to_str().filter(|p| p.len() > 1)
            && let Some(path) = path.strip_suffix(['/', '\\'])
        {
            folder = path.into();
        }
        if !Path::new(&folder).is_dir() {
            self.log.error(text![
                "Input folder invalid: ",
                folder.as_encoded_bytes(),
                "\n"
            ]);
            return NO_FOLDER;
        }
        if let Err(status) = self.ready(Path::new(&folder)) {
            return status;
        }
        let parent = last_part(&folder).to_vec();
        if file && foreign::is_ecat(input) {
            return self
                .foreign(input, &parent, |work| work.ecat(0))
                .unwrap_or(FAILED);
        }
        if file && let Some(par) = foreign::pair(input, &mut self.notices) {
            // (a pattern's own `.dcm` stays, as for one DICOM file)
            self.alone = true;
            let convert = |work: &mut Work| Some(work.par(0));
            return self.foreign(&par, &parent, convert).unwrap_or(FAILED);
        }
        if file && self.options.single_file {
            let list = input
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("txt"));
            // (FreeSurfer gives a file as a file, whatever its name.)
            let list = list && !(self.options.prefs.freesurfer && is_dicom(input) != Kind::No);
            if list {
                let progress = Progress::begin(self.options.progress, &mut self.log);
                return match listed(input, &mut self.log) {
                    // (The list's own name stands for the folder's.)
                    Ok(files) => self.files(files, Vec::new(), &parent, progress),
                    Err(status) => status,
                };
            }
            if !self.options.rename {
                return self.single(input, &parent);
            }
        }
        if self.options.rename {
            return self.rename(&folder, &parent);
        }
        if self.options.by_folder {
            self.one_by_one(&folder, self.options.depth, &parent)
        } else {
            self.folder(&folder, self.options.depth, &parent)
        }
    }

    /// The files given, as one folder's.
    fn list(&mut self, files: &[PathBuf], name: &OsStr) -> i32 {
        let Some(first) = files.first() else {
            return NO_FILES;
        };
        let folder = first.parent().unwrap_or(Path::new("."));
        if let Err(status) = self.ready(folder) {
            return status;
        }
        let progress = Progress::begin(self.options.progress, &mut self.log);
        match all_there(files.to_vec(), name, &mut self.log) {
            Ok(files) => {
                let parent = last_part(folder.as_os_str()).to_vec();
                self.files(files, Vec::new(), &parent, progress)
            }
            Err(status) => status,
        }
    }

    /// Whether the output can take images.
    fn ready(&mut self, folder: &Path) -> Result<(), i32> {
        let (output, log) = (&mut *self.output, &mut self.log);
        let ready = if self.options.sidecar == Sidecar::Nothing {
            output.ready_to_read(folder, log)
        } else {
            output.ready(folder, log)
        };
        ready.map_err(|refused| match refused {
            super::output::Refused::NoFolder => NO_OUTPUT,
            super::output::Refused::ReadOnly => NO_WRITING,
        })
    }

    /// The files copied under other names.
    fn rename(&mut self, folder: &OsStr, parent: &[u8]) -> i32 {
        let mut rename = Rename {
            options: self.options,
            parent,
            output: self.output,
            log: &mut self.log,
            notices: &mut self.notices,
        };
        match rename.folder(folder, self.options.depth) {
            Ok(n) => {
                self.log.out(text!["Converted ", n, " DICOMs\n"]);
                DONE
            }
            Err(Stopped) => NOT_RENAMED,
        }
    }

    /// Every folder a conversion of its own.
    fn one_by_one(&mut self, folder: &OsStr, depth: u32, parent: &[u8]) -> i32 {
        let mut status = self.folder(folder, 0, parent);
        if status == FAILED || depth == 0 {
            return status;
        }
        for (name, _) in names(folder, self.order) {
            let path = below(folder, &name);
            if hidden(&name) || !Path::new(&path).is_dir() {
                continue;
            }
            match self.one_by_one(&path, depth - 1, parent) {
                FAILED => return FAILED,
                DONE => status = DONE,
                _ => {}
            }
        }
        status
    }

    fn folder(&mut self, folder: &OsStr, depth: u32, parent: &[u8]) -> i32 {
        let progress = Progress::begin(self.options.progress, &mut self.log);
        let (mut found, mut others) = (Vec::new(), Vec::new());
        search(folder, depth, self.order, &[], &mut found, &mut others);
        let mut ended = Ended::default();
        for path in others.into_iter().filter(|path| foreign::begins_ecat(path)) {
            if self.options.search != Search::No {
                self.notices
                    .add(&defects::DCM_121, "a search that finds an ECAT file");
                if self.notices.fix() {
                    continue;
                }
            }
            match self.foreign(&path, parent, |work| work.ecat(0)) {
                Some(DONE) => ended.converted = 1,
                Some(_) => ended.failed |= self.notices.fix(),
                None => {}
            }
        }
        if found.is_empty() {
            if ended.converted > 0 {
                return if ended.failed { SOME_FAILED } else { DONE };
            }
            if ended.failed {
                return FAILED;
            }
            if depth > 0 {
                self.log.error(text![
                    "Unable to find any DICOM images in ",
                    folder.as_encoded_bytes(),
                    " (or subfolders ",
                    depth,
                    " deep)\n"
                ]);
            }
            return NO_FILES;
        }
        let (files, places) = found.into_iter().unzip();
        self.files_after(ended, files, places, parent, progress)
    }

    /// Converts a file that is no DICOM one; `None`: it is none that can be.
    fn foreign(
        &mut self,
        path: &Path,
        parent: &[u8],
        convert: impl FnOnce(&mut Work) -> Option<i32>,
    ) -> Option<i32> {
        let files = [path.to_path_buf()];
        let headers = vec![DicomHeader::default()];
        let before = self.headers.len();
        let status = self.work(&files, headers, parent, convert);
        if status.is_some() {
            self.found.extend(files);
        } else {
            self.headers.truncate(before);
        }
        status
    }

    fn single(&mut self, file: &Path, parent: &[u8]) -> i32 {
        if is_dicom(file) == Kind::No {
            self.log.error(text![
                "Not a DICOM image : ",
                file.as_os_str().as_encoded_bytes(),
                "\n"
            ]);
            return DONE;
        }
        let (read, failed) = read_guarded(file, self.options);
        self.log.extend(read.messages);
        self.notices.extend(read.notices);
        if failed {
            return FAILED;
        }
        let mut header = read.header;
        if self.options.by_series_number && self.options.prefs.freesurfer {
            header.series_uid_crc = header.series_num as u32;
        }
        let files = [file.to_path_buf()];
        self.alone = true;
        let status = self.work(&files, vec![header], parent, |work| {
            work.guarded(vec![0], &read.volumes)
        });
        self.found.extend(files);
        status
    }

    /// Lets the conversion of `files` do `what`.
    fn work<T>(
        &mut self,
        files: &[PathBuf],
        headers: Vec<DicomHeader>,
        parent: &[u8],
        what: impl FnOnce(&mut Work) -> T,
    ) -> T {
        let mut work = Work {
            files,
            headers,
            options: self.options,
            parent,
            output: self.output,
            log: std::mem::take(&mut self.log),
            notices: std::mem::replace(&mut self.notices, Notices::new(self.options.prefs.defects)),
            placed: &mut self.placed,
            alone: self.alone,
            before: self.headers.len(),
            told: super::image::Told::default(),
            kept: Vec::new(),
        };
        let out = what(&mut work);
        self.log = work.log;
        self.notices = work.notices;
        self.headers.append(&mut work.headers);
        out
    }

    /// Reads the headers of all files and converts them, series by series.
    /// `places`: where the disk lists them (empty: as they come).
    fn files(
        &mut self,
        files: Vec<PathBuf>,
        places: Vec<Vec<usize>>,
        parent: &[u8],
        progress: Progress,
    ) -> i32 {
        self.files_after(Ended::default(), files, places, parent, progress)
    }

    /// ... where other files were converted before (`ended`).
    fn files_after(
        &mut self,
        mut ended: Ended,
        files: Vec<PathBuf>,
        places: Vec<Vec<usize>>,
        parent: &[u8],
        mut progress: Progress,
    ) -> i32 {
        let options = self.options;
        self.log
            .out(text!["Found ", files.len(), " DICOM file(s)\n"]);
        if options.search == Search::List {
            self.log.out(text!["List of DICOM file(s):\n"]);
            for file in &files {
                self.log
                    .out(text![file.as_os_str().as_encoded_bytes(), "\n"]);
            }
            self.log
                .out(text!["End of list (", files.len(), " in total)\n"]);
        }
        progress.found(&mut self.log);
        let n = files.len();
        let ended = self.work(&files, Vec::with_capacity(files.len()), parent, |work| {
            work.output.told(&mut work.log);
            let mut before = Volumes::default();
            // The file the original reads last, as the disk lists them, and its frames (DCM-45).
            let latest = (0..n).max_by_key(|&i| places.get(i));
            let mut of_latest = None;
            for batch in files.chunks(AT_ONCE) {
                let read: Vec<Option<(HeaderRead, bool)>> = batch
                    .par_iter()
                    .map(|file| {
                        let par = foreign::is_par(file) && is_dicom(file) == Kind::No;
                        (!par).then(|| read_guarded(file, options))
                    })
                    .collect();
                for read in read {
                    let Some((read, failed)) = read else {
                        let i = work.headers.len();
                        work.headers.push(DicomHeader::default());
                        if options.search != Search::No {
                            work.notices
                                .add(&defects::DCM_53, "a search that finds a PAR file");
                        }
                        if options.search == Search::No || work.notices.reproduce() {
                            ended.note(work.par(i), 1);
                        }
                        work.output.told(&mut work.log);
                        continue;
                    };
                    ended.failed |= failed;
                    let i = work.headers.len();
                    before = work.take(read, before, &mut ended);
                    if latest == Some(i) && i + 1 < n {
                        of_latest = Some(before.clone());
                    }
                    progress.read(work.headers.len() - 1, n, &mut work.log);
                    work.output.told(&mut work.log);
                }
            }
            progress.all_read(&mut work.log);
            if options.search == Search::No {
                let last = of_latest.unwrap_or(before);
                work.all_series(last, &places, &mut ended, &mut progress);
                progress.end(&mut work.log);
            }
            ended
        });
        self.found.extend(files);
        if options.search != Search::No {
            return DONE;
        }
        if ended.failed {
            if ended.converted == 0 {
                return FAILED;
            }
            self.log
                .error(text!["Converted ", ended.converted, " of ", n, " files\n"]);
            return SOME_FAILED;
        }
        if ended.converted == 0 {
            self.log.out(text!["No valid DICOM images were found\n"]);
            return NO_FILES;
        }
        DONE
    }
}

/// A fault of larmorx itself, told as an error of the file it happened in.
pub(super) fn fault(file: &Path, cause: &(dyn Any + Send)) -> Vec<u8> {
    let cause = match (cause.downcast_ref::<&str>(), cause.downcast_ref::<String>()) {
        (Some(cause), _) => *cause,
        (_, Some(cause)) => cause,
        _ => "unknown",
    };
    text![
        "larmorx could not convert ",
        file.as_os_str().as_encoded_bytes(),
        " and what belongs to it: ",
        cause,
        ". The fault is larmorx's, not your files': please report it at https://github.com/karellopez/larmorx/issues\n"
    ]
}

/// Reads a file's header; where that fails by a fault of larmorx, the file is not converted.
pub(super) fn read_guarded(file: &Path, options: &Options) -> (HeaderRead, bool) {
    match catch_unwind(AssertUnwindSafe(|| read_header(file, &options.prefs))) {
        Ok(read) => (read, false),
        Err(cause) => {
            let mut read = HeaderRead::default();
            read.header.is_valid = false;
            read.messages.error(fault(file, &*cause));
            (read, true)
        }
    }
}

/// How many files became images, and whether any failed.
#[derive(Default)]
struct Ended {
    converted: usize,
    failed: bool,
    /// Whether it was said that a file is compressed.
    compressed: bool,
}

impl Ended {
    fn note(&mut self, status: i32, files: usize) {
        if status == DONE {
            self.converted += files;
        } else {
            self.failed = true;
        }
    }
}

impl Work<'_> {
    /// Converts one series. A fault of larmorx ends that series alone.
    pub(super) fn guarded(&mut self, files: Vec<usize>, frames: &Volumes) -> i32 {
        let i = files[0];
        let done = catch_unwind(AssertUnwindSafe(|| self.convert(files, frames)));
        done.unwrap_or_else(|cause| {
            self.log.error(fault(&self.files[i], &*cause));
            FAILED
        })
    }

    /// Takes a file's header; a file of several volumes is converted at once, as what differs
    /// between its frames is large. What the original's frames' memory holds after it.
    fn take(&mut self, read: HeaderRead, before: Volumes, ended: &mut Ended) -> Volumes {
        let options = self.options;
        self.log.extend(read.messages);
        self.notices.extend(read.notices);
        let mut header = read.header;
        let mut frames = read.volumes;
        if options.by_series_number {
            header.series_uid_crc = header.series_num as u32;
        }
        // The directions are never cleared: those of a file before stay where this one has none.
        let kept = before.directions.into_iter().enumerate();
        if self.notices.reproduce() {
            for (v, direction) in kept {
                match frames.directions.get(v) {
                    Some(d) if d[0] != -1.0 => {}
                    // (Only the b-value is cleared.)
                    _ => frames.set_direction(v, [-1.0, direction[1], direction[2], direction[3]]),
                }
            }
        }
        let compressed = header.compression_scheme != crate::Compression::None;
        let sorted = frames.slice_order.first().is_some_and(|&s| s >= 0);
        let whole = header.is_valid && (sorted || header.csa.num_dti > 1);
        header.converted_to_nii = i32::from(whole);
        let i = self.headers.len();
        self.headers.push(header);
        if whole && options.search != Search::No {
            self.notices.add(
                &defects::DCM_53,
                "a search that finds a file of several volumes",
            );
        }
        if whole && (options.search == Search::No || self.notices.reproduce()) {
            let status = self.guarded(vec![i], &frames);
            self.remember(&mut frames);
            ended.note(status, 1);
        }
        if compressed && !ended.compressed && options.prefs.newer_codecs() {
            ended.compressed = true;
            self.log.out(text![
                "Image Decompression is new: please validate conversions\n"
            ]);
        }
        frames
    }

    /// Converts every series of the files that are left. `last`: what the original's frames' memory
    /// holds after the last file the disk lists.
    fn all_series(
        &mut self,
        mut last: Volumes,
        places: &[Vec<usize>],
        ended: &mut Ended,
        progress: &mut Progress,
    ) {
        let options = self.options;
        let verbose = options.prefs.verbose != 0;
        let mut grouping = Grouping::new(&self.headers, options);
        let none = Volumes::default();
        loop {
            let (headers, log) = (&mut self.headers, &mut self.log);
            let Some(group) = grouping.next(headers, log, &mut self.notices) else {
                break;
            };
            let mut images = vec![group.files];
            if group.apart {
                images = images[0].iter().map(|&i| vec![i]).collect();
            }
            for files in images {
                let first = &self.headers[files[0]];
                let slices = first.xyz_dim[3] > 1 || first.csa.mosaic_slices > 1;
                // Its slices' scales too, where the files' own differ.
                let scales = last.inten_scale.first().is_some_and(|&s| s != 0.0)
                    && scales_vary(&files, &self.headers);
                if (!last.slice_order.is_empty() && slices) || scales {
                    self.notices.add(
                        &defects::DCM_45,
                        "a series beside a multi-frame file that comes last",
                    );
                }
                let reproduce = self.notices.reproduce();
                let sorted = if group.apart {
                    files
                } else {
                    let names = |i: usize| self.files[i].as_os_str().as_encoded_bytes().to_vec();
                    let log = &mut self.log;
                    let (kept, doubled) = by_number(&files, &self.headers, &names, verbose, log);
                    // Would the disk's order have kept another one of the same numbers?
                    let other = |&[a, b]: &[usize; 2]| places.get(b) < places.get(a);
                    if doubled.iter().any(other) {
                        self.notices
                            .add(&defects::DCM_44, "files of the same numbers and time");
                    }
                    kept
                };
                let n = sorted.len();
                let status = self.guarded(sorted, if reproduce { &last } else { &none });
                self.remember(&mut last);
                ended.note(status, n);
                if !group.apart {
                    progress.converted(ended.converted, self.files.len(), &mut self.log);
                }
                self.output.told(&mut self.log);
            }
        }
    }
}
