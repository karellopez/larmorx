// SPDX-License-Identifier: Apache-2.0
//! `mris_remesh` on cubes in quarter steps, whose many equal edges put the order of its steps to the test: the hash of each call's status,
//! lines and surface, recorded on Linux x64 beside FreeSurfer's own program, which gives the same with `reproduce`
//! (`validation/investigations/freesurfer-cleanroom-surfaces/golden.py --remesh`).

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

/// The skin of a cube of `n` squares a side in two triangles each, in the middle of the space; corner `dent` pushed through the other
/// side; the first `open` triangles left out; each coordinate moved by up to `rough` quarters that whole numbers decide.
fn cube(path: &Path, n: i32, dent: bool, open: usize, rough: i32) {
    let mut number = std::collections::HashMap::new();
    let mut at: Vec<[i32; 3]> = Vec::new();
    let mut faces: Vec<[usize; 3]> = Vec::new();
    for axis in 0..3 {
        for side in [0, n] {
            for i in 0..n {
                for j in 0..n {
                    let mut q = [(i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1)].map(|(a, b)| {
                        let mut p = [0; 3];
                        (p[axis], p[(axis + 1) % 3], p[(axis + 2) % 3]) = (side, a, b);
                        *number.entry(p).or_insert_with(|| {
                            at.push(p);
                            at.len() - 1
                        })
                    });
                    if side == 0 {
                        q.reverse();
                    }
                    faces.extend([[q[0], q[1], q[2]], [q[0], q[2], q[3]]]);
                }
            }
        }
    }
    let mut b = b"\xff\xff\xfecreated by larmorx\n\n".to_vec();
    let faces = &faces[open..];
    for count in [at.len(), faces.len()] {
        b.extend((count as i32).to_be_bytes());
    }
    for p in &at {
        let mut q: [f32; 3] = std::array::from_fn(|k| {
            let off = (p[0] * 7 + p[1] * 13 + p[2] * 29 + 5 * k as i32).rem_euclid(2 * rough + 1);
            p[k] as f32 - n as f32 / 2.0 + (off - rough) as f32 / 4.0
        });
        if dent && *p == [n / 2, n / 2, n] {
            q[2] = -(n as f32) / 2.0 - 0.75;
        }
        b.extend(q.iter().flat_map(|c| c.to_be_bytes()));
    }
    for v in faces.iter().flatten() {
        b.extend((*v as i32).to_be_bytes());
    }
    std::fs::write(path, b).expect("a surface");
}

/// The options, the cube (squares a side, dented, triangles left out, roughness), the mode, the status, the hash.
type Case = (
    &'static str,
    (i32, bool, usize, i32),
    UpstreamDefects,
    i32,
    &'static str,
);
const CASES: [Case; 15] = [
    (
        "--remesh --iters 3",
        (6, false, 0, 0),
        Reproduce,
        0,
        "e694325dd89e1596cd1e355dc74f9800aced57b3399cc71ec66b9c411bca7521",
    ),
    (
        "--remesh --iters 3",
        (6, true, 0, 0),
        Reproduce,
        0,
        "ac2804a43cb5f03ee31c8c14536e54ce1e1d1a3e0f12d3a1777e0e37475e295a",
    ),
    (
        "--remesh --iters 2",
        (7, false, 0, 1),
        Reproduce,
        0,
        "f9ef96ff3e8e19bb0b87fc7f10f8cfaab6a9b6914afbb0dbffea1bcf3b7e807a",
    ),
    (
        "--remesh --iters 2",
        (5, false, 2, 0),
        Fix,
        0,
        "876b1f2e9a16d0e5cd438529a69b6acf558ed7d0b3b1cdbc4f7efd43174e37b9",
    ),
    (
        "--remesh --iters 2",
        (5, false, 2, 0),
        Reproduce,
        139,
        "2262bff544bc3afa1954c7374e8d4cedd7689dc0cb22fd8410320d65366e2779",
    ),
    (
        "--nvert 150 --iters 2",
        (6, false, 0, 0),
        Reproduce,
        0,
        "6db85932cb58c39979dc42b97eb3f9d11f8e11b3f188051334716807a8811d39",
    ),
    (
        "--nvert 300",
        (6, false, 0, 1),
        Reproduce,
        0,
        "859cbb3ec0ea21377254c0e3e9e885bc1481691cb452c9878ef039905b97200b",
    ),
    (
        "--nvert 200 --iters 1",
        (6, true, 0, 0),
        Reproduce,
        134,
        "9bf78be1ca93787405080c1b1685e8a77be4e9af7b41d39f016f80f1836c46f1",
    ),
    (
        "--nvert 200 --iters 1",
        (6, true, 0, 0),
        Fix,
        1,
        "4d7041c7ef09fd840cf331d7b9069218ed151eda43552f4dd99c6b35a184c6b3",
    ),
    (
        "--nvert -5",
        (4, false, 0, 0),
        Reproduce,
        1,
        "0ab49ef5bd9024215ab41e15b6eb3cfffcff41cf195de9b5e9e51d3cc9a6817e",
    ),
    (
        "--edge-len 0.6 --iters 2",
        (4, false, 0, 1),
        Reproduce,
        0,
        "e0f2c7af76d8cd7bd4fbe0fc09bcd4ae541fb42ad6426ad856b4190d3271a83c",
    ),
    (
        "--edge-len nan",
        (4, false, 0, 1),
        Reproduce,
        0,
        "372740729157dc24f23e6a969d904dfaecfef217b7ea972cdbe70402f0975e1b",
    ),
    (
        "--desired-face-area 0.8 --iters 2",
        (6, false, 0, 0),
        Reproduce,
        0,
        "32e197d590f2b7e5689fc9cd190124fe5f704340956a1b03f561d3dd4c52533e",
    ),
    (
        "--desired-face-area 0",
        (4, false, 0, 0),
        Fix,
        1,
        "a7e497c800095983bbb1daeac4c66c4b7299fc38d15a177a639055eb4f89b32b",
    ),
    (
        "--desired-face-area 0",
        (4, false, 0, 0),
        Reproduce,
        1,
        "a5c4c1e73a4496dad22eea221682d10b712961ad23397d36ea5aaeb2cb5c95d2",
    ),
];

#[test]
fn golden() {
    let mut wrong = Vec::new();
    for (k, case) in CASES.into_iter().enumerate() {
        let (words, (n, dent, open, rough), mode, status, expected) = case;
        let mut hashes = Vec::new();
        for threads in [1, 3] {
            let dir = tempfile::tempdir().expect("a folder");
            let at = |name: &str| dir.path().join(name).display().to_string();
            cube(&dir.path().join("lh.i"), n, dent, open, rough);
            let mut env = Environment::new();
            env.set(b"OMP_NUM_THREADS", format!("{threads}").as_bytes());
            let line = words.split(' ').map(str::to_owned);
            let line = line.chain(["-i".into(), at("lh.i"), "-o".into(), at("lh.o")]);
            let args: Vec<Vec<u8>> = line.map(String::into_bytes).collect();
            let (out, err) = (Text::default(), Text::default());
            let streams = [&out, &err].map(|t| Box::new(t.clone()));
            let [a, b] = streams;
            let code = larmorx_fs_surfaces::run("mris_remesh", &args, env, mode, a, b);
            let mut h = Sha256::new();
            h.update(code.expect("the program").to_string());
            for t in [&out, &err] {
                h.update(&*t.0.lock().expect("the text"));
            }
            let made = std::fs::read(dir.path().join("lh.o")).unwrap_or_default();
            if threads == 1
                && let Some(to) = std::env::var_os("FS_SURFACES_REMESH_DUMP")
            {
                let to = Path::new(&to).join(format!("{k:02}"));
                std::fs::create_dir_all(&to).expect("the case's folder");
                std::fs::copy(dir.path().join("lh.i"), to.join("lh.i")).expect("a copy");
                std::fs::write(to.join("lh.o"), &made).expect("a copy");
                let text = |t: &Text| {
                    let t = t.0.lock().expect("the text");
                    String::from_utf8_lossy(&t).into_owned()
                };
                let mode = if mode == Fix { "fix" } else { "reproduce" };
                let said = format!(
                    "{words}\n=====\n{mode}\n=====\n{status}\n=====\n{}\n=====\n{}",
                    text(&out),
                    text(&err)
                );
                std::fs::write(to.join("said"), said).expect("what was said");
            }
            // (the first line names who made it)
            let from = made.windows(2).position(|w| w == b"\n\n").unwrap_or(0);
            h.update(&made[from..]);
            assert_eq!(code, Some(status), "{words} {mode:?}");
            let hex: String = h.finalize().iter().map(|b| format!("{b:02x}")).collect();
            hashes.push(hex);
        }
        assert_eq!(hashes[0], hashes[1], "{words}: one thread and three");
        if hashes[0] != expected {
            wrong.push(hashes.swap_remove(0));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}
