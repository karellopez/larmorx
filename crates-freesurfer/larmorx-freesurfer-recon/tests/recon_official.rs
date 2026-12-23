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

/// The digests of a set, as the probe's scripts print them.
struct Digests {
    official: &'static str,
    official_quick: &'static str,
    fix: &'static str,
    fix_quick: &'static str,
}

/// `reproduce` against the official programs (where FreeSurfer runs), then the default against its
/// text on Linux; the whole set in an optimised build on Linux, else its quick cases.
fn check(cases: Vec<Case>, run: Run, d: &Digests) {
    let linux = cfg!(target_os = "linux");
    let whole = linux && !cfg!(debug_assertions);
    let some: Vec<Case> = cases
        .into_iter()
        .enumerate()
        .filter(|(k, c)| (whole || cases::quick(*k)) && !cases::outside(c))
        .map(|(_, c)| c)
        .collect();
    if linux {
        let expected = if whole { d.official } else { d.official_quick };
        assert_eq!(digest(&some, Reproduce, run), expected);
    }
    let some: Vec<Case> = some.into_iter().filter(cases::portable).collect();
    assert_eq!(
        digest(&some, Fix, run),
        if whole { d.fix } else { d.fix_quick }
    );
}

const HELPERS: Digests = Digests {
    official: "",
    official_quick: "",
    fix: "",
    fix_quick: "",
};
const RECORDS: Digests = Digests {
    official: "",
    official_quick: "",
    fix: "",
    fix_quick: "",
};
const CALLS: Digests = Digests {
    official: "",
    official_quick: "",
    fix: "",
    fix_quick: "",
};
const FLAGS: Digests = Digests {
    official: "",
    official_quick: "",
    fix: "",
    fix_quick: "",
};
const RANDOM: Digests = Digests {
    official: "",
    official_quick: "",
    fix: "",
    fix_quick: "",
};

#[test]
fn helpers() {
    check(cases::helper_cases(), cases::run_case, &HELPERS);
}

#[test]
fn whole_runs() {
    check(cases::record_cases(), cases::run_case, &RECORDS);
}

#[test]
fn calls() {
    check(cases::call_cases(), cases::variables_case, &CALLS);
}

#[test]
fn every_flag() {
    check(cases::flag_cases(), cases::variables_case, &FLAGS);
}

#[test]
fn random_calls() {
    check(cases::random_cases(), cases::variables_case, &RANDOM);
}
