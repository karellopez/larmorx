// SPDX-License-Identifier: Apache-2.0
//! `mri_segreg` on a subject made with whole numbers: the hashes of what FreeSurfer's program writes too (each compared on Linux x64 by
//! `validation/investigations/freesurfer-cleanroom-cortex/golden.py`), every number of threads and every vector width, and the defects'
//! corrected way.

use std::collections::BTreeMap;
use std::path::Path;

mod made;

use larmorx_core::defects::UpstreamDefects::{self, Fix, Reproduce};
use larmorx_core::wide::{self, Width};
use larmorx_fs_core::Environment;
use sha2::{Digest, Sha256};

use made::{Stream, made};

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
