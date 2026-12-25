// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! Calls on which FreeSurfer crashes or gives another result without a word, and what is done by default:
//! `mri_convert --like` of several frames (FS-1743) and after the command line said where the input lies
//! (FS-1745), swap tables that cannot be read (FS-2193), an ITK file of several transforms (FS-1490),
//! `mri_vol2vol --soap` without an output's name (FS-1747) and with `--inv` (FS-2194). `reproduce`'s ends are
//! FreeSurfer 8.2.0's (`validation/probes/fs-convert/decided.py`).

use std::io::Write;
use std::path::Path;

use larmorx_core::defects::UpstreamDefects::{self, Fix, Reproduce};
use larmorx_freesurfer_core::run::{Environment, Settings};
use larmorx_freesurfer_volumes::{lta_convert, mri_convert, mri_vol2vol};

/// An MGH file of floats: its extent, frames, voxel size and centre, its axes R, A and S.
fn volume(dir: &Path, name: &str, n: i32, frames: i32, size: f32, centre: f32) {
    let mut out: Vec<u8> = [1, n, n, n, frames, 3, 0]
        .iter()
        .flat_map(|v: &i32| v.to_be_bytes())
        .collect();
    out.extend(1i16.to_be_bytes());
    let axes = [1.0f32, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0];
    for v in [size; 3].iter().chain(&axes).chain(&[centre; 3]) {
        out.extend(v.to_be_bytes());
    }
    out.resize(284, 0);
    for k in 0..n * n * n * frames {
        out.extend(((k * 37 % 101) as f32).to_be_bytes());
    }
    std::fs::write(dir.join(name), out).unwrap();
}

/// The values and the frames of an MGH file.
fn values(path: &Path) -> (Vec<u8>, i32) {
    let bytes = std::fs::read(path).unwrap();
    let word = |k: usize| i32::from_be_bytes(bytes[4 * k..4 * k + 4].try_into().unwrap());
    let voxels = (word(1) * word(2) * word(3) * word(4)) as usize;
    (bytes[284..284 + 4 * voxels].to_vec(), word(4))
}

type Program = fn(&[String], &Settings, &mut dyn Write, &mut dyn Write) -> u8;
const CONVERT: Program = mri_convert::main::run;
const LTA: Program = lta_convert::main::run;
const VOL2VOL: Program = mri_vol2vol::main::run;

/// The status, the defects noted and what was printed (standard output first).
fn run(
    program: Program,
    dir: &Path,
    mode: UpstreamDefects,
    words: &str,
) -> (u8, Vec<String>, String) {
    let settings = Settings {
        threads: 1,
        mode,
        env: Environment::from_pairs([
            ("USER", "probe"),
            ("FREESURFER_HOME", "."),
            ("SUBJECTS_DIR", "."),
        ]),
        dir: Some(dir.to_path_buf()),
    };
    let args: Vec<String> = words.split(' ').map(Into::into).collect();
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let status = program(&args, &settings, &mut out, &mut err);
    let err = String::from_utf8_lossy(&err).into_owned();
    let ids = err
        .lines()
        .filter_map(|l| l.strip_prefix("larmorx: upstream defect "))
        .map(|l| l.split(' ').next().unwrap_or_default().to_owned())
        .collect();
    (
        status,
        ids,
        String::from_utf8_lossy(&out).into_owned() + &err,
    )
}

fn has(ids: &[String], id: &str) -> bool {
    ids.iter().any(|n| n == id)
}

#[test]
fn like_gives_every_frame() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    volume(d, "two.mgh", 5, 2, 1.0, 0.0);
    volume(d, "like.mgh", 6, 1, 0.8, 0.3);
    // (each frame in a file of its own)
    let (all, _) = values(&d.join("two.mgh"));
    let head = std::fs::read(d.join("two.mgh")).unwrap()[..284].to_vec();
    for (k, half) in all.chunks(all.len() / 2).enumerate() {
        let mut one = head.clone();
        one[16..20].copy_from_slice(&1i32.to_be_bytes());
        one.extend(half);
        std::fs::write(d.join(format!("one{k}.mgh")), one).unwrap();
    }
    let call = |name: &str, mode| {
        run(
            CONVERT,
            d,
            mode,
            &format!("--like like.mgh {name}.mgh o-{name}.mgh"),
        )
    };
    let (status, ids, _) = call("two", Fix);
    assert_eq!((status, has(&ids, "FS-1743")), (0, true));
    let (whole, frames) = values(&d.join("o-two.mgh"));
    assert_eq!(frames, 2);
    let mut apart = Vec::new();
    for k in 0..2 {
        let (status, ids, _) = call(&format!("one{k}"), Fix);
        assert_eq!((status, has(&ids, "FS-1743")), (0, false));
        apart.extend(values(&d.join(format!("o-one{k}.mgh"))).0);
    }
    assert_eq!(whole, apart);
    assert_eq!(call("two", Reproduce).0, 139);
}

#[test]
fn like_sees_where_the_command_line_puts_the_input() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    volume(d, "in.mgh", 5, 1, 1.0, 0.0);
    volume(d, "moved.mgh", 5, 1, 1.0, 0.5);
    volume(d, "like.mgh", 6, 1, 0.8, 0.3);
    let call = |mode, words: &str| {
        let (status, ids, text) = run(CONVERT, d, mode, &format!("--like like.mgh {words} o.mgh"));
        assert_eq!(status, 0, "{text}");
        (values(&d.join("o.mgh")).0, has(&ids, "FS-1745"))
    };
    let told = call(Fix, "-ic 0.5 0.5 0.5 in.mgh");
    assert_eq!(told, (call(Fix, "moved.mgh").0, true));
    // (FreeSurfer looks where the file says)
    let unseen = call(Reproduce, "-ic 0.5 0.5 0.5 in.mgh");
    assert_eq!(unseen, (call(Fix, "in.mgh").0, true));
    assert_ne!(told.0, unseen.0);
    assert!(!call(Fix, "in.mgh").1 && !call(Reproduce, "in.mgh").1);
}

#[test]
fn a_swap_table_that_cannot_be_read_is_an_error() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    volume(d, "seg.mgh", 5, 1, 1.0, 0.0);
    std::fs::write(d.join("lh"), "2 \n3 \n").unwrap();
    std::fs::write(d.join("rh"), "41 \n42 \n").unwrap();
    for (tables, there) in [("lh rh", true), ("no rh", false), ("lh no", false)] {
        let words = format!("--left-right-swap-label-table {tables} seg.mgh o.mgh");
        let (status, ids, text) = run(CONVERT, d, Fix, &words);
        assert_eq!((status, has(&ids, "FS-2193")), (u8::from(!there), !there));
        let said = "ERROR: --left-right-swap-label-table: cannot read no\n";
        assert_eq!(text.contains(said), !there, "{text}");
        let (status, ids, _) = run(CONVERT, d, Reproduce, &words);
        let crash = if tables == "lh no" { 139 } else { 0 };
        assert_eq!((status, has(&ids, "FS-2193")), (crash, !there));
    }
}

#[test]
fn an_itk_file_of_several_transforms_is_an_error() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    volume(d, "in.mgh", 5, 1, 1.0, 0.0);
    let section = |x: i32| {
        format!(
            "Transform: MatrixOffsetTransformBase_double_3_3\nParameters: 1 0 0 0 1 0 0 0 1 {x} 2 3\nFixedParameters: 0 0 0\n"
        )
    };
    let head = "#Insight Transform File V1.0\n#Transform 0\n";
    std::fs::write(d.join("one"), format!("{head}{}", section(1))).unwrap();
    std::fs::write(d.join("last"), format!("{head}{}", section(10))).unwrap();
    std::fs::write(
        d.join("two"),
        format!("{head}{}{}", section(1), section(10)),
    )
    .unwrap();
    let call = |mode, name: &str| {
        let words = format!("--initk {name} --src in.mgh --trg in.mgh --outlta {name}.lta");
        run(LTA, d, mode, &words)
    };
    let (status, ids, text) = call(Fix, "two");
    assert_eq!((status, has(&ids, "FS-1490")), (1, true));
    assert!(text.contains("ERROR readITK: two holds more than one transform\n"));
    for name in ["one", "last"] {
        let (status, ids, _) = call(Fix, name);
        assert_eq!((status, has(&ids, "FS-1490")), (0, false));
    }
    // (FreeSurfer keeps the last one's numbers)
    assert_eq!(call(Reproduce, "two").0, 0);
    let matrix = |name: &str| {
        let text = std::fs::read_to_string(d.join(format!("{name}.lta"))).unwrap();
        let rows = text.lines().skip_while(|l| *l != "1 4 4");
        rows.take(5).collect::<Vec<_>>().join("\n")
    };
    assert_eq!(matrix("two"), matrix("last"));
    assert_ne!(matrix("two"), matrix("one"));
}

#[test]
fn a_soap_bubble_needs_an_output_and_the_moving_volume() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    volume(d, "in.mgh", 5, 1, 1.0, 0.0);
    volume(d, "targ.mgh", 5, 1, 1.0, 0.0);
    // (the control points are bytes)
    let mut ctrl = std::fs::read(d.join("in.mgh")).unwrap()[..284].to_vec();
    ctrl[20..24].fill(0);
    ctrl.extend((0..125).map(|k| u8::from(k % 7 == 0)));
    std::fs::write(d.join("ctrl.mgh"), ctrl).unwrap();
    let soap = "--seed 1 --mov in.mgh --targ targ.mgh --regheader --soap ctrl.mgh 2";
    for (more, id, said) in [
        ("--o o.mgh", "", ""),
        (
            "--disp d.mgh",
            "FS-1747",
            "ERROR: No output volume supplied.\n",
        ),
        (
            "--inv --o o.mgh",
            "FS-2194",
            "ERROR: --soap smooths the moving volume and cannot go with --inv\n",
        ),
    ] {
        let words = format!("{soap} {more}");
        let (status, ids, text) = run(VOL2VOL, d, Fix, &words);
        let end = (u8::from(id != ""), id != "");
        assert_eq!((status, has(&ids, id)), end, "{text}");
        assert!(text.contains(said), "{text}");
        let (status, ids, _) = run(VOL2VOL, d, Reproduce, &words);
        assert_eq!(
            (status, has(&ids, id)),
            (if id != "" { 139 } else { 0 }, id != "")
        );
    }
}
