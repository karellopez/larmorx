// SPDX-License-Identifier: Apache-2.0
//! What a call asks for that tells whom an image shows, for `--personal-details remove`
//! ([`larmorx_core::personal`]). What identifies a person is said in one place for every program,
//! [`identifies_person`]; here is only which element each code of a name stands for.

use larmorx_io::itk_image::identifies_person;

use super::Options;
use super::name::pattern;
use crate::tags;

/// The images' names where none are asked for: the program's own without the examination's date.
pub const NAME_WITHOUT_DATE: &str = "%f_%p_%s";

/// The codes of a name that stand for an element of the files, and what it is.
const CODES: [(u8, u32, &str); 17] = [
    (b'A', tags::RECEIVE_COIL_NAME, "the coil's name"),
    (b'C', tags::IMAGE_COMMENTS, "the image's comment"),
    (b'D', tags::SERIES_DESCRIPTION, "the series' description"),
    (b'G', tags::ACCESSION_NUMBER, "the accession number"),
    (b'I', tags::PATIENT_ID, "the person's number"),
    (b'J', tags::SERIES_INSTANCE_UID, "the series' UID"),
    (b'K', tags::STUDY_INSTANCE_UID, "the study's UID"),
    (
        b'L',
        tags::PROCEDURE_STEP_DESCRIPTION,
        "the step's description",
    ),
    (b'N', tags::PATIENT_NAME, "the person's name"),
    (
        b'O',
        tags::MEDIA_STORAGE_SOP_INSTANCE_UID,
        "the image's UID",
    ),
    (b'P', tags::PROTOCOL_NAME, "the protocol's name"),
    (b'Q', tags::SCANNING_SEQUENCE, "the kind of sequence"),
    (b'T', tags::STUDY_DATE, "the examination's date and time"),
    (b'V', tags::PATIENT_ID, "the person's number as a folder"),
    (
        b'W',
        tags::PATIENT_BIRTH_DATE,
        "the person's birth date, sex and weight",
    ),
    (b'X', tags::STUDY_ID, "the study's number"),
    (b'Z', tags::SEQUENCE_NAME, "the sequence's name"),
];

/// The codes that a name may have all the same: what was measured, in the words the scanner's staff gave it.
/// They are on the list, and no sidecar tells them, but an image has to be called something.
const WHAT_WAS_MEASURED: [u8; 3] = [b'D', b'L', b'P'];

/// The codes of a pattern (`%n`), each as it is written.
fn codes(pattern: &[u8]) -> impl Iterator<Item = u8> {
    let mut bytes = pattern.iter().copied();
    std::iter::from_fn(move || {
        bytes.find(|&b| b == b'%')?;
        bytes.next()
    })
}

/// What the code `code` of a name tells of the person; `None`: nothing, or what a name may tell.
fn forbidden(code: u8) -> Option<&'static str> {
    let (_, tag, what) = CODES.iter().find(|(c, ..)| *c == code)?;
    let listed = identifies_person(*tag as u16, (tag >> 16) as u16);
    (listed && !WHAT_WAS_MEASURED.contains(&code)).then_some(what)
}

/// What the options ask for of the person, one text for each.
pub fn personal(options: &Options) -> Vec<String> {
    let mut asked: Vec<String> = Vec::new();
    // (An empty name stands for one with the person's.)
    for code in codes(pattern(&options.name).0) {
        if let Some(what) = forbidden(code.to_ascii_uppercase()) {
            let text = format!("%{} in the images' names ({what})", char::from(code));
            if !asked.contains(&text) {
                asked.push(text);
            }
        }
    }
    for (is, what) in [
        (
            !options.anonymous && options.sidecar.written(),
            "sidecars that are not anonymous (-ba n)",
        ),
        (
            options.text,
            "text files with the person's name and birth date (-t y)",
        ),
        (
            options.rename,
            "copies of the DICOM files with all they tell (-r y)",
        ),
    ] {
        if is {
            asked.push(what.to_owned());
        }
    }
    asked
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::series::Sidecar;

    /// The list decides which codes a name may not have, but for what was measured.
    #[test]
    fn codes_follow_the_list() {
        let codes: Vec<u8> = (b'A'..=b'Z').filter(|&c| forbidden(c).is_some()).collect();
        assert_eq!(codes, b"CGIJKNOTVWX");
        for code in WHAT_WAS_MEASURED {
            let (_, tag, _) = CODES.iter().find(|(c, ..)| *c == code).unwrap();
            assert!(identifies_person(*tag as u16, (tag >> 16) as u16));
        }
    }

    #[test]
    fn what_a_call_asks_for() {
        let of = |name: &str| {
            personal(&Options {
                name: name.into(),
                ..Options::default()
            })
        };
        for harmless in [NAME_WITHOUT_DATE, "%4s.%d", "a%", "%4n", "%%n"] {
            assert_eq!(of(harmless), [""; 0], "{harmless}");
        }
        assert_eq!(
            of("%p_%N/%t%n%N"),
            [
                "%N in the images' names (the person's name)",
                "%t in the images' names (the examination's date and time)",
                "%n in the images' names (the person's name)",
            ]
        );
        assert_eq!(of(""), of("%t%n"));
        assert_eq!(of(".dcm").len(), 2);
        let mut options = Options {
            name: "%s".into(),
            anonymous: false,
            ..Options::default()
        };
        assert!(personal(&options).is_empty());
        options.sidecar = Sidecar::Beside;
        (options.text, options.rename) = (true, true);
        assert_eq!(personal(&options).len(), 3);
    }
}
