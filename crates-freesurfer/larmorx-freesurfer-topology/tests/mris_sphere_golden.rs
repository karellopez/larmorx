// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mris_sphere`'s golden cases on every platform: the program on a small closed surface made
//! with integer arithmetic (`mris_sphere_golden/common.rs`), the SHA-256 of each case's exit
//! status, standard output, standard error (larmorx's notices left out; the hours taken and the peak
//! memory masked) and outputs' digests, against the value FreeSurfer 8.2.0's official
//! program gives on the same inputs (`validation/probes/fs-sphere/check.py --golden`, Linux x64)
//! with `reproduce`, and against the port's own Linux x64 value with the default.

#[path = "mris_sphere_golden/common.rs"]
mod common;

use larmorx_core::defects::UpstreamDefects;
use sha2::{Digest, Sha256};

const OFFICIAL_SHA256: &str = "43e41dd6379a0068b9d3e8ef5fcca118a468c9320a8847aec293496a4896891c";
const FIX_SHA256: &str = "b962d1e7efd9b02647eb707ca862da30101b88494d1e43ac3e00d464573a24fc";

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

/// The two digests, to record after a change (`--include-ignored print_digests --nocapture`).
#[test]
#[ignore]
fn print_digests() {
    println!("reproduce {}", cases_digest(UpstreamDefects::Reproduce));
    println!("fix {}", cases_digest(UpstreamDefects::Fix));
}
