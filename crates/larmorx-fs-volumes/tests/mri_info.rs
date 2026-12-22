// SPDX-License-Identifier: Apache-2.0
//! `mri_info` on small volumes made here. The whole comparison with FreeSurfer's program is the
//! parity suite `freesurfer-mri-info`; these are its rules in short, for every platform.

use std::io::Write;
use std::sync::{Arc, Mutex};

use larmorx_core::defects::UpstreamDefects;
use larmorx_fs_core::Environment;

#[derive(Clone, Default)]
struct Sink(Arc<Mutex<Vec<u8>>>);

impl Write for Sink {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(b);
        Ok(b.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// A volume of 2 x 3 x 4 floats (0, 1, 2, ...) of 1, 2 and 3 mm in the folder, axial.
fn volume(folder: &std::path::Path, name: &str) -> String {
    let mut b = Vec::new();
    for n in [1i32, 2, 3, 4, 1, 3, 0] {
        b.extend(n.to_be_bytes());
    }
    b.extend(1i16.to_be_bytes());
    let geometry = [
        1.0f32, 2.0, 3.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 5.0, 6.0, 7.0,
    ];
    b.extend(geometry.iter().flat_map(|v| v.to_be_bytes()));
    b.resize(284, 0);
    b.extend((0..24).flat_map(|v| (v as f32).to_be_bytes()));
    b.extend(
        [2000.0f32, 0.5, 30.0, 0.0, 0.0]
            .iter()
            .flat_map(|v| v.to_be_bytes()),
    );
    let path = folder.join(name);
    std::fs::write(&path, b).unwrap();
    path.to_str().unwrap().to_owned()
}

/// The exit status, standard output and standard error (without the byte 0 of FS-01).
fn run(args: &[&str], mode: UpstreamDefects) -> (i32, String, String) {
    let (out, err) = (Sink::default(), Sink::default());
    let args: Vec<Vec<u8>> = args.iter().map(|a| a.as_bytes().to_vec()).collect();
    let streams = (Box::new(out.clone()), Box::new(err.clone()));
    let env = Environment::new();
    let status = larmorx_fs_volumes::run("mri_info", &args, env, mode, streams.0, streams.1);
    let text = |s: Sink| {
        String::from_utf8(s.0.lock().unwrap().clone())
            .unwrap()
            .replace('\0', "")
    };
    (status.unwrap(), text(out), text(err))
}

#[test]
fn the_first_question_is_answered() {
    let dir = tempfile::tempdir().unwrap();
    let v = volume(dir.path(), "v.mgh");
    let ask = |options: &[&str]| run(&[&[&v[..]], options].concat(), UpstreamDefects::Fix).1;
    assert_eq!(ask(&["--dim"]), "2   3   4   1  \n");
    assert_eq!(ask(&["--DIM", "--tr"]), "2000\n");
    assert_eq!(ask(&["--ti", "--te", "--type"]), "30\nfloat\n");
    assert_eq!(ask(&["--ori", "--cras"]), "5 6 7\n");
    assert_eq!(ask(&["--center"]), "4.5 5 5.5\n");
    assert_eq!(
        ask(&["--stats"]),
        "frame 0:  min 0.000000  max 23.000000  mean 11.500000\n"
    );
    assert_eq!(ask(&["--voxvolsum"]), "1656.000000\n");
    assert_eq!(ask(&["--voxel", "1", "2", "3"]), "23.000000\n");
    assert_eq!(
        ask(&["--ras2vox"]).lines().next(),
        Some("   1.00000    0.00000    0.00000   -4.00000 ")
    );
    let report = ask(&[]);
    assert!(report.starts_with(&format!(
        "Volume information for {v}\n          type: MGH\n"
    )));
    assert!(report.contains("\nOrientation   : RAS\nPrimary Slice Direction: axial\n"));
    // several volumes, the answers in a file
    let to = dir.path().join("out");
    let (status, out, _) = run(
        &[&v, "--nframes", &v, "--o", to.to_str().unwrap()],
        UpstreamDefects::Fix,
    );
    assert_eq!((status, out.as_str()), (0, ""));
    assert_eq!(std::fs::read_to_string(to).unwrap(), "1\n1\n");
}

#[test]
fn the_defects_in_both_modes() {
    let dir = tempfile::tempdir().unwrap();
    let v = volume(dir.path(), "v.mgh");
    let (_, out, err) = run(&[&v, "--ysize"], UpstreamDefects::Fix);
    assert!(out == "2\n" && err.contains("FS-1146"), "{out} {err}");
    let (_, out, err) = run(&[&v, "--ysize"], UpstreamDefects::Reproduce);
    assert!(out == "1\n" && err.contains("FS-1146"), "{out} {err}");
    let (status, _, err) = run(&[&v, "-it"], UpstreamDefects::Reproduce);
    assert!(status == 1 && err.contains("FS-1150"), "{err}");
    let missing = dir.path().join("none").join("t.mgz");
    let line = [&v[..], "--otags", missing.to_str().unwrap()];
    let (status, out, _) = run(&line, UpstreamDefects::Fix);
    assert!(
        status == 1 && out.contains("ERROR: could not open "),
        "{out}"
    );
    let (status, out, _) = run(&line, UpstreamDefects::Reproduce);
    assert!(
        status == 0 && out.contains("\nTAG <TAG_CMDLINE>:\n"),
        "{out}"
    );
}

#[test]
fn wrong_lines() {
    let fix = UpstreamDefects::Fix;
    let (status, out, _) = run(&[], fix);
    assert!(status == 1 && out.starts_with("USAGE: mri_info fname1"));
    assert_eq!(
        run(&["--Version"], fix),
        (1, "8.2.0\n".into(), String::new())
    );
    let (status, out, _) = run(&["--dim"], fix);
    assert_eq!((status, &out[..]), (1, "ERROR: no input volume supplied\n"));
    let (status, _, err) = run(&["noext"], fix);
    assert_eq!(status, 253);
    assert!(err.contains("error: mri_info: could not parse extension from noext\n"));
    let (status, _, err) = run(&["--voxel", "1"], fix);
    assert_eq!(
        (status, &err[..]),
        (255, "ERROR: --voxel flag needs 3 arguments\n")
    );
}
