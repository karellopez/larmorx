// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mris_jacobian`'s golden cases: closed surfaces made with exact arithmetic (the boundary of a
//! ball of unit voxels, two triangles per voxel face turning outward, its corners in whole steps;
//! a rounder copy with each corner moved to the ball's sphere in quarter steps, `sqrt` being
//! correctly rounded everywhere; the round copy scaled by 2; the ball with one corner's
//! coordinates NaN, made from their bits): the same bytes on every platform. The program run on
//! them (recon-all's call, `-log`, `-invert`, `-noscale`, the help, the failures), and each
//! output's digest. Shared by the test `mris_jacobian_golden` and the example
//! `fs_jacobian_golden`, with which `validation/probes/fs-jacobian/prog.py --golden` runs the
//! official program on the same inputs.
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
/// deterministic on them).
pub fn cases() -> Vec<Case> {
    vec![
        // recon-all's call
        c(&["lh.ball", "lh.round", "o1.jac"], &["o1.jac"]),
        c(&["-log", "lh.ball", "lh.sphere", "o2.jac"], &["o2.jac"]),
        c(&["-invert", "lh.sphere", "lh.ball", "o3.jac"], &["o3.jac"]),
        c(
            &[
                "-noscale", "-LOG", "-Invert", "lh.round", "lh.ball", "o4.jac",
            ],
            &["o4.jac"],
        ),
        c(
            &["-n", "lh.ball", "lh.sphere", "o5.jac", "more"],
            &["o5.jac"],
        ),
        // a NaN corner: mapped, FreeSurfer crashes (FS-1613); read as a surface, refused
        c(&["lh.ball", "lh.nan", "o6.jac"], &["o6.jac"]),
        c(
            &["-log", "-invert", "lh.nan", "lh.ball", "o7.jac"],
            &["o7.jac"],
        ),
        // the help, the version, the errors
        c(&[], &[]),
        c(&["-?"], &[]),
        c(&["-u", "lh.ball"], &[]),
        c(&["--help"], &[]),
        c(&["--usage", "a", "b", "c"], &[]),
        c(&["--version"], &[]),
        c(&["--version", "lh.ball", "lh.round", "o8.jac"], &["o8.jac"]),
        c(&["---version", "a", "b", "c"], &[]),
        c(&["-x", "a", "b", "c"], &[]),
        c(&["-", "a", "b", "c"], &[]),
        c(&["lh.ball", "lh.round"], &[]),
        c(&["lh.missing", "lh.round", "x.jac"], &["x.jac"]),
        c(&["lh.ball", "lh.missing", "x.jac"], &["x.jac"]),
        c(&["lh.ball", "lh.small", "x.jac"], &["x.jac"]),
    ]
}

/// The cases FreeSurfer cannot be compared on, hashed with the default only: `-v` without its
/// value (FS-1612: FreeSurfer crashes; no official run passes `-v`, the diagnostic vertex).
pub fn fix_cases() -> Vec<Case> {
    vec![c(&["-v"], &[])]
}

/// The ball's radius (in voxels) and its square.
const R: i32 = 5;

/// The ball: the unit voxels whose centres are within `R` of the origin (`|2p + 1|^2 <= 4 R^2`).
fn ball() -> BTreeSet<[i32; 3]> {
    let mut s = BTreeSet::new();
    for x in -R..R {
        for y in -R..R {
            for z in -R..R {
                let d = (2 * x + 1).pow(2) + (2 * y + 1).pow(2) + (2 * z + 1).pow(2);
                if d <= 4 * R * R {
                    s.insert([x, y, z]);
                }
            }
        }
    }
    s
}

/// The boundary of the unit voxels `filled` (corners in whole steps): its grid points (sorted)
/// and two triangles per boundary square, each turning counter-clockwise seen from outside.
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

/// A binary triangle file without tags (`f32` coordinates).
fn triangle_file(v: &[[f32; 3]], f: &[[i32; 3]]) -> Vec<u8> {
    let mut b = vec![0xff, 0xff, 0xfe];
    b.extend_from_slice(b"created by golden on Tue Dec 22 12:00:00 2026\n\n");
    b.extend_from_slice(&(v.len() as i32).to_be_bytes());
    b.extend_from_slice(&(f.len() as i32).to_be_bytes());
    for p in v {
        for &q in p {
            b.extend_from_slice(&q.to_be_bytes());
        }
    }
    for t in f {
        for &x in t {
            b.extend_from_slice(&x.to_be_bytes());
        }
    }
    b
}

/// The corners in whole steps (`ball`), or moved onto the sphere of radius `R` and rounded to
/// quarter steps (`round`: `round(4 R p / |p|) / 4`, the norm through the correctly rounded
/// `sqrt`).
fn corners(v: &[[i32; 3]], round: bool) -> Vec<[f32; 3]> {
    v.iter()
        .map(|p| {
            if !round {
                return p.map(|x| x as f32);
            }
            let n2 = f64::from(p[0] * p[0] + p[1] * p[1] + p[2] * p[2]);
            let n = n2.sqrt();
            p.map(|x| ((4.0 * f64::from(R) * f64::from(x) / n).round() / 4.0) as f32)
        })
        .collect()
}

/// The inputs [`write_inputs`] writes.
pub const INPUTS: [&str; 5] = ["lh.ball", "lh.round", "lh.sphere", "lh.nan", "lh.small"];

/// Writes the inputs into `dir` (the same bytes every time).
pub fn write_inputs(dir: &Path) {
    std::fs::create_dir_all(dir).expect("a folder");
    let (v, f) = boundary(&ball());
    let ball = corners(&v, false);
    let round = corners(&v, true);
    let w = |name: &str, b: &[u8]| std::fs::write(dir.join(name), b).expect("written");
    w("lh.ball", &triangle_file(&ball, &f));
    w("lh.round", &triangle_file(&round, &f));
    let sphere: Vec<[f32; 3]> = round.iter().map(|p| p.map(|x| 2.0 * x)).collect();
    w("lh.sphere", &triangle_file(&sphere, &f));
    let mut nan = ball.clone();
    nan[7] = [f32::from_bits(0x7fc0_0000); 3];
    w("lh.nan", &triangle_file(&nan, &f));
    // a surface of another size: the first 12 corners and the faces among them
    let small: Vec<[i32; 3]> = f
        .iter()
        .copied()
        .filter(|t| t.iter().all(|&k| k < 12))
        .collect();
    w("lh.small", &triangle_file(&ball[..12], &small));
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
    let status =
        larmorx_freesurfer_cortex::mris_jacobian::main::run(args, &settings, &mut out, &mut err);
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
