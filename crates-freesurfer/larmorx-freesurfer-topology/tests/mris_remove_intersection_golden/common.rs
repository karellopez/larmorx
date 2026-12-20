// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mris_remove_intersection`'s golden cases: triangle files made with exact arithmetic (quarter
//! steps, the same bytes on every platform): the surface of a 6 x 6 x 6 cube (two triangles per
//! unit square), the same cube with its top face's centre pushed through its bottom face (a dent
//! that intersects), and two such cubes overlapping (intersections no smoothing removes); a label
//! of every vertex and one of a vertex beyond the surface. The program run on them (the default
//! path, `-fill-holes`, `-V`, `-map`, `-notches`, `-remove-hah`, the help, the failures), and each
//! output's digest. Shared by the test `mris_remove_intersection_golden` and the example
//! `fs_remove_intersection_golden`, with which `validation/probes/fs-remove-intersection/prog.py
//! --golden` runs the official program on the same inputs.
#![allow(dead_code)]

use std::path::Path;

use larmorx_core::defects::UpstreamDefects;
use larmorx_freesurfer_core::run::{Environment, Settings};
use sha2::{Digest, Sha256};

/// The cube's edge in unit squares.
pub const N: i32 = 6;

/// The environment of every run (the probe gives the official program the same values): one
/// thread, a seed for the random colour tables of `-notches`.
pub const ENV: [(&str, &str); 3] = [
    ("OMP_NUM_THREADS", "1"),
    ("USER", "golden"),
    ("FREESURFER_SEED", "1234"),
];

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

/// The cases whose `reproduce` run must equal the official program's (FreeSurfer is
/// deterministic on them): the default path on the cube (no intersection), the dent (removed), the
/// two cubes (no progress, the best positions restored), with holes filled, with `-V 0` and `-V
/// -1`, to ASCII; `-map` without and with a projection (holes filled), without its map name and
/// alone (both crash FreeSurfer); `-notches` with a label of every vertex (all kept), with cluster
/// limits and a pial surface, without the cluster volume (`(null)`), with a label beyond the
/// surface (FS-1513), a missing label, outputs into a missing folder (FS-1512); `-remove-hah` to a
/// triangle file, to STL (FS-1515), without its mask's name (a crash), with the mask into a missing
/// folder (FS-1512), a missing surface; the help in its five spellings, no argument, one, an
/// unknown option, `-version` (taken as `-V`), `--version`, `-V` without its value (a crash), a
/// missing input, an output into a missing folder (FS-1509).
pub fn cases() -> Vec<Case> {
    vec![
        c(&["lh.cube", "out_cube"], &["out_cube"]),
        c(&["lh.dent", "out_dent"], &["out_dent"]),
        c(&["lh.two", "out_two"], &["out_two"]),
        c(&["-fill-holes", "lh.dent", "out_dentf"], &["out_dentf"]),
        c(
            &[
                "-fill-holes",
                "-no-fill-holes",
                "-FILL-HOLES",
                "lh.two",
                "out_twof",
            ],
            &["out_twof"],
        ),
        c(&["-V", "0", "lh.dent", "out_dentv"], &["out_dentv"]),
        c(&["-v", "-1", "lh.two", "out_twov"], &["out_twov"]),
        c(&["lh.dent", "dent.asc"], &["dent.asc"]),
        c(&["lh.dent", "lh.dent"], &["lh.dent"]),
        c(&["-map", "lh.dent", "map.mgz"], &["map.mgz"]),
        c(
            &["-fill-holes", "-map", "lh.two", "map2.mgz", "0.5"],
            &["map2.mgz"],
        ),
        c(
            &["-map", "lh.cube", "map3.mgz", "-2.5", "more"],
            &["map3.mgz"],
        ),
        c(&["-map", "lh.dent"], &[]),
        c(&["-map"], &[]),
        c(
            &[
                "-notches",
                "lh.dent",
                "1",
                "-100",
                "all.label",
                "1",
                "-1",
                "-1",
                "ps.json",
                "ocn.mgz",
            ],
            &["ps.json", "ocn.mgz"],
        ),
        c(
            &[
                "-notches",
                "lh.two",
                "-1.5",
                "-100",
                "all2.label",
                "2",
                "40",
                "0.001",
                "ps2.json",
                "ocn2.mgz",
                "lh.two",
            ],
            &["ps2.json", "ocn2.mgz"],
        ),
        c(
            &[
                "-notches",
                "lh.dent",
                "1",
                "-100",
                "all.label",
                "1",
                "-1",
                "-1",
                "ps3.json",
            ],
            &["ps3.json"],
        ),
        c(
            &[
                "-notches",
                "lh.dent",
                "1",
                "0.05",
                "far.label",
                "1",
                "-1",
                "0.2",
                "ps4.json",
                "ocn4.mgz",
            ],
            &["ps4.json", "ocn4.mgz"],
        ),
        c(
            &[
                "-notches",
                "lh.dent",
                "1",
                "-100",
                "none.label",
                "1",
                "-1",
                "-1",
                "ps5.json",
                "ocn5.mgz",
            ],
            &["ps5.json", "ocn5.mgz"],
        ),
        c(
            &[
                "-notches",
                "lh.dent",
                "1",
                "-100",
                "all.label",
                "1",
                "-1",
                "-1",
                "nodir/ps.json",
                "nodir/ocn.mgz",
            ],
            &[],
        ),
        c(
            &[
                "-remove-hah",
                "lh.cube",
                "80",
                "1",
                "3",
                "lh.hah",
                "hah.mgz",
            ],
            &["lh.hah", "hah.mgz"],
        ),
        c(
            &[
                "-remove-hah",
                "lh.dent",
                "100",
                "0",
                "2",
                "hah.stl",
                "hah2.mgz",
            ],
            &["hah.stl", "hah2.mgz"],
        ),
        c(
            &["-remove-hah", "lh.cube", "80", "1", "3", "lh.hah3"],
            &["lh.hah3"],
        ),
        c(
            &[
                "-remove-hah",
                "lh.cube",
                "80",
                "1",
                "3",
                "lh.hah4",
                "nodir/hah.mgz",
            ],
            &["lh.hah4"],
        ),
        c(
            &[
                "-remove-hah",
                "lh.missing",
                "80",
                "1",
                "3",
                "lh.hah5",
                "hah5.mgz",
            ],
            &["lh.hah5", "hah5.mgz"],
        ),
        c(&["--help"], &[]),
        c(&["--usage"], &[]),
        c(&["-h"], &[]),
        c(&["-U", "lh.dent", "x"], &["x"]),
        c(&["-?"], &[]),
        c(&[], &[]),
        c(&["lh.dent"], &[]),
        c(&["-bogus", "lh.dent", "x"], &["x"]),
        c(&["-version", "lh.dent", "x"], &["x"]),
        c(&["--version"], &[]),
        c(&["-V"], &[]),
        c(&["lh.missing", "x"], &["x"]),
        c(&["lh.dent", "nodir/x"], &[]),
    ]
}

/// The cases on which FreeSurfer's answer depends on memory or the environment (FS-1510 past the
/// arguments' end, FS-1511, FS-1514): hashed with the default only.
pub fn fix_cases() -> Vec<Case> {
    vec![
        c(
            &[
                "-notches",
                "lh.dent",
                "1",
                "-100",
                "all.label",
                "1",
                "-1",
                "-1",
            ],
            &[],
        ),
        c(
            &[
                "-notches",
                "lh.dent",
                "one",
                "-100",
                "all.label",
                "1",
                "-1",
                "-1",
                "ps6.json",
            ],
            &["ps6.json"],
        ),
        c(
            &[
                "-notches",
                "lh.two",
                "-1.5",
                "-100",
                "all2.label",
                "1",
                "-1",
                "-1",
                "ps7.json",
                "ocn7.mgz",
                "lh.cube",
            ],
            &["ps7.json", "ocn7.mgz"],
        ),
        c(
            &[
                "-remove-hah",
                "lh.cube",
                "eighty",
                "1",
                "3",
                "lh.hah6",
                "hah6.mgz",
            ],
            &["lh.hah6", "hah6.mgz"],
        ),
        c(&["-remove-hah", "lh.cube", "80", "1", "3"], &[]),
    ]
}

/// The inputs [`write_inputs`] writes.
pub const INPUTS: [&str; 6] = [
    "lh.cube",
    "lh.dent",
    "lh.two",
    "all.label",
    "all2.label",
    "far.label",
];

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

/// An ASCII label of the vertices `vnos` (coordinates 0, values 0).
fn label(vnos: impl Iterator<Item = i32>) -> String {
    let rows: Vec<String> = vnos
        .map(|v| format!("{v}  0.000  0.000  0.000 0.0000000000\n"))
        .collect();
    format!(
        "#!ascii label  , from subject golden vox2ras=TkReg\n{}\n{}",
        rows.len(),
        rows.concat()
    )
}

/// Writes the inputs into `dir` (the same bytes every time).
pub fn write_inputs(dir: &Path) {
    std::fs::create_dir_all(dir).expect("a folder");
    let (cv, cf) = cube([-12, -12, -12]);
    let (dv, df) = dent();
    let (tv, tf) = two();
    std::fs::write(dir.join("lh.cube"), triangle_file(&cv, &cf)).expect("written");
    std::fs::write(dir.join("lh.dent"), triangle_file(&dv, &df)).expect("written");
    std::fs::write(dir.join("lh.two"), triangle_file(&tv, &tf)).expect("written");
    std::fs::write(dir.join("all.label"), label(0..dv.len() as i32)).expect("written");
    std::fs::write(dir.join("all2.label"), label(0..tv.len() as i32)).expect("written");
    std::fs::write(
        dir.join("far.label"),
        label([0, 5, dv.len() as i32 + 10].into_iter()),
    )
    .expect("written");
}

/// An output's digest: its bytes with the volatile parts left out (a triangle file's `created by
/// <user> on <date>` line; the command-line record but its arguments), as SHA-256 hex; `absent`
/// for a file the run did not write.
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
/// larmorx's notices and with the time of the removal masked (`took <h> hours`).
pub fn mask(out: &str, err: &str) -> String {
    let mut t = String::new();
    t.push_str(out);
    t.push_str("--\n");
    for l in err.split_inclusive('\n') {
        if l.starts_with("larmorx: ") {
            continue;
        }
        if l.starts_with("intersection removal took ") {
            t.push_str("intersection removal took <h> hours\n");
        } else {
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
    let status = larmorx_freesurfer_topology::mris_remove_intersection::main::run(
        args, &settings, &mut out, &mut err,
    );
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
