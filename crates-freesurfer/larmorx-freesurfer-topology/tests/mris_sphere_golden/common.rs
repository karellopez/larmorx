// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mris_sphere`'s golden cases: a closed surface made with integer arithmetic only (the same
//! bytes on every platform), written by the port as a triangle file: the surface of a cube of
//! 6 x 6 x 6 cells (218 vertices, 432 triangles, wound outwards), each vertex moved by a small
//! offset from a seeded congruential generator (multiples of 1/16 mm), as `lh.cube`, `rh.cube`
//! and their original surfaces `lh.smoothwm`, `rh.smoothwm` (the same cube; `mris_inflate`'s
//! golden surface). The program run on them, and each output's digest. Shared by the test
//! `mris_sphere_golden` and the example `fs_sphere_golden`, with which
//! `validation/probes/fs-sphere/check.py --golden` runs the official program on the same inputs.
#![allow(dead_code)]

use std::path::Path;

use larmorx_core::defects::UpstreamDefects;
use larmorx_freesurfer_core::run::{Environment, Settings};
use sha2::{Digest, Sha256};

/// The cube's cells along an edge.
pub const N: usize = 6;

/// The command lines: recon-all's quick spherical unfolding; its second call (the unfolding with
/// the removal of negative faces) with 4 averages and 3 steps (the recorded calls' 1,024 and 25
/// would take too long in a debug build); the quick path with the angle and convexity weights
/// and the area-matching radius on the right hemisphere; the unfolding with the nonlinear area
/// weight and no removal of negative faces (cases 2 and 3 with few steps, for the same reason); a missing value (FS-1531); an unknown option; no
/// arguments; `--version`; an input that does not exist; the quick path with `-expand` (FS-1536:
/// FreeSurfer's crash in `reproduce`, the corrected expansion and both inflations by default); the
/// quick path after `-T` (the surface moved through a voxel-to-voxel transform and written as `xfm`); the quick path with
/// `-adaptive` (FS-2197: a step judged by the energy with the areas of before it).
pub fn cases() -> Vec<Vec<String>> {
    let c: [&[&str]; 12] = [
        &[
            "-q", "-p", "6", "-a", "128", "-seed", "1234", "lh.cube", "lh.q0",
        ],
        &["-seed", "1234", "-a", "4", "-N", "3", "lh.cube", "lh.s1"],
        &[
            "-q", "-a", "8", "-N", "4", "-in", "30", "-angle", "0.2", "-convex", "0.5", "-RA",
            "rh.cube", "rh.q2",
        ],
        &[
            "-seed",
            "7",
            "-NLAREA",
            "0.5",
            "-a",
            "4",
            "-N",
            "3",
            "-remove_negative",
            "0",
            "rh.cube",
            "rh.s3",
        ],
        &["-dist"],
        &["-z", "lh.cube", "lh.o5"],
        &[],
        &["--version"],
        &["nosuch.cube", "lh.o8"],
        &[
            "-q", "-expand", "0.5", "-a", "8", "-in", "30", "lh.cube", "lh.e9",
        ],
        &[
            "-T", "a.lta", "v.mgh", "-q", "-a", "8", "-in", "30", "lh.cube", "lh.t10",
        ],
        &[
            "-q",
            "-adaptive",
            "-a",
            "16",
            "-in",
            "30",
            "-dt",
            "0.6",
            "-seed",
            "3",
            "rh.cube",
            "rh.a11",
        ],
    ];
    c.iter()
        .map(|a| a.iter().map(|s| (*s).to_owned()).collect())
        .collect()
}

pub const OUTPUTS: [&[&str]; 12] = [
    &["lh.q0"],
    &["lh.s1"],
    &["rh.q2"],
    &["rh.s3"],
    &[],
    &[],
    &[],
    &[],
    &[],
    &["lh.e9"],
    &["lh.t10", "xfm"],
    &["rh.a11"],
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

/// `-T`'s volume (relay 73): an uncompressed MGH file of 32 x 32 x 32 one-byte voxels of 1 mm
/// (`(x + 2y + 3z) mod 7`), oriented as a conformed volume (x to -R, y to -S, z to A), centred at
/// 0; its header's unused bytes zero.
pub fn volume_file() -> Vec<u8> {
    let mut b = Vec::new();
    for v in [1i32, 32, 32, 32, 1, 0, 0] {
        b.extend_from_slice(&v.to_be_bytes());
    }
    b.extend_from_slice(&1i16.to_be_bytes());
    for f in [
        1.0f32, 1.0, 1.0, -1.0, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0,
    ] {
        b.extend_from_slice(&f.to_be_bytes());
    }
    b.resize(284, 0);
    for z in 0..32u32 {
        for y in 0..32u32 {
            for x in 0..32u32 {
                b.push(((x + 2 * y + 3 * z) % 7) as u8);
            }
        }
    }
    b
}

/// `-T`'s transform (relay 73): a voxel-to-voxel linear transform of the volume onto itself
/// (a shear of 1/16 and a move of (1, -2, 3) voxels), with both volumes' geometry.
pub fn lta_text() -> String {
    let geometry = "valid = 1  # volume info valid\nfilename = v.mgh\nvolume = 32 32 32\nvoxelsize = 1.000000000000000e+00 1.000000000000000e+00 1.000000000000000e+00\nxras   = -1.000000000000000e+00 0.000000000000000e+00 0.000000000000000e+00\nyras   = 0.000000000000000e+00 0.000000000000000e+00 -1.000000000000000e+00\nzras   = 0.000000000000000e+00 1.000000000000000e+00 0.000000000000000e+00\ncras   = 0.000000000000000e+00 0.000000000000000e+00 0.000000000000000e+00\n";
    format!(
        "# transform file a.lta\ntype      = 0 # LINEAR_VOX_TO_VOX\nnxforms   = 1\nmean      = 0.0000 0.0000 0.0000\nsigma     = 10000.0000\n1 4 4\n1 0.0625 0 1\n0 1 0 -2\n0 0 1 3\n0 0 0 1\nsrc volume info\n{geometry}dst volume info\n{geometry}"
    )
}

/// Writes the inputs into `dir`: the cube as each hemisphere's input and original surface, and
/// `-T`'s volume and transform.
pub fn write_inputs(dir: &Path) {
    let b = cube_file();
    for name in ["lh.cube", "rh.cube", "lh.smoothwm", "rh.smoothwm"] {
        std::fs::write(dir.join(name), &b).expect("an input");
    }
    std::fs::write(dir.join("v.mgh"), volume_file()).expect("an input");
    std::fs::write(dir.join("a.lta"), lta_text()).expect("an input");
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

/// The run's text: standard output, `--`, standard error without the port's notices; the values
/// that change from run to run (the hours taken, the peak memory) as `X`; line ends read as
/// Python's text streams read them (`\r\n` and a lone `\r` as `\n`), as `check.py --golden` takes
/// the official program's streams.
pub fn mask(out: &str, err: &str) -> String {
    let lines = |s: &str| s.replace("\r\n", "\n").replace('\r', "\n");
    let (out, err) = (lines(out), lines(err));
    let mut t = String::new();
    for l in out.split_inclusive('\n') {
        if l.starts_with("FSRUNTIME@ mris_sphere ") {
            t.push_str("FSRUNTIME@ mris_sphere X\n");
        } else if l.starts_with("#VMPC# mris_sphere VmPeak ") {
            t.push_str("#VMPC# mris_sphere VmPeak X\n");
        } else if let Some(k) = l.find("negative triangles  VmPeak ") {
            t.push_str(&l[..k]);
            t.push_str("negative triangles  VmPeak X\n");
        } else {
            t.push_str(l);
        }
    }
    t.push_str("--\n");
    for l in err.split_inclusive('\n') {
        if l.starts_with("larmorx: ") {
            continue;
        }
        if l.starts_with("spherical transformation took ") {
            t.push_str("spherical transformation took X hours\n");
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
        larmorx_freesurfer_topology::mris_sphere::main::run(args, &settings, &mut out, &mut err);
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
