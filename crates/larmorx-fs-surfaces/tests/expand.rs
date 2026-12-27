// SPDX-License-Identifier: Apache-2.0
//! `mris_expand` by a distance (it is in no command yet: a share of the thickness is not finished) on a closed surface made with whole
//! numbers: the hashes of the positions FreeSurfer's program writes too (`FS_EXPAND_DUMP=<folder>` leaves the surface and the calls there,
//! `validation/investigations/freesurfer-cleanroom-expand/golden.py` runs FreeSurfer's program on them), one answer for every number of
//! threads and every vector width.

use std::path::Path;

use larmorx_core::defects::UpstreamDefects::Reproduce;
use larmorx_core::wide::{self, Width};
use larmorx_fs_core::Environment;
use sha2::{Digest, Sha256};

/// Two hills on a ball's faces: an octahedron of side `n` cut into triangles, pushed out to a ball of the same size, then pressed in along
/// one plane. Sums, products and roots only: the same everywhere.
fn surface(n: i32) -> (Vec<[f32; 3]>, Vec<[u32; 3]>) {
    let mut number = std::collections::HashMap::new();
    let mut at = Vec::new();
    let mut of = |p: [i32; 3]| {
        *number.entry(p).or_insert_with(|| {
            let long = f64::from(p.iter().map(|c| c * c).sum::<i32>()).sqrt();
            let q = p.map(|c| f64::from(c) / long);
            let far = f64::from(n) * (1.0 - 0.45 / (1.0 + 40.0 * q[0] * q[0]));
            at.push(q.map(|c| ((c * far * 256.0).round() / 256.0) as f32));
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

fn file(at: &[[f32; 3]], faces: &[[u32; 3]]) -> Vec<u8> {
    let mut b = b"\xff\xff\xfecreated by larmorx\n\n".to_vec();
    b.extend((at.len() as i32).to_be_bytes());
    b.extend((faces.len() as i32).to_be_bytes());
    b.extend(at.iter().flatten().flat_map(|v| v.to_be_bytes()));
    b.extend(faces.iter().flatten().flat_map(|v| v.to_be_bytes()));
    b
}

/// The positions a surface file holds (its first line is the day's date).
fn positions(b: &[u8]) -> &[u8] {
    let at = b.windows(2).position(|w| w == b"\n\n").unwrap() + 2;
    let n = i32::from_be_bytes(b[at..at + 4].try_into().unwrap()) as usize;
    &b[at + 8..at + 8 + 12 * n]
}

/// The calls, and the hash of the positions each leaves.
const CASES: &[(&str, &str)] = &[
    (
        "-navgs 4 0 lh.a 1.5 lh.out",
        "b8c662661c621851462b1826ef099a5e7f649fccacb8e3f9f4b1c51264792a6f",
    ),
    (
        "-navgs 2 1 -s 0.2 -convex 0.1 -tspring 0.2 -t 0.5 lh.a -0.6 lh.out",
        "c4010b0fdfdd6f381a023ad72c1fd347f10b092735463bc40c7c04759dd7f0a6",
    ),
    (
        "-navgs 4 1 -curv 0.2 -nspring 0.1 -spring_norm 0.1 -angle 0.05 -max_spring 0.05 lh.a 0.5 lh.out",
        "455fda20b8c4fa04b1dd97363d0c96951a482ad6a4d0e53a7e03b1a5cc2be28b",
    ),
];

fn expanded(dir: &Path, words: &str, threads: usize) -> Vec<u8> {
    let place = |w: &str| {
        if w.starts_with("lh.") {
            dir.join(w).to_str().unwrap().into()
        } else {
            w.into()
        }
    };
    let args: Vec<Vec<u8>> = words.split(' ').map(place).collect();
    let env = Environment::from_pairs([("OMP_NUM_THREADS", &threads.to_string()[..])]);
    let sink = || Box::new(std::io::sink());
    let status = larmorx_fs_surfaces::run("mris_expand", &args, env, Reproduce, sink(), sink());
    assert_eq!(status.unwrap(), 0, "{words}");
    std::fs::read(dir.join("lh.out")).unwrap()
}

#[test]
fn by_a_distance() {
    let dir = tempfile::tempdir().unwrap();
    let (at, faces) = surface(14);
    std::fs::write(dir.path().join("lh.a"), file(&at, &faces)).unwrap();
    let dump = std::env::var_os("FS_EXPAND_DUMP");
    if let Some(to) = &dump {
        let calls: Vec<&str> = CASES.iter().map(|c| c.0).collect();
        std::fs::write(Path::new(to).join("calls"), calls.join("\n")).unwrap();
        std::fs::write(Path::new(to).join("lh.a"), file(&at, &faces)).unwrap();
    }
    let mut wrong = Vec::new();
    for (k, (words, want)) in CASES.iter().enumerate() {
        let mut first: Option<String> = None;
        for (threads, width) in [(1, Width::Avx512), (3, Width::Avx2), (2, Width::Ordinary)] {
            wide::limit(width);
            let made = expanded(dir.path(), words, threads);
            if let Some(to) = dump.as_ref().filter(|_| first.is_none()) {
                std::fs::write(Path::new(to).join(format!("{k}.out")), &made).unwrap();
            }
            let hash = Sha256::digest(positions(&made));
            let hash: String = hash.iter().map(|b| format!("{b:02x}")).collect();
            let of = first.get_or_insert_with(|| hash.clone());
            assert_eq!(*of, hash, "{words}: {threads} threads, {width:?}");
        }
        wide::limit(Width::Avx512);
        let got = first.unwrap();
        if got != *want {
            wrong.push(format!("{words}: {got}"));
        }
    }
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}
