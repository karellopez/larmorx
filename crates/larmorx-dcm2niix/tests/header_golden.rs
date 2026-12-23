// SPDX-License-Identifier: Apache-2.0
//! The header reader against dcm2niix v1.0.20241211 itself: 480 files made by the test
//! (`shared/made.rs`), every field and every message of both hashed. The constants for
//! `reproduce` are the hashes of the program's own output (the harness of
//! `scripts/build_dcm2niix_oracle.sh`), made with `validation/investigations/dcm2niix/golden.py`:
//!
//! `LARMORX_DCM_KEEP=<folder> cargo test --release -p larmorx-dcm2niix --test header_golden`

#[path = "shared/made.rs"]
mod made;

use std::fmt::Write as _;
use std::path::Path;

use larmorx_core::defects::UpstreamDefects;
use larmorx_dcm2niix::{Prefs, Stream, read_header};
use sha2::{Digest, Sha256};

const FILES: usize = 480;

/// Defects whose result is memory the program never set, or a crash: such a file has no hash of its
/// own.
const MEMORY: [&str; 10] = [
    "DCM-11", "DCM-12", "DCM-13", "DCM-14", "DCM-17", "DCM-18", "DCM-19", "DCM-20", "DCM-21",
    "DCM-22",
];

/// What the harness prints of the files, without their folder.
fn listing(folder: &Path, prefs: &Prefs, all: bool) -> (String, usize) {
    let mut out = String::new();
    let mut listed = 0;
    for i in 0..FILES {
        let path = folder.join(format!("{i:03}.dcm"));
        let read = read_header(&path, prefs);
        if !all && read.notices.iter().any(|n| MEMORY.contains(&n.defect.id)) {
            continue;
        }
        listed += 1;
        writeln!(out, "=== {i:03}.dcm").unwrap();
        for stream in [Stream::Out, Stream::Err] {
            let bytes = read.messages.bytes(stream);
            out += &String::from_utf8_lossy(&bytes).replace(&*path.to_string_lossy(), "FILE");
        }
        for (field, value) in read
            .header
            .fields()
            .into_iter()
            .chain(read.volumes.fields())
        {
            writeln!(out, "{field} {value}").unwrap();
        }
    }
    (out, listed)
}

fn hash(text: &str) -> String {
    Sha256::digest(text.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn made_files() -> tempfile::TempDir {
    let folder = tempfile::tempdir().unwrap();
    let known = made::known();
    for i in 0..FILES {
        std::fs::write(
            folder.path().join(format!("{i:03}.dcm")),
            made::file(i, &known),
        )
        .unwrap();
    }
    folder
}

#[test]
fn the_program_and_the_port_read_the_same() {
    let folder = made_files();
    let mut found = String::new();
    for (name, verbose, freesurfer, ignore_trigger_times) in [
        ("quiet", 0, false, false),
        ("every element", 2, false, true),
        ("freesurfer", 1, true, false),
    ] {
        let prefs = Prefs {
            verbose,
            freesurfer,
            ignore_trigger_times,
            defects: UpstreamDefects::Reproduce,
            ..Prefs::default()
        };
        let (text, listed) = listing(folder.path(), &prefs, false);
        writeln!(found, "{name} {listed} {}", hash(&text)).unwrap();
        if let Some(keep) = std::env::var_os("LARMORX_DCM_KEEP") {
            let keep = Path::new(&keep);
            std::fs::create_dir_all(keep).unwrap();
            std::fs::write(keep.join(format!("{name}.txt")), &text).unwrap();
            for file in std::fs::read_dir(folder.path()).unwrap().flatten() {
                std::fs::copy(file.path(), keep.join(file.file_name())).unwrap();
            }
        }
    }
    let fix = Prefs::default();
    let (text, listed) = listing(folder.path(), &fix, true);
    writeln!(found, "corrected {listed} {}", hash(&text)).unwrap();
    assert_eq!(found, EXPECTED);
}

/// The first three: the program's own.
const EXPECTED: &str = "\
quiet 387 d045f150c796a4cd6092a4cdaf0ca8b084023ac8c3b217a1120953ad7375f5fe
every element 387 a56e9f41b01c637b38087d3a1dfde7833b6f4c5039a8e6b13ebd39948fd2b7d3
freesurfer 387 3d95a08008798aa068f81a1109bb889861a989e73a773bbd9a6f2bf75b63f587
corrected 480 74a7b13d953a3f4763abec8efad62765b0ff976397c5d8e0e119e634bab77495
";
