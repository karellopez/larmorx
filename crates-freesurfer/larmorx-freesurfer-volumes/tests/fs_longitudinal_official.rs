// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mri_concatenate_lta`, `mri_map_cpdat`, `mri_fuse_segmentations`, `mri_compile_edits` and
//! `mri_diff` against FreeSurfer 8.2.0's official programs on every platform: the SHA-256 of the
//! official programs' lines (exit status, standard output and error, every file and folder after the
//! run; the folder, the machine, the user, the moment, the time and the memory masked) for the
//! probe's cases of seed 1, recorded by `validation/probes/fs-longitudinal/check.py --seed 1 --n <N>`
//! on Linux x64, against the port's lines with `reproduce` (cases whose result in FreeSurfer is
//! undefined, `check.py`'s `SKIP`, hashed as `SKIP`).

#[path = "fs_longitudinal/cases.rs"]
mod cases;

use larmorx_core::defects::UpstreamDefects;
use sha2::{Digest, Sha256};

/// Recorded 2026-12-23 from the official programs (`check.py --seed 1 --n 700`): 652 lines
/// identical, 48 hashed as `SKIP`.
const N: usize = 700;
const OFFICIAL_SHA256: &str = "33b5138561df60c4a3cc51f27b0a62dd040f84dcef6510df6409ba79b4d91770";
const SKIPPED: usize = 48;

/// The names past the programs' room (`check.py --extra`): the second of the two, the first crashes.
#[cfg(not(target_os = "macos"))]
const EXTRA_SHA256: &str = "ff819e030b2984b8fc1959372596d491044e3405c990873848b14747c7e5a167";

/// `check.py`'s `SKIP` (the port's pseudo-notice `CRASH` included).
const SKIP: [&str; 6] = ["CRASH", "FS-859", "FS-504", "FS-2094", "FS-1168", "FS-53"];

fn hash(lines: &[String]) -> (usize, String) {
    let mut h = Sha256::new();
    let mut skipped = 0;
    for line in lines {
        let (out, ids) = cases::run_line(line, UpstreamDefects::Reproduce);
        if ids.iter().any(|x| SKIP.contains(&x.as_str())) {
            skipped += 1;
            h.update(b"SKIP\n");
        } else {
            h.update(out.as_bytes());
            h.update(b"\n");
        }
    }
    let hex = h.finalize().iter().map(|b| format!("{b:02x}")).collect();
    (skipped, hex)
}

#[test]
fn reproduce_gives_the_official_outputs() {
    let (skipped, hex) = hash(&cases::generate(1, N));
    assert_eq!((skipped, hex.as_str()), (SKIPPED, OFFICIAL_SHA256));
}

/// (macOS's limit for a path is the length these names pass)
#[cfg(not(target_os = "macos"))]
#[test]
fn long_names_end_as_in_the_official_program() {
    let (skipped, hex) = hash(&cases::extra_cases());
    assert_eq!((skipped, hex.as_str()), (1, EXTRA_SHA256));
}

/// The default differs from `reproduce` only where a defect it corrects is noted.
#[test]
fn fix_differs_only_with_a_notice() {
    for line in cases::generate(1, N) {
        let (r, _) = cases::run_line(&line, UpstreamDefects::Reproduce);
        let (f, ids) = cases::run_line(&line, UpstreamDefects::Fix);
        assert!(
            r == f || !ids.is_empty(),
            "{}",
            &line[line.len().saturating_sub(200)..]
        );
    }
}
