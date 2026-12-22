// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mris_ca_label`'s ends the official program is not run for: a told vertex above 0 (its licence
//! check would print the licence file: FS-1691), names past its buffers (FS-1690); and the damaged
//! atlases by default (FS-1682, FS-1683).

#[path = "mris_ca_label_golden/common.rs"]
mod common;

use std::path::Path;

use larmorx_core::defects::UpstreamDefects::{self, Fix, Reproduce};

fn run(dir: &Path, words: &[&str], mode: UpstreamDefects) -> String {
    let args: Vec<String> = words.iter().map(|w| (*w).to_owned()).collect();
    common::run_args(dir, &args, mode, 1)
}

fn folder() -> tempfile::TempDir {
    let d = tempfile::tempdir().expect("a folder");
    common::write_inputs(d.path());
    d
}

const CALL: [&str; 7] = [
    "-seed",
    "1",
    "s",
    "lh",
    "lh.sphere.reg",
    "a1.gcs",
    "s/label/out.annot",
];

#[test]
fn a_told_vertex_is_told_and_one_outside_the_surface_refused() {
    let d = folder();
    let with = |v: &'static str| [&["-v", v][..], &CALL[..]].concat();
    let t = run(d.path(), &with("5"), Fix);
    assert!(t.starts_with("status 0\n"), "{t}");
    assert!(t.contains("\n#@# vno=5 n=0 "), "{t}");
    let t = run(d.path(), &with("578"), Fix);
    assert!(t.starts_with("status 252\n"), "{t}");
    assert!(t.contains("-V 578: the surface has 578 vertices"), "{t}");
    let t = run(d.path(), &with("578"), Reproduce);
    assert!(t.starts_with("status 139\n"), "{t}");
}

#[test]
fn a_name_past_the_buffers_is_used_whole() {
    let d = folder();
    // the same folder by a name of more than 1,024 bytes
    let long = format!(".{}", "/.".repeat(520));
    let with = [&["-sdir", &long][..], &CALL[..]].concat();
    if cfg!(not(target_os = "macos")) {
        let t = run(d.path(), &with, Fix);
        assert!(t.starts_with("status 0\n"), "{t}");
    }
    let t = run(d.path(), &with, Reproduce);
    assert!(t.starts_with("status 134\n"), "{t}");
    assert!(t.contains("*** buffer overflow detected ***"), "{t}");
}

#[test]
fn a_damaged_atlas_is_refused_and_named() {
    let d = folder();
    let whole = std::fs::read(d.path().join("a1.gcs")).expect("the atlas");
    let mut call = CALL;
    call[5] = "bad.gcs";
    let mut wide = whole.clone();
    wide[4..8].copy_from_slice(&11i32.to_be_bytes());
    for (bytes, says) in [
        (&whole[..10], "the file ends early (in its header)"),
        (&whole[..30], "the file ends early (in its inputs)"),
        (&whole[..3000], "the file ends early (in classifier node"),
        (&whole[..60_000], "the file ends early (in prior node"),
        (&wide[..], "11 inputs, not 1 to 10"),
    ] {
        std::fs::write(d.path().join("bad.gcs"), bytes).expect("an atlas");
        let t = run(d.path(), &call, Fix);
        assert!(
            t.starts_with("status 255\n") && t.contains(says),
            "{says}: {t}"
        );
        assert!(t.contains("could not read classifier from bad.gcs"), "{t}");
        let t = run(d.path(), &call, Reproduce);
        assert!(t.starts_with("status 139\n"), "{says}: {t}");
    }
}
