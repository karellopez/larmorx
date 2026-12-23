// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! recon-all, its helpers and `mri_seg_diff` against FreeSurfer 8.2.0's official programs: the SHA-256
//! of the official runs' canonical texts (`fs_recon/cases.rs`), recorded by
//! `validation/probes/fs-recon-all/check.py` (whole runs) and `variables.py` (recon-all's variables
//! once its arguments are checked) on Linux x64, against the port's texts with `reproduce`; the
//! default's texts, the same on every system.

#[path = "fs_recon/cases.rs"]
mod cases;

use cases::Case;
use larmorx_core::defects::UpstreamDefects::{self, Fix, Reproduce};
use sha2::{Digest, Sha256};

type Run = fn(&Case, UpstreamDefects) -> (String, Vec<String>);

/// The digest of the cases' texts, a case with a form the port does not reproduce as `UNMODELLED`.
fn digest(cases: &[Case], mode: UpstreamDefects, run: Run) -> String {
    let mut h = Sha256::new();
    for c in cases {
        let (t, ids) = run(c, mode);
        if mode == Reproduce && ids.iter().any(|i| i == "UNMODELLED") {
            h.update(b"UNMODELLED\n");
        } else {
            h.update(t.as_bytes());
            h.update(b"\n");
        }
    }
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

/// `reproduce` against the official programs: where FreeSurfer runs.
fn official(cases: &[Case], run: Run, expected: &str) {
    if cfg!(target_os = "linux") {
        assert_eq!(digest(cases, Reproduce, run), expected);
    }
}

const HELPERS: &str = "";
const HELPERS_FIX: &str = "";
const RECORDS: &str = "";
const RECORDS_FIX: &str = "";
const CALLS: &str = "";
const CALLS_FIX: &str = "";
const FLAGS: &str = "";
const FLAGS_FIX: &str = "";
const RANDOM: &str = "";
const RANDOM_FIX: &str = "";

/// The helpers' cases that do not name this system or its temporary folder.
fn portable(c: &Case) -> bool {
    !(c.prog == "fs-check-os" && c.files.iter().any(|f| f.0.contains("allowed-os"))
        || c.args.iter().any(|a| a == "--test"))
}

#[test]
fn helpers() {
    let all = cases::helper_cases();
    official(&all, cases::run_case, HELPERS);
    let some: Vec<Case> = all.into_iter().filter(portable).collect();
    assert_eq!(digest(&some, Fix, cases::run_case), HELPERS_FIX);
}

#[test]
fn whole_runs() {
    let mut all = cases::record_cases();
    all.retain(|c| !cases::outside(c));
    official(&all, cases::run_case, RECORDS);
    assert_eq!(digest(&all, Fix, cases::run_case), RECORDS_FIX);
}

#[test]
fn calls() {
    let all = cases::call_cases();
    official(&all, cases::variables_case, CALLS);
    assert_eq!(digest(&all, Fix, cases::variables_case), CALLS_FIX);
}

#[test]
fn every_flag() {
    let all = cases::flag_cases();
    official(&all, cases::variables_case, FLAGS);
    assert_eq!(digest(&all, Fix, cases::variables_case), FLAGS_FIX);
}

#[test]
fn random_calls() {
    let all = cases::random_cases();
    official(&all, cases::variables_case, RANDOM);
    assert_eq!(digest(&all, Fix, cases::variables_case), RANDOM_FIX);
}
