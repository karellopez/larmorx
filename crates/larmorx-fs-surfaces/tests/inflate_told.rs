// SPDX-License-Identifier: Apache-2.0
//! `mris_inflate -v` and `-w`: the lines about a vertex, the log, the snapshots, and the files the program leaves in the folder it runs in.
//! One test alone in this file, since it changes that folder. The hashes are of what FreeSurfer's library writes too, compared on Linux x64 by
//! `validation/investigations/freesurfer-cleanroom-surfaces/golden.py --told`.

use std::io::Write;
use std::path::Path;
use std::sync::{Arc, Mutex};

use larmorx_core::defects::UpstreamDefects::{Fix, Reproduce};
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

/// The options, the exit status, the files left beside the surfaces, the hash of everything told.
const GOLDEN: &[(&str, i32, &str, &str)] = &[
    (
        "-w 2 -n 5 -a 1",
        0,
        "lh.in lh.out lh.out0000 lh.out0002 lh.out0004 lh.out0006 lh.out0008 lh.out0010 lh.sulc out.out",
        "328502efc07e90906c7bcd20235e6c9172956db4275ebd8108e3e9ef10f16dd5",
    ),
    (
        "-w 0 -n 5 -a 0 -name told -hvariable -seed 5 -f 0.3 -rh",
        0,
        "lh.in lh.out rh.sulc told.out",
        "def9da888b568cec779fb263537bb19b97ff3878b7c3f48463d710ce4cba0907",
    ),
    (
        "-w 3 -n 3 -a 4 -sphere 0.3 -lm",
        0,
        "lh.in lh.out lh.out.out lh.out0000 lh.out0003 lh.out0006 lh.out0009 lh.sulc",
        "0266c9f7d41af7430717ec9a7aab82c099a3788a1a9e94900201a283ed81b98d",
    ),
    (
        "-v 20 -n 1 -a 2 -curv 0.3 -spring 0.2 -tspring 0.1",
        0,
        "lh.in lh.out lh.sulc qcurv.dat v20_dist_0000.log v20_dist_0001.log",
        "7d5b537753553261fa4133fc9cb8e2ffa0b3a7e54171a7b2205214e6b569ad1f",
    ),
    (
        "-v 20 -n 1 -a 1 -sphere 0.2",
        0,
        "lh.in lh.out lh.sulc v20_dist_0000.log v20_dist_0001.log",
        "fc2dc03c722ecd332496371e11ce848d15b7617ba9b20bd3ce26af01ed292762",
    ),
    (
        "-w 1 -n 1 -name none/told",
        1,
        "lh.in",
        "c58471f141e574aa7ae99d96deea00334babdf69036478785faf2084d621fa38",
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
    for (k, &(words, expected, files, hash)) in GOLDEN.iter().enumerate() {
        let dir = tempfile::tempdir().expect("a folder");
        std::fs::write(dir.path().join("lh.in"), surface(4)).expect("written");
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
        let status = larmorx_fs_surfaces::run("mris_inflate", &args, env, Reproduce, a, b);
        std::env::set_current_dir(&home).expect("the folder");
        assert_eq!(status, Some(expected), "{words}");
        let text = |t: &Text| {
            let t = String::from_utf8_lossy(&t.0.lock().expect("the text")).into_owned();
            let steady = |l: &&str| {
                !l.starts_with("mris_inflate ")
                    && !l.starts_with("inflation took")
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
        if let Some(dump) = std::env::var_os("FS_SURFACES_TOLD_DUMP") {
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

    // a file about the vertex that cannot be made (FS-1309): left out, or FreeSurfer's crash
    let dir = tempfile::tempdir().expect("a folder");
    std::fs::write(dir.path().join("lh.in"), surface(2)).expect("written");
    std::fs::create_dir(dir.path().join("qcurv.dat")).expect("a folder");
    std::env::set_current_dir(dir.path()).expect("the folder");
    let run = |mode| {
        let args = [
            "-v", "3", "-curv", "1", "-n", "1", "-a", "0", "lh.in", "lh.out",
        ];
        let args: Vec<Vec<u8>> = args.iter().map(|w| w.as_bytes().to_vec()).collect();
        let (o, e) = (Text::default(), Text::default());
        larmorx_fs_surfaces::run(
            "mris_inflate",
            &args,
            Environment::new(),
            mode,
            Box::new(o),
            Box::new(e),
        )
    };
    let both = [run(Fix), run(Reproduce)];
    std::env::set_current_dir(&home).expect("the folder");
    assert_eq!(both, [Some(0), Some(139)]);
    assert!(wrong.is_empty(), "{wrong:#?}");
}
