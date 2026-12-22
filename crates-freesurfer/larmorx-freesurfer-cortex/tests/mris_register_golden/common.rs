// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mris_register`'s golden cases: a small subject made with plain arithmetic and square roots only
//! (the same bytes on every platform): an icosahedron divided twice (162 vertices) on the
//! sphere of 100 mm (`lh.sphere`), a bumpy ellipsoid of the same triangles (`lh.smoothwm`,
//! `lh.inflated`), curvature files from polynomials and a seeded congruential generator
//! (`lh.sulc`, `lh.inflated.H`), an annotation and a label of it, a second subject (`s2/`) and a
//! template map of 32 x 64 pixels and nine frames (`t.mgh`). The program run on them, and each
//! output's digest. Shared by the test `mris_register_golden` and the example
//! `fs_register_golden`, with which `validation/probes/fs-register/prog.py` runs the official
//! program on the same inputs.
#![allow(dead_code)]

use std::collections::HashMap;
use std::path::Path;

use larmorx_core::defects::UpstreamDefects;
use larmorx_freesurfer_core::run::{Environment, Settings};
use sha2::{Digest, Sha256};

/// One case: the arguments and the files it writes.
pub struct Case {
    pub args: Vec<String>,
    pub outputs: Vec<&'static str>,
}

fn case(args: &str, outputs: &[&'static str]) -> Case {
    Case {
        args: args.split_whitespace().map(str::to_owned).collect(),
        outputs: outputs.to_vec(),
    }
}

/// The environment of a case, beside FreeSurfer's own.
pub const ENV: [(&str, &str); 1] = [("OMP_NUM_THREADS", "1")];

/// The golden cases, small enough for a debug build: the sulcal depth alone at one width (FS-1581:
/// four in `reproduce`) with the rigid search, the first 16,384 averages and the removal of
/// negative faces; the smoothed white surface's computed curvature with the medians and a jacobian
/// file; the messages of a missing input and of an unknown option. (recon-all's own call is in the
/// recorded heads' replay and in [`extra_cases`].)
pub fn cases() -> Vec<Case> {
    vec![
        case(
            "-curv -nsurfaces 2 -sigma 2 -threads 1 -a 16 -n 1 lh.sphere t.mgh lh.r0",
            &["lh.r0"],
        ),
        case(
            "-nosulc -median -sigma 0.5 -a 4 -n 1 -jacobian lh.jac -remove_negative 0 lh.sphere t.mgh lh.r1",
            &["lh.r1", "lh.jac"],
        ),
        case("-curv lh.nosuch t.mgh lh.r2", &[]),
        case("-z lh.sphere t.mgh lh.r3", &[]),
    ]
}

/// More cases, compared by `prog.py --extra` only: one or two for every option ported.
pub fn extra_cases() -> Vec<Case> {
    let r: &[&'static str] = &["lh.r0"];
    let t = "-a 4 -n 2";
    let mut v: Vec<Case> = [
        "-curv",
        "-curv -a 1024 -n 25",
        "-nocurv",
        "-nosulc",
        "-norot",
        "-inflated -noinflated",
        "-inflated -a 1024 -n 1",
        "-sigma 1.5",
        "-sigma 2.05 -norot",
        "-min_degrees 1 -max_degrees 16 -nangles 6 -sigma 3 -sigma 1",
        "-median -trinarize 0.3",
        "-nonorm",
        "-nonmax",
        "-vnum 5 6",
        "-distances 4 3",
        "-annot aparc.annot",
        "-keep-label cortex.label",
        "-init",
        "-rotate 3 -5 7",
        "-reverse",
        "-min_degrees 2 -max_degrees 32 -nangles 4",
        "-dist 2 -parea 0.1 -nlarea 0.5 -corr 0.5 -area 0.3 -spring 0.1",
        "-multi_scale 2",
        "-nsurfaces 2",
        "-infname inflated -a 256",
        "-sulc sulc",
        "-curv2 inflated.H",
        "-lm",
        "-search",
        "-adaptive",
        "-m 0.5 -dt 0.3",
        "-adaptive -dt 0.2 -dt_inc 1.05 -dt_dec 0.8 -error_ratio 1.2",
        "-remove_negative 0",
        "-sreg lh.start",
        "-nbrs 2",
        "-tol 1e-2",
        "-e 5 -ocorr 2 -rusage x -overlay-dir y",
        "-canon sphere -o smoothwm",
        "-c sulc",
        "-c sulc -nonmax",
        "-s 0.5",
        "-p 2",
        "-n 0",
    ]
    .iter()
    .map(|o| case(&format!("{t} {o} lh.sphere t.mgh lh.r0"), r))
    .collect();
    for o in [
        "-1",
        "-1 -s 0.5",
        "-1 -nonmax",
        "-1 -curv0 sulc -surf2 inflated",
    ] {
        v.push(case(&format!("{t} {o} lh.sphere s2/lh.sphere lh.r0"), r));
    }
    for a in [
        "",
        "--help",
        "--version",
        "-u",
        "-vector",
        "-dist",
        "-c",
        "-tol x lh.sphere t.mgh lh.r0",
        "-n 1 lh.sphere t.mgh",
        "lh.sphere nosuch.mgh lh.r0",
        "-o nosuch lh.sphere t.mgh lh.r0",
        "-canon nosuch lh.sphere t.mgh lh.r0",
        "-sulc nosuch lh.sphere t.mgh lh.r0",
        "-1 lh.sphere s2/sphere lh.r0",
        "-1 lh.sphere s2/lh.nosuch lh.r0",
        "-keep-label nosuch.label lh.sphere t.mgh lh.r0",
        "-annot nosuch.annot lh.sphere t.mgh lh.r0",
        "-sreg lh.nosuch lh.sphere t.mgh lh.r0",
        "-sigma 1 -sigma 1 -sigma 1 -sigma 1 -sigma 1 -sigma 1 -sigma 1 -sigma 1 -sigma 1 -sigma 1 -sigma 1 x",
        "-n 0 lh.sphere t.mgh nosuch/lh.r0",
    ] {
        v.push(case(a, r));
    }
    v
}

struct Lcg(u64);

impl Lcg {
    /// A value of -1 to 1 in steps of 1/64.
    fn next(&mut self) -> f64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ((self.0 >> 33) % 129) as f64 / 64.0 - 1.0
    }
}

/// The icosahedron divided twice: its unit vectors and its triangles, wound outwards.
pub fn icosahedron() -> (Vec<[f64; 3]>, Vec<[i32; 3]>) {
    let unit = |p: [f64; 3]| {
        let n = (p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt();
        p.map(|c| c / n)
    };
    let g = (1.0 + 5.0f64.sqrt()) / 2.0;
    let mut v: Vec<[f64; 3]> = [
        [-1.0, g, 0.0],
        [1.0, g, 0.0],
        [-1.0, -g, 0.0],
        [1.0, -g, 0.0],
        [0.0, -1.0, g],
        [0.0, 1.0, g],
        [0.0, -1.0, -g],
        [0.0, 1.0, -g],
        [g, 0.0, -1.0],
        [g, 0.0, 1.0],
        [-g, 0.0, -1.0],
        [-g, 0.0, 1.0],
    ]
    .map(unit)
    .to_vec();
    let mut f: Vec<[i32; 3]> = [
        [0, 11, 5],
        [0, 5, 1],
        [0, 1, 7],
        [0, 7, 10],
        [0, 10, 11],
        [1, 5, 9],
        [5, 11, 4],
        [11, 10, 2],
        [10, 7, 6],
        [7, 1, 8],
        [3, 9, 4],
        [3, 4, 2],
        [3, 2, 6],
        [3, 6, 8],
        [3, 8, 9],
        [4, 9, 5],
        [2, 4, 11],
        [6, 2, 10],
        [8, 6, 7],
        [9, 8, 1],
    ]
    .to_vec();
    for _ in 0..2 {
        let mut mid: HashMap<(i32, i32), i32> = HashMap::new();
        let mut half = |a: i32, b: i32| {
            *mid.entry((a.min(b), a.max(b))).or_insert_with(|| {
                let (p, q) = (v[a as usize], v[b as usize]);
                v.push(unit([p[0] + q[0], p[1] + q[1], p[2] + q[2]]));
                v.len() as i32 - 1
            })
        };
        f = f
            .iter()
            .flat_map(|&[a, b, c]| {
                let (ab, bc, ca) = (half(a, b), half(b, c), half(c, a));
                [[a, ab, ca], [b, bc, ab], [c, ca, bc], [ab, bc, ca]]
            })
            .collect();
    }
    (v, f)
}

/// A triangle file (big-endian) of the positions and the triangles.
fn triangle_file(p: &[[f32; 3]], f: &[[i32; 3]]) -> Vec<u8> {
    let mut b = vec![0xff, 0xff, 0xfe];
    b.extend_from_slice(b"created by golden on Tue Dec 22 10:00:00 2026\n\n");
    b.extend_from_slice(&(p.len() as i32).to_be_bytes());
    b.extend_from_slice(&(f.len() as i32).to_be_bytes());
    b.extend(p.iter().flatten().flat_map(|x| x.to_be_bytes()));
    b.extend(f.iter().flatten().flat_map(|x| x.to_be_bytes()));
    b
}

/// A curvature file (FreeSurfer's binary form: one value per vertex).
fn curv_file(c: &[f32], nfaces: usize) -> Vec<u8> {
    let mut b = vec![0xff, 0xff, 0xff];
    for n in [c.len() as i32, nfaces as i32, 1] {
        b.extend_from_slice(&n.to_be_bytes());
    }
    b.extend(c.iter().flat_map(|x| x.to_be_bytes()));
    b
}

/// An annotation: the vertices below z = -0.8 `Medial_wall`, the rest one of two areas, with its
/// colour table (version 2).
fn annot_file(v: &[[f64; 3]]) -> Vec<u8> {
    let entries: [(&[u8], [i32; 3]); 4] = [
        (b"unknown", [25, 5, 25]),
        (b"front", [100, 25, 0]),
        (b"back", [125, 100, 160]),
        (b"Medial_wall", [200, 200, 200]),
    ];
    let mut b = Vec::new();
    let int = |b: &mut Vec<u8>, n: i32| b.extend_from_slice(&n.to_be_bytes());
    int(&mut b, v.len() as i32);
    for (vno, p) in v.iter().enumerate() {
        let k = if p[2] < -0.8 {
            3
        } else if p[1] > 0.0 {
            1
        } else {
            2
        };
        let c = entries[k].1;
        int(&mut b, vno as i32);
        int(&mut b, c[0] + (c[1] << 8) + (c[2] << 16));
    }
    int(&mut b, 1); // TAG_OLD_COLORTABLE
    int(&mut b, -2);
    int(&mut b, entries.len() as i32);
    int(&mut b, 5);
    b.extend_from_slice(b"ctab\0");
    int(&mut b, entries.len() as i32);
    for (k, (name, c)) in entries.iter().enumerate() {
        int(&mut b, k as i32);
        int(&mut b, name.len() as i32 + 1);
        b.extend_from_slice(name);
        b.push(0);
        for x in c {
            int(&mut b, *x);
        }
        int(&mut b, 0);
    }
    b
}

/// The template: 32 columns (from pole to pole), 64 rows (around), nine frames of `float` (for
/// each of three surfaces a mean, a variance and a count of 20) as an MGH volume: the means
/// bilinear between random values on a grid of 8 pixels, the variances from 0 (where the mean's
/// grid value is low) to about 1.
fn template_file(seed: u64) -> Vec<u8> {
    let (w, h, d) = (32usize, 64usize, 9usize);
    let mut b = Vec::new();
    for n in [1i32, w as i32, h as i32, d as i32, 1, 3, 0] {
        b.extend_from_slice(&n.to_be_bytes());
    }
    b.extend_from_slice(&1i16.to_be_bytes());
    for f in [
        1.0f32, 1.0, 1.0, -1.0, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0,
    ] {
        b.extend_from_slice(&f.to_be_bytes());
    }
    b.resize(284, 0);
    let mut rng = Lcg(seed);
    for frame in 0..d {
        let grid: Vec<f64> = (0..(w / 8 + 1) * (h / 8)).map(|_| rng.next()).collect();
        for y in 0..h {
            for x in 0..w {
                let (gx, gy) = (x / 8, y / 8);
                let (fx, fy) = ((x % 8) as f64 / 8.0, (y % 8) as f64 / 8.0);
                let at = |i: usize, j: usize| grid[(j % (h / 8)) * (w / 8 + 1) + i];
                let val = (1.0 - fx) * (1.0 - fy) * at(gx, gy)
                    + fx * (1.0 - fy) * at(gx + 1, gy)
                    + (1.0 - fx) * fy * at(gx, gy + 1)
                    + fx * fy * at(gx + 1, gy + 1);
                let val = match frame % 3 {
                    0 => 2.0 * val,
                    1 => (val + 0.75).max(0.0),
                    _ => 20.0,
                };
                b.extend_from_slice(&(val as f32).to_be_bytes());
            }
        }
    }
    b
}

/// Writes one subject's surfaces and curvatures into `dir`.
fn write_subject(dir: &Path, seed: u64) {
    let (v, f) = icosahedron();
    let mut rng = Lcg(seed);
    let write = |name: &str, b: Vec<u8>| std::fs::write(dir.join(name), b).expect("an input");
    let moved: Vec<[f32; 3]> = v
        .iter()
        .map(|p| {
            let q = p.map(|c| c + rng.next() / 64.0);
            let n = (q[0] * q[0] + q[1] * q[1] + q[2] * q[2]).sqrt();
            q.map(|c| (100.0 * c / n) as f32)
        })
        .collect();
    write("lh.sphere", triangle_file(&moved, &f));
    let turned: Vec<[f32; 3]> = moved.iter().map(|&[x, y, z]| [y, -x, z]).collect();
    write("lh.start", triangle_file(&turned, &f));
    let bump = |p: &[f64; 3]| {
        let [x, y, z] = *p;
        1.0 + 0.2 * (3.0 * x * y - y * z + x * x * z) + 0.1 * (2.0 * z * z - 1.0) * x
    };
    let white: Vec<[f32; 3]> = v
        .iter()
        .map(|p| {
            let s = bump(p) * (1.0 + rng.next() / 100.0);
            [
                (30.0 * s * p[0]) as f32,
                (60.0 * s * p[1]) as f32,
                (40.0 * s * p[2]) as f32,
            ]
        })
        .collect();
    write("lh.smoothwm", triangle_file(&white, &f));
    let inflated: Vec<[f32; 3]> = v
        .iter()
        .map(|p| {
            [
                (45.0 * p[0]) as f32,
                (70.0 * p[1] * (1.0 + 0.1 * p[1] * p[1])) as f32,
                (50.0 * p[2]) as f32,
            ]
        })
        .collect();
    write("lh.inflated", triangle_file(&inflated, &f));
    let sulc: Vec<f32> = v
        .iter()
        .map(|p| (5.0 * (bump(p) - 1.0) * 5.0 + rng.next()) as f32)
        .collect();
    write("lh.sulc", curv_file(&sulc, f.len()));
    let h: Vec<f32> = v
        .iter()
        .map(|p| (0.02 * p[1] * p[1] - 0.05 * p[0] * p[2] + rng.next() / 200.0) as f32)
        .collect();
    write("lh.inflated.H", curv_file(&h, f.len()));
}

/// Writes the inputs into `dir`.
pub fn write_inputs(dir: &Path) {
    std::fs::create_dir_all(dir.join("s2")).expect("a folder");
    write_subject(dir, 1234);
    write_subject(&dir.join("s2"), 99);
    std::fs::write(dir.join("t.mgh"), template_file(7)).expect("an input");
    let v = icosahedron().0;
    std::fs::write(dir.join("aparc.annot"), annot_file(&v)).expect("an input");
    let kept: Vec<usize> = (0..v.len()).filter(|&k| v[k][2] > -0.7).collect();
    let mut t = format!("#!ascii label  , from subject golden\n{}\n", kept.len());
    for k in kept {
        t.push_str(&format!("{k}  0.000  0.000  0.000 0.0000000000\n"));
    }
    std::fs::write(dir.join("cortex.label"), t).expect("an input");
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

/// `s` with the text between `before` and `after` on the lines that start with `start` as `X`.
fn blank(line: &str, before: &str, after: &str) -> Option<String> {
    let a = line.find(before)? + before.len();
    let b = a + line[a..].find(after)?;
    Some(format!("{}X{}", &line[..a], &line[b..]))
}

/// The run's text: standard output, `--`, standard error without the port's notices; the values
/// that change from run to run (the folder, the times, the peak memory) as `X`; line ends read as
/// Python's text streams read them.
pub fn mask(out: &str, err: &str) -> String {
    let lines = |s: &str| s.replace("\r\n", "\n").replace('\r', "\n");
    let (out, err) = (lines(out), lines(err));
    let mut t = String::new();
    for l in out.split_inclusive('\n') {
        let masked = if l.starts_with("cwd ") {
            blank(l, "cwd ", "\n")
        } else if l.starts_with("registration took ") {
            blank(l, "took ", " hours")
        } else if l.starts_with("FSRUNTIME@ ") {
            blank(l, "mris_register ", " hours")
        } else if l.starts_with("#VMPC# ") {
            blank(l, "VmPeak ", "\n")
        } else if l.contains("negative triangles  VmPeak ") {
            blank(l, "VmPeak ", "\n")
        } else if l.contains("elapsed since starting=") {
            blank(l, "starting=", " min")
        } else if l.starts_with("MRISrigidBodyAlignGlobal() done ") {
            blank(l, "done ", " min")
        } else {
            None
        };
        t.push_str(masked.as_deref().unwrap_or(l));
    }
    t.push_str("--\n");
    for l in err.split_inclusive('\n') {
        if !l.starts_with("larmorx: ") {
            t.push_str(l);
        }
    }
    t
}

/// Runs one case in `dir` (its inputs written there first) with `mode` on `threads` threads
/// (`-threads`' value in the arguments replaced): the text hashed.
pub fn run_case(dir: &Path, c: &Case, mode: UpstreamDefects, threads: Option<usize>) -> String {
    write_inputs(dir);
    for o in &c.outputs {
        let _ = std::fs::remove_file(dir.join(o));
    }
    let args: Vec<String> = match threads {
        None => c.args.clone(),
        Some(n) => {
            let mut a: Vec<String> = c.args.clone();
            if let Some(k) = a.iter().position(|x| x == "-threads") {
                a.drain(k..k + 2);
            }
            let _ = n;
            a
        }
    };
    let settings = Settings {
        threads: threads.unwrap_or(1),
        mode,
        env: Environment::from_pairs(ENV),
        dir: Some(dir.to_path_buf()),
    };
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let status =
        larmorx_freesurfer_cortex::mris_register::main::run(&args, &settings, &mut out, &mut err);
    let mut text = mask(
        &String::from_utf8_lossy(&out),
        &String::from_utf8_lossy(&err),
    );
    if threads.is_some() {
        text = text
            .lines()
            .filter(|l| !l.starts_with("FSRUNTIME@ "))
            .fold(String::new(), |t, l| t + l + "\n");
    }
    let mut t = format!("{status}\n{}\n", text.trim_end_matches('\n'));
    for o in &c.outputs {
        t.push_str(&format!("{o} {}\n", digest(&dir.join(o))));
    }
    t
}

/// The SHA-256 of every golden case's [`run_case`].
pub fn cases_digest(dir: &Path, mode: UpstreamDefects, threads: Option<usize>) -> String {
    let mut h = Sha256::new();
    for (k, c) in cases().iter().enumerate() {
        h.update(format!("case {k} {}", run_case(dir, c, mode, threads)));
    }
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}
