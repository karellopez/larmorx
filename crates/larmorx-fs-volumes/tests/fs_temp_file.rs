// SPDX-License-Identifier: Apache-2.0
//! `fs_temp_file`'s command line and messages, as FreeSurfer 8.2.0's program gives them (observed;
//! the whole comparison: the parity suite `freesurfer-file-names`).

use std::io::Write;
use std::sync::{Arc, Mutex};

use larmorx_core::defects::UpstreamDefects;
use larmorx_fs_core::Environment;

#[derive(Clone, Default)]
struct Shared(Arc<Mutex<Vec<u8>>>);

impl Shared {
    fn text(&self) -> String {
        String::from_utf8(self.0.lock().unwrap().clone()).unwrap()
    }
}

impl Write for Shared {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(b);
        Ok(b.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

fn run(args: &[&str], folder: &str, mode: UpstreamDefects) -> (i32, String, String) {
    let args: Vec<Vec<u8>> = args.iter().map(|a| a.as_bytes().to_vec()).collect();
    let env = Environment::from_pairs([("TMPDIR", folder)]);
    let (out, err) = (Shared::default(), Shared::default());
    let streams = (Box::new(out.clone()), Box::new(err.clone()));
    let status = larmorx_fs_volumes::run("fs_temp_file", &args, env, mode, streams.0, streams.1);
    (status.unwrap(), out.text(), err.text())
}

#[test]
fn the_command_line() {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().to_str().unwrap();
    let fix = |args: &[&str]| run(args, folder, UpstreamDefects::Fix);
    let (status, name, err) = fix(&["-s", ".a", "--suffix", ".mgz"]);
    assert_eq!((status, err.as_str()), (0, ""));
    let name = name.strip_suffix('\n').unwrap();
    assert!(name.starts_with(&format!("{folder}/tmp.")) && name.ends_with(".mgz"));
    assert_eq!(std::fs::read(name).unwrap(), b"");
    for (args, message) in [
        (&["--foo"][..], "unexpected argument '--foo'"),
        (&["x", "--help"], "unexpected argument 'x'"),
        (&["-s"], "not enough inputs supplied to '-s'"),
        (&["-s", "-b"], "not enough inputs supplied to '-s'"),
        (
            &["-s", "-b", "x"],
            "not enough inputs passed to option '--suffix' (expected 1)",
        ),
    ] {
        assert_eq!(
            fix(args),
            (2, String::new(), format!("error: {message}\n")),
            "{args:?}"
        );
    }
    let version = "fs_temp_file freesurfer 8.2.0\n";
    assert_eq!(fix(&["--version"]), (0, version.to_owned(), String::new()));
    let (status, out, _) = fix(&["--version", "--version"]);
    assert!(
        status == 0 && out.starts_with(&format!("{version}{folder}/tmp.")),
        "{out}"
    );
    let (status, out, _) = fix(&["-h"]);
    assert!(status == 0 && out.starts_with("\t\t\t\tHelp\n\nNAME\n\tfs_temp_file\n"));
}

#[test]
fn a_base_that_cannot_be_used() {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().to_str().unwrap();
    let args = ["--base", "no/such/folder"];
    let (status, out, err) = run(&args, folder, UpstreamDefects::Fix);
    assert_eq!((status, out.as_str()), (1, ""));
    assert!(err.starts_with("error: Can not write to temporary directory no/such/folder\n"));
    assert!(err.contains("FS-1171"));
    let (status, out, err) = run(&args, folder, UpstreamDefects::Reproduce);
    assert!(
        status == 0 && out.starts_with(folder) && err.contains("FS-1171"),
        "{out}{err}"
    );
}
