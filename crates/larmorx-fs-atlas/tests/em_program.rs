// SPDX-License-Identifier: Apache-2.0
//! `mri_em_register` on a tiny synthetic head (golden-style): a 48^3 volume and a small atlas made by
//! plain arithmetic (prior grid 24^3, node grid 12^3); the SHA-256 of the transform's numbers, of the
//! log and of the standard output without its time lines, recorded on Linux x64 and checked on every
//! platform; the same bytes at 1, 2, 3 and 8 threads (rule 5) and in every copy the processor has.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use larmorx_core::defects::UpstreamDefects;
use larmorx_core::wide;
use larmorx_fs_atlas::em::{Options, run};
use larmorx_fs_atlas::mgh::Place;
use larmorx_fs_core::Environment;
use sha2::{Digest, Sha256};

const N: i32 = 48;
/// A label's mean and variance in the atlas.
const CLASSES: [(i32, f32, f32); 8] = [
    (0, 6.0, 30.0),
    (2, 107.0, 40.0),
    (41, 106.0, 42.0),
    (3, 64.0, 70.0),
    (42, 65.0, 66.0),
    (4, 24.0, 60.0),
    (17, 75.0, 0.05),
    (24, 38.0, 90.0),
];

fn put_i32(b: &mut Vec<u8>, v: i32) {
    b.extend_from_slice(&v.to_be_bytes());
}
fn put_f32(b: &mut Vec<u8>, v: f32) {
    b.extend_from_slice(&v.to_be_bytes());
}

/// The label at a point given in 42nds of a voxel (whole numbers only): shells of an ellipsoid.
fn label(p: [i64; 3]) -> i32 {
    let q = p.map(|v| v - 24 * 42);
    let r = q[0] * q[0] * 81 / 100 + q[1] * q[1] + q[2] * q[2] * 9 / 10;
    let left = q[0] > 0;
    let v = q[0] * q[0] / 4 + (q[1] + 100) * (q[1] + 100) + q[2] * q[2] / 5;
    let h = (q[0].abs() - 320) * (q[0].abs() - 320) + (q[1] - 230) * (q[1] - 230) + q[2] * q[2] / 4;
    if r > 750 * 750 {
        0
    } else if v < 150 * 150 {
        4
    } else if h < 130 * 130 {
        17
    } else if r < 480 * 480 {
        if left { 2 } else { 41 }
    } else if r < 650 * 650 {
        if left { 3 } else { 42 }
    } else {
        24
    }
}

/// A small atlas file (version 5.0, no neighbour statistics).
fn atlas_bytes() -> Vec<u8> {
    let mut b = Vec::new();
    for v in [5.0, 2.0, 4.0] {
        put_f32(&mut b, v);
    }
    for v in [24, 24, 24, 12, 12, 12, 1, 1] {
        put_i32(&mut b, v);
    }
    for i in 0..12 * 12 * 12 {
        let (x, y, z) = (i / 144, i / 12 % 12, i % 12);
        put_i32(&mut b, CLASSES.len() as i32);
        put_i32(&mut b, 60 + (x * 5 + y * 3 + z) % 17);
        for (l, m, v) in CLASSES {
            put_i32(&mut b, l);
            put_f32(&mut b, m + ((x + 2 * y + 3 * z + l) % 5) as f32);
            put_f32(&mut b, v + ((x + y * z) % 7) as f32);
        }
    }
    for i in 0..24i64 * 24 * 24 {
        let p = [i / 576, i / 24 % 24, i % 24].map(|v| v * 84);
        let (a, c) = (label(p), label(p.map(|v| v + 42)));
        let stored = if a == c {
            vec![(a, 1.0)]
        } else {
            vec![
                (a.min(c), if a < c { 0.75 } else { 0.25 }),
                (a.max(c), if a < c { 0.25 } else { 0.75 }),
            ]
        };
        put_i32(&mut b, stored.len() as i32);
        put_i32(&mut b, 20 + (i % 11) as i32);
        for (l, p) in stored {
            put_i32(&mut b, l);
            put_f32(&mut b, p);
        }
    }
    for v in [0xab2c, 2, 1, 0, 3] {
        put_i32(&mut b, v);
    }
    for v in [-1.0, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0] {
        put_f32(&mut b, v);
    }
    for _ in 0..3 {
        put_i32(&mut b, N);
    }
    for _ in 0..3 {
        put_f32(&mut b, 1.0);
    }
    b
}

/// The atlas's head moved and a little turned, darker, with noise and bright vessels: an MGH file of
/// bytes (`kind` 0) or floats (3).
fn volume_bytes(kind: i32) -> Vec<u8> {
    let mut b = Vec::new();
    for v in [1, N, N, N, 1, kind, 0] {
        put_i32(&mut b, v);
    }
    b.extend_from_slice(&1i16.to_be_bytes());
    for v in [
        1.0, 1.0, 1.0, -1.0, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 1.0, 0.0, 0.5, -0.25, 0.0,
    ] {
        put_f32(&mut b, v);
    }
    b.resize(284, 0);
    let mut state = 12345u32;
    let mut draw = |n: u32| {
        state = state.wrapping_mul(1_103_515_245).wrapping_add(12345);
        (state >> 16) % n
    };
    for i in 0..i64::from(N).pow(3) {
        let (x, y, z) = (i % 48, i / 48 % 48, i / 2304);
        let p = [
            x * 42 + 130,
            y * 42 - 90 + (z - 24) * 4,
            z * 42 + 50 - (y - 24) * 4,
        ];
        let l = label(p);
        let mean = CLASSES.iter().find(|c| c.0 == l).map_or(0.0, |c| c.1);
        let mut v = (mean * 0.93) as i32 + draw(7) as i32 - 3;
        if matches!(l, 2 | 41) && draw(12) == 0 {
            v += 20 + draw(100) as i32;
        }
        if l == 0 {
            v = draw(3) as i32;
        }
        let v = v.clamp(0, 255);
        if kind == 0 {
            b.push(v as u8);
        } else {
            put_f32(&mut b, v as f32 + if v > 3 { 0.25 } else { 0.0 });
        }
    }
    for v in [2000.0, 0.15, 3.0, 0.0] {
        put_f32(&mut b, v);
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
        let d = std::env::temp_dir().join(format!("larmorx-em-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("a.gca"), atlas_bytes()).unwrap();
        std::fs::write(d.join("h.mgh"), volume_bytes(0)).unwrap();
        std::fs::write(d.join("f.mgh"), volume_bytes(3)).unwrap();
        Folder(d)
    }
}
impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// One run in `dir`: the status and the hashes of the transform, the log and the output.
fn once(dir: &Path, args: &str, threads: usize) -> (i32, String) {
    let _ = std::fs::remove_file(dir.join("o.log"));
    let argv: Vec<Vec<u8>> = std::iter::once("mri_em_register")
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
    let file = |n: &str| std::fs::read_to_string(dir.join(n)).unwrap_or_default();
    let kept = |t: &str, f: &dyn Fn(&str) -> bool| -> String {
        t.lines()
            .filter(|l| f(l))
            .map(|l| format!("{l}\n"))
            .collect()
    };
    let transform = kept(&file("o.lta"), &|l| {
        !l.starts_with("# created by") && !l.starts_with("# transform")
    });
    let text = String::from_utf8_lossy(&out.0.lock().unwrap()).into_owned();
    let text = kept(&text, &|l| {
        !(l.contains(" took ")
            || l.starts_with("#VMPC#")
            || l.starts_with("FSRUNTIME@")
            || l.contains("Number of threads"))
    });
    // (nothing but which defects were met)
    let said = String::from_utf8_lossy(&err.0.lock().unwrap()).into_owned();
    assert!(said.lines().all(|l| l.starts_with("larmorx: ")), "{said}");
    let hash = [transform.as_str(), &file("o.log"), &text]
        .map(|t| sha(t.as_bytes()))
        .join(" ");
    (status, hash)
}

#[test]
fn the_program_golden_and_threads() {
    let d = Folder::new("golden");
    // each case and its hashes (transform, log, output) on Linux x64
    let cases = [
        (
            "-steps 2 -nscales 2 h.mgh a.gca o.lta",
            "ff8ec8cc3bb84ae9dd2573342ce0dfbe 3bb0592fa2ac39daff08df271ee39047 1c0f71b3076185bb88841ef167c7eebe",
        ),
        (
            "-steps 2 -skull -rigid f.mgh a.gca o.lta",
            "d0b023f69ca884e072235765ff1e8e61 fd104685f1411f523fddca4f70bd708c a5f27af047a8e6d112f58ca1ea87e6dc",
        ),
        (
            "-steps 2 -nscales 2 -uns 2 -novar -noiscale -clamp 4 -spacing 4 h.mgh a.gca o.lta",
            "95ea8c937c981603632b862c3fc1884a 97c340f58fb21086322c6e857a242158 e58e72912c1b3a165af659e4b4faa084",
        ),
        (
            "-steps 2 -nscales 2 -spacing 4 -robust -vent_spacing 3 -norm n.mgh h.mgh a.gca o.lta",
            "5bfb78289d95cfadfc23374ed955d421 800dcdd4c199f859560cb2113af73cbc 486f2899665e27bd4f092c8aad7f285c",
        ),
        (
            "-steps 2 -nscales 2 -spacing 4 -exvivo -d 1 0 -1 -r 2 0 3 h.mgh a.gca o.lta",
            "e3a65a223c55bc4d6ff94c884532b219 21b1e9e0849ff966c2fbab983afadfd7 e8f550d3e5972aecf1dee893e91f30ce",
        ),
        (
            "-steps 2 -nscales 2 -spacing 4 -var -baby -insert 77 140 24 24 24 2 h.mgh a.gca o.lta",
            "90ac8ee78c01c4f5aaad30cf0b118a27 3bb0592fa2ac39daff08df271ee39047 c95870a42e194447ed34135c282015a4",
        ),
    ];
    let mut wrong = Vec::new();
    for (k, (args, want)) in cases.iter().enumerate() {
        let first = once(&d.0, args, 1);
        assert_eq!(first.0, 0, "{args}");
        if *want != first.1 {
            wrong.push(format!("{args}: {}", first.1));
        }
        for threads in [&[2, 8][..], &[3], &[], &[3], &[], &[]][k] {
            assert_eq!(
                once(&d.0, args, *threads),
                first,
                "{threads} threads: {args}"
            );
        }
    }
    // the narrower copies of the loops give the same (the runs above took the widest)
    let first = once(&d.0, cases[1].0, 2);
    for width in [wide::Width::Ordinary, wide::Width::Avx2] {
        wide::limit(width);
        assert_eq!(once(&d.0, cases[1].0, 2), first, "{width:?}");
    }
    wide::limit(wide::Width::Avx512);
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn a_head_is_found_where_it_was_moved_to() {
    let d = Folder::new("found");
    assert_eq!(
        once(&d.0, "-steps 3 -nscales 2 -spacing 4 h.mgh a.gca o.lta", 2).0,
        0
    );
    let text = std::fs::read_to_string(d.0.join("o.lta")).unwrap();
    let rows: Vec<Vec<f64>> = text
        .lines()
        .skip_while(|l| *l != "1 4 4")
        .skip(1)
        .take(3)
        .map(|l| l.split_whitespace().map(|v| v.parse().unwrap()).collect())
        .collect();
    // the atlas's place of the head's middle, whose label the head was made from
    let middle = [24.0, 24.0, 24.0];
    let want = [130.0 / 42.0, -90.0 / 42.0, 50.0 / 42.0];
    for (r, w) in rows.iter().zip(want) {
        let v = r[0] * middle[0] + r[1] * middle[1] + r[2] * middle[2] + r[3];
        assert!((v - 24.0 - w).abs() < 1.5, "{rows:?}");
    }
}
