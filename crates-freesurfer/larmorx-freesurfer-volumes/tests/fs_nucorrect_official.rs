// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mri_nu_correct.mni` against FreeSurfer 8.2.0's official script: the SHA-256 of the official
//! script's canonical texts (`fs_scripts/cases.rs`: status, both streams, every file the case's
//! folder then holds, what varies from run to run masked) for every case of the script but the
//! heavy ones, recorded by `validation/probes/fs-scripts/check.py` on Linux x64 (`/bin/tcsh`
//! 6.21.00, GNU coreutils 8.32, GNU bc 1.07.1, the C locale, `TZ=UTC`; MNI's `nu_correct` not on
//! the `PATH`), against the port's texts with `reproduce` on Unix (a case holding a form the port
//! does not reproduce hashed as `UNMODELLED`); the default's texts against their Linux x64 value
//! everywhere, and differing from `reproduce` only with a notice. The quick set, which a debug
//! build runs on every platform, holds the command line's cases and recon-all's call on a 32^3
//! volume with a few of its options: the script's golden cases.

#[path = "fs_scripts/cases.rs"]
mod cases;

use larmorx_core::defects::UpstreamDefects;
use sha2::{Digest, Sha256};

/// Recorded 2026-12-23 by `check.py` from the official script (two cases more than on 2026-12-10 are
/// reproduced: the order of a failing program's lines): every case but the heavy ones
/// (`full`), and the quick ones a debug build runs; their counts and those not reproduced.
const OFFICIAL_SHA256: &str = "c5cad3f59a031c3555395cead84a2a241e9eac6768184de5e06ab1d4a8814f99";
const N: usize = 83;
const UNMODELLED: usize = 2;
const OFFICIAL_SHA256_QUICK: &str =
    "cb3f412ab11fea138bcaec4fab96896be3560b1f14d34dcf05017a1ded0fefc3";
const N_QUICK: usize = 48;
const UNMODELLED_QUICK: usize = 0;
/// The default's values on Linux x64 (`print_digests`).
const FIX_SHA256: &str = "587b2efbb46e677a40a1d02702eb889e17c601a09062b3ec9103999700354e44";
const FIX_SHA256_QUICK: &str = "3e2f949bf79bee3c375c3c043c02ea2ad2a8d8f68bd95da201f2293355d1c22b";

fn hex(h: Sha256) -> String {
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

fn set(quick: bool) -> Vec<usize> {
    cases::cases()
        .iter()
        .enumerate()
        .filter(|(_, c)| c.prog == cases::NU && !c.heavy && (!quick || c.quick))
        .map(|(k, _)| k)
        .collect()
}

fn full_set_runs() -> bool {
    !cfg!(debug_assertions) || std::env::var_os("FS_SCRIPTS_FULL").is_some()
}

/// The cases of `set`, each in its own folder, side by side (a debug build stays fast).
fn texts(ks: &[usize], mode: UpstreamDefects) -> Vec<(String, Vec<String>)> {
    std::thread::scope(|sc| {
        let hs: Vec<_> = ks
            .chunks(ks.len().div_ceil(8).max(1))
            .map(|part| {
                sc.spawn(move || {
                    part.iter()
                        .map(|&k| cases::run_case(k, mode))
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        hs.into_iter()
            .flat_map(|h| h.join().expect("a case"))
            .collect()
    })
}

/// `reproduce`'s digest on Unix (the case count, those not reproduced, the digest), and the
/// default's, which differs from `reproduce` only with a notice; each case run once per mode.
fn digests(quick: bool) -> (Option<(usize, usize, String)>, String) {
    let ks = set(quick);
    let fixed = texts(&ks, UpstreamDefects::Fix);
    let reproduced = cfg!(unix).then(|| {
        let r = texts(&ks, UpstreamDefects::Reproduce);
        let (mut h, mut unmodelled) = (Sha256::new(), 0);
        for ((k, (f, ids)), (text, r_ids)) in ks.iter().zip(&fixed).zip(&r) {
            assert!(text == f || !ids.is_empty(), "case {k}");
            if r_ids.iter().any(|i| i == "UNMODELLED") {
                unmodelled += 1;
                h.update(b"UNMODELLED\n");
            } else {
                h.update(text.as_bytes());
                h.update(b"\n");
            }
        }
        (ks.len(), unmodelled, hex(h))
    });
    let mut h = Sha256::new();
    for (f, _) in &fixed {
        h.update(f.as_bytes());
        h.update(b"\n");
    }
    (reproduced, hex(h))
}

#[test]
fn quick_cases_give_the_official_outputs() {
    let (r, f) = digests(true);
    if let Some((n, u, h)) = r {
        assert_eq!(
            (n, u, h.as_str()),
            (N_QUICK, UNMODELLED_QUICK, OFFICIAL_SHA256_QUICK)
        );
    }
    assert_eq!(f, FIX_SHA256_QUICK);
}

#[test]
fn every_case_gives_the_official_outputs() {
    if !full_set_runs() {
        eprintln!("skipped in a debug build (set FS_SCRIPTS_FULL to run it)");
        return;
    }
    if cfg!(unix) {
        let (r, f) = digests(false);
        let (n, u, h) = r.expect("on Unix");
        assert_eq!((n, u, h.as_str()), (N, UNMODELLED, OFFICIAL_SHA256));
        assert_eq!(f, FIX_SHA256);
    }
}

/// Without `FREESURFER_HOME` (FS-2023) each quick case that succeeds gives the same text by default.
#[test]
fn without_an_installation_the_scripts_give_the_same() {
    let mut n = 0;
    for k in set(true) {
        if let Some((with, without)) = cases::without_installation(k) {
            assert_eq!(with, without, "case {k}");
            n += 1;
        }
    }
    println!("{n} cases");
    assert!(n > 0);
}

/// Prints both values (on Linux x64: `cargo test --release --test fs_nucorrect_official --
/// --ignored --nocapture`).
#[test]
#[ignore]
fn print_digests() {
    for quick in [true, false] {
        let (r, f) = digests(quick);
        println!("quick {quick} reproduce {r:?}");
        println!("quick {quick} fix {f}");
    }
}

/// Prints each case's default text's digest (to compare two systems: `cargo test --release --test
/// fs_nucorrect_official -- --ignored --nocapture print_case_digests`).
#[test]
#[ignore]
fn print_case_digests() {
    for (k, (f, _)) in set(false)
        .iter()
        .zip(texts(&set(false), UpstreamDefects::Fix))
    {
        let mut h = Sha256::new();
        h.update(f.as_bytes());
        println!("case {k} {}", hex(h));
    }
}

/// Prints the default's canonical text of the case `NU_CASE` names (to compare two systems).
#[test]
#[ignore]
fn print_case_text() {
    let k: usize = std::env::var("NU_CASE")
        .ok()
        .and_then(|v| v.parse().ok())
        .expect("NU_CASE");
    let (f, ids) = cases::run_case(k, UpstreamDefects::Fix);
    println!("{f}\nnotices {ids:?}");
}
