// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mri_fill`'s golden cases on every platform: the program on 32^3 volumes made with integer
//! arithmetic (`mri_fill_golden/common.rs`; one of them `float` with NaNs), the
//! SHA-256 of each case's exit status, standard output, standard error (larmorx's notices and the
//! fill's time left out) and outputs' digests, against the value FreeSurfer 8.2.0's official
//! program gives on the same inputs (`validation/probes/fs-fill/prog.py --golden`, Linux x64) with
//! `reproduce`, and against the port's own Linux x64 value with the default.

#[path = "mri_fill_golden/common.rs"]
mod common;

use larmorx_core::defects::UpstreamDefects;
use sha2::{Digest, Sha256};

/// Recorded 2026-12-27 by `prog.py --golden` from the official program on Linux x64 (the port's
/// `reproduce` gives the same): twelve cases.
const OFFICIAL_SHA256: &str = "13f089c211c13363d8ed590f024ad507959e16e2f7debbdfd6146a933fad322e";
/// The port's default on Linux x64 (`cases_digest(Fix)`): `-lhonly` without a segmentation
/// refills only the left hemisphere (FS-1301), an error for `-rval` without its value (FS-1292),
/// status 1 for the unwritten output (FS-1299), an error for the morph cut short (FS-2070).
const FIX_SHA256: &str = "ff9dd62ef5d574245fba337030bfadab0d8919002284d150497bb1ccf6d63b31";

fn cases_digest(mode: UpstreamDefects) -> String {
    let dir = tempfile::tempdir().expect("a folder");
    let mut h = Sha256::new();
    for k in 0..common::cases().len() {
        let (status, text) = common::run_case(dir.path(), k, mode);
        // as prog.py --golden takes the official's text: without its last new lines
        h.update(format!(
            "case {k} {status}\n{}\n",
            text.trim_end_matches('\n')
        ));
        for name in common::OUTPUTS[k] {
            h.update(format!(
                "{name} {}\n",
                common::digest(&dir.path().join(name))
            ));
        }
    }
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

#[test]
fn reproduce_gives_the_official_outputs() {
    assert_eq!(cases_digest(UpstreamDefects::Reproduce), OFFICIAL_SHA256);
}

#[test]
fn fix_gives_the_recorded_outputs() {
    assert_eq!(cases_digest(UpstreamDefects::Fix), FIX_SHA256);
}

/// FS-1296: what never ends in FreeSurfer (seen: 40 s without an end, where the other cases take less than one) is an
/// error in both modes: one value, or two that differ by 1, for sides that overlap; a side "filled" with 0 in a volume so
/// small that the box of nothing holds voxels. The same settings where FreeSurfer ends are cases 10 and 11.
#[test]
fn what_never_ends_is_an_error() {
    let dir = tempfile::tempdir().expect("a folder");
    let small = common::small_volume(dir.path());
    let calls: [&[&str]; 3] = [
        &["-lval", "7", "-rval", "7", "wm.mgz", "out.mgz"],
        &["-lval", "300", "-rval", "301", "wm.mgz", "out.mgz"],
        &[
            "-T",
            "27",
            "-fillonly",
            "-lval",
            "0",
            "-rval",
            "0",
            "-lhv",
            "10",
            "4",
            "8",
            "-rhv",
            "3",
            "4",
            "8",
            &small,
            "out.mgz",
        ],
    ];
    for c in calls {
        let args: Vec<String> = c.iter().map(|w| (*w).to_owned()).collect();
        for mode in [UpstreamDefects::Reproduce, UpstreamDefects::Fix] {
            let (status, text) = common::run_args(dir.path(), &args, &[], mode);
            assert_eq!(status, 252, "{args:?}");
            assert!(text.contains("would never end"), "{args:?}: {text}");
            assert!(!dir.path().join("out.mgz").exists());
        }
    }
}

/// Prints both values (run on Linux x64 to record them: `cargo test --test mri_fill_golden --
/// --ignored --nocapture`).
#[test]
#[ignore]
fn print_digests() {
    println!("reproduce {}", cases_digest(UpstreamDefects::Reproduce));
    println!("fix {}", cases_digest(UpstreamDefects::Fix));
}
