// SPDX-License-Identifier: Apache-2.0
//! `mris_register -w` (the log, the features' files, the snapshots), and what reads a surface's regions: `-annot` and `-L`. One test alone in
//! this file, since the log lies in the folder the program runs in, which the test changes. What `-w` leaves is compared with nothing: no official
//! program runs with it (`specs/mris_register.md` §6a). The lines without it are FreeSurfer's in the parity suite (`freesurfer-register`).

use std::path::Path;

use larmorx_core::defects::UpstreamDefects::{self, Fix, Reproduce};
use larmorx_fs_core::Environment;
use sha2::{Digest, Sha256};

mod register_parts;
use register_parts::{Text, folder, regions};

const MAP: &str = "lh.sphere map.mgh lh.o";
/// The options, the mode, the exit status, how many files are left beside the ones there were, the hash of everything told and left.
const GOLDEN: &[(&str, UpstreamDefects, i32, usize, &str)] = &[
    (
        "-w 4 -n 1 -a 4",
        Reproduce,
        0,
        29,
        "cce61384ee8ca43ee6d0fbb366546e1a1ea3fd8666626aa2e52a0d6d3ee01aa3",
    ),
    (
        "-w 0 -n 1 -a 1 -norot -nosulc -dist 0",
        Fix,
        0,
        11,
        "83ff89c598320b10426d6f8e3f60550c135761cdff2e417dd60516df19a54091",
    ),
    (
        "-w 2 -n 1 -a 256 -inflated -multi_scale 1",
        Fix,
        0,
        38,
        "2e4075facfea2a03314318a289744858cd844329697e3b0f93e98d3390586621",
    ),
    (
        "-w 3 -n 1 -a 1 -dist 0 -sigma 2 -nangles 2 -min_degrees 20 -addframe 1 1 1 0 -addframe 3 2 0.5 0",
        Fix,
        0,
        10,
        "fc3ae1b0ca17592c0ee72b144a879c535d6129ac14500587ab9980d893c16a90",
    ),
    (
        "-n 2 -a 4 -annot ./wall.annot",
        Reproduce,
        0,
        1,
        "12769ff487e2da96662c46873bce03e214eec9b684e43113e489fed20221ed31",
    ),
    (
        "-n 2 -a 4 -annot ./wall.annot",
        Fix,
        0,
        1,
        "98fa946652238a9875ea80c99baf772b2a579645bd0e3eae8bf8fe6fd8af859b",
    ),
    (
        "-n 2 -a 4 -L top.label c.gcs ONE",
        Reproduce,
        0,
        1,
        "2fe3a140b288b3102bda1e111e0974ab3fe707b0882a999a101e929ba4981bbb",
    ),
    (
        "-n 2 -a 4 -E 50 -L top.label c.gcs one -L top.label c.gcs two -nangles 4",
        Fix,
        0,
        1,
        "9a1477d70178614597f21d64e435fe98f3202b430e4c08c89001cf6e6b141d8c",
    ),
    (
        "-n 1 -a 1 -dist 0 -norot -sigma 2 -annot ./wall.annot -addframe 1 1 1 0",
        Fix,
        0,
        1,
        "2abc7c72b1fdbe89a51f1de4edc0ee248bdd0139a47551485eea26604a081223",
    ),
    (
        "OLD -n 1 -a 4 -nangles 4 -min_degrees 10",
        Reproduce,
        0,
        1,
        "877a82b50e6c537e155108fd922f1bed6b538fa2557a2e392bf04d4fb64078d4",
    ),
    (
        "-annot ./none.annot",
        Fix,
        252,
        0,
        "b3ca326fa323c3bfcfc70e7cb232c4b1d34eed91607aaff4cc3e94565376f6e9",
    ),
    (
        "-annot ./bare.annot",
        Fix,
        251,
        0,
        "610457e6aedf4c30b96136c91bb4e116fe4e47464bc7b3b2b5b1597033345846",
    ),
    (
        "-annot ./bare.annot",
        Reproduce,
        251,
        0,
        "e21bcc9da4247cecbd6bcf035104a101294d716bd9afddfcd725337b1992f59b",
    ),
    (
        "-L top.label c.gcs three",
        Fix,
        255,
        0,
        "da9e730269448bdfd2b71a924151b3704775ac2add5b2dcd7cb71d62a64f0bcd",
    ),
    (
        "-L top.label c.gcs three",
        Reproduce,
        255,
        0,
        "8ccc9370da05e9655bb9e64460cd6cb2c240e9b8b33e313bcb436a666e66b9ed",
    ),
    (
        "-L top.label bare.gcs one",
        Fix,
        255,
        0,
        "0e7cb8394d10e18f01dc0666b0e4dd57ebaa1acba3344c1ade7461264a2b30bd",
    ),
    (
        "-L none.label c.gcs one",
        Fix,
        255,
        0,
        "53e2211dd32ea96b2154c05a2910fd1b3128d32192efc7df2322f72784cdd111",
    ),
    (
        "-L odd.label c.gcs one -n 1",
        Fix,
        255,
        0,
        "bdd724a1333a909e6ac44cd9c3f625e0f15422def3fb077c1659c35aa7a78029",
    ),
    (
        "-L odd.label c.gcs one -n 1",
        Reproduce,
        139,
        0,
        "7a97bcca673a030f84a7d5363fc4f9b98342d5ffe3a0b997a23ba1a39f5e1677",
    ),
];

/// A file without what changes from run to run: a surface up to the end of its faces.
fn told(b: Vec<u8>) -> Vec<u8> {
    if !b.starts_with(b"\xff\xff\xfe") {
        return b;
    }
    let at = b.windows(2).position(|w| w == b"\n\n").expect("a line") + 2;
    let count = |k: usize| u32::from_be_bytes([b[k], b[k + 1], b[k + 2], b[k + 3]]) as usize;
    b[at..at + 8 + 12 * (count(at) + count(at + 4))].to_vec()
}

fn files(dir: &Path) -> Vec<String> {
    let names = std::fs::read_dir(dir).expect("the folder");
    let mut names: Vec<String> = names
        .map(|f| {
            let name = f.expect("a file").file_name();
            name.into_string().expect("a name")
        })
        .collect();
    names.sort();
    names
}

/// What a run says or logs, without its times, its memory and its folder.
fn steady(t: &str) -> String {
    let hidden = [
        "VmPeak",
        "FSRUNTIME@",
        "registration took",
        "elapsed since",
        "Global() done",
        "supposed to be reproducible",
        "cwd ",
        "larmorx: ",
    ];
    let lines = t.split_inclusive('\n');
    lines
        .filter(|l| !hidden.iter().any(|h| l.contains(h)))
        .collect()
}

#[test]
fn golden() {
    const N: i32 = 5;
    let home = std::env::current_dir().expect("a folder");
    let mut wrong = Vec::new();
    // (a build without optimization makes a registration's maps in seconds: two of them, and the calls that end before)
    let slow = cfg!(debug_assertions);
    let whole = |words: &str| words.starts_with("-w 0") || words.contains("ONE");
    for &(words, mode, expected, left, hash) in GOLDEN {
        if slow && expected == 0 && !whole(words) {
            continue;
        }
        let (dir, _) = folder(N, 0.5, 32);
        regions(dir.path(), N);
        std::fs::write(
            dir.path().join("odd.label"),
            "#!ascii label  , from subject x vox2ras=TkReg\n1\n9999  0  0  0 0\n",
        )
        .expect("a label");
        let there = files(dir.path());
        std::env::set_current_dir(dir.path()).expect("the folder");
        let (o, e) = (Text::default(), Text::default());
        let args: Vec<Vec<u8>> = words
            .split_whitespace()
            .filter(|w| *w != "OLD")
            .chain(MAP.split_whitespace())
            .map(|w| w.as_bytes().to_vec())
            .collect();
        let mut env = Environment::from_pairs([
            ("OMP_NUM_THREADS", "2"),
            ("HOST", "here"),
            ("SURFER_SIDEDOOR", "1"),
            ("FREESURFER_HOME", "home"),
        ]);
        if words.starts_with("OLD") {
            env.set(b"FREESURFER_MRISrigidBodyAlignGlobal_useOld", b"1");
        }
        let [a, b] = [&o, &e].map(|t| Box::new(t.clone()));
        let status = larmorx_fs_surfaces::run("mris_register", &args, env, mode, a, b);
        std::env::set_current_dir(&home).expect("the folder");
        let mut h = Sha256::new();
        for t in [&o, &e] {
            let t = String::from_utf8_lossy(&t.0.lock().expect("the text")).into_owned();
            h.update(steady(&t));
        }
        let mut now = files(dir.path());
        now.retain(|f| !there.contains(f));
        for f in &now {
            h.update(f);
            let b = told(std::fs::read(dir.path().join(f)).expect("a file"));
            if f.ends_with(".out") {
                h.update(steady(&String::from_utf8_lossy(&b)));
            } else {
                h.update(b);
            }
        }
        let h: String = h.finalize().iter().map(|b| format!("{b:02x}")).collect();
        if (status, now.len(), h.as_str()) != (Some(expected), left, hash) {
            wrong.push(format!("{words} {mode:?}: {status:?} {}, {h}", now.len()));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}
