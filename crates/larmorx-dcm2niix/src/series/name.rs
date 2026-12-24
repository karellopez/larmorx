// SPDX-License-Identifier: Apache-2.0 AND BSD-3-Clause
//! An image's name from the pattern asked for and what differs between the images of a series
//! (`nii_createFilename`, `nii_dicom_batch.cpp`).

use std::ffi::OsString;
use std::path::{MAIN_SEPARATOR, Path, PathBuf};

use larmorx_core::cfmt;

use super::output::with;
use super::{Conflict, Options};
use crate::code::Manufacturer;
use crate::message::{Messages, text};
use crate::{DicomHeader, Text};

/// Stands for a folder's separator while the characters no name may have are taken out.
const FOLDER: u8 = 7;

/// A maker's name, short and whole.
fn maker(m: Manufacturer) -> [&'static str; 2] {
    match m {
        Manufacturer::Bruker => ["Br", "Bruker"],
        Manufacturer::Ge => ["GE", "GE"],
        Manufacturer::Toshiba => ["To", "Toshiba"],
        Manufacturer::Canon => ["Ca", "Canon"],
        Manufacturer::Uih => ["UI", "UIH"],
        Manufacturer::Philips => ["Ph", "Philips"],
        Manufacturer::Siemens => ["Si", "Siemens"],
        Manufacturer::Mediso => ["Me", "Mediso"],
        Manufacturer::MrSolutions => ["MR", "MRsolutions"],
        Manufacturer::Hyperfine => ["Hy", "Hyperfine"],
        Manufacturer::Unknown | Manufacturer::Hitachi => ["NA", "NA"],
    }
}

/// Which parts the pattern gives already.
#[derive(Debug, Default)]
struct Given {
    coil: bool,
    echo: bool,
    series: bool,
    image: bool,
    /// The name is one of its own without more.
    unique: bool,
}

/// What a header and the options give a name.
struct Namer<'a> {
    d: &'a DicomHeader,
    options: &'a Options,
    /// The folder of the files, without its path.
    parent: &'a [u8],
    out: Vec<u8>,
    given: Given,
}

impl Namer<'_> {
    fn put(&mut self, bytes: impl AsRef<[u8]>) {
        self.out.extend_from_slice(bytes.as_ref());
    }

    /// The pattern with its codes filled in.
    fn fill(&mut self, pattern: &[u8], log: &mut Messages) {
        let mut rest = pattern;
        while let Some((&c, after)) = rest.split_first() {
            rest = after;
            if c != b'%' {
                self.put([if c == b'/' || c == b'\\' { FOLDER } else { c }]);
                continue;
            }
            let code = rest.first().map_or(b'P', u8::to_ascii_uppercase);
            rest = rest.get(1..).unwrap_or_default();
            if code.is_ascii_digit() {
                let width = usize::from(code - b'0');
                for wanted in *b"SRY" {
                    let next = rest.first().map(u8::to_ascii_uppercase);
                    if next == Some(wanted) && (wanted != b'Y' || self.d.raw_data_run_number >= 0) {
                        let number = self.number(wanted);
                        self.put(format!("{number:0width$}"));
                        rest = &rest[1..];
                    }
                }
                continue;
            }
            self.code(code, log);
        }
    }

    fn number(&mut self, code: u8) -> i64 {
        match code {
            b'S' => {
                self.given.series = true;
                self.d.series_num
            }
            b'R' => {
                self.given.image = true;
                i64::from(self.d.image_num)
            }
            _ => i64::from(self.d.raw_data_run_number),
        }
    }

    fn code(&mut self, code: u8, log: &mut Messages) {
        let d = self.d;
        let text: &Text = match code {
            b'A' => {
                self.given.coil = true;
                &d.coil_name
            }
            b'B' => &d.image_base_name,
            b'C' => &d.image_comments,
            b'D' => &d.series_description,
            b'G' => &d.accession_number,
            b'I' => &d.patient_id,
            b'J' => &d.series_instance_uid,
            b'K' => &d.study_instance_uid,
            b'L' => &d.procedure_step_description,
            b'N' => &d.patient_name,
            b'O' => {
                self.given.unique |= !d.instance_uid.is_empty();
                &d.instance_uid
            }
            b'P' => {
                if d.protocol_name.is_empty() {
                    log.warning(text![
                        "Unable to append protocol name (0018,1030) to filename (it is empty).\n"
                    ]);
                }
                &d.protocol_name
            }
            b'Q' => &d.scanning_sequence,
            b'X' => &d.study_id,
            b'Z' => &d.sequence_name,
            _ => return self.other(code, log),
        };
        self.told(text);
    }

    /// A text of the file: what stands for a folder comes from the pattern alone (the original makes
    /// folders of a file's own control characters).
    fn told(&mut self, text: &Text) {
        let bytes = text.as_bytes().iter();
        self.out
            .extend(bytes.map(|&b| if b == FOLDER { b'_' } else { b }));
    }

    fn other(&mut self, code: u8, log: &mut Messages) {
        let d = self.d;
        match code {
            b'E' => {
                self.given.echo = true;
                self.put(d.echo_num.to_string());
            }
            b'F' => self.put(self.parent),
            b'H' | b'V' => {
                log.warning(text![
                    "hazardous (%h) or volatile (%v) bids naming experimental\n"
                ]);
                self.guessed(log);
                if code == b'V' {
                    self.put(maker(d.manufacturer)[1]);
                }
            }
            b'M' => self.put(maker(d.manufacturer)[0]),
            b'R' | b'S' => {
                let number = self.number(code);
                self.put(number.to_string());
            }
            b'T' => self.put(cfmt::f(d.date_time, 0)),
            b'U' => {
                self.put(d.acquisition_num.to_string());
                log.warning(text![
                    "'%u' in output filename can be misleading (issue 526)\n"
                ]);
            }
            b'W' => {
                self.put("dob");
                self.told(&d.patient_birth_date);
                self.put([b'g', d.patient_sex]);
                self.put(format!("wt{}", d.patient_weight.round() as i32));
                if d.institution_name.contains("Richland") {
                    self.put("R");
                }
            }
            b'Y' if d.raw_data_run_number >= 0 => {
                // (Written twice, as in the original.)
                let number = d.raw_data_run_number.to_string();
                self.put(number.repeat(2));
            }
            _ => {}
        }
    }

    /// `%h`: a BIDS name with its folders.
    fn guessed(&mut self, log: &mut Messages) {
        let d = self.d;
        let or_one = |s: &str| {
            if s.is_empty() {
                "1".to_owned()
            } else {
                s.to_owned()
            }
        };
        let subject = format!("sub-{}", or_one(&self.options.bids_subject));
        let session = format!("ses-{}", or_one(&self.options.bids_session));
        log.out(text![subject.as_str(), "<<<:::\n"]);
        let folder = &d.csa.bids_data_type;
        if folder.is_empty() {
            self.put("Unknown");
            self.put([FOLDER]);
            self.put(format!("{}_", d.series_num));
            self.told(&d.protocol_name);
            return;
        }
        self.given.unique = true;
        for part in [subject.as_bytes(), session.as_bytes(), folder.as_bytes()] {
            self.put(part);
            self.put([FOLDER]);
        }
        self.put(format!("{subject}_{session}"));
        if folder.contains("func") {
            self.put("_task-");
            let task = &d.csa.bids_task;
            self.put(if task.is_empty() {
                b"rest"
            } else {
                task.as_bytes()
            });
        }
        self.put(d.csa.bids_entity_suffix.as_bytes());
    }
}

/// The endings that keep the images of one series apart (`_e2`, `_ph`, ...), and which of them
/// FreeSurfer is told.
fn endings(d: &DicomHeader, options: &Options, given: &Given) -> Vec<(String, bool)> {
    let mut out: Vec<(String, bool)> = Vec::new();
    let add = options.name_endings && !given.unique;
    let mut tell = |s: String| out.push((s, true));
    if add && !given.coil && d.is_coil_varies {
        tell(format!("_c{}", d.coil_name));
    }
    if add && d.number_of_tr > 1 && d.tr > 0.0 {
        out.push((format!("_r{}", cfmt::g(f64::from(d.tr), 6)), false));
    }
    let mut tell = |s: String| out.push((s, true));
    if add && !given.echo && (d.is_multi_echo || d.echo_num > 1) {
        tell(if d.echo_num < 1 && d.te > 0.0 {
            format!("_e{}", cfmt::g(f64::from(d.te), 6))
        } else {
            format!("_e{}", d.echo_num)
        });
    }
    if d.is_non_parallel_slices && !given.image {
        tell(format!("_i{:05}", d.image_num));
    }
    if add && d.has_imaginary {
        tell("_imaginary".into());
    }
    if add && d.has_real {
        tell(
            if d.is_real_phase_map_hz {
                "_fieldmaphz"
            } else {
                "_real"
            }
            .into(),
        );
    }
    if add && d.has_phase {
        tell("_ph".into());
        if d.has_magnitude {
            out.push(("Mag".into(), false));
        }
    }
    let mut tell = |s: String| out.push((s, true));
    if add && d.asl_flags == 0 && d.trigger_delay_time >= 1.0 && d.manufacturer != Manufacturer::Ge
    {
        let delay = (d.trigger_delay_time as f32).round() as i32;
        tell(format!("_t{delay}"));
    }
    if d.is_raw_data_storage {
        out.push(("_Raw".into(), false));
    }
    if d.is_grayscale_softcopy_presentation_state {
        out.push(("_PS".into(), false));
    }
    out
}

/// A letter for each accented one of ISO 8859-1.
fn plain(b: u8) -> u8 {
    match b {
        192..=198 => b'A',
        199 => b'C',
        200..=203 => b'E',
        204..=207 => b'I',
        208 => b'D',
        209 => b'N',
        210..=214 | 216..=220 => b'O',
        215 => b'x',
        221 => b'Y',
        224..=230 => b'a',
        231 => b'c',
        232..=235 => b'e',
        236..=239 => b'i',
        240 | 242..=246 | 248 => b'o',
        241 => b'n',
        249..=252 => b'u',
        253 | 255 => b'y',
        _ => b,
    }
}

/// The name a series' image is written under, without folder and extension: what the pattern and the
/// header give, with characters no system refuses.
pub(super) fn file_name(
    d: &DicomHeader,
    options: &Options,
    parent: &[u8],
    log: &mut Messages,
) -> Named {
    let mut namer = Namer {
        d,
        options,
        parent,
        out: Vec::new(),
        given: Given::default(),
    };
    let pattern = options.name.as_bytes();
    let cut = pattern.len().saturating_sub(4);
    let pattern = if pattern[cut..].eq_ignore_ascii_case(b".dcm") {
        &pattern[..cut]
    } else {
        pattern
    };
    let pattern = if pattern.is_empty() {
        b"T%t_N%n_S%s"
    } else {
        pattern
    };
    namer.fill(pattern, log);
    let endings = endings(d, options, &namer.given);
    for (ending, _) in &endings {
        namer.put(ending);
    }
    let mut name = namer.out;
    if name.is_empty() {
        name = b"dcm2nii_invalidName".to_vec();
    }
    if name[0] == b'.' {
        name[0] = b'_';
    }
    let mut out: Vec<u8> = Vec::with_capacity(name.len());
    for b in name {
        let b = match b {
            b'\\' | b'/' | b' ' | b'<' | b'>' | b':' | b';' | b'"' | b'$' | b'*' | b'|' | b'?'
            | b'`' => b'_',
            FOLDER => MAIN_SEPARATOR as u8,
            _ => plain(b),
        };
        let b = if (32..128).contains(&b) { b } else { b'_' };
        if b != b'_' || out.last() != Some(&b'_') {
            out.push(b);
        }
    }
    let told = endings.into_iter().filter(|e| e.1).map(|e| e.0);
    Named {
        name: String::from_utf8_lossy(&out).into_owned(),
        endings: told.collect(),
    }
}

/// A name and the endings that keep it apart from the others of its series.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Named {
    pub name: String,
    pub endings: String,
}

fn taken(path: &Path) -> bool {
    let kinds = [".nii", ".nii.gz", ".nrrd", ".nhdr"];
    kinds
        .iter()
        .any(|kind| std::fs::File::open(with(path, kind)).is_ok())
}

/// The path of an image named `name` in `folder`, whose own folders are made; what is there
/// already is left, replaced or avoided. `None`: nothing is to be written.
pub(super) fn path_in(
    folder: &Path,
    name: &str,
    conflict: Conflict,
    log: &mut Messages,
) -> Option<PathBuf> {
    let mut path = OsString::from(folder);
    let ends = folder.as_os_str().as_encoded_bytes().last() == Some(&(MAIN_SEPARATOR as u8));
    if !folder.as_os_str().is_empty() && !ends && !name.starts_with(MAIN_SEPARATOR) {
        path.push(MAIN_SEPARATOR.to_string());
    }
    path.push(name);
    let path = PathBuf::from(path);
    if name.contains(MAIN_SEPARATOR)
        && let Some(parent) = path.parent()
    {
        make_folders(parent);
    }
    file_free(&path, conflict, &taken, log)
}

/// A path that is not taken: `path` or one with a letter behind it.
pub(super) fn file_free(
    path: &Path,
    conflict: Conflict,
    taken: &dyn Fn(&Path) -> bool,
    log: &mut Messages,
) -> Option<PathBuf> {
    let shown = path.as_os_str().as_encoded_bytes();
    if !taken(path) {
        return Some(path.into());
    }
    match conflict {
        Conflict::Skip => {
            log.warning(text!["Skipping existing file named ", shown, "\n"]);
            None
        }
        Conflict::Overwrite => {
            log.warning(text![
                "Overwriting existing file with the name ",
                shown,
                "\n"
            ]);
            for kind in [
                ".nii", ".nii.gz", ".nrrd", ".nhdr", ".raw.gz", ".json", ".bval", ".bvec",
            ] {
                let _ = std::fs::remove_file(with(path, kind));
            }
            Some(path.into())
        }
        Conflict::AddLetter => {
            // (z is tried and given up, as in the original.)
            let free = ('a'..='y').map(|letter| with(path, &letter.to_string()));
            let free = free.into_iter().find(|p| !taken(p));
            if free.is_none() {
                log.error(text!["Too many NIFTI images with the name ", shown, "\n"]);
            }
            free
        }
    }
}

/// Makes a folder and those above it, for this user alone (the original's mode 0700).
fn make_folders(folder: &Path) {
    let mut maker = std::fs::DirBuilder::new();
    maker.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut maker, 0o700);
    let _ = maker.create(folder);
}
