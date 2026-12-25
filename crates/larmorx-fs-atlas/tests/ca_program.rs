// SPDX-License-Identifier: Apache-2.0
//! `mri_ca_label` on a tiny synthetic head (golden-style): a 48^3 volume, a small atlas with the labels
//! beside each class (prior grid 24^3, node grid 12^3) and a morph, made by whole numbers and plain
//! arithmetic; the SHA-256 of the labels, of the label intensities and of the standard output without
//! its time lines, recorded on Linux x64 and checked on every platform; the same bytes at 1, 2, 3 and
//! 8 threads (rule 5) and in every copy the processor has.

use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use larmorx_core::defects::UpstreamDefects;
use larmorx_core::wide;
use larmorx_fs_atlas::ca::{Options, run};
use larmorx_fs_atlas::mgh::Place;
use larmorx_fs_core::Environment;
use sha2::{Digest, Sha256};

const N: i64 = 48;
/// A label's mean and variance in the atlas.
const CLASSES: [(i32, f32, f32); 14] = [
    (0, 6.0, 30.0),
    (2, 107.0, 40.0),
    (41, 106.0, 42.0),
    (3, 64.0, 70.0),
    (42, 65.0, 66.0),
    (4, 24.0, 60.0),
    (43, 25.0, 55.0),
    (17, 72.0, 45.0),
    (53, 73.0, 40.0),
    (18, 69.0, 38.0),
    (54, 70.0, 36.0),
    (12, 88.0, 35.0),
    (51, 87.0, 33.0),
    (77, 78.0, 60.0),
];

fn put_i32(b: &mut Vec<u8>, v: i32) {
    b.extend_from_slice(&v.to_be_bytes());
}
fn put_f32(b: &mut Vec<u8>, v: f32) {
    b.extend_from_slice(&v.to_be_bytes());
}

/// Whole numbers from a seed.
struct Draw(u32);
impl Draw {
    fn below(&mut self, n: u32) -> i32 {
        self.0 = self.0.wrapping_mul(1_103_515_245).wrapping_add(12345);
        ((self.0 >> 16) % n) as i32
    }
}

/// The label at a point given in tenths of a voxel (whole numbers only): shells of an ellipsoid and
/// the structures inside.
fn label(p: [i64; 3]) -> i32 {
    let q = p.map(|v| v - 240);
    let left = q[0] > 0;
    let side = |a, b| if left { a } else { b };
    let ball = |c: [i64; 3], r: [i64; 3]| {
        let d = [q[0].abs() - c[0], q[1] - c[1], q[2] - c[2]];
        (0..3)
            .map(|a| d[a] * d[a] * 10_000 / (r[a] * r[a]))
            .sum::<i64>()
            < 10_000
    };
    if ball([95, 70, 40], [30, 26, 26]) {
        side(18, 54)
    } else if ball([95, 72, -30], [36, 24, 56]) {
        side(17, 53)
    } else if ball([40, -50, 0], [30, 30, 80]) {
        side(4, 43)
    } else if ball([110, -5, 30], [22, 40, 52]) {
        side(12, 51)
    } else if ball([0, 0, 0], [150, 135, 150]) {
        side(2, 41)
    } else if ball([0, 0, 0], [200, 180, 195]) {
        side(3, 42)
    } else {
        0
    }
}

/// The six heads the atlas counts, each a little apart: their labels, x fastest.
fn training() -> Vec<Vec<i32>> {
    let mut draw = Draw(77);
    (0..6)
        .map(|_| {
            let by = [0; 3].map(|_| i64::from(draw.below(21)) - 10);
            (0..N * N * N)
                .map(|i| {
                    let l = label([
                        i % N * 10 + by[0],
                        i / N % N * 10 + by[1],
                        i / N / N * 10 + by[2],
                    ]);
                    match (l, draw.below(90)) {
                        (2 | 41, 0) => 77,
                        _ => l,
                    }
                })
                .collect()
        })
        .collect()
}

/// How an atlas's classes are written: its inputs, the file's flags, and the means and covariances of a class from one
/// mean and one variance.
type Classes = (i32, i32, fn(f32, f32) -> Vec<f32>);

/// A small atlas file (version 5.0) with the labels beside each class.
fn atlas_bytes() -> Vec<u8> {
    atlas_bytes_of((1, 0, |m, v| vec![m, v]))
}

fn atlas_bytes_of((inputs, flags, numbers): Classes) -> Vec<u8> {
    let heads = training();
    let at = |h: &[i32], p: [i64; 3]| {
        let p = p.map(|v| v.clamp(0, N - 1));
        h[(p[0] + N * (p[1] + N * p[2])) as usize]
    };
    let mut b = Vec::new();
    for v in [5.0, 2.0, 4.0] {
        put_f32(&mut b, v);
    }
    for v in [24, 24, 24, 12, 12, 12, inputs, flags] {
        put_i32(&mut b, v);
    }
    let cube = |o: [i64; 3], n: i64| {
        (0..n * n * n).map(move |k| [o[0] + k % n, o[1] + k / n % n, o[2] + k / n / n])
    };
    let sides = [
        [1, 0, 0],
        [-1, 0, 0],
        [0, 1, 0],
        [0, -1, 0],
        [0, 0, 1],
        [0, 0, -1],
    ];
    for i in 0..12i64 * 12 * 12 {
        let node = [i / 144, i / 12 % 12, i % 12];
        let mut seen: BTreeMap<i32, (i32, [BTreeMap<i32, i32>; 6])> = BTreeMap::new();
        for h in &heads {
            for p in cube(node.map(|v| 4 * v), 4) {
                let of = seen.entry(at(h, p)).or_default();
                of.0 += 1;
                for (of, s) in of.1.iter_mut().zip(sides) {
                    let q = [0, 1, 2].map(|a| p[a] + s[a]);
                    *of.entry(at(h, q)).or_default() += 1;
                }
            }
        }
        put_i32(&mut b, seen.len() as i32);
        put_i32(&mut b, 6 * 64);
        let [x, y, z] = node.map(|v| v as i32);
        for (l, (n, beside)) in seen {
            let (_, m, v) = CLASSES.into_iter().find(|c| c.0 == l).unwrap();
            put_i32(&mut b, l);
            let m = m + ((x + 2 * y + 3 * z + l) % 5) as f32 / 2.0;
            for v in numbers(m, v + ((x + y * z) % 7) as f32) {
                put_f32(&mut b, v);
            }
            for side in beside {
                put_i32(&mut b, side.len() as i32);
                for (l, k) in side {
                    put_i32(&mut b, l);
                    put_f32(&mut b, k as f32 / n as f32);
                }
            }
        }
    }
    for i in 0..24i64 * 24 * 24 {
        let point = [i / 576, i / 24 % 24, i % 24].map(|v| 2 * v);
        let mut seen: BTreeMap<i32, i32> = BTreeMap::new();
        for h in &heads {
            for p in cube(point, 2) {
                *seen.entry(at(h, p)).or_default() += 1;
            }
        }
        put_i32(&mut b, seen.len() as i32);
        put_i32(&mut b, 6 * 8);
        for (l, k) in seen {
            put_i32(&mut b, l);
            put_f32(&mut b, k as f32 / 48.0);
        }
    }
    for v in [0xab2c, 2, 1, 0, 3] {
        put_i32(&mut b, v);
    }
    for v in [-1.0, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0] {
        put_f32(&mut b, v);
    }
    for _ in 0..3 {
        put_i32(&mut b, N as i32);
    }
    for _ in 0..3 {
        put_f32(&mut b, 1.0);
    }
    b
}

/// How far the head lies from the atlas, in tenths of a voxel.
const AWAY: [i64; 3] = [13, -17, 8];

/// The atlas's head moved, darker, with noise: an MGH file of bytes.
fn volume_bytes() -> Vec<u8> {
    let mut b = Vec::new();
    for v in [1, N as i32, N as i32, N as i32, 1, 0, 0] {
        put_i32(&mut b, v);
    }
    b.extend_from_slice(&1i16.to_be_bytes());
    for v in [
        1.0, 1.0, 1.0, -1.0, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 1.0, 0.0, 0.5, -0.25, 0.0,
    ] {
        put_f32(&mut b, v);
    }
    b.resize(284, 0);
    let mut draw = Draw(12345);
    for i in 0..N * N * N {
        let p = [i % N, i / N % N, i / N / N];
        let l = label([0, 1, 2].map(|a| p[a] * 10 + AWAY[a]));
        let mean = CLASSES.iter().find(|c| c.0 == l).map_or(0.0, |c| c.1);
        let v = (mean * 0.95) as i32 + (0..3).map(|_| draw.below(9) - 4).sum::<i32>();
        b.push(if l == 0 { 0 } else { v.clamp(1, 255) as u8 });
    }
    for v in [2000.0, 0.15, 3.0, 0.0] {
        put_f32(&mut b, v);
    }
    b
}

/// The morph from the atlas to the head, its nodes pulled about by tenths of a voxel (uncompressed).
fn morph_bytes() -> Vec<u8> {
    let mut b = Vec::new();
    put_f32(&mut b, 1.0);
    for v in [24, 24, 24, 2] {
        put_i32(&mut b, v);
    }
    put_f32(&mut b, 0.0);
    let mut draw = Draw(9);
    for i in 0..24i64 * 24 * 24 {
        let node = [i / 576, i / 24 % 24, i % 24];
        for v in node {
            put_f32(&mut b, 2.0 * v as f32);
        }
        for (v, by) in node.iter().zip(AWAY) {
            let pulled = i64::from(draw.below(7)) - 3;
            put_f32(&mut b, (20 * v - by + pulled) as f32 / 10.0);
        }
        for v in node {
            put_i32(&mut b, v as i32);
        }
    }
    put_i32(&mut b, 10);
    for name in ["h.mgh", "a.gca"] {
        for v in [1, N as i32, N as i32, N as i32] {
            put_i32(&mut b, v);
        }
        for v in [
            1.0, 1.0, 1.0, -1.0, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 1.0, 0.0, 0.5, -0.25, 0.0,
        ] {
            put_f32(&mut b, v);
        }
        let end = b.len() + 512;
        b.extend_from_slice(name.as_bytes());
        b.resize(end, 0);
    }
    b
}

#[derive(Clone, Default)]
struct Buf(Arc<Mutex<Vec<u8>>>);
impl Write for Buf {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(b);
        Ok(b.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

fn sha(b: &[u8]) -> String {
    let all: String = Sha256::digest(b)
        .iter()
        .map(|v| format!("{v:02x}"))
        .collect();
    all[..32].to_owned()
}

/// A folder with the inputs, removed at the end.
struct Folder(PathBuf);
impl Folder {
    fn new(name: &str) -> Folder {
        let d = std::env::temp_dir().join(format!("larmorx-ca-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("a.gca"), atlas_bytes()).unwrap();
        std::fs::write(d.join("h.mgh"), volume_bytes()).unwrap();
        std::fs::write(d.join("h.m3d"), morph_bytes()).unwrap();
        // the head's voxels to the atlas's: moved by whole voxels
        let lta = "type      = 0\nnxforms   = 1\nmean      = 0.0 0.0 0.0\nsigma     = 1.0\n1 4 4\n\
                   1 0 0 1\n0 1 0 -2\n0 0 1 1\n0 0 0 1\n";
        std::fs::write(d.join("h.lta"), lta).unwrap();
        Folder(d)
    }
}
impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

const VOXELS: usize = (N * N * N) as usize;

/// The labels of a volume the program wrote.
fn labels_of(file: &Path) -> Vec<i32> {
    let b = std::fs::read(file).unwrap();
    b[284..284 + 4 * VOXELS]
        .as_chunks::<4>()
        .0
        .iter()
        .map(|v| i32::from_be_bytes([v[0], v[1], v[2], v[3]]))
        .collect()
}

/// One run in `dir`: the status and the hashes of the labels, the label intensities and the output.
fn once(dir: &Path, args: &str, threads: usize) -> (i32, String) {
    for n in ["o.mgh", "o.label_intensities.txt", "l.mgh"] {
        let _ = std::fs::remove_file(dir.join(n));
    }
    let argv: Vec<Vec<u8>> = std::iter::once("mri_ca_label")
        .chain(args.split_whitespace())
        .map(|s| s.as_bytes().to_vec())
        .collect();
    let options = Options {
        mode: UpstreamDefects::Fix,
        threads: Some(threads),
        place: Place(Some(dir.to_path_buf())),
    };
    let (out, err) = (Buf::default(), Buf::default());
    let status = run(
        &argv,
        Environment::new(),
        &options,
        Box::new(out.clone()),
        Box::new(err.clone()),
    );
    let text = String::from_utf8_lossy(&out.0.lock().unwrap()).into_owned();
    let from = text
        .find(" input volumes\n")
        .map_or(0, |i| text[..i].rfind("reading").unwrap_or(0));
    let kept: String = text[from..]
        .lines()
        .filter(|l| !(l.starts_with("mri_ca_label ") || l.starts_with("SUBJECTS_DIR")))
        .map(|l| format!("{l}\n"))
        .collect();
    let intensities = std::fs::read(dir.join("o.label_intensities.txt")).unwrap_or_default();
    let labels: Vec<u8> = labels_of(&dir.join("o.mgh"))
        .into_iter()
        .map(|l| l as u8)
        .collect();
    let mut hash = [&labels, &intensities, kept.as_bytes()].map(sha).join(" ");
    // the image of -write_likelihood
    if let Ok(b) = std::fs::read(dir.join("l.mgh")) {
        hash = format!("{hash} {}", sha(&b[..284 + 4 * VOXELS]));
    }
    (status, hash)
}

#[test]
fn the_program_golden_and_threads() {
    let d = Folder::new("golden");
    // each case and its hashes (labels, label intensities, output) on Linux x64
    let cases = [
        (
            "-relabel_unlikely 9 .3 -prior 0.5 -align h.mgh h.m3d a.gca o.mgh",
            "e7900daece8e42483708ba72ec2dba6b 1e1be8a6614f4c07c89eef1982704681 b36a057d40f58d1d4c84bc3c016a9e4e",
        ),
        (
            "-relabel_unlikely 5 .2 -novar -lscale 3 1.02 -nocerebellum h.mgh h.m3d a.gca o.mgh",
            "b75b597cc1a7b80ab655cab914c3afb8 e3b0c44298fc1c149afbf4c8996fb924 c55057e13020fc6e111378ed47ff51ef",
        ),
        (
            "-h -fwm h.mgh -expand -write_likelihood l.mgh h.mgh h.m3d a.gca o.mgh",
            "c4fac5726623963e2486581191357851 e3b0c44298fc1c149afbf4c8996fb924 2f570df542c4d4fc24ff5692b89a7988 90acb10522559906d4f10dbd74f83f81",
        ),
        (
            "-example h.mgh h.mgh -heq h.mgh -a 1 -relabel_unlikely 5 .2 h.mgh h.m3d a.gca o.mgh",
            "720f0130366ad6e22892f3d9db53ed79 e3b0c44298fc1c149afbf4c8996fb924 706ce4d918930c54b06e2bf713510bc2",
        ),
        (
            "-nogibbs -nohippo -a 1 -nowmsa -lh h.mgh none a.gca o.mgh",
            "e5fb403f703f5fa6bac9bd2fb10cd25c e3b0c44298fc1c149afbf4c8996fb924 26d1c6143b883c1506bbdb1d89015bae",
        ),
    ];
    let mut wrong = Vec::new();
    for (k, (args, want)) in cases.iter().enumerate() {
        let first = once(&d.0, args, 1);
        assert_eq!(first.0, 0, "{args}");
        if *want != first.1 {
            wrong.push(format!("{args}: {}", first.1));
        }
        for threads in [&[2, 8][..], &[3], &[3], &[], &[]][k] {
            assert_eq!(
                once(&d.0, args, *threads),
                first,
                "{threads} threads: {args}"
            );
        }
    }
    // the narrower copies of the loops give the same (the runs above took the widest)
    let first = once(&d.0, cases[0].0, 2);
    for width in [wide::Width::Ordinary, wide::Width::Avx2] {
        wide::limit(width);
        assert_eq!(once(&d.0, cases[0].0, 2), first, "{width:?}");
    }
    wide::limit(wide::Width::Avx512);
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// The options of `src/ca/`'s other modules: the affine's search, the atlas smoothed and scaled by the
/// image's histograms, the edges, the ventricles.
#[test]
fn the_other_options_golden_and_threads() {
    let d = Folder::new("others");
    let cases = [
        (
            "-e 1 -wm h.mgh -gsmooth 1 -bigventricles -vent-fix 3 100 2 -n 1 -write_likelihood l.mgh h.mgh h.m3d a.gca o.mgh",
            "664531352ef6f7a6ef3f8d6f6986e0fb e3b0c44298fc1c149afbf4c8996fb924 1b1487e6da6342f98fb5181a2ee0ba22 90fcf4464640243d56f874b6c89eaf53",
        ),
        (
            "-relabel_unlikely 5 .2 -align h.mgh h.lta a.gca o.mgh",
            "e1e42574c38873911d4f7430701cb506 58498a9cdd997a02aeb64c3c82b73120 2d56b49b45c2bc29ce96d198ec9307c8",
        ),
        (
            "-renormalize_iter 5 1 -regularize .3 -regularize_mean .2 h.mgh h.lta a.gca o.mgh",
            "3faff7648cda906f1e330dea728efb3a e3b0c44298fc1c149afbf4c8996fb924 3c4ddcacc0f1d9a646e3efc08ee3e964",
        ),
        (
            "-cross-sequence-new h.mgh h.m3d a.gca o.mgh",
            "51b4fcaa9e04acc2ec6153c0ff5c3957 e3b0c44298fc1c149afbf4c8996fb924 4acd78a07a36e16f2c89b0b85c3a8a53",
        ),
    ];
    let mut wrong = Vec::new();
    for (args, want) in cases {
        let first = once(&d.0, args, 1);
        assert_eq!(first.0, 0, "{args}");
        if want != first.1 {
            wrong.push(format!("{args}: {}", first.1));
        }
        assert_eq!(once(&d.0, args, 3), first, "3 threads: {args}");
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Atlases of two images, of three (the third nearly without variance) and of an image and its derivatives.
#[test]
fn several_inputs_golden_and_threads() {
    let d = Folder::new("several");
    let two = |m: f32, v: f32| vec![m, 230.0 - 1.5 * m, v, -0.4 * v, 1.5 * v];
    let three = |m: f32, v: f32| {
        let other = 230.0 - 1.5 * m;
        vec![m, other, 30.0 + m, v, -0.4 * v, 0.0, 1.5 * v, 0.0, 0.004]
    };
    let slopes = |m: f32, v: f32| {
        let own = [m, m / 300.0, 0.0, -m / 300.0];
        let rows = [v, 0.5, -0.5, 0.0, 9.0, 0.5, 0.25, 8.0, 0.0, 10.0];
        own.into_iter().chain(rows).collect()
    };
    let atlases: [(&str, Classes); 3] = [
        ("2.gca", (2, 0, two)),
        ("3.gca", (3, 0, three)),
        ("s.gca", (4, 14, slopes)),
    ];
    for (name, classes) in atlases {
        std::fs::write(d.0.join(name), atlas_bytes_of(classes)).unwrap();
    }
    // the head turned over, and brighter by 30, with the noise of other voxels
    let head = volume_bytes();
    let mut draw = Draw(31);
    for (name, bright) in [("h2.mgh", false), ("h3.mgh", true)] {
        let mut b = head.clone();
        for v in &mut b[284..284 + VOXELS] {
            let own = i32::from(*v);
            let noise = draw.below(7) as i32 - 3;
            *v = match own {
                0 => 0,
                _ if bright => (own + 30 + noise).clamp(0, 255) as u8,
                _ => (230 - own * 3 / 2 + noise).clamp(0, 255) as u8,
            };
        }
        std::fs::write(d.0.join(name), b).unwrap();
    }
    let cases = [
        (
            "-relabel_unlikely 5 .2 -align -write_likelihood l.mgh h.mgh h2.mgh h.m3d 2.gca o.mgh",
            "89f71e7f84a88ef989ed6f1ec6caea71 e5a221615991db0dde7d2b5812b85e06 e2aec8effd67c2bfc5b060ebc9723b92 fc911b2ff3451ea05c92a903cfddb162",
        ),
        (
            "-normpd -cross-sequence-new -e 1 -expand -bigventricles h.mgh h2.mgh h.lta 2.gca o.mgh",
            "69e509add2f224eb81e95d6f59fe4537 e3b0c44298fc1c149afbf4c8996fb924 1bbb62e0ad1bf9e47bd57db75ab5b9f0",
        ),
        (
            "-relabel_unlikely 5 .2 -align h.mgh h2.mgh h.lta 2.gca o.mgh",
            "62a3f7fa640e67e76fbd515d8350e309 e5a221615991db0dde7d2b5812b85e06 15878d8e85f655f7bc875903bb00dd01",
        ),
        (
            "-novar -fcd h.mgh h2.mgh h3.mgh h.m3d 3.gca o.mgh",
            "c091e1bba6af5b231c1901091cf75cc2 e3b0c44298fc1c149afbf4c8996fb924 caedb0246e691e881f4e033d9b84fc95",
        ),
        (
            "-write_likelihood l.mgh h.mgh h.m3d s.gca o.mgh",
            "71b3e71091ca50c090409b9f4d622e50 e3b0c44298fc1c149afbf4c8996fb924 ad452c52ab6229ba2fe24129694bd285 2815589c8766343cb029bdf6f6fa570e",
        ),
    ];
    let mut wrong = Vec::new();
    for (args, want) in cases {
        let first = once(&d.0, args, 1);
        assert_eq!(first.0, 0, "{args}");
        if want != first.1 {
            wrong.push(format!("{args}: {}", first.1));
        }
        assert_eq!(once(&d.0, args, 3), first, "3 threads: {args}");
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn a_head_s_structures_are_found() {
    let d = Folder::new("found");
    let args = "-relabel_unlikely 9 .3 -prior 0.5 -align h.mgh h.m3d a.gca o.mgh";
    assert_eq!(once(&d.0, args, 2).0, 0);
    let got = labels_of(&d.0.join("o.mgh"));
    let want: Vec<i32> = (0..N * N * N)
        .map(|i| {
            let p = [i % N, i / N % N, i / N / N];
            label([0, 1, 2].map(|a| p[a] * 10 + AWAY[a]))
        })
        .collect();
    for l in [2, 41, 3, 42, 4, 43, 17, 53, 12, 51] {
        let both = got
            .iter()
            .zip(&want)
            .filter(|&(&a, &b)| a == l && b == l)
            .count();
        let all =
            got.iter().filter(|&&a| a == l).count() + want.iter().filter(|&&b| b == l).count();
        let dice = 2.0 * both as f64 / all as f64;
        assert!(dice > 0.75, "label {l}: Dice {dice}");
    }
}
