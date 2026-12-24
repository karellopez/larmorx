// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mri_convert` and `mri_info` on DICOM series against FreeSurfer 8.2.0's official programs on every
//! platform: the SHA-256 of the official programs' lines (exit status, standard output and error, every
//! file) for the seeded cases, recorded by `validation/probes/fs-dicom-series/golden.py` on Linux x64,
//! against larmorx's lines with `reproduce` (cases whose result in FreeSurfer is memory contents or a
//! crash, `cases::MEMORY`, hashed as `SKIP`); and larmorx's own lines by default.

#[path = "fs_dicom_series/cases.rs"]
mod cases;
#[path = "../../../crates/larmorx-dcm2niix/tests/shared/made.rs"]
#[allow(dead_code)]
mod made;
#[path = "../../../crates/larmorx-dcm2niix/tests/shared/series.rs"]
mod series;
#[path = "../../../crates/larmorx-dcm2niix/tests/shared/told.rs"]
mod told;

use larmorx_core::defects::UpstreamDefects::{self, Fix, Reproduce};
use sha2::{Digest, Sha256};

const N: usize = 240;
const SKIPPED: usize = 45;
const OFFICIAL_SHA256: &str = "1050c4115159938a5d9a24b8d700b6fa7a53e19c9c50253732aa1490ac2c28f3";
const FIX_SHA256: &str = "07de2c69349dbabadcc7b2bf8b44c8216592583c167f5daf4e2b879872bf1906";

fn hash(mode: UpstreamDefects) -> (usize, String) {
    let mut h = Sha256::new();
    let mut skipped = 0;
    for k in 0..N {
        let dir = tempfile::tempdir().expect("a temporary folder");
        let (line, ids) = cases::run(&cases::case(k), mode, dir.path());
        if mode == Reproduce && ids.iter().any(|x| cases::MEMORY.contains(&x.as_str())) {
            skipped += 1;
            h.update(b"SKIP\n");
        } else {
            h.update(format!("{line}\n"));
        }
    }
    let hex = h.finalize().iter().map(|b| format!("{b:02x}")).collect();
    (skipped, hex)
}

#[test]
fn reproduce_gives_the_official_outputs() {
    let (skipped, hex) = hash(Reproduce);
    assert_eq!((skipped, hex.as_str()), (SKIPPED, OFFICIAL_SHA256));
}

#[test]
fn the_default_is_the_same_on_every_platform() {
    assert_eq!(hash(Fix).1, FIX_SHA256);
}
