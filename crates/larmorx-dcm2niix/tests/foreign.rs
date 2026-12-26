// SPDX-License-Identifier: Apache-2.0
//! Philips PAR/REC and ECAT 7 files the test makes (`shared/foreign.rs`). With `reproduce` against
//! dcm2niix v1.0.20241211 itself: the constants are hashes of the program's own output, made with
//! `validation/investigations/dcm2niix/golden.py`:
//!
//! `LARMORX_DCM_KEEP=<folder> cargo test --release -p larmorx-dcm2niix --test foreign`
//!
//! By default against what the files say: every slice's place, the volumes' times, the frames.

#[path = "shared/foreign.rs"]
mod foreign;
#[path = "shared/made.rs"]
#[allow(dead_code)]
mod made;
#[path = "shared/show.rs"]
#[allow(dead_code)]
mod show;

use std::fmt::Write as _;
use std::path::Path;

use foreign::{COLUMNS, LINES, Pet, Scan, frame_scale, frame_times};
use larmorx_core::defects::UpstreamDefects;
use larmorx_dcm2niix::series::{Converted, Folder, Format, Memory, Options, Sidecar, convert};
use larmorx_dcm2niix::{Prefs, Stream};
use made::Rng;
use sha2::{Digest, Sha256};

const FOLDERS: usize = 80;

/// Defects whose answer is memory the program never set, or none at all.
const MEMORY: [&str; 2] = ["DCM-113", "DCM-117"];

fn write(folder: &Path, files: &[(String, Vec<u8>)]) {
    std::fs::create_dir_all(folder).unwrap();
    for (name, bytes) in files {
        std::fs::write(folder.join(name), bytes).unwrap();
    }
}

/// What a conversion printed and wrote, its folders masked.
fn listing(i: usize, folder: &Path, out: &Path, done: &Converted) -> String {
    let mut text = format!("=== {i:03}\nstatus {}\n", done.status);
    for stream in [Stream::Out, Stream::Err] {
        let printed = done.messages.bytes(stream);
        text += &String::from_utf8_lossy(&printed)
            .replace(&*out.to_string_lossy(), "OUT")
            .replace(&*folder.to_string_lossy(), "IN")
            .replace('\\', "/");
    }
    let mut files: Vec<_> = std::fs::read_dir(out).unwrap().flatten().collect();
    files.sort_by_key(std::fs::DirEntry::file_name);
    for file in files {
        let mut bytes = std::fs::read(file.path()).unwrap();
        let version = env!("CARGO_PKG_VERSION").as_bytes();
        while let Some(at) = bytes.windows(version.len()).position(|w| w == version) {
            bytes.splice(at..at + version.len(), *b"VERSION");
        }
        let name = file.file_name().to_string_lossy().into_owned();
        writeln!(text, "{name} {} {:016x}", bytes.len(), show::mixed(&bytes)).unwrap();
    }
    text
}

fn options(defects: UpstreamDefects) -> Options {
    Options {
        prefs: Prefs {
            verbose: 1,
            defects,
            ..Prefs::default()
        },
        sidecar: Sidecar::Beside,
        anonymous: false,
        name: "%p_%s_%i_%t_%d".into(),
        ..Options::default()
    }
}

#[test]
fn the_program_and_the_port_give_the_same_images() {
    let scratch = tempfile::tempdir().unwrap();
    let theirs = options(UpstreamDefects::Reproduce);
    let runs = [
        ("foreign", theirs.clone()),
        (
            // -e y
            "foreign nrrd",
            Options {
                format: Format::Nrrd,
                ..theirs
            },
        ),
        ("corrected", options(UpstreamDefects::Fix)),
    ];
    let mut found = String::new();
    for (name, options) in runs {
        let (mut text, mut listed) = (String::new(), 0);
        for i in 0..FOLDERS {
            let folder = scratch.path().join(format!("in{i:03}"));
            write(&folder, &foreign::folder(i));
            let out = scratch.path().join("out");
            std::fs::create_dir(&out).unwrap();
            let done = convert(&folder, &options, &mut Folder::new(&out));
            let noted = |id: &&str| done.notices.iter().any(|n| n.defect.id == *id);
            if name == "corrected" || !MEMORY.iter().any(noted) {
                text += &listing(i, &folder, &out, &done);
                listed += 1;
            }
            std::fs::remove_dir_all(&out).unwrap();
        }
        let digest = Sha256::digest(text.as_bytes());
        let hash: String = digest.iter().map(|b| format!("{b:02x}")).collect();
        writeln!(found, "{name} {listed} {hash}").unwrap();
        if let Some(keep) = std::env::var_os("LARMORX_DCM_KEEP") {
            let keep = Path::new(&keep).join(name);
            for i in 0..FOLDERS {
                write(&keep.join(format!("in{i:03}")), &foreign::folder(i));
            }
            std::fs::write(keep.join(format!("{name}.txt")), &text).unwrap();
        }
    }
    assert_eq!(found, EXPECTED);
}

/// The images of one scan by default, in memory.
fn images(files: &[(String, Vec<u8>)], options: &Options) -> (Memory, Converted) {
    let scratch = tempfile::tempdir().unwrap();
    write(scratch.path(), files);
    let mut memory = Memory::default();
    let done = convert(scratch.path(), options, &mut memory);
    (memory, done)
}

fn par(scan: &Scan) -> Vec<(String, Vec<u8>)> {
    let [text, voxels] = scan.files(&mut Rng(5));
    vec![("a.par".into(), text), ("a.rec".into(), voxels)]
}

/// Where the middle of each slice of each image lies (left, posterior, up), hundredths of a mm.
fn middles(memory: &Memory) -> Vec<Vec<[i32; 3]>> {
    let of = |image: &larmorx_dcm2niix::Image| {
        let h = &image.header;
        let m = h.sform();
        let at = [f32::from(h.dim[1] - 1) / 2.0, f32::from(h.dim[2] - 1) / 2.0];
        let mm = |row: &[f32; 4], k: i16| {
            row[0] * at[0] + row[1] * at[1] + row[2] * f32::from(k) + row[3]
        };
        let hundredths = |v: f32| (v * 100.0).round() as i32;
        (0..h.dim[3])
            .map(|k| [-mm(&m[0], k), -mm(&m[1], k), mm(&m[2], k)].map(hundredths))
            .collect()
    };
    memory.images.iter().map(|s| of(&s.image)).collect()
}

/// The places the rows of a scan tell, in the order of the image's slices or against it.
fn told(scan: &Scan) -> Vec<[i32; 3]> {
    let at = |k: usize| [0, 1, 2].map(|i| scan.first[i] + scan.step[i] * k as i32);
    let its = (0..scan.slices).map(at);
    its.map(|[ap, fh, rl]| [rl, ap, fh]).collect()
}

fn ids(done: &Converted) -> Vec<&'static str> {
    done.notices.iter().map(|n| n.defect.id).collect()
}

fn same_places(scan: &Scan, memory: &Memory) {
    let wanted = told(scan);
    let back: Vec<_> = wanted.iter().rev().copied().collect();
    let near = |a: &[[i32; 3]], b: &[[i32; 3]]| {
        a.len() == b.len()
            && a.iter()
                .flatten()
                .zip(b.iter().flatten())
                .all(|(a, b)| (a - b).abs() <= 2)
    };
    for found in middles(memory) {
        assert!(
            near(&found, &wanted) || near(&found, &back),
            "{found:?} {wanted:?}"
        );
    }
}

#[test]
fn slices_lie_where_their_lines_tell() {
    let coronal = [400, 0, 0];
    for (scan, id) in [
        (Scan::default(), None),
        // The last slice first, in a version whose rows have no gradient numbers.
        (
            Scan {
                version: "4.1",
                down: true,
                ..Scan::default()
            },
            None,
        ),
        // Coronal slices called transverse (release 11).
        (
            Scan {
                step: coronal,
                slices: 4,
                ..Scan::default()
            },
            Some("DCM-109"),
        ),
        // Three slices of a larger stack.
        (
            Scan {
                centre: Some([1000, 3000, 500]),
                ..Scan::default()
            },
            Some("DCM-110"),
        ),
        // Their positions as RL, AP, FH: the program's own correction.
    ] {
        let (memory, done) = images(&par(&scan), &Options::default());
        assert_eq!((done.status, memory.images.len()), (0, 1));
        same_places(&scan, &memory);
        let said = ids(&done);
        assert!(id.is_none_or(|id| said.contains(&id)), "{said:?}");
        assert_eq!(
            id.is_none(),
            !said.iter().any(|i| ["DCM-109", "DCM-110"].contains(i))
        );
    }
    // Version 3 lists the last slice first: its thickness is measured from the first one all the same.
    let scan = Scan {
        version: "3",
        down: true,
        ..Scan::default()
    };
    let (memory, done) = images(&par(&scan), &Options::default());
    assert!(ids(&done).contains(&"DCM-115"));
    assert_eq!(memory.images[0].image.header.pixdim[3], 4.0);
}

#[test]
fn volumes_tell_their_times() {
    let scan = Scan {
        dynamics: 3,
        ..Scan::default()
    };
    let options = Options {
        sidecar: Sidecar::Beside,
        ..Options::default()
    };
    let (memory, done) = images(&par(&scan), &options);
    let h = &memory.images[0].image.header;
    assert_eq!((h.dim, h.pixdim[4]), ([4, 5, 4, 3, 3, 1, 1, 1], 2.5));
    let sidecar = String::from_utf8_lossy(&memory.sidecars[0].1).into_owned();
    assert!(sidecar.contains("\"RepetitionTime\": 2.5,"), "{sidecar}");
    assert!(!sidecar.contains("FEEPI"));
    assert_eq!(ids(&done), ["DCM-105", "DCM-104"]);
    // Two b-values in two dynamic scans, and a file that tells no gradients: all volumes.
    for version in ["4.2", "4"] {
        let scan = Scan {
            version,
            dynamics: 2,
            gradients: [2, 3],
            ..Scan::default()
        };
        let (memory, done) = images(&par(&scan), &options);
        assert_eq!(
            (done.status, memory.images[0].image.header.dim[4]),
            (0, 8),
            "{version}"
        );
        assert_eq!(ids(&done).contains(&"DCM-108"), version == "4");
    }
}

/// The voxels of an image, its rows from the front to the back as a PAR file has them.
fn values(image: &larmorx_dcm2niix::Image) -> Vec<Vec<i16>> {
    let all = image
        .voxels
        .as_chunks::<2>()
        .0
        .iter()
        .map(|b| i16::from_le_bytes(*b));
    let all: Vec<i16> = all.collect();
    let slices = all.chunks(COLUMNS * LINES);
    slices
        .map(|s| s.chunks(COLUMNS).rev().flatten().copied().collect())
        .collect()
}

#[test]
fn a_survey_and_two_maps() {
    // Three transverse slices, then three sagittal ones, in one file.
    let one = Scan {
        slices: 3,
        ..Scan::default()
    };
    let two = Scan {
        orient: 2,
        step: [0, 0, 400],
        ..Scan::default()
    };
    let ([mut text, mut voxels], [more, others]) = (one.files(&mut Rng(1)), two.files(&mut Rng(2)));
    let more = String::from_utf8(more).unwrap();
    for row in more.lines().filter(|l| l.starts_with("  ")) {
        let mut words: Vec<String> = row.split_whitespace().map(Into::into).collect();
        for i in [0, 6] {
            words[i] = (words[i].parse::<i32>().unwrap() + 3).to_string();
        }
        text.extend(format!("  {}\n", words.join(" ")).bytes());
    }
    voxels.extend(&others);
    let stored: Vec<i16> = voxels
        .as_chunks::<2>()
        .0
        .iter()
        .map(|b| i16::from_le_bytes(*b))
        .collect();
    let files = [("s.PAR".to_owned(), text), ("s.REC".to_owned(), voxels)];
    let (memory, done) = images(&files, &Options::default());
    assert!(ids(&done).contains(&"DCM-111"));
    assert_eq!(memory.images.len(), 2);
    let its = middles(&memory);
    for (k, scan) in [&one, &two].into_iter().enumerate() {
        let mut wanted = told(scan);
        if its[k][0] != wanted[0] {
            wanted.reverse();
        }
        assert_eq!(its[k], wanted);
        let mut found = values(&memory.images[k].image);
        let mut wanted: Vec<Vec<i16>> = stored[k * 60..(k + 1) * 60]
            .chunks(20)
            .map(<[i16]>::to_vec)
            .collect();
        found.sort();
        wanted.sort();
        assert_eq!(found, wanted);
    }
    // Two kinds without a name are two images.
    let scan = Scan {
        kinds: vec![16, 17],
        ..Scan::default()
    };
    let (memory, done) = images(&par(&scan), &Options::default());
    assert!(ids(&done).contains(&"DCM-112"));
    let dims: Vec<[i16; 8]> = memory.images.iter().map(|s| s.image.header.dim).collect();
    assert_eq!(dims, [[3, 5, 4, 3, 1, 1, 1, 1]; 2]);
}

#[test]
fn frames_of_an_ecat_file() {
    let whole: Vec<i32> = (1..=31).collect();
    for (frames, deleted, scales) in [
        (vec![1, 2, 3], None, false),
        (vec![3, 1, 2], Some(2), true),
        (whole, None, true), // a list without an empty place, which has no end for the program
    ] {
        let pet = Pet {
            frames,
            deleted,
            scales,
            size: [4, 3, 2],
            tilt: 12.5,
        };
        let options = Options {
            sidecar: Sidecar::Beside,
            anonymous: false,
            ..Options::default()
        };
        let (memory, done) = images(&[("p.v".into(), pet.file(&mut Rng(9)))], &options);
        assert_eq!(done.status, 0);
        let mut kept: Vec<i32> = pet
            .frames
            .iter()
            .copied()
            .filter(|&n| deleted != Some(n))
            .collect();
        kept.sort_unstable();
        let image = &memory.images[0].image;
        assert_eq!(usize::from(image.header.dim[4].unsigned_abs()), kept.len());
        if scales {
            // The scales are in the voxels: the first ones differ by them alone in no other way.
            assert_eq!((image.header.datatype, image.header.scl_slope), (16, 1.0));
        } else {
            assert_eq!(image.header.scl_slope, frame_scale(&pet, 1) * 2.0);
        }
        let sidecar = String::from_utf8_lossy(&memory.sidecars[0].1).into_owned();
        let list = |key: &str| -> Vec<i32> {
            let (_, after) = sidecar.split_once(&format!("\"{key}\": [")).unwrap();
            let its = after.split(']').next().unwrap().split(',');
            its.map(|v| (v.trim().parse::<f64>().unwrap() * 1000.0) as i32)
                .collect()
        };
        let times: Vec<[i32; 2]> = kept.iter().map(|&n| frame_times(n)).collect();
        assert_eq!(
            list("FrameTimesStart"),
            times.iter().map(|t| t[0]).collect::<Vec<_>>()
        );
        assert_eq!(
            list("FrameDuration"),
            times.iter().map(|t| t[1]).collect::<Vec<_>>()
        );
        for told in [
            "\"a_phantom_of_two_halves\"",
            "\"study_of_the_brain_1\"",
            "\"Dosage\": 370.5",
        ] {
            assert!(sidecar.contains(told), "{told} {sidecar}");
        }
        assert!(!sidecar.contains("AccessionNumber"));
        let printed = String::from_utf8_lossy(&done.messages.bytes(Stream::Out)).into_owned();
        assert!(printed.contains("gantry tilt not supported 12.5\n"));
        assert_eq!(ids(&done).contains(&"DCM-117"), kept.len() == 31);
        assert_eq!(ids(&done).contains(&"DCM-118"), deleted.is_some());
    }
}

/// A list 4 GiB behind its place in a damaged file: 32 bits, the program's, find it all the same (DCM-129).
/// Files whose frames do lie behind 2 GiB: `validation/investigations/dcm2niix/large_ecat.py`.
#[test]
fn places_of_an_ecat_file_behind_2_gib() {
    let pet = Pet {
        frames: (1..=33).collect(),
        deleted: None,
        scales: true,
        size: [4, 3, 2],
        tilt: 0.0,
    };
    let mut file = pet.file(&mut Rng(9));
    let next = i32::from_be_bytes(file[516..520].try_into().unwrap());
    file[516..520].copy_from_slice(&(next + (1 << 23)).to_be_bytes());
    for (mode, frames) in [
        (UpstreamDefects::Reproduce, Some(33)),
        (UpstreamDefects::Fix, None),
    ] {
        let mut options = Options::default();
        options.prefs.defects = mode;
        let (memory, done) = images(&[("p.v".into(), file.clone())], &options);
        let first = memory.images.first();
        assert_eq!(first.map(|s| s.image.header.dim[4]), frames);
        assert!(ids(&done).contains(&"DCM-129"));
        let printed = String::from_utf8_lossy(&done.messages.bytes(Stream::Out)).into_owned();
        assert_eq!(
            printed.contains("yet another list header"),
            frames.is_none()
        );
    }
}

/// The first two: the program's own.
const EXPECTED: &str = "\
foreign 80 dd7768290d3ad0a1745e118b5b9af94c69febf5cd4a1585c5e66cd919cc97c61
foreign nrrd 80 a00c5f34cb6a842cab1a22faf193c8450982cbfeaf1040abf667db806481fcc8
corrected 80 0cb29494429f8d89d0b55e303ae723df4291da1ffe4c63dbe729c64d07c08f0d
";

/// A file given by its name whose extension has large and small letters: both files are found, whichever is
/// given and whatever the other's letters; the program ends without an image.
#[test]
fn extensions_of_large_and_small_letters() {
    let files = par(&Scan::default());
    let [text, voxels] = [&files[0].1, &files[1].1];
    for (names, given) in [
        (["a.b.Par", "a.b.rec"], 0),
        (["a.b.Par", "a.b.REC"], 1),
        (["a.b.PAR", "a.b.Rec"], 0),
        (["a.b.Par", "a.b.Rec"], 1),
    ] {
        let scratch = tempfile::tempdir().unwrap();
        let folder = scratch.path();
        let other = |name: &str| (name.to_owned(), b"another file".to_vec());
        let its = [text, voxels].into_iter().zip(names);
        let mut all: Vec<_> = its.map(|(b, name)| (name.to_owned(), b.clone())).collect();
        all.extend([other("a.Par"), other("a.c.Rec"), other("a.b.txt")]);
        write(folder, &all);
        // (Where the letters of a name do not count the program finds the files too.)
        let blind = folder.join("A.B.TXT").exists();
        for defects in [UpstreamDefects::Fix, UpstreamDefects::Reproduce] {
            let mut memory = Memory::default();
            let done = convert(&folder.join(names[given]), &options(defects), &mut memory);
            let fixed = defects == UpstreamDefects::Fix || blind;
            assert_eq!(
                memory.images.len(),
                usize::from(fixed),
                "{names:?} {defects:?}"
            );
            assert_eq!(done.status == 0, fixed, "{names:?} {defects:?}");
            assert!(blind || ids(&done).contains(&"DCM-128"), "{names:?}");
        }
    }
}
