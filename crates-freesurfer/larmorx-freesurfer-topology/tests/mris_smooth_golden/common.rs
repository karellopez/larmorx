// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mris_smooth`'s golden cases: a closed surface made with integer arithmetic only (the same
//! bytes on every platform), written by the port as a triangle file: the surface of a cube of
//! 6 x 6 x 6 cells (218 vertices, 432 triangles, wound outwards), each vertex moved by a small
//! offset from a seeded congruential generator (multiples of 1/16 mm), as `lh.cube` and `rh.cube`.
//! The program run on them, and each output's digest. Shared by the test `mris_smooth_golden` and
//! the example `fs_smooth_golden`, with which `validation/probes/fs-smooth/check.py --golden` runs
//! the official program on the same inputs.
#![allow(dead_code)]

use std::path::Path;

use larmorx_core::defects::UpstreamDefects;
use larmorx_freesurfer_core::run::{Environment, Settings};
use sha2::{Digest, Sha256};

/// The cube's cells along an edge.
pub const N: usize = 6;

/// The command lines: recon-all's two calls; the defaults (curvature and area written); `-a`,
/// `-normalize`, `-r`, `-c`, `-b`, `-n`; `-nbrs 3` on the right hemisphere; `-gt`, `-d`, `-p`;
/// `-g` with 2 and with 4 steps (and `-m`); `-nbrs 4` (a failed assertion); a missing value
/// (FS-1138) after an option that prints; an unknown option; no arguments; `--version`; an input
/// that does not exist.
pub fn cases() -> Vec<Vec<String>> {
    let c: [&[&str]; 14] = [
        &["-nw", "-seed", "1234", "lh.cube", "lh.s0"],
        &["-n", "3", "-nw", "-seed", "1234", "lh.cube", "lh.s1"],
        &["lh.cube", "lh.s2"],
        &[
            "-a",
            "2",
            "-normalize",
            "-r",
            "-c",
            "c3",
            "-b",
            "a3",
            "-n",
            "2",
            "lh.cube",
            "lh.s3",
        ],
        &["-nbrs", "3", "-n", "1", "-nw", "rh.cube", "rh.s4"],
        &["-gt", "0.9", "-d", "1", "-p", "2", "lh.cube", "lh.s5"],
        &["-g", "20", "2", "-n", "1", "-nw", "lh.cube", "lh.s6"],
        &[
            "-g", "20", "4", "-n", "1", "-m", "0.5", "-c", "c7", "-b", "a7", "lh.cube", "lh.s7",
        ],
        &["-nbrs", "4", "lh.cube", "lh.s8"],
        &["-area", "-n"],
        &["-z", "lh.cube", "lh.s10"],
        &[],
        &["--version"],
        &["nosuch.cube", "lh.s13"],
    ];
    c.iter()
        .map(|a| a.iter().map(|s| (*s).to_owned()).collect())
        .collect()
}

/// Each case's outputs, in its folder.
pub const OUTPUTS: [&[&str]; 14] = [
    &["lh.s0"],
    &["lh.s1"],
    &["lh.s2", "lh.curv", "lh.area"],
    &["lh.s3", "lh.c3", "lh.a3"],
    &["rh.s4"],
    &["lh.s5"],
    &["lh.s6"],
    &["lh.s7", "lh.c7", "lh.a7"],
    &["lh.s8"],
    &[],
    &[],
    &[],
    &[],
    &["lh.s13"],
];

/// A seeded linear congruential generator (Knuth's MMIX constants): integer arithmetic only.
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
        larmorx_freesurfer_topology::mris_smooth::main::run(args, &settings, &mut out, &mut err);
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
