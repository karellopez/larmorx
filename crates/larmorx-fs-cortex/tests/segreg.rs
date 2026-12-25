// SPDX-License-Identifier: Apache-2.0
//! `mri_segreg` on a subject made with whole numbers: the hashes of what FreeSurfer's program writes too (each compared on Linux x64 by
//! `validation/investigations/freesurfer-cleanroom-cortex/golden.py`), every number of threads and every vector width, and the defects'
//! corrected way.

use std::collections::BTreeMap;
use std::io::Write;
use std::path::Path;
use std::sync::{Arc, Mutex};

use larmorx_core::defects::UpstreamDefects::{self, Fix, Reproduce};
use larmorx_core::wide::{self, Width};
use larmorx_fs_core::Environment;
use sha2::{Digest, Sha256};

#[derive(Clone, Default)]
struct Stream(Arc<Mutex<Vec<u8>>>);

impl Write for Stream {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        self.0.lock().expect("the text").extend_from_slice(b);
        Ok(b.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// A row of whole numbers without an end, the same on every machine.
struct Row(u64);

impl Row {
    /// The next one, from 0 to `n - 1`.
    fn next(&mut self, n: u64) -> i32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        ((self.0 >> 33) % n) as i32
    }
}

/// How large the octahedra are, in mm, and how far from the middle.
const SIDE: i32 = 14;
const AWAY: i32 = 18;

/// An octahedron cut into triangles, its corners at whole numbers, each moved by a few eighths.
fn surface(x: i32, row: &mut Row) -> (Vec<[f32; 3]>, Vec<[u32; 3]>) {
    let n = SIDE;
    let mut number = std::collections::HashMap::new();
    let mut at = Vec::new();
    let mut of = |p: [i32; 3]| {
        *number.entry(p).or_insert_with(|| {
            let q = [p[0] + x, p[1], p[2]];
            at.push(q.map(|c| (8 * c + row.next(5) - 2) as f32 / 8.0));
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

fn big(v: &[i32]) -> Vec<u8> {
    v.iter().flat_map(|v| v.to_be_bytes()).collect()
}

fn floats(v: impl IntoIterator<Item = f32>) -> Vec<u8> {
    v.into_iter().flat_map(f32::to_be_bytes).collect()
}

/// A volume of floats in FreeSurfer's format: its extent, voxel size, centre, and numbers; the axes of an anatomical volume when
/// `upright`, the scanner's otherwise.
fn volume(n: [i32; 3], size: f32, centre: [f32; 3], upright: bool, v: &[f32]) -> Vec<u8> {
    let mut b = big(&[1, n[0], n[1], n[2], 1, 3, 0]);
    b.extend(1i16.to_be_bytes());
    let axes = if upright {
        [-1.0, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 1.0, 0.0]
    } else {
        [-1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0]
    };
    b.extend(floats([size; 3].into_iter().chain(axes).chain(centre)));
    b.resize(284, 0);
    b.extend(floats(v.iter().copied()));
    b.extend(floats([2000.0, 0.5, 30.0, 0.0, 0.0]));
    b
}

/// The functional volume: brighter in the cortex around each octahedron than inside it, nothing far outside.
fn image(n: [i32; 3], size: i32, row: &mut Row) -> Vec<f32> {
    let mut v = Vec::new();
    for k in 0..n[2] {
        for j in 0..n[1] {
            for i in 0..n[0] {
                // (twice the places in mm, so that they are whole)
                let at = [n[0] - 2 * i, 2 * j - n[1], 2 * k - n[2]].map(|c| c * size);
                let far = [-AWAY, AWAY].map(|x| (at[0] - 2 * x).abs() + at[1].abs() + at[2].abs());
                let far = far[0].min(far[1]);
                let tissue = match far {
                    ..=26 => 80,
                    27..=33 => 100,
                    34..=48 => 125,
                    _ => 0,
                };
                let noise = if tissue == 0 { 0 } else { row.next(49) - 24 };
                v.push((8 * tissue + noise) as f32 / 8.0);
            }
        }
    }
    v
}

/// The regions of the parcellation: a name and its colour.
const REGIONS: [(&str, [i32; 3]); 3] = [
    ("cuneus", [220, 20, 100]),
    ("fusiform", [180, 220, 140]),
    ("precentral", [60, 20, 220]),
];

fn annotation(vertices: usize) -> Vec<u8> {
    let colour = |c: [i32; 3]| c[0] + (c[1] << 8) + (c[2] << 16);
    let mut b = big(&[vertices as i32]);
    for v in 0..vertices {
        b.extend(big(&[v as i32, colour(REGIONS[v * 3 / vertices].1)]));
    }
    let text = |t: &str| [big(&[t.len() as i32 + 1]), t.as_bytes().to_vec(), vec![0]].concat();
    b.extend(big(&[1, -2, REGIONS.len() as i32]));
    b.extend(text("made"));
    b.extend(big(&[REGIONS.len() as i32]));
    for (k, (name, c)) in REGIONS.iter().enumerate() {
        b.extend(big(&[k as i32]));
        b.extend(text(name));
        b.extend(big(&[c[0], c[1], c[2], 0]));
    }
    b
}

/// The subject `s` and the volumes in a folder.
fn made(dir: &Path) {
    let mut row = Row(88_172_645_463_325_252);
    let put = |name: &str, b: Vec<u8>| {
        let to = dir.join(name);
        std::fs::create_dir_all(to.parent().expect("a folder")).expect("made");
        std::fs::write(to, b).expect("written");
    };
    for (h, x) in [("lh", -AWAY), ("rh", AWAY)] {
        let (at, faces) = surface(x, &mut row);
        let n = at.len();
        let mut b = b"\xff\xff\xfecreated by larmorx\n\n".to_vec();
        b.extend(big(&[n as i32, faces.len() as i32]));
        b.extend(floats(at.iter().flatten().copied()));
        b.extend(faces.iter().flatten().flat_map(|v| v.to_be_bytes()));
        put(&format!("s/surf/{h}.white"), b);
        let mut b = vec![0xff; 3];
        b.extend(big(&[n as i32, faces.len() as i32, 1]));
        b.extend(floats((0..n).map(|_| (32 + row.next(33)) as f32 / 16.0)));
        put(&format!("s/surf/{h}.thickness"), b);
        let kept: Vec<usize> = (0..n).filter(|v| v % 9 != 4).collect();
        let mut t = format!("#!ascii label , from subject s\n{}\n", kept.len());
        for v in kept {
            t += &format!("{v} 0 0 0 0\n");
        }
        put(&format!("s/label/{h}.cortex.label"), t.into_bytes());
        put(&format!("s/label/{h}.aparc.annot"), annotation(n));
        let aims = (0..n)
            .map(|_| row.next(41) as f32 - 5.0)
            .collect::<Vec<_>>();
        put(
            &format!("{h}.aims.mgh"),
            volume([n as i32, 1, 1], 1.0, [0.0; 3], true, &aims),
        );
    }
    let orig = vec![0.0; 32 * 32 * 32];
    put(
        "s/mri/orig.mgh",
        volume([32; 3], 2.0, [1.0, -2.0, 3.0], true, &orig),
    );
    let n = [28, 16, 15];
    put(
        "mov.mgh",
        volume(n, 3.0, [2.5, -2.0, 2.0], false, &image(n, 3, &mut row)),
    );
    let shift = |row: &mut Row| (row.next(12) - 3) as f32 / 8.0;
    let map: Vec<f32> = (0..n[0] * n[1] * n[2]).map(|_| shift(&mut row)).collect();
    put("map.mgh", volume(n, 3.0, [2.5, -2.0, 2.0], false, &map));
    let start = "s\n3\n3\n0.15\n1 0 0 1.25\n0 0 1 -0.5\n0 -1 0 0.75\n0 0 0 1\nround\n";
    put("start.dat", start.into());
}

/// What a run gives: its status, its two streams, its files.
struct Run {
    status: i32,
    out: String,
    err: String,
    files: BTreeMap<String, Vec<u8>>,
}

fn segreg(words: &str, mode: UpstreamDefects, threads: usize) -> Run {
    let dir = tempfile::tempdir().expect("a folder");
    let at = dir.path();
    made(at);
    std::fs::create_dir(at.join("o")).expect("a folder");
    let name = at.to_str().expect("a plain name").replace('\\', "/");
    let words = format!("--target-volume @/s/mri/orig.mgh {words}").replace('@', &name);
    let args: Vec<Vec<u8>> = words
        .split_whitespace()
        .map(|w| w.as_bytes().to_vec())
        .collect();
    let env = Environment::from_pairs([
        ("OMP_NUM_THREADS", threads.to_string().as_str()),
        ("SUBJECTS_DIR", &name),
    ]);
    let (o, e) = (Stream::default(), Stream::default());
    let (out, err) = (Box::new(o.clone()), Box::new(e.clone()));
    let status = larmorx_fs_cortex::run("mri_segreg", &args, env, mode, out, err);
    let mask = |b: &[u8]| steady(&String::from_utf8_lossy(b).replace(&name, "@"));
    let files = std::fs::read_dir(at.join("o"))
        .expect("the folder")
        .map(|f| {
            let f = f.expect("a file").path();
            let name = f
                .file_name()
                .expect("a name")
                .to_string_lossy()
                .into_owned();
            let b = std::fs::read(&f).expect("read");
            let binary = name.ends_with(".mgh");
            (name, if binary { b } else { mask(&b).into_bytes() })
        });
    let of = |s: &Stream| mask(&s.0.lock().expect("the text"));
    Run {
        status: status.expect("the program"),
        out: of(&o),
        err: of(&e),
        files: files.collect(),
    }
}

/// The lines without what the machine, the moment and larmorx's notices say; a grid search's without its minutes.
fn steady(text: &str) -> String {
    let own = [
        "cd ",
        "sysname ",
        "hostname ",
        "machine ",
        "user ",
        "SynthSeed ",
        "OptimizationTime ",
        "Search time ",
        "# created by ",
        "larmorx: ",
    ];
    let mut to = String::new();
    for line in text.split_inclusive('\n') {
        if own.iter().any(|w| line.starts_with(w)) {
            continue;
        }
        let words: Vec<&str> = line.split_whitespace().collect();
        if words.len() == 10 && words.iter().all(|w| w.parse::<f64>().is_ok()) {
            to += &words[..9].join(" ");
            to.push('\n');
        } else {
            to += line;
        }
    }
    to
}

fn hash(r: &Run) -> String {
    let mut h = Sha256::new();
    h.update(r.status.to_le_bytes());
    h.update(&r.out);
    h.update(&r.err);
    for (name, b) in &r.files {
        h.update(name);
        h.update(b);
    }
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

/// The cases, `@` the folder: the options, the hash.
const GOLDEN: &[(&str, &str)] = &[
    (
        "--mov @/mov.mgh --regheader s --out-reg @/o/r.dat --tol 1e-5 --tol1d 1e-4 --surf-cost @/o/cost --surf-con @/o/con",
        "f76d746548e134969714426a84cda6ecf41315daa05f2e1de247215fe4215a99",
    ),
    (
        "--mov @/mov.mgh --init-reg @/start.dat --out-reg @/o/r.lta --brute -2 2 2 --subsamp-brute 7 --tol 1e-4 --tol1d 1e-3 --param @/o/p --mincost @/o/m --initcost @/o/i --rms @/o/d --cost-eval @/o/e --cur-reg @/o/c",
        "8718ef0c2648d0cd4637cad99845e877f213a4bf4b6784e61a76d0a7b45dda78",
    ),
    (
        "--mov @/mov.mgh --init-reg @/start.dat --out-reg @/o/r.dat --interp nearest --mask --dof 12 --nmax 1 --tol1d 1e-2 --1dpreopt -1 1 0.5 --preopt-file @/o/f",
        "e2fa21d9db7e9f04423dc2febb9c8d8957ae45e44e044898ad0cd8b42ae44dde",
    ),
    (
        "--mov @/mov.mgh --regheader s --out-reg @/o/r.dat --interp cubic --nsub 40 --nmax 1 --tol1d 1e-2 --wm-gt-gm 0.3",
        "44c8b2f62857c3970699269cc8176d21fb4c4e6995dd043f5b6a7dcab282ef10",
    ),
    (
        "--mov @/mov.mgh --regheader s --out-reg @/o/r.dat --interp sinc 5 --nsub 60 --nmax 1 --tol1d 1e-2 --include-zero-voxels --ignore-neg x",
        "023869eab9a5e39b24ce4e8e8520b40ae35406ceb69f15f38221c5d85ae366d5",
    ),
    (
        "--mov @/mov.mgh --regheader s --out-reg @/o/r.dat --vsm @/map.mgh -2 --vsm-scale 1.5 --nmax 1 --tol1d 1e-2 --rh-only --wm-proj-frac 0.4 --gm-proj-abs 1.5 --o @/o/moved.mgh",
        "36f2d2109fb3e3d80cc9bad64d699fc3884b12642ad2eaafcd4f6430d4ac2d5e",
    ),
    (
        "--mov @/mov.mgh --regheader s --out-reg @/o/r.dat --targ-con @/lh.aims.mgh @/rh.aims.mgh --fwhm 3 --nmax 1 --tol1d 1e-2 --rot 1 -2 0.5 --trans 0.5 0 1 --scale 1.05 1 1 --shear 0.01 0 0.02 --lh-only",
        "d309a73087416bde75f2a3ff1cf2b1eece3040beeabd6a281359da6cdc357bd0",
    ),
];

#[test]
fn golden() {
    let record = std::env::var_os("FS_CORTEX_GOLDEN_RECORD").is_some();
    let mut wrong = Vec::new();
    for (k, (words, expected)) in GOLDEN.iter().enumerate() {
        let r = segreg(words, Reproduce, 2);
        let h = hash(&r);
        if let Some(dump) = std::env::var_os("FS_CORTEX_GOLDEN_DUMP") {
            let to = Path::new(&dump).join(format!("{k}"));
            std::fs::create_dir_all(to.join("mine")).expect("a folder");
            made(&to);
            for (name, b) in &r.files {
                std::fs::write(to.join("mine").join(name), b).expect("written");
            }
            let said = format!(
                "{words}\n=====\n{}\n=====\n{}\n=====\n{}",
                r.status, r.out, r.err
            );
            std::fs::write(to.join("said"), said).expect("written");
        }
        if record {
            println!("GOLDEN {h}");
        } else if h != *expected {
            wrong.push(format!("{k}: {h}\n{}", r.err));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// One answer for every number of threads and every vector width, through the grid search, the small steps and the reports.
#[test]
fn one_answer() {
    let words = "--mov @/mov.mgh --init-reg @/start.dat --out-reg @/o/r.dat --brute -2 2 2 --subsamp-brute 5 --tol 1e-4 --tol1d 1e-3 --surf-con @/o/c";
    let one = segreg(words, Fix, 1);
    assert_eq!((one.status, one.err.as_str()), (0, ""));
    for threads in [2, 3, 8] {
        let r = segreg(words, Fix, threads);
        assert!(
            r.out == one.out && r.files == one.files,
            "{threads} threads"
        );
    }
    for width in [Width::Ordinary, Width::Avx2] {
        wide::limit(width);
        let r = segreg(words, Fix, 1);
        wide::limit(Width::Avx512);
        assert!(r.out == one.out && r.files == one.files, "{width:?}");
    }
}

/// The corrections: each call's end by default beside FreeSurfer's.
#[test]
fn corrected() {
    let common = "--mov @/mov.mgh --regheader s --out-reg @/o/r.dat --nmax 0";
    for (words, fix, reproduce) in [
        ("--trans 500 0 0", 1, 0),
        ("--dof 13", 1, 0),
        ("--preopt-dim 8 --1dpreopt 0 1 1", 1, 0),
        ("--targ-con @/nothing.mgh @/rh.aims.mgh", 1, 0),
        ("--cost-eval @/none/e", 1, 139),
        ("--nsub -2", 1, 139),
        ("--nsub 0", 1, 1),
        ("--1dpreopt 0 1 0", 1, 1),
        ("--penalty-abs --nsub 3", 0, 255),
        ("--label", 255, 139),
        ("--surf-cost-diff @/o/d", 1, 139),
        ("--mask --rh-only", 0, 139),
        ("--o @/none/o.mgh", 1, 0),
    ] {
        let both = [Fix, Reproduce].map(|m| segreg(&format!("{common} {words}"), m, 1).status);
        assert_eq!(both, [fix, reproduce], "{words}");
    }
    // the two volumes of a transform file, and the deviation of one hemisphere
    let words = common.replace("r.dat", "r.lta");
    let [fix, reproduce] = [Fix, Reproduce].map(|m| segreg(&words, m, 1).files.remove("r.lta"));
    let source = |b: Option<Vec<u8>>| {
        let t = String::from_utf8(b.expect("the file")).expect("text");
        let at = t.find("filename = ").expect("a name");
        t[at..].lines().next().expect("a line").to_owned()
    };
    assert_eq!(source(fix), "filename = @/mov.mgh");
    assert_eq!(source(reproduce), "filename = @/s/mri/orig.mgh");
    let words = "--mov @/mov.mgh --regheader s --out-reg @/o/r.dat --nmax 1 --tol1d 1e-1 --lh-only";
    let deviation = |m| {
        let out = segreg(words, m, 1).out;
        let line = out
            .lines()
            .find(|l| l.starts_with("Surface-RMS"))
            .expect("the line");
        line.split(' ').nth(2).expect("a number").to_owned()
    };
    assert_eq!(deviation(Reproduce), "0.000000");
    assert_ne!(deviation(Fix), "0.000000");
}
