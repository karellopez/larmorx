// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mrisp_paint`'s golden cases: the ball of `tests/shared/ball.rs` (its corners in whole steps,
//! moved to a sphere, moved again 3 to the side, all at one point, all 1e20 away), the maps of
//! `tests/shared/maps.rs` and a subject's folder: the same bytes on every platform. The program run
//! on them (recon-all's call, every option, the help, the failures) and each output's digest.
//! Shared by the test `mrisp_paint_golden` and the example `fs_mrisp_paint_golden`, with which
//! `validation/probes/fs-cortex/mrisp_paint.py --golden` runs the official program on the same
//! inputs.
#![allow(dead_code)]

use std::path::Path;

use larmorx_core::defects::UpstreamDefects;
use larmorx_freesurfer_core::run::{Environment, Settings};
use sha2::{Digest, Sha256};

#[path = "../shared/ball.rs"]
mod ball;
#[path = "../shared/maps.rs"]
mod maps;

/// The environment of every run (the probe gives the official program the same values): one
/// thread.
pub const ENV: [(&str, &str); 2] = [("OMP_NUM_THREADS", "1"), ("USER", "golden")];

/// One case: its arguments and the files it may write.
pub struct Case {
    pub args: Vec<String>,
    pub outputs: Vec<String>,
}

fn c(args: &str, outputs: &str) -> Case {
    let words = |s: &str| s.split_whitespace().map(str::to_owned).collect();
    Case {
        args: words(args),
        outputs: words(outputs),
    }
}

/// The cases whose `reproduce` run must equal the official program's (FreeSurfer is
/// deterministic on them).
pub fn cases() -> Vec<Case> {
    vec![
        // recon-all's call
        c("-a 5 map.tif#2 lh.round lh.o1", "lh.o1"),
        // the frame: the first by default, -f's, the one after '#' first
        c("map.tif lh.round lh.o2", "lh.o2"),
        c("-f 3 map.tif lh.ball lh.o3", "lh.o3"),
        c("-F 3 map.tif#1 lh.ball lh.o4", "lh.o4"),
        c("map.tif#x lh.round o5", "lh.o5 unknown.o5 o5"),
        // over the next frame's root (frame 5's is 0 near one pole), the volume's map
        c("-n map.tif#2 lh.round lh.o6", "lh.o6"),
        c("-N map.tif#4 lh.round lh.o7", "lh.o7"),
        c("-N -a 2 -W map.mgh#4 lh.round lh.o8", "lh.o8"),
        c("map.mgh#5 lh.ball lh.o9", "lh.o9"),
        c("bad.mgh lh.ball lh.o9", "lh.o9"),
        // the root, of values below 0 too
        c("-s map.tif#1 lh.round lh.o10", "lh.o10"),
        c("-S map.tif#2 lh.round lh.o11", "lh.o11"),
        // a sphere away from the origin (moved there), a point (FS-1616), overflowing squares
        c("map.tif#3 lh.far lh.o12", "lh.o12"),
        c("-n map.tif#2 lh.far lh.o13", "lh.o13"),
        c("map.tif lh.point lh.o14", "lh.o14"),
        c("map.tif lh.huge lh.o15", "lh.o15"),
        // the white surface from three frames
        c("-coords white map.tif lh.round lh.o16", "lh.o16"),
        c("-COORDS WHITE map.tif#4 lh.far lh.o17", "lh.o17"),
        c("-coords pial map.tif lh.round lh.o18", "lh.o18"),
        c("-coords gray map.tif lh.round lh.o18", "lh.o18"),
        // against the subject's own field: a file, a distance, a computed one (FS-1618)
        c(
            "-sdir . -variance subj lh 1 map.tif#2 lh.round lh.o19",
            "lh.o19",
        ),
        c(
            "-a 3 -SDIR . -variance subj lh 9 map.tif lh.far lh.o20",
            "lh.o20",
        ),
        c(
            "-sdir . -variance subj lh 14 -s map.tif lh.round lh.o21",
            "lh.o21",
        ),
        c(
            "-sdir . -variance subj lh 0 map.tif lh.round lh.o22",
            "lh.o22",
        ),
        c(
            "-sdir . -variance subj lh 2 map.tif lh.round lh.o22",
            "lh.o22",
        ),
        c(
            "-sdir . -variance subj lh 5 map.tif lh.round lh.o22",
            "lh.o22",
        ),
        c(
            "-sdir . -variance none lh 0 map.tif lh.round lh.o22",
            "lh.o22",
        ),
        c("-variance subj lh 1 map.tif#2 lh.round lh.o22", "lh.o22"),
        c("-variance subj lh -1 map.tif#2 lh.round lh.o22", "lh.o22"),
        c("-variance subj lh 16 map.tif#2 lh.round lh.o22", "lh.o22"),
        // options without their values (FS-1617: a crash, or the help)
        c("-a", ""),
        c("-f", ""),
        c("-coords", ""),
        c("-SDIR", ""),
        c("-nframes", ""),
        c("-variance subj", ""),
        c("-variance subj lh", ""),
        // the help, the version, the errors
        c("", ""),
        c("-?", ""),
        c("-u a", ""),
        c("--help", ""),
        c("--usage a b c", ""),
        c("--version", ""),
        c("--version map.tif lh.round lh.o24", "lh.o24"),
        c("---version a b c", ""),
        c("-nframes 3 map.tif lh.round lh.o24", "lh.o24"),
        c("-x a b c", ""),
        c("- a b c", ""),
        c("map.tif lh.round", ""),
        c("map.tif lh.missing lh.o24", "lh.o24"),
        c("missing.tif#2 lh.round lh.o24", "lh.o24"),
        c("notes.tif lh.round lh.o24", "lh.o24"),
        c("map.tif lh.round lh.o25 more", "lh.o25"),
    ]
}

/// The cases FreeSurfer cannot be compared on (memory contents), hashed with the default only: a
/// frame past the last or before the first (FS-1614), its variance past the last, an 8-bit image (FS-1615), `-v`
/// without its value (FS-1617: no official run passes `-v`), `-variance` alone (the
/// environment's strings).
pub fn fix_cases() -> Vec<Case> {
    vec![
        c("map.tif#7 lh.round lh.p1", "lh.p1"),
        c("map.tif#-1 lh.round lh.p1", "lh.p1"),
        c("-n map.tif#6 lh.round lh.p2", "lh.p2"),
        c("byte.tif lh.round lh.p3", "lh.p3"),
        c("-v", ""),
        c("-variance", ""),
    ]
}

/// Writes the inputs into `dir` (the same bytes every time).
pub fn write_inputs(dir: &Path) {
    use ball::{boundary, corners, triangle_file};
    let subj = dir.join("subj").join("surf");
    std::fs::create_dir_all(&subj).expect("a folder");
    let w = |name: &str, b: &[u8]| std::fs::write(dir.join(name), b).expect("written");
    let (v, f) = boundary(&ball::ball());
    let whole = corners(&v, false);
    let round = corners(&v, true);
    let moved =
        |by: f32| -> Vec<[f32; 3]> { round.iter().map(|p| [p[0] + by, p[1], p[2]]).collect() };
    w("lh.ball", &triangle_file(&whole, &f));
    w("lh.round", &triangle_file(&round, &f));
    w("lh.far", &triangle_file(&moved(3.0), &f));
    w(
        "lh.point",
        &triangle_file(&vec![[0.0, 0.0, 4.0]; v.len()], &f),
    );
    let huge: Vec<[f32; 3]> = round.iter().map(|p| p.map(|x| x * 1e20)).collect();
    w("lh.huge", &triangle_file(&huge, &f));
    w("map.tif", &maps::float_tiff(7));
    w("byte.tif", &maps::byte_tiff());
    w("map.mgh", &maps::mgh(7, None));
    w("bad.mgh", &maps::mgh(2, Some(f32::from_bits(0x7fc0_0000))));
    w("notes.tif", b"not an image\n");
    for (name, first) in [("sulc", -1.25f32), ("pallidum_dist", 0.5), ("overlay", 2.0)] {
        let b = maps::curvature(v.len(), f.len(), first);
        std::fs::write(subj.join(format!("lh.{name}")), b).expect("written");
    }
    for name in ["inflated", "smoothwm"] {
        std::fs::write(subj.join(format!("lh.{name}")), triangle_file(&whole, &f))
            .expect("written");
    }
}

/// A surface or curvature file's digest: its bytes with the volatile parts left out (a triangle
/// file's `created by <user> on <date>` line; from the command-line tag on, everything but its
/// `ProgramArguments`), as SHA-256 hex; `absent` for a file the run did not write.
pub fn digest(path: &Path) -> String {
    let Ok(b) = std::fs::read(path) else {
        return "absent".to_owned();
    };
    let mut h = Sha256::new();
    let mut rest: &[u8] = &b;
    if b.starts_with(&[0xff, 0xff, 0xfe])
        && let Some(k) = b.windows(2).position(|w| w == b"\n\n")
    {
        h.update(&b[..3]);
        rest = &b[k..];
    }
    if let Some(k) = rest.windows(12).position(|w| w == b"ProgramName:") {
        // the tag's 12-byte head (its number and length) and the whole line are volatile but for
        // the arguments
        let cut = k.saturating_sub(12);
        h.update(&rest[..cut]);
        let text = String::from_utf8_lossy(&rest[k..]);
        if let Some(a) = text.find("ProgramArguments:") {
            let tail = &text[a..];
            let end = tail.find("  ProgramVersion").unwrap_or(tail.len());
            h.update(&tail.as_bytes()[..end]);
        }
    } else {
        h.update(rest);
    }
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

/// The two streams as the golden hash takes them: standard output, then standard error without
/// larmorx's notices.
pub fn mask(out: &str, err: &str) -> String {
    let mut t = String::new();
    t.push_str(out);
    t.push_str("--\n");
    for l in err.split_inclusive('\n') {
        if !l.starts_with("larmorx: ") {
            t.push_str(l);
        }
    }
    t
}

/// Runs `args` in `dir` (the inputs written again there, the outputs `outs` removed first) with
/// `mode`: the exit status and the two streams (masked by [`mask`]).
pub fn run_args(
    dir: &Path,
    args: &[String],
    outs: &[String],
    mode: UpstreamDefects,
) -> (u8, String) {
    for name in outs {
        let _ = std::fs::remove_file(dir.join(name));
    }
    write_inputs(dir);
    let settings = Settings {
        threads: 1,
        mode,
        env: Environment::from_pairs(ENV),
        dir: Some(dir.to_path_buf()),
    };
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let status =
        larmorx_freesurfer_cortex::mrisp_paint::main::run(args, &settings, &mut out, &mut err);
    let text = mask(
        &String::from_utf8_lossy(&out),
        &String::from_utf8_lossy(&err),
    );
    // (a TIFF's messages name the file with the folder the test runs in: the program, started in
    // it, gives the name alone)
    let folder = format!("{}{}", dir.display(), std::path::MAIN_SEPARATOR);
    let text = text.replace(&folder, "");
    (status, text)
}

/// The digest of `cases` run in `dir` with `mode`: each case's status, masked streams (without
/// their last new lines, as `mrisp_paint.py --golden` takes the official's) and outputs' digests.
pub fn cases_digest(dir: &Path, cases: &[Case], mode: UpstreamDefects) -> String {
    let mut h = Sha256::new();
    for (k, case) in cases.iter().enumerate() {
        let (status, text) = run_args(dir, &case.args, &case.outputs, mode);
        h.update(format!(
            "case {k} {status}\n{}\n",
            text.trim_end_matches('\n')
        ));
        for name in &case.outputs {
            h.update(format!("{name} {}\n", digest(&dir.join(name))));
        }
    }
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}
