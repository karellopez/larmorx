// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mris_autodet_gwstats`' golden cases: 32^3 volumes and closed surfaces made with exact
//! arithmetic (whole numbers, half and quarter steps, integer hashes: the same bytes on every
//! platform). The T1 volume holds a white block of 12^3 voxels (105 to 120, some clipped to 110
//! by the white-matter volume), a gray shell around it (55 to 75) and dark voxels outside (15 to
//! 25); the wm volume marks the block (110; a few voxels 3, below the threshold 5); the surfaces
//! are the block's boundary (two triangles per voxel face, turning outward) and the same with
//! every other vertex pushed a quarter step outward (`bumpy`). The program run on them
//! (recon-all's call, both hemispheres, each override, the subject options, the help and the
//! failures), and each output's digest. Shared by the test `mris_autodet_gwstats_golden` and the
//! example `fs_autodet_gwstats_golden`, with which `validation/probes/fs-autodet-gwstats/prog.py
//! --golden` runs the official program on the same inputs.
#![allow(dead_code)]

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use larmorx_core::defects::UpstreamDefects;
use larmorx_freesurfer_core::run::{Environment, Settings};
use sha2::{Digest, Sha256};

/// The environment of every run (the probe gives the official program the same values): one
/// thread, no `SUBJECTS_DIR`.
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

/// The common inputs of a run on `t1`, `wm` and `surf`, writing `out`.
fn base<'a>(out: &'a str, t1: &'a str, wm: &'a str, surf: &'a str) -> Vec<&'a str> {
    vec!["--o", out, "--i", t1, "--wm", wm, "--surf", surf]
}

/// The cases whose `reproduce` run must equal the official program's (FreeSurfer is
/// deterministic on them).
pub fn cases() -> Vec<Case> {
    vec![
        // recon-all's call, on both surfaces
        c(&base("o1.dat", "t1.mgh", "wm.mgh", "lh.cube"), &["o1.dat"]),
        c(&base("o2.dat", "t1.mgh", "wm.mgh", "rh.bumpy"), &["o2.dat"]),
        // a name without a hemisphere: hemicode -1
        c(
            &base("o3.dat", "t1.mgh", "wm.mgh", "cube.surf"),
            &["o3.dat"],
        ),
        // both hemispheres (the modes averaged, hemicode 3), one of each
        c(
            &[
                "--o", "o4.dat", "--i", "t1.mgh", "--wm", "wm.mgh", "--surfs", "lh.cube",
                "rh.bumpy",
            ],
            &["o4.dat"],
        ),
        c(
            &[
                "--o",
                "o5.dat",
                "--i",
                "t1.mgh",
                "--wm",
                "wm.mgh",
                "--lh-surf",
                "lh.bumpy",
            ],
            &["o5.dat"],
        ),
        c(
            &[
                "--rh-surf",
                "rh.bumpy",
                "--o",
                "o6.dat",
                "--wm",
                "wm.mgh",
                "--i",
                "t1.mgh",
            ],
            &["o6.dat"],
        ),
        // the overrides, each set
        c(
            &[
                "--o",
                "o7.dat",
                "--i",
                "t1.mgh",
                "--wm",
                "wm.mgh",
                "--surf",
                "lh.cube",
                "--min_border_white",
                "80.5",
                "--max_border_white",
                "100",
                "--min_gray_at_white_border",
                "1e1",
                "--max_gray",
                "90x",
                "--max_gray_at_csf_border",
                "70",
                "--min_gray_at_csf_border",
                "35.25",
                "--max_csf",
                "abc",
            ],
            &["o7.dat"],
        ),
        c(
            &[
                "--o", "o8.dat", "--i", "t1.mgh", "--wm", "wm.mgh", "--surf", "lh.cube", "-wlo",
                "-3", "-ghi", "2",
            ],
            &["o8.dat"],
        ),
        // a float T1 (the white matter brighter than 110 is clipped all the same)
        c(
            &base("o9.dat", "t1f.mgh", "wm.mgh", "lh.bumpy"),
            &["o9.dat"],
        ),
        // a T1 whose sampled values are all 0 except none: the histograms' peaks not found
        c(
            &base("o10.dat", "zero.mgh", "wm.mgh", "lh.cube"),
            &["o10.dat"],
        ),
        // the threads, debug, a repeated --surf (the last one wins), --nocheckopts
        c(
            &[
                "--threads",
                "2",
                "--debug",
                "--o",
                "o11.dat",
                "--i",
                "t1.mgh",
                "--wm",
                "wm.mgh",
                "--surf",
                "rh.cube",
                "--surf",
                "lh.cube",
                "--NTHREADS",
                "abc",
                "--nocheckopts",
            ],
            &["o11.dat"],
        ),
        // the subject's files (--sd prints and sets SUBJECTS_DIR)
        c(
            &["--sd", ".", "--s", "subj", "--o", "o12.dat"],
            &["o12.dat"],
        ),
        c(
            &[
                "--s",
                "subj",
                "--sd",
                ".",
                "--o",
                "o13.dat",
                "--i",
                "t1.mgh",
                "--rh-surf",
                "rh.cube",
            ],
            &["o13.dat"],
        ),
        // --checkopts: the checks only
        c(
            &[
                "--checkopts",
                "--o",
                "o14.dat",
                "--i",
                "x",
                "--wm",
                "y",
                "--surf",
                "z",
            ],
            &["o14.dat"],
        ),
        // the help, the version, no argument
        c(&[], &[]),
        c(&["--help"], &[]),
        c(&["--HELP", "--o", "x"], &[]),
        c(&["--version"], &[]),
        c(&["--Version", "--o", "x"], &[]),
        c(&["--version", "--o", "o15.dat"], &["o15.dat"]),
        // the checks
        c(&["--i", "t1.mgh"], &[]),
        c(&["--o", "x.dat"], &[]),
        c(&["--o", "x.dat", "--i", "t1.mgh"], &[]),
        c(&["--o", "x.dat", "--i", "t1.mgh", "--wm", "wm.mgh"], &[]),
        c(
            &[
                "--o",
                "x.dat",
                "--i",
                "t1.mgh",
                "--wm",
                "wm.mgh",
                "--surf",
                "a",
                "--lh-surf",
                "b",
            ],
            &[],
        ),
        c(
            &[
                "--o",
                "x.dat",
                "--i",
                "t1.mgh",
                "--wm",
                "wm.mgh",
                "--rh-surf",
                "b",
                "--surf",
                "a",
            ],
            &[],
        ),
        c(&["--s", "subj", "--o", "x.dat", "--surf", "lh.cube"], &[]),
        // the options' errors
        c(&["--o"], &[]),
        c(&["--o", "x.dat", "--surfs", "lh.cube"], &[]),
        c(&["--o", "x.dat", "--threads"], &[]),
        c(&["--o", "x.dat", "--bogus"], &[]),
        c(&["-o", "x.dat"], &[]),
        c(&["--O", "x.dat"], &[]),
        c(&["-"], &[]),
        // the inputs that do not read
        c(
            &base("x.dat", "missing.mgh", "wm.mgh", "lh.cube"),
            &["x.dat"],
        ),
        c(
            &base("x.dat", "t1.mgh", "missing.mgh", "lh.cube"),
            &["x.dat"],
        ),
        c(&base("x.dat", "t1.mgh", "wm.mgh", "lh.missing"), &["x.dat"]),
        // NaN voxels (the MGH reader makes them 0, with a warning)
        c(
            &base("o16.dat", "nan.mgh", "wm.mgh", "lh.bumpy"),
            &["o16.dat"],
        ),
        c(
            &[
                "--o",
                "x.dat",
                "--i",
                "t1.mgh",
                "--wm",
                "wm.mgh",
                "--surfs",
                "lh.cube",
                "rh.missing",
            ],
            &["x.dat"],
        ),
        // an output that cannot be opened (FS-1603: status 0 in FreeSurfer)
        c(
            &base("nodir/x.dat", "t1.mgh", "wm.mgh", "lh.cube"),
            &["nodir/x.dat"],
        ),
    ]
}

/// The cases FreeSurfer cannot be compared on (memory contents, FS-1600), hashed with the
/// default only: a float T1 whose voxels are all above 10000 (the range's minimum stays at
/// 10000, so the white matter clipped to 110 samples below it).
pub fn fix_cases() -> Vec<Case> {
    vec![c(
        &base("f1.dat", "high.mgh", "wm.mgh", "lh.cube"),
        &["f1.dat"],
    )]
}

/// The volumes' side.
const N: i32 = 32;
/// The white block: voxels `[LO, HI)` on every axis.
const LO: i32 = 10;
const HI: i32 = 22;

/// An integer hash of a voxel (wrapping arithmetic only).
fn hash(c: i32, r: i32, s: i32, seed: u32) -> u32 {
    let mut h = (c as u32)
        .wrapping_mul(73_856_093)
        .wrapping_add((r as u32).wrapping_mul(19_349_663))
        .wrapping_add((s as u32).wrapping_mul(83_492_791))
        .wrapping_add(seed.wrapping_mul(2_654_435_761));
    h ^= h >> 13;
    h = h.wrapping_mul(0x5bd1_e995);
    h ^= h >> 15;
    h
}

/// How far a voxel is outside the block (0 inside), in voxels (the largest of the three axes).
fn outside(c: i32, r: i32, s: i32) -> i32 {
    let d = |x: i32| {
        if x < LO {
            LO - x
        } else if x >= HI {
            x - HI + 1
        } else {
            0
        }
    };
    d(c).max(d(r)).max(d(s))
}

/// The T1's value of a voxel (a whole number).
fn t1_value(c: i32, r: i32, s: i32) -> u32 {
    match outside(c, r, s) {
        0 => 105 + hash(c, r, s, 1) % 16,
        1..=3 => 55 + hash(c, r, s, 2) % 21,
        _ => 15 + hash(c, r, s, 3) % 11,
    }
}

/// The wm volume's value of a voxel.
fn wm_value(c: i32, r: i32, s: i32) -> u32 {
    if outside(c, r, s) != 0 {
        0
    } else if hash(c, r, s, 4).is_multiple_of(29) {
        3
    } else {
        110
    }
}

/// An MGH file of 32^3 voxels of `mtype` (0 uchar, 3 float), 1 mm, coronal (LIA) with its centre
/// at 0; each voxel's big-endian bytes from `voxel(c, r, s)` (columns fastest).
fn mgh(mtype: i32, voxel: &dyn Fn(i32, i32, i32) -> Vec<u8>) -> Vec<u8> {
    let mut b = Vec::new();
    for v in [1, N, N, N, 1, mtype, 0] {
        b.extend_from_slice(&v.to_be_bytes());
    }
    b.extend_from_slice(&1i16.to_be_bytes());
    let cos: [f32; 15] = [
        1.0, 1.0, 1.0, -1.0, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0,
    ];
    for x in cos {
        b.extend_from_slice(&x.to_be_bytes());
    }
    b.resize(284, 0);
    for s in 0..N {
        for r in 0..N {
            for c in 0..N {
                b.extend_from_slice(&voxel(c, r, s));
            }
        }
    }
    b
}

/// CRC-32 (IEEE, as gzip's trailer holds it).
fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xffff_ffffu32;
    for &x in data {
        crc ^= u32::from(x);
        for _ in 0..8 {
            crc = if crc & 1 != 0 {
                (crc >> 1) ^ 0xedb8_8320
            } else {
                crc >> 1
            };
        }
    }
    !crc
}

/// `data` as a gzip stream of stored (uncompressed) deflate blocks: the same bytes everywhere.
fn gzip_stored(data: &[u8]) -> Vec<u8> {
    let mut b = vec![0x1f, 0x8b, 8, 0, 0, 0, 0, 0, 0, 3];
    let chunks: Vec<&[u8]> = data.chunks(65_535).collect();
    for (k, ch) in chunks.iter().enumerate() {
        b.push(u8::from(k + 1 == chunks.len()));
        let n = ch.len() as u16;
        b.extend_from_slice(&n.to_le_bytes());
        b.extend_from_slice(&(!n).to_le_bytes());
        b.extend_from_slice(ch);
    }
    b.extend_from_slice(&crc32(data).to_le_bytes());
    b.extend_from_slice(&(data.len() as u32).to_le_bytes());
    b
}

/// The block's boundary in corner indices (`q` is the voxel boundary `q - 0.5`): its points
/// (sorted) and two triangles per voxel face, counter-clockwise seen from outside in the
/// (column, row, slice) frame.
fn boundary() -> (Vec<[i32; 3]>, Vec<[i32; 3]>) {
    let mut filled = BTreeSet::new();
    for c in LO..HI {
        for r in LO..HI {
            for s in LO..HI {
                filled.insert([c, r, s]);
            }
        }
    }
    let mut squares: Vec<[[i32; 3]; 4]> = Vec::new();
    for &p in &filled {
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

/// A binary triangle file without tags: each corner index `q` (in quarter steps, `4 q + bump`)
/// taken to the volumes' tkregister RAS (`x = 16.5 - c`, `y = s - 16.5`, `z = 16.5 - r`); the
/// map turns orientation over, so each triangle's last two corners are swapped (normals outward).
fn triangle_file(v: &[[i32; 3]], f: &[[i32; 3]]) -> Vec<u8> {
    let mut b = vec![0xff, 0xff, 0xfe];
    b.extend_from_slice(b"created by golden on Tue Dec 22 12:00:00 2026\n\n");
    b.extend_from_slice(&(v.len() as i32).to_be_bytes());
    b.extend_from_slice(&(f.len() as i32).to_be_bytes());
    for p in v {
        let [c, r, s] = p.map(|q| q as f32 / 4.0);
        for x in [16.5 - c, s - 16.5, 16.5 - r] {
            b.extend_from_slice(&x.to_be_bytes());
        }
    }
    for t in f {
        for x in [t[0], t[2], t[1]] {
            b.extend_from_slice(&x.to_be_bytes());
        }
    }
    b
}

/// The cube's points in quarter steps, every other one (by the parity of its index sum) pushed a
/// quarter step outward along each axis on which it lies on the block's side (`bumpy`).
fn quarter(v: &[[i32; 3]], bumpy: bool) -> Vec<[i32; 3]> {
    v.iter()
        .map(|p| {
            let mut q = p.map(|x| 4 * x);
            if bumpy && (p[0] + p[1] + p[2]) % 2 == 0 {
                for a in 0..3 {
                    if p[a] == LO {
                        q[a] -= 1;
                    } else if p[a] == HI {
                        q[a] += 1;
                    }
                }
            }
            q
        })
        .collect()
}

/// The inputs [`write_inputs`] writes.
pub const INPUTS: [&str; 14] = [
    "t1.mgh",
    "t1f.mgh",
    "zero.mgh",
    "high.mgh",
    "nan.mgh",
    "wm.mgh",
    "lh.cube",
    "rh.cube",
    "cube.surf",
    "lh.bumpy",
    "rh.bumpy",
    "subj/mri/brain.finalsurfs.mgz",
    "subj/mri/wm.mgz",
    "subj/surf/lh.orig",
];

/// Writes the inputs into `dir` (the same bytes every time).
pub fn write_inputs(dir: &Path) {
    std::fs::create_dir_all(dir.join("subj/mri")).expect("a folder");
    std::fs::create_dir_all(dir.join("subj/surf")).expect("a folder");
    let w = |name: &str, b: &[u8]| std::fs::write(dir.join(name), b).expect("written");
    let t1 = mgh(0, &|c, r, s| vec![t1_value(c, r, s) as u8]);
    let wm = mgh(0, &|c, r, s| vec![wm_value(c, r, s) as u8]);
    w("t1.mgh", &t1);
    w("wm.mgh", &wm);
    // the float T1: the byte values plus a quarter where the hash says so
    w(
        "t1f.mgh",
        &mgh(3, &|c, r, s| {
            let q = if hash(c, r, s, 5).is_multiple_of(3) {
                0.25f32
            } else {
                0.0
            };
            (t1_value(c, r, s) as f32 + q).to_be_bytes().to_vec()
        }),
    );
    w("zero.mgh", &mgh(0, &|_, _, _| vec![0u8]));
    w(
        "high.mgh",
        &mgh(3, &|c, r, s| {
            (20_000.0f32 + t1_value(c, r, s) as f32)
                .to_be_bytes()
                .to_vec()
        }),
    );
    // NaN voxels made from their bits: a quiet NaN in the gray shell's every 7th voxel
    w(
        "nan.mgh",
        &mgh(3, &|c, r, s| {
            if outside(c, r, s) == 1 && hash(c, r, s, 6).is_multiple_of(7) {
                0x7fc0_0001u32.to_be_bytes().to_vec()
            } else {
                (t1_value(c, r, s) as f32).to_be_bytes().to_vec()
            }
        }),
    );
    let (v, f) = boundary();
    let cube = triangle_file(&quarter(&v, false), &f);
    let bumpy = triangle_file(&quarter(&v, true), &f);
    w("lh.cube", &cube);
    w("rh.cube", &cube);
    w("cube.surf", &cube);
    w("lh.bumpy", &bumpy);
    w("rh.bumpy", &bumpy);
    w("subj/mri/brain.finalsurfs.mgz", &gzip_stored(&t1));
    w("subj/mri/wm.mgz", &gzip_stored(&wm));
    w("subj/surf/lh.orig", &bumpy);
    w("subj/surf/rh.orig", &cube);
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

/// A line with the folder of `missing.mgh` (the MGH reader names the file by its full path)
/// masked: `mghRead(<dir>/missing.mgh, ...`, whatever form the folder takes on the platform.
fn without_folder(l: &str) -> String {
    match (l.find("mghRead("), l.find("missing.mgh")) {
        (Some(a), Some(b)) if a + 8 <= b => format!("{}<dir>/{}", &l[..a + 8], &l[b..]),
        _ => l.to_owned(),
    }
}

/// The two streams as the golden hash takes them: standard output with the working folder after
/// `cd` and the `VmPeak` value masked, then standard error without larmorx's notices (the folder
/// of a missing volume masked: [`without_folder`]).
pub fn mask(out: &str, err: &str) -> String {
    let mut t = String::new();
    for l in out.split_inclusive('\n') {
        if l.starts_with("cd ") {
            t.push_str("cd <dir>\n");
        } else if let Some(p) = l.find(" VmPeak  ") {
            t.push_str(&l[..p]);
            t.push_str(" VmPeak  <kB>\n");
        } else {
            t.push_str(l);
        }
    }
    t.push_str("--\n");
    for l in err.split_inclusive('\n') {
        if !l.starts_with("larmorx: ") {
            t.push_str(&without_folder(l));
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
    let status = larmorx_freesurfer_cortex::mris_autodet_gwstats::main::run(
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
