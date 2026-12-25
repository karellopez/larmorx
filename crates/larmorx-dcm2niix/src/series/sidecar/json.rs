// SPDX-License-Identifier: Apache-2.0 AND BSD-3-Clause
//! The sidecar's lines (`json_Str`, `json_StrList`, `json_Float`, `json_FloatNotNan`, `json_Bool`,
//! `nii_dicom_batch.cpp`), in the order and with the digits of the original.
//!
//! Corrected, the text is always JSON: texts are escaped, a value that is no number is left out, and
//! every key comes once.

use larmorx_core::cfmt;
use larmorx_core::defects::{self, Notices};

use crate::message::{Messages, text};
use crate::series::letters::is_utf8;
use crate::{Prefs, Text, tags};

/// The longest text the original has room for, escaped.
const ROOM: usize = 2048;

/// The keys whose values come from an element that may identify a person: whether one does, the list of
/// `--personal-details remove` says ([`Prefs::removes`]).
const SOURCES: [(&str, u32); 26] = [
    ("AccessionNumber", tags::ACCESSION_NUMBER),
    ("AcquisitionDateTime", tags::ACQUISITION_DATE_TIME),
    ("AcquisitionTime", tags::ACQUISITION_TIME),
    ("DeviceSerialNumber", tags::DEVICE_SERIAL_NUMBER),
    ("ImageComments", tags::IMAGE_COMMENTS),
    ("InstitutionAddress", tags::INSTITUTION_ADDRESS),
    ("InstitutionName", tags::INSTITUTION_NAME),
    (
        "InstitutionalDepartmentName",
        tags::INSTITUTIONAL_DEPARTMENT_NAME,
    ),
    ("PatientAge", tags::PATIENT_AGE),
    ("PatientBirthDate", tags::PATIENT_BIRTH_DATE),
    ("PatientID", tags::PATIENT_ID),
    ("PatientName", tags::PATIENT_NAME),
    ("PatientSex", tags::PATIENT_SEX),
    ("PatientSize", tags::PATIENT_SIZE),
    ("PatientWeight", tags::PATIENT_WEIGHT),
    ("ProcedureStepDescription", tags::PROCEDURE_STEP_DESCRIPTION),
    ("ProtocolName", tags::PROTOCOL_NAME),
    ("Quadruped", tags::ANATOMICAL_ORIENTATION_TYPE),
    ("ReferringPhysicianName", tags::REFERRING_PHYSICIAN_NAME),
    ("SeriesDescription", tags::SERIES_DESCRIPTION),
    ("SeriesInstanceUID", tags::SERIES_INSTANCE_UID),
    ("StationName", tags::STATION_NAME),
    ("StudyDescription", tags::STUDY_DESCRIPTION),
    ("StudyID", tags::STUDY_ID),
    ("StudyInstanceUID", tags::STUDY_INSTANCE_UID),
    ("TimeZero", tags::ACQUISITION_TIME),
];

/// A sidecar while it is put together.
pub(super) struct Json<'a> {
    entries: Vec<(String, Vec<u8>)>,
    prefs: &'a Prefs,
    pub log: &'a mut Messages,
    pub notices: &'a mut Notices,
}

fn control(b: u8) -> bool {
    b < b' '
}

/// One character as UTF-8, taken for ISO 8859-1.
fn latin(b: u8, out: &mut Vec<u8>) {
    if b < 0x80 {
        out.push(b);
    } else {
        out.extend([0xc0 | (b >> 6), 0x80 | (b & 0x3f)]);
    }
}

impl<'a> Json<'a> {
    pub fn new(prefs: &'a Prefs, log: &'a mut Messages, notices: &'a mut Notices) -> Json<'a> {
        Json {
            entries: Vec::new(),
            prefs,
            log,
            notices,
        }
    }

    /// Bytes taken for ISO 8859-1, as UTF-8.
    pub fn latin1(bytes: &[u8]) -> Vec<u8> {
        let mut out = Vec::with_capacity(bytes.len());
        bytes.iter().for_each(|&b| latin(b, &mut out));
        out
    }

    /// Whether a key is not to stand in the sidecar.
    fn removes(&self, key: &str) -> bool {
        let source = SOURCES.iter().find(|(its, _)| *its == key);
        source.is_some_and(|&(_, tag)| self.prefs.removes(tag))
    }

    /// A key with its value as it is to stand in the file.
    pub fn raw(&mut self, key: &str, value: impl Into<Vec<u8>>) {
        if self.removes(key) {
            return;
        }
        self.entries.push((key.to_owned(), value.into()));
    }

    /// The bytes of a text between its quotes.
    pub fn escaped(&mut self, bytes: &[u8]) -> Vec<u8> {
        if bytes.iter().any(|&b| control(b)) {
            self.notices.add(
                &defects::DCM_64,
                "a text with control characters in the sidecar",
            );
        }
        let utf8 = !bytes.is_ascii() && is_utf8(bytes);
        if utf8 {
            self.notices
                .add(&defects::DCM_65, "a text in UTF-8 in the sidecar");
        }
        let fix = self.notices.fix();
        let mut out = Vec::with_capacity(bytes.len());
        if utf8 && fix {
            let whole = String::from_utf8_lossy(bytes);
            let whole = whole.strip_suffix('\u{fffd}').unwrap_or(&whole);
            for c in whole.bytes() {
                match c {
                    b'"' | b'\\' => out.extend([b'\\', c]),
                    _ if control(c) => short(c, &mut out),
                    _ => out.push(c),
                }
            }
            return out;
        }
        for &b in bytes {
            match b {
                b'"' | b'\\' => out.extend([b'\\', b]),
                _ if control(b) && fix => short(b, &mut out),
                1..=7 => {}
                b'\t' => out.extend(b"\\9"),
                0x0b => out.extend(b"\\\\"),
                8..=13 => short(b, &mut out),
                _ => latin(b, &mut out),
            }
        }
        if out.len() >= ROOM {
            self.notices
                .add(&defects::DCM_66, "a text of the sidecar that is too long");
        }
        out
    }

    /// A text, where there is one.
    pub fn text(&mut self, key: &str, value: &Text) {
        if value.is_empty() || self.removes(key) {
            return;
        }
        let mut line = vec![b'"'];
        line.extend(self.escaped(value.as_bytes()));
        line.push(b'"');
        self.raw(key, line);
    }

    /// Fixed words.
    pub fn word(&mut self, key: &str, value: &str) {
        self.raw(key, format!("\"{value}\""));
    }

    /// Several texts of which the original escapes nothing.
    pub fn words(&mut self, key: &str, values: &[Vec<u8>]) {
        let odd = |b: &u8| control(*b) || matches!(b, b'"' | b'\\' | 128..);
        if values.iter().flatten().any(odd) {
            self.notices.add(
                &defects::DCM_64,
                "a list of texts with quotes or characters that are not ASCII",
            );
        }
        let mut line = b"[\"".to_vec();
        for (i, value) in values.iter().enumerate() {
            if i > 0 {
                line.extend(b"\", \"");
            }
            if self.notices.fix() {
                let value = self.escaped(value);
                line.extend(value);
            } else {
                line.extend(value);
            }
        }
        line.extend(b"\"]");
        self.raw(key, line);
    }

    /// Whether a number can stand in the file.
    fn allowed(&mut self, v: f64) -> bool {
        if v.is_finite() {
            return true;
        }
        self.notices
            .add(&defects::DCM_69, "a value of the sidecar that is no number");
        self.notices.reproduce()
    }

    /// A number (`%g`).
    pub fn number(&mut self, key: &str, v: f64) {
        self.number_of(key, v, 6);
    }

    pub fn number_of(&mut self, key: &str, v: f64, digits: usize) {
        if self.allowed(v) {
            self.raw(key, cfmt::g(v, digits));
        }
    }

    /// A number above 0; one that is none is told.
    pub fn positive(&mut self, key: &str, v: f64) {
        self.positive_of(key, v, 6);
    }

    pub fn positive_of(&mut self, key: &str, v: f64, digits: usize) {
        if !v.is_finite() {
            self.log
                .warning(text!["\t\"", key, "\": ", cfmt::g(v, digits), ",\n"]);
        } else if v > 0.0 {
            self.raw(key, cfmt::g(v, digits));
        }
    }

    /// A number (kept as a `float`) unless it was not told.
    pub fn known(&mut self, key: &str, v: f64) {
        if !v.is_nan() {
            self.number(key, f64::from(v as f32));
        }
    }

    pub fn whole(&mut self, key: &str, v: i64) {
        self.raw(key, v.to_string());
    }

    /// A whole number above 0.
    pub fn count(&mut self, key: &str, v: i32) {
        if v > 0 {
            self.whole(key, i64::from(v));
        }
    }

    pub fn flag(&mut self, key: &str, v: bool) {
        self.raw(key, if v { "true" } else { "false" });
    }

    /// Numbers, one a line. `whole`: whether none is missing.
    pub fn list(&mut self, key: &str, values: &[f64], whole: bool) {
        if values.iter().any(|v| !self.allowed(*v)) {
            return;
        }
        let mut line = String::from("[\n");
        for (i, v) in values.iter().enumerate() {
            if i > 0 {
                line += ",\n";
            }
            line += "\t\t";
            line += &cfmt::g(*v, 6);
        }
        if !whole {
            // The original stops after the comma.
            self.notices.add(
                &defects::DCM_69,
                "a list of the sidecar with an end missing",
            );
            if self.notices.reproduce() && !values.is_empty() {
                line += ",\n";
            }
        }
        line += "\t]";
        self.raw(key, line);
    }

    /// The file's text.
    pub fn finish(mut self) -> Vec<u8> {
        let last = |entries: &[(String, Vec<u8>)], i: usize| {
            entries[i + 1..].iter().all(|(key, _)| *key != entries[i].0)
        };
        let kept: Vec<bool> = (0..self.entries.len())
            .map(|i| last(&self.entries, i))
            .collect();
        if kept.contains(&false) {
            self.notices
                .add(&defects::DCM_68, "a key of the sidecar that comes twice");
            if self.notices.fix() {
                let mut keep = kept.into_iter();
                self.entries.retain(|_| keep.next().unwrap_or(true));
            }
        }
        let mut out = b"{\n".to_vec();
        for (i, (key, value)) in self.entries.iter().enumerate() {
            if i > 0 {
                out.extend(b",\n");
            }
            out.extend(format!("\t\"{key}\": ").bytes());
            out.extend(value);
        }
        out.extend(b"\n}\n");
        out
    }
}

/// A control character as JSON wants it.
fn short(b: u8, out: &mut Vec<u8>) {
    match b {
        8 => out.extend(b"\\b"),
        b'\t' => out.extend(b"\\t"),
        b'\n' => out.extend(b"\\n"),
        12 => out.extend(b"\\f"),
        b'\r' => out.extend(b"\\r"),
        _ => out.extend(format!("\\u{b:04x}").bytes()),
    }
}

#[cfg(test)]
mod tests {
    use larmorx_core::defects::UpstreamDefects::{self, Fix, Reproduce};

    use super::*;

    /// The text of a sidecar put together by `what`, and the defects that mattered.
    fn made(mode: UpstreamDefects, what: impl FnOnce(&mut Json)) -> (String, Vec<&'static str>) {
        let (mut log, mut notices) = (Messages::default(), Notices::new(mode));
        let prefs = Prefs::default();
        let mut json = Json::new(&prefs, &mut log, &mut notices);
        what(&mut json);
        let text = json.finish();
        let ids = notices.as_slice().iter().map(|n| n.defect.id).collect();
        (String::from_utf8_lossy(&text).into_owned(), ids)
    }

    fn of(mode: UpstreamDefects, value: &[u8]) -> (String, Vec<&'static str>) {
        let (text, ids) = made(mode, |json| json.text("K", &Text::from_c(value)));
        let value = text.strip_prefix("{\n\t\"K\": \"").unwrap();
        (value.strip_suffix("\"\n}\n").unwrap().to_owned(), ids)
    }

    #[test]
    fn texts() {
        for (value, theirs, ours, ids) in [
            (
                &b"a \"b\" \\c"[..],
                "a \\\"b\\\" \\\\c",
                "a \\\"b\\\" \\\\c",
                vec![],
            ),
            (b"a\tb\r\n", "a\\9b\\r\\n", "a\\tb\\r\\n", vec!["DCM-64"]),
            (
                b"a\x07b\x1bc\x0b",
                "ab\x1bc\\\\",
                "a\\u0007b\\u001bc\\u000b",
                vec!["DCM-64"],
            ),
            (b"Caf\xe9", "Caf\u{e9}", "Caf\u{e9}", vec![]),
            ("Café".as_bytes(), "Caf\u{c3}\u{a9}", "Café", vec!["DCM-65"]),
            // Cut within its last character.
            (
                &"Café é".as_bytes()[..7],
                "Caf\u{c3}\u{a9} \u{c3}",
                "Café ",
                vec!["DCM-65"],
            ),
        ] {
            assert_eq!(of(Reproduce, value), (theirs.to_owned(), ids.clone()));
            assert_eq!(of(Fix, value), (ours.to_owned(), ids));
        }
    }

    #[test]
    fn numbers() {
        let what = |json: &mut Json| {
            json.positive("a", 0.0);
            json.positive("b", 1.0 / 3.0);
            json.number("c", f64::INFINITY);
            json.list("d", &[1.0, 2.5], false);
            json.whole("b", 7);
            json.known("e", f64::NAN);
            json.known("f", 0.1);
        };
        let theirs = "{\n\t\"b\": 0.333333,\n\t\"c\": inf,\n\t\"d\": [\n\t\t1,\n\t\t2.5,\n\t],\n\t\"b\": 7,\n\t\"f\": 0.1\n}\n";
        let ours = "{\n\t\"d\": [\n\t\t1,\n\t\t2.5\t],\n\t\"b\": 7,\n\t\"f\": 0.1\n}\n";
        let (text, ids) = made(Reproduce, what);
        assert_eq!((text.as_str(), ids), (theirs, vec!["DCM-69", "DCM-68"]));
        let (text, ids) = made(Fix, what);
        assert_eq!((text.as_str(), ids), (ours, vec!["DCM-69", "DCM-68"]));
    }
}
