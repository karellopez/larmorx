// SPDX-License-Identifier: Apache-2.0
//! The small programs around a cortex's first surface one after the other, by absolute names, as recon-all runs them: a surface cut out of a
//! small volume, its largest piece, its counts, its defects as points. The hashes were recorded on Linux x64 (the suite
//! `freesurfer-first-surface` compares the programs with FreeSurfer's official ones).

use std::io::Write;
use std::path::Path;
use std::sync::{Arc, Mutex};

use larmorx_core::defects::UpstreamDefects::{self, Fix, Reproduce};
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

/// A run in a folder: its status and its two streams, the folder's name hidden.
fn run(dir: &Path, program: &str, words: &[&str], mode: UpstreamDefects) -> (i32, String, String) {
    let mut env = Environment::new();
    env.set(b"SURFER_SIDEDOOR", b"1");
    env.set(b"USER", b"somebody");
    let (out, err) = (Text::default(), Text::default());
    let whole = |w: &&str| match w.strip_prefix('@') {
        Some(name) => dir.join(name).display().to_string().into_bytes(),
        None => w.as_bytes().to_vec(),
    };
    let args: Vec<Vec<u8>> = words.iter().map(whole).collect();
    let (o, e) = (Box::new(out.clone()), Box::new(err.clone()));
    let status = larmorx_fs_topology::run(program, &args, env, mode, o, e).expect("a program");
    let text = |t: &Text| {
        let t = String::from_utf8_lossy(&t.0.lock().expect("the text")).into_owned();
        let folder = dir.display().to_string();
        let t = t.replace(&format!("{folder}{}", std::path::MAIN_SEPARATOR), "<dir>/");
        // (the peak of the memory)
        let peak = |l: &str| match l.strip_prefix("#VMPC# ") {
            Some(_) => "#VMPC#".to_owned(),
            None => l.to_owned(),
        };
        t.lines().map(peak).collect::<Vec<_>>().join("\n")
    };
    (status, text(&out), text(&err))
}

/// The hash of a file's numbers: without the user and the hour in a surface's first line, and the tags after its last face.
fn hash(path: &Path) -> String {
    let b = std::fs::read(path).expect("a file");
    let word = |i: usize| i32::from_be_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]) as usize;
    let three = |i: usize| (b[i] as usize) << 16 | (b[i + 1] as usize) << 8 | b[i + 2] as usize;
    let numbers = if b.starts_with(b"\xff\xff\xfe") {
        let start = b.windows(2).position(|w| w == b"\n\n").expect("a surface") + 2;
        &b[start..start + 8 + 12 * (word(start) + word(start + 4))]
    } else if b.starts_with(b"\xff\xff\xfd") {
        &b[..9 + 12 * three(3) + 12 * three(6)]
    } else {
        &b[..]
    };
    let d = Sha256::digest(numbers);
    d.iter().take(8).map(|b| format!("{b:02x}")).collect()
}

/// A volume of 10 by 9 by 8 voxels of 1, 1.5 and 0.5 mm: two pieces of the label 255, one with a hole.
fn volume(path: &Path) {
    let mut b = Vec::new();
    for v in [1i32, 10, 9, 8, 1, 0, 0] {
        b.extend(v.to_be_bytes());
    }
    b.extend(1i16.to_be_bytes());
    for v in [
        1f32, 1.5, 0.5, -1.0, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 1.0, 0.0, 5.0, -3.0, 7.0,
    ] {
        b.extend(v.to_be_bytes());
    }
    b.resize(284, 0);
    for z in 0..8 {
        for y in 0..9 {
            for x in 0..10 {
                let slab = (1..6).contains(&x) && (1..8).contains(&y) && (2..6).contains(&z);
                let hole = (3..4).contains(&x) && (3..5).contains(&y);
                let other = (7..9).contains(&x) && (2..5).contains(&y) && (3..5).contains(&z);
                b.push(if (slab && !hole) || other {
                    255
                } else {
                    (x + y) as u8
                });
            }
        }
    }
    std::fs::write(path, b).expect("a volume");
}

#[test]
fn from_a_volume_to_the_defects_points() {
    let folder = tempfile::tempdir().expect("a folder");
    let dir = folder.path().join("a b~1");
    std::fs::create_dir(&dir).expect("a folder");
    volume(&dir.join("v.mgh"));
    let mut told = Vec::new();
    let mut go = |program: &str, words: &[&str], mode| {
        let (status, out, err) = run(&dir, program, words, mode);
        told.push(format!("{program} {status}\n{out}\n{err}"));
        status
    };
    assert_eq!(go("mri_tessellate", &["@v.mgh", "@lh.first"], Reproduce), 0);
    assert_eq!(
        go(
            "mri_tessellate",
            &["-new", "-a", "@v.mgh", "255", "@lh.all.asc"],
            Fix
        ),
        0
    );
    assert_eq!(
        go(
            "mris_extract_main_component",
            &["@lh.first", "@lh.main"],
            Fix
        ),
        0
    );
    assert_eq!(go("mris_euler_number", &["@lh.main"], Fix), 0);
    assert_eq!(
        go(
            "mris_euler_number",
            &["-p", "-t", "0.4", "-o", "@holes", "@lh.main"],
            Fix
        ),
        0
    );
    // each vertex's number by its own, from 0 to 3
    let b = std::fs::read(dir.join("lh.main")).expect("a surface");
    let start = b.windows(2).position(|w| w == b"\n\n").expect("a surface") + 2;
    let n = i32::from_be_bytes([b[start], b[start + 1], b[start + 2], b[start + 3]]);
    let mut c = b"\xff\xff\xff".to_vec();
    for v in [n, 1, 1] {
        c.extend(v.to_be_bytes());
    }
    for v in 0..n {
        c.extend(((v % 7 % 4) as f32).to_be_bytes());
    }
    std::fs::write(dir.join("numbers"), c).expect("a curvature file");
    let call = ["-s", "@lh.main", "-d", "@numbers", "-o", "@points"];
    assert_eq!(go("mris_defects_pointset", &call, Fix), 0);
    let missing = [
        "-s", "@lh.main", "-d", "@numbers", "-o", "@points", "-l", "@none",
    ];
    assert_eq!(go("mris_defects_pointset", &missing, Reproduce), 1);
    let files = [
        "lh.first",
        "lh.all.asc",
        "lh.main",
        "lh.main.edit",
        "holes",
        "points",
    ];
    let hashes: Vec<String> = files.iter().map(|f| hash(&dir.join(f))).collect();
    let words = Sha256::digest(told.join("\n").as_bytes());
    let words: String = words.iter().take(8).map(|b| format!("{b:02x}")).collect();
    let got = format!("{} {words}", hashes.join(" "));
    let want = "779629b8e0253648 158cf660e98faa0e 734ac4bb53366dfd 8f52a04d0a9c46da cf3d95589f20e884 7f2d0d01ca5fc2a3 a6d7c8c92b502e04";
    assert_eq!(got, want, "{}", told.join("\n"));
}
