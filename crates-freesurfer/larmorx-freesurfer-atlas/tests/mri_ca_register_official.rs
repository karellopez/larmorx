// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mri_ca_register`'s program (track A's relay 68) against FreeSurfer 8.2.0's official
//! `mri_ca_register` on every platform: the SHA-256 of the official program's standard output (its
//! times, peak memory and thread count masked: [`masked`]), standard error and written morph for
//! the fs-careg probe's small synthetic case (fs.gca's `tests/careg/probe.rs`,
//! `probe::small_inputs`) with recon-all's options but `-align-after`, and for the renormalization
//! case (`probe::renorm_inputs`, relay 69) with `-align-after` and a short schedule (its structures'
//! fits, the label intensities' file), recorded by `validation/probes/fs-careg/program.py --pins`
//! on Linux x64 from the official program at one thread (2026-12-14), against the port's in both
//! modes at 1, 2 and 5 threads (one answer for any count).

#[path = "../../larmorx-freesurfer-gca/tests/careg/probe.rs"]
mod probe;

use larmorx_core::defects::UpstreamDefects;
use larmorx_freesurfer_atlas::mri_ca_register::main::run_with;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::run::Environment;
use sha2::{Digest, Sha256};

/// The command line (`program.py`'s case `default`).
const ARGS: &[&str] = &[
    "-nobigventricles",
    "-T",
    "small.lta",
    "small.mgh",
    "small.gca",
    "out.m3z",
];

const OFFICIAL_STDOUT_SHA256: &str =
    "af4b41aa739e2ed1d14a65c90b8f03262c322cb45bb4f147cd2d7fc335d9331b";
const OFFICIAL_STDERR_SHA256: &str =
    "25028d63eae5598f66c6b65e2711650d04be98a3533ccd8056d1a1139539c24c";
const OFFICIAL_M3Z_SHA256: &str =
    "41ae5f650c16a5f64fdda2bd419015fcf9096f2a30f59f9036aba01a6c8fc262";

/// `program.py`'s `pin_mask`: each line that prints a time, the peak memory or the thread count
/// cut where the number starts (`#GCAMreg# ... tsec `, `GCAMregister done in `, `... tmin = `,
/// `mri_ca_register took `, `#VMPC# `, `FSRUNTIME@ `, `== Number of threads available to `,
/// `GCAmapRenormalizeWithAlignment() took `).
fn masked(b: &[u8]) -> Vec<u8> {
    let text = String::from_utf8_lossy(b);
    let mut out = String::new();
    for line in text.split_inclusive('\n') {
        let cut = if line.starts_with("#GCAMreg# ") {
            line.rfind(" tsec ").map(|k| k + 6)
        } else if let Some(k) = line.find(" tmin = ") {
            Some(k + 8)
        } else {
            [
                "GCAMregister done in ",
                "mri_ca_register took ",
                "#VMPC# ",
                "FSRUNTIME@ ",
                "== Number of threads available to ",
                "GCAmapRenormalizeWithAlignment() took ",
            ]
            .iter()
            .find(|p| line.starts_with(**p))
            .map(|p| p.len())
        };
        match cut {
            Some(k) => {
                out.push_str(&line[..k]);
                out.push_str("<>\n");
            }
            None => out.push_str(line),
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
    let args: Vec<String> = ARGS.iter().map(|s| s.to_string()).collect();
    let env = Environment::from_pairs(Vec::<(String, String)>::new());
    for mode in [UpstreamDefects::Reproduce, UpstreamDefects::Fix] {
        for threads in [1, 2, 5] {
            let mut g = Globals::new(mode);
            let (mut out, mut err) = (Vec::new(), Vec::new());
            let status = run_with(
                &mut g,
                &args,
                &env,
                Some(dir.path()),
                threads,
                &mut out,
                &mut err,
            );
            let what = format!("{mode:?} at {threads} threads");
            assert_eq!(status, 0, "{what}: {}", String::from_utf8_lossy(&err));
            assert_eq!(
                hex(&masked(&out)),
                OFFICIAL_STDOUT_SHA256,
                "{what}: standard output (times masked)"
            );
            assert_eq!(hex(&err), OFFICIAL_STDERR_SHA256, "{what}: standard error");
            let m3z = std::fs::read(dir.path().join("out.m3z")).unwrap();
            assert_eq!(hex(&m3z), OFFICIAL_M3Z_SHA256, "{what}: the morph");
        }
    }
}

/// The renormalization case's command line (`program.py`'s `RENORM["align-short"]`).
const RENORM_ARGS: &[&str] = &[
    "-align-after",
    "-levels",
    "1",
    "-n",
    "1",
    "-T",
    "renorm.lta",
    "renorm.mgh",
    "renorm.gca",
    "out.m3z",
];

const RENORM_STDOUT_SHA256: &str =
    "92e76a90e04daffccda624657dbfb1fe0ce97b55f091607865b84957d838de90";
const RENORM_STDERR_SHA256: &str =
    "3023d7357343160f1e1ae6aa4e63b8f7144e752a70c8e94ee718f9e88e6796e2";
const RENORM_M3Z_SHA256: &str =
    "2ba2b29f1989030544a10837fd763caeffb36aa7e254618db506df94b64bdd01";
const RENORM_INTENSITIES_SHA256: &str =
    "833a9d8ce032d3f2a56cffb483b6d2ba564939fec898a80bae1a9781b83e4de0";

#[test]
fn renormalization_case_gives_the_official_outputs_at_any_thread_count() {
    let dir = tempfile::tempdir().unwrap();
    probe::renorm_inputs(dir.path());
    let args: Vec<String> = RENORM_ARGS.iter().map(|s| s.to_string()).collect();
    let env = Environment::from_pairs(Vec::<(String, String)>::new());
    for mode in [UpstreamDefects::Reproduce, UpstreamDefects::Fix] {
        for threads in [1, 2, 5] {
            let mut g = Globals::new(mode);
            let (mut out, mut err) = (Vec::new(), Vec::new());
            let status = run_with(
                &mut g,
                &args,
                &env,
                Some(dir.path()),
                threads,
                &mut out,
                &mut err,
            );
            let what = format!("{mode:?} at {threads} threads");
            assert_eq!(status, 0, "{what}: {}", String::from_utf8_lossy(&err));
            assert_eq!(
                hex(&masked(&out)),
                RENORM_STDOUT_SHA256,
                "{what}: standard output (times masked)"
            );
            assert_eq!(hex(&err), RENORM_STDERR_SHA256, "{what}: standard error");
            let m3z = std::fs::read(dir.path().join("out.m3z")).unwrap();
            assert_eq!(hex(&m3z), RENORM_M3Z_SHA256, "{what}: the morph");
            let t = std::fs::read(dir.path().join("out.label_intensities.txt")).unwrap();
            assert_eq!(
                hex(&t),
                RENORM_INTENSITIES_SHA256,
                "{what}: the label intensities"
            );
        }
    }
}
