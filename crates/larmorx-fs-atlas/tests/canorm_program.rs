// SPDX-License-Identifier: Apache-2.0
//! `mri_ca_normalize` on a tiny synthetic head (golden-style): a 40^3 volume and a small atlas (prior
//! grid 20^3, node grid 10^3) made by whole numbers and plain arithmetic; the SHA-256 of the normalised
//! volume, of the control points and of the standard output without its time line, recorded on Linux
//! x64 and checked on every platform; the same bytes at 1, 2, 3 and 8 threads (rule 5) and in every copy
//! the processor has.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use larmorx_core::defects::UpstreamDefects;
use larmorx_core::wide;
use larmorx_fs_atlas::canorm::{Options, run};
use larmorx_fs_atlas::mgh::Place;
use larmorx_fs_core::Environment;
use sha2::{Digest, Sha256};

const N: i64 = 40;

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

/// The label at a voxel: a ball of gray matter around one of white matter, the cerebellum below, the stem.
fn label(p: [i64; 3]) -> i32 {
    let q = p.map(|v| v - N / 2);
    let left = q[0] > 0;
    let r: i64 = q.iter().map(|v| v * v).sum();
    if r >= 360 {
        0
    } else if q[0].abs() < 4 && q[1] > 4 && r < 300 {
        16
    } else if q[1] > 6 && r < 300 {
        if left { 7 } else { 46 }
    } else if r < 220 {
        if left { 2 } else { 41 }
    } else if left {
        3
    } else {
        42
    }
}

/// A label's mean in the atlas.
fn mean(l: i32) -> f32 {
    match l {
        2 | 41 => 106.0,
        7 | 46 => 98.0,
        16 => 94.0,
        3 | 42 => 66.0,
        _ => 4.0,
    }
}

/// A small atlas file (version 5.0), without the labels beside each class.
fn atlas_bytes() -> Vec<u8> {
    let mut b = Vec::new();
    for v in [5.0, 2.0, 4.0] {
        put_f32(&mut b, v);
    }
    for v in [20, 20, 20, 10, 10, 10, 1, 1] {
        put_i32(&mut b, v);
    }
    // how often each label is in a cube of the grid
    let shares = |from: [i64; 3], n: i64| {
        let mut seen: Vec<(i32, i32)> = Vec::new();
        for k in 0..n * n * n {
            let l = label([from[0] + k % n, from[1] + k / n % n, from[2] + k / n / n]);
            match seen.iter_mut().find(|s| s.0 == l) {
                Some(s) => s.1 += 1,
                None => seen.push((l, 1)),
            }
        }
        seen.sort_unstable();
        seen
    };
    for i in 0..1000i64 {
        let node = [i / 100, i / 10 % 10, i % 10];
        let seen = shares(node.map(|v| 4 * v), 4);
        put_i32(&mut b, seen.len() as i32);
        put_i32(&mut b, 64);
        let [x, y, z] = node.map(|v| v as i32);
        for (l, _) in seen {
            put_i32(&mut b, l);
            put_f32(&mut b, mean(l) + ((x + 2 * y + 3 * z + l) % 5) as f32 / 2.0);
            put_f32(&mut b, 28.0 + ((x + y * z) % 7) as f32);
        }
    }
    for i in 0..8000i64 {
        let seen = shares([i / 400, i / 20 % 20, i % 20].map(|v| 2 * v), 2);
        put_i32(&mut b, seen.len() as i32);
        put_i32(&mut b, 8);
        for (l, k) in seen {
            put_i32(&mut b, l);
            put_f32(&mut b, k as f32 / 8.0);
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

/// An MGH file of bytes, `v` giving each voxel, of `dims` voxels.
fn volume(dims: [i64; 3], mut v: impl FnMut([i64; 3]) -> u8) -> Vec<u8> {
    let mut b = Vec::new();
    put_i32(&mut b, 1);
    for n in dims {
        put_i32(&mut b, n as i32);
    }
    for v in [1, 0, 0] {
        put_i32(&mut b, v);
    }
    b.extend_from_slice(&1i16.to_be_bytes());
    for v in [
        1.0, 1.0, 1.0, -1.0, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 1.0, 0.0, 0.5, -0.25, 0.0,
    ] {
        put_f32(&mut b, v);
    }
    b.resize(284, 0);
    for i in 0..dims.iter().product() {
        b.push(v([
            i % dims[0],
            i / dims[0] % dims[1],
            i / dims[0] / dims[1],
        ]));
    }
    for v in [2000.0, 0.15, 3.0, 0.0] {
        put_f32(&mut b, v);
    }
    b
}

/// The atlas's head moved by a voxel, brighter towards one side, with a little noise.
fn head(dims: [i64; 3]) -> Vec<u8> {
    let mut draw = Draw(2024);
    volume(dims, |p| {
        let l = label([p[0] + 1, p[1], p[2] - 1]);
        let v = mean(l) as i64 * (92 + p[0] * 16 / N) / 100 + i64::from(draw.below(4));
        // (now and then a vessel)
        let v = if draw.below(400) == 0 { 170 } else { v };
        if l == 0 { 3 } else { v as u8 }
    })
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
    all[..24].to_owned()
}

/// A folder with the inputs, removed at the end.
struct Folder(PathBuf);
impl Folder {
    fn new(name: &str) -> Folder {
        let d = std::env::temp_dir().join(format!("larmorx-canorm-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let all = [N; 3];
        let odd = [N - 1, N, N - 1];
        let of = |dims| volume(dims, |p| label([p[0] + 1, p[1], p[2] - 1]) as u8);
        let brain = |dims| {
            volume(dims, |p| {
                u8::from(label([p[0] + 1, p[1], p[2] - 1]) != 0) * 9
            })
        };
        for (name, bytes) in [
            ("a.gca", atlas_bytes()),
            ("h.mgh", head(all)),
            ("odd.mgh", head(odd)),
            ("s.mgh", of(all)),
            ("m.mgh", brain(all)),
            ("n.mgh", brain(odd)),
        ] {
            std::fs::write(d.join(name), bytes).unwrap();
        }
        // the head's voxels to the atlas's, turned a little
        let lta = "type      = 0\nnxforms   = 1\nmean      = 0.0 0.0 0.0\nsigma     = 1.0\n1 4 4\n\
                   1 0.0078125 0 1\n-0.0078125 1 0 0\n0 0 1 -1\n0 0 0 1\n";
        std::fs::write(d.join("h.lta"), lta).unwrap();
        let points = "1 2 3\n-6 1 2\n4 -3 -2\ninfo\nnumpoints 3\nuseRealRAS 0\n";
        std::fs::write(d.join("p.dat"), points).unwrap();
        Folder(d)
    }
}
impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// One run in `dir`: the status and the hashes of the files it wrote and of its output.
fn once(dir: &Path, args: &str, threads: usize, mode: UpstreamDefects) -> (i32, String) {
    let argv: Vec<Vec<u8>> = std::iter::once("mri_ca_normalize")
        .chain(args.split_whitespace())
        .map(|s| s.as_bytes().to_vec())
        .collect();
    let options = Options {
        mode,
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
    let kept: String = text
        .lines()
        .filter(|l| !l.starts_with("normalization took"))
        .map(|l| format!("{l}\n"))
        .collect();
    // (the header and the voxels; the command line with its date follows them)
    let mut hashes = Vec::new();
    for (name, bytes) in [("o.mgh", 1), ("c.mgh", 4 * 4), ("f.mgh", 1)] {
        let path = dir.join(name);
        if let Ok(b) = std::fs::read(&path) {
            let n = (4..16)
                .step_by(4)
                .map(|k| i32::from_be_bytes([b[k], b[k + 1], b[k + 2], b[k + 3]]) as usize)
                .product::<usize>();
            hashes.push(sha(&b[..(284 + bytes * n).min(b.len())]));
            std::fs::remove_file(path).unwrap();
        }
    }
    hashes.push(sha(kept.as_bytes()));
    (status, hashes.join(" "))
}

#[test]
fn the_program_golden_and_threads() {
    let d = Folder::new("golden");
    let fix = UpstreamDefects::Fix;
    // each case and its hashes (the volumes, the output) on Linux x64
    let cases = [
        (
            "-c c.mgh -n 2 -mask m.mgh h.mgh a.gca h.lta o.mgh",
            "c718550522f19e1cf69c36b0 a9edd6bd422e8f01e15a4b67 9bf706757c23843f65d67d3f",
        ),
        (
            "-fsamples f.mgh -prior .4 -extra_norm .1 -novar h.mgh a.gca h.lta o.mgh",
            "6a58e84ef5c4e580215f8feb 9a892fb96065c5a79a5071af b37802a857d9b0ed1ed118d3",
        ),
        (
            "-aseg s.mgh .5 -n 1 -dilate 1 -noedit 1 -mask m.mgh h.mgh a.gca h.lta o.mgh",
            "62c53b3749d8fef74e3dc966 e449ff735d044dfaa3f76017",
        ),
        (
            "-seg s.mgh h.mgh none none o.mgh",
            "bda2d180d036f5fbd8951cd0 4c0ff027c1b41ecbcf5bfc8f",
        ),
        (
            "-f p.dat -sigma 2 -n 1 -mask m.mgh h.mgh a.gca h.lta o.mgh",
            "5326c0f19ece6fff1a68b83b acaf9f06f571b67140140a61",
        ),
        (
            "-long s.mgh -lh -n 2 h.mgh a.gca h.lta o.mgh",
            "3a0d16c7382069af1c566f18 d3be48398229d502d365427b",
        ),
        (
            "-c c.mgh -n 2 -mask n.mgh odd.mgh a.gca h.lta o.mgh",
            "33b879250eadc4da24f6996a 85fdd96ccc411261b6610a84 972fec52914fba49c790aa9b",
        ),
    ];
    let mut wrong = Vec::new();
    for (args, want) in cases {
        let first = once(&d.0, args, 1, fix);
        assert_eq!(first.0, 0, "{args}");
        if want != first.1 {
            wrong.push(format!("{args}: {}", first.1));
        }
        for threads in [2, 3, 8] {
            let again = once(&d.0, args, threads, fix);
            assert_eq!(again, first, "{threads} threads: {args}");
        }
    }
    // the narrower copies of the loops give the same (the runs above took the widest)
    let first = once(&d.0, cases[0].0, 2, fix);
    for width in [wide::Width::Ordinary, wide::Width::Avx2] {
        wide::limit(width);
        assert_eq!(once(&d.0, cases[0].0, 2, fix), first, "{width:?}");
    }
    wide::limit(wide::Width::Avx512);
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn the_defects_reproduced() {
    let d = Folder::new("reproduced");
    let cases = [
        (
            "-c c.mgh -n 2 -mask m.mgh h.mgh a.gca h.lta o.mgh",
            "c718550522f19e1cf69c36b0 a9edd6bd422e8f01e15a4b67 9bf706757c23843f65d67d3f",
        ),
        (
            "-c c.mgh -n 2 -mask n.mgh odd.mgh a.gca h.lta o.mgh",
            "33b879250eadc4da24f6996a 85fdd96ccc411261b6610a84 972fec52914fba49c790aa9b",
        ),
        (
            "-seg s.mgh h.mgh none none o.mgh",
            "bda2d180d036f5fbd8951cd0 4c0ff027c1b41ecbcf5bfc8f",
        ),
    ];
    let mut wrong = Vec::new();
    for (args, want) in cases {
        let got = once(&d.0, args, 2, UpstreamDefects::Reproduce);
        assert_eq!(got.0, 0, "{args}");
        if want != got.1 {
            wrong.push(format!("{args}: {}", got.1));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// The white matter of a head that is brighter on one side comes out even.
#[test]
fn the_white_matter_is_evened() {
    let d = Folder::new("even");
    let argv: Vec<Vec<u8>> = "mri_ca_normalize -mask m.mgh h.mgh a.gca h.lta o.mgh"
        .split(' ')
        .map(|s| s.as_bytes().to_vec())
        .collect();
    let options = Options {
        mode: UpstreamDefects::Fix,
        threads: Some(2),
        place: Place(Some(d.0.clone())),
    };
    let (out, err) = (Buf::default(), Buf::default());
    let code = run(
        &argv,
        Environment::new(),
        &options,
        Box::new(out),
        Box::new(err),
    );
    assert_eq!(code, 0);
    let spread = |name: &str| {
        let b = std::fs::read(d.0.join(name)).unwrap();
        let mut sides = [Vec::new(), Vec::new()];
        for i in 0..N * N * N {
            let p = [i % N, i / N % N, i / N / N];
            let l = label([p[0] + 1, p[1], p[2] - 1]);
            let v = f64::from(b[284 + i as usize]);
            if matches!(l, 2 | 41) && v < 150.0 && (p[0] - N / 2).abs() > 8 {
                sides[usize::from(p[0] > N / 2)].push(v);
            }
        }
        let [a, b] = sides.map(|s| s.iter().sum::<f64>() / s.len() as f64);
        (a - b).abs()
    };
    let (before, after) = (spread("h.mgh"), spread("o.mgh"));
    assert!(
        before > 7.0 && after < before / 2.0,
        "{before} before, {after} after"
    );
}
