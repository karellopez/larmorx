// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The golden cases of `mris_ca_label`: a subject of 578 vertices (a subdivided octahedron with whole
//! coordinates, pushed in and out by whole numbers), its sphere turned by a 3-4-5 angle, a sulcal
//! depth, an aseg of 24^3 voxels, a cortex label, an annotation; two atlases (one input and two, the
//! priors on 258 nodes, the likelihoods on 66) and a `FREESURFER_HOME` of its own with the two
//! octahedra as its icosahedra. Everything is written here with whole numbers. Each case's status,
//! streams and files. Shared by the test `mris_ca_label_golden` and the example
//! `fs_ca_label_golden`, with which `validation/probes/fs-ca-label/golden.py` runs FreeSurfer's
//! program on the same inputs.
#![allow(dead_code)]

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::Path;

use larmorx_core::defects::UpstreamDefects;
use larmorx_freesurfer_core::run::{Environment, Settings};
use larmorx_freesurfer_cortex::mris_ca_label::main as program;
use sha2::{Digest, Sha256};

/// The cases: the arguments.
pub const CASES: &[&[&str]] = &[
    // recon-all's call, with the snapshots and the probabilities
    &[
        "-l",
        "s/label/lh.cortex.label",
        "-aseg",
        "s/mri/aseg.mgh",
        "-seed",
        "1234",
        "-w",
        "3",
        "snap",
        "-p",
        "p.mgh",
        "s",
        "lh",
        "lh.sphere.reg",
        "a1.gcs",
        "s/label/out.annot",
    ],
    // two inputs, vertex 0 told step by step, other settings
    &[
        "-seed",
        "77",
        "-v",
        "0",
        "-minarea",
        "0.4",
        "-f",
        "3",
        "-l",
        "s/label/lh.cortex.label",
        "-aseg",
        "s/mri/aseg.mgh",
        "s",
        "lh",
        "lh.sphere.reg",
        "a2.gcs",
        "s/label/out.annot",
    ],
    &[
        "-seed",
        "5",
        "-novar",
        "-nbrs",
        "1",
        "s",
        "lh",
        "lh.sphere.reg",
        "a2.gcs",
        "s/label/out.annot",
    ],
    // an annotation read and relabelled
    &[
        "-seed",
        "9",
        "-r",
        "given.annot",
        "-long",
        "s",
        "lh",
        "lh.sphere.reg",
        "a1.gcs",
        "s/label/out.annot",
    ],
    // the most likely labels of an icosahedron (FS-1681)
    &["-ml-annot", "../../a1.gcs", "3", "./s/label/out.annot"],
    // an option without its value (FS-1689), an unknown one, a file that is not there
    &["-orig"],
    &["-zz"],
    &[
        "-seed",
        "1",
        "s",
        "lh",
        "lh.sphere.reg",
        "nosuch.gcs",
        "s/label/out.annot",
    ],
]; // fmt: skip

/// The files a case can leave.
const OUTPUTS: [&str; 7] = [
    "s/label/out.annot",
    "s/label/lh.snap000.annot",
    "s/label/lh.snap003.annot",
    "s/label/lh.snap006.annot",
    "s/label/lh.snap009.annot",
    "s/label/lh.snap_post.annot",
    "p.mgh",
];

const NAMES: [&str; 8] = [
    "unknown",
    "corpuscallosum",
    "red",
    "green",
    "blue",
    "olive",
    "pink",
    "teal",
];
const COLOURS: [[i32; 3]; 8] = [
    [25, 5, 25],
    [120, 70, 50],
    [200, 20, 20],
    [20, 200, 20],
    [20, 20, 200],
    [110, 120, 30],
    [220, 130, 150],
    [20, 120, 130],
]; // fmt: skip

fn annotation(i: usize) -> i32 {
    let [r, g, b] = COLOURS[i];
    r + (g << 8) + (b << 16)
}

/// A sequence of whole numbers (a linear congruential generator).
struct Draws(u64);

impl Draws {
    fn below(&mut self, n: u64) -> i32 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        ((self.0 >> 33) % n) as i32
    }
}

/// The octahedron |x| + |y| + |z| = n: its lattice points and its triangles, turned outwards.
pub fn octahedron(n: i32) -> (Vec<[i32; 3]>, Vec<[i32; 3]>) {
    let mut index: BTreeMap<[i32; 3], i32> = BTreeMap::new();
    let mut points = Vec::new();
    let mut faces = Vec::new();
    for s in 0..8 {
        let sign = [1 - 2 * (s & 1), 1 - (s & 2), 1 - ((s & 4) >> 1)];
        let mut at = |a: i32, b: i32| {
            let p = [sign[0] * a, sign[1] * b, sign[2] * (n - a - b)];
            *index.entry(p).or_insert_with(|| {
                points.push(p);
                points.len() as i32 - 1
            })
        };
        let out = sign[0] * sign[1] * sign[2] > 0;
        let mut face = |f: [i32; 3]| faces.push(if out { f } else { [f[0], f[2], f[1]] });
        for a in 0..n {
            for b in 0..n - a {
                face([at(a, b), at(a + 1, b), at(a, b + 1)]);
                if a + b + 1 < n {
                    face([at(a + 1, b), at(a + 1, b + 1), at(a, b + 1)]);
                }
            }
        }
    }
    (points, faces)
}

fn be(out: &mut Vec<u8>, v: &[i32]) {
    for x in v {
        out.extend_from_slice(&x.to_be_bytes());
    }
}

/// A triangle surface file.
fn surface(points: &[[f32; 3]], faces: &[[i32; 3]]) -> Vec<u8> {
    let mut b = vec![0xff, 0xff, 0xfe];
    b.extend_from_slice(b"created by golden\n\n");
    be(&mut b, &[points.len() as i32, faces.len() as i32]);
    for x in points.iter().flatten() {
        b.extend_from_slice(&x.to_be_bytes());
    }
    for f in faces {
        be(&mut b, f);
    }
    b
}

/// The number `v` millionths as FreeSurfer's matrix writer prints it (`%+f`).
fn millionths(v: i32) -> String {
    let sign = if v < 0 { '-' } else { '+' };
    let a = v.unsigned_abs();
    format!("{sign}{}.{:06}", a / 1_000_000, a % 1_000_000)
}

fn matrix(rows: usize, cols: usize, v: &[i32]) -> Vec<u8> {
    let mut t = format!("1 {rows} {cols}\n");
    for r in 0..rows {
        for c in 0..cols {
            let _ = write!(t, "{}  ", millionths(v[r * cols + c]));
        }
        t.push('\n');
    }
    t.into_bytes()
}

/// The labels nearest to a lattice point of the octahedron of size `n`, among one centre per label.
fn near(p: [i32; 3], n: i32, k: usize) -> Vec<usize> {
    const CENTRES: [[i32; 3]; 8] = [
        [-9, 1, 2],
        [-7, -3, 2],
        [5, 5, 2],
        [4, -6, 2],
        [1, 2, 9],
        [2, 3, -7],
        [-2, 8, -2],
        [-1, -5, -6],
    ];
    let mut order: Vec<(i32, usize)> = (0..8)
        .map(|i| {
            let d = (0..3).map(|a| {
                let x = 12 * p[a] - n * CENTRES[i][a];
                x * x
            });
            (d.sum(), i)
        })
        .collect();
    order.sort_unstable();
    order[..k].iter().map(|&(_, i)| i).collect()
}

/// An atlas of `ninputs` inputs, `GCSAwrite`'s format.
fn atlas(ninputs: usize, seed: u64) -> Vec<u8> {
    let mut d = Draws(seed);
    let mut b = Vec::new();
    be(&mut b, &[0xabab_cdcd_u32 as i32, ninputs as i32, 2, 3]);
    for name in &["mean_curvature\0", "sulc\0"][..ninputs] {
        be(&mut b, &[i32::from(*name == "sulc\0"), name.len() as i32]);
        b.extend_from_slice(name.as_bytes());
        be(
            &mut b,
            &[
                if *name == "sulc\0" { 0 } else { 2 },
                i32::from(*name == "sulc\0"),
            ],
        );
    }
    for (k, &p) in octahedron(4).0.iter().enumerate() {
        // every ninth node lacks the likelihood of its nearest label
        let labels = near(p, 4, 4);
        let labels = &labels[usize::from(k % 9 == 4)..];
        be(&mut b, &[labels.len() as i32, 40]);
        for &l in labels {
            let n = if d.below(5) == 0 {
                d.below(4)
            } else {
                20 + d.below(70)
            };
            be(&mut b, &[annotation(l), n]);
            let mean: Vec<i32> = (0..ninputs)
                .map(|_| d.below(300_000) - 150_000 + 12_000 * l as i32)
                .collect();
            b.extend(matrix(ninputs, 1, &mean));
            let v = 10_000 + d.below(60_000);
            let w = 10_000 + d.below(200_000);
            let c = d.below(8_000) - 4_000;
            let cov = match (ninputs, k % 13) {
                (1, 5) => vec![0],
                (1, _) => vec![v],
                (_, 5) => vec![40_000; 4],
                _ => vec![v, c, c, w],
            };
            b.extend(matrix(ninputs, ninputs, &cov));
        }
    }
    for (k, &p) in octahedron(8).0.iter().enumerate() {
        let labels = near(p, 8, 1 + k % 4);
        be(&mut b, &[labels.len() as i32, 40]);
        for (j, &l) in labels.iter().enumerate() {
            be(&mut b, &[annotation(l)]);
            b.extend_from_slice(&(1.0f32 / (2 + j) as f32).to_be_bytes());
            for direction in 0..4 {
                let about = near(p, 8, if direction % 2 == 0 { 4 } else { 0 });
                be(&mut b, &[6 * about.len() as i32, about.len() as i32]);
                for &x in &about {
                    be(&mut b, &[annotation(x)]);
                    // (a prior of 0 now and then)
                    let q = (d.below(12) * 8) as f32 / 128.0;
                    b.extend_from_slice(&q.to_be_bytes());
                }
            }
        }
    }
    let text = |b: &mut Vec<u8>, s: &str| {
        be(b, &[s.len() as i32 + 1]);
        b.extend_from_slice(s.as_bytes());
        b.push(0);
    };
    be(&mut b, &[1, -2, 8]);
    text(&mut b, "golden.ctab");
    be(&mut b, &[8]);
    for (k, name) in NAMES.iter().enumerate() {
        be(&mut b, &[k as i32]);
        text(&mut b, name);
        be(&mut b, &COLOURS[k]);
        be(&mut b, &[0]);
    }
    b
}

/// Writes the inputs into `dir`.
pub fn write_inputs(dir: &Path) {
    for d in ["s/surf", "s/label", "s/mri", "home/lib/bem", "home/average"] {
        std::fs::create_dir_all(dir.join(d)).expect("a folder");
    }
    let put = |p: &str, b: &[u8]| std::fs::write(dir.join(p), b).expect("an input");
    for (name, n) in [("ic2.tri", 4), ("ic3.tri", 8)] {
        let (points, faces) = octahedron(n);
        let mut t = format!("{}\n", points.len());
        for (k, p) in points.iter().enumerate() {
            let _ = writeln!(t, "{} {} {} {}", k + 1, p[0], p[1], p[2]);
        }
        let _ = writeln!(t, "{}", faces.len());
        for (k, f) in faces.iter().enumerate() {
            let _ = writeln!(t, "{} {} {} {}", k + 1, f[0] + 1, f[1] + 1, f[2] + 1);
        }
        put(&format!("home/lib/bem/{name}"), t.as_bytes());
    }
    let mut names = String::new();
    for (k, name) in NAMES.iter().enumerate() {
        let [r, g, b] = COLOURS[k];
        let _ = writeln!(names, "{k} {name} {r} {g} {b} 0");
    }
    put("home/Simple_surface_labels2009.txt", names.as_bytes());
    let (points, faces) = octahedron(12);
    let mut d = Draws(2026);
    let white: Vec<[f32; 3]> = points
        .iter()
        .map(|p| {
            let s = 24 + (p[0] * p[1] + 2 * p[2]).rem_euclid(7) + d.below(3);
            p.map(|x| (x * s) as f32 / 8.0)
        })
        .collect();
    put("s/surf/lh.smoothwm", &surface(&white, &faces));
    let turned: Vec<[f32; 3]> = points
        .iter()
        .map(|p| {
            [
                (96 * p[0] - 28 * p[1]) as f32,
                (28 * p[0] + 96 * p[1]) as f32,
                (100 * p[2]) as f32,
            ]
        })
        .collect();
    put("s/surf/lh.sphere.reg", &surface(&turned, &faces));
    let n = points.len() as i32;
    let mut sulc = vec![0xff, 0xff, 0xff];
    be(&mut sulc, &[n, faces.len() as i32, 1]);
    for p in &points {
        let v = (p[0] * p[2] + 3 * p[1]).rem_euclid(17) - 8;
        sulc.extend_from_slice(&(v as f32 / 8.0).to_be_bytes());
    }
    put("s/surf/lh.sulc", &sulc);
    // an MGH volume of bytes: 24^3 voxels of 4 mm, its centre at the origin
    let mut v = Vec::new();
    be(&mut v, &[1, 24, 24, 24, 1, 0, 0]);
    v.extend_from_slice(&1i16.to_be_bytes());
    for x in [
        4.0f32, 4.0, 4.0, -1.0, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0,
    ] {
        v.extend_from_slice(&x.to_be_bytes());
    }
    v.resize(284, 0);
    for k in 0..24 {
        for j in 0..24 {
            for i in 0..24 {
                v.push(match (i, j, k) {
                    (12..=16, 8..=13, 9..=14) => 253, // the corpus callosum
                    (17..=20, 6..=16, 6..=16) => 4,   // a ventricle
                    (0..=6, 14..=20, 4..=12) => 10,   // the thalamus
                    (4..=10, 2..=8, 14..=20) => 50,   // a caudate
                    _ => 0,
                });
            }
        }
    }
    put("s/mri/aseg.mgh", &v);
    let inside: Vec<usize> = (0..points.len()).filter(|&i| points[i][0] > -8).collect();
    let mut label = format!(
        "#!ascii label  , from subject s vox2ras=TkReg\n{}\n",
        inside.len()
    );
    for &i in &inside {
        let _ = writeln!(
            label,
            "{i} {} {} {} 0",
            points[i][0], points[i][1], points[i][2]
        );
    }
    put("s/label/lh.cortex.label", label.as_bytes());
    let mut given = Vec::new();
    be(&mut given, &[n]);
    for (i, &p) in points.iter().enumerate() {
        let l = if i % 11 == 3 { 5 } else { near(p, 12, 1)[0] };
        be(&mut given, &[i as i32, annotation(l)]);
    }
    put("s/label/lh.given.annot", &given);
    put("a1.gcs", &atlas(1, 11));
    put("a2.gcs", &atlas(2, 12));
}

/// The two streams and the files of a case as the golden hash takes them: larmorx's notices, the
/// NUL bytes of FreeSurfer's messages, the seconds and the folder's name left out.
pub fn text_of(dir: &Path, status: i32, out: &str, err: &str) -> String {
    let mut t = format!("status {status}\n{out}--\n");
    for l in err
        .split_inclusive('\n')
        .filter(|l| !l.starts_with("larmorx: "))
    {
        t.push_str(l);
    }
    for f in OUTPUTS {
        if let Ok(b) = std::fs::read(dir.join(f)) {
            // (an MGH volume's tags hold the command line and the time)
            let n = if f.ends_with(".mgh") {
                (284 + 578 * 3 * 4).min(b.len())
            } else {
                b.len()
            };
            let h: String = Sha256::digest(&b[..n])
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect();
            let _ = writeln!(t, "{f}: {} bytes, {h}", n);
            std::fs::remove_file(dir.join(f)).expect("an output");
        }
    }
    let t = t
        .replace('\0', "")
        .replace(&format!("{}", dir.display()), "@DIR@");
    let mut s = String::new();
    for l in t.split_inclusive('\n') {
        s.push_str(if l.starts_with("classification took ") {
            "classification took T\n"
        } else {
            l
        });
    }
    s
}

/// The environment of a case: the folder's own `FREESURFER_HOME`, the subjects in it.
pub fn environment(dir: &Path) -> [(String, String); 2] {
    [
        (
            "FREESURFER_HOME".to_owned(),
            format!("{}/home", dir.display()),
        ),
        ("SUBJECTS_DIR".to_owned(), ".".to_owned()),
    ]
}

/// Runs case `k` in `dir` (which holds the inputs) with `mode`: its golden text.
pub fn run_case(dir: &Path, k: usize, mode: UpstreamDefects, threads: usize) -> String {
    let args: Vec<String> = CASES[k].iter().map(|a| (*a).to_owned()).collect();
    run_args(dir, &args, mode, threads)
}

/// Runs the program with `args` in `dir` with `mode`: its golden text.
pub fn run_args(dir: &Path, args: &[String], mode: UpstreamDefects, threads: usize) -> String {
    let settings = Settings {
        threads,
        mode,
        env: Environment::from_pairs(environment(dir)),
        dir: Some(dir.to_path_buf()),
    };
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let status = program::run(args, &settings, &mut out, &mut err);
    text_of(
        dir,
        i32::from(status),
        &String::from_utf8_lossy(&out),
        &String::from_utf8_lossy(&err),
    )
}

/// Every case's golden text.
pub fn cases_text(dir: &Path, mode: UpstreamDefects, threads: usize) -> String {
    (0..CASES.len())
        .map(|k| format!("case {k}\n{}\n", run_case(dir, k, mode, threads)))
        .collect()
}
