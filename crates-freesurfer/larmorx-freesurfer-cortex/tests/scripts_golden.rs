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
        "8d87d4feabb04eb1f8a2246d59558e819d58ccf0215892735fef347a6942b7a6",
    ),
    (
        "vertexvol",
        &VERTEXVOL,
        "d96f316dd2cca0e66967ea695846081402b76d821e58c1e68e1d939bd8fbd6b8",
        "1f29b7d50a66c87a02238e613ba58e2a64f3acdc668dcdd8fc902ffbbde3e179",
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
        "ad0c4b7f068b6edf53918ab2dcfa5c63c707d63707862bff315ad1f2f97b10c1",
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

/// How many of each script's successful cases give the same without `FREESURFER_HOME`, and how many need
/// one of its files (FS-2023).
#[test]
fn without_an_installation_the_scripts_give_the_same() {
    for (name, golden, _, _) in SCRIPTS {
        let (same, needed) = golden.without_installation(name);
        println!("{name}: {same} the same, {needed} need a file of FreeSurfer's");
        assert!(same > 0 && needed == 0, "{name}: {same}, {needed}");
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
