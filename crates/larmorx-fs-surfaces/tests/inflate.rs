// SPDX-License-Identifier: Apache-2.0
//! `mris_inflate` on closed surfaces made with whole numbers: the hashes of what FreeSurfer's program writes too (each compared on Linux x64
//! by `validation/investigations/freesurfer-cleanroom-surfaces/golden.py`), the fast way against the general one, every number of
//! threads and every vector width, and what the open comparison does not reach.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use larmorx_core::defects::UpstreamDefects::{self, Fix, Reproduce};
use larmorx_core::wide::{self, Width};
use larmorx_fs_core::Environment;
use larmorx_fs_core::files::Here;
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

/// What a run gives: its status, its two streams, and its files.
struct Run {
    status: i32,
    out: String,
    err: String,
    surface: Option<Vec<u8>>,
    depth: Option<Vec<u8>>,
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

fn inflate(dir: &Path, words: &str, mode: UpstreamDefects, threads: usize) -> Run {
    let (o, e) = (Text::default(), Text::default());
    let (out, depth) = (dir.join("lh.out"), dir.join("lh.sulc"));
    for f in [&out, &depth] {
        let _ = std::fs::remove_file(f);
    }
    let mut args: Vec<Vec<u8>> = words
        .split_whitespace()
        .map(|w| w.as_bytes().to_vec())
        .collect();
    for f in ["lh.in", "lh.out"] {
        args.push(
            dir.join(f)
                .to_str()
                .expect("a plain name")
                .as_bytes()
                .to_vec(),
        );
    }
    let env = Environment::from_pairs([
        ("OMP_NUM_THREADS", threads.to_string().as_str()),
        ("USER", "someone"),
    ]);
    let status = larmorx_fs_surfaces::run(
        "mris_inflate",
        &args,
        env,
        mode,
        Box::new(o.clone()),
        Box::new(e.clone()),
    )
    .expect("the program");
    let text = |t: &Text| {
        let t = String::from_utf8_lossy(&t.0.lock().expect("the text")).into_owned();
        t.replace(dir.to_str().expect("a plain name"), "<dir>")
            .replace("<dir>\\", "<dir>/")
    };
    Run {
        status,
        out: text(&o),
        err: text(&e),
        surface: std::fs::read(&out).ok().map(|b| numbers(&b)),
        depth: std::fs::read(&depth).ok(),
    }
}

/// The lines without the machine's time and memory.
fn steady(text: &str) -> String {
    text.split_inclusive('\n')
        .filter(|l| !l.starts_with("mris_inflate ") && !l.starts_with("inflation took"))
        .collect()
}

/// Two runs at once, each with names from a folder of its own.
#[test]
fn names_from_folders_of_their_own() {
    let folders = [folder(7, 3), folder(6, 2)];
    let whole = |k: usize| inflate(&folders[k].1, "-n 2", Fix, 1);
    let expected = [whole(0), whole(1)].map(|r| (r.surface, r.depth));
    std::thread::scope(|s| {
        for ((_, path), expected) in folders.iter().zip(&expected) {
            s.spawn(move || {
                for f in ["lh.out", "lh.sulc"] {
                    std::fs::remove_file(path.join(f)).expect("the first run's");
                }
                let name = path.to_str().expect("a plain name").as_bytes();
                let args = ["-n", "2", "lh.in", "lh.out"].map(|w| w.as_bytes().to_vec());
                let env = Environment::from_pairs([("OMP_NUM_THREADS", "3"), ("USER", "someone")]);
                let quiet = || Box::new(std::io::sink());
                let status = Here::at(name).expect("the folder").enter(|| {
                    larmorx_fs_surfaces::run("mris_inflate", &args, env, Fix, quiet(), quiet())
                });
                assert_eq!(status, Some(0));
                let read = |f| std::fs::read(path.join(f)).ok();
                assert_eq!(read("lh.out").map(|b| numbers(&b)), expected.0);
                assert_eq!(read("lh.sulc"), expected.1);
            });
        }
    });
    assert!(!Path::new("lh.out").exists() && !Path::new("lh.sulc").exists());
}

fn hash(r: &Run) -> String {
    let mut h = Sha256::new();
    h.update(r.status.to_le_bytes());
    h.update(steady(&r.out));
    h.update(steady(&r.err));
    for f in [&r.surface, &r.depth].into_iter().flatten() {
        h.update(f);
    }
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

fn folder(n: i32, noise: i32) -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().expect("a folder");
    let (at, faces) = surface(n, noise);
    std::fs::write(dir.path().join("lh.in"), file(&at, &faces)).expect("written");
    let path = dir.path().to_path_buf();
    (dir, path)
}

/// The cases: the surface's side and noise, the options, the hash.
const GOLDEN: &[(i32, i32, &str, &str)] = &[
    (
        7,
        3,
        "",
        "1a1445b854e41046d67f61d757b7cfc12fa6e75bdc4bbbd50b199940b9d53433",
    ),
    (
        7,
        3,
        "-no-save-sulc -n 3 -dist 0.3 -dt 0.5 -m 0.7",
        "db4007a4fac8d2b124017355c8af9b5def3aa8dd99cb78fbc8f00c763e824bf7",
    ),
    (
        7,
        3,
        "-n 2 -spring 0.2 -nspring 0.1 -tspring 0.3 -curv 0.2 -nbrs 3 -avgs 1 -mm",
        "c11cf6ab5e3efdc220a6f65b4b5e8e89412c852a708dfb4409d1a43a5e0a0acb",
    ),
    (
        7,
        3,
        "-n 1 -a 4 -lm -spring 0.1",
        "fa184e22bc3674880bcc4f1fc24847b0c79d700d72d74135dd6d9c18f8f68812",
    ),
    (
        7,
        3,
        "-n 2 -a 4 -sphere 0.3 -tspring 0.1",
        "14174f6bbcc2d3223b7618cf50cf2e8aee8eb726640e1d399fcf58c86ab52d4c",
    ),
    (
        7,
        3,
        "-explode 9",
        "e264035d31948b75fe8fae84daa6ffeb83d8b65aa232f55a3be89239de4be5d5",
    ),
    (
        7,
        3,
        "-explode 9 -n 0",
        "550dca6de1be6ca687b12440b06dabc904f478b17e295af9fe28cff34ac5ebaf",
    ),
    (
        33,
        2,
        "-n 2",
        "ab29ffe72d34d5e1d4a22656ed92a66946802448e7ce21d225d22bb19c78f538",
    ),
];

#[test]
fn golden() {
    let record = std::env::var_os("FS_SURFACES_GOLDEN_RECORD").is_some();
    let mut wrong = Vec::new();
    for (k, (n, noise, words, expected)) in GOLDEN.iter().enumerate() {
        let (_dir, at) = folder(*n, *noise);
        let r = inflate(&at, words, Reproduce, 2);
        let h = hash(&r);
        if let Some(dump) = std::env::var_os("FS_SURFACES_GOLDEN_DUMP") {
            let to = Path::new(&dump).join(format!("{k}"));
            std::fs::create_dir_all(&to).expect("a folder");
            for f in ["lh.in", "lh.out", "lh.sulc"] {
                let _ = std::fs::copy(at.join(f), to.join(f));
            }
            let said = [words, "\n=====\n", &r.out, "\n=====\n", &r.err].concat();
            std::fs::write(to.join("said"), said).expect("written");
        }
        if record {
            println!("GOLDEN {n} {noise} {words:?} {h}");
        } else if h != *expected {
            wrong.push(format!("{n} {noise} {words:?}: {h}"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// Recon-all's inflation is made in one pass over the neighbours a step; with `-angle`, which only the energies read, term by term: the same
/// numbers, over one patch of vertices and over two, for every number of threads and every vector width.
#[test]
fn two_ways_one_answer() {
    for (n, noise) in [(3, 2), (9, 6), (40, 3)] {
        let (_dir, at) = folder(n, noise);
        let term_by_term = inflate(&at, "-n 3 -angle 0.5", Fix, 2);
        assert_eq!(term_by_term.status, 0);
        for threads in [1, 3, 8] {
            for width in [Width::Ordinary, Width::Avx2, Width::Avx512] {
                wide::limit(width);
                let r = inflate(&at, "-n 3", Fix, threads);
                assert!(r.surface == term_by_term.surface, "{n} {threads} {width:?}");
                assert!(r.depth == term_by_term.depth, "{n} {threads} {width:?}");
                assert_eq!(steady(&r.out), steady(&term_by_term.out));
            }
        }
        wide::limit(Width::Avx512);
    }
}

/// A surface the fast way does not take: two vertices at one place, a vertex without a face, a number that is none.
#[test]
fn unusual_surfaces() {
    let (at, faces) = surface(4, 1);
    let mut double = at.clone();
    double[faces[0][0] as usize] = double[faces[0][1] as usize];
    let mut lone = at.clone();
    lone.push([1.0, 2.0, 3.0]);
    let mut none = at.clone();
    none[3][1] = f32::NAN;
    for (at, what) in [(double, "double"), (lone, "lone"), (none, "none")] {
        let dir = tempfile::tempdir().expect("a folder");
        std::fs::write(dir.path().join("lh.in"), file(&at, &faces)).expect("written");
        let a = inflate(dir.path(), "-n 2", Reproduce, 1);
        let b = inflate(dir.path(), "-n 2 -angle 0.5", Reproduce, 3);
        // (a position that is no number is refused by the reader)
        let status = if what == "none" { 251 } else { 0 };
        assert_eq!((a.status, b.status), (status, status), "{what}: {}", a.err);
        assert!(a.surface == b.surface && a.depth == b.depth, "{what}");
    }
}

/// FS-1305: a value that is missing: by default an error, the help and status 1; `reproduce`: FreeSurfer's crash.
#[test]
fn fs1305_a_value_missing() {
    for (mode, status) in [(Fix, 1), (Reproduce, 139)] {
        let (o, e) = (Text::default(), Text::default());
        let args = [b"-dist".to_vec()];
        let env = Environment::new();
        let r = larmorx_fs_surfaces::run(
            "mris_inflate",
            &args,
            env,
            mode,
            Box::new(o),
            Box::new(e.clone()),
        );
        assert_eq!(r, Some(status));
        let err = String::from_utf8_lossy(&e.0.lock().expect("the text")).into_owned();
        assert!(err.contains("FS-1305"), "{err}");
    }
}

/// FS-1308: a torn vertex loses all its links by default, every other one with `reproduce`: other counts, the same end (FS-1307).
#[test]
fn fs1308_the_tear() {
    let (_dir, at) = folder(5, 1);
    let (fix, reproduce) = (
        inflate(&at, "-explode 1", Fix, 1),
        inflate(&at, "-explode 1", Reproduce, 1),
    );
    assert_eq!((fix.status, reproduce.status), (1, 139));
    let line = |r: &Run| {
        r.out
            .lines()
            .find(|l| l.starts_with("euler"))
            .map(str::to_owned)
    };
    assert_eq!(
        line(&fix).as_deref(),
        Some("euler # = v-e+f = 2g-2: 0 - 0 + 0 = 0 --> 2 holes")
    );
    assert_ne!(line(&fix), line(&reproduce));
    for id in ["FS-1307", "FS-1308"] {
        assert!(fix.err.contains(id) && reproduce.err.contains(id));
    }
}
