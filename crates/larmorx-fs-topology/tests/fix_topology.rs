// SPDX-License-Identifier: Apache-2.0
//! `mris_fix_topology` on small balls with a handle and a fold: FreeSurfer's corrected surface in `reproduce`, one answer for every number
//! of threads, on every platform (the hashes were recorded on Linux x64; the official program gives the same surfaces: `README.md` of
//! `validation/investigations/freesurfer-cleanroom-topology/`), and the messages of calls that go wrong.

use std::io::Write;
use std::path::Path;
use std::sync::{Arc, Mutex};

use larmorx_core::defects::UpstreamDefects::{self, Fix, Reproduce};
use larmorx_fs_core::Environment;
use sha2::{Digest, Sha256};

#[derive(Clone, Default)]
struct Text(Arc<Mutex<Vec<u8>>>);

impl Text {
    fn get(&self) -> String {
        String::from_utf8_lossy(&self.0.lock().expect("the text")).into_owned()
    }
}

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

/// An octahedron of side `n` cut into triangles and blown up to a ball of 100 mm.
fn ball(n: i32) -> Shape {
    let mut number = std::collections::HashMap::new();
    let mut at = Vec::new();
    let mut of = |p: [i32; 3]| {
        *number.entry(p).or_insert_with(|| {
            let q = p.map(|c| c as f32);
            let l = (q[0] * q[0] + q[1] * q[1] + q[2] * q[2]).sqrt();
            at.push(q.map(|c| c * (100.0 / l)));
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

fn write_surface(path: &Path, at: &[[f32; 3]], faces: &[[u32; 3]]) {
    let mut b = b"\xff\xff\xfecreated by larmorx\n\n".to_vec();
    b.extend((at.len() as i32).to_be_bytes());
    b.extend((faces.len() as i32).to_be_bytes());
    b.extend(at.iter().flatten().flat_map(|v| v.to_be_bytes()));
    b.extend(faces.iter().flatten().flat_map(|v| v.to_be_bytes()));
    std::fs::write(path, b).expect("a surface");
}

/// A volume of 32 x 32 x 32 bytes, 1 mm each, its middle at 0.
fn write_volume(path: &Path, voxel: impl Fn([f32; 3], u32) -> u8) {
    let mut b = Vec::new();
    for n in [1i32, 32, 32, 32, 1, 0, 0] {
        b.extend(n.to_be_bytes());
    }
    b.extend(1i16.to_be_bytes());
    let geometry = [
        1f32, 1.0, 1.0, -1.0, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0,
    ];
    b.extend(geometry.iter().flat_map(|v| v.to_be_bytes()));
    b.resize(284, 0);
    let mut state = 5u32;
    for z in 0..32 {
        for y in 0..32 {
            for x in 0..32 {
                state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                b.push(voxel(
                    [16 - x, z - 16, 16 - y].map(|c| c as f32),
                    state >> 24,
                ));
            }
        }
    }
    std::fs::write(path, b).expect("a volume");
}

/// A subject's folder: a ball of side `n` with a tube of six triangles between two of its faces and, on the sphere, two vertices in each
/// other's place.
fn subject(dir: &Path, n: i32) {
    let (mut sphere, mut faces) = ball(n);
    // the tube: between a face and the nearest one that shares no corner with it
    let middle = |t: &[u32; 3]| -> [f32; 3] {
        let q = t.map(|v| sphere[v as usize]);
        std::array::from_fn(|k| q[0][k] + q[1][k] + q[2][k])
    };
    let far = |a: [f32; 3], b: [f32; 3]| (0..3).map(|k| (a[k] - b[k]) * (a[k] - b[k])).sum::<f32>();
    let one = faces.len() / 3;
    let m = middle(&faces[one]);
    let other = (0..faces.len())
        .filter(|&f| !faces[f].iter().any(|v| faces[one].contains(v)))
        .min_by(|&a, &b| far(middle(&faces[a]), m).total_cmp(&far(middle(&faces[b]), m)))
        .expect("another face");
    let (a, b) = (faces[one], faces[other]);
    faces.retain(|t| *t != a && *t != b);
    let b = [b[0], b[2], b[1]];
    for k in 0..3 {
        let j = (k + 1) % 3;
        faces.push([a[k], a[j], b[k]]);
        faces.push([a[j], b[j], b[k]]);
    }
    // whole numbers decide the dents
    let size = |scale: f32, dent: f32| -> Vec<[f32; 3]> {
        let grown = |(v, q): (usize, &[f32; 3])| {
            let k = (v * 7 % 11) as f32 / 5.0 - 1.0;
            q.map(|c| c * (scale + dent * k) / 100.0)
        };
        sphere.iter().enumerate().map(grown).collect()
    };
    let (original, inflated) = (size(10.0, 0.5), size(13.5, 0.0));
    for d in ["s/surf", "s/mri"] {
        std::fs::create_dir_all(dir.join(d)).expect("a folder");
    }
    let last = faces[faces.len() - 40];
    sphere.swap(last[0] as usize, last[1] as usize);
    write_surface(&dir.join("s/surf/lh.qsphere.nofix"), &sphere, &faces);
    write_surface(&dir.join("s/surf/lh.orig.nofix"), &original, &faces);
    write_surface(&dir.join("s/surf/lh.inflated.nofix"), &inflated, &faces);
    let radius = |p: [f32; 3]| (p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt();
    write_volume(&dir.join("s/mri/brain.mgh"), |p, noise| {
        let r = radius(p);
        let v = if r < 10.0 {
            110.0
        } else {
            (110.0 - 14.0 * (r - 10.0)).max(0.0)
        };
        (v as u32 + noise % 9) as u8
    });
    write_volume(&dir.join("s/mri/wm.mgh"), |p, _| {
        if radius(p) < 10.0 { 110 } else { 0 }
    });
}

/// recon-all's call but for the volumes' names, with fewer patches and generations.
const CALL: &str = "-nomgz -brain brain.mgh -wm wm.mgh -sphere qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out orig.premesh -ga -seed 1234";

/// A run in a folder: its status, its two streams.
fn fix(dir: &Path, words: &str, mode: UpstreamDefects, threads: usize) -> (i32, String, String) {
    let mut env = Environment::new();
    env.set(b"OMP_NUM_THREADS", threads.to_string().as_bytes());
    env.set(b"SURFER_SIDEDOOR", b"1");
    env.set(b"SUBJECTS_DIR", dir.display().to_string().as_bytes());
    let (out, err) = (Text::default(), Text::default());
    let args: Vec<Vec<u8>> = words
        .split_whitespace()
        .map(|w| w.as_bytes().to_vec())
        .collect();
    let (o, e) = (Box::new(out.clone()), Box::new(err.clone()));
    let status = larmorx_fs_topology::run("mris_fix_topology", &args, env, mode, o, e);
    (status.expect("a program"), out.get(), err.get())
}

/// The hash of a file's numbers: what stands behind a surface's first two lines, up to its last face, or a whole file.
fn hash(path: &Path) -> String {
    let b = std::fs::read(path).expect("a file");
    let numbers = if b.starts_with(b"\xff\xff\xfe") {
        let start = b.windows(2).position(|w| w == b"\n\n").expect("a surface") + 2;
        let word = |i: usize| i32::from_be_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]) as usize;
        let (n, m) = (word(start), word(start + 4));
        &b[start..start + 8 + 12 * (n + m)]
    } else {
        &b[..]
    };
    let d = Sha256::digest(numbers);
    d.iter().take(8).map(|b| format!("{b:02x}")).collect()
}

/// Every platform's surfaces: recorded on Linux x64.
#[test]
fn one_surface_for_every_number_of_threads() {
    let mut wrong = Vec::new();
    for (n, words, mode, want) in [
        (
            6,
            "-patches 4 -niters 3",
            Reproduce,
            "40982f5091029c17 a20cfc1709005f04 35af97a1757e4b12 059967ee5794b4a2",
        ),
        (
            6,
            "-patches 4 -niters 3",
            Fix,
            "40982f5091029c17 a20cfc1709005f04 35af97a1757e4b12 059967ee5794b4a2",
        ),
        (
            9,
            "-niters 12",
            Reproduce,
            "0e914c2daab89bab 815873a73625010f d739997ba051cec9 0f8e81977639ab81",
        ),
        (
            9,
            "-patches 5 -smooth 1 -niters 2 -int",
            Reproduce,
            "5881a136f677fae8 815873a73625010f d739997ba051cec9 0f8e81977639ab81",
        ),
        (
            9,
            "-patches 5 -select 0 -eliminate 0 -generations 2",
            Fix,
            "cd3748ae8eb2a22b 815873a73625010f d739997ba051cec9 0f8e81977639ab81",
        ),
    ] {
        let mut first: Option<(String, String)> = None;
        for threads in [1, 3] {
            let dir = tempfile::tempdir().expect("a folder");
            subject(dir.path(), n);
            let (status, out, err) = fix(
                dir.path(),
                &format!("{CALL} -verbose_low {words} s lh"),
                mode,
                threads,
            );
            assert_eq!(status, 0, "{out}{err}");
            let surf = dir.path().join("s/surf");
            let names = [
                "orig.premesh",
                "defect_labels",
                "defect_borders",
                "defect_chull",
            ];
            let got = names.map(|f| hash(&surf.join(format!("lh.{f}")))).join(" ");
            let told = err
                .lines()
                .filter(|l| l.starts_with("generation") || l.starts_with("fll"))
                .collect::<Vec<_>>()
                .join("\n");
            if let Some((g, t)) = &first {
                assert_eq!((g, t), (&got, &told), "{n} {words}: {threads} threads");
            }
            if let Ok(to) = std::env::var("LARMORX_KEEP_TOPOLOGY") {
                let to = Path::new(&to).join(format!("{n}-{}", words.replace(' ', "")));
                std::fs::create_dir_all(&to).expect("a folder");
                subject(&to, n);
                std::fs::write(
                    to.join("ours.txt"),
                    format!("{words}\n{mode:?}\n{got}\n{err}\n{out}"),
                )
                .expect("a note");
            }
            first = Some((got, told));
        }
        let got = first.expect("a run").0;
        if got != want {
            wrong.push(format!("{n} {words} {mode:?}: {got}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Calls that go wrong end with a message.
#[test]
fn what_is_missing_is_told() {
    let dir = tempfile::tempdir().expect("a folder");
    subject(dir.path(), 6);
    for (words, status, on_err) in [
        ("", 1, ""),
        ("-ga s", 1, "the hemisphere is missing"),
        ("-ga -seed", 1, "option -seed needs a value"),
        ("-nonsense s lh", 1, "unknown option -nonsense"),
        ("-ga -mgz s rh", 1, "could not read input surface"),
        ("-ga -brain none s lh", 1, "could not read brain volume"),
        (
            "s lh",
            1,
            "does not do a search other than the genetic one (-ga) yet",
        ),
        ("-ga -smooth 0 s lh", 1, "this form of -smooth"),
        (
            "-ga -sphere_smooth -2 s lh",
            1,
            "-sphere_smooth needs a number of 0 or more",
        ),
    ] {
        let (got, out, err) = fix(dir.path(), words, Fix, 1);
        assert!(got != 0 && status != 0, "{words}: {got} {out}{err}");
        assert!(err.contains(on_err), "{words}: {err}");
    }
}
