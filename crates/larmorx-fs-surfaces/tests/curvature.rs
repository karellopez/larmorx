// SPDX-License-Identifier: Apache-2.0
//! `mris_curvature` on a closed surface made with whole numbers: the hashes of what FreeSurfer's program writes too (`FS_CURVATURE_DUMP=<folder>`
//! leaves the cases there, `validation/investigations/freesurfer-cleanroom-curvature/golden.py` runs FreeSurfer's program on them), one answer
//! for every number of threads and every vector width.

use std::io::Write;
use std::path::Path;
use std::sync::{Arc, Mutex};

use larmorx_core::defects::UpstreamDefects::Reproduce;
use larmorx_core::wide::{self, Width};
use larmorx_fs_core::Environment;
use sha2::{Digest, Sha256};

#[derive(Clone, Default)]
struct Text(Arc<Mutex<Vec<u8>>>);

impl Write for Text {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        self.0.lock().expect("the text").extend_from_slice(b);
        Ok(b.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// An octahedron of side `n` cut into triangles, its corners at whole numbers, each moved by a few eighths: closed, `4 n n + 2` vertices.
fn surface(n: i32, noise: i32) -> (Vec<[f32; 3]>, Vec<[u32; 3]>) {
    let mut number = std::collections::HashMap::new();
    let mut at = Vec::new();
    let mut z = 88_172_645_463_325_252u64;
    let mut of = |p: [i32; 3]| {
        *number.entry(p).or_insert_with(|| {
            at.push(p.map(|c| {
                z ^= z << 13;
                z ^= z >> 7;
                z ^= z << 17;
                let moved = (z >> 33) as i32 % (2 * noise + 1) - noise;
                (8 * c + moved) as f32 / 8.0
            }));
            at.len() as u32 - 1
        })
    };
    let mut faces = Vec::new();
    for side in 0..8 {
        let s: [i32; 3] = std::array::from_fn(|k| if side >> k & 1 == 1 { -1 } else { 1 });
        let turned = s[0] * s[1] * s[2] < 0;
        for i in 0..n {
            for j in 0..n - i {
                let mut p = |i: i32, j: i32| of([s[0] * i, s[1] * j, s[2] * (n - i - j)]);
                let mut add = |a: u32, b: u32, c: u32| {
                    faces.push(if turned { [a, c, b] } else { [a, b, c] });
                };
                let (a, b, c) = (p(i, j), p(i + 1, j), p(i, j + 1));
                add(a, b, c);
                if i + j < n - 1 {
                    let d = p(i + 1, j + 1);
                    add(b, d, c);
                }
            }
        }
    }
    (at, faces)
}

fn file(at: &[[f32; 3]], faces: &[[u32; 3]]) -> Vec<u8> {
    let mut b = b"\xff\xff\xfecreated by larmorx\n\n".to_vec();
    b.extend((at.len() as i32).to_be_bytes());
    b.extend((faces.len() as i32).to_be_bytes());
    b.extend(at.iter().flatten().flat_map(|v| v.to_be_bytes()));
    b.extend(faces.iter().flatten().flat_map(|v| v.to_be_bytes()));
    b
}

/// The calls, and the hash of the streams and the files each leaves.
const CASES: &[(&str, &str)] = &[
    (
        "-w -seed 1234 lh.a",
        "84a0aa5a8bde6a891b875601ef6ac720121b45e0f6407f878cec022f0e04f051",
    ),
    (
        "-seed 1234 -thresh .999 -n -a 5 -w -distances 10 10 lh.a",
        "d4055f0c836e16c71d2874d4e830bb02259f33686d461e8ab620e48e3913b055",
    ),
    (
        "-seed 3 -w -distances 12 30 lh.a",
        "0c43fc0e84d09ff29ac5e0047d5894fcba5af9ae4d28eefefbe75431a4c9e9b8",
    ),
    (
        "-seed 4 -thresh 0.5 -w -distances 3 7 lh.a",
        "43c39c7bee263f09be8ab6b3c9215bc89634ad42af3a21431631778671f340f3",
    ),
    (
        "-diff -ratio -contrast -neg -max -min -stretch -a 1 lh.a",
        "5c8c07314031c957cc372906d4848668a454f80aaed7dee2f82dd3ceda9e69f3",
    ),
    (
        "-n -median -nbrs 3 -max -w lh.a",
        "c5af9cde71612d62b0411dcf043a6ba962b2d732d76b0acab1d595e2c9d5494d",
    ),
    (
        "-distance 21.5 -w lh.a",
        "b64c431f8b08911e2533ab8235c7cb8a9817c96dd800537f5ffdc69cb545222d",
    ),
    (
        "-p -w -neg -max lh.patch",
        "e9a1dd114ceaad2c4f1fd1da201fbd86b8e8edfd9f45c19fd6025883c6b43988",
    ),
    (
        "-p -seed 5 -distances 5 4 -stretch -w lh.part.asc",
        "457e86e98ac037ff02ddc4f68bd7b03cb9fcf50565df0f1811194bd4bd9c90bc",
    ),
    (
        "-curvs lh.a 2 lh.out",
        "4e6ed48be91859494686229a19a47dff5335982e03b0492c0d47b7c0e09fdd4c",
    ),
    (
        "-nparam -n#1 -param lh.map.mgh lh.sphere",
        "df3b3503c47d57065d6ad1b5dfea528ac6a7547987fe6e9dd58b472934b967bb",
    ),
];

/// What the calls read.
const GIVEN: &[&str] = &[
    "lh.a",
    "lh.orig",
    "lh.sphere",
    "lh.smoothwm",
    "lh.patch",
    "lh.part.asc",
    "lh.map.mgh",
];

/// A call in `dir`: its status, its streams and the files it left, taken away again.
fn curvature(dir: &Path, words: &str, threads: usize) -> (i32, String, Vec<(String, Vec<u8>)>) {
    let (out, err) = (Text::default(), Text::default());
    let given = |p: &Path| GIVEN.iter().any(|g| p.ends_with(g));
    let args: Vec<Vec<u8>> = words
        .split(' ')
        .map(|w| {
            if w.starts_with("lh.") {
                dir.join(w).to_str().unwrap().into()
            } else {
                w.into()
            }
        })
        .collect();
    let env = Environment::from_pairs([("OMP_NUM_THREADS", &threads.to_string()[..])]);
    let status = larmorx_fs_surfaces::run(
        "mris_curvature",
        &args,
        env,
        Reproduce,
        Box::new(out.clone()),
        Box::new(err.clone()),
    );
    let text = |t: &Text| String::from_utf8_lossy(&t.0.lock().unwrap()).into_owned();
    let place = dir.to_str().unwrap();
    let said = format!("{}|{}", text(&out), text(&err))
        .replace(place, "<dir>")
        .replace('\\', "/");
    let mut files = Vec::new();
    for f in std::fs::read_dir(dir).unwrap() {
        let path = f.unwrap().path();
        if !given(&path) {
            let name = path.file_name().unwrap().to_str().unwrap().to_owned();
            files.push((name, std::fs::read(&path).unwrap()));
            std::fs::remove_file(&path).unwrap();
        }
    }
    files.sort();
    (status.unwrap(), said, files)
}

fn fill(dir: &Path) {
    let (at, faces) = surface(12, 3);
    let less = |by: f32| at.iter().map(|p| p.map(|c| c * by)).collect::<Vec<_>>();
    for name in ["lh.a", "lh.orig"] {
        std::fs::write(dir.join(name), file(&at, &faces)).unwrap();
    }
    // a patch: half the surface, the vertices beside the cut with numbers below 0; as numbers and as text
    let mut binary = (-1i32).to_be_bytes().to_vec();
    let (mut lines, mut count) = (String::new(), 0);
    for (v, p) in (1i32..).zip(&at).filter(|(_, p)| p[2] > 0.5) {
        let v = if p[2] < 1.5 { -v } else { v };
        lines += &format!("{v}\n{} {} {}\n", p[0], p[1], p[2]);
        count += 1;
        binary.extend(v.to_be_bytes());
        binary.extend(p.iter().flat_map(|c| c.to_be_bytes()));
    }
    binary.splice(4..4, i32::to_be_bytes(count));
    std::fs::write(dir.join("lh.patch"), binary).unwrap();
    let text = format!("#!ascii version of a patch\n{count} 0\n{lines}");
    std::fs::write(dir.join("lh.part.asc"), text).unwrap();
    // a map on the sphere: 8 columns, 16 rows, 3 frames of numbers above 0
    let mut map = [1i32, 8, 16, 3, 1, 3, 0]
        .iter()
        .flat_map(|n| n.to_be_bytes())
        .collect::<Vec<u8>>();
    map.resize(284, 0);
    map.extend((0..384u16).flat_map(|k| (f32::from(k * 37 % 101 + 1) / 8.0).to_be_bytes()));
    std::fs::write(dir.join("lh.map.mgh"), map).unwrap();
    std::fs::write(dir.join("lh.smoothwm"), file(&less(0.875), &faces)).unwrap();
    std::fs::write(dir.join("lh.sphere"), file(&surface(12, 1).0, &faces)).unwrap();
}

#[test]
fn golden() {
    let dir = tempfile::tempdir().unwrap();
    fill(dir.path());
    if let Some(to) = std::env::var_os("FS_CURVATURE_DUMP") {
        fill(Path::new(&to));
        let calls: Vec<&str> = CASES.iter().map(|c| c.0).collect();
        std::fs::write(Path::new(&to).join("calls"), calls.join("\n")).unwrap();
    }
    let mut wrong = Vec::new();
    for (k, (words, want)) in CASES.iter().enumerate() {
        let mut first: Option<String> = None;
        for (threads, width) in [
            (1, Width::Avx512),
            (3, Width::Avx512),
            (2, Width::Avx2),
            (1, Width::Ordinary),
        ] {
            wide::limit(width);
            let run = curvature(dir.path(), words, threads);
            assert_eq!(run.0, 0, "{words}: {}", run.1);
            let mut h = Sha256::new();
            h.update(&run.1);
            for (name, b) in &run.2 {
                h.update(name);
                h.update(b);
            }
            let hash: String = h.finalize().iter().map(|b| format!("{b:02x}")).collect();
            if let Some(to) = std::env::var_os("FS_CURVATURE_DUMP").filter(|_| first.is_none()) {
                for (name, b) in &run.2 {
                    std::fs::write(Path::new(&to).join(format!("{k}.{name}")), b).unwrap();
                }
            }
            let of = first.get_or_insert_with(|| hash.clone());
            assert_eq!(*of, hash, "{words}: {threads} threads, {width:?}");
        }
        wide::limit(Width::Avx512);
        let got = first.unwrap();
        if got != *want {
            wrong.push(format!("{words}: {got}"));
        }
    }
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}

/// A flat sheet of `n` by `n` vertices.
fn sheet(n: u32) -> Vec<u8> {
    let at: Vec<[f32; 3]> = (0..n * n)
        .map(|v| [(v % n) as f32, (v / n) as f32, 0.0])
        .collect();
    let corner = (0..(n - 1) * (n - 1)).map(|k| k / (n - 1) * n + k % (n - 1));
    let faces: Vec<[u32; 3]> = corner
        .flat_map(|a| [[a, a + 1, a + n], [a + 1, a + n + 1, a + n]])
        .collect();
    file(&at, &faces)
}

/// The values of a map's file, each as its four bytes.
fn values(file: &[u8]) -> Vec<[u8; 4]> {
    file[15..]
        .chunks(4)
        .map(|b| b.try_into().unwrap())
        .collect()
}

/// Where nothing is bent, normalized curvatures and their contrast are no numbers: with the sign x86-64 gives them, on every processor
/// (FreeSurfer's files and lines on such a sheet are the same).
#[test]
fn numbers_that_are_none() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("lh.a"), sheet(6)).unwrap();
    let (status, said, files) = curvature(dir.path(), "-n -median -w -contrast lh.a", 2);
    assert_eq!(status, 0, "{said}");
    assert!(said.contains("= -nan, std = -nan"), "{said}");
    assert!(!said.replace("-nan", "").contains("nan"), "{said}");
    for name in ["lh.a.H", "lh.a.contrast"] {
        let (_, file) = files.iter().find(|f| f.0 == name).expect(name);
        assert_eq!(values(file), [[0xff, 0xc0, 0, 0]; 36], "{name}");
    }
}

/// A flat patch whose middle has two faces up and two faces down has no normal there (FS-121), not the one of the surface it was cut from:
/// nothing is bent, as in FreeSurfer's maps.
#[test]
fn a_flat_patch_folded_over_itself() {
    let dir = tempfile::tempdir().unwrap();
    // an octahedron with a dent, and the four faces around its first vertex laid flat, two of them over the two others
    let at = [
        [0.3, -0.2, 3.0],
        [4.0, 0.0, 0.5],
        [0.0, 4.0, -0.5],
        [-4.0, 0.0, 0.0],
        [0.0, -4.0, 0.7],
        [0.0, 0.0, -5.0],
    ];
    let around = |k: u32| (k % 4 + 1, (k + 1) % 4 + 1);
    let faces: Vec<[u32; 3]> = (0..4)
        .map(|k| [0, around(k).0, around(k).1])
        .chain((0..4).map(|k| [5, around(k).1, around(k).0]))
        .collect();
    std::fs::write(dir.path().join("lh.orig"), file(&at, &faces)).unwrap();
    let flat = [[0.0, 0.0], [1.0, 0.0], [0.0, 1.0], [-1.0, 0.0], [0.0, 1.5]];
    let mut patch = [-1i32, 5]
        .iter()
        .flat_map(|n| n.to_be_bytes())
        .collect::<Vec<u8>>();
    for (v, [x, y]) in (1i32..).zip(flat) {
        patch.extend((if v == 1 { 1 } else { -v }).to_be_bytes());
        patch.extend([x, y, 0f32].iter().flat_map(|c| c.to_be_bytes()));
    }
    std::fs::write(dir.path().join("lh.patch"), patch).unwrap();
    if let Some(to) = std::env::var_os("FS_CURVATURE_DUMP") {
        for name in ["lh.orig", "lh.patch"] {
            std::fs::copy(dir.path().join(name), Path::new(&to).join(name)).unwrap();
        }
        return;
    }
    let (status, said, files) = curvature(dir.path(), "-p -w -max -min lh.patch", 1);
    assert_eq!(status, 0, "{said}");
    assert!(said.contains("FS-121"), "{said}");
    assert_eq!(files.len(), 4, "{said}");
    for (name, map) in &files {
        assert_eq!(values(map), [[0; 4]; 6], "{name}");
    }
}
