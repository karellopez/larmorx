// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! A DICOM series as every FreeSurfer program reads it by default: `DICOMRead3`
//! (`utils/DICOMRead.cpp` 6059) with FreeSurfer's side of dcm2niix, `dcm2niix_fswrapper` and the
//! lines FreeSurfer adds to `nii_dicom_batch.cpp` (`packages/dcm2niix/`), on larmorx's own port of
//! dcm2niix (`larmorx_dcm2niix`, from its own release).
//!
//! The file named stands for its series: its folder is searched (five folders deep, or the files of
//! a list, or the file alone), the files with its series number are stacked, and each image they
//! make comes back with its NIfTI header, its voxels in the files' own order, the first file's
//! header, its gradients in the voxels' axes and the scale factors MGH's scanners put in each
//! file's comment. [`crate::mriio_series`] makes volumes of them.
//!
//! Defects (`docs/findings/freesurfer-dicom-series.md`): FS-2106 (a second series in one run), FS-2107
//! and FS-2123 (the scale factors), FS-2108 (options without a value), FS-2109 (options beside a single file),
//! FS-2110 (nothing converted), FS-2111 (its information asked for), FS-2113 (the older loaders'
//! options), FS-2114 (the list's name),
//! FS-2115 (long paths), FS-2117 (the information's `AcquisitionType`), FS-2122 (`%f`).

use std::borrow::Cow;
use std::io;
use std::path::{Path, PathBuf};

use larmorx_core::cfmt;
use larmorx_core::defects::{
    FS_2106, FS_2107, FS_2108, FS_2109, FS_2110, FS_2111, FS_2113, FS_2114, FS_2115, FS_2117,
    FS_2122, FS_2123,
};
use larmorx_core::personal::PersonalDetails;
use larmorx_dcm2niix::series::{
    Conflict, Converted, Folder, Gradients, Options, Output, Series, Sidecar, Stack, Which,
    convert, convert_files, personal,
};
use larmorx_dcm2niix::{
    DicomHeader, Image, Kind, Manufacturer, Messages, NiftiHeader, Prefs, Stream, Text, is_dicom,
    read_header,
};
use larmorx_freesurfer_core::cstd::atof;
use larmorx_freesurfer_core::globals::Dcm2niix;
use larmorx_freesurfer_core::log::Fatal;
use larmorx_freesurfer_core::utils::resolve;

use super::object::Reader;
use super::{REMOVED, detail};
use crate::cfile::CFile;
use crate::fio::{fio_basename, fio_dirname, fio_file_exists_readable};

/// Where FreeSurfer 8.2.0's own source stood when it was built: one of dcm2niix's lines names it.
const SOURCE_PLACE: &str = "/home/rd521/space_freesurfer/build/docker_ubuntu22/trunk/rd521-8.2.0/packages/dcm2niix/nii_dicom_batch.cpp:saveDcm2NiiCore:8658";

/// What stands before a scale factor in a file's comment (0020,4000).
const SCALE_FACTOR: &[u8] = b"Scale Factor:";
/// The room of dcm2niix's names for folders, and of its own options' values.
const ROOM: usize = 512;

/// An image of a series (`MRIFSSTRUCT`).
pub struct Given {
    pub header: NiftiHeader,
    pub voxels: Vec<u8>,
    /// The header of the file its numbers put first.
    pub first: DicomHeader,
    /// `namePostFixes`: what keeps its name apart from the series' other images.
    pub endings: String,
    pub gradients: Option<Gradients>,
    /// The factor each slice's values were multiplied by at the scanner, slices of a volume first;
    /// empty: none.
    pub scales: Vec<f32>,
    /// The file its numbers put first.
    pub file: PathBuf,
}

/// What is converted.
enum From {
    /// A folder, a list whose name ends in `.txt`, or a file alone.
    Place(PathBuf),
    /// Files one by one, and what their list is called.
    Files(Vec<PathBuf>, String),
}

/// Takes the images of the series; writes what the options ask for beside them.
struct Kept {
    beside: Folder,
    /// Its name as it was given.
    shown: Shown,
    /// Whether names are looked for on the disk: something will be written, or FreeSurfer would look.
    names: bool,
    /// Whether an image was given a name: FreeSurfer has looked for files of that name by then.
    named: bool,
    /// Whether a file was written under such a name, or no place was found for one.
    used: bool,
    images: Vec<(Series, Image)>,
}

impl Output for Kept {
    fn place(&mut self, name: &str, conflict: Conflict, log: &mut Messages) -> Option<PathBuf> {
        self.named = true;
        if self.names {
            let place = self.beside.place(name, conflict, log);
            self.used |= place.is_none();
            place
        } else {
            Some(name.into())
        }
    }

    fn image(&mut self, _: &Path, _: &NiftiHeader, _: Cow<'_, [u8]>) -> io::Result<()> {
        Ok(())
    }

    fn gradients(&mut self, _: &Path, _: &Gradients, _: char) -> io::Result<()> {
        Ok(())
    }

    fn sidecar(&mut self, path: &Path, text: &[u8]) -> io::Result<()> {
        self.used = true;
        self.beside.sidecar(path, text)
    }

    fn text(&mut self, path: &Path, text: &[u8]) -> io::Result<()> {
        self.used = true;
        let mut text = self.shown.line(text).into_owned();
        // (the compiler of FreeSurfer's own copy)
        let (theirs, built) = (b"  GCC14.3.0 ", b"  GCC8.4.0 ");
        if let Some(at) = text.windows(theirs.len()).position(|w| w == theirs) {
            text.splice(at..at + theirs.len(), built.iter().copied());
        }
        self.beside.text(path, &text)
    }

    fn dataset(&mut self, folder: &Path, files: &[(&str, String)]) -> io::Result<()> {
        self.beside.dataset(folder, files)
    }

    fn series(&mut self, series: Series, image: Option<Image>) {
        self.images.extend(image.map(|image| (series, image)));
    }
}

/// Paths as they were given, for the messages: what stands for each in the run's own folder.
#[derive(Clone, Default)]
struct Shown(Vec<(Vec<u8>, Vec<u8>)>);

impl Shown {
    /// `given` is looked for as `real`.
    fn add(&mut self, real: &Path, given: &str) {
        let real = real.as_os_str().as_encoded_bytes();
        if real != given.as_bytes() && !real.is_empty() {
            self.0.push((real.to_vec(), given.as_bytes().to_vec()));
        }
    }

    fn line<'a>(&self, line: &'a [u8]) -> Cow<'a, [u8]> {
        let mut line = Cow::Borrowed(line);
        for (real, given) in &self.0 {
            let (mut rest, mut out) = (&line[..], Vec::new());
            while let Some(at) = rest.windows(real.len()).position(|w| w == real) {
                out.extend_from_slice(&rest[..at]);
                out.extend_from_slice(given);
                rest = &rest[at + real.len()..];
            }
            if !out.is_empty() || rest.len() < line.len() {
                out.extend_from_slice(rest);
                line = out.into();
            }
        }
        line
    }
}

/// The settings of dcm2niix (`setOpts`, `__setDcm2niixOpts`).
struct Wanted {
    options: Options,
    outdir: String,
    /// Whether the images' names hold the folder's (`%f`; FS-2122).
    folder_in_name: bool,
}

fn yes(v: &str) -> bool {
    v.starts_with(['y', 'Y'])
}

fn no(v: &str) -> bool {
    v.starts_with(['n', 'N', '0'])
}

impl Reader<'_, '_> {
    /// The options of the wrapper with those of `text` (`name=value`, separated by commas).
    fn niix_options(&mut self, wanted: &mut Wanted, text: &str) -> Result<(), Fatal> {
        let o = &mut wanted.options;
        // (dcm2niix's two switches behind `-b`)
        let (mut create, mut only) = match o.sidecar {
            Sidecar::None => (false, false),
            Sidecar::Beside => (true, false),
            Sidecar::Nothing => (false, true),
            Sidecar::Only => (true, true),
        };
        for option in text.split(',').filter(|t| !t.is_empty()) {
            let Some((k, v)) = option.split_once('=') else {
                self.g.notices.add(
                    &FS_2108,
                    format!("dcm2niix's option '{option}' without a value"),
                );
                if self.g.notices.reproduce() {
                    return Err(Fatal::Exit(139));
                }
                self.report(&format!(
                    "ERROR: dcm2niix's option '{option}' has no value (name=value, separated by commas)"
                ));
                return Err(Fatal::Exit(1));
            };
            let k = k.trim_start_matches(' ');
            match k {
                "b" if no(v) => create = false,
                "b" if v.starts_with(['i', 'I']) => (create, only) = (false, true),
                "b" if yes(v) => create = true,
                "b" => {}
                "ba" => o.anonymous = !v.starts_with(['n', 'N']),
                "f" => {
                    v.clone_into(&mut o.name);
                    wanted.folder_in_name = v.contains("%f") || v.contains("%F");
                    if wanted.folder_in_name && self.g.notices.reproduce() {
                        o.name = v.replace("%f", "").replace("%F", "");
                    }
                }
                "i" => o.ignore_derived = yes(v),
                "m" if no(v) => o.stack = Stack::Never,
                "m" if yes(v) || v.starts_with('1') => o.stack = Stack::Always,
                "m" if v.starts_with('2') => o.stack = Stack::XRay,
                "m" => {}
                "v" if no(v) => o.prefs.verbose = 0,
                "v" if v.starts_with(['h', 'H', '2']) => o.prefs.verbose = 2,
                "v" => o.prefs.verbose = 1,
                "o" => v.clone_into(&mut wanted.outdir),
                "t" => o.text = yes(v),
                "p" if no(v) => o.philips_precise = false,
                "p" => {}
                "x" if yes(v) => o.crop = true,
                "x" if v.starts_with(['i', 'I']) => (o.turn_3d, o.crop) = (false, false),
                "x" => {}
                _ => self.say(&format!("[WARN] dcm2niix option {k}={v} skipped")),
            }
            if matches!(k, "f" | "o") {
                self.long(v, "an option's value");
            }
        }
        o.sidecar = match (create, only) {
            (false, false) => Sidecar::None,
            (true, false) => Sidecar::Beside,
            (false, true) => Sidecar::Nothing,
            (true, true) => Sidecar::Only,
        };
        Ok(())
    }

    /// FS-2115: a text of 512 bytes or more passes the room FreeSurfer's copy has for it.
    fn long(&mut self, text: &str, what: &str) {
        if text.len() >= ROOM {
            self.g
                .notices
                .add(&FS_2115, format!("{what} of {} bytes", text.len()));
        }
    }

    /// `setOpts(dcmdir, DCM2NIIX_OPTS)` with what `DICOMRead3` adds to the options.
    fn niix_wanted(&mut self, set: &Dcm2niix, beside_single: bool) -> Result<Wanted, Fatal> {
        let mut wanted = Wanted {
            options: Options {
                prefs: Prefs {
                    freesurfer: true,
                    defects: self.g.notices.mode(),
                    details: self.g.personal_details,
                    ..Prefs::default()
                },
                name: "%4s.%d".into(),
                turn_3d: false,
                turn_rows: false,
                by_series_number: true,
                stack: Stack::Always,
                stack_varying: false,
                source_place: SOURCE_PLACE.into(),
                n_threads: self.g.threads.max(1),
                ..Options::default()
            },
            outdir: String::new(),
            folder_in_name: false,
        };
        wanted.options.tell_gradients =
            self.var("DCM2NIIXFSWRAPPER_DEBUG").as_deref() == Some("yes");
        if beside_single {
            return Ok(wanted);
        }
        if let Some(text) = &set.options {
            self.niix_options(&mut wanted, text)?;
        }
        if set.create_bids {
            self.niix_options(&mut wanted, "b=y")?;
        }
        if set.apart {
            self.niix_options(&mut wanted, "m=n")?;
        }
        if let Some(outdir) = &set.outdir {
            if outdir.contains(',') {
                self.g.notices.add(
                    &FS_2108,
                    "a comma in the name of dcm2niix's folder (--dcm2niix-outdir)",
                );
            }
            if self.g.notices.reproduce() {
                self.niix_options(&mut wanted, &format!("o={outdir}"))?;
            } else {
                wanted.outdir.clone_from(outdir);
                self.long(outdir, "the folder of the sidecars");
            }
        }
        Ok(wanted)
    }

    /// What dcm2niix prints, in FreeSurfer's words, with the paths as they were given.
    fn niix_messages(&mut self, messages: &Messages, done: Option<&Converted>, shown: &Shown) {
        for (stream, line) in messages.iter() {
            let line = match (line.strip_prefix(b"load Image #"), done) {
                (Some(rest), Some(done)) => Cow::Owned(autoscale_line(rest, done)),
                _ => Cow::Borrowed(line),
            };
            let line = shown.line(&line);
            let _ = match stream {
                Stream::Out => self.out.write_all(&line),
                Stream::Err => self.err.write_all(&line),
            };
        }
    }

    /// `DICOMRead3(dcmfile, true, &factors)`: the images of the series the file belongs to; `None`
    /// where dcm2niix ends with an error. An empty list: it found nothing to convert.
    pub fn read_series(&mut self, file: &str) -> Result<Option<Vec<Given>>, Fatal> {
        self.say("");
        if fio_file_exists_readable(self.g, self.dir, file) == 0 {
            self.say(&format!("ERROR: file {file} does not exist."));
            return Err(Fatal::Exit(1));
        }
        let set = self.g.dicom.reader.niix.clone();
        if !set.loader_options.is_empty() {
            self.g.notices.add(
                &FS_2113,
                format!("{} without --no-dcm2niix", set.loader_options.join(", ")),
            );
        }
        let folder = fio_dirname(self.g, Some(file)).unwrap_or_default();
        // (`--sdcmlist`, the older loaders' list, unless the options name another way)
        let older = self
            .g
            .dicom
            .reader
            .list_file
            .clone()
            .filter(|_| self.g.notices.fix() && set.list.is_none() && !set.single_file);
        let is_list = set.list.is_some() || older.is_some();
        let from = set.list.as_ref().or(older.as_ref());
        let from = from.cloned().unwrap_or(folder);
        self.long(&from, "the folder of the DICOM files");
        let path = resolve(self.dir, file);
        let mut shown = Shown::default();
        shown.add(&path, file);
        if set.single_file {
            self.say(&format!("[INFO] converting single dicom {file} ..."));
        } else {
            self.say(&format!("dicomfile = {file}"));
            let what = if is_list { "list" } else { "dir" };
            self.say(&format!("dicom{what} = {from}"));
            if is_dicom(&path) == Kind::No {
                self.say(&format!(
                    "ERROR: {file} is not a dicom file or some other problem"
                ));
                return Err(Fatal::Exit(1));
            }
        }
        // FreeSurfer gives a single file the wrapper's own settings and no more.
        let more = set.options.is_some()
            || set.create_bids
            || set.apart
            || set.outdir.is_some()
            || set.info_dump.is_some();
        if set.single_file && more {
            self.g.notices.add(
                &FS_2109,
                "dcm2niix's options given beside --dcm2niix-singlefile",
            );
        }
        let plain = set.single_file && self.g.notices.reproduce();
        let mut wanted = self.niix_wanted(&set, plain)?;
        if self.g.personal_details == PersonalDetails::Remove {
            let asked = personal(&wanted.options);
            if !asked.is_empty() {
                let asked = asked.join(", ");
                self.report(&format!(
                    "ERROR: --personal-details remove: this call asks for what it takes out: {asked}"
                ));
                return Err(Fatal::Exit(1));
            }
        }

        // The wrapper reads the file once by itself, for the number of its series.
        let quiet = Prefs {
            verbose: 0,
            ..wanted.options.prefs
        };
        let alone = read_header(&path, &quiet);
        self.niix_messages(&alone.messages, None, &shown);
        self.g.notices.extend(alone.notices);
        wanted.options.which = Which::These(vec![alone.header.series_num as f64]);
        let input = if set.single_file {
            wanted.options.single_file = true;
            From::Place(path)
        } else {
            let input = resolve(self.dir, &from);
            // (a list names its files itself)
            shown = Shown::default();
            shown.add(&input, &from);
            if self.g.notices.reproduce()
                && from.len() > 1
                && let Some(plain) = from.strip_suffix('/')
            {
                // (FreeSurfer puts its own separator behind the one that is there)
                shown
                    .0
                    .push((format!("{plain}/").into(), format!("{from}/").into()));
            }
            let list = input.is_file();
            wanted.options.single_file = list;
            let named = input
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("txt"));
            if list && !named && older.is_none() {
                self.g
                    .notices
                    .add(&FS_2114, format!("the list of DICOM files {from}"));
            }
            if older.is_some() || list && !named && self.g.notices.fix() {
                let names = if older.is_some() {
                    self.older_list(&from, file)
                } else {
                    self.list(&input, &from)
                };
                let Some(names) = names else {
                    return self.nothing(file, &set, plain);
                };
                let files = names.iter().map(|name| resolve(self.dir, name));
                let files = files.collect();
                if let Some(dir) = self.dir
                    && names.iter().all(|name| Path::new(name).is_relative())
                {
                    shown.0.push((
                        dir.join("").into_os_string().into_encoded_bytes(),
                        Vec::new(),
                    ));
                }
                From::Files(files, from)
            } else if input.is_dir() || list && named {
                From::Place(input)
            } else {
                self.report(&format!(
                    "Error: Unable to find any DICOM images in {from} (or subfolders 5 deep)"
                ));
                return self.nothing(file, &set, plain);
            }
        };
        let beside = resolve(self.dir, &wanted.outdir);
        shown.add(&beside, &wanted.outdir);
        let mut kept = Kept {
            beside: Folder::new(beside),
            shown: shown.clone(),
            names: wanted.options.sidecar != Sidecar::None
                || wanted.options.text
                || self.g.notices.reproduce(),
            named: false,
            used: false,
            images: Vec::new(),
        };
        let mut done = match &input {
            From::Place(input) => convert(input, &wanted.options, &mut kept),
            From::Files(files, name) => {
                convert_files(files, name.as_ref(), &wanted.options, &mut kept)
            }
        };
        if wanted.folder_in_name && kept.used {
            self.g
                .notices
                .add(&FS_2122, "the folder's name in dcm2niix's option f=");
        }
        if kept.named && self.g.notices.reproduce() {
            // (`errno` since: the next error of the program prints it)
            self.g.errno = ENOENT;
        }
        let messages = std::mem::take(&mut done.messages);
        self.niix_messages(&messages, Some(&done), &shown);
        self.g.notices.extend(std::mem::take(&mut done.notices));
        if done.status != 0 {
            let uneven = b"Unable to equalize slice distances";
            let planes = messages
                .iter()
                .any(|(_, line)| line.windows(uneven.len()).any(|w| w == uneven));
            let none = self.nothing(file, &set, plain)?;
            if planes && self.g.notices.fix() && wanted.options.stack == Stack::Always {
                self.report(
                    "(where the slices do not lie above one another, as those of a localizer in three planes, mri_convert --dcm2niix-no-ForceStackSameSeries makes a volume of each plane)",
                );
            }
            return Ok(none);
        }
        if let Some((series, _)) = kept.images.first()
            && self.g.notices.fix()
        {
            // the file of the first slice (`DICOMReadFirstDicomFile`; FS-2112)
            let file = done.files[series.files[0]].as_os_str().as_encoded_bytes();
            let file = String::from_utf8_lossy(&shown.line(file)).into_owned();
            self.g.dicom.reader.first_file = file;
        }
        let mut images = Vec::with_capacity(kept.images.len());
        for (series, image) in kept.images {
            images.push(self.given(series, image, &done));
        }
        if let Some(dump) = set.info_dump.as_ref().filter(|_| !plain) {
            let Some(first) = images.first() else {
                return self.nothing(file, &set, plain);
            };
            self.dump(dump, first, &set, &shown)?;
        }
        self.g.dicom.reader.niix.no_image = images.is_empty();
        if images.is_empty() {
            self.none(file);
        }
        if std::mem::replace(&mut self.g.dicom.reader.niix.converted, true) && !images.is_empty() {
            self.g.notices.add(
                &FS_2106,
                "a second DICOM series read in one run (FreeSurfer takes the first one's images again, their voxels freed)",
            );
            if self.g.notices.reproduce() {
                return Err(Fatal::Exit(134));
            }
        }
        Ok(Some(images))
    }

    /// The files a list names, one a line, as dcm2niix reads a list whose name ends in `.txt`.
    fn list(&mut self, list: &Path, name: &str) -> Option<Vec<String>> {
        if is_dicom(list) != Kind::No {
            self.report(&format!(
                "ERROR: {name} is a DICOM file, not a list of them"
            ));
            return None;
        }
        let text = self.list_text(list, name)?;
        let text = text.strip_suffix('\n').unwrap_or(&text);
        let lines = text.split('\n');
        let lines = lines.map(|line| line.strip_suffix('\r').unwrap_or(line));
        Some(lines.map(str::to_owned).collect())
    }

    /// The files of `--sdcmlist`: the last part of each name in the list, in the folder of `file`, which
    /// is added where the list has it not (`ReadSiemensSeries`).
    fn older_list(&mut self, name: &str, file: &str) -> Option<Vec<String>> {
        let text = self.list_text(&resolve(self.dir, name), name)?;
        let folder = fio_dirname(self.g, Some(file)).unwrap_or_default();
        let names = text
            .split_ascii_whitespace()
            .map(|name| fio_basename(Some(name), None).unwrap_or_default());
        let mut names: Vec<String> = names.collect();
        let own = fio_basename(Some(file), None).unwrap_or_default();
        if !names.contains(&own) {
            names.push(own);
        }
        let files = names.iter().map(|name| format!("{folder}/{name}"));
        Some(files.collect())
    }

    fn list_text(&mut self, list: &Path, name: &str) -> Option<String> {
        let Ok(text) = std::fs::read(list) else {
            self.report(&format!("ERROR: could not open {name} for reading"));
            return None;
        };
        if text.is_empty() {
            self.report(&format!("ERROR: no files found in {name}"));
            return None;
        }
        Some(String::from_utf8_lossy(&text).into_owned())
    }

    /// dcm2niix ended with an error, or gave no image to take information from.
    fn nothing(
        &mut self,
        file: &str,
        set: &Dcm2niix,
        plain: bool,
    ) -> Result<Option<Vec<Given>>, Fatal> {
        if let Some(dump) = set.info_dump.as_ref().filter(|_| !plain) {
            self.g.notices.add(
                &FS_2111,
                "--dcm2niix-info-dump of a series that gives no image",
            );
            if self.g.notices.reproduce() {
                // (the file is made before the first image is looked at)
                if let Ok(fp) = CFile::open(self.dir, dump, "w") {
                    fp.close();
                }
                return Err(Fatal::Exit(139));
            }
        }
        self.none(file);
        Ok(None)
    }

    /// FS-2110: FreeSurfer's programs end without a word.
    fn none(&mut self, file: &str) {
        self.g
            .notices
            .add(&FS_2110, "a DICOM file whose series gives no image");
        if self.g.notices.fix() {
            self.report(&format!("ERROR: no image could be made from {file}"));
        }
    }

    /// An image with what FreeSurfer keeps beside it.
    fn given(&mut self, series: Series, image: Image, done: &Converted) -> Given {
        let Image { header, voxels } = image;
        let begins = series.begins;
        // (as it was before the image told more of it; the echo is the image's own)
        let quiet = Prefs {
            freesurfer: true,
            defects: self.g.notices.mode(),
            ..Prefs::default()
        };
        let mut first = read_header(&done.files[begins], &quiet).header;
        if series.files.len() == 1 {
            let own = &series.header;
            (first.te, first.tr, first.echo_num) = (own.te, own.tr, own.echo_num);
        }
        let scales = self.scales(&series.files, &header, done);
        Given {
            header,
            voxels,
            first,
            endings: series.endings,
            gradients: series.gradients,
            scales,
            file: done.files[begins].clone(),
        }
    }

    /// The scale factor of every slice (`ascalefactors`): MGH's scanners multiply a slice's values
    /// before they save it and tell the factor in the file's comment.
    fn scales(&mut self, files: &[usize], h: &NiftiHeader, done: &Converted) -> Vec<f32> {
        let told: Vec<Option<f32>> = files
            .iter()
            .map(|&i| scale_factor(done.headers[i].image_comments.as_bytes()))
            .collect();
        if told.iter().all(Option::is_none) {
            return Vec::new();
        }
        let slices = h.slices();
        // As FreeSurfer keeps them: one after the other, of a series of several files only.
        let kept: Vec<f32> = if files.len() > 1 {
            told.iter().copied().flatten().collect()
        } else {
            Vec::new()
        };
        if told.len() == slices && kept.len() == slices {
            return kept;
        }
        let short = !kept.is_empty() && kept.len() < slices;
        self.g.notices.add(
            if short { &FS_2123 } else { &FS_2107 },
            format!(
                "scale factors in {} of the {} files of an image of {slices} slices",
                told.iter().flatten().count(),
                told.len()
            ),
        );
        if self.g.notices.reproduce() {
            let mut kept = kept;
            if short {
                kept.resize(slices, 1.0); // (memory contents there)
            }
            return kept;
        }
        // A file holds a slice, a volume or the whole image.
        let each = slices / told.len().max(1);
        (0..slices)
            .map(|k| {
                let file = if each * told.len() == slices {
                    told[k / each]
                } else {
                    told[0]
                };
                file.unwrap_or(1.0)
            })
            .collect()
    }

    /// What the series tells of itself, into the file of `--dcm2niix-info-dump`
    /// (`seriesInfoDump`, `DumpSiemensAscii`, `DumpSiemensAsciiAlt`).
    fn dump(
        &mut self,
        name: &str,
        image: &Given,
        set: &Dcm2niix,
        shown: &Shown,
    ) -> Result<(), Fatal> {
        let mut fp = match CFile::open(self.dir, name, "w") {
            Ok(fp) => fp,
            Err(e) => {
                self.g.errno = e;
                self.say(&format!("WARN: couldn't open {name} for write"));
                return Ok(());
            }
        };
        let d = &image.first;
        if !d.is_3d_acq && d.is_2d_acq {
            self.g.notices.add(
                &FS_2117,
                "AcquisitionType in the file of --dcm2niix-info-dump",
            );
        }
        let file = shown.line(image.file.as_os_str().as_encoded_bytes());
        let details = self.g.personal_details;
        fp.put_bytes(&information(d, &file, self.g.notices.fix(), details));
        if d.manufacturer != Manufacturer::Siemens {
            self.say(&format!("Not Siemens --{}--", maker(d.manufacturer)));
        } else if set.protocol {
            let Ok(bytes) = std::fs::read(&image.file) else {
                let file = String::from_utf8_lossy(&file);
                self.say(&format!("ERROR: could not open dicom file {file}"));
                return Err(Fatal::Exit(1));
            };
            fp.put_bytes(&without_details(protocol(&bytes, false), details));
            if set.protocol_alt {
                fp.put_bytes(&without_details(protocol(&bytes, true), details));
            }
        }
        fp.close();
        Ok(())
    }
}

/// The factor a file's comment tells: what dcm2niix keeps of the comment is 23 bytes.
fn scale_factor(comment: &[u8]) -> Option<f32> {
    let kept = &comment[..comment.len().min(23)];
    let told = kept.strip_prefix(SCALE_FACTOR)?;
    Some(atof(told.get(1..).unwrap_or(b"")) as f32)
}

/// FreeSurfer's own line for a file as it is stacked: `rest` is dcm2niix's, `<n> <path>`.
fn autoscale_line(rest: &[u8], done: &Converted) -> Vec<u8> {
    let rest = rest.strip_suffix(b"\n").unwrap_or(rest);
    let path = rest
        .iter()
        .position(|&b| b == b' ')
        .map_or(&b""[..], |at| &rest[at + 1..]);
    let file = done
        .files
        .iter()
        .position(|f| f.as_os_str().as_encoded_bytes() == path);
    let factor = file.and_then(|i| scale_factor(done.headers[i].image_comments.as_bytes()));
    let factor = cfmt::f(f64::from(factor.unwrap_or(1.0)), 6);
    [
        b"(verbose) load Image #",
        rest,
        format!(" (autoscale factor: {factor})\n").as_bytes(),
    ]
    .concat()
}

/// `mfrCode2Str`.
fn maker(m: Manufacturer) -> &'static str {
    match m {
        Manufacturer::Siemens => "SIEMENS",
        Manufacturer::Ge => "GE",
        Manufacturer::Philips => "PHILIPS",
        Manufacturer::Toshiba => "TOSHIBA",
        Manufacturer::Uih => "UIH",
        Manufacturer::Bruker => "BRUKER",
        Manufacturer::Hitachi => "HITACHI",
        Manufacturer::Canon => "CANON",
        Manufacturer::Mediso => "MEDISO",
        _ => "UNKNOWN",
    }
}

/// A Siemens protocol's text; [`PersonalDetails::Remove`]: without its own name, which is the element's
/// (0018,1030), and the UIDs in it (`tReferenceImage0`, `tFrameOfReference`), which hold the
/// examination's day.
fn without_details(text: Vec<u8>, details: PersonalDetails) -> Vec<u8> {
    if details == PersonalDetails::Keep {
        return text;
    }
    let is_uid = |v: &[u8]| {
        v.iter().all(|b| b.is_ascii_digit() || *b == b'.')
            && v.iter().filter(|&&b| b == b'.').count() > 3
    };
    let mut out = Vec::with_capacity(text.len());
    for line in text.split_inclusive(|&b| b == b'\n') {
        let named = line.starts_with(b"tProtocolName");
        let mut parts: Vec<&[u8]> = line.split(|&b| b == b'"').collect();
        let last = parts.len() - 1;
        for (n, part) in parts.iter_mut().enumerate() {
            if is_uid(part) || (named && n > 0 && n < last && !part.is_empty()) {
                *part = REMOVED.as_bytes();
            }
        }
        out.extend(parts.join(&b'"'));
    }
    out
}

/// `seriesInfoDump`'s text; what tells of the person as `details` says.
fn information(d: &DicomHeader, file: &[u8], fix: bool, details: PersonalDetails) -> Vec<u8> {
    let f = |v: f32| cfmt::f(f64::from(v), 6).into_bytes();
    let whole = |v: i64| v.to_string().into_bytes();
    let list = |v: &[f32], show: &dyn Fn(f32) -> Vec<u8>| -> Vec<u8> {
        let v: Vec<Vec<u8>> = v.iter().map(|&v| show(v)).collect();
        v.join(&b'\\')
    };
    let g = |v: f32| cfmt::g(f64::from(v), 6).into_bytes();
    let its = |text: &Text, element| detail(text.as_bytes(), element, details);
    let kind: &[u8] = if d.is_3d_acq {
        b"3D"
    } else if d.is_2d_acq && fix {
        b"2D"
    } else {
        b"unknown"
    };
    let lines: [(&str, Vec<u8>); 34] = [
        ("Manufacturer", maker(d.manufacturer).into()),
        ("ScannerModel", d.manufacturers_model_name.as_bytes().into()),
        ("SoftwareVersion", d.software_versions.as_bytes().into()),
        (
            "ScannerSerialNo",
            its(&d.device_serial_number, (0x0018, 0x1000)),
        ),
        ("Institution", its(&d.institution_name, (0x0008, 0x0080))),
        (
            "SeriesDescription",
            its(&d.series_description, (0x0008, 0x103e)),
        ),
        ("StudyUID", its(&d.study_instance_uid, (0x0020, 0x000d))),
        ("StudyDate", its(&d.study_date, (0x0008, 0x0020))),
        ("StudyTime", its(&d.study_time, (0x0008, 0x0030))),
        ("PatientName", its(&d.patient_name, (0x0010, 0x0010))),
        ("SeriesNo", whole(d.series_num)),
        ("ImageNo", whole(d.image_num.into())),
        ("AcquisitionType", kind.into()),
        ("ImageType", d.image_type.as_bytes().into()),
        ("ImagingFrequency", cfmt::f(d.imaging_frequency, 6).into()),
        ("PixelFrequency", f(d.pixel_bandwidth)),
        ("EchoNumber", whole(d.echo_num.into())),
        ("FieldStrength", f(d.field_strength)),
        ("PulseSequence", d.sequence_name.as_bytes().into()),
        ("ProtocolName", its(&d.protocol_name, (0x0018, 0x1030))),
        ("ScanningSequence", d.scanning_sequence.as_bytes().into()),
        ("PatientPosition", d.patient_orient.as_bytes().into()),
        ("FlipAngle", f(d.flip_angle)),
        ("EchoTime", f(d.te)),
        ("RepetitionTime", f(d.tr)),
        ("InversionTime", f(d.ti)),
        ("NPhaseEnc", whole(d.phase_encoding_steps.into())),
        ("PhaseEncDir", vec![d.phase_encoding_rc]),
        ("SliceDistance", f(d.z_spacing)),
        ("SliceThickness", f(d.z_thick)),
        ("PixelSpacing", list(&d.xyz_mm[1..3], &f)),
        ("NRows", whole(d.xyz_dim[2].into())),
        ("NCols", whole(d.xyz_dim[1].into())),
        ("BitsPerPixel", whole(d.bits_allocated.into())),
    ];
    let places = [
        ("ImageOrientation", list(&d.orient[1..7], &g)),
        ("ImagePosition", list(&d.patient_position[1..4], &f)),
        ("TransferSyntax", d.transfer_syntax.as_bytes().into()),
    ];
    let mut out = [b"###### ", file, b" ######\n"].concat();
    for (name, value) in lines.iter().chain(&places) {
        out.extend_from_slice(name.as_bytes());
        out.push(b' ');
        out.extend_from_slice(value);
        out.push(b'\n');
    }
    out
}

/// The text protocol of a Siemens file as the two dumps print it; `alt`: the one that ends where
/// another protocol begins, with every character that does not print as a new line.
fn protocol(file: &[u8], alt: bool) -> Vec<u8> {
    let (begin, end): (&[u8], &[u8]) = if alt {
        (b"### ASCCONV BEGIN #", b"### ASCCONV BEGIN ###")
    } else {
        (b"### ASCCONV BEGIN", b"### ASCCONV END ###")
    };
    let Some(at) = file.windows(begin.len()).position(|w| w == begin) else {
        return b"ERROR: this looks like a SIEMENS DICOM File,\n       but I can't find the start of the ASCII Header\n".to_vec();
    };
    let mut out = Vec::new();
    // (`fgets` with 10,000 bytes; a line is a C string)
    let lines = file[at..].split_inclusive(|&b| b == b'\n');
    for line in lines.flat_map(|l| l.chunks(PIECE - 1)) {
        let line = super::object::c_text(line);
        if line.starts_with(end) {
            break;
        }
        if alt {
            let shown = |&b: &u8| match b {
                0x08 => b' ',
                0x20..0x7f => b,
                _ => b'\n',
            };
            out.extend(line.iter().map(shown));
        } else {
            out.extend_from_slice(line);
        }
    }
    out
}

/// Linux's number for a file that is not there.
const ENOENT: i32 = 2;
/// `TMPSTRLEN`.
const PIECE: usize = 10_000;
