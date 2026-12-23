// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mris_topo_fixer`'s golden cases on every platform (relay 76 of track D): the program on the
//! subject `golden` of `mris_fix_topology_golden/common.rs` (a sphere of 98 vertices with a handle,
//! its sphere copied to `lh.qsphere`, a 32^3 brain and wm volume): recon-all's call (the surface
//! intersects itself: the program stops), the same without the intersection checks (`-int`: every
//! defect corrected, the patches matched; `-pct 0`: one attempt per loop; the defects'
//! identification's hash table of the sphere takes a debug build a few seconds, so one full run).
//! `check.py --golden` also compares a third case on these inputs (`-minimal -asc -int -errors`,
//! defect 1) with the official program. The SHA-256 of each case's
//! exit status, its streams (the time masked, larmorx's notices left out) and its outputs' digests.
//! With `reproduce` the value is the official program's: `validation/probes/fs-topo-fixer/check.py
//! --golden` found the port's outputs, streams and status equal to FreeSurfer 8.2.0's on these
//! inputs (Linux x64); the default's value is the port's own on Linux x64.

#[path = "mris_fix_topology_golden/common.rs"]
mod fixgold;

use std::path::Path;

use larmorx_core::defects::UpstreamDefects;
use larmorx_freesurfer_core::run::{Environment, Settings};
use sha2::{Digest, Sha256};

/// Recorded 2026-12-22 (the port's `reproduce`, equal to the official program's: `check.py --golden`).
const OFFICIAL_SHA256: &str = "c6daa0c853f1d132ea9bdf1a3e1d505e5e7308dc299d191c4ac62edf5e1713b2";
/// The port's default on Linux x64 (the same as `reproduce` here: the defects these cases reach do
/// not change their outputs).
const FIX_SHA256: &str = "c6daa0c853f1d132ea9bdf1a3e1d505e5e7308dc299d191c4ac62edf5e1713b2";

const OUTS: [&str; 3] = [
    "golden/surf/lh.input",
    "golden/surf/lh.defects",
    "golden/surf/lh.orig.premesh",
];

/// The cases' arguments.
fn cases() -> Vec<Vec<String>> {
    let w = |a: &[&str]| a.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
    let recon = [
        "-orig_name",
        "orig.nofix",
        "-out_name",
        "orig.premesh",
        "-mgz",
        "-warnings",
        "-seed",
        "1234",
    ];
    let mut no_int = recon.to_vec();
    no_int.extend(["-int", "-pct", "0", "golden", "lh"]);
    vec![w(&[&recon[..], &["golden", "lh"]].concat()), w(&no_int)]
}

/// Writes the inputs into `dir`: the shared subject, its sphere as `lh.qsphere`.
pub fn write_inputs(dir: &Path) {
    fixgold::write_inputs(dir);
    let surf = dir.join("golden").join("surf");
    std::fs::copy(surf.join("lh.qsphere.nofix"), surf.join("lh.qsphere")).expect("copied");
}

/// The streams as the hash takes them: standard output, then standard error without larmorx's
/// notices and with its `topology fixing took <m> minutes` masked.
fn mask(out: &str, err: &str) -> String {
    let mut t = out.to_owned();
    t.push_str("--\n");
    for l in err.split_inclusive('\n') {
        if l.starts_with("larmorx: ") {
            continue;
        }
        if l.starts_with("topology fixing took ") {
            t.push_str("topology fixing took <m> minutes\n");
        } else {
            t.push_str(l);
        }
    }
    t
}

/// The cases run in `dir` with `mode` at `threads`: each case's status, masked streams and
/// outputs' digests.
fn cases_digest(dir: &Path, mode: UpstreamDefects, threads: usize) -> String {
    let mut h = Sha256::new();
    for (k, args) in cases().iter().enumerate() {
        for name in OUTS {
            let _ = std::fs::remove_file(dir.join(name));
        }
        write_inputs(dir);
        let sdir = dir.to_str().expect("a UTF-8 folder").to_owned();
        let settings = Settings {
            threads,
            mode,
            env: Environment::from_pairs([
                ("OMP_NUM_THREADS", "1"),
                ("USER", "golden"),
                ("SUBJECTS_DIR", sdir.as_str()),
            ]),
            dir: Some(dir.to_path_buf()),
        };
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let status = larmorx_freesurfer_topology::mris_topo_fixer::main::run(
            args, &settings, &mut out, &mut err,
        );
        let text = mask(
            &String::from_utf8_lossy(&out),
            &String::from_utf8_lossy(&err),
        )
        .replace(&sdir, "<dir>");
        h.update(format!("case {k} {status}\n{text}"));
        for name in OUTS {
            h.update(format!("{name} {}\n", fixgold::digest(&dir.join(name))));
        }
    }
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

#[test]
fn reproduce_gives_the_official_outputs() {
    let dir = tempfile::tempdir().expect("a folder");
    assert_eq!(
        cases_digest(dir.path(), UpstreamDefects::Reproduce, 1),
        OFFICIAL_SHA256
    );
}

#[test]
fn fix_gives_the_recorded_outputs() {
    let dir = tempfile::tempdir().expect("a folder");
    assert_eq!(
        cases_digest(dir.path(), UpstreamDefects::Fix, 1),
        FIX_SHA256
    );
}

/// Release builds only (the gates' and the orchestrator's runs).
#[test]
#[cfg_attr(debug_assertions, ignore)]
fn four_threads_give_the_one_thread_outputs() {
    let d1 = tempfile::tempdir().expect("a folder");
    let d4 = tempfile::tempdir().expect("a folder");
    assert_eq!(
        cases_digest(d4.path(), UpstreamDefects::Reproduce, 4),
        cases_digest(d1.path(), UpstreamDefects::Reproduce, 1)
    );
}

/// Prints both values (`cargo test --test mris_topo_fixer_golden -- --ignored --nocapture`), and
/// with `LARMORX_TOPO_FIXER_GOLDEN_DIR` leaves the inputs there for `check.py --golden`.
#[test]
#[ignore]
fn print_digests() {
    if let Some(d) = std::env::var_os("LARMORX_TOPO_FIXER_GOLDEN_DIR") {
        write_inputs(Path::new(&d));
    }
    let dir = tempfile::tempdir().expect("a folder");
    println!(
        "OFFICIAL_SHA256 {}",
        cases_digest(dir.path(), UpstreamDefects::Reproduce, 1)
    );
    println!(
        "FIX_SHA256 {}",
        cases_digest(dir.path(), UpstreamDefects::Fix, 1)
    );
}
