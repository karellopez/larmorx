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

// recorded 2026-12-23 from the official programs
const HELPERS: Digests = Digests {
    official: "e29b99d08967da5a58463928063a4d3443a7539a76ff854a6c50f11bb4ef07b1",
    official_quick: "772cfb1a94b33a0e470d81ac2174d9d3fac5843177aa52dc33498da19132f1d8",
    fix: "65ba9542c1b8e2fd8dd61cd0bb7bfc17a257aa4982c10d2e2afbbeb831efbd70",
    fix_quick: "442cab27876c304aa86f56bf1be655043555cbea1eeaec9c4e72a6c88c14e7a4",
};
const RECORDS: Digests = Digests {
    official: "b110e70d5837bee6e47369d72e8946574df64c85de026112efc24ef816f36ec3",
    official_quick: "23de91feaa944a3db56b241b1361d72e7344146f3955ac3acd684b7ebdc09871",
    fix: "44402b676396960cd5a17e14a3e89631b7d86bd4ae1a835c32ee04a6d7b25883",
    fix_quick: "23de91feaa944a3db56b241b1361d72e7344146f3955ac3acd684b7ebdc09871",
};
const STEPS: Digests = Digests {
    official: "8af750ce9dafe82df76afb350fdabfa427163734a5121757d199c585f86e53fd",
    official_quick: "00ae3c14f7026b9c3fe8509208d1655b8b880f5c24e622df2302f469e6b7554a",
    fix: "280da44d58157f5c6914089849bbe9f00b0409cf134c5e1931940202a81eb5b5",
    fix_quick: "a52ec079d552bbe8d73830f2c34d1cb481573e58884ba392bb4796e642ff2f33",
};
const CALLS: Digests = Digests {
    official: "4205f614df620b1a6c2392a83d437ea21c82a1d764f8c7967de86a852db7840f",
    official_quick: "ac2f32cb3d1d04df482cf1e6ddbca8a77ad18dea6933544dd89c267328f3841d",
    fix: "c0f68b8bba17d1e901d774b01ccee7a0c858610cc401f157383a8f680d52782d",
    fix_quick: "ea5cdffd8d166cc70e45ede5f5917f58b68b61421b74b998fb5861988bae25ee",
};
const FLAGS: Digests = Digests {
    official: "514a5f9f5479171688d92fbfe453aab78ff814713d506f0ade1c456ed644b739",
    official_quick: "fa5e5200b58ae7a82dbff8d92c1c463d6d40234f0fcdc7279be53faf6901abb2",
    fix: "03c98f48615b326b057aa0e0a117f9af27ec9c530dea2dcc206d5871ba1ad3fe",
    fix_quick: "fee9e082cbc18814db9a96134ef831320cb9b48dc401f92e19304c2b41264363",
};
const RANDOM: Digests = Digests {
    official: "ea9e20439bdf19599a3c5a7a9501792b436b308e74aa0a749332942091912824",
    official_quick: "589116acd24a3c47e4e45fe297d794f055c002b10720947d23488ff20681e803",
    fix: "0d7db187f205e42dcb8f9ee772874bbe5405c4c25bb1a11f414782178f47effe",
    fix_quick: "10ee3d7b9e17c1e7ce12ab3d3128cc8e07c799b0df9589a419b462bed166d360",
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
