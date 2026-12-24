// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The seeded cases of `tests/fs_dicom_series_official.rs` for the official programs
//! (`validation/probes/fs-dicom-series/golden.py`):
//!
//! `fs_dicom_series_probe make <folder> <n>` makes the folder of each case and prints its arguments;
//! `fs_dicom_series_probe compare <folder> <n>`, once the programs ran in them (`<k>.status`, `<k>.out`,
//! `<k>.err` beside each), prints what larmorx gives differently and the SHA-256 of the programs' lines;
//! `fs_dicom_series_probe run <from> <to> fix|reproduce` prints larmorx's lines of some cases.

#[path = "../tests/fs_dicom_series/cases.rs"]
mod cases;
#[path = "../../../crates/larmorx-dcm2niix/tests/shared/made.rs"]
#[allow(dead_code)]
mod made;
#[path = "../../../crates/larmorx-dcm2niix/tests/shared/series.rs"]
mod series;
#[path = "../../../crates/larmorx-dcm2niix/tests/shared/told.rs"]
mod told;

use std::path::Path;

use larmorx_core::defects::UpstreamDefects::{Fix, Reproduce};
use sha2::{Digest, Sha256};

fn hex(h: Sha256) -> String {
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let number = |i: usize| args[i].parse::<usize>().expect("a number");
    match args.get(1).map(String::as_str) {
        Some("make") => {
            for k in 0..number(3) {
                let case = cases::case(k);
                cases::make(&case, &Path::new(&args[2]).join(k.to_string()));
                println!("{k}\t{}", case.call.join("\t"));
            }
        }
        Some("run") => {
            let mode = if args[4] == "fix" { Fix } else { Reproduce };
            for k in number(2)..number(3) {
                let dir = tempfile::tempdir().expect("a temporary folder");
                let (line, ids) = cases::run(&cases::case(k), mode, dir.path());
                println!("{k}\t{line}\t{}", ids.join(","));
            }
        }
        Some("compare") => {
            let (mut theirs, mut fixed) = (Sha256::new(), Sha256::new());
            let (mut skipped, mut different, mut silent) = (0, 0, 0);
            for k in 0..number(3) {
                let case = cases::case(k);
                let dir = tempfile::tempdir().expect("a temporary folder");
                let (ours, ids) = cases::run(&case, Reproduce, dir.path());
                let at = |what: &str| Path::new(&args[2]).join(format!("{k}.{what}"));
                let read = |what: &str| std::fs::read(at(what)).expect("the program's output");
                let status = String::from_utf8(read("status")).expect("a status");
                let folder = Path::new(&args[2]).join(k.to_string());
                let line = cases::line(status.trim(), &read("out"), &read("err"), &folder);
                if ids.iter().any(|x| cases::MEMORY.contains(&x.as_str())) {
                    skipped += 1;
                    theirs.update(b"SKIP\n");
                } else {
                    theirs.update(format!("{line}\n"));
                    if line != ours {
                        different += 1;
                        println!("case {k}: {}\n  {line}\n  {ours}", case.call.join(" "));
                    }
                }
                let dir = tempfile::tempdir().expect("a temporary folder");
                let (fix, noted) = cases::run(&case, Fix, dir.path());
                fixed.update(format!("{fix}\n"));
                if fix != ours && noted.is_empty() {
                    silent += 1;
                    println!("case {k}: changed without a notice\n  {ours}\n  {fix}");
                }
            }
            println!("OFFICIAL_SHA256 {} (skipped {skipped})", hex(theirs));
            println!("FIX_SHA256 {}", hex(fixed));
            println!("different {different}, changed without a notice {silent}");
            std::process::exit(i32::from(different + silent > 0));
        }
        _ => {
            eprintln!(
                "usage: fs_dicom_series_probe make <folder> <n> | compare <folder> <n> | run <from> <to> fix|reproduce"
            );
            std::process::exit(2);
        }
    }
}
