// SPDX-License-Identifier: LicenseRef-FreeSurfer-CorTechs
// Part of larmorx-nc-tkregister2 (FreeSurfer/CorTechs Software License Agreement; see LICENSE), a
// modified version of FreeSurfer's tkregister2. Copyright 2026 Karel Lopez Vilaret.
//! `tkregister2_cmdl`'s golden cases on every platform (`cases.rs`: the scripts' calls, one case per
//! way a registration is given and per output, one per defect), headers only: the SHA-256 of the
//! answers, against FreeSurfer 8.2.0's official program's on the same inputs
//! (`validation/probes/fs-tkregister2/check.py --golden`, Linux x64) with `reproduce`, and against the
//! port's own Linux x64 value with the default. `LARMORX_GOLDEN_PROGRAM=<path>` runs the cases on
//! that program instead (the release's check of the one the wheel installs).

#[path = "tkregister2/cases.rs"]
mod cases;

use larmorx_core::defects::UpstreamDefects;
use sha2::{Digest, Sha256};

/// `check.py --golden`'s value of the official program (2026-12-23, relay 80 of track C).
const OFFICIAL_SHA256: &str = "ec0d5b8767e49c9fbddc3b13863f957103c25baa2e9e764f5781a6c7da04537f";
/// The port's default on Linux x64.
const FIX_SHA256: &str = "52cc7cd07c4d690c8f8314169e9f7b697187e5e52642b430bbcfbb7030c38c35";

fn digest(mode: UpstreamDefects) -> String {
    let mut h = Sha256::new();
    for line in cases::golden_cases() {
        h.update(cases::run_line(&line, mode).0.as_bytes());
        h.update(b"\n");
    }
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

#[test]
fn reproduce_gives_the_official_outputs() {
    assert_eq!(digest(UpstreamDefects::Reproduce), OFFICIAL_SHA256);
}

#[test]
fn fix_gives_the_recorded_outputs() {
    assert_eq!(digest(UpstreamDefects::Fix), FIX_SHA256);
}

/// Prints the values (on Linux x64, to record them: `cargo test --test golden -- --ignored
/// --nocapture`).
#[test]
#[ignore]
fn print_values() {
    println!("reproduce {}", digest(UpstreamDefects::Reproduce));
    println!("fix {}", digest(UpstreamDefects::Fix));
}
