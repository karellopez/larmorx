// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mri_ca_register`'s first pieces (track A's relay 64: `GCAMinit` from an atlas, the energies,
//! `gcamComputeSSE`, the smoothness, Jacobian and log-likelihood terms, the integration step; relay
//! 65: the gradient; relay 66: the time-step search and two levels of the registration; relay 67:
//! the removal of folds) against FreeSurfer 8.2.0's official code on every platform: the SHA-256 of
//! the official build's standard output, standard error and written morph for the fs-careg probe's
//! small synthetic case (`tests/careg/probe.rs`'s [`probe::small_inputs`], op set `small`),
//! recorded by `validation/probes/fs-careg/check.py --small --set small` on Linux x64 from the unit
//! oracle's build at one thread (track A's relay 64, 2026-12-10; re-pinned as the set grew by relay
//! 65, 2026-12-10, and relays 66 and 67, 2026-12-13), against the port's in both modes at 1, 2, 3
//! and 8 threads (one answer for any count).

#[path = "careg/probe.rs"]
mod probe;

use larmorx_core::defects::UpstreamDefects;
use larmorx_freesurfer_core::run::Environment;
use sha2::{Digest, Sha256};

/// `check.py`'s op set `small`.
const OPS: &[&str] = &[
    "hash",
    "write",
    "small.m3z",
    "energy",
    "jitter",
    "1",
    "metric",
    "hash",
    "energy",
    "sse",
    "clear",
    "tsmooth",
    "hash",
    "clear",
    "tjac",
    "hash",
    "jitter",
    "3",
    "metric",
    "energy",
    "parm",
    "l_smoothness",
    "40",
    "sse",
    "clear",
    "tsmooth",
    "tjac",
    "hash",
    "smooth",
    "2",
    "clear",
    "tll",
    "hash",
    "jitter",
    "2",
    "metric",
    "clear",
    "tll",
    "hash",
    "apply",
    "hash",
    "apply",
    "hash",
    "undo",
    "hash",
    "nomomentum",
    "apply",
    "metric",
    "energy",
    "hash",
    "grad",
    "hash",
    "rms",
    "parm",
    "navgs",
    "2",
    "parm",
    "max_grad",
    "0.001",
    "grad",
    "hash",
    "rms",
    "fots",
    "hash",
    "rms",
    "parm",
    "niterations",
    "3",
    "level",
    "hash",
    "parm",
    "tol",
    "5",
    "parm",
    "niterations",
    "4",
    "level",
    "hash",
    "rms",
    "parm",
    "levels",
    "2",
    "parm",
    "navgs",
    "4",
    "parm",
    "niterations",
    "2",
    "register",
    "hash",
    "rms",
    // relay 67: the removal of folds after jitter's folds
    "jitter",
    "5",
    "metric",
    "unfold",
    "hash",
    "rms",
];

const OFFICIAL_STDOUT_SHA256: &str =
    "911c0be0e87830f19968776ae86d4346d298849ddce84c79b4226f6380469d50";
/// The default's: the unfolding leaves the grid's faces where they are (FS-2465, 2026-12-30), and as this case has moved
/// them too, one fold beside them stays.
const FIX_SHA256: [&str; 3] = [
    "589f8f8f704fa4f5aca9f41407e26b024695608c311e258485a91a6f99061dbd",
    "f1a60ee01ceb0b4a684bb00740b9edb4c2133bc2211ae934d79afbd6bfb0b2db",
    OFFICIAL_M3Z_SHA256,
];
const OFFICIAL_STDERR_SHA256: &str =
    "5e97c12ca27cfb9b48b5422e04c6095908ab14cab970c48136b42603afe7be46";
const OFFICIAL_M3Z_SHA256: &str =
    "94f9bf942056f601a7940f1048374e996bcf68070a8ca7d9853e2d2d689756c6";

/// `check.py`'s `untimed`: `GCAMregister`'s two timings (`#GCAMreg# ... tsec <s> ...` and
/// `GCAMregister done in <m> min`) replaced by `T` (each side prints its own).
fn untimed(b: &[u8]) -> Vec<u8> {
    let text = String::from_utf8_lossy(b);
    let mut out = String::new();
    for line in text.split_inclusive('\n') {
        if let (true, Some(k)) = (line.starts_with("#GCAMreg# "), line.rfind(" tsec ")) {
            let rest = &line[k + 6..];
            let end = rest.find([' ', '\n']).unwrap_or(rest.len());
            out.push_str(&line[..k + 6]);
            out.push('T');
            out.push_str(&rest[end..]);
        } else if line.starts_with("GCAMregister done in ") && line.trim_end().ends_with(" min") {
            out.push_str("GCAMregister done in T min");
            out.push_str(&line[line.trim_end().len()..]);
        } else {
            out.push_str(line);
        }
    }
    out.into_bytes()
}

fn hex(b: &[u8]) -> String {
    Sha256::digest(b)
        .iter()
        .map(|x| format!("{x:02x}"))
        .collect()
}

#[test]
fn small_case_gives_the_official_outputs_at_any_thread_count() {
    let dir = tempfile::tempdir().unwrap();
    probe::small_inputs(dir.path());
    let mut args: Vec<String> = ["small.mgh", "-", "small.gca", "small.lta"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    args.extend(OPS.iter().map(|s| s.to_string()));
    let env = Environment::from_pairs(Vec::<(String, String)>::new());
    for mode in [UpstreamDefects::Reproduce, UpstreamDefects::Fix] {
        for threads in [1, 2, 3, 8] {
            let (status, out, err) = probe::run(mode, threads, &args, Some(dir.path()), &env);
            let what = format!("{mode:?} at {threads} threads");
            assert_eq!(status, 0, "{what}: {}", String::from_utf8_lossy(&err));
            let m3z = std::fs::read(dir.path().join("small.m3z")).unwrap();
            // (standard output with its timings masked, standard error, the morph)
            let got = [&untimed(&out), &err, &m3z].map(|b| hex(b));
            let expected = if mode == UpstreamDefects::Fix {
                FIX_SHA256
            } else {
                [
                    OFFICIAL_STDOUT_SHA256,
                    OFFICIAL_STDERR_SHA256,
                    OFFICIAL_M3Z_SHA256,
                ]
            };
            assert_eq!(got, expected, "{what}");
        }
    }
}
