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
use larmorx_freesurfer_deform::asynch::Stepper;

/// Recorded 2026-12-22 from the official program on Linux x64 (`prog.py --golden`): 76 cases.
const OFFICIAL_SHA256: &str = "22ceba9a60781fdf7ca286591c82ed33155653e0a262f2b3774b0daf95388617";
/// Recorded 2026-12-22 from FreeSurfer's program with its positioning replaced (`prog.py --unit`):
/// 36 cases, 24 fields before each positioning, FreeSurfer's side run 20 times each with one answer.
const UNIT_SHA256: &str = "8be4de925cff4e5a1a708a8388b01d7f0145a557a5450eff23f024f31957dcbc";
/// The port's defaults on Linux x64 (the state before each positioning on 7 of the cases).
const FIX_SHA256: &str = "a4685f2a2f1b8b55cc4a0fe8a30ef05d1743fe193d43ed1aee23eedfda1c757e";
const UNIT_FIX_SHA256: &str = "da2453c93ad6de0f403c512aaa82bc1d7556104addc5e6dc39627e63276d20cf";

/// Recorded 2026-12-23 from the official program on Linux x64 (`prog.py --placed`): 74 whole
/// placements, FreeSurfer run 20 times each with one answer.
const PLACED_SHA256: &str = "1dbb4fb85abc8f603b8e18746116fe91f3adf45196de7ae4bf176321bd19df3c";
/// Recorded 2026-12-23 from FreeSurfer's own function (`prog.py --step`): 20 cases of four tries.
const STEP_SHA256: &str = "49d56b724ea6f405983e44d8b295e853fec02d700ca13898ad3f355ae16dd0ba";
/// The port's own value of a few of those placements (the whole set, which only optimized builds
/// run, is FreeSurfer's).
const FEW_SHA256: &str = "9b7fcba61de921f305b5ed2a50e3709a29245e023a17d645d1280c9d69b4d439";
/// The port's defaults on Linux x64: the placements of `fix_placed_cases`, the time step's cases.
const PLACED_FIX_SHA256: &str = "67d3a00ab5e5c1e9e81563c1b2dc8c6b672c953d23dcd25bb37a25019780c534";
const STEP_FIX_SHA256: &str = "bd1b780a9ce0a9b1265fc9445d7aaaa05db6fde60df6c472ddae5af3e4528708";
/// The same with FS-1862 corrected.
const STEP_SEEING_SHA256: &str = "2734b4bdf3d19583cf277b02dd6895f916cd753dc1fedc3ab058c55a4648242c";

fn placed(cases: &[common::Case], mode: UpstreamDefects) -> String {
    let dir = tempfile::tempdir().expect("a folder");
    common::cases_digest(dir.path(), cases, mode)
}

fn step(mode: UpstreamDefects, how: fn() -> Stepper) -> String {
    let dir = tempfile::tempdir().expect("a folder");
    common::step_digest(dir.path(), mode, how)
}

/// (Minutes without optimization: [`FEW_SHA256`] is checked there.)
#[test]
#[cfg_attr(debug_assertions, ignore)]
fn reproduce_places_the_surfaces_where_the_official_program_does() {
    let v = placed(&common::placed_cases(), UpstreamDefects::Reproduce);
    assert_eq!(v, PLACED_SHA256);
}

#[test]
fn reproduce_places_a_few_surfaces_the_same_way() {
    let v = placed(&common::few_placed_cases(), UpstreamDefects::Reproduce);
    assert_eq!(v, FEW_SHA256);
}

#[test]
fn fix_places_the_recorded_surfaces() {
    let v = placed(&common::fix_placed_cases(), UpstreamDefects::Fix);
    assert_eq!(v, PLACED_FIX_SHA256);
}

/// FS-2196: by default the track file is one of version 2 that every reader places alike: its lines begin at vertices of
/// the surface written, through the matrix in its header (`x = M ((p / size) - 0.5)`, as TrackVis and nibabel read it).
#[test]
fn the_track_file_lies_on_the_surface() {
    let dir = tempfile::tempdir().expect("a folder");
    let case = common::tracks_case();
    let (status, text) =
        common::run_args(dir.path(), &case.args, &case.outputs, UpstreamDefects::Fix);
    assert_eq!(status, 0, "{text}");
    let b = std::fs::read(dir.path().join("p.trk")).expect("written");
    let float = |k: usize| f32::from_le_bytes(b[k..k + 4].try_into().expect("4 bytes"));
    let int = |k: usize| i32::from_le_bytes(b[k..k + 4].try_into().expect("4 bytes"));
    assert_eq!((int(992), int(996)), (2, 1000));
    assert_eq!(float(500), 1.0);
    let size = [float(12), float(16), float(20)];
    let m: Vec<f32> = (0..12).map(|k| float(440 + 4 * k)).collect();
    // the axes' letters: where each column of the matrix points
    for (col, letter) in b[948..951].iter().enumerate() {
        let k = (0..3)
            .max_by(|&i, &j| m[4 * i + col].abs().total_cmp(&m[4 * j + col].abs()))
            .expect("three rows");
        let of = [*b"LR", *b"PA", *b"IS"][k];
        assert_eq!(*letter, of[usize::from(m[4 * k + col] > 0.0)]);
    }
    let surface = common::scanner_vertices(&dir.path().join("lh.out"));
    let (mut at, mut lines) = (1000, 0);
    while at < b.len() {
        let n = usize::try_from(int(at)).expect("a count");
        assert_eq!(n, 10);
        let p: [f32; 3] = std::array::from_fn(|k| float(at + 4 + 4 * k) / size[k] - 0.5);
        let x: [f32; 3] = std::array::from_fn(|i| {
            (0..3).map(|j| m[4 * i + j] * p[j]).sum::<f32>() + m[4 * i + 3]
        });
        let near = surface
            .iter()
            .map(|v| (0..3).map(|k| (v[k] - x[k]).powi(2)).sum::<f32>().sqrt())
            .fold(f32::INFINITY, f32::min);
        assert!(near < 1e-4, "{x:?}: {near} mm from the nearest vertex");
        at += 4 + n * 16;
        lines += 1;
    }
    assert_eq!(lines, int(988));
    assert!(lines > 5);
}

/// The step that evaluates every vertex at once and the one that takes them in turn give
/// FreeSurfer's.
#[test]
fn the_time_step_is_freesurfers_both_ways() {
    for how in [at_once, in_turn] {
        assert_eq!(step(UpstreamDefects::Reproduce, how), STEP_SHA256);
        assert_eq!(step(UpstreamDefects::Fix, how), STEP_FIX_SHA256);
    }
}

fn at_once() -> Stepper {
    Stepper::new(false)
}

fn in_turn() -> Stepper {
    Stepper::new(true)
}

/// FS-1862 corrected (kept as FreeSurfer's in both modes): what the correction gives, both ways.
#[test]
fn the_time_step_that_looks_where_the_faces_are() {
    fn seeing(mut s: Stepper) -> Stepper {
        s.where_they_are = true;
        s
    }
    let fix = UpstreamDefects::Fix;
    assert_eq!(step(fix, || seeing(at_once())), STEP_SEEING_SHA256);
    assert_eq!(step(fix, || seeing(in_turn())), STEP_SEEING_SHA256);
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

/// Prints the nine values (`cargo test --release --test mris_place_surface_golden -- --ignored
/// --nocapture` on Linux x64 records them).
#[test]
#[ignore]
fn print_digests() {
    use UpstreamDefects::{Fix, Reproduce};
    for mode in [Reproduce, Fix] {
        println!("{mode:?} {} unit {}", whole(mode), unit(mode));
        println!("{mode:?} step {}", step(mode, at_once));
    }
    let all = placed(&common::placed_cases(), Reproduce);
    let few = placed(&common::few_placed_cases(), Reproduce);
    let fix = placed(&common::fix_placed_cases(), Fix);
    println!("placed {all} few {few} fix {fix}");
}
