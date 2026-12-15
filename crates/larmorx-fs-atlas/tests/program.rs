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

#[test]
fn whole_program_golden_and_threads() {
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
    let want = "c139f4466302943adf888dce2cbddcc0710bacfb723d8ba3a7d9a6dcb9bc91ac 7000e22a82b6c4e316b32f7e69caa61e5a9a951382de903695ce40139bb6fa4d e5feacc8b705e4b1b4783d8da8a2e6cebe53038969f631f08bcb1009fdaf8ad9 afef0126d4458437a5f05165582a4c43e47f8ebbeee040aba998d20cb9914181";
    if want != "RECORD" {
        assert_eq!(got, want);
    } else {
        eprintln!("GOLDEN {got}");
    }
}
