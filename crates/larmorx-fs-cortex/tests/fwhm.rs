// SPDX-License-Identifier: Apache-2.0
//! `mri_fwhm` on series made with whole numbers: the hashes of what FreeSurfer's program writes too (each compared on Linux x64 by
//! `validation/investigations/freesurfer-cleanroom-cortex/golden.py`), every number of threads and every vector width, what is corrected,
//! and what the smoothings and the measurement mean. Every name is absolute (on Windows with its drive).

use std::collections::BTreeMap;
use std::path::Path;

mod made;

use larmorx_core::defects::UpstreamDefects::{self, Fix, Reproduce};
use larmorx_core::wide::{self, Width};
use larmorx_fs_core::Environment;
use sha2::{Digest, Sha256};

use made::Stream;

struct Run {
    status: i32,
    out: String,
    err: String,
    files: BTreeMap<String, Vec<u8>>,
}

const N: [usize; 3] = [9, 8, 7];
const FRAMES: usize = 10;

/// A volume's file: `kind` 0 bytes, 3 `float`s; voxels of 3 x 2.5 x 4 mm or `sizes`.
fn mgh(n: [usize; 3], sizes: [f32; 3], kind: i32, v: &[f32]) -> Vec<u8> {
    let frames = v.len() / (n[0] * n[1] * n[2]);
    let head = [1, n[0], n[1], n[2], frames, kind as usize, 0];
    let mut b: Vec<u8> = head
        .iter()
        .flat_map(|&v| (v as i32).to_be_bytes())
        .collect();
    b.extend(1i16.to_be_bytes());
    let axes = [-1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0];
    let numbers = sizes.into_iter().chain(axes).chain([1.0, 2.0, 3.0]);
    b.extend(numbers.flat_map(f32::to_be_bytes));
    b.resize(284, 0);
    for v in v {
        match kind {
            0 => b.push(*v as u8),
            _ => b.extend(v.to_be_bytes()),
        }
    }
    // (the repetition time, ms, and what follows it)
    b.extend(2000f32.to_be_bytes());
    b.extend([0; 16]);
    b
}

const SIZES: [f32; 3] = [3.0, 2.5, 4.0];

/// A series in quarters: a bright block, whole numbers from a simple generator that each voxel shares with those before it.
fn series(frames: usize) -> Vec<f32> {
    let [w, h, d] = N;
    let mut s = 1u64;
    let mut next = || {
        s = s
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (s >> 40) as i32 % 64
    };
    let mut all = Vec::new();
    for t in 0..frames as i32 {
        let raw: Vec<i32> = (0..w * h * d).map(|_| next()).collect();
        for i in 0..raw.len() {
            let (x, y, z) = (i % w, i / w % h, i / w / h);
            let near = |inside: bool, step: usize| if inside { raw[i - step] } else { 0 };
            let v = raw[i] + near(x > 0, 1) + near(y > 0, w) + near(z > 0, w * h);
            let block =
                (1..w - 1).contains(&x) && (1..h - 1).contains(&y) && (1..d - 1).contains(&z);
            all.push(v as f32 * 0.25 + if block { 100.0 + t as f32 } else { 5.0 });
        }
    }
    all
}

/// A MATLAB 4 matrix, column by column.
fn matrix(columns: &[Vec<f64>]) -> Vec<u8> {
    let head = [0, columns[0].len(), columns.len(), 0, 2];
    let mut b: Vec<u8> = head
        .iter()
        .flat_map(|&v| (v as i32).to_le_bytes())
        .collect();
    b.extend(b"X\0");
    b.extend(columns.iter().flatten().flat_map(|v| v.to_le_bytes()));
    b
}

fn all(at: &Path) {
    let write = |n: &str, b: &[u8]| std::fs::write(at.join(n), b).expect("written");
    let f = series(FRAMES);
    let voxels = N[0] * N[1] * N[2];
    write("f.mgh", &mgh(N, SIZES, 3, &f));
    write("b.mgh", &mgh(N, SIZES, 0, &f));
    write("one.mgh", &mgh(N, SIZES, 3, &f[..voxels]));
    let mut odd = f.clone();
    odd[4 * 72 + 40] = f32::INFINITY;
    odd[voxels + 3 * 72 + 23] = f32::NAN;
    odd[2 * voxels + 2 * 72 + 50] = f32::NEG_INFINITY;
    write("odd.mgh", &mgh(N, SIZES, 3, &odd));
    let on_edge = |i: usize| i.is_multiple_of(9) || (i / 9).is_multiple_of(8);
    let inside = |i: usize| !on_edge(i) && !i.is_multiple_of(71);
    let mask: Vec<f32> = (0..voxels).map(|i| f32::from(inside(i))).collect();
    write("m.mgh", &mgh(N, SIZES, 0, &mask));
    write("m2.mgh", &mgh(N, [2.0; 3], 0, &mask));
    write(
        "m3.mgh",
        &mgh(N, SIZES, 3, &[&mask[..], &mask, &mask].concat()),
    );
    // (an impulse in the middle of each slice)
    let middle = |i: usize| if i % 72 == 4 * 9 + 4 { 64.0 } else { 0.0 };
    write(
        "dot.mgh",
        &mgh(N, SIZES, 3, &(0..voxels).map(middle).collect::<Vec<_>>()),
    );
    let t: Vec<f64> = (0..FRAMES).map(|t| t as f64 - 4.5).collect();
    let bend = t.iter().map(|t| t * t).collect();
    write("x.mat", &matrix(&[vec![1.0; FRAMES], t, bend]));
}

/// What a report says of the machine and the moment, and larmorx's notices.
const OWN: &[&str] = &[
    "FREESURFER_HOME ",
    "cwd ",
    "cmdline ",
    "timestamp ",
    "sysname ",
    "hostname ",
    "machine ",
    "user ",
    "larmorx: ",
];

/// A call in a folder of its own, `@` the folder.
fn call(words: &str, mode: UpstreamDefects, threads: usize) -> Run {
    let dir = tempfile::tempdir().expect("a folder");
    let at = dir.path();
    all(at);
    std::fs::create_dir(at.join("o")).expect("a folder");
    let name = at.to_str().expect("a plain name").replace('\\', "/");
    let words: Vec<Vec<u8>> = words
        .split_whitespace()
        .map(|w| w.replace('@', &name).into_bytes())
        .collect();
    let env = Environment::from_pairs([("OMP_NUM_THREADS", threads.to_string().as_str())]);
    let (o, e) = (Stream::default(), Stream::default());
    let (out, err) = (Box::new(o.clone()), Box::new(e.clone()));
    let status = larmorx_fs_cortex::run("mri_fwhm", &words, env, mode, out, err);
    let steady = |text: &str| {
        let text = text.replace(&name, "@");
        let lines = text.split_inclusive('\n');
        let lines = lines.filter(|l| !OWN.iter().any(|own| l.starts_with(own)));
        lines.collect::<String>()
    };
    let of = |s: &Stream| steady(&String::from_utf8_lossy(&s.0.lock().expect("the text")));
    let files = std::fs::read_dir(at.join("o"))
        .expect("the folder")
        .map(|f| {
            let f = f.expect("a file");
            let b = std::fs::read(f.path()).expect("read");
            let named = f.file_name().to_string_lossy().into_owned();
            match String::from_utf8(b) {
                Ok(text) => (named, steady(&text).into_bytes()),
                Err(b) => (named, b.into_bytes()),
            }
        });
    Run {
        status: status.expect("the program"),
        out: of(&o),
        err: of(&e),
        files: files.collect(),
    }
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

const F: &str = "--i @/f.mgh";
const M: &str = "--i @/f.mgh --mask @/m.mgh";
const MAPS: &str = "--ar1 @/o/a.mgh --ar1red @/o/r.mgh --fwhmvol @/o/v.mgh --fwhmvolmn @/o/vm --fwhmdat @/o/fd --dat @/o/d --sum @/o/s";
const O: &str = "--o @/o/o.mgh";

/// The cases, `@` the folder: the options, the hash.
fn cases() -> Vec<(String, &'static str)> {
    let list = [
        format!("{M} --detrend 2 {MAPS} --ar2 --arN 2 @/o/n.mgh"),
        format!("{F} --X @/x.mat --fwhm 4 --save-detrended --sum @/o/s {O}"),
        format!(
            "--i @/b.mgh --auto-mask 0.5 --nerode 1 --out-mask @/o/m.mgh --fwhmc 3 --fwhms 5 --g2c 0.5 6 --sum @/o/s {O}"
        ),
        format!(
            "{M} --to-fwhm 9 --to-fwhm-tol 0.25 --to-fwhm-file @/o/t --save-detrended --sum @/o/s {O}"
        ),
        format!("{F} --so --median 3 {O}"),
        format!("--i @/one.mgh --so --median 7 {O}"),
        format!("--i @/one.mgh --so --mb-rad 3 20 --mb-tan 2 5 --inorm {O}"),
        format!("{M} --mb-tan 3 2 --dat @/o/d {O}"),
        format!("{F} --fwhmf 3000 --tr 1500 --sqr --sum2 @/o/q"),
        format!("{F} --synth --seed 5 --fwhm 4 --sum @/o/s {O}"),
        format!("--i @/odd.mgh --mask @/m3.mgh --fwhm 4 {MAPS} {O}"),
        "--soap @/one.mgh @/m.mgh 5 @/o/o.mgh".to_string(),
        format!("{M} --to-fwhm 2"),
        format!("{F} --mask @/m2.mgh --mask-inv --gstd 2 --save-unmasked --dat @/o/d {O}"),
        "--g2 2 3".to_string(),
    ];
    list.into_iter().zip(HASHES.iter().copied()).collect()
}

const HASHES: [&str; 15] = [
    "5c5a0e0ee2e9709da476ee7f0ddc9076f7f5bbc84d7670c89f110d910446d30e",
    "975853402b8ec71ac0fb4a445f7c3abd807d9970d49e922396d6a78487387640",
    "2ce04d5d15a05512e54193b8db10b6946f126dc0196dd2d963c5e892f1e425d4",
    "878f96b942d0208f4023943319f399ad18c5850baa2acb37ad1817aecbe59d67",
    "d8cc9096e0ccd598701b5beb202f97bf6cb6a9e35fab170993f9c06143073ca9",
    "329aed401827c48d2a12cb48c403adc32e3e78cd1b8b2a2b02c0388f7ec433ae",
    "bd70636bca597f863b9b06b05adbe0bf8667ba1f190aa5f8084ce0cfc3a952f7",
    "b91cf4255c4405de9c4f8ed93252704175bda4468f94513a15ef2ae44e77764f",
    "325616656c933259072767414e4173de2d6ec97d22470132f88f484d0ac509ce",
    "2a1731d784ce6486748e3673fcc58fa1cb07671451d554e72e36b5f3969ec94f",
    "11e9d3e872b9bb06bef016b0de6fd75b0538cf8314a2729cbe054311748a1446",
    "9a5c02ee6dac68a91ec4b5fc4fa2d5e707b6b3d7836607f5c52ca126c078ef95",
    "3095caa796832a1ca74543c7d480c285abe9a18af95c0eaaf0f55b57746292c7",
    "38628da1087f7a81b89270fcea560830fd2cb01b110555a256be6d21de656e52",
    "17d3910df84a61c93a24f00350cda305ca22ae065ef453797a4f93e57d06af88",
];

#[test]
fn golden() {
    let record = std::env::var_os("FS_CORTEX_GOLDEN_RECORD").is_some();
    let mut wrong = Vec::new();
    for (k, (words, expected)) in cases().iter().enumerate() {
        let r = call(words, Reproduce, 2);
        let h = hash(&r);
        if let Some(dump) = std::env::var_os("FS_CORTEX_GOLDEN_DUMP") {
            let to = Path::new(&dump).join(format!("f{k:02}"));
            std::fs::create_dir_all(to.join("mine")).expect("a folder");
            all(&to);
            for (name, b) in &r.files {
                std::fs::write(to.join("mine").join(name), b).expect("written");
            }
            let said = format!(
                "{words}\n=====\n{}\n=====\n{}\n=====\n{}",
                r.status, r.out, r.err
            );
            std::fs::write(to.join("said"), said).expect("written");
            std::fs::write(to.join("program"), "mri_fwhm").expect("written");
        }
        if record {
            println!("GOLDEN {h}");
        } else if h != *expected {
            wrong.push(format!("{k}: {h}\n{}{}", r.out, r.err));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// One answer for every number of threads and every vector width.
#[test]
fn one_answer() {
    let cases = cases();
    for k in [0, 1, 2, 3, 4, 5, 6, 10] {
        let words = &cases[k].0;
        let one = call(words, Fix, 1);
        assert_eq!(one.status, 0, "{}{}", one.out, one.err);
        let same = |r: &Run| r.out == one.out && r.files == one.files;
        for threads in [3, 8] {
            let r = call(words, Fix, threads);
            assert!(same(&r), "{words}: {threads} threads");
        }
        for width in [Width::Ordinary, Width::Avx2] {
            wide::limit(width);
            let r = call(words, Fix, 1);
            wide::limit(Width::Avx512);
            assert!(same(&r), "{words}: {width:?}");
        }
    }
}

/// Each call's end by default beside FreeSurfer's.
#[test]
fn corrected() {
    for (words, fix, reproduce) in [
        ("--i @/one.mgh --so --fwhm 4".to_string(), 1, 139),
        (format!("--i @/one.mgh --so --median 2 {O}"), 1, 0),
        (format!("--i @/one.mgh --so --median -3 {O}"), 1, 139),
        (format!("{F} --fwhmdat @/none/x"), 1, 139),
        (format!("{F} --o @/none/x.mgh"), 1, 0),
        (format!("{F} --ar1 @/none/x.mgh"), 1, 0),
        ("--i @/one.mgh --so --ar2".to_string(), 1, 139),
        ("--soap @/none.mgh @/m.mgh 3 @/o/x.mgh".to_string(), 1, 139),
        (format!("{F} --dat @/none/x"), 1, 1),
    ] {
        let ends = [Fix, Reproduce].map(|mode| call(&words, mode, 1).status);
        assert_eq!(ends, [fix, reproduce], "{words}");
    }
}

/// The numbers of a volume's file.
fn values(r: &Run, name: &str) -> Vec<f32> {
    let count = 4 * r.files[name]
        .len()
        .min(4 * N[0] * N[1] * N[2] * FRAMES + 284);
    let b = &r.files[name][284..count.min(r.files[name].len())];
    b.as_chunks()
        .0
        .iter()
        .map(|b| f32::from_be_bytes(*b))
        .collect()
}

/// By default a seed draws noise of its own; FreeSurfer draws the same for every seed.
#[test]
fn seeds() {
    let of = |seed: u32, mode| {
        let r = call(
            &format!("{F} --synth --seed {seed} --so --fwhm 3 {O}"),
            mode,
            1,
        );
        r.files["o.mgh"].clone()
    };
    assert_ne!(of(5, Fix), of(6, Fix));
    assert_eq!(of(5, Fix), of(5, Fix));
    assert_eq!(of(5, Reproduce), of(6, Reproduce));
}

/// The motion blurs of a dot in the middle of a slice: by default the voxel itself keeps the most, and the dot is spread along the line
/// or the circle through it; without `--smooth-only` the series is blurred before it is measured.
#[test]
fn blurs() {
    let r = call(&format!("--i @/dot.mgh --so --mb-rad 4 0 {O}"), Fix, 1);
    let v = &values(&r, "o.mgh")[..72];
    let at = |x: usize, y: usize| v[y * 9 + x];
    // (each voxel's samples lie on the line from the centre through it: the dot is met from everywhere near)
    assert!(
        at(4, 4) > at(5, 4) && at(5, 4) > at(6, 4) && at(6, 4) >= 0.0,
        "{v:?}"
    );
    assert!(at(3, 4) > 0.0 && at(4, 3) > 0.0 && at(4, 5) > 0.0, "{v:?}");
    // (no circle around the centre comes to the centre)
    let r = call(&format!("--i @/dot.mgh --so --mb-tan 4 0 {O}"), Fix, 1);
    let v = &values(&r, "o.mgh")[..72];
    assert!((v[4 * 9 + 4] - 64.0).abs() < 1e-4);
    assert!(v.iter().enumerate().all(|(i, &v)| i == 40 || v == 0.0));
    // a width below 0 leaves the voxel by default
    let still = call(&format!("--i @/dot.mgh --so --mb-rad -1 0 {O}"), Fix, 1);
    assert_eq!(values(&still, "o.mgh")[40], 64.0);
    let gone = call(
        &format!("--i @/dot.mgh --so --mb-rad -1 0 {O}"),
        Reproduce,
        1,
    );
    assert_eq!(values(&gone, "o.mgh")[40], 0.0);
    let width = |words: &str| {
        let r = call(&format!("{F} {words} --dat @/o/d"), Fix, 1);
        let text = String::from_utf8_lossy(&r.files["d"]).into_owned();
        text.trim().parse::<f64>().expect("a width")
    };
    assert!(width("--mb-rad 6 0") > width("") + 0.5);
}

/// A flat series stays flat within a mask, whatever the voxel size in the mask's own file (FS-2492).
#[test]
fn flat_within_a_mask() {
    for (mask, mode, flat) in [
        ("m", Fix, true),
        ("m2", Fix, true),
        ("m2", Reproduce, false),
    ] {
        let r = call(
            &format!("--i @/m.mgh --mask @/{mask}.mgh --so --fwhm 6 {O}"),
            mode,
            1,
        );
        let v = values(&r, "o.mgh");
        let near = v[..504].iter().all(|&v| v == 0.0 || (v - 1.0).abs() < 1e-5);
        assert_eq!(near, flat, "{mask} {mode:?}");
    }
}

/// `--debug` (written from the specification; FreeSurfer's program is never asked for it) shows each option and the settings, and nothing
/// of any file but them.
#[test]
fn shown() {
    let r = call(&format!("--debug {F} --dat @/o/d"), Fix, 1);
    assert_eq!(r.status, 0, "{}", r.err);
    assert!(
        r.out
            .starts_with("4 --i\n2 --dat\n\n8.2.0\nmri_fwhm\ninput  @/f.mgh\n"),
        "{}",
        r.out
    );
}
