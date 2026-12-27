// SPDX-License-Identifier: Apache-2.0
//! `mris_sphere -v`, `-w`, `-debug` and `-expand`: the lines about a vertex, the log, the snapshots, and the files the program leaves in the folder it runs in.
//! One test alone in this file, since it changes that folder. FreeSurfer's library tells and writes the same for the calls of
//! `validation/investigations/freesurfer-mris-sphere-compare/sphere.py diagnostics` (no official program runs with these options).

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

/// A box of `n` by `n + 1` by `n + 2` with its sides cut into triangles, some of its vertices moved by a few eighths.
fn surface(n: i32) -> Vec<u8> {
    let size = [n, n + 1, n + 2];
    let mut number = std::collections::HashMap::new();
    let mut at: Vec<[f32; 3]> = Vec::new();
    let mut faces: Vec<[u32; 3]> = Vec::new();
    for axis in 0..3 {
        let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
        for side in [0, size[axis]] {
            for i in 0..size[u] {
                for j in 0..size[v] {
                    let mut of = |i: i32, j: i32| {
                        let mut p = [0; 3];
                        (p[axis], p[u], p[v]) = (side, i, j);
                        *number.entry(p).or_insert_with(|| {
                            let k = (p[0] * 5 + p[1] * 11 + p[2] * 17) % 7;
                            at.push(
                                [0, 1, 2].map(|c| p[c] as f32 * 4.0 + (k - c as i32) as f32 / 8.0),
                            );
                            at.len() as u32 - 1
                        })
                    };
                    let q = [of(i, j), of(i + 1, j), of(i + 1, j + 1), of(i, j + 1)];
                    let [a, b, c, d] = if side == 0 {
                        [q[0], q[3], q[2], q[1]]
                    } else {
                        q
                    };
                    faces.extend([[a, b, c], [a, c, d]]);
                }
            }
        }
    }
    let mut b = b"\xff\xff\xfecreated by larmorx\n\n".to_vec();
    b.extend((at.len() as i32).to_be_bytes());
    b.extend((faces.len() as i32).to_be_bytes());
    b.extend(at.iter().flatten().flat_map(|v| v.to_be_bytes()));
    b.extend(faces.iter().flatten().flat_map(|v| v.to_be_bytes()));
    b
}

/// The options, the files left beside the surfaces, the hash of everything told.
const GOLDEN: &[(&str, UpstreamDefects, &str, &str)] = &[
    (
        "-w 2 -debug -q -in 4 -n 2",
        Reproduce,
        "lh.in lh.out lh.out.out lh.out0000 lh.out0002 lh.out0004 lh.out0006 lh.out0008 lh.out0010 lh.out0012 lh.out0014 lh.out0016 lh.out0018 lh.out0020 lh.out0022 lh.out0024 lh.out0026 lh.out0028 lh.out0030 lh.out0032 lh.out0034 lh.out0036 lh.out0038 lh.out0040 lh.out0042 lh.out0044 lh.smoothwm",
        "680e8e7124c594f7e8af9d56fee37adab852fafbfb127cd61a20429b3f42610d",
    ),
    (
        "-w 0 -name told -seed 1 -a 4 -n 1 -tspring 0.5 -nlarea 0.5",
        Reproduce,
        "lh.in lh.out lh.smoothwm lh.told.out",
        "2072a9e25f8a8c860dee36984056637a0f290ba9553783335eee9b49de465a2c",
    ),
    (
        "-debug -v 20 -seed 1 -a 1 -n 2 -i -in 3 -nbrs 3 -vnum 5 4",
        Reproduce,
        "lh.in lh.out lh.smoothwm v20.log v20_dist_0000.log v20_dist_0001.log v20_dist_0002.log v20_dist_0003.log v20_dist_0004.log v20_dist_0005.log v20_dist_0006.log",
        "3dfcb43603289a25b1fea765bb2da8676dc25350c4229b5ede78f2ad20806911",
    ),
    (
        "-debug -adaptive -q -in 2 -n 3 -a 2",
        Fix,
        "lh.in lh.out lh.smoothwm",
        "8bee425193d1a56c1df2bbc1965171aad00df016aa677a313888fa4760be4145",
    ),
    (
        "-w 1 -v 20 -expand 0.5 -q -in 2 -n 1 -a 0",
        Fix,
        "lh.in lh.out lh.out.out lh.out.target_dist.0.mgz lh.out0000 lh.out0001 lh.out0002 lh.out0003 lh.out0004 lh.out0005 lh.out0006 lh.out0007 lh.out0008 lh.smoothwm out.targets.0",
        "3f8d63f71a566172145fa2000a0e7b84a468579fad2cbf8b4212064ab27804b0",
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

#[test]
fn golden() {
    let home = std::env::current_dir().expect("a folder");
    let mut wrong = Vec::new();
    for (k, &(words, mode, files, hash)) in GOLDEN.iter().enumerate() {
        let dir = tempfile::tempdir().expect("a folder");
        for name in ["lh.in", "lh.smoothwm"] {
            std::fs::write(dir.path().join(name), surface(4)).expect("written");
        }
        std::env::set_current_dir(dir.path()).expect("the folder");
        let (o, e) = (Text::default(), Text::default());
        let args: Vec<Vec<u8>> = words
            .split_whitespace()
            .chain(["lh.in", "lh.out"])
            .map(|w| w.as_bytes().to_vec())
            .collect();
        let env = Environment::from_pairs([("OMP_NUM_THREADS", "2"), ("HOST", "here")]);
        let streams = [&o, &e].map(|t| Box::new(t.clone()));
        let [a, b] = streams;
        let status = larmorx_fs_surfaces::run("mris_sphere", &args, env, mode, a, b);
        std::env::set_current_dir(&home).expect("the folder");
        assert_eq!(status, Some(0), "{words}");
        let text = |t: &Text| {
            let t = String::from_utf8_lossy(&t.0.lock().expect("the text")).into_owned();
            let steady = |l: &&str| {
                ![
                    "spherical trans",
                    "unfolding took",
                    "FSRUNTIME@",
                    "#VMPC#",
                    "-01: dt",
                ]
                .iter()
                .any(|w| l.starts_with(w))
                    && !l.starts_with("larmorx: ")
            };
            t.split_inclusive('\n').filter(steady).collect::<String>()
        };
        let mut h = Sha256::new();
        h.update(text(&o));
        h.update(text(&e));
        let mut left: Vec<String> = std::fs::read_dir(dir.path())
            .expect("the folder")
            .map(|f| {
                f.expect("a file")
                    .file_name()
                    .into_string()
                    .expect("a name")
            })
            .collect();
        left.sort();
        for f in &left {
            h.update(told(std::fs::read(dir.path().join(f)).expect("a file")));
        }
        if let Some(dump) = std::env::var_os("FS_SURFACES_SPHERE_TOLD_DUMP") {
            let to = Path::new(&dump).join(format!("{k}"));
            std::fs::create_dir_all(&to).expect("a folder");
            for f in &left {
                std::fs::copy(dir.path().join(f), to.join(f)).expect("copied");
            }
            let said = [words, "\n=====\n", &text(&o), "\n=====\n", &text(&e)].concat();
            std::fs::write(to.join("said"), said).expect("written");
        }
        let left = left.join(" ");
        let h: String = h.finalize().iter().map(|b| format!("{b:02x}")).collect();
        if (left.as_str(), h.as_str()) != (files, hash) {
            wrong.push(format!("{words}: {left:?}, {h:?}"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}
