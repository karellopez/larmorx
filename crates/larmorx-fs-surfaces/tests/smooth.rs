// SPDX-License-Identifier: Apache-2.0
//! `mris_smooth` on a closed surface made with whole numbers: the hashes of what FreeSurfer's program writes too (`FS_SMOOTH_DUMP=<folder>`
//! leaves the cases there, `validation/investigations/freesurfer-cleanroom-smooth/golden.py` runs FreeSurfer's program on them), one answer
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

/// The surface's numbers: from its counts to the end of its faces.
fn numbers(b: &[u8]) -> Vec<u8> {
    let at = b
        .windows(2)
        .position(|w| w == b"\n\n")
        .expect("the line of its creator")
        + 2;
    let count =
        |k: usize| u32::from_be_bytes(b[at + k..at + k + 4].try_into().expect("4")) as usize;
    b[at..at + 8 + 12 * (count(0) + count(4))].to_vec()
}

/// The calls, and the hash of the streams and the files each leaves.
const CASES: &[(&str, &str)] = &[
    (
        "-nw -seed 1234 lh.a lh.out",
        "390abd4ee6d77b8d67881c7076dc6455e0252506518d28a5443efb9507acf304",
    ),
    (
        "-n 3 -nw -seed 1234 lh.a lh.out",
        "4e2aeb7090d86fbd108536e4a26cc67c1dfc79f737b8f869593565faecafcac8",
    ),
    (
        "-n 2 -a 3 -normalize -r lh.a lh.out",
        "4d36be73f5f25d1f0625bb82622cdb415ce7c051bf2aa110879e57ba09aa20a3",
    ),
    (
        "-gt 0.8 -p 2 -d 1 lh.a lh.out",
        "f78d2d3163ce9e904e57f0939cdd81c510d6c22c1f09af05c46a4df976317602",
    ),
    (
        "-g 5 4 -m 0.5 -n 1 -nw lh.a lh.out",
        "ea3714bae34eba4c1e24e4e1adc35f58b1c48e81d316649587a31a805616ffdf",
    ),
];

/// A call in `dir`: its status, its streams and the files it left, taken away again.
fn smooth(dir: &Path, words: &str, threads: usize) -> (i32, String, Vec<(String, Vec<u8>)>) {
    let (out, err) = (Text::default(), Text::default());
    let given =
        |p: &Path| p.ends_with("lh.a") || p.ends_with("lh.sphere") || p.ends_with("lh.smoothwm");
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
        "mris_smooth",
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
            let b = std::fs::read(&path).unwrap();
            files.push((
                name,
                if b[..3] == *b"\xff\xff\xfe" {
                    numbers(&b)
                } else {
                    b
                },
            ));
            std::fs::remove_file(&path).unwrap();
        }
    }
    files.sort();
    (status.unwrap(), said, files)
}

fn fill(dir: &Path) {
    let (at, faces) = surface(12, 3);
    let less = |by: f32| at.iter().map(|p| p.map(|c| c * by)).collect::<Vec<_>>();
    std::fs::write(dir.join("lh.a"), file(&at, &faces)).unwrap();
    std::fs::write(dir.join("lh.smoothwm"), file(&less(0.875), &faces)).unwrap();
    std::fs::write(dir.join("lh.sphere"), file(&surface(12, 1).0, &faces)).unwrap();
}

#[test]
fn golden() {
    let dir = tempfile::tempdir().unwrap();
    fill(dir.path());
    if let Some(to) = std::env::var_os("FS_SMOOTH_DUMP") {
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
            let run = smooth(dir.path(), words, threads);
            assert_eq!(run.0, 0, "{words}: {}", run.1);
            let mut h = Sha256::new();
            h.update(&run.1);
            for (name, b) in &run.2 {
                h.update(name);
                h.update(b);
            }
            let hash: String = h.finalize().iter().map(|b| format!("{b:02x}")).collect();
            if let Some(to) = std::env::var_os("FS_SMOOTH_DUMP").filter(|_| first.is_none()) {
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

/// The normalized curvatures of a flat sheet are no numbers: with the sign x86-64 gives them, on every processor (FreeSurfer's are the same).
#[test]
fn numbers_that_are_none() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("lh.a"), sheet(6)).unwrap();
    let (status, said, files) = smooth(dir.path(), "-n 1 -normalize lh.a lh.out", 2);
    assert_eq!(status, 0, "{said}");
    let (_, file) = files
        .iter()
        .find(|f| f.0 == "lh.curv")
        .expect("the curvatures");
    assert_eq!(values(file), [[0xff, 0xc0, 0, 0]; 36]);
}
