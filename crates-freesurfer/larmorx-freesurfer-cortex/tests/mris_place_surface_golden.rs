// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mris_place_surface`'s golden cases on every platform (`mris_place_surface_golden/common.rs`):
//! the program's runs that end before the positioning, hashed as `validation/probes/
//! fs-place-surface/prog.py --golden` hashes FreeSurfer 8.2.0's official program's on the same
//! inputs, and the state before each positioning (the surface after the reading, the
//! preprocessing, the ripping and the target intensities of every scale), hashed as `prog.py
//! --unit` hashes FreeSurfer's program built with its positioning replaced; both against the
//! port's own Linux x64 values with the default.

#[path = "mris_place_surface_golden/common.rs"]
mod common;

use larmorx_core::defects::UpstreamDefects;

/// Recorded 2026-12-22 from the official program on Linux x64 (`prog.py --golden`): 76 cases.
const OFFICIAL_SHA256: &str = "22ceba9a60781fdf7ca286591c82ed33155653e0a262f2b3774b0daf95388617";
/// Recorded 2026-12-22 from FreeSurfer's program with its positioning replaced (`prog.py --unit`):
/// 36 cases, 24 fields before each positioning, FreeSurfer's side run 20 times each with one answer.
const UNIT_SHA256: &str = "8be4de925cff4e5a1a708a8388b01d7f0145a557a5450eff23f024f31957dcbc";
/// The port's defaults on Linux x64 (the state before each positioning on 7 of the cases).
const FIX_SHA256: &str = "a4685f2a2f1b8b55cc4a0fe8a30ef05d1743fe193d43ed1aee23eedfda1c757e";
const UNIT_FIX_SHA256: &str = "da2453c93ad6de0f403c512aaa82bc1d7556104addc5e6dc39627e63276d20cf";

/// Recorded 2026-12-23 from the official program on Linux x64 (`prog.py --placed`): 54 whole
/// placements, FreeSurfer run 20 times each with one answer.
const PLACED_SHA256: &str = "21cb108f552c1f1461076c2c7ff3b1a974ba0a5e56a30e43f57df7843d3d048d";
/// Recorded 2026-12-23 from FreeSurfer's own function (`prog.py --step`): 17 cases of four tries.
const STEP_SHA256: &str = "3944a6bd9dfc67214e84bf66dc7178ac6e68e1d3498c5b511bffc7592b1337a3";
/// The port's defaults on Linux x64: 6 placements, the time step's cases.
const PLACED_FIX_SHA256: &str = "852c8d76b71a27ab4ca76945e8aeadf51ace26e41b7bffe81b1276c8b14b7d77";
const STEP_FIX_SHA256: &str = "d809129fe477749fb9f05038b20009f564ebed4552f4afa07c3a17f1b3d3c4b7";

fn placed(mode: UpstreamDefects) -> String {
    let dir = tempfile::tempdir().expect("a folder");
    let cases = match mode {
        UpstreamDefects::Fix => common::fix_placed_cases(),
        _ => common::placed_cases(),
    };
    common::cases_digest(dir.path(), &cases, mode)
}

fn step(mode: UpstreamDefects, slow: bool) -> String {
    let dir = tempfile::tempdir().expect("a folder");
    common::step_digest(dir.path(), mode, slow)
}

#[test]
fn reproduce_places_the_surfaces_where_the_official_program_does() {
    assert_eq!(placed(UpstreamDefects::Reproduce), PLACED_SHA256);
}

#[test]
fn fix_places_the_recorded_surfaces() {
    assert_eq!(placed(UpstreamDefects::Fix), PLACED_FIX_SHA256);
}

/// The step that evaluates every vertex at once and the one that takes them in turn give
/// FreeSurfer's.
#[test]
fn the_time_step_is_freesurfers_both_ways() {
    for slow in [false, true] {
        assert_eq!(
            step(UpstreamDefects::Reproduce, slow),
            STEP_SHA256,
            "{slow}"
        );
        assert_eq!(step(UpstreamDefects::Fix, slow), STEP_FIX_SHA256, "{slow}");
    }
}

fn whole(mode: UpstreamDefects) -> String {
    let dir = tempfile::tempdir().expect("a folder");
    common::cases_digest(dir.path(), &common::cases(), mode)
}

fn unit(mode: UpstreamDefects) -> String {
    let dir = tempfile::tempdir().expect("a folder");
    let cases = match mode {
        UpstreamDefects::Fix => common::fix_unit_cases(),
        _ => common::unit_cases(),
    };
    common::unit_digest(dir.path(), &cases, mode)
}

#[test]
fn reproduce_gives_the_official_outputs() {
    assert_eq!(whole(UpstreamDefects::Reproduce), OFFICIAL_SHA256);
}

#[test]
fn reproduce_gives_the_official_state_before_each_positioning() {
    assert_eq!(unit(UpstreamDefects::Reproduce), UNIT_SHA256);
}

#[test]
fn fix_gives_the_recorded_outputs() {
    assert_eq!(whole(UpstreamDefects::Fix), FIX_SHA256);
    assert_eq!(unit(UpstreamDefects::Fix), UNIT_FIX_SHA256);
}

/// Prints the eight values (`cargo test --test mris_place_surface_golden -- --ignored
/// --nocapture` on Linux x64 records them).
#[test]
#[ignore]
fn print_digests() {
    for mode in [UpstreamDefects::Reproduce, UpstreamDefects::Fix] {
        println!("{mode:?} {} unit {}", whole(mode), unit(mode));
        println!(
            "{mode:?} placed {} step {}",
            placed(mode),
            step(mode, false)
        );
    }
}
