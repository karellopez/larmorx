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

/// Recorded 2026-12-10 by `check.py` from the official script: every case but the heavy ones
/// (`full`), and the quick ones a debug build runs; their counts and those not reproduced.
const OFFICIAL_SHA256: &str = "4b2e74769a4476494f8decb52b64e002468bbeb827c878860b0da8337656a9f2";
const N: usize = 83;
const UNMODELLED: usize = 4;
const OFFICIAL_SHA256_QUICK: &str =
    "cb3f412ab11fea138bcaec4fab96896be3560b1f14d34dcf05017a1ded0fefc3";
const N_QUICK: usize = 48;
const UNMODELLED_QUICK: usize = 0;
/// The default's values on Linux x64 (`print_digests`).
const FIX_SHA256: &str = "0ebb609e14ee82e0cb974b4cd10c45a10727d24b8a0301cf3e7e2d85aca615fe";
const FIX_SHA256_QUICK: &str = "a84969c23a4cfdf613ca4a280dd51cb12e80c3c52076f74fe9e60acdbcd93d39";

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

fn reproduce_digest(quick: bool) -> (usize, usize, String) {
    let (mut h, mut n, mut unmodelled) = (Sha256::new(), 0, 0);
    for (text, ids) in texts(&set(quick), UpstreamDefects::Reproduce) {
        n += 1;
        if ids.iter().any(|i| i == "UNMODELLED") {
            unmodelled += 1;
            h.update(b"UNMODELLED\n");
        } else {
            h.update(text.as_bytes());
            h.update(b"\n");
        }
    }
    (n, unmodelled, hex(h))
}

fn fix_digest(quick: bool) -> String {
    let ks = set(quick);
    let fixed = texts(&ks, UpstreamDefects::Fix);
    if cfg!(unix) {
        let reproduced = texts(&ks, UpstreamDefects::Reproduce);
        for ((k, (f, ids)), (r, _)) in ks.iter().zip(&fixed).zip(&reproduced) {
            assert!(r == f || !ids.is_empty(), "case {k}");
        }
    }
    let mut h = Sha256::new();
    for (f, _) in &fixed {
        h.update(f.as_bytes());
        h.update(b"\n");
    }
    hex(h)
}

#[test]
fn quick_cases_give_the_official_outputs() {
    if cfg!(unix) {
        let (n, u, h) = reproduce_digest(true);
        assert_eq!(
            (n, u, h.as_str()),
            (N_QUICK, UNMODELLED_QUICK, OFFICIAL_SHA256_QUICK)
        );
    }
    assert_eq!(fix_digest(true), FIX_SHA256_QUICK);
}

#[test]
fn every_case_gives_the_official_outputs() {
    if !full_set_runs() {
        eprintln!("skipped in a debug build (set FS_SCRIPTS_FULL to run it)");
        return;
    }
    if cfg!(unix) {
        let (n, u, h) = reproduce_digest(false);
        assert_eq!((n, u, h.as_str()), (N, UNMODELLED, OFFICIAL_SHA256));
        assert_eq!(fix_digest(false), FIX_SHA256);
    }
}

/// Prints both values (on Linux x64: `cargo test --release --test fs_nucorrect_official --
/// --ignored --nocapture`).
#[test]
#[ignore]
fn print_digests() {
    for quick in [true, false] {
        println!("quick {quick} reproduce {:?}", reproduce_digest(quick));
        println!("quick {quick} fix {}", fix_digest(quick));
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
