// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mris_defects_pointset`'s golden cases on every platform: the program on the inputs of
//! `mris_defects_pointset_golden/common.rs`, the SHA-256 of each case's exit status, standard
//! output (the `#VMPC#` peak masked), standard error (larmorx's notices left out) and outputs'
//! digests, against the value FreeSurfer 8.2.0's official program gives on the same inputs
//! (`validation/probes/fs-defects-pointset/prog.py --golden`, Linux x64) with `reproduce`, and
//! against the port's own Linux x64 value with the default; the same at 4 threads.

#[path = "mris_defects_pointset_golden/common.rs"]
mod common;

use larmorx_core::defects::UpstreamDefects;
use sha2::{Digest, Sha256};

/// Recorded 2026-12-16 by `prog.py --golden` from the official program on Linux x64 (the port's
/// `reproduce` gave the same): 20 cases.
const OFFICIAL_SHA256: &str = "33870d86dfe88e984862f1946dfaac192dd470b27a0d028fc1a55d5319f37401";
/// The port's default on Linux x64: FS-1398 (a number between 0 and 1 in no defect), FS-1399 (a
/// clear error for a label beyond the surface), FS-1400 (status 1 for an unwritten point set),
/// FS-17 (3e9 saturated: a defect of its own).
const FIX_SHA256: &str = "e5ea10a093061d37c35345a8c4ea6ea37e9ee0e22d3a289d5c0336a70f1b69c7";

fn cases_digest(mode: UpstreamDefects, threads: usize) -> String {
    let dir = tempfile::tempdir().expect("a folder");
    common::write_inputs(dir.path());
    let mut h = Sha256::new();
    for (k, args) in common::cases().iter().enumerate() {
        let (status, text) = common::run_args(dir.path(), args, mode, threads);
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
    assert_eq!(cases_digest(UpstreamDefects::Reproduce, 1), OFFICIAL_SHA256);
}

#[test]
fn fix_gives_the_recorded_outputs() {
    assert_eq!(cases_digest(UpstreamDefects::Fix, 1), FIX_SHA256);
}

#[test]
fn four_threads_give_the_same_outputs() {
    assert_eq!(cases_digest(UpstreamDefects::Reproduce, 4), OFFICIAL_SHA256);
}

/// Prints both values (run on Linux x64 to record them: `cargo test --test
/// mris_defects_pointset_golden -- --ignored --nocapture`).
#[test]
#[ignore]
fn print_digests() {
    println!("reproduce {}", cases_digest(UpstreamDefects::Reproduce, 1));
    println!("fix {}", cases_digest(UpstreamDefects::Fix, 1));
}
