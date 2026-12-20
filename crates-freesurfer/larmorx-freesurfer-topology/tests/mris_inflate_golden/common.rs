// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mris_inflate`'s golden cases: a closed surface made with integer arithmetic only (the same
//! bytes on every platform), written by the port as a triangle file: the surface of a cube of
//! 6 x 6 x 6 cells (218 vertices, 432 triangles, wound outwards), each vertex moved by a small
//! offset from a seeded congruential generator (multiples of 1/16 mm), as `lh.cube` and `rh.cube`.
//! The program run on them, and each output's digest. Shared by the test `mris_inflate_golden` and
//! the example `fs_smooth_golden`, with which `validation/probes/fs-inflate/check.py --golden` runs
//! the official program on the same inputs.
#![allow(dead_code)]

use std::path::Path;

use larmorx_core::defects::UpstreamDefects;
use larmorx_freesurfer_core::run::{Environment, Settings};
use sha2::{Digest, Sha256};

/// The cube's cells along an edge.
pub const N: usize = 6;

/// The command lines: recon-all's two calls (without and with the sulcal depth); the momentum
/// path's weights and steps on the right hemisphere; the SSE weights, `-spring_norm`, `-nbrs 3`,
/// `-mm`, `-scale 0`; a missing value (FS-1305); an unknown option; no arguments; `--version`; an
/// input that does not exist; `-f` and `-avgs`; then (relay 71) `-curv` (the quadratic curvature
/// term), `-sphere` (the inflation to a sphere, on the right hemisphere), `-lm` (the line
/// minimization), `-explode` (the tear, then FS-1307's failed assertion), `-explode -n 0` (the
/// patch written without a step) and a `-name` of 1,024 bytes (FS-1310; `-name` and its value
/// are one argument here, joined by the case list's maker).
pub fn cases() -> Vec<Vec<String>> {
    let c: [&[&str]; 16] = [
        &["-no-save-sulc", "lh.cube", "lh.i0"],
        &["lh.cube", "lh.i1"],
        &[
            "-n", "3", "-a", "4", "-dist", "0.5", "-spring", "0.2", "-tspring", "0.1", "-nspring",
            "0.1", "-sulc", "s2", "rh.cube", "rh.i2",
        ],
        &[
            "-angle",
            "0.5",
            "-area",
            "0.5",
            "-spring_norm",
            "0.5",
            "-nbrs",
            "3",
            "-n",
            "2",
            "-mm",
            "-scale",
            "0",
            "lh.cube",
            "lh.i3",
        ],
        &["-name"],
        &["-z", "lh.cube", "lh.i5"],
        &[],
        &["--version"],
        &["nosuch.cube", "lh.i8"],
        &["-f", "0.5", "-avgs", "2", "lh.cube", "lh.i9"],
        &["-curv", "0.5", "-n", "2", "lh.cube", "lh.i10"],
        &["-sphere", "0.5", "-a", "4", "-n", "2", "rh.cube", "rh.i11"],
        &["-lm", "-spring", "0.5", "-n", "2", "lh.cube", "lh.i12"],
        &["-explode", "1", "lh.cube", "lh.i13"],
        &["-explode", "2", "-n", "0", "rh.cube", "rh.i14"],
        &[NAME1024, "-n", "2", "lh.cube", "lh.i15"],
    ];
    c.iter()
        .map(|a| {
            a.iter()
                .flat_map(|s| {
                    if *s == NAME1024 {
                        vec!["-name".to_owned(), "y".repeat(1024)]
                    } else {
                        vec![(*s).to_owned()]
                    }
                })
                .collect()
        })
        .collect()
}

/// The case list's mark for `-name` with a value of 1,024 bytes.
const NAME1024: &str = "-name=<1024 bytes>";

pub const OUTPUTS: [&[&str]; 16] = [
    &["lh.i0"],
    &["lh.i1", "lh.sulc"],
    &["rh.i2", "rh.s2"],
    &["lh.i3", "lh.sulc"],
    &[],
    &[],
    &[],
    &[],
    &["lh.i8"],
    &["lh.i9", "lh.sulc"],
    &["lh.i10", "lh.sulc"],
    &["rh.i11", "rh.sulc"],
    &["lh.i12", "lh.sulc"],
    &[],
    &["rh.i14", "rh.sulc"],
    &["lh.i15", "lh.sulc"],
];

struct Lcg(u64);

impl Lcg {
    /// An offset of -3/16 to 3/16 mm in steps of 1/16.
    fn offset(&mut self) -> f32 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ((self.0 >> 33) % 7) as f32 / 16.0 - 3.0 / 16.0
    }
}

/// The cube's surface: its vertices (the grid points with a coordinate on a side, in x, y, z
/// order) and its triangles (two per cell, wound so that their normals point outwards).
pub fn cube() -> (Vec<[f32; 3]>, Vec<[i32; 3]>) {
    let n = N as i32;
    let mut index = std::collections::HashMap::new();
    let mut verts = Vec::new();
    let mut rng = Lcg(1234);
    for x in 0..=n {
        for y in 0..=n {
            for z in 0..=n {
                let side = [x, y, z].iter().any(|&c| c == 0 || c == n);
                if !side {
                    continue;
                }
                index.insert((x, y, z), verts.len() as i32);
                let p = [x, y, z].map(|c| (c - n / 2) as f32 * 4.0 + rng.offset());
                verts.push(p);
            }
        }
    }
    let mut faces = Vec::new();
    // each side: the fixed axis, its value, and the two axes that span it, in an order whose
    // cross product points outwards
    for axis in 0..3usize {
        for (fixed, flip) in [(0, true), (n, false)] {
            let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
            for a in 0..n {
                for b in 0..n {
                    let at = |da: i32, db: i32| {
                        let mut c = [0i32; 3];
                        c[axis] = fixed;
                        c[u] = a + da;
                        c[v] = b + db;
                        index[&(c[0], c[1], c[2])]
                    };
                    let (p00, p10, p11, p01) = (at(0, 0), at(1, 0), at(1, 1), at(0, 1));
                    if flip {
                        faces.push([p00, p11, p10]);
                        faces.push([p00, p01, p11]);
                    } else {
                        faces.push([p00, p10, p11]);
                        faces.push([p00, p11, p01]);
                    }
                }
            }
        }
    }
    (verts, faces)
}

/// The triangle file of the cube: the magic number, a `created by` line, the counts, the
/// coordinates and the corners (big-endian).
pub fn cube_file() -> Vec<u8> {
    let (verts, faces) = cube();
    let mut b = vec![0xff, 0xff, 0xfe];
    b.extend_from_slice(b"created by golden on Wed Dec 16 10:00:00 2026\n\n");
    b.extend_from_slice(&(verts.len() as i32).to_be_bytes());
    b.extend_from_slice(&(faces.len() as i32).to_be_bytes());
    for p in &verts {
        for x in p {
            b.extend_from_slice(&x.to_be_bytes());
        }
    }
    for f in &faces {
        for x in f {
            b.extend_from_slice(&x.to_be_bytes());
        }
    }
    b
}

/// Writes the inputs into `dir`.
pub fn write_inputs(dir: &Path) {
    let b = cube_file();
    for name in ["lh.cube", "rh.cube"] {
        std::fs::write(dir.join(name), &b).expect("an input");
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
/// The run's text: standard output, `--`, standard error without the port's notices; the values
/// that change from run to run (the resource usage, the minutes taken) as `X`; line ends read as
/// Python's text streams read them (`\r\n` and a lone `\r` as `\n`: the progress lines), as
/// `check.py --golden` takes the official program's streams.
pub fn mask(out: &str, err: &str) -> String {
    let lines = |s: &str| s.replace("\r\n", "\n").replace('\r', "\n");
    let (out, err) = (lines(out), lines(err));
    let (out, err) = (out.as_str(), err.as_str());
    let mut t = String::new();
    for l in out.split_inclusive('\n') {
        let usage = ["utimesec", "stimesec", "ru_"]
            .iter()
            .any(|k| l.starts_with(&format!("mris_inflate {k}")));
        match l.rfind(' ') {
            Some(k) if usage => {
                t.push_str(&l[..=k]);
                t.push_str("X\n");
            }
            _ => t.push_str(l),
        }
    }
    t.push_str("--\n");
    for l in err.split_inclusive('\n') {
        if l.starts_with("larmorx: ") {
            continue;
        }
        if l.starts_with("inflation took ") && l.trim_end().ends_with(" minutes") {
            t.push_str("inflation took X minutes\n");
        } else {
            t.push_str(l);
        }
    }
    t
}

/// Runs `args` in `dir` (the inputs written again there, every case's outputs removed first) with
/// `mode`: the exit status and the two streams (masked by [`mask`]).
pub fn run_args(dir: &Path, args: &[String], mode: UpstreamDefects) -> (u8, String) {
    for outs in OUTPUTS {
        for name in outs {
            let _ = std::fs::remove_file(dir.join(name));
        }
    }
    write_inputs(dir);
    let settings = Settings {
        threads: 1,
        mode,
        env: Environment::from_pairs([("OMP_NUM_THREADS", "1")]),
        dir: Some(dir.to_path_buf()),
    };
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let status =
        larmorx_freesurfer_topology::mris_inflate::main::run(args, &settings, &mut out, &mut err);
    let text = mask(
        &String::from_utf8_lossy(&out),
        &String::from_utf8_lossy(&err),
    );
    (status, text)
}

/// Runs case `k` in `dir` with `mode` ([`run_args`]).
pub fn run_case(dir: &Path, k: usize, mode: UpstreamDefects) -> (u8, String) {
    run_args(dir, &cases().swap_remove(k), mode)
}
