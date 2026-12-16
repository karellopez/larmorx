// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mris_smooth`'s golden cases on every platform: the program on a small closed surface made
//! with integer arithmetic (`mris_smooth_golden/common.rs`), the SHA-256 of each case's exit
//! status, standard output, standard error (larmorx's notices left out) and outputs' digests,
//! against the value FreeSurfer 8.2.0's official program gives on the same inputs
//! (`validation/probes/fs-smooth/check.py --golden`, Linux x64) with `reproduce`, and against the
//! port's own Linux x64 value with the default. FS-1137 (`-g` with steps that never halve to 2,
//! which FreeSurfer never ends) is checked on the port alone.

#[path = "mris_smooth_golden/common.rs"]
mod common;

use larmorx_core::defects::UpstreamDefects;
use sha2::{Digest, Sha256};

const OFFICIAL_SHA256: &str = "0000000000000000000000000000000000000000000000000000000000000000";
const FIX_SHA256: &str = "0000000000000000000000000000000000000000000000000000000000000000";

fn cases_digest(mode: UpstreamDefects) -> String {
    let dir = tempfile::tempdir().expect("a folder");
    let mut h = Sha256::new();
    for k in 0..common::cases().len() {
        let (status, text) = common::run_case(dir.path(), k, mode);
        // as check.py --golden takes the official's text: without its last new lines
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

/// FS-1137: `-g 20 3` halves its steps to 1 and never to 2; the default takes 1 as the last stage
/// and ends; `reproduce` ends with an error (FreeSurfer loops forever).
#[test]
fn fs1137_steps_that_never_reach_two() {
    let dir = tempfile::tempdir().expect("a folder");
    let args: Vec<String> = ["-g", "20", "3", "-n", "1", "-nw", "lh.cube", "lh.g3"]
        .iter()
        .map(|s| (*s).to_owned())
        .collect();
    let (status, text) = common::run_args(dir.path(), &args, UpstreamDefects::Fix);
    assert_eq!(status, 0, "{text}");
    assert!(text.contains("setting avgs to 1"), "{text}");
    assert!(text.contains("pass 5 (num="), "{text}");
    assert_ne!(common::digest(&dir.path().join("lh.g3")), "absent");
    let (status, text) = common::run_args(dir.path(), &args, UpstreamDefects::Reproduce);
    assert_eq!(status, 252, "{text}");
    assert!(text.contains("FreeSurfer's passes never end"), "{text}");
}

#[test]
#[ignore]
fn print_digests() {
    println!("reproduce {}", cases_digest(UpstreamDefects::Reproduce));
    println!("fix {}", cases_digest(UpstreamDefects::Fix));
}
