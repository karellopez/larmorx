// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The golden cases of wave 3.5's tcsh scripts on every platform (`scripts_golden/common.rs`), against
//! the values FreeSurfer 8.2.0's official scripts give on the same inputs
//! (`validation/probes/fs-cortex/<script>.py --golden`, Linux x64) with `reproduce`, and against the
//! port's own Linux x64 values with the default.

#[path = "scripts_golden/common.rs"]
mod common;

use common::golden::Golden;
use common::{FSR_GETXOPTS, LABEL_CORTEX, MRI_MERGELABELS, PCTSURFCON, VERTEXVOL};

/// Each script's cases, the official script's value on Linux x64 (`<script>.py --golden`), and the
/// port's default there.
const SCRIPTS: [(&str, &Golden, &str, &str); 5] = [
    ("fsr-getxopts", &FSR_GETXOPTS, "0", "0"),
    ("mri_mergelabels", &MRI_MERGELABELS, "0", "0"),
    ("vertexvol", &VERTEXVOL, "0", "0"),
    ("label-cortex", &LABEL_CORTEX, "0", "0"),
    ("pctsurfcon", &PCTSURFCON, "0", "0"),
];

#[test]
fn reproduce_gives_the_official_outputs() {
    for (name, golden, official, _) in SCRIPTS {
        assert_eq!(golden.reproduce_digest(), official, "{name}");
    }
}

#[test]
fn fix_gives_the_recorded_outputs() {
    for (name, golden, _, fix) in SCRIPTS {
        assert_eq!(golden.fix_digest(), fix, "{name}");
    }
}

/// Prints every value (run on Linux x64 to record them: `-- --ignored --nocapture`).
#[test]
#[ignore]
fn print_digests() {
    for (name, golden, _, _) in SCRIPTS {
        println!("{name} reproduce {}", golden.reproduce_digest());
        println!("{name} fix {}", golden.fix_digest());
    }
}
