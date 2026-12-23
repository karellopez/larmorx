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
    let n = cases.len();
    let some: Vec<Case> = cases
        .into_iter()
        .enumerate()
        .filter(|(k, c)| (whole || cases::quick(*k, n)) && !cases::outside(c))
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

// recorded 2026-12-23 from the official programs
const HELPERS: Digests = Digests {
    official: "e29b99d08967da5a58463928063a4d3443a7539a76ff854a6c50f11bb4ef07b1",
    official_quick: "772cfb1a94b33a0e470d81ac2174d9d3fac5843177aa52dc33498da19132f1d8",
    fix: "65ba9542c1b8e2fd8dd61cd0bb7bfc17a257aa4982c10d2e2afbbeb831efbd70",
    fix_quick: "442cab27876c304aa86f56bf1be655043555cbea1eeaec9c4e72a6c88c14e7a4",
};
const RECORDS: Digests = Digests {
    official: "58c89274e32bd0c13c353f2fde67d8a0300534207eee87f7dbf74dc12e39b73a",
    official_quick: "5dbc3b54a0935d3083b37ee66a70e3c33c11f4fa1ca1d680df364c5dd45cf949",
    fix: "16e19c17126fd10081ca504f5dfcb5d2135525c1fdc39b9242f98c33a0fd2a06",
    fix_quick: "5dbc3b54a0935d3083b37ee66a70e3c33c11f4fa1ca1d680df364c5dd45cf949",
};
const STEPS: Digests = Digests {
    official: "48fa172a78197325f766d81a55b379b79282299b6734e8de23b915bd9d9b2e00",
    official_quick: "bef8071eee1f23642df9f1ddcf3fff5b3f8295a3c986df709cf5bbc66ac96d82",
    fix: "db20c7fb489b77a97bd137ea54a8cda767307b1737e2b9b0824c8ce8f1216373",
    fix_quick: "de3720164f477b06377345c842d5d237936c1ad8df150cf2d429d77d0dac1e9c",
};
const CALLS: Digests = Digests {
    official: "4205f614df620b1a6c2392a83d437ea21c82a1d764f8c7967de86a852db7840f",
    official_quick: "ac2f32cb3d1d04df482cf1e6ddbca8a77ad18dea6933544dd89c267328f3841d",
    fix: "c0f68b8bba17d1e901d774b01ccee7a0c858610cc401f157383a8f680d52782d",
    fix_quick: "ea5cdffd8d166cc70e45ede5f5917f58b68b61421b74b998fb5861988bae25ee",
};
const FLAGS: Digests = Digests {
    official: "514a5f9f5479171688d92fbfe453aab78ff814713d506f0ade1c456ed644b739",
    official_quick: "fa8a22bd91320dbd77fe8bb7773cbf43ae24a6966c75215c9b8b7b0cc291c119",
    fix: "03c98f48615b326b057aa0e0a117f9af27ec9c530dea2dcc206d5871ba1ad3fe",
    fix_quick: "fa8a22bd91320dbd77fe8bb7773cbf43ae24a6966c75215c9b8b7b0cc291c119",
};
const RANDOM: Digests = Digests {
    official: "ea9e20439bdf19599a3c5a7a9501792b436b308e74aa0a749332942091912824",
    official_quick: "a27342155a398fe233306f430e0036bc7ae4b5bf644a2f73a5e370e351049ea4",
    fix: "0d7db187f205e42dcb8f9ee772874bbe5405c4c25bb1a11f414782178f47effe",
    fix_quick: "a27342155a398fe233306f430e0036bc7ae4b5bf644a2f73a5e370e351049ea4",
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
fn first_steps() {
    check(cases::step_cases(), cases::run_case, &STEPS);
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
