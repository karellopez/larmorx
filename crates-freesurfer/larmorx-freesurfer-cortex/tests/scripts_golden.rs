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
    (
        "fsr-getxopts",
        &FSR_GETXOPTS,
        "dca5b5cddb2daa5f9abe87688e9ed6262466c87fecd2bc717cf47ed90d6edf37",
        "e395b9b559c0ac2d4a35b15a006d885b68f202a25b397fab25e60302bd67accd",
    ),
    (
        "mri_mergelabels",
        &MRI_MERGELABELS,
        "526676c7dca982764307eb83b122df6cc02084204e04ae8f9de3f76c98860ff6",
        "ab0c5514785815412f544ab983571540a161add3f9f6af7449eb4cf4ba37387a",
    ),
    (
        "vertexvol",
        &VERTEXVOL,
        "d96f316dd2cca0e66967ea695846081402b76d821e58c1e68e1d939bd8fbd6b8",
        "8fe69a8874f63ea490c48a1a7a11250a7363f3489e0423684ab363121276c811",
    ),
    (
        "label-cortex",
        &LABEL_CORTEX,
        "ef898092c8011b2399ba333322b97d05e70f21ce729fb4e9079b5c9f5665433d",
        "d8e2acce6de1e1a2c9151f9562b94d68be1f2ba8f620c35e21b02d76260e3ed0",
    ),
    (
        "pctsurfcon",
        &PCTSURFCON,
        "c8876a10c84c7619ea5ab14b66cc236e786aa99302adcf364c807bb2c96d32f2",
        "264e95caa58f47dba3ca4411c0afca99196a0227b8d710d2d4d32586a1b159b1",
    ),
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
