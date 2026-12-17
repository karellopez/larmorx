// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mris_extract_main_component`'s golden cases on every platform: the program on surfaces made
//! with integer arithmetic (`mris_extract_main_component_golden/common.rs`), the SHA-256 of each
//! case's exit status, standard output, standard error (larmorx's notices left out) and outputs'
//! digests, against the value FreeSurfer 8.2.0's official program gives on the same inputs
//! (`validation/probes/fs-extract-main/prog.py --golden`, Linux x64) with `reproduce`, and against
//! the port's own Linux x64 value with the default.

#[path = "mris_extract_main_component_golden/common.rs"]
mod common;

use larmorx_core::defects::UpstreamDefects;
use sha2::{Digest, Sha256};

/// Recorded 2026-12-16 by `prog.py --golden` from the official program on Linux x64 (the port's
/// `reproduce` gave the same): 16 cases.
const OFFICIAL_SHA256: &str = "cb3f975b9821be37207927c414c8d6e572de6be253efdc387ecdcdf2bf1081fc";
/// The port's default on Linux x64 (`cases_digest(Fix)`): status 1 when the output cannot be
/// written (FS-1396).
const FIX_SHA256: &str = "aef56a723390b1e5749246040cea15eca3cffd2e2f6b21ce21d454397d45baa8";

fn cases_digest(mode: UpstreamDefects) -> String {
    let dir = tempfile::tempdir().expect("a folder");
    let mut h = Sha256::new();
    for k in 0..common::cases().len() {
        let (status, text) = common::run_case(dir.path(), k, mode);
        // as prog.py --golden takes the official's text: without its last new lines
        h.update(format!(
            "case {k} {status}\n{}\n",
            text.trim_end_matches('\n')
        ));
        for name in common::OUTPUTS[k] {
            h.update(format!(
                "{name} {}\n",
                common::digest(&dir.path().join(name))
            ));
        }
    }
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

#[test]
fn reproduce_gives_the_official_outputs() {
    assert_eq!(cases_digest(UpstreamDefects::Reproduce), OFFICIAL_SHA256);
}

#[test]
fn fix_gives_the_recorded_outputs() {
    assert_eq!(cases_digest(UpstreamDefects::Fix), FIX_SHA256);
}

/// Prints both values (run on Linux x64 to record them: `cargo test --test
/// mris_extract_main_component_golden -- --ignored --nocapture`).
#[test]
#[ignore]
fn print_digests() {
    println!("reproduce {}", cases_digest(UpstreamDefects::Reproduce));
    println!("fix {}", cases_digest(UpstreamDefects::Fix));
}
