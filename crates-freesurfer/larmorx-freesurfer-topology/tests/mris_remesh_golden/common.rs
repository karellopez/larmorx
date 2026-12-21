// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mris_remesh`'s golden cases: triangle files made with exact arithmetic (quarter steps, the same
//! bytes on every platform): the surface of a 6 x 6 x 6 cube (two triangles per unit square), the
//! cube with its top face's centre pushed through its bottom face (a dent that intersects), two
//! such cubes overlapping, the cube with one unit square left open (a border) and the cube with a
//! vertex no triangle uses. The program run on them (`--remesh`, `--nvert`, `--edge-len`,
//! `--desired-face-area`, `--iters`, the help, the failures), and each output's digest. Shared by
//! the test `mris_remesh_golden` and the example `fs_remesh_golden`, with which
//! `validation/probes/fs-remesh/prog.py --golden` runs the official program on the same inputs.
#![allow(dead_code)]

use std::path::Path;

use larmorx_core::defects::UpstreamDefects;
use larmorx_freesurfer_core::run::{Environment, Settings};
use sha2::{Digest, Sha256};

/// The cube's edge in unit squares.
pub const N: i32 = 6;

/// The environment of every run (the probe gives the official program the same values).
pub const ENV: [(&str, &str); 2] = [("OMP_NUM_THREADS", "1"), ("USER", "golden")];

/// One case: its arguments and the files it may write.
pub struct Case {
    pub args: Vec<String>,
    pub outputs: Vec<String>,
}

fn c(args: &[&str], outputs: &[&str]) -> Case {
    Case {
        args: args.iter().map(|w| (*w).to_owned()).collect(),
        outputs: outputs.iter().map(|w| (*w).to_owned()).collect(),
    }
}

/// The cases whose `reproduce` run must equal the official program's: recon-all's call (`--remesh
/// --iters 3`) on the cube, the dent (intersections removed after) and the two cubes; `--remesh`
/// with the default iterations, with none; `--nvert` below and above the vertex count, with
/// `--iters 1`, negative, with no iterations (a failed check: FS-1520), one the contraction cannot
/// reach; `--edge-len` short, long, negative (the default length), NaN; `--desired-face-area`,
/// negative, 0 (FS-1521); the open cube (a failed check), the cube with a free vertex; output to
/// ASCII, into a missing folder (FS-1522); two targets, none, a missing input, a bad number, an
/// unknown option, the help, no argument, `--version`.
pub fn cases() -> Vec<Case> {
    vec![
        c(
            &[
                "--remesh", "--iters", "3", "--input", "lh.cube", "--output", "o1",
            ],
            &["o1"],
        ),
        c(
            &[
                "--remesh", "--iters", "3", "--input", "lh.dent", "--output", "o2",
            ],
            &["o2"],
        ),
        c(
            &["--remesh", "--iters", "3", "-i", "lh.two", "-o", "o3"],
            &["o3"],
        ),
        c(&["--remesh", "-i", "lh.cube", "-o", "o4"], &["o4"]),
        c(
            &["--remesh", "--iters", "0", "-i", "lh.cube", "-o", "o5"],
            &["o5"],
        ),
        c(
            &[
                "--nvert", "150", "--iters", "2", "-i", "lh.cube", "-o", "o6",
            ],
            &["o6"],
        ),
        c(&["--nvert", "300", "-i", "lh.cube", "-o", "o7"], &["o7"]),
        c(
            &[
                "--nvert", "200", "--iters", "1", "-i", "lh.dent", "-o", "o8",
            ],
            &["o8"],
        ),
        c(&["--nvert", "-5", "-i", "lh.cube", "-o", "o9"], &["o9"]),
        c(
            &[
                "--nvert", "100", "--iters", "0", "-i", "lh.cube", "-o", "o10",
            ],
            &["o10"],
        ),
        c(
            &[
                "--nvert", "12", "--iters", "2", "-i", "lh.cube", "-o", "o11",
            ],
            &["o11"],
        ),
        c(
            &[
                "--edge-len",
                "0.6",
                "--iters",
                "2",
                "-i",
                "lh.cube",
                "-o",
                "o12",
            ],
            &["o12"],
        ),
        c(
            &["--edge-len", "1.7", "-i", "lh.cube", "-o", "o13"],
            &["o13"],
        ),
        c(
            &[
                "--edge-len",
                "-1",
                "--iters",
                "1",
                "-i",
                "lh.dent",
                "-o",
                "o14",
            ],
            &["o14"],
        ),
        c(
            &[
                "--edge-len",
                "nan",
                "--iters",
                "1",
                "-i",
                "lh.cube",
                "-o",
                "o15",
            ],
            &["o15"],
        ),
        c(
            &[
                "--desired-face-area",
                "0.8",
                "--iters",
                "2",
                "-i",
                "lh.cube",
                "-o",
                "o16",
            ],
            &["o16"],
        ),
        c(
            &["--desired-face-area", "-1", "-i", "lh.cube", "-o", "o17"],
            &["o17"],
        ),
        c(
            &["--desired-face-area", "0", "-i", "lh.cube", "-o", "o18"],
            &["o18"],
        ),
        c(
            &["--remesh", "--iters", "2", "-i", "lh.open", "-o", "o19"],
            &["o19"],
        ),
        c(
            &["--remesh", "--iters", "2", "-i", "lh.free", "-o", "o20"],
            &["o20"],
        ),
        c(
            &["--remesh", "--iters", "1", "-i", "lh.cube", "-o", "o21.asc"],
            &["o21.asc"],
        ),
        c(
            &[
                "--remesh",
                "--iters",
                "1",
                "-i",
                "lh.cube",
                "-o",
                "nodir/o22",
            ],
            &[],
        ),
        c(
            &["--remesh", "--nvert", "100", "-i", "lh.cube", "-o", "o23"],
            &["o23"],
        ),
        c(&["-i", "lh.cube", "-o", "o24"], &["o24"]),
        c(&["--remesh", "-i", "lh.none", "-o", "o25"], &["o25"]),
        c(
            &["--remesh", "--iters", "two", "-i", "lh.cube", "-o", "o26"],
            &["o26"],
        ),
        c(
            &["--remesh", "--smooth", "-i", "lh.cube", "-o", "o27"],
            &["o27"],
        ),
        c(&["-h"], &[]),
        c(&[], &[]),
        c(&["--remesh", "-i", "lh.cube"], &[]),
        c(&["--version"], &[]),
    ]
}

/// The cases FreeSurfer cannot be compared on (none yet: every case's `reproduce` is FreeSurfer's).
pub fn fix_cases() -> Vec<Case> {
    Vec::new()
}

/// The inputs [`write_inputs`] writes.
pub const INPUTS: [&str; 5] = ["lh.cube", "lh.dent", "lh.two", "lh.open", "lh.free"];

/// The vertices (in quarter steps) and the triangles of the cube `[0, N]^3` shifted by `off`
/// (quarter steps): every grid point on its surface, two triangles per unit square, each turning
/// counter-clockwise seen from outside.
fn cube(off: [i32; 3]) -> (Vec<[i32; 3]>, Vec<[i32; 3]>) {
    let mut verts: Vec<[i32; 3]> = Vec::new();
    let mut index = std::collections::BTreeMap::new();
    for x in 0..=N {
        for y in 0..=N {
            for z in 0..=N {
                let on = [x, y, z].iter().any(|&c| c == 0 || c == N);
                if on {
                    index.insert([x, y, z], verts.len() as i32);
                    verts.push([4 * x + off[0], 4 * y + off[1], 4 * z + off[2]]);
                }
            }
        }
    }
    let mut faces = Vec::new();
    for a in 0..3usize {
        let (b, cc) = ((a + 1) % 3, (a + 2) % 3);
        for side in [0, N] {
            for i in 0..N {
                for j in 0..N {
                    let p = |u: i32, w: i32| {
                        let mut q = [0i32; 3];
                        q[a] = side;
                        q[b] = u;
                        q[cc] = w;
                        index[&q]
                    };
                    let (p00, p10, p11, p01) = (p(i, j), p(i + 1, j), p(i + 1, j + 1), p(i, j + 1));
                    if side == N {
                        faces.push([p00, p10, p11]);
                        faces.push([p00, p11, p01]);
                    } else {
                        faces.push([p00, p11, p10]);
                        faces.push([p00, p01, p11]);
                    }
                }
            }
        }
    }
    (verts, faces)
}

/// The cube with its top face's centre pushed 2 below its bottom face (a dent that crosses it).
fn dent() -> (Vec<[i32; 3]>, Vec<[i32; 3]>) {
    let (mut v, f) = cube([-12, -12, -12]);
    let top = [4 * (N / 2) - 12, 4 * (N / 2) - 12, 4 * N - 12];
    let k = v.iter().position(|p| *p == top).expect("the top's centre");
    v[k][2] = -12 - 8;
    (v, f)
}

/// Two cubes, the second shifted by (2.5, 2.25, 1.75): one surface of two components that cross.
fn two() -> (Vec<[i32; 3]>, Vec<[i32; 3]>) {
    let (mut v, mut f) = cube([-12, -12, -12]);
    let (v2, f2) = cube([-2, -3, -5]);
    let n0 = v.len() as i32;
    v.extend(v2);
    f.extend(f2.iter().map(|t| [t[0] + n0, t[1] + n0, t[2] + n0]));
    (v, f)
}

/// The cube without the two triangles of its first unit square (a border of four edges).
fn open() -> (Vec<[i32; 3]>, Vec<[i32; 3]>) {
    let (v, mut f) = cube([-12, -12, -12]);
    f.drain(0..2);
    (v, f)
}

/// The cube with one more vertex, at its centre, in no triangle.
fn free() -> (Vec<[i32; 3]>, Vec<[i32; 3]>) {
    let (mut v, f) = cube([-12, -12, -12]);
    v.insert(5, [0, 0, 0]);
    let f = f
        .iter()
        .map(|t| t.map(|x| if x >= 5 { x + 1 } else { x }))
        .collect();
    (v, f)
}

/// A binary triangle file without tags; coordinates in quarter steps.
fn triangle_file(v: &[[i32; 3]], f: &[[i32; 3]]) -> Vec<u8> {
    let mut b = vec![0xff, 0xff, 0xfe];
    b.extend_from_slice(b"created by golden on Sun Dec 20 12:00:00 2026\n\n");
    b.extend_from_slice(&(v.len() as i32).to_be_bytes());
    b.extend_from_slice(&(f.len() as i32).to_be_bytes());
    for p in v {
        for &q in p {
            b.extend_from_slice(&(q as f32 / 4.0).to_be_bytes());
        }
    }
    for t in f {
        for &x in t {
            b.extend_from_slice(&x.to_be_bytes());
        }
    }
    b
}

/// Writes the inputs into `dir` (the same bytes every time).
pub fn write_inputs(dir: &Path) {
    std::fs::create_dir_all(dir).expect("a folder");
    let (cv, cf) = cube([-12, -12, -12]);
    for (name, (v, f)) in [
        ("lh.cube", (cv, cf)),
        ("lh.dent", dent()),
        ("lh.two", two()),
        ("lh.open", open()),
        ("lh.free", free()),
    ] {
        std::fs::write(dir.join(name), triangle_file(&v, &f)).expect("written");
    }
}

/// An output's digest: its bytes with the volatile parts left out (a triangle file's `created by
/// <user> on <date>` line, an ASCII file's first line; the command-line record but its
/// arguments), as SHA-256 hex; `absent` for a file the run did not write.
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
    } else if b.starts_with(b"#!ascii")
        && let Some(k) = b.iter().position(|&x| x == b'\n')
    {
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
        if l.starts_with("larmorx: ") {
            continue;
        }
        t.push_str(l);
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
        larmorx_freesurfer_topology::mris_remesh::main::run(args, &settings, &mut out, &mut err);
    let text = mask(
        &String::from_utf8_lossy(&out),
        &String::from_utf8_lossy(&err),
    );
    (status, text)
}

/// The digest of `cases` run in `dir` with `mode`: each case's status, masked streams (without
/// their last new lines, as `prog.py --golden` takes the official's) and outputs' digests.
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
