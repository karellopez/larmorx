// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mris_euler_number`'s golden cases: triangle files made with exact arithmetic (whole and
//! quarter steps, the same bytes on every platform): the boundary of a set of unit voxels, two
//! triangles per boundary square, turning counter-clockwise seen from outside: a 6 x 6 x 6 cube
//! (genus 0), a 6 x 6 x 2 slab with a 2 x 2 hole through it (genus 1), a slab with two holes
//! (genus 2), the cube with two triangles taken out (a hole in the surface) and the cube with its
//! top face's centre pulled 2.25 up (a spike). The program run on them (the counts, `-o`, `-p`
//! with and without `-t`, the help, the failures), and each output's digest. Shared by the test
//! `mris_euler_number_golden` and the example `fs_euler_number_golden`, with which
//! `validation/probes/fs-euler-number/prog.py --golden` runs the official program on the same
//! inputs.
#![allow(dead_code)]

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use larmorx_core::defects::UpstreamDefects;
use larmorx_freesurfer_core::run::{Environment, Settings};
use sha2::{Digest, Sha256};

/// The environment of every run (the probe gives the official program the same values): one
/// thread.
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

/// The cases whose `reproduce` run must equal the official program's (FreeSurfer is
/// deterministic on them): the counts of the five surfaces; `-o` (twice: the last one wins);
/// `-p` with the default threshold, with `-t` small, large and not a number (`atof`: 0), with
/// `-o`; the help in its four spellings, `-help` (taken as `-H`), no argument, `-o` alone (no
/// argument left), an unknown option, `-version` (unknown: taken by its first letter `V`),
/// `--version` alone and before a surface, a missing surface, extra arguments; `-t` without its
/// value (FS-1516: a crash), `-o` into a missing folder (FS-1517: a crash), with and without `-p`.
pub fn cases() -> Vec<Case> {
    vec![
        c(&["lh.cube"], &[]),
        c(&["lh.torus"], &[]),
        c(&["lh.two"], &[]),
        c(&["lh.open"], &[]),
        c(&["lh.spike"], &[]),
        c(&["-o", "holes1.txt", "lh.two"], &["holes1.txt"]),
        c(
            &["-O", "holes2.txt", "-o", "holes3.txt", "lh.open"],
            &["holes2.txt", "holes3.txt"],
        ),
        c(&["-p", "lh.spike"], &["lh.spike.edit"]),
        c(&["-patch", "lh.cube"], &["lh.cube.edit"]),
        c(
            &["-p", "-t", "0.25", "-o", "holes4.txt", "lh.torus"],
            &["lh.torus.edit", "holes4.txt"],
        ),
        c(&["-T", "100", "-P", "lh.open"], &["lh.open.edit"]),
        c(&["-t", "abc", "-p", "lh.two"], &["lh.two.edit"]),
        c(&["--help"], &[]),
        c(&["--usage"], &[]),
        c(&["-?"], &[]),
        c(&["-u", "lh.cube"], &[]),
        c(&["-help"], &[]),
        c(&[], &[]),
        c(&["-o"], &[]),
        c(&["-x", "lh.cube"], &[]),
        c(&["-version", "lh.cube"], &[]),
        c(&["--version"], &[]),
        c(&["--version", "lh.torus"], &[]),
        c(&["lh.missing"], &[]),
        c(&["lh.torus", "more", "args"], &[]),
        c(&["-t"], &[]),
        c(&["-o", "nodir/h.txt", "lh.cube"], &["nodir/h.txt"]),
        c(
            &["-p", "-o", "nodir/h.txt", "lh.spike"],
            &["lh.spike.edit", "nodir/h.txt"],
        ),
    ]
}

/// The cases FreeSurfer cannot be compared on (none: the failures above are deterministic);
/// hashed with the default only.
pub fn fix_cases() -> Vec<Case> {
    vec![]
}

/// The inputs [`write_inputs`] writes.
pub const INPUTS: [&str; 5] = ["lh.cube", "lh.torus", "lh.two", "lh.open", "lh.spike"];

/// The boundary of the unit voxels `filled` (corners in whole steps): its grid points (sorted)
/// and two triangles per boundary square, each turning counter-clockwise seen from the empty
/// side.
fn boundary(filled: &BTreeSet<[i32; 3]>) -> (Vec<[i32; 3]>, Vec<[i32; 3]>) {
    let mut squares: Vec<[[i32; 3]; 4]> = Vec::new();
    for &p in filled {
        for a in 0..3usize {
            let (b, cc) = ((a + 1) % 3, (a + 2) % 3);
            for d in [-1i32, 1] {
                let mut q = p;
                q[a] += d;
                if filled.contains(&q) {
                    continue;
                }
                let corner = |u: i32, w: i32| {
                    let mut r = p;
                    r[a] += i32::from(d > 0);
                    r[b] += u;
                    r[cc] += w;
                    r
                };
                let (p00, p10, p11, p01) = (corner(0, 0), corner(1, 0), corner(1, 1), corner(0, 1));
                squares.push(if d > 0 {
                    [p00, p10, p11, p01]
                } else {
                    [p00, p01, p11, p10]
                });
            }
        }
    }
    let points: BTreeSet<[i32; 3]> = squares.iter().flatten().copied().collect();
    let index: BTreeMap<[i32; 3], i32> = points
        .iter()
        .enumerate()
        .map(|(k, p)| (*p, k as i32))
        .collect();
    let mut faces = Vec::new();
    for s in &squares {
        let [a, b, c2, d] = s.map(|p| index[&p]);
        faces.push([a, b, c2]);
        faces.push([a, c2, d]);
    }
    (points.into_iter().collect(), faces)
}

/// The voxels of `[0, nx) x [0, ny) x [0, nz)` without the columns `holes` (each `[x0, x1) x [y0,
/// y1)` through every slice).
fn block(n: [i32; 3], holes: &[[i32; 4]]) -> BTreeSet<[i32; 3]> {
    let mut s = BTreeSet::new();
    for x in 0..n[0] {
        for y in 0..n[1] {
            for z in 0..n[2] {
                let hole = holes
                    .iter()
                    .any(|h| x >= h[0] && x < h[1] && y >= h[2] && y < h[3]);
                if !hole {
                    s.insert([x, y, z]);
                }
            }
        }
    }
    s
}

/// A binary triangle file without tags; coordinates in quarter steps, moved by `-12` (3 whole
/// steps) on every axis.
fn triangle_file(v: &[[i32; 3]], f: &[[i32; 3]]) -> Vec<u8> {
    let mut b = vec![0xff, 0xff, 0xfe];
    b.extend_from_slice(b"created by golden on Sun Dec 20 12:00:00 2026\n\n");
    b.extend_from_slice(&(v.len() as i32).to_be_bytes());
    b.extend_from_slice(&(f.len() as i32).to_be_bytes());
    for p in v {
        for &q in p {
            b.extend_from_slice(&((q - 12) as f32 / 4.0).to_be_bytes());
        }
    }
    for t in f {
        for &x in t {
            b.extend_from_slice(&x.to_be_bytes());
        }
    }
    b
}

/// In quarter steps.
fn quarter(v: Vec<[i32; 3]>) -> Vec<[i32; 3]> {
    v.into_iter().map(|p| p.map(|q| 4 * q)).collect()
}

/// Writes the inputs into `dir` (the same bytes every time).
pub fn write_inputs(dir: &Path) {
    std::fs::create_dir_all(dir).expect("a folder");
    let (cv, cf) = boundary(&block([6, 6, 6], &[]));
    let cv = quarter(cv);
    let (tv, tf) = boundary(&block([6, 6, 2], &[[2, 4, 2, 4]]));
    let (wv, wf) = boundary(&block([7, 4, 2], &[[1, 3, 1, 3], [4, 6, 1, 3]]));
    let mut of = cf.clone();
    // the cube without the two triangles of its first boundary square
    of.drain(0..2);
    let mut sv = cv.clone();
    let top = sv
        .iter()
        .position(|p| *p == [12, 12, 24])
        .expect("the top's centre");
    sv[top][2] += 9;
    std::fs::write(dir.join("lh.cube"), triangle_file(&cv, &cf)).expect("written");
    std::fs::write(dir.join("lh.torus"), triangle_file(&quarter(tv), &tf)).expect("written");
    std::fs::write(dir.join("lh.two"), triangle_file(&quarter(wv), &wf)).expect("written");
    std::fs::write(dir.join("lh.open"), triangle_file(&cv, &of)).expect("written");
    std::fs::write(dir.join("lh.spike"), triangle_file(&sv, &cf)).expect("written");
}

/// An output's digest: its bytes, as SHA-256 hex; `absent` for a file the run did not write.
pub fn digest(path: &Path) -> String {
    let Ok(b) = std::fs::read(path) else {
        return "absent".to_owned();
    };
    Sha256::digest(&b)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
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
    let status = larmorx_freesurfer_topology::mris_euler_number::main::run(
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
