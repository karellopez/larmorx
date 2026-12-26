// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! What the surface programs do when a file of theirs cannot be written, and `mris_sphere -expand`'s
//! diagnostic files: `mris_sphere` (FS-1751), `mris_inflate` (FS-1883) and `mris_smooth` (FS-1884)
//! end with FreeSurfer's status 0 with `reproduce` and with 1 by default, each naming the defect;
//! `-expand` with `-w` writes the distances to the targets and the targets' surface, and with
//! `-debug` before it (FS-1882) FreeSurfer crashes where the default goes on.

#[path = "mris_sphere_golden/common.rs"]
mod common;

use std::path::Path;

use larmorx_core::defects::UpstreamDefects;
use larmorx_freesurfer_core::run::{Environment, Settings};
use larmorx_freesurfer_topology::{mris_inflate, mris_smooth, mris_sphere};

type Main = fn(&[String], &Settings, &mut dyn std::io::Write, &mut dyn std::io::Write) -> u8;

fn run(main: Main, dir: &Path, args: &[&str], mode: UpstreamDefects) -> (u8, String, String) {
    let settings = Settings {
        threads: 1,
        mode,
        env: Environment::from_pairs([("OMP_NUM_THREADS", "1")]),
        dir: Some(dir.to_path_buf()),
    };
    let args: Vec<String> = args.iter().map(|a| (*a).to_owned()).collect();
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let status = main(&args, &settings, &mut out, &mut err);
    (
        status,
        String::from_utf8_lossy(&out).into_owned(),
        String::from_utf8_lossy(&err).into_owned(),
    )
}

#[test]
fn an_output_that_cannot_be_written_ends_with_status_1_by_default() {
    let tmp = tempfile::tempdir().expect("a folder");
    let dir = tmp.path();
    common::write_inputs(dir);
    let sphere: &[&str] = &[
        "-q",
        "-seed",
        "1",
        "-in",
        "3",
        "-n",
        "2",
        "lh.cube",
        "no/lh.out",
    ];
    let inflate: &[&str] = &["-n", "2", "lh.cube", "no/lh.out"];
    let smooth: &[&str] = &["-n", "1", "-nw", "lh.cube", "no/lh.out"];
    let calls: [(Main, &[&str], &str); 3] = [
        (mris_sphere::main::run, sphere, "FS-1751"),
        (mris_inflate::main::run, inflate, "FS-1883"),
        (mris_smooth::main::run, smooth, "FS-1884"),
    ];
    for (main, args, id) in calls {
        for (mode, want) in [(UpstreamDefects::Reproduce, 0), (UpstreamDefects::Fix, 1)] {
            let (status, _, err) = run(main, dir, args, mode);
            assert_eq!(status, want, "{id} {mode:?}: {err}");
            assert!(err.contains(id), "{id} {mode:?}: {err}");
        }
        // the same call into the folder: status 0, no word
        let mut args = args.to_vec();
        *args.last_mut().unwrap() = "lh.out";
        let (status, _, err) = run(main, dir, &args, UpstreamDefects::Fix);
        assert_eq!(status, 0, "{err}");
        assert!(!err.contains(id), "{err}");
    }
}

#[test]
fn the_expansions_diagnostic_files() {
    let tmp = tempfile::tempdir().expect("a folder");
    let dir = tmp.path();
    common::write_inputs(dir);
    let call = [
        "-expand", "0.5", "-w", "5", "-q", "-seed", "1", "-in", "4", "-n", "1", "lh.cube", "lh.out",
    ];
    let (status, out, err) = run(mris_sphere::main::run, dir, &call, UpstreamDefects::Fix);
    assert_eq!(status, 0, "{err}");
    assert!(
        out.contains("writing target surface distances to out.target_dist.0.mgz\n"),
        "{out}"
    );
    assert!(
        out.contains("writing target surface to out.targets.0\n"),
        "{out}"
    );
    assert!(dir.join("out.targets.0").is_file());
    assert!(dir.join("lh.out.target_dist.0.mgz").is_file());

    let mut debug = vec!["-debug"];
    debug.extend(call);
    for (mode, want) in [(UpstreamDefects::Reproduce, 139), (UpstreamDefects::Fix, 0)] {
        let (status, _, err) = run(mris_sphere::main::run, dir, &debug, mode);
        assert_eq!(status, want, "{mode:?}: {err}");
        assert!(err.contains("FS-1882"), "{mode:?}: {err}");
    }
}
