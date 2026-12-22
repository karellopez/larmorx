// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mris_curvature`'s golden cases: closed surfaces made with exact arithmetic (the boundary of a
//! ball of unit voxels, two triangles per voxel face turning outward, its corners in whole steps;
//! a rounder copy with each corner moved to the ball's sphere in quarter steps, `sqrt` being
//! correctly rounded everywhere; a patch of the ball without its top cap): the same bytes on every
//! platform. The program run on them (recon-all's two calls, every output kind, the averaging and
//! normalizations, `-distances`, `-distance`, `-nbrs`, `-p`, `-mgz`, `-suffix`, `-param` on the
//! maps of `tests/shared/maps.rs`, the `-curvs` family, the help, the failures), and each output's
//! digest. Shared by the test
//! `mris_curvature_golden` and the example `fs_curvature_golden`, with which
//! `validation/probes/fs-curvature/prog.py --golden` runs the official program on the same
//! inputs.
#![allow(dead_code)]

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use larmorx_core::defects::UpstreamDefects;
use larmorx_freesurfer_core::run::{Environment, Settings};
use sha2::{Digest, Sha256};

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
        // recon-all's two calls
        c(
            &["-w", "-seed", "1234", "lh.ball"],
            &["lh.ball.K", "lh.ball.H"],
        ),
        c(
            &[
                "-seed",
                "1234",
                "-thresh",
                ".999",
                "-n",
                "-a",
                "5",
                "-w",
                "-distances",
                "10",
                "10",
                "rh.round",
            ],
            &["rh.round.K", "rh.round.H"],
        ),
        // every other output kind, the suffix
        c(
            &[
                "-diff",
                "-ratio",
                "-contrast",
                "-neg",
                "-max",
                "-min",
                "-suffix",
                ".s",
                "lh.round",
            ],
            &[
                "lh.round.s.diff",
                "lh.round.s.ratio",
                "lh.round.s.contrast",
                "lh.round.s.neg",
                "lh.round.s.max",
                "lh.round.s.min",
            ],
        ),
        c(
            &[
                "-defect", "-a", "2", "-N", "-median", "-max", "-MIN", "lh.ball",
            ],
            &["lh.ball.ratio", "lh.ball.max", "lh.ball.min"],
        ),
        c(
            &["-stretch", "-w", "lh.round"],
            &["lh.round.stretch", "lh.round.K", "lh.round.H"],
        ),
        // the volume outputs, the thresholds
        c(
            &["-mgz", "-w", "-thresh", "0.9", "lh.round"],
            &["lh.round.K.mgz", "lh.round.H.mgz"],
        ),
        c(
            &["--mgh", "-w", "-n", "-thresh", "0", "lh.ball"],
            &["lh.ball.K.mgz", "lh.ball.H.mgz"],
        ),
        // the neighbourhoods
        c(
            &["-nbrs", "3", "-w", "lh.round"],
            &["lh.round.K", "lh.round.H"],
        ),
        c(
            &["-vnum", "4", "6", "-seed", "-7", "-w", "lh.ball"],
            &["lh.ball.K", "lh.ball.H"],
        ),
        c(
            &["-distance", "2.5", "-w", "lh.round"],
            &["lh.round.K", "lh.round.H"],
        ),
        // a patch beside its hemisphere's orig
        c(
            &["-p", "-w", "-neg", "lh.cut.patch"],
            &["lh.cut.patch.K", "lh.cut.patch.H", "lh.cut.patch.neg"],
        ),
        // the curvatures as volumes
        c(
            &["-curvs", "lh.round", "2", "cv"],
            &["cv.H.mgz", "cv.K.mgz", "cv.k1.mgz", "cv.k2.mgz"],
        ),
        c(&["-k", "lh.ball", "1", "kk"], &["kk.K.mgz"]),
        c(
            &["-k1K2", "lh.round", "3", "k12", "more"],
            &["k12.k1.mgz", "k12.k2.mgz"],
        ),
        c(&["-H", "lh.missing", "2", "x"], &["x.H.mgz"]),
        // -nparam cuts its argument at '#' and does not take it
        c(&["-nparam", "lh.ball#2", "-w"], &["lh.ball.K", "lh.ball.H"]),
        // the help, the version, the errors
        c(&[], &[]),
        c(&["-?"], &[]),
        c(&["-u", "lh.ball"], &[]),
        c(&["--help"], &[]),
        c(&["-help"], &[]),
        c(&["--usage", "lh.ball"], &[]),
        c(&["--version"], &[]),
        c(&["--version", "lh.ball"], &["lh.ball.K", "lh.ball.H"]),
        c(&["---version", "lh.ball"], &[]),
        c(&["-x", "lh.ball"], &[]),
        c(&["-", "lh.ball"], &[]),
        c(&["-w", "lh.missing"], &[]),
        c(&["-w"], &[]),
        c(&["-suffix"], &[]),
        c(
            &["-w", "lh.ball", "extra", "args"],
            &["lh.ball.K", "lh.ball.H"],
        ),
        // options without their values (FS-1608: a crash)
        c(&["-w", "lh.ball", "-a"], &[]),
        c(&["-a"], &[]),
        c(&["-distances", "3"], &[]),
        c(&["-curvs", "lh.ball"], &[]),
        // a map on the sphere (-param; -nparam's argument stays an argument: here an option)
        c(&["-param", "map.tif", "lh.round"], &["lh.round.param"]),
        c(
            &[
                "-nparam", "-n#4", "-param", "map.mgh", "-suffix", ".m", "lh.ball",
            ],
            &["lh.ball.m.param"],
        ),
        c(
            &["-w", "-nparam", "-w", "-param", "map.tif", "lh.round"],
            &["lh.round.param", "lh.round.H", "lh.round.K"],
        ),
        c(&["-param", "map.tif#2", "lh.ball"], &["lh.ball.param"]),
        c(&["-param", "missing.tif", "lh.round"], &["lh.round.param"]),
        c(&["-param"], &[]),
    ]
}

/// The cases FreeSurfer cannot be compared on (memory contents, the clock), hashed with the
/// default only: a name without a dot (FS-1605), a patch name whose first dot is its first
/// character (FS-1606), a neighbourhood size that is not a number (FS-1609), the sampled
/// neighbourhoods without a seed (FS-04: FreeSurfer seeds from the clock; larmorx with -1).
pub fn fix_cases() -> Vec<Case> {
    vec![
        c(&["-w", "ballsurf"], &[]),
        c(
            &["-vnum", "4", "6", "-w", "lh.ball"],
            &["lh.ball.K", "lh.ball.H"],
        ),
        c(&["-p", "-w", ".patch"], &[]),
        c(&["-curvs", "lh.ball", "abc", "z"], &["z.H.mgz"]),
    ]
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

/// A binary patch file (`MRISwritePatch`'s layout): -1, the number of points, then for each kept
/// vertex its number + 1 and its position; the ball's vertices without the top cap (`z > 3`).
fn patch_file(v: &[[f32; 3]]) -> Vec<u8> {
    let kept: Vec<usize> = (0..v.len()).filter(|&k| v[k][2] <= 3.0).collect();
    let mut b = Vec::new();
    b.extend_from_slice(&(-1i32).to_be_bytes());
    b.extend_from_slice(&(kept.len() as i32).to_be_bytes());
    for k in kept {
        b.extend_from_slice(&(k as i32 + 1).to_be_bytes());
        for q in v[k] {
            b.extend_from_slice(&q.to_be_bytes());
        }
    }
    b
}

/// The inputs [`write_inputs`] writes.
pub const INPUTS: [&str; 11] = [
    "lh.ball",
    "rh.round",
    "lh.round",
    "lh.orig",
    "lh.smoothwm",
    "lh.sphere",
    "lh.cut.patch",
    "ballsurf",
    ".patch",
    "map.tif",
    "map.mgh",
];

/// Writes the inputs into `dir` (the same bytes every time).
pub fn write_inputs(dir: &Path) {
    std::fs::create_dir_all(dir).expect("a folder");
    let (v, f) = boundary(&ball());
    let ball = corners(&v, false);
    let round = corners(&v, true);
    let w = |name: &str, b: &[u8]| std::fs::write(dir.join(name), b).expect("written");
    w("lh.ball", &triangle_file(&ball, &f));
    w("ballsurf", &triangle_file(&ball, &f));
    w("rh.round", &triangle_file(&round, &f));
    w("lh.round", &triangle_file(&round, &f));
    w("lh.orig", &triangle_file(&round, &f));
    w("lh.smoothwm", &triangle_file(&ball, &f));
    // the sphere: the round surface scaled by 2 (exact)
    let sphere: Vec<[f32; 3]> = round.iter().map(|p| p.map(|x| 2.0 * x)).collect();
    w("lh.sphere", &triangle_file(&sphere, &f));
    w("lh.cut.patch", &patch_file(&round));
    w(".patch", &patch_file(&round));
    w("map.tif", &maps::float_tiff(4));
    w("map.mgh", &maps::mgh(7, None));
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
    for name in ["lh.ball.K", "lh.ball.H", "lh.round.K", "lh.round.H"] {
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
        larmorx_freesurfer_cortex::mris_curvature::main::run(args, &settings, &mut out, &mut err);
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
