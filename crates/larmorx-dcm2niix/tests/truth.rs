// SPDX-License-Identifier: Apache-2.0
//! Against what the files themselves say, where dcm2niix is no measure: nothing of the person in an
//! anonymous sidecar, the times that corrections of motion and distortion read, Philips' values.

#[path = "shared/made.rs"]
#[allow(dead_code)]
mod made;

use std::path::Path;

use larmorx_core::defects::UpstreamDefects;
use larmorx_core::miniz::{InflateStream, MZ_DEFAULT_WINDOW_BITS, MZ_FINISH, MZ_STREAM_END};
use larmorx_core::zlib::crc32;
use larmorx_dcm2niix::Prefs;
use larmorx_dcm2niix::series::{Folder, Memory, Options, Sidecar, convert};
use made::{Rng, Writer, tag};

const PLAIN: Writer = Writer {
    big: false,
    explicit: true,
};

type Element = (u32, &'static [u8; 2], Vec<u8>);

fn text(group: u32, element: u32, vr: &'static [u8; 2], value: &str) -> Element {
    (tag(group, element), vr, value.as_bytes().to_vec())
}

fn short(group: u32, element: u32, value: u16) -> Element {
    (tag(group, element), b"US", value.to_le_bytes().to_vec())
}

/// Writes a file of elements; one given again takes the place of the first.
fn write(path: &Path, elements: Vec<Element>, frames: &[Vec<u8>]) {
    let mut kept: Vec<Element> = Vec::new();
    for e in elements {
        kept.retain(|k| k.0 != e.0);
        kept.push(e);
    }
    kept.sort_by_key(|e| (e.0 & 0xffff, e.0 >> 16));
    let mut meta = PLAIN.element(tag(2, 3), b"UI", b"1.2.3.4");
    meta.extend(PLAIN.element(tag(2, 0x10), b"UI", b"1.2.840.10008.1.2.1"));
    let mut out = vec![0; 128];
    out.extend(b"DICM");
    let len = (meta.len() as u32).to_le_bytes();
    out.extend(PLAIN.element(tag(2, 0), b"UL", &len));
    out.extend(meta);
    let voxels = kept.pop().unwrap();
    for (tag, vr, value) in kept {
        out.extend(PLAIN.element(tag, vr, &value));
    }
    if !frames.is_empty() {
        out.extend(PLAIN.sequence(&mut Rng(1), tag(0x5200, 0x9230), frames));
    }
    out.extend(PLAIN.element(voxels.0, voxels.1, &voxels.2));
    std::fs::write(path, out).unwrap();
}

/// A slice of 4 x 4 voxels.
fn slice(maker: &str, z: usize) -> Vec<Element> {
    let mut out = vec![
        text(8, 8, b"CS", "ORIGINAL\\PRIMARY\\M\\ND"),
        text(8, 0x20, b"DA", "20240102"),
        text(8, 0x22, b"DA", "20240102"),
        text(8, 0x30, b"TM", "101010"),
        text(8, 0x60, b"CS", "MR"),
        text(8, 0x70, b"LO", maker),
        text(0x18, 0x20, b"CS", "EP\\GR"),
        text(0x18, 0x23, b"CS", "2D"),
        text(0x18, 0x50, b"DS", "3"),
        text(0x18, 0x80, b"DS", "2000"),
        text(0x18, 0x81, b"DS", "30"),
        text(0x18, 0x1020, b"LO", "syngo MR B17"),
        text(0x18, 0x1030, b"LO", "bold"),
        text(0x18, 0x1312, b"CS", "COL"),
        text(0x18, 0x5100, b"CS", "HFS"),
        text(0x20, 0xd, b"UI", "1.2.3"),
        text(0x20, 0xe, b"UI", "1.2.3.7"),
        text(0x20, 0x11, b"IS", "7"),
        text(0x20, 0x13, b"IS", &(z + 1).to_string()),
        text(0x20, 0x32, b"DS", &format!("0\\0\\{}", 3 * z)),
        text(0x20, 0x37, b"DS", "1\\0\\0\\0\\1\\0"),
        text(0x28, 4, b"CS", "MONOCHROME2"),
        text(0x28, 0x30, b"DS", "3\\3"),
    ];
    for (element, value) in [
        (2, 1),
        (0x10, 4),
        (0x11, 4),
        (0x100, 16),
        (0x101, 16),
        (0x103, 0),
    ] {
        out.push(short(0x28, element, value));
    }
    out.push((tag(0x7fe0, 0x10), b"OW", vec![1; 32]));
    out
}

/// The sidecars of a folder.
fn sidecars(folder: &Path, options: &Options) -> Vec<String> {
    let options = Options {
        sidecar: Sidecar::Beside,
        ..options.clone()
    };
    let mut memory = Memory::default();
    let done = convert(folder, &options, &mut memory);
    let its = memory.sidecars.into_iter();
    let its = its.map(|(_, text)| String::from_utf8(text).unwrap());
    let its: Vec<String> = its.collect();
    assert!(!its.is_empty(), "{:?}", done.messages);
    its
}

/// The value of a key, its blanks taken out.
fn value(sidecar: &str, key: &str) -> Option<String> {
    let at = sidecar.find(&format!("\n\t\"{key}\": "))? + key.len() + 6;
    let rest = &sidecar[at..];
    let end = rest.find("\n\t\"").or_else(|| rest.find("\n}"))?;
    let value: String = rest[..end].split_whitespace().collect();
    Some(value.trim_end_matches(',').to_owned())
}

fn numbers(sidecar: &str, key: &str) -> Vec<f64> {
    let value = value(sidecar, key).unwrap_or_else(|| panic!("no {key}: {sidecar}"));
    let value = value.trim_matches(['[', ']']);
    value.split(',').map(|v| v.parse().unwrap()).collect()
}

/// What DICOM's own profile for de-identification (PS3.15, table E.1-1) names of the person, those who
/// treated them, the visit and its dates: group, element, representation, a value found nowhere else.
const PERSON: [(u32, u32, &[u8; 2], &str); 44] = [
    (0x08, 0x12, b"DA", "20011122"),
    (0x08, 0x20, b"DA", "20011123"),
    (0x08, 0x21, b"DA", "20011124"),
    (0x08, 0x22, b"DA", "20011125"),
    (0x08, 0x23, b"DA", "20011126"),
    (0x08, 0x2a, b"DT", "20011127101112.5"),
    (0x08, 0x18, b"UI", "1.9.81"),
    (0x08, 0x50, b"SH", "ZZACCESSION"),
    (0x08, 0x90, b"PN", "Zzreferring^A"),
    (0x08, 0x92, b"ST", "Zzreferrers road"),
    (0x08, 0x1048, b"PN", "Zzrecord^B"),
    (0x08, 0x1050, b"PN", "Zzperforming^C"),
    (0x08, 0x1060, b"PN", "Zzreading^D"),
    (0x08, 0x1070, b"PN", "Zzoperator^E"),
    (0x10, 0x10, b"PN", "Zzpatient^F"),
    (0x10, 0x20, b"LO", "ZZ-ID-1"),
    (0x10, 0x30, b"DA", "19010203"),
    (0x10, 0x32, b"TM", "030405"),
    (0x10, 0x40, b"CS", "F"),
    (0x10, 0x1000, b"LO", "ZZOTHERID"),
    (0x10, 0x1001, b"PN", "Zzothername^G"),
    (0x10, 0x1005, b"PN", "Zzbirthname^H"),
    (0x10, 0x1010, b"AS", "087Y"),
    (0x10, 0x1020, b"DS", "1.7713"),
    (0x10, 0x1030, b"DS", "71.371"),
    (0x10, 0x1040, b"LO", "Zzhome street"),
    (0x10, 0x1060, b"PN", "Zzmother^I"),
    (0x10, 0x1090, b"LO", "ZZRECORDNUMBER"),
    (0x10, 0x2154, b"SH", "ZZPHONE"),
    (0x10, 0x2160, b"SH", "ZZETHNIC"),
    (0x10, 0x2180, b"SH", "ZZOCCUPATION"),
    (0x10, 0x21b0, b"LT", "Zzhistory"),
    (0x10, 0x4000, b"LT", "Zzpatient comments"),
    (0x20, 0x0d, b"UI", "1.9.82"),
    (0x20, 0x0e, b"UI", "1.9.83"),
    (0x20, 0x10, b"SH", "ZZSTUDYID"),
    (0x20, 0x52, b"UI", "1.9.84"),
    (0x32, 0x1032, b"PN", "Zzrequesting^J"),
    (0x38, 0x10, b"LO", "ZZADMISSION"),
    (0x38, 0x20, b"DA", "20011128"),
    (0x40, 0x06, b"PN", "Zzscheduled^K"),
    (0x40, 0x244, b"DA", "20011129"),
    (0x40, 0x1001, b"SH", "ZZREQUEST"),
    (0x40, 0x2016, b"LO", "ZZORDER"),
];

#[test]
fn nothing_of_the_person() {
    let dates = ["2001-11-2", "1901-02-03", "19010203", "2001112"];
    let mut told = 0;
    for maker in [
        "SIEMENS",
        "GE MEDICAL SYSTEMS",
        "Philips",
        "UIH",
        "Canon",
        "Nobody",
    ] {
        let scratch = tempfile::tempdir().unwrap();
        for z in 0..3 {
            let mut its = slice(maker, z);
            its.push(text(8, 0x32, b"TM", "101112.5"));
            its.extend(PERSON.map(|(g, e, vr, value)| text(g, e, vr, value)));
            write(&scratch.path().join(format!("{z}.dcm")), its, &[]);
        }
        let anonymous = Options {
            name: "%s".into(),
            ..Options::default()
        };
        for sidecar in sidecars(scratch.path(), &anonymous) {
            for (g, e, _, value) in PERSON.iter().filter(|p| p.3 != "F") {
                assert!(!sidecar.contains(value), "{maker} {g:x},{e:x}: {sidecar}");
            }
            for part in dates
                .iter()
                .chain(&["Zz", "ZZ", "1.9.8", "\"PatientSex", "\"PatientAge"])
            {
                assert!(!sidecar.contains(part), "{maker} {part}: {sidecar}");
            }
            // The time of day alone stays: slices' and volumes' times hang on it.
            assert!(
                sidecar.contains("\"AcquisitionTime\"") || maker == "UIH",
                "{sidecar}"
            );
        }
        let whole = Options {
            anonymous: false,
            ..anonymous
        };
        for sidecar in sidecars(scratch.path(), &whole) {
            for (key, want) in [
                ("PatientName", "\"Zzpatient^F\""),
                ("PatientID", "\"ZZ-ID-1\""),
                ("PatientBirthDate", "\"1901-02-03\""),
                ("PatientSex", "\"F\""),
                ("PatientAge", "87"),
                ("PatientSize", "1.7713"),
                ("PatientWeight", "71.371"),
                ("AccessionNumber", "\"ZZACCESSION\""),
                ("StudyInstanceUID", "\"1.9.82\""),
                ("ReferringPhysicianName", "\"Zzreferring^A\""),
            ] {
                assert_eq!(value(&sidecar, key).as_deref(), Some(want), "{key}");
                told += 1;
            }
        }
    }
    assert_eq!(told, 60);
}

/// Slices measured one after another, some past midnight: the times are the files' own to a tenth
/// of a millisecond.
#[test]
fn times_of_slices() {
    // Times in tenths of a millisecond; every other slice first.
    let step = 825;
    let order = |z: usize| {
        if z.is_multiple_of(2) {
            z / 2
        } else {
            5 + z / 2
        }
    };
    for began in [
        10 * 3600 * 10_000u64,
        11 * 3600 * 10_000 - 2_000,
        24 * 3600 * 10_000 - 4_000,
    ] {
        let scratch = tempfile::tempdir().unwrap();
        for v in 0..2 {
            for z in 0..10 {
                let at = began + 20_000 * v + step * order(z) as u64;
                let day = at / (24 * 3600 * 10_000);
                let at = at % (24 * 3600 * 10_000);
                let s = at / 10_000;
                let time = format!(
                    "{:02}{:02}{:02}.{:04}00",
                    s / 3600,
                    s / 60 % 60,
                    s % 60,
                    at % 10_000
                );
                let mut its = slice("SIEMENS", z);
                its.push(text(8, 0x32, b"TM", &time));
                its.push(text(8, 0x22, b"DA", &format!("2024010{}", 2 + day)));
                its.push(text(0x20, 0x12, b"IS", &(v + 1).to_string()));
                its.push(text(
                    0x20,
                    0x13,
                    b"IS",
                    &(v * 10 + z as u64 + 1).to_string(),
                ));
                write(&scratch.path().join(format!("{v}{z}.dcm")), its, &[]);
            }
        }
        let want: Vec<f64> = (0..10).map(|z| 0.0825 * order(z) as f64).collect();
        let off = |found: &[f64]| {
            assert_eq!(found.len(), want.len());
            let off = found.iter().zip(&want).map(|(a, b)| (a - b).abs());
            off.fold(0.0, f64::max)
        };
        let ours = &sidecars(scratch.path(), &Options::default())[0];
        assert!(off(&numbers(ours, "SliceTiming")) < 1e-6, "{ours}");
        assert_eq!(numbers(ours, "RepetitionTime"), [2.0]);
        // The program's own: seven digits of a time of day.
        let prefs = Prefs {
            defects: UpstreamDefects::Reproduce,
            ..Prefs::default()
        };
        let options = Options {
            prefs,
            ..Options::default()
        };
        let theirs = &sidecars(scratch.path(), &options)[0];
        assert!(off(&numbers(theirs, "SliceTiming")) > 1e-3, "{theirs}");
    }
}

/// Files of one 3D volume each, 1.014 s apart, their repetition time that of the excitations.
#[test]
fn volumes_of_3d() {
    let scratch = tempfile::tempdir().unwrap();
    for v in 0..5u32 {
        let frames: Vec<Vec<u8>> = (0..4u32)
            .map(|z| {
                let whole =
                    |v: &[u32]| -> Vec<u8> { v.iter().flat_map(|v| v.to_le_bytes()).collect() };
                let mut content = PLAIN.element(tag(0x20, 0x9057), b"UL", &whole(&[z + 1]));
                let index = whole(&[1, z + 1]);
                content.extend(PLAIN.element(tag(0x20, 0x9157), b"UL", &index));
                let place = format!("0\\0\\{}", 3 * z);
                let place = PLAIN.element(tag(0x20, 0x32), b"DS", place.as_bytes());
                let r = &mut Rng(9);
                let mut item = PLAIN.sequence(r, tag(0x20, 0x9111), &[content]);
                item.extend(PLAIN.sequence(r, tag(0x20, 0x9113), &[place]));
                let turn = PLAIN.element(tag(0x20, 0x37), b"DS", b"1\\0\\0\\0\\1\\0");
                item.extend(PLAIN.sequence(r, tag(0x20, 0x9116), &[turn]));
                item
            })
            .collect();
        let mut its = slice("SIEMENS", 0);
        // Every frame tells its own place.
        its.retain(|e| ![tag(0x20, 0x32), tag(0x20, 0x37)].contains(&e.0));
        let seconds = 12.0 + 1.014 * f64::from(v);
        its.push(text(8, 0x32, b"TM", &format!("1010{seconds:09.6}")));
        its.push(text(0x18, 0x23, b"CS", "3D"));
        its.push(text(0x18, 0x80, b"DS", "46.1"));
        its.push(text(0x18, 0x91, b"IS", "32"));
        its.push(text(0x18, 0x1020, b"LO", "syngo MR XA60"));
        its.push(text(0x20, 0x12, b"IS", &(v + 1).to_string()));
        its.push(text(0x20, 0x13, b"IS", &(v + 1).to_string()));
        its.push(text(0x28, 8, b"IS", "4"));
        its.push((tag(0x7fe0, 0x10), b"OW", vec![1; 4 * 32]));
        write(&scratch.path().join(format!("{v}.dcm")), its, &frames);
    }
    let its = sidecars(scratch.path(), &Options::default());
    assert_eq!(its.len(), 1);
    assert_eq!(numbers(&its[0], "RepetitionTime"), [1.014], "{}", its[0]);
    assert_eq!(numbers(&its[0], "RepetitionTimeExcitation"), [0.0461]);
    // The direction's sign is told by Siemens' own elements, which these files have not.
    let axis = value(&its[0], "PhaseEncodingAxis");
    assert_eq!(axis.as_deref(), Some("\"j\""));
}

/// A Philips file whose slices have scales of their own: the precise values, or those shown (`-p n`).
#[test]
fn values_of_slices() {
    let scratch = tempfile::tempdir().unwrap();
    // Slope, intercept and Philips' own slope of each slice.
    let scales = [[2.0f32, -4.0, 0.5], [1.0, 0.0, 0.25], [4.0, 8.0, 0.125]];
    let r = &mut Rng(4);
    let frames = scales.iter().zip(0u32..).map(|(scale, z)| {
        let whole = |v: &[u32]| -> Vec<u8> { v.iter().flat_map(|v| v.to_le_bytes()).collect() };
        let mut content = PLAIN.element(tag(0x20, 0x9057), b"UL", &whole(&[z + 1]));
        content.extend(PLAIN.element(tag(0x20, 0x9157), b"UL", &whole(&[1, z + 1])));
        let place = PLAIN.element(
            tag(0x20, 0x32),
            b"DS",
            format!("0\\0\\{}", 3 * z).as_bytes(),
        );
        let mut own = PLAIN.element(tag(0x28, 0x1052), b"DS", scale[1].to_string().as_bytes());
        own.extend(PLAIN.element(tag(0x28, 0x1053), b"DS", scale[0].to_string().as_bytes()));
        let mut philips = PLAIN.element(tag(0x2005, 0x10), b"LO", b"Philips MR Imaging DD 001");
        philips.extend(PLAIN.element(tag(0x2005, 0x100e), b"FL", &scale[2].to_le_bytes()));
        [
            (tag(0x20, 0x9111), content),
            (tag(0x20, 0x9113), place),
            (tag(0x28, 0x9145), own),
            (tag(0x2005, 0x140f), philips),
        ]
        .into_iter()
        .flat_map(|(tag, item)| PLAIN.sequence(r, tag, &[item]))
        .collect::<Vec<u8>>()
    });
    let frames: Vec<Vec<u8>> = frames.collect();
    let mut its = slice("Philips Medical Systems", 0);
    its.push(text(0x28, 8, b"IS", "3"));
    let stored = |k: usize| (k * 7 % 100) as u16;
    let voxels = (0..48).flat_map(|k| stored(k).to_le_bytes()).collect();
    its.push((tag(0x7fe0, 0x10), b"OW", voxels));
    write(&scratch.path().join("0.dcm"), its, &frames);
    for precise in [true, false] {
        let options = Options {
            philips_precise: precise,
            turn_rows: false,
            turn_3d: false,
            ..Options::default()
        };
        let mut memory = Memory::default();
        let done = convert(scratch.path(), &options, &mut memory);
        let image = &memory.images[0].image;
        assert_eq!(image.header.dim[..5], [3, 4, 4, 3, 1]);
        assert_eq!((image.header.datatype, image.header.scl_slope), (16, 1.0));
        let found = image.voxels.as_chunks::<4>().0.iter();
        for (k, value) in found.map(|b| f32::from_le_bytes(*b)).enumerate() {
            let [slope, inter, own] = scales[k / 16];
            let shown = f32::from(stored(k)) * slope + inter;
            let want = if precise {
                shown / (slope * own)
            } else {
                shown
            };
            assert!(
                (value - want).abs() < 1e-3 * want.abs().max(1.0),
                "{k}: {value} {want}"
            );
        }
        assert_eq!(
            done.notices.iter().any(|n| n.defect.id == "DCM-63"),
            precise
        );
    }
}

/// A compressed image holds the uncompressed one's bytes, within gzip's frame (RFC 1952).
#[test]
fn compressed_images() {
    let scratch = tempfile::tempdir().unwrap();
    let folder = scratch.path().join("in");
    std::fs::create_dir(&folder).unwrap();
    for z in 0..5 {
        write(&folder.join(format!("{z}.dcm")), slice("SIEMENS", z), &[]);
    }
    let mut made = Vec::new();
    for gzip in [None, Some(1), Some(6), Some(9)] {
        let options = Options {
            name: "%s".into(),
            gzip,
            ..Options::default()
        };
        let mut out = Folder::new(scratch.path());
        assert_eq!(convert(&folder, &options, &mut out).status, 0);
        let path = out.written[0].clone();
        let ends = if gzip.is_some() { "7.nii.gz" } else { "7.nii" };
        assert!(path.ends_with(ends), "{path:?}");
        made.push(std::fs::read(&path).unwrap());
        std::fs::remove_file(path).unwrap();
    }
    let (whole, packed) = made.split_first().unwrap();
    for file in packed {
        assert_eq!(file[..10], [0x1f, 0x8b, 8, 0, 0, 0, 0, 0, 0, 0xff]);
        let (data, tail) = file[10..].split_at(file.len() - 18);
        let mut back = vec![0; whole.len() + 1];
        let mut stream = InflateStream::new(UpstreamDefects::Fix);
        stream.init2(-MZ_DEFAULT_WINDOW_BITS);
        assert_eq!(
            stream.inflate(data, &mut back, MZ_FINISH).ret,
            MZ_STREAM_END
        );
        assert_eq!(back[..whole.len()], *whole);
        assert_eq!(tail[..4], (crc32(0, Some(whole)) as u32).to_le_bytes());
        assert_eq!(tail[4..], (whole.len() as u32).to_le_bytes());
    }
}

/// A time that is no number is not told, as the original does not read it back.
#[test]
fn an_endless_time() {
    let scratch = tempfile::tempdir().unwrap();
    for z in 0..3 {
        let mut elements = slice("SIEMENS", z);
        elements.push(text(8, 0x22, b"DA", "20240102"));
        elements.push(text(8, 0x32, b"TM", "inf "));
        write(&scratch.path().join(format!("{z}.dcm")), elements, &[]);
    }
    for defects in [UpstreamDefects::Fix, UpstreamDefects::Reproduce] {
        let options = Options {
            sidecar: Sidecar::Beside,
            prefs: Prefs {
                defects,
                ..Prefs::default()
            },
            ..Options::default()
        };
        let mut memory = Memory::default();
        assert_eq!(convert(scratch.path(), &options, &mut memory).status, 0);
        let text = String::from_utf8(memory.sidecars[0].1.clone()).unwrap();
        assert!(text.contains("\"SeriesNumber\""), "{text}");
        assert!(!text.contains("\"AcquisitionTime\""), "{text}");
    }
}

/// Letters with marks in a name: one plain letter for each, whichever way the file or the pattern writes
/// them; the original knows ISO 8859-1 alone.
#[test]
fn names_in_utf8() {
    let latin = |text: &str| text.chars().map(|c| c as u8).collect::<Vec<u8>>();
    let utf8 = |text: &str| text.as_bytes().to_vec();
    for (protocol, pattern, ours, theirs) in [
        (utf8("bold"), "%s äö é", "7_ao_e", "7_A_A_A_"),
        (
            utf8("Schädel-Übersicht"),
            "%p",
            "Schadel-Ubersicht",
            "SchA_del-A_bersicht",
        ),
        (
            latin("Schädel-Übersicht"),
            "%p",
            "Schadel-Ubersicht",
            "Schadel-Obersicht",
        ),
        (latin("Fuß"), "%p_à", "Fuss_a", "Fu_A_"),
        (utf8("Señal"), "%p%p", "SenalSenal", "SeA_alSeA_al"),
        (utf8("脑部 T2 "), "%p", "___T2", "e_e_T2"),
        // The 64 bytes there is room for end within a letter.
        (
            utf8(&format!("{}é", "a".repeat(64))),
            "%p",
            &"a".repeat(64),
            &format!("{}A", "a".repeat(64)),
        ),
    ] {
        let scratch = tempfile::tempdir().unwrap();
        for z in 0..3 {
            let mut elements = slice("SIEMENS", z);
            elements.push((tag(0x18, 0x1030), b"LO", protocol.clone()));
            write(&scratch.path().join(format!("{z}.dcm")), elements, &[]);
        }
        for (defects, want) in [
            (UpstreamDefects::Fix, ours),
            (UpstreamDefects::Reproduce, theirs),
        ] {
            let options = Options {
                name: pattern.into(),
                prefs: Prefs {
                    defects,
                    ..Prefs::default()
                },
                ..Options::default()
            };
            let mut memory = Memory::default();
            assert_eq!(convert(scratch.path(), &options, &mut memory).status, 0);
            assert_eq!(memory.images[0].name, want);
        }
    }
}
