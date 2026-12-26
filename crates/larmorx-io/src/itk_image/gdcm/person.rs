// SPDX-License-Identifier: Apache-2.0
//! The elements of a DICOM file that identify a person, for those who ask that they are not
//! written into the files an image is converted to ([`larmorx_core::personal`]).
//!
//! ITK keeps every public element of a DICOM file in the image's dictionary, and its writers of
//! formats with room for one (NRRD, MetaImage, HDF5) write it. By default so does larmorx.
//!
//! What is taken out is said here and nowhere else, for every program (dcm2niix's port and FreeSurfer's
//! DICOM readers ask [`identifies_person`]): by the element's group ([`GROUPS`]), by its
//! value representation in DICOM's dictionary ([`REPRESENTATIONS`]: names, dates, times, long
//! texts), by both ([`SPOKEN`]: every text and identifier of a trial, a procedure, a specimen or a
//! report) and one by one ([`ELEMENTS`]). Together they hold what DICOM's Basic Application Level
//! Confidentiality Profile (PS 3.15, annex E) takes out, as GDCM's anonymizer lists it.
//!
//! The names under which other formats keep such things go with them ([`NAMES`]).
//!
//! It is no full anonymisation: a face stays in the voxels; a name typed into another element, or
//! into the file's name, is not found.

use super::super::dictionary::Dictionary;
use super::vr::{Tag, Vr, entry, public};

/// Groups that speak of nothing else: the patient, the request of the study, the visit.
const GROUPS: [u16; 3] = [0x0010, 0x0032, 0x0038];

/// Names of persons, dates, times and long free texts.
const REPRESENTATIONS: [Vr; 5] = [Vr::PN, Vr::DA, Vr::TM, Vr::DT, Vr::LT];

/// Groups of a clinical trial, and of the procedure with its orders, specimens and reports: what is
/// written there in words (an address, a telephone number, why the examination was asked for) or
/// identifies something goes; numbers and code words (the scales of the values, a dose) stay.
const SPOKEN: [u16; 2] = [0x0012, 0x0040];
const TEXTS: [Vr; 7] = [Vr::LO, Vr::SH, Vr::ST, Vr::UT, Vr::UI, Vr::AE, Vr::UR];

/// Texts of these groups that say nothing of a person: how the file was made anonymous before, and
/// the name of a table of values.
const HARMLESS: [u32; 2] = [0x0012_0063, 0x0040_9210];

/// The others, group and element as one number: places, numbers and identifiers.
const ELEMENTS: [u32; 57] = [
    0x0002_0003, // Media Storage SOP Instance UID (the image's, once more)
    0x0002_0016, // Source Application Entity Title
    0x0008_0014, // Instance Creator UID
    0x0008_0018, // SOP Instance UID
    0x0008_0050, // Accession Number
    0x0008_0054, // Retrieve AE Title
    0x0008_0055, // Station AE Title
    0x0008_0058, // Failed SOP Instance UID List
    0x0008_0080, // Institution Name
    0x0008_0081, // Institution Address
    0x0008_0092, // Referring Physician's Address
    0x0008_0094, // Referring Physician's Telephone Numbers
    0x0008_0201, // Timezone Offset From UTC
    0x0008_1000, // Network ID
    0x0008_1010, // Station Name
    0x0008_1030, // Study Description
    0x0008_103e, // Series Description
    0x0008_1040, // Institutional Department Name
    0x0008_1080, // Admitting Diagnoses Description
    0x0008_1088, // Pyramid Description
    0x0008_1155, // Referenced SOP Instance UID
    0x0008_1167, // Multi-frame Source SOP Instance UID
    0x0008_1195, // Transaction UID
    0x0008_2111, // Derivation Description
    0x0008_3010, // Irradiation Event UID
    0x0008_3012, // Radiopharmaceutical Administration Event UID
    0x0018_1000, // Device Serial Number
    0x0018_1002, // Device UID
    0x0018_1003, // Device ID
    0x0018_1004, // Plate ID
    0x0018_1005, // Generator ID
    0x0018_1007, // Cassette ID
    0x0018_1008, // Gantry ID
    0x0018_1009, // Unique Device Identifier
    0x0018_1010, // Secondary Capture Device ID
    0x0018_1011, // Hardcopy Creation Device ID
    0x0018_1030, // Protocol Name
    0x0018_1400, // Acquisition Device Processing Description
    0x0018_1803, // NTP Source Address
    0x0018_2042, // Target UID
    0x0018_700a, // Detector ID
    0x0018_9185, // Respiratory Motion Compensation Technique Description
    0x0018_9423, // Acquisition Protocol Name
    0x0018_991a, // Instruction Performance Comment
    0x0018_9937, // Requested Series Description
    0x0018_a003, // Contribution Description
    0x0020_000d, // Study Instance UID
    0x0020_000e, // Series Instance UID
    0x0020_0010, // Study ID
    0x0020_0027, // Pyramid Label
    0x0020_0052, // Frame of Reference UID
    0x0020_0200, // Synchronization Frame of Reference UID
    0x0020_0242, // SOP Instance UID of Concatenation Source
    0x0020_9161, // Concatenation UID
    0x0088_0140, // Storage Media File-set UID
    0x3006_0024, // Referenced Frame of Reference UID
    0x3006_00c2, // Related Frame of Reference UID
];

/// The names of other formats: GE's slices ([`super::super::ge`]), and what MINC keeps of a study
/// (its variable `patient` goes whole).
const NAMES: [&str; 14] = [
    "ITK_PatientID",
    "ITK_ExperimentDate",
    "study:start_time",
    "study:study_id",
    "study:serial_no",
    "study:institution",
    "study:department",
    "study:station_id",
    "study:referring_physician",
    "study:attending_physician",
    "study:radiologist",
    "study:operator",
    "study:admitting_diagnosis",
    "study:procedure",
];

/// Whether the dictionary's `key` names such an element: `gggg|eeee`, as ITK writes DICOM's tags,
/// `dicom_0xgggg:el_0xeeee`, as MINC's converter keeps them, or one of [`NAMES`].
fn identifies(key: &[u8]) -> bool {
    if key.starts_with(b"patient:") || NAMES.iter().any(|n| n.as_bytes() == key) {
        return true;
    }
    let number = |s: &[u8]| {
        let digits = s.len() == 4 && s.iter().all(u8::is_ascii_hexdigit);
        let s = std::str::from_utf8(s).ok().filter(|_| digits)?;
        u16::from_str_radix(s, 16).ok()
    };
    let minc = |k: &[u8]| -> Option<(u16, u16)> {
        let (group, element) = k.strip_prefix(b"dicom_0x")?.split_at_checked(4)?;
        Some((number(group)?, number(element.strip_prefix(b":el_0x")?)?))
    };
    let itk = |k: &[u8]| -> Option<(u16, u16)> {
        let (group, element) = k.split_at_checked(4)?;
        Some((number(group)?, number(element.strip_prefix(b"|")?)?))
    };
    let Some((group, element)) = itk(key).or_else(|| minc(key)) else {
        return false;
    };
    identifies_person(group, element)
}

/// Whether a DICOM file's public element identifies a person: the list of
/// `--personal-details remove` ([`larmorx_core::personal`]). Private elements are not looked up: what is
/// in them, nobody but their maker knows.
pub fn identifies_person(group: u16, element: u16) -> bool {
    let (number, vr) = (
        u32::from(group) << 16 | u32::from(element),
        entry(Tag(group, element)).vr,
    );
    GROUPS.contains(&group)
        || REPRESENTATIONS.contains(&vr)
        || ELEMENTS.contains(&number)
        || SPOKEN.contains(&group) && TEXTS.contains(&vr) && !HARMLESS.contains(&number)
}

/// Every such element of DICOM's dictionary, with the letters of its value representation.
pub fn identifying_elements() -> Vec<(u16, u16, &'static str)> {
    // (behind the letters stands the number of the values)
    let all = public().map(|(Tag(group, element), word)| (group, element, &word[..2]));
    all.filter(|&(group, element, _)| identifies_person(group, element))
        .collect()
}

/// The dictionary without the elements that identify a person; `None` where it has none.
pub(in super::super) fn without(dictionary: &Dictionary) -> Option<Dictionary> {
    if !dictionary.iter().any(|(k, _)| identifies(k)) {
        return None;
    }
    let mut out = Dictionary::new();
    for (k, v) in dictionary.iter().filter(|(k, _)| !identifies(k)) {
        out.set(k, v.clone());
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Everything the confidentiality profile takes out, as `gdcmAnonymizer.cxx` lists it (but
    /// its two sequences, which ITK does not keep).
    #[test]
    fn the_profiles_elements_are_all_taken_out() {
        for key in "0008|0014 0008|0018 0008|0050 0008|0080 0008|0081 0008|0090 0008|0092 0008|0094 \
                    0008|1010 0008|1030 0008|103e 0008|1040 0008|1048 0008|1050 0008|1060 0008|1070 \
                    0008|1080 0008|1155 0008|2111 0010|0010 0010|0020 0010|0030 0010|0032 0010|0040 \
                    0010|1000 0010|1001 0010|1010 0010|1020 0010|1030 0010|1090 0010|2160 0010|2180 \
                    0010|21b0 0010|4000 0018|1000 0018|1030 0020|000d 0020|000e 0020|0010 0020|0052 \
                    0020|0200 0020|4000 0040|a124 0088|0140 3006|0024 3006|00c2 patient:full_name \
                    study:operator dicom_0x0010:el_0x0010 dicom_0x0008:el_0x0020 ITK_PatientID"
            .split_whitespace()
        {
            assert!(identifies(key.as_bytes()), "{key}");
        }
    }

    /// Texts and identifiers of a trial, an order or a report, wherever they stand (2026-12-25: an
    /// address and a telephone number were still told).
    #[test]
    fn what_a_trial_or_an_order_says_in_words_is_taken_out() {
        for key in "0012|0010 0012|0021 0012|0051 0012|0071 0012|0081 0040|0012 0040|0512 0040|0551 \
                    0040|1002 0040|1004 0040|1005 0040|1102 0040|1103 0040|2001 0040|2010 0040|4036 \
                    0040|a027 0040|a160 0040|a171 0018|1010 0018|700a 0018|9937 0018|a003"
            .split_whitespace()
        {
            assert!(identifies(key.as_bytes()), "{key}");
        }
    }

    #[test]
    fn what_describes_the_image_stays() {
        let others = "0008|0008 0008|0016 0008|0060 0008|0070 0018|0050 0018|0081 0020|0032 0020|0037 \
                      0028|0010 0028|1053 0012|0062 0012|0063 0040|9210 0040|9224 0040|9225 0040|0302 0018|0024 10|0010 0010,0010 modality 0010|001g \
                      study:modality acquisition:repetition_time dicom_0x0028:el_0x0010 history";
        for key in others.split_whitespace().chain([""]) {
            assert!(!identifies(key.as_bytes()), "{key}");
        }
        let mut d = Dictionary::new();
        d.text("0008|0060", "MR");
        assert_eq!(without(&d), None);
        d.text("0010|0010", "Phantom^Made");
        d.text("0008|0020", "20200102");
        let kept = without(&d).expect("a name and a date");
        assert_eq!(kept.len(), 1);
        assert_eq!(kept.get_text("0008|0060"), Some(&b"MR"[..]));
    }
}
