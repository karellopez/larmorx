// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mris_place_surface`'s corrected defaults of relay 85 of track D, on the golden cases' inputs
//! (`mris_place_surface_golden/common.rs`): the exit status in both modes and what the default does. With `reproduce`
//! each is FreeSurfer 8.2.0's own status and surface (`validation/probes/fs-place-surface/defaults.py` runs the official program on
//! the same command lines).

#[path = "mris_place_surface_golden/common.rs"]
mod common;

use std::path::Path;

use larmorx_core::defects::UpstreamDefects::{self, Fix, Reproduce};

const WHITE: &str =
    "--adgws-in gw.dat --invol t1b.mgh --lh --i lh.bumpy --o lh.out --white --no-rip";
const SUBJECT: &str = "--s subj lh orig out --white --no-rip";

/// The exit status, the text and the output's bytes after its first line (empty: not written).
fn run(dir: &Path, args: &str, out: &str, mode: UpstreamDefects) -> (u8, String, Vec<u8>) {
    let args: Vec<String> = args.split_whitespace().map(str::to_owned).collect();
    let (status, text) = common::run_args(dir, &args, &[out.to_owned()], mode);
    let b = std::fs::read(dir.join(out)).unwrap_or_default();
    let from = b.iter().position(|&c| c == b'\n').unwrap_or(0);
    (status, text, b[from..].to_vec())
}

/// A label of the vertices `vs`.
fn label(dir: &Path, name: &str, vs: impl Iterator<Item = usize>) {
    let rows: Vec<String> = vs.map(|v| format!("{v}  0 0 0 0\n")).collect();
    let text = format!(
        "#!ascii label  , from subject  vox2ras=TkReg\n{}\n{}",
        rows.len(),
        rows.concat()
    );
    std::fs::write(dir.join(name), text).expect("written");
}

#[test]
fn a_map_that_cannot_be_written() {
    let dir = tempfile::tempdir().expect("a folder");
    for (mode, status) in [(Reproduce, 0), (Fix, 1)] {
        let r = run(
            dir.path(),
            "--area-map lh.cube nodir/lh.area",
            "nodir/lh.area",
            mode,
        );
        assert_eq!(r.0, status, "FS-2250, {mode:?}: {}", r.1);
    }
}

/// Every vertex but one frozen: no edge, no face has free corners. FS-2252: the springs rest at the mean length of all edges;
/// FS-2259: nothing is shrunk, so the surface is the one placed without `--shrink`.
#[test]
fn nothing_free() {
    let dir = tempfile::tempdir().expect("a folder");
    let d = dir.path();
    label(d, "one.label", 0..1);
    let frozen = format!("{WHITE} --rip-label one.label");
    let plain = run(d, &frozen, "lh.out", Fix);
    assert_eq!(plain.0, 0);
    for option in ["--spring_nzr 1", "--shrink 3"] {
        let args = format!("{frozen} {option}");
        let r = run(d, &args, "lh.out", Reproduce);
        assert_eq!((r.0, r.2.len()), (139, 0), "{option}: {}", r.1);
        let f = run(d, &args, "lh.out", Fix);
        assert_eq!(f.0, 0, "{option}: {}", f.1);
        assert_eq!(f.2 == plain.2, option.starts_with("--shrink"), "{option}");
    }
}

/// FS-2253: two balls that lie in each other: their crossings stay. Outside the label the default freezes every vertex, FreeSurfer
/// leaves those of the crossing faces free.
#[test]
fn a_label_and_crossings() {
    let dir = tempfile::tempdir().expect("a folder");
    let d = dir.path();
    common::write_inputs(d);
    let b = std::fs::read(d.join("lh.bumpy")).expect("written above");
    let text = b.windows(2).position(|w| w == b"\n\n").expect("a text") + 2;
    let int = |k: usize| i32::from_be_bytes(b[k..k + 4].try_into().expect("4 bytes"));
    let (n, faces) = (int(text) as usize, int(text + 4) as usize);
    let mut two = b[..text].to_vec();
    two.extend((2 * n as i32).to_be_bytes());
    two.extend((2 * faces as i32).to_be_bytes());
    let at = |k: usize| f32::from_be_bytes(b[k..k + 4].try_into().expect("4 bytes"));
    for shift in [[0.0f32; 3], [3.0, 1.0, 0.0]] {
        for k in 0..3 * n {
            two.extend((at(text + 8 + 4 * k) + shift[k % 3]).to_be_bytes());
        }
    }
    for add in [0, n as i32] {
        for k in 0..3 * faces {
            two.extend((int(text + 8 + 12 * n + 4 * k) + add).to_be_bytes());
        }
    }
    std::fs::write(d.join("lh.two"), &two).expect("written");
    label(d, "some.label", (0..600).step_by(2));
    let args = WHITE.replace("lh.bumpy", "lh.two") + " --rip-label some.label";
    let [freesurfer, ours] = [Reproduce, Fix].map(|mode| {
        let r = run(d, &args, "lh.out", mode);
        assert_eq!(r.0, 0, "{}", r.1);
        assert!(r.1.contains("terminating search with 184 intersecting"));
        r.2
    });
    assert!(freesurfer != ours);
}

/// FS-2255: the limits given count where the statistics are detected; FS-2258: the files given in place of the subject's.
#[test]
fn what_is_given_counts() {
    let dir = tempfile::tempdir().expect("a folder");
    let d = dir.path();
    let limits = "--white_border_hi 90 --white_inside_hi 111 --white_outside_low 50";
    for mode in [Reproduce, Fix] {
        let plain = run(d, SUBJECT, "subj/surf/lh.out", mode);
        for more in [limits, "--invol t1b.mgh --wm wm.mgh --seg aseg.mgh"] {
            let given = run(d, &format!("{SUBJECT} {more}"), "subj/surf/lh.out", mode);
            assert_eq!((plain.0, given.0), (0, 0), "{}", given.1);
            assert_eq!(plain.2 == given.2, mode == Reproduce, "{more}, {mode:?}");
        }
    }
}

/// FS-2256: with no ring around them only the vertices nearest to the points are pulled.
#[test]
fn points_without_rings() {
    let dir = tempfile::tempdir().expect("a folder");
    let d = dir.path();
    let args = |rings: i32| format!("{WHITE} --tps 1 points.json {rings} 1 1 60 1 1");
    let one = run(d, &args(1), "lh.out", Fix);
    for rings in [0, -1] {
        let r = run(d, &args(rings), "lh.out", Reproduce);
        assert_eq!((r.0, r.2.len()), (139, 0), "{}", r.1);
        let f = run(d, &args(rings), "lh.out", Fix);
        assert_eq!(f.0, 0, "{}", f.1);
        assert!(f.2 == one.2);
    }
}
