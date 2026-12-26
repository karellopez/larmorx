// SPDX-License-Identifier: Apache-2.0
//! `mris_ca_label` on a tiny synthetic hemisphere (golden-style): an octahedron's sphere of 1,026 vertices with bumps, a
//! small atlas of two inputs on icosahedra of orders 2 and 1, made by whole numbers and plain arithmetic; the SHA-256 of
//! the annotation, of the probabilities and of the standard output without its time line, recorded on Linux x64 and
//! checked on every platform; the same bytes at 1, 2, 3 and 8 threads (rule 5) and in every copy the processor has.

use std::collections::HashMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use larmorx_core::defects::UpstreamDefects;
use larmorx_core::wide;
use larmorx_fs_atlas::cortex::{Options, run};
use larmorx_fs_atlas::mgh::Place;
use larmorx_fs_core::Environment;
use larmorx_fs_core::env::os_bytes;
use sha2::{Digest, Sha256};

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

type Point = [f64; 3];

fn unit(p: Point) -> Point {
    let far = (p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt();
    p.map(|v| v / far)
}

/// A closed surface's vertices on the unit sphere, its faces cut in four `times` times.
fn cut(
    mut at: Vec<Point>,
    mut faces: Vec<[usize; 3]>,
    times: usize,
) -> (Vec<Point>, Vec<[usize; 3]>) {
    at = at.into_iter().map(unit).collect();
    for _ in 0..times {
        let mut middle: HashMap<[usize; 2], usize> = HashMap::new();
        let mut next = Vec::new();
        for f in faces {
            let m = [0, 1, 2].map(|k| {
                let (a, b) = (f[k], f[(k + 1) % 3]);
                *middle.entry([a.min(b), a.max(b)]).or_insert_with(|| {
                    at.push(unit([0, 1, 2].map(|i| (at[a][i] + at[b][i]) / 2.0)));
                    at.len() - 1
                })
            });
            next.extend([
                [f[0], m[0], m[2]],
                [f[1], m[1], m[0]],
                [f[2], m[2], m[1]],
                m,
            ]);
        }
        faces = next;
    }
    (at, faces)
}

fn icosahedron(times: usize) -> (Vec<Point>, Vec<[usize; 3]>) {
    let g = (1.0 + 5f64.sqrt()) / 2.0;
    let at = vec![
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
    ];
    let faces = vec![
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
    ];
    cut(at, faces, times)
}

fn octahedron(times: usize) -> (Vec<Point>, Vec<[usize; 3]>) {
    let mut at = Vec::new();
    for a in 0..3 {
        for s in [1.0, -1.0] {
            let mut p = [0.0; 3];
            p[a] = s;
            at.push(p);
        }
    }
    let faces = vec![
        [0, 2, 4],
        [2, 1, 4],
        [1, 3, 4],
        [3, 0, 4],
        [2, 0, 5],
        [1, 2, 5],
        [3, 1, 5],
        [0, 3, 5],
    ];
    cut(at, faces, times)
}

/// An icosahedron's file.
fn tri(times: usize) -> String {
    let (at, faces) = icosahedron(times);
    let mut t = format!("{}\n", at.len());
    for (k, p) in at.iter().enumerate() {
        t.push_str(&format!("{} {:.6} {:.6} {:.6}\n", k + 1, p[0], p[1], p[2]));
    }
    t.push_str(&format!("{}\n", faces.len()));
    for (k, f) in faces.iter().enumerate() {
        t.push_str(&format!(
            "{} {} {} {}\n",
            k + 1,
            f[0] + 1,
            f[1] + 1,
            f[2] + 1
        ));
    }
    t
}

fn surface(at: &[Point], faces: &[[usize; 3]], far: impl Fn(usize) -> f64) -> Vec<u8> {
    let mut b = b"\xff\xff\xfemade\n\n".to_vec();
    put_i32(&mut b, at.len() as i32);
    put_i32(&mut b, faces.len() as i32);
    for (k, p) in at.iter().enumerate() {
        for v in p {
            put_f32(&mut b, (v * far(k)) as f32);
        }
    }
    for v in faces.iter().flatten() {
        put_i32(&mut b, *v as i32);
    }
    b
}

const COLOURS: [(&str, [i32; 3]); 6] = [
    ("unknown", [25, 5, 25]),
    ("corpuscallosum", [120, 70, 50]),
    ("red", [200, 20, 20]),
    ("green", [20, 200, 20]),
    ("blue", [20, 20, 200]),
    ("teal", [20, 120, 130]),
];

fn region(k: usize) -> i32 {
    let [r, g, b] = COLOURS[k].1;
    r + (g << 8) + (b << 16)
}

/// The region a place belongs to, and the next ones.
fn regions(p: Point) -> [usize; 3] {
    let first = if p[2] < -0.8 {
        0
    } else if p[0] > 0.3 {
        if p[1] > 0.0 { 2 } else { 3 }
    } else if p[0] < -0.4 {
        if p[2] > 0.1 { 4 } else { 5 }
    } else {
        1
    };
    [first, (first + 1) % 6, (first + 3) % 6]
}

/// A small atlas of two inputs.
fn atlas() -> Vec<u8> {
    let mut d = Draw(5);
    let mut b = Vec::new();
    for v in [0xabab_cdcd_u32 as i32, 2, 1, 2] {
        put_i32(&mut b, v);
    }
    for (name, averages) in [("mean_curvature\0", 2), ("sulc\0", 0)] {
        put_i32(&mut b, i32::from(averages == 0));
        put_i32(&mut b, name.len() as i32);
        b.extend_from_slice(name.as_bytes());
        put_i32(&mut b, averages);
        put_i32(&mut b, 0);
    }
    for (k, p) in icosahedron(1).0.into_iter().enumerate() {
        put_i32(&mut b, 3);
        put_i32(&mut b, 60);
        for (rank, r) in regions(p).into_iter().enumerate() {
            put_i32(&mut b, region(r));
            // (one class of few examples, one without a spread)
            put_i32(
                &mut b,
                if k % 9 == 4 && rank == 1 {
                    2
                } else {
                    20 + d.below(30)
                },
            );
            let m = |d: &mut Draw| f64::from(d.below(40) - 20) / 100.0;
            let (a, c) = (m(&mut d) + 0.05 * r as f64, m(&mut d) * 3.0);
            b.extend_from_slice(format!("1 2 1\n{a:+.6}  \n{c:+.6}  \n").as_bytes());
            let (s, t) = (
                0.02 + f64::from(d.below(20)) / 1000.0,
                0.2 + f64::from(d.below(20)) / 100.0,
            );
            let u = if k == 7 && rank == 2 {
                (s * t).sqrt()
            } else {
                0.01
            };
            b.extend_from_slice(
                format!("1 2 2\n{s:+.6}  {u:+.6}  \n{u:+.6}  {t:+.6}  \n").as_bytes(),
            );
        }
    }
    for p in icosahedron(2).0 {
        let all = regions(p);
        put_i32(&mut b, 3);
        put_i32(&mut b, 40);
        for (r, prior) in all.into_iter().zip([0.625f32, 0.25, 0.125]) {
            put_i32(&mut b, region(r));
            put_f32(&mut b, prior);
            for direction in 0..4 {
                let seen = if direction % 2 == 0 { 3 } else { 0 };
                put_i32(&mut b, 6 * seen);
                put_i32(&mut b, seen);
                for (k, o) in all.into_iter().enumerate().take(seen as usize) {
                    put_i32(&mut b, region(o));
                    let own = if o == r { 0.5 } else { 0.125 };
                    put_f32(&mut b, own + 0.0625 * ((k + direction) % 3) as f32);
                }
            }
        }
    }
    for v in [1, -2, COLOURS.len() as i32, 5] {
        put_i32(&mut b, v);
    }
    b.extend_from_slice(b"made\0");
    put_i32(&mut b, COLOURS.len() as i32);
    for (k, (name, c)) in COLOURS.into_iter().enumerate() {
        put_i32(&mut b, k as i32);
        put_i32(&mut b, name.len() as i32 + 1);
        b.extend_from_slice(name.as_bytes());
        b.push(0);
        for v in c.into_iter().chain([0]) {
            put_i32(&mut b, v);
        }
    }
    b
}

/// A folder of its own, taken away at the end.
struct Folder(PathBuf);
impl Folder {
    fn new(name: &str) -> Folder {
        Folder::below(Path::new(env!("CARGO_TARGET_TMPDIR")), name)
    }

    fn below(place: &Path, name: &str) -> Folder {
        let d = place.join(format!("cortex-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        for f in ["home/lib/bem", "s/surf", "s/label", "s/mri"] {
            std::fs::create_dir_all(d.join(f)).expect("a folder");
        }
        let write = |f: &str, b: &[u8]| std::fs::write(d.join(f), b).expect("a file");
        for k in 0..3 {
            write(&format!("home/lib/bem/ic{k}.tri"), tri(k).as_bytes());
        }
        let (at, faces) = octahedron(4);
        let mut draw = Draw(11);
        let bumps: Vec<f64> = at
            .iter()
            .map(|p| {
                40.0 + 6.0 * p[0] * p[1]
                    + 5.0 * p[2] * p[2] * p[0]
                    + f64::from(draw.below(100)) / 80.0
            })
            .collect();
        write("s/surf/lh.smoothwm", &surface(&at, &faces, |k| bumps[k]));
        write("s/surf/lh.sphere.reg", &surface(&at, &faces, |_| 100.0));
        let mut sulc = vec![0xff; 3];
        for v in [at.len() as i32, faces.len() as i32, 1] {
            put_i32(&mut sulc, v);
        }
        for p in &at {
            put_f32(
                &mut sulc,
                (p[0] * p[2] + 0.3 * p[1]) as f32 + draw.below(30) as f32 / 100.0,
            );
        }
        write("s/surf/lh.sulc", &sulc);
        write("atlas.gcs", &atlas());
        let inside: Vec<String> = (0..at.len())
            .filter(|&k| at[k][2] > -0.7)
            .map(|k| format!("{k} 0 0 0 0\n"))
            .collect();
        let label = format!(
            "#!ascii label  , from subject s vox2ras=TkReg\n{}\n{}",
            inside.len(),
            inside.concat()
        );
        write("s/label/lh.cortex.label", label.as_bytes());
        // the structures around the midline, two millimetres a voxel
        let mut aseg = Vec::new();
        for v in [1, 64, 64, 64, 1, 0, 0] {
            put_i32(&mut aseg, v);
        }
        aseg.extend_from_slice(&1i16.to_be_bytes());
        for v in [
            2.0, 2.0, 2.0, -1.0, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0,
        ] {
            put_f32(&mut aseg, v);
        }
        aseg.resize(284, 0);
        for k in 0..64 * 64 * 64 {
            let (x, y, z) = (k % 64, k / 64 % 64, k / 4096);
            aseg.push(if x < 14 && y > 30 {
                4
            } else if x > 46 && z < 30 {
                253
            } else {
                0
            });
        }
        write("s/mri/aseg.mgh", &aseg);
        Folder(d)
    }
}
impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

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

/// The status, the standard output without its times, the standard error.
fn call(d: &Path, args: &[&str], threads: usize, mode: UpstreamDefects) -> (i32, String, String) {
    let argv: Vec<Vec<u8>> = std::iter::once("mris_ca_label")
        .chain(args.iter().copied())
        .map(|a| a.as_bytes().to_vec())
        .collect();
    let mut env = Environment::default();
    let home = d.join("home");
    env.set(b"FREESURFER_HOME", &os_bytes(home.as_os_str()));
    let options = Options {
        mode,
        threads: Some(threads),
        place: Place(Some(d.to_path_buf())),
    };
    let (out, err) = (Text::default(), Text::default());
    let status = run(
        &argv,
        env,
        &options,
        Box::new(out.clone()),
        Box::new(err.clone()),
    );
    let text = |t: &Text| {
        let b = t.0.lock().expect("the text").clone();
        let s = String::from_utf8_lossy(&b).replace(d.to_str().expect("a name"), "<folder>");
        s.replace('\\', "/")
            .lines()
            .filter(|l| !l.starts_with("classification took"))
            .map(|l| format!("{l}\n"))
            .collect::<String>()
    };
    (status, text(&out), text(&err))
}

const RECON: &[&str] = &[
    "-sdir",
    "./.",
    "-l",
    "s/label/lh.cortex.label",
    "-aseg",
    "s/mri/aseg.mgh",
    "-seed",
    "1234",
    "-p",
    "./p.mgh",
    "s",
    "lh",
    "lh.sphere.reg",
    "./atlas.gcs",
    "./o.annot",
];

fn sha(b: &[u8]) -> String {
    Sha256::digest(b)
        .iter()
        .map(|v| format!("{v:02x}"))
        .collect()
}

/// The numbers of the probabilities (what follows them names the user and the hour).
fn voxels(b: &[u8]) -> &[u8] {
    &b[..284 + 1026 * 3 * 4]
}

#[test]
fn the_same_bytes_on_every_platform() {
    let d = Folder::new("golden");
    let got = [UpstreamDefects::Reproduce, UpstreamDefects::Fix].map(|mode| {
        let (status, out, err) = call(&d.0, RECON, 2, mode);
        assert_eq!(status, 0, "{err}");
        if std::env::var_os("LARMORX_RECORD").is_some() {
            println!("{out}{err}");
        }
        let read = |f: &str| std::fs::read(d.0.join(f)).expect(f);
        [
            sha(&read("o.annot")),
            sha(voxels(&read("p.mgh"))),
            sha(out.as_bytes()),
        ]
    });
    // (no two likelihoods of this atlas lie within one unit: FS-1685 changes nothing)
    let golden = [
        "0ff382d3f445463fcd59dc8618da51830fa19542be0b28cfa801d1bf890f1f6d",
        "6acc12ac6192d0a09bf351ddc6c35796ea69ce4b6710df3d05795dcd6db797e5",
        "52dc93b3b3081ed50c30eefebbbeb9581a6f4d26b5c6fecafbb927cd2cf1e804",
    ];
    if std::env::var_os("LARMORX_RECORD").is_some() {
        println!("{got:#?}");
        return;
    }
    assert_eq!(got, [golden, golden].map(|g| g.map(str::to_owned)));
}

#[test]
fn the_same_bytes_at_any_thread_count_and_width() {
    let d = Folder::new("threads");
    let mut first = None;
    let widths = [
        wide::Width::Avx512,
        wide::Width::Avx2,
        wide::Width::Ordinary,
    ];
    for (threads, width) in [1, 2, 3, 8].into_iter().zip(widths.into_iter().cycle()) {
        wide::limit(width);
        let (status, out, err) = call(&d.0, RECON, threads, UpstreamDefects::Fix);
        assert_eq!(status, 0, "{err}");
        let read = |f: &str| std::fs::read(d.0.join(f)).expect(f);
        let got = (read("o.annot"), voxels(&read("p.mgh")).to_vec(), out);
        let first = first.get_or_insert_with(|| got.clone());
        assert!(*first == got, "{threads} threads, {width:?}");
    }
    wide::limit(wide::Width::Avx512);
}

#[test]
fn an_annotation_read_again_keeps_its_regions() {
    let d = Folder::new("again");
    let (status, _, err) = call(&d.0, RECON, 2, UpstreamDefects::Fix);
    assert_eq!(status, 0, "{err}");
    let again = [
        "-sdir",
        "./.",
        "-r",
        "./o.annot",
        "-f",
        "0",
        "-seed",
        "3",
        "s",
        "lh",
        "lh.sphere.reg",
        "./atlas.gcs",
        "./b.annot",
    ];
    let (status, out, err) = call(&d.0, &again, 2, UpstreamDefects::Fix);
    assert_eq!(status, 0, "{err}");
    assert!(
        out.contains("0 filter iterations complete (0 requested, 0 changed)"),
        "{out}"
    );
    let read = |f: &str| std::fs::read(d.0.join(f)).expect(f);
    assert!(read("o.annot") == read("b.annot"));
}

/// Whole names in the system's own form (on Windows with a drive and `\` alone, as Python writes them): every file is
/// found there and written there, and what is in them is what short names give.
#[test]
fn whole_names_are_files_and_no_subjects() {
    // (the target's folder can be another system's, where the test is built for Windows on Linux)
    let d = Folder::below(&std::env::temp_dir(), "whole");
    let whole = |parts: &[&str]| {
        let mut name = d.0.clone();
        name.extend(parts);
        let name = name.to_str().expect("a name");
        name.replace('/', std::path::MAIN_SEPARATOR_STR)
    };
    let sphere = whole(&["s", "surf", "lh.sphere.reg"]);
    let (atlas, first) = (whole(&["atlas.gcs"]), whole(&["first.annot"]));
    let subject = [
        "-sdir",
        &whole(&[]),
        "-l",
        &whole(&["s", "label", "lh.cortex.label"]),
        "-aseg",
        &whole(&["s", "mri", "aseg.mgh"]),
        "-seed",
        "1234",
    ];
    let read = |f: &str| std::fs::read(d.0.join(f)).expect(f);
    for mode in [UpstreamDefects::Reproduce, UpstreamDefects::Fix] {
        let (status, _, err) = call(&d.0, RECON, 2, mode);
        assert_eq!(status, 0, "{err}");
        let short = (read("o.annot"), voxels(&read("p.mgh")).to_vec());
        let chances = whole(&["chances.mgh"]);
        let ends = ["-p", &chances, "s", "lh", &sphere, &atlas, &first];
        let (status, _, err) = call(&d.0, &[&subject[..], &ends].concat(), 2, mode);
        assert_eq!(status, 0, "{err}");
        assert!(!err.contains("FS-1696"), "{err}");
        let got = (read("first.annot"), voxels(&read("chances.mgh")).to_vec());
        assert!(got == short, "other bytes than with short names");
        // read again, without a pass over it
        let again = whole(&["again.annot"]);
        let ends = ["-r", &first, "-f", "0", "s", "lh", &sphere, &atlas, &again];
        let (status, _, err) = call(&d.0, &[&subject[..2], &ends].concat(), 2, mode);
        assert_eq!(status, 0, "{err}");
        assert!(read("again.annot") == short.0);
        for f in ["o.annot", "first.annot", "again.annot", "chances.mgh"] {
            std::fs::remove_file(d.0.join(f)).expect(f);
        }
    }
    // nothing in the subject's folder of labels
    let labels: Vec<_> = std::fs::read_dir(d.0.join("s/label"))
        .expect("a folder")
        .map(|f| f.expect("a file").file_name())
        .collect();
    assert_eq!(labels, ["lh.cortex.label"]);
}

#[test]
fn an_atlas_that_ends_early_is_refused() {
    let d = Folder::new("early");
    let whole = std::fs::read(d.0.join("atlas.gcs")).expect("the atlas");
    std::fs::write(d.0.join("cut.gcs"), &whole[..whole.len() / 2]).expect("a file");
    let args = [
        "-sdir",
        "./.",
        "-seed",
        "1",
        "s",
        "lh",
        "lh.sphere.reg",
        "./cut.gcs",
        "./x.annot",
    ];
    let (status, _, err) = call(&d.0, &args, 1, UpstreamDefects::Fix);
    assert_eq!(status, 251, "{err}");
    assert!(
        err.contains("the file ends early") && err.contains("FS-1682"),
        "{err}"
    );
    assert!(!d.0.join("x.annot").exists());
    let (status, _, _) = call(&d.0, &args, 1, UpstreamDefects::Reproduce);
    assert_eq!(status, 139);
}
