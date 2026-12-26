// SPDX-License-Identifier: Apache-2.0 AND BSD-3-Clause
//! An image's name from the pattern asked for and what differs between the images of a series
//! (`nii_createFilename`, `nii_dicom_batch.cpp`).

use std::cell::Cell;
use std::ffi::OsString;
use std::path::{MAIN_SEPARATOR, Path, PathBuf};

use larmorx_core::cfmt;
use larmorx_core::defects::{self, Notices};

use super::letters::{letters, plain};
use super::output::with;
use super::sidecar::dataset;
use super::{Conflict, Format, Options};
use crate::code::Manufacturer;
use crate::csa::whole;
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
    /// Where `out` has a `_` that stands for one letter.
    kept: Vec<usize>,
    given: Given,
    notices: &'a mut Notices,
    /// The dataset's folder and whether it has functional images (`%h`, `%v`).
    dataset: Option<(Vec<Vec<u8>>, bool)>,
}

/// The folders a study's description stands for (ReproIn's way): `^`, or before the first of them
/// `_`, between them; without hyphens.
fn study_folders(description: &Text) -> Vec<Vec<u8>> {
    let mut caret = false;
    let between = |&b: &u8| {
        caret |= b == b'^';
        b == b'^' || (b == b'_' && !caret)
    };
    let parts = description.as_bytes().split(between);
    let without = |part: &[u8]| part.iter().copied().filter(|&b| b != b'-').collect();
    parts.map(without).collect()
}

impl Namer<'_> {
    /// A part of the name: words of its own, or a text with letters of every alphabet.
    fn put(&mut self, bytes: impl AsRef<[u8]>) {
        let (out, kept) = (&mut self.out, &mut self.kept);
        letters(bytes.as_ref(), self.notices, &mut |b| {
            if b.is_none() {
                kept.push(out.len());
            }
            out.push(b.unwrap_or(b'_'));
        });
    }

    /// The pattern with its codes filled in.
    fn fill(&mut self, pattern: &[u8], log: &mut Messages) {
        let mut rest = pattern;
        while let Some((&c, after)) = rest.split_first() {
            rest = after;
            if !c.is_ascii() {
                let text = pattern.len() - after.len() - 1..;
                let text = &pattern[text];
                let len = text.iter().take_while(|b| !b.is_ascii()).count();
                self.put(&text[..len]);
                rest = &text[len..];
                continue;
            }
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
                        if i32::try_from(number).is_err() {
                            self.notices
                                .add(&defects::DCM_103, "a series' number in an image's name");
                        }
                        if self.notices.reproduce() {
                            self.put(format!("{:0width$}", number as i32));
                        } else {
                            self.put(format!("{number:0width$}"));
                        }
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
    /// folders of a file's own control characters 7).
    fn told(&mut self, text: &Text) {
        let bytes = text.as_bytes();
        if bytes.contains(&FOLDER) {
            self.notices
                .add(&defects::DCM_72, "a control character in an image's name");
        }
        let fix = self.notices.fix();
        let name = |&b: &u8| if b == FOLDER && fix { b'_' } else { b };
        self.put(bytes.iter().map(name).collect::<Vec<_>>());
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
                self.guessed(code == b'V', log);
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
            b'U' if self.options.rename => self.put(d.acquisition_num.to_string()),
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
                self.put(format!("wt{}", whole(f64::from(d.patient_weight).round())));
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

    /// `%h`: a BIDS name with its folders. `%v`: the same in folders named by the study, the person's
    /// number for the subject.
    fn guessed(&mut self, by_study: bool, log: &mut Messages) {
        let d = self.d;
        let or_one = |s: &[u8]| {
            if s.is_empty() {
                b"1".to_vec()
            } else {
                s.to_vec()
            }
        };
        let mut subject = or_one(self.options.bids_subject.as_bytes());
        let mut of_study = Vec::new();
        if by_study {
            of_study = study_folders(&d.study_description);
            let mut number = d.patient_id.clone();
            number.retain(|b| b != b'-');
            subject = or_one(number.as_bytes());
        }
        let subject = [b"sub-", subject.as_slice()].concat();
        let session = [
            b"ses-",
            or_one(self.options.bids_session.as_bytes()).as_slice(),
        ]
        .concat();
        log.out(text![&subject, "<<<:::\n"]);
        let folder = &d.csa.bids_data_type;
        self.dataset = Some((of_study, folder.contains("func")));
        if folder.is_empty() {
            self.put("Unknown");
            self.put([FOLDER]);
            self.put(format!("{}_", d.series_num));
            self.told(&d.protocol_name);
            return;
        }
        self.given.unique = true;
        for part in [subject.as_slice(), &session, folder.as_bytes()] {
            self.put(part);
            self.put([FOLDER]);
        }
        self.put([subject.as_slice(), &session].join(&b'_'));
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
fn endings(d: &DicomHeader, options: &Options, given: &Given) -> Vec<(Vec<u8>, bool)> {
    let mut out: Vec<(Vec<u8>, bool)> = Vec::new();
    let add = options.name_endings && !given.unique;
    let mut tell = |s: Vec<u8>| out.push((s, true));
    if add && !given.coil && d.is_coil_varies {
        tell([b"_c", d.coil_name.as_bytes()].concat());
    }
    if add && d.number_of_tr > 1 && d.tr > 0.0 {
        out.push((format!("_r{}", cfmt::g(f64::from(d.tr), 6)).into(), false));
    }
    let mut tell = |s: Vec<u8>| out.push((s, true));
    if add && !given.echo && (d.is_multi_echo || d.echo_num > 1) {
        tell(if d.echo_num < 1 && d.te > 0.0 {
            format!("_e{}", cfmt::g(f64::from(d.te), 6)).into()
        } else {
            format!("_e{}", d.echo_num).into()
        });
    }
    if d.is_non_parallel_slices && !given.image {
        tell(format!("_i{:05}", d.image_num).into());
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
    let mut tell = |s: Vec<u8>| out.push((s, true));
    if add && d.asl_flags == 0 && d.trigger_delay_time >= 1.0 && d.manufacturer != Manufacturer::Ge
    {
        let delay = whole(f64::from((d.trigger_delay_time as f32).round()));
        tell(format!("_t{delay}").into());
    }
    if d.is_raw_data_storage {
        out.push(("_Raw".into(), false));
    }
    if d.is_grayscale_softcopy_presentation_state {
        out.push(("_PS".into(), false));
    }
    out
}

/// The name a series' image is written under, without folder and extension: what the pattern and the
/// header give, with characters no system refuses. `ending`: whether the pattern's own `.dcm` stays (the
/// original takes it out for the files of a folder only).
pub(super) fn file_name(
    d: &DicomHeader,
    options: &Options,
    parent: &[u8],
    ending: bool,
    log: &mut Messages,
    notices: &mut Notices,
) -> Named {
    let mut namer = Namer {
        d,
        options,
        parent,
        out: Vec::new(),
        kept: Vec::new(),
        given: Given::default(),
        notices,
        dataset: None,
    };
    let (pattern, dcm) = pattern(&options.name);
    namer.fill(pattern, log);
    let endings = endings(d, options, &namer.given);
    for (ending, _) in &endings {
        namer.put(ending);
    }
    if dcm && ending {
        namer.put(".dcm");
    }
    let mut name = namer.out;
    if name.is_empty() {
        name = b"dcm2nii_invalidName".to_vec();
    }
    if name[0] == b'.' {
        name[0] = b'_';
    }
    let mut name = allowed(&name, &namer.kept);
    let notices = namer.notices;
    let dataset = namer.dataset.map(|(folders, functional)| {
        let folder = study_path(&folders, notices);
        if !folder.is_empty() {
            let ends = folder.ends_with(MAIN_SEPARATOR);
            let between = if ends {
                ""
            } else {
                std::path::MAIN_SEPARATOR_STR
            };
            name = format!("{folder}{between}{name}");
        }
        (folder, functional)
    });
    let told = endings.into_iter().filter(|e| e.1).map(|e| e.0);
    let mut told = told.collect::<Vec<_>>().concat();
    if notices.fix() && !told.is_ascii() {
        // (A coil's name in a damaged file: with the letters the image's own name has.)
        let mut plain = Vec::new();
        letters(&told, notices, &mut |b| plain.push(b.unwrap_or(b'_')));
        told = plain;
    }
    Named {
        name,
        endings: String::from_utf8_lossy(&told).into_owned(),
        dataset,
    }
}

/// The pattern a call's `-f` stands for, and whether it ended with `.dcm`.
pub(super) fn pattern(name: &str) -> (&[u8], bool) {
    let pattern = name.as_bytes();
    let cut = pattern.len().saturating_sub(4);
    let dcm = pattern[cut..].eq_ignore_ascii_case(b".dcm");
    let pattern = if dcm { &pattern[..cut] } else { pattern };
    if pattern.is_empty() {
        (b"T%t_N%n_S%s", dcm)
    } else {
        (pattern, dcm)
    }
}

/// The path the images of a made-up scan would have (`nii_createDummyFilename`).
pub fn example(options: &Options, log: &mut Messages, notices: &mut Notices) -> String {
    let text = Text::from;
    let d = DicomHeader {
        patient_name: text("John_Doe"),
        patient_id: text("ID123"),
        accession_number: text("ID123"),
        image_comments: text("imgComments"),
        study_date: text("1/1/1977"),
        study_time: text("11:11:11"),
        protocol_name: text("MPRAGE"),
        series_description: text("T1_mprage"),
        sequence_name: text("T1"),
        scanning_sequence: text("tfl3d1_ns"),
        ..DicomHeader::default()
    };
    let name = file_name(&d, options, b"myFolder", true, log, notices);
    // The original makes the folders of the name, and a data set's files, where it is run, and looks there
    // for files of that name.
    if name.name.contains(MAIN_SEPARATOR) || name.dataset.is_some() {
        notices.add(&defects::DCM_97, "an example of the names");
    }
    if notices.fix() {
        return name.name;
    }
    if let Some((folder, functional)) = &name.dataset {
        let folder = Path::new(folder);
        make_folders(folder);
        for (file, text) in dataset(*functional, false) {
            if !folder.join(file).is_file() {
                let _ = std::fs::write(folder.join(file), text);
            }
        }
    }
    let kinds = (options.conflict, options.format);
    match path_in(Path::new(""), &name.name, kinds, log, notices) {
        Some(path) => path.to_string_lossy().into_owned(),
        None => "/usr/myFolder/dicom.dcm".into(),
    }
}

/// A name without the characters a system may refuse; of several `_` in a row one stays, and each of
/// those that stand for a letter (`kept`: where they are).
fn allowed(name: &[u8], kept: &[usize]) -> String {
    let mut out: Vec<u8> = Vec::with_capacity(name.len());
    let mut kept = kept.iter().copied().peekable();
    let mut blank = false;
    for (i, &b) in name.iter().enumerate() {
        if kept.next_if_eq(&i).is_some() {
            out.push(b'_');
            blank = false;
            continue;
        }
        let b = match b {
            b'\\' | b'/' | b' ' | b'<' | b'>' | b':' | b';' | b'"' | b'$' | b'*' | b'|' | b'?'
            | b'`' => b'_',
            FOLDER => MAIN_SEPARATOR as u8,
            _ => plain(b),
        };
        let b = if (32..128).contains(&b) { b } else { b'_' };
        if b != b'_' || !blank {
            out.push(b);
        }
        blank = b == b'_';
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// The path of a study's folders. The original takes the description as it is, so that one with
/// `..` leaves the output's folder; here its parts are names every system takes.
fn study_path(folders: &[Vec<u8>], notices: &mut Notices) -> String {
    let mut name = |part: &Vec<u8>| {
        let mut kept = Vec::new();
        letters(part, notices, &mut |b| kept.push(b.unwrap_or(b'_')));
        let kept = kept.into_iter().map(|b| {
            let b = plain(b);
            if (32..127).contains(&b) && !b"\\/<>:;\"$*|?`".contains(&b) {
                char::from(b)
            } else {
                '_'
            }
        });
        let kept: String = kept.collect();
        kept.trim_end_matches([' ', '.']).to_owned()
    };
    let parts = folders.iter().map(&mut name);
    let parts = parts.filter(|p| !p.is_empty()).collect::<Vec<_>>();
    let clean = parts.join(std::path::MAIN_SEPARATOR_STR);
    let raw = folders.join(&(MAIN_SEPARATOR as u8));
    if raw != clean.as_bytes() {
        notices.add(
            &defects::DCM_72,
            "a study's description in the path of the images",
        );
        if notices.reproduce() {
            // (Bytes that are no UTF-8 are taken for ISO 8859-1: a name every system can make.)
            let latin = |raw: Vec<u8>| raw.into_iter().map(char::from).collect();
            return String::from_utf8(raw).unwrap_or_else(|e| latin(e.into_bytes()));
        }
    }
    clean
}

/// A name and the endings that keep it apart from the others of its series.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Named {
    pub name: String,
    pub endings: String,
    /// The folder of the BIDS dataset the name belongs to (within the output's), and whether it has
    /// functional images.
    pub dataset: Option<(String, bool)>,
}

/// The endings the original looks for before it writes an image.
const SEEN: [&str; 4] = [".nii", ".nii.gz", ".nrrd", ".nhdr"];

fn there(path: &Path, kinds: &[&str]) -> bool {
    let mut paths = kinds.iter().map(|kind| with(path, kind));
    paths.any(|path| std::fs::File::open(path).is_ok())
}

/// The path of the image `name` in a folder.
pub(super) fn joined(folder: &Path, name: &str) -> PathBuf {
    let mut path = OsString::from(folder);
    let ends = folder.as_os_str().as_encoded_bytes().last() == Some(&(MAIN_SEPARATOR as u8));
    if !folder.as_os_str().is_empty() && !ends && !name.starts_with(MAIN_SEPARATOR) {
        path.push(MAIN_SEPARATOR.to_string());
    }
    path.push(name);
    path.into()
}

/// The path of an image named `name` in `folder`, whose own folders are made; what is there
/// already is left, replaced or avoided. `None`: nothing is to be written.
pub(super) fn path_in(
    folder: &Path,
    name: &str,
    (conflict, format): (Conflict, Format),
    log: &mut Messages,
    notices: &mut Notices,
) -> Option<PathBuf> {
    let path = joined(folder, name);
    if name.contains(MAIN_SEPARATOR)
        && let Some(parent) = path.parent()
    {
        make_folders(parent);
    }
    // MGH and JNIfTI files of the same name: the original writes over them.
    let own = format.endings();
    let (unseen, fix) = (Cell::new(false), notices.fix());
    let taken = |path: &Path| {
        let other = !SEEN.contains(&own[0]) && there(path, &own);
        unseen.set(unseen.get() || other);
        there(path, &SEEN) || (other && fix)
    };
    let free = file_free(&path, conflict, &taken, log, notices);
    if unseen.get() {
        notices.add(&defects::DCM_85, "an image whose name another one has");
    }
    if conflict == Conflict::Overwrite && notices.fix() {
        for kind in own {
            let _ = std::fs::remove_file(with(&path, kind));
        }
    }
    free
}

/// A path that is not taken: `path` or one with a letter behind it.
pub(super) fn file_free(
    path: &Path,
    conflict: Conflict,
    taken: &dyn Fn(&Path) -> bool,
    log: &mut Messages,
    notices: &mut Notices,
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
            let mut free = free.into_iter().find(|p| !taken(p));
            if free.is_none() {
                notices.add(&defects::DCM_124, "more than 26 images of one name");
                if notices.fix() {
                    let two = ('a'..='z').flat_map(|a| ('a'..='z').map(move |b| format!("{a}{b}")));
                    let more = std::iter::once("z".to_owned()).chain(two);
                    free = more.map(|m| with(path, &m)).find(|p| !taken(p));
                }
            }
            if free.is_none() {
                log.error(text!["Too many NIFTI images with the name ", shown, "\n"]);
            }
            free
        }
    }
}

/// Makes a folder and those above it, for this user alone (the original's mode 0700).
pub(super) fn make_folders(folder: &Path) {
    let mut maker = std::fs::DirBuilder::new();
    maker.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut maker, 0o700);
    let _ = maker.create(folder);
}

#[cfg(test)]
mod tests {
    use larmorx_core::defects::UpstreamDefects::{Fix, Reproduce};

    use super::*;

    #[test]
    fn folders_of_a_study() {
        for (told, theirs, ours, same) in [
            ("lab^my_study", "lab/my_study", "lab/my_study", true),
            ("lab_my-study", "lab/mystudy", "lab/mystudy", true),
            ("..^..^etc", "../../etc", "etc", false),
            ("a:b_ c.", "a:b/ c.", "a_b/ c", false),
            ("", "", "", true),
        ] {
            let folders = study_folders(&Text::from(told));
            for (mode, want) in [(Reproduce, theirs), (Fix, ours)] {
                let mut notices = Notices::new(mode);
                let path = study_path(&folders, &mut notices);
                assert_eq!(path.replace(MAIN_SEPARATOR, "/"), want);
                assert_eq!(notices.as_slice().is_empty(), same);
            }
        }
    }

    /// What damaged files give a name's endings, for FreeSurfer too: a coil's name with a letter that is
    /// none in UTF-8, a trigger time beyond every whole number of 32 bits.
    #[test]
    fn endings_of_damaged_files() {
        let d = DicomHeader {
            is_coil_varies: true,
            coil_name: Text::from_c(b"HE1-\xff"),
            trigger_delay_time: 1e12,
            manufacturer: Manufacturer::Siemens,
            ..DicomHeader::default()
        };
        let options = Options {
            name: "o".into(),
            ..Options::default()
        };
        for (mode, wanted) in [
            (Fix, "_cHE1-y_t-2147483648"),
            (Reproduce, "_cHE1-\u{fffd}_t-2147483648"),
        ] {
            let (mut log, mut notices) = (Messages::default(), Notices::new(mode));
            let named = file_name(&d, &options, b"", true, &mut log, &mut notices);
            assert_eq!(named.endings, wanted);
            assert_eq!(named.name, "o_cHE1-y_t-2147483648");
        }
    }
}
