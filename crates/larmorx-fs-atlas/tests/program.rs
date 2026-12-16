// SPDX-License-Identifier: Apache-2.0
//! The whole program on a tiny synthetic head (golden-style): a 16^3 byte volume made by plain
//! arithmetic, a small atlas written in the layout of spec §3.3 (prior grid 8^3, node grid 4^3),
//! recon-all's options; the SHA-256 of the morph (uncompressed), of the label intensities and of
//! the standard output without its time lines, recorded on Linux x64 and checked on every platform;
//! the same bytes at 1, 2, 3 and 8 threads (rule 5).

use std::io::Write;
use std::sync::{Arc, Mutex};

use larmorx_core::defects::UpstreamDefects;
use larmorx_fs_atlas::{RunOptions, Stage};
use larmorx_fs_core::Environment;
use sha2::{Digest, Sha256};

fn put_i32(b: &mut Vec<u8>, v: i32) {
    b.extend_from_slice(&v.to_be_bytes());
}
fn put_f32(b: &mut Vec<u8>, v: f32) {
    b.extend_from_slice(&v.to_be_bytes());
}

/// The prior point's labels and priors (plain arithmetic).
fn priors_at(x: i32, y: i32, z: i32) -> Vec<(i32, f32)> {
    let inside = (1..7).contains(&x) && (1..7).contains(&y) && (1..7).contains(&z);
    if !inside {
        return vec![(0, 0.9), (3, 0.1)];
    }
    match y {
        2 => vec![(17, 0.7), (2, 0.2), (3, 0.1)],
        3 | 4 => vec![(2, 0.8), (17, 0.1), (3, 0.1)],
        _ => vec![(3, 0.6), (2, 0.3), (0, 0.1)],
    }
}

/// A small atlas file (version 5.0, no neighbour statistics).
fn atlas_bytes() -> Vec<u8> {
    let mut b = Vec::new();
    put_f32(&mut b, 5.0);
    put_f32(&mut b, 2.0);
    put_f32(&mut b, 4.0);
    for _ in 0..3 {
        put_i32(&mut b, 8);
    }
    for _ in 0..3 {
        put_i32(&mut b, 4);
    }
    put_i32(&mut b, 1);
    put_i32(&mut b, 1);
    for x in 0..4 {
        for y in 0..4 {
            for z in 0..4 {
                let classes = [(0, 2.0f32), (2, 105.0), (3, 62.0), (17, 76.0)];
                put_i32(&mut b, classes.len() as i32);
                put_i32(&mut b, 40);
                for (l, m) in classes {
                    put_i32(&mut b, l);
                    put_f32(&mut b, m + ((x + 2 * y + 3 * z) % 5) as f32);
                    put_f32(&mut b, 20.0 + (x + y + z) as f32);
                }
            }
        }
    }
    for x in 0..8 {
        for y in 0..8 {
            for z in 0..8 {
                let pr = priors_at(x, y, z);
                put_i32(&mut b, pr.len() as i32);
                put_i32(&mut b, 30);
                for (l, p) in pr {
                    put_i32(&mut b, l);
                    put_f32(&mut b, p);
                }
            }
        }
    }
    put_i32(&mut b, 0xab2c);
    put_i32(&mut b, 2);
    put_i32(&mut b, 1);
    put_i32(&mut b, 0);
    put_i32(&mut b, 3);
    for v in [
        -1.0f32, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0,
    ] {
        put_f32(&mut b, v);
    }
    for _ in 0..3 {
        put_i32(&mut b, 16);
    }
    for _ in 0..3 {
        put_f32(&mut b, 1.0);
    }
    b
}

/// A 16^3 byte volume (plain arithmetic), MGH layout.
fn volume_bytes(mask: bool) -> Vec<u8> {
    let mut b = Vec::new();
    for v in [1, 16, 16, 16, 1, 0, 0] {
        put_i32(&mut b, v);
    }
    b.extend_from_slice(&1i16.to_be_bytes());
    for v in [
        1.0f32, 1.0, 1.0, -1.0, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 1.0, 0.0, 0.5, -0.25, 0.0,
    ] {
        put_f32(&mut b, v);
    }
    b.resize(284, 0);
    for z in 0..16i32 {
        for y in 0..16i32 {
            for x in 0..16i32 {
                let inside = (2..14).contains(&x) && (2..14).contains(&y) && (2..14).contains(&z);
                let v = if !inside {
                    0
                } else if mask {
                    80
                } else if (4..7).contains(&y) {
                    70 + (x * 7 + z * 3) % 9
                } else if (7..10).contains(&y) {
                    100 + (x * 5 + y + z * 11) % 13
                } else {
                    55 + (x * 3 + y * 13 + z * 7) % 11
                };
                b.push(v as u8);
            }
        }
    }
    for v in [2000.0f32, 0.15, 3.0, 0.0] {
        put_f32(&mut b, v);
    }
    b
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
    Sha256::digest(b)
        .iter()
        .map(|v| format!("{v:02x}"))
        .collect()
}

/// One run in `dir` at `threads`: the hashes of the morph, the label intensities and the output.
fn run_once(dir: &std::path::Path, threads: usize) -> (String, String, String, i32) {
    let a = |s: &str| s.as_bytes().to_vec();
    let argv = vec![
        a("mri_ca_register"),
        a("-nobigventricles"),
        a("-align-after"),
        a("-levels"),
        a("2"),
        // the reset at the second level (a = 64): the original positions reset, the barrier's
        // original volumes kept (spec §4.5 step 2, relay 32)
        a("-reset_avgs"),
        a("64"),
        a("-mask"),
        a("brainmask.mgh"),
        a("norm.mgh"),
        a("atlas.gca"),
        a("out.m3d"),
    ];
    let out = Buf::default();
    let err = Buf::default();
    let opts = RunOptions {
        mode: UpstreamDefects::Fix,
        threads: Some(threads),
        stage: Stage::Full,
    };
    let status = larmorx_fs_atlas::run(
        &argv,
        Environment::new(),
        &opts,
        Box::new(out.clone()),
        Box::new(err.clone()),
    );
    let morph = std::fs::read(dir.join("out.m3d")).unwrap_or_default();
    let intens = std::fs::read(dir.join("out.label_intensities.txt")).unwrap_or_default();
    let text = String::from_utf8_lossy(&out.0.lock().unwrap()).into_owned();
    let kept: String = text
        .lines()
        .filter(|l| {
            !(l.contains("tsec")
                || l.contains(" min")
                || l.contains("took")
                || l.starts_with("#VMPC#")
                || l.starts_with("FSRUNTIME@")
                || l.starts_with("Calls to")
                || l.contains("Number of threads"))
        })
        .map(|l| format!("{l}\n"))
        .collect();
    (sha(&morph), sha(&intens), sha(kept.as_bytes()), status)
}

/// The tests change the working directory (the program's names are relative): one at a time.
static CWD: Mutex<()> = Mutex::new(());

#[test]
fn whole_program_golden_and_threads() {
    let _cwd = CWD.lock().unwrap_or_else(|e| e.into_inner());
    let dir = std::env::temp_dir().join(format!("larmorx-fs-atlas-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("atlas.gca"), atlas_bytes()).unwrap();
    std::fs::write(dir.join("norm.mgh"), volume_bytes(false)).unwrap();
    std::fs::write(dir.join("brainmask.mgh"), volume_bytes(true)).unwrap();
    std::env::set_current_dir(&dir).unwrap();
    let first = run_once(&dir, 1);
    assert_eq!(first.3, 0, "the run failed");
    for threads in [2, 3, 8] {
        assert_eq!(
            run_once(&dir, threads),
            first,
            "{threads} threads differ from 1"
        );
    }
    // -invert-and-save of the morph just written (spec §2.5)
    let a = |s: &str| s.as_bytes().to_vec();
    let argv = vec![
        a("mri_ca_register"),
        a("-invert-and-save"),
        a("out.m3d"),
        a("inv.m3d"),
    ];
    let opts = RunOptions {
        mode: UpstreamDefects::Fix,
        threads: Some(2),
        stage: Stage::Full,
    };
    let out = Buf::default();
    let status = larmorx_fs_atlas::run(
        &argv,
        Environment::new(),
        &opts,
        Box::new(out.clone()),
        Box::new(Buf::default()),
    );
    assert_eq!(status, 0, "invert-and-save failed");
    let inv = sha(&std::fs::read(dir.join("inv.m3d")).unwrap_or_default());
    let got = format!("{} {} {} {inv}", first.0, first.1, first.2);
    let _ = std::fs::remove_dir_all(&dir);
    // recorded on Linux x64 (relay 31: a reset that keeps the barrier's original volumes)
    let want = "6202abe7a52edb40083d8cec8cab0bef417c0444613939a6996b43848f9cb628 7000e22a82b6c4e316b32f7e69caa61e5a9a951382de903695ce40139bb6fa4d 9fe01d3db8fb7fbcbbada16f42c62b2a8a4bcbd960ec73048bf16c6a6c208214 225b46d930cd3510522fa12893b3671cc585f5f00218a1d5e11a784e998ac0e9";
    if want != "RECORD" {
        assert_eq!(got, want);
    } else {
        eprintln!("GOLDEN {got}");
    }
}

/// The options recon-all does not use (spec §4.11) in one run: their files and messages hashed,
/// the same at 1 and 3 threads.
fn run_options(dir: &std::path::Path, threads: usize, mode: UpstreamDefects) -> (String, i32) {
    let a = |s: &str| s.as_bytes().to_vec();
    let argv: Vec<Vec<u8>> = [
        "mri_ca_register",
        "-nobigventricles",
        "-align-after",
        "-levels",
        "2",
        "-LH",
        "-NOCEREBELLUM",
        "-B",
        "0.7",
        "-scale_smoothness",
        "0",
        "-RESET",
        "-ri",
        "ri.txt",
        "-write_gca",
        "out.gcz",
        "-VF",
        "vf.txt",
        "-mask",
        "brainmask.mgh",
        "norm.mgh",
        "atlas.gca",
        "opt.m3d",
    ]
    .iter()
    .map(|s| a(s))
    .collect();
    let out = Buf::default();
    let opts = RunOptions {
        mode,
        threads: Some(threads),
        stage: Stage::Full,
    };
    let status = larmorx_fs_atlas::run(
        &argv,
        Environment::new(),
        &opts,
        Box::new(out.clone()),
        Box::new(Buf::default()),
    );
    let text = String::from_utf8_lossy(&out.0.lock().unwrap()).into_owned();
    let kept: String = text
        .lines()
        .filter(|l| {
            !(l.contains("tsec")
                || l.contains(" min")
                || l.contains("took")
                || l.starts_with("#VMPC#")
                || l.starts_with("FSRUNTIME@")
                || l.starts_with("Calls to")
                || l.contains("Number of threads"))
        })
        .map(|l| format!("{l}\n"))
        .collect();
    if std::env::var_os("LARMORX_FS_ATLAS_SHOW").is_some() {
        eprintln!("{kept}");
    }
    let files: Vec<String> = ["opt.m3d", "opt.label_intensities.txt", "out.gcz", "vf.txt"]
        .iter()
        .map(|f| sha(&std::fs::read(dir.join(f)).unwrap_or_default()))
        .collect();
    (
        format!("{} {}", files.join(" "), sha(kept.as_bytes())),
        status,
    )
}

#[test]
fn stated_options_golden_and_threads() {
    let _cwd = CWD.lock().unwrap_or_else(|e| e.into_inner());
    let dir = std::env::temp_dir().join(format!("larmorx-fs-atlas-opt-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("atlas.gca"), atlas_bytes()).unwrap();
    std::fs::write(dir.join("norm.mgh"), volume_bytes(false)).unwrap();
    std::fs::write(dir.join("brainmask.mgh"), volume_bytes(true)).unwrap();
    std::fs::write(
        dir.join("ri.txt"),
        "2 Left-Cerebral-White-Matter 1.04 0.5 110\n17 Left-Hippocampus 0.97 1.0 76\n",
    )
    .unwrap();
    std::env::set_current_dir(&dir).unwrap();
    let first = run_options(&dir, 1, UpstreamDefects::Fix);
    assert_eq!(first.1, 0, "the run failed");
    assert_eq!(
        run_options(&dir, 3, UpstreamDefects::Fix),
        first,
        "3 threads differ from 1"
    );
    let _ = std::fs::remove_dir_all(&dir);
    let want = "40e76c26443f1f5989e3c74d9fd1674a1214808422799ca8f2011db96d2efd60 fea71a06640beb1e9479a25f3bdae79cecdfcee49743d98c273e062b94c805f9 9780e7fdbdc672ff2fc299cd1c43a25a6e16d92913765c27f8668281af5f6dc1 4d54914d87163ac66828eeb80a207b9f4d1a660a78869f176438ef6a8c53be8a 2fe71e07824aca080f3f027459e2c9cfe480d0f1a7a05c84b5fe7af157ef373b";
    if want != "RECORD" {
        assert_eq!(first.0, want);
    } else {
        eprintln!("GOLDEN-OPTIONS {}", first.0);
    }
}
