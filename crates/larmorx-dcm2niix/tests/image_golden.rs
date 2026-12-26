// SPDX-License-Identifier: Apache-2.0
//! The voxels and the NIfTI header of one file against dcm2niix v1.0.20241211 itself: files the test makes
//! (`shared/encoded.rs`: every form of voxels, mosaics, frames in any order), each image as loaded,
//! scaled and turned. The constants for `reproduce` are the hashes of the program's own output, made with
//! `validation/investigations/dcm2niix/golden.py`:
//!
//! `LARMORX_DCM_KEEP=<folder> cargo test --release -p larmorx-dcm2niix --test image_golden`

#[path = "shared/encoded.rs"]
mod encoded;
#[path = "shared/made.rs"]
#[allow(dead_code)]
mod made;
#[path = "shared/show.rs"]
mod show;

use std::fmt::Write as _;
use std::path::Path;

use larmorx_core::defects::UpstreamDefects;
use larmorx_dcm2niix::{DicomHeader, Messages, Prefs, Stream, image_bytes, read_header};
use larmorx_dcm2niix::{read_image, read_image_into};
use sha2::{Digest, Sha256};
use show::Shown;

const FILES: usize = 480;

/// Defects whose voxels are memory the program never set, or a crash: such a file has no hash of its
/// own.
const MEMORY: [&str; 8] = [
    "DCM-13", "DCM-18", "DCM-26", "DCM-30", "DCM-31", "DCM-34", "DCM-39", "DCM-41",
];

fn listing(folder: &Path, prefs: &Prefs, all: bool) -> (String, usize) {
    let mut out = String::new();
    let mut listed = 0;
    let mut before = DicomHeader::default();
    for i in 0..FILES {
        let path = folder.join(format!("{i:03}.dcm"));
        let read = read_header(&path, prefs);
        let mut notices = read.notices;
        let mut lines = Vec::new();
        let mut printed = [read.messages.clone()].to_vec();
        if read.header.is_valid {
            let volumes = Some(&read.volumes);
            for part in show::file(&path, &read.header, &before, volumes, prefs, &mut None) {
                match part {
                    Shown::Line(line) => lines.push(line),
                    Shown::Messages(messages) => printed.push(messages),
                    Shown::Notices(more) => notices.extend(more),
                }
            }
        }
        let noted = |id: &str| notices.iter().any(|n| n.defect.id == id);
        if !all && MEMORY.iter().any(|id| noted(id)) {
            continue;
        }
        if read.header.is_valid {
            before = read.header;
        }
        if !all && noted("DCM-38") {
            lines.retain(|line| !line.starts_with("@ varies")); // memory never set
        }
        listed += 1;
        writeln!(out, "=== {i:03}.dcm").unwrap();
        let text = |stream| -> Vec<u8> {
            let bytes = printed.iter().flat_map(|m: &Messages| m.bytes(stream));
            bytes.collect()
        };
        for stream in [Stream::Out, Stream::Err] {
            out +=
                &String::from_utf8_lossy(&text(stream)).replace(&*path.to_string_lossy(), "FILE");
        }
        for line in lines {
            writeln!(out, "{line}").unwrap();
        }
    }
    (out, listed)
}

fn made_files() -> tempfile::TempDir {
    let folder = tempfile::tempdir().unwrap();
    for i in 0..FILES {
        std::fs::write(folder.path().join(format!("{i:03}.dcm")), encoded::file(i)).unwrap();
    }
    folder
}

#[test]
fn the_program_and_the_port_give_the_same_images() {
    let folder = made_files();
    let mut found = String::new();
    for (name, verbose, freesurfer) in [("images", 0, false), ("images freesurfer", 1, true)] {
        let prefs = Prefs {
            verbose,
            freesurfer,
            defects: UpstreamDefects::Reproduce,
            refuse_newer: true, // (as the harness is built)
            ..Prefs::default()
        };
        let (text, listed) = listing(folder.path(), &prefs, false);
        let hash: String = Sha256::digest(text.as_bytes())
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        writeln!(found, "{name} {listed} {hash}").unwrap();
        if let Some(keep) = std::env::var_os("LARMORX_DCM_KEEP") {
            let keep = Path::new(&keep);
            std::fs::create_dir_all(keep).unwrap();
            std::fs::write(keep.join(format!("{name}.txt")), &text).unwrap();
            for file in std::fs::read_dir(folder.path()).unwrap().flatten() {
                std::fs::copy(file.path(), keep.join(file.file_name())).unwrap();
            }
        }
    }
    let (text, listed) = listing(folder.path(), &Prefs::default(), true);
    let hash: String = Sha256::digest(text.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    writeln!(found, "corrected {listed} {hash}").unwrap();
    assert_eq!(found, EXPECTED);
}

/// The image read into its place is the image read alone.
#[test]
fn into_its_place() {
    let folder = made_files();
    let prefs = Prefs::default();
    let mut images = 0;
    for i in 0..FILES {
        let path = folder.path().join(format!("{i:03}.dcm"));
        let read = read_header(&path, &prefs);
        if !read.header.is_valid {
            continue;
        }
        let volumes = Some(&read.volumes);
        for varies in [false, true] {
            let alone = read_image(&path, &read.header, volumes, varies, &prefs);
            let bytes = image_bytes(&read.header, varies, &prefs);
            let mut place = vec![0xaa; bytes.unwrap_or(0)];
            let (header, messages, notices) =
                read_image_into(&path, &read.header, volumes, varies, &prefs, &mut place);
            assert_eq!((messages, notices), (alone.messages, alone.notices), "{i}");
            let Some(image) = alone.image else {
                assert_eq!(header, None, "{i}");
                continue;
            };
            assert_eq!(header.map(|h| h.to_bytes()), Some(image.header.to_bytes()));
            assert!(place == image.voxels, "{i}");
            images += 1;
        }
    }
    assert!(images > FILES);
}

/// The first two: the program's own.
const EXPECTED: &str = "\
images 367 54853b7ebc98e9bace0df865f8fbb43755d64a07175113d145c585be00c2e275
images freesurfer 367 095445d62e4a64535ae187a4a88a17c1e7039bcd154c6b7b2cbdadb9d5845c6e
corrected 480 a4e07e084a76c1d8d4353f27e1ea90d9820fcfac069dbc2b0c2028b65c0a46c0
";
