// SPDX-License-Identifier: Apache-2.0
//! `mris_sphere` on small folded surfaces: one sphere for every number of threads, every vector width and every platform (the hashes were
//! recorded on Linux x64), no face turned over, and what the open comparison
//! (`validation/investigations/freesurfer-mris-sphere-compare/`) does not reach. How far the spheres are from FreeSurfer's is judged there,
//! on heads: a program-level clean room has no number of FreeSurfer's to repeat.

use std::io::Write;
use std::path::Path;
use std::sync::{Arc, Mutex};

use larmorx_core::defects::UpstreamDefects::{self, Fix, Reproduce};
use larmorx_core::wide;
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

type Shape = (Vec<[f32; 3]>, Vec<[u32; 3]>);

/// An octahedron of side `n` cut into triangles and blown up to a ball of 60 mm, with dents of `dent` mm.
fn ball(n: i32, dent: f32) -> Shape {
    let mut number = std::collections::HashMap::new();
    let mut at = Vec::new();
    let mut of = |p: [i32; 3]| {
        *number.entry(p).or_insert_with(|| {
            let q = p.map(|c| c as f32);
            let l = (q[0] * q[0] + q[1] * q[1] + q[2] * q[2]).sqrt();
            // (whole numbers decide the dents: no function that differs between machines)
            let k = (p[0] * 7 + p[1] * 13 + p[2] * 29).rem_euclid(11) as f32 / 5.0 - 1.0;
            let r = 60.0 + dent * k;
            at.push(q.map(|c| c * (r / l)));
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

fn write(path: &Path, (at, faces): &Shape) {
    let mut b = b"\xff\xff\xfecreated by larmorx\n\n".to_vec();
    b.extend((at.len() as i32).to_be_bytes());
    b.extend((faces.len() as i32).to_be_bytes());
    b.extend(at.iter().flatten().flat_map(|v| v.to_be_bytes()));
    b.extend(faces.iter().flatten().flat_map(|v| v.to_be_bytes()));
    std::fs::write(path, b).expect("a surface");
}

/// The positions in a surface file.
fn positions(path: &Path) -> Vec<[f32; 3]> {
    let b = std::fs::read(path).expect("a sphere");
    let start = b
        .windows(2)
        .position(|w| w == b"\n\n")
        .expect("a triangle file")
        + 2;
    let word = |i: usize| [b[i], b[i + 1], b[i + 2], b[i + 3]];
    let n = i32::from_be_bytes(word(start)) as usize;
    (0..n)
        .map(|v| [0, 1, 2].map(|k| f32::from_be_bytes(word(start + 8 + 12 * v + 4 * k))))
        .collect()
}

/// A folder with a surface to spread and the original one.
fn folder(inflated: &Shape, original: &Shape) -> tempfile::TempDir {
    let dir = tempfile::tempdir().expect("a folder");
    write(&dir.path().join("lh.inflated"), inflated);
    write(&dir.path().join("lh.smoothwm"), original);
    dir
}

/// A run in a folder: its status, its two streams.
fn sphere(dir: &Path, words: &str, mode: UpstreamDefects, threads: usize) -> (i32, String, String) {
    with(dir, words, mode, threads, false)
}

/// The same, the energies told or not.
fn with(
    dir: &Path,
    words: &str,
    mode: UpstreamDefects,
    threads: usize,
    told: bool,
) -> (i32, String, String) {
    let mut env = Environment::new();
    if told {
        env.set(b"FREESURFER_logSSE", b"1");
    }
    env.set(b"OMP_NUM_THREADS", threads.to_string().as_bytes());
    env.set(b"SURFER_SIDEDOOR", b"1");
    let (out, err) = (Text::default(), Text::default());
    let args: Vec<Vec<u8>> = words
        .split_whitespace()
        .map(|w| w.replace('@', &format!("{}/", dir.display())).into_bytes())
        .collect();
    let streams = [&out, &err].map(|t| Box::new(t.clone()));
    let [a, b] = streams;
    let status = larmorx_fs_surfaces::run("mris_sphere", &args, env, mode, a, b);
    let text = |t: &Text| String::from_utf8_lossy(&t.0.lock().expect("the text")).into_owned();
    (status.expect("the program"), text(&out), text(&err))
}

fn hash(at: &[[f32; 3]]) -> String {
    let mut h = Sha256::new();
    for v in at.iter().flatten() {
        h.update(v.to_le_bytes());
    }
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

/// The faces turned over on a sphere.
fn folded(at: &[[f32; 3]], faces: &[[u32; 3]]) -> usize {
    let turned = |f: &&[u32; 3]| {
        let [a, b, c] = f.map(|v| at[v as usize].map(f64::from));
        let n = [
            b[1] * c[2] - b[2] * c[1],
            b[2] * c[0] - b[0] * c[2],
            b[0] * c[1] - b[1] * c[0],
        ];
        a[0] * n[0] + a[1] * n[1] + a[2] * n[2] < 0.0
    };
    faces.iter().filter(turned).count()
}

const GOLDEN: [(&str, &str); 3] = [
    (
        "-seed 1234 @lh.inflated @lh.out",
        "5c110d17e45836155da370bb2d0f648074fd47b2f1e2394fbcd3d59e2bf20691",
    ),
    (
        "-seed 7 -remove_negative 0 @lh.inflated @lh.out",
        "b9d73aa9f7db639fd4edb723574d2d2213cb2e5bf55d66a06b792e25ea5c825e",
    ),
    (
        "-q -p 6 -a 128 -seed 1234 @lh.inflated @lh.out",
        "e8a4a5c926118f5e2ebe050752c87f42c237289a7ef733455e74313f27ebaaf8",
    ),
];

#[test]
fn golden() {
    let (inflated, original) = (ball(14, 6.0), ball(14, 14.0));
    let mut wrong = Vec::new();
    for (words, expected) in GOLDEN {
        let dir = folder(&inflated, &original);
        for (k, threads) in [1, 3].into_iter().enumerate() {
            let (status, out, err) = sphere(dir.path(), words, Fix, threads);
            assert_eq!(status, 0, "{out}{err}");
            let at = positions(&dir.path().join("lh.out"));
            for p in &at {
                let r = p
                    .iter()
                    .map(|&c| f64::from(c) * f64::from(c))
                    .sum::<f64>()
                    .sqrt();
                assert!((r - 100.0).abs() < 1e-3, "{p:?}");
            }
            if words.starts_with("-seed 1234") {
                assert_eq!(folded(&at, &inflated.1), 0);
            }
            let h = hash(&at);
            if h != expected {
                wrong.push(format!("{words}, {threads} threads: {h}"));
            }
            assert!(k > 0 || out.contains("mris_sphere done"), "{out}");
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// With `reproduce` recon-all's two calls give FreeSurfer's own sphere: the one that a call which asks for the energies gives, and not the
/// engine's.
#[test]
fn reproduce_is_exact() {
    let dir = folder(&ball(6, 5.0), &ball(6, 9.0));
    let run = |words: &str, mode, told: bool| {
        let words = format!("{words} @lh.inflated @lh.out");
        let (status, out, _) = with(dir.path(), &words, mode, 2, told);
        assert_eq!(status, 0, "{out}");
        (hash(&positions(&dir.path().join("lh.out"))), out)
    };
    for words in ["-seed 1234 -a 16", "-q -p 6 -a 16 -seed 1234"] {
        let (exact, quiet) = run(words, Reproduce, false);
        let (told, energies) = run(words, Fix, true);
        let (fast, _) = run(words, Fix, false);
        assert_eq!(exact, told, "{words}");
        assert_ne!(exact, fast, "{words}");
        assert!(energies.contains("logSSE") && !quiet.contains("logSSE"));
    }
}

/// Every vector width gives the same sphere.
#[test]
fn every_width_one_answer() {
    let dir = folder(&ball(9, 5.0), &ball(9, 9.0));
    let widest = wide::width();
    let mut all = Vec::new();
    for width in wide::widths() {
        wide::limit(width);
        let (status, ..) = sphere(dir.path(), "-seed 3 @lh.inflated @lh.out", Fix, 1);
        assert_eq!(status, 0);
        all.push(hash(&positions(&dir.path().join("lh.out"))));
    }
    wide::limit(widest);
    assert!(all.windows(2).all(|w| w[0] == w[1]), "{all:?}");
}

/// A pocket of faces behind an edge two of them share twice has no area on a sphere: it is laid flat, and nothing else is touched.
#[test]
fn a_pocket_behind_a_double_edge() {
    let pocket = |(mut at, mut faces): Shape| {
        let [a, b, _] = faces[0];
        let c = at.len() as u32;
        let (p, q) = (at[a as usize], at[b as usize]);
        at.push(std::array::from_fn(|k| (p[k] + q[k]) * 0.52));
        faces.extend([[a, b, c], [b, a, c]]);
        (at, faces)
    };
    let (inflated, original) = (pocket(ball(10, 4.0)), pocket(ball(10, 8.0)));
    let dir = folder(&inflated, &original);
    let (status, out, _) = sphere(dir.path(), "-seed 1 @lh.inflated @lh.out", Fix, 2);
    assert_eq!(status, 0, "{out}");
    let at = positions(&dir.path().join("lh.out"));
    assert!(folded(&at, &inflated.1) <= 1);
}

/// What cannot be done, and how the program ends.
#[test]
fn ends() {
    let dir = folder(&ball(6, 2.0), &ball(6, 3.0));
    let run = |words: &str, mode| sphere(dir.path(), words, mode, 1);
    // the output cannot be made
    let lost = "-q @lh.inflated @no/lh.out";
    assert_eq!((run(lost, Fix).0, run(lost, Reproduce).0), (1, 0));
    assert!(run(lost, Fix).1.ends_with("mris_sphere done\n"));
    // no value, no surface, no original, an option that is not there
    assert_eq!((run("-a", Fix).0, run("-a", Reproduce).0), (1, 139));
    assert_eq!(run("@lh.none @lh.out", Fix).0, 255);
    let (status, _, err) = run("-O pial @lh.inflated @lh.out", Fix);
    assert_eq!(status, 1);
    assert!(err.contains("could not read surface file pial"), "{err}");
    assert_eq!(
        run("-zzz @lh.inflated @lh.out", Fix).2,
        "unknown option -zzz\n"
    );
    // the expansion: without its steps, or FreeSurfer's crash
    let expand = "-expand 0.1 -q -in 2 -n 1 -a 0 @lh.inflated @lh.out";
    assert_eq!((run(expand, Fix).0, run(expand, Reproduce).0), (0, 139));
    assert_eq!(run("@lh.inflated", Fix).0, 1);
    // the seed from the variable, or none
    let (_, out, err) = run("@lh.inflated @lh.out", Fix);
    assert!(
        err.contains("seed not set") && out.contains("current seed -1\n"),
        "{out}{err}"
    );
}
