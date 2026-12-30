// SPDX-License-Identifier: Apache-2.0
//! `mris_expand` on a closed surface made with whole numbers, by a distance and by a share of a thickness: the hashes of the positions FreeSurfer's program writes too (`FS_EXPAND_DUMP=<folder>` leaves the surface and the calls there,
//! `validation/investigations/freesurfer-cleanroom-expand/golden.py` runs FreeSurfer's program on them), one answer for every number of
//! threads and every vector width.

use std::io::Write;
use std::path::Path;
use std::sync::{Arc, Mutex};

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
    // the volume it belongs to: FreeSurfer's program needs one to look for faces of the sphere
    b.extend([2i32, 0, 20].iter().flat_map(|v| v.to_be_bytes()));
    b.extend(b"valid = 1\nfilename = t1.mgh\nvolume = 40 40 40\nvoxelsize = 1 1 1\nxras   = -1 0 0\nyras   = 0 0 -1\nzras   = 0 1 0\ncras   = 0 0 0\n");
    b
}

/// A volume's file: its extents, its type, and its voxels.
fn volume(extents: [i32; 3], kind: i32, voxels: impl Iterator<Item = u8>) -> Vec<u8> {
    let [x, y, z] = extents;
    let mut b: Vec<u8> = [1, x, y, z, 1, kind, 0]
        .iter()
        .flat_map(|v| v.to_be_bytes())
        .collect();
    b.extend([0, 1]);
    let way = [
        1f32, 1.0, 1.0, -1.0, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0,
    ];
    b.extend(way.iter().flat_map(|v| v.to_be_bytes()));
    b.resize(284, 0);
    b.extend(voxels);
    b
}

/// What the calls read: the surface, the one outside it, the sphere it was unfolded on, the thickness (none on a cap), a map of shares, a
/// label, a volume that is bright inside.
fn given(at: &[[f32; 3]], faces: &[[u32; 3]]) -> Vec<(&'static str, Vec<u8>)> {
    let long = |p: &[f32; 3]| (p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt();
    let far = |p: &[f32; 3]| if p[1] > 12.0 { 0.0 } else { 2.0 + p[2] / 16.0 };
    let outer: Vec<[f32; 3]> = at
        .iter()
        .map(|p| p.map(|c| ((c + c / long(p) * far(p)) * 256.0).round() / 256.0))
        .collect();
    // (some way round the ball, so that the lines do not start side by side)
    let sphere: Vec<[f32; 3]> = at
        .iter()
        .map(|p| {
            let q = [p[0] + p[2] / 16.0, p[1] - p[0] / 32.0, p[2] + p[1] / 16.0];
            q.map(|c| c / long(&q) * 100.0)
        })
        .collect();
    let mut thickness = b"\xff\xff\xff".to_vec();
    thickness.extend((at.len() as i32).to_be_bytes());
    thickness.extend((faces.len() as i32).to_be_bytes());
    thickness.extend(1i32.to_be_bytes());
    thickness.extend(at.iter().flat_map(|p| far(p).to_be_bytes()));
    let shares = (0..at.len()).flat_map(|v| ((v % 5) as f32 / 8.0 + 0.25).to_be_bytes());
    let inside: Vec<usize> = (0..at.len()).filter(|&v| at[v][0] > -4.0).collect();
    let label = inside
        .iter()
        .fold(format!("#!ascii label\n{}\n", inside.len()), |t, v| {
            t + &format!("{v}  0.0  0.0  0.0 0.0\n")
        });
    let t1 = (0..40 * 40 * 40).map(|k: i32| {
        let q = [k % 40 - 20, k / 40 % 40 - 20, k / 1600 - 20];
        let square = q.iter().map(|c| c * c).sum::<i32>();
        (170 - square / 2).clamp(0, 150) as u8
    });
    vec![
        ("lh.a", file(at, faces)),
        ("lh.pial", file(&outer, faces)),
        ("lh.sphere", file(&sphere, faces)),
        ("lh.thickness", thickness),
        ("map.mgh", volume([at.len() as i32, 1, 1], 3, shares)),
        ("part.label", label.into_bytes()),
        ("t1.mgh", volume([40; 3], 0, t1)),
    ]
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
    (
        "-norm 0.5 -navgs 2 0 lh.a 3 lh.out",
        "140b59a6a61231f1b5b94ae787629192289f8de5827863d4643931d718ad2234",
    ),
    (
        "-thickness -navgs 2 0 lh.a 0.5 lh.out",
        "2899bc9bb8165becb6cbb865d5accf1d78d74783a28202638ecf57e64358f489",
    ),
    (
        "-tmap map.mgh -navgs 1 0 -s 0.1 lh.a 0.5 lh.out",
        "0b3a345ec1850bc5b43cdb8ac9ce7b026b1af1862a2e4f445f836b524d0b64f2",
    ),
    (
        "-thickness -navgs 2 0 -label part.label lh.a 0.5 lh.out",
        "f091a0a498a7bbfce0f095069539f2aa79470f7bb28c014847c7e65f11958166",
    ),
    (
        "-thickness -navgs 1 1 -intensity 90 t1.mgh lh.a 1 lh.out",
        "cd6facc3c2c567d4003031e7e20355e61e92d97b0a292cf3705614a69db46faa",
    ),
];

fn expanded(dir: &Path, words: &str, threads: usize) -> Vec<u8> {
    told(dir, words, threads, Box::new(std::io::sink()))
}

/// The same, what the program prints into `out`.
fn told(dir: &Path, words: &str, threads: usize, out: Box<dyn Write + Send>) -> Vec<u8> {
    let place = |w: &str| {
        if w.starts_with("lh.") || w.ends_with(".mgh") || w.ends_with(".label") {
            dir.join(w).to_str().unwrap().into()
        } else {
            w.into()
        }
    };
    let args: Vec<Vec<u8>> = words.split(' ').map(place).collect();
    let env = Environment::from_pairs([("OMP_NUM_THREADS", &threads.to_string()[..])]);
    let sink = Box::new(std::io::sink());
    let status = larmorx_fs_surfaces::run("mris_expand", &args, env, Reproduce, out, sink);
    assert_eq!(status.unwrap(), 0, "{words}");
    std::fs::read(dir.join("lh.out")).unwrap()
}

#[test]
fn every_way() {
    let dir = tempfile::tempdir().unwrap();
    let (at, faces) = surface(14);
    let given = given(&at, &faces);
    let dump = std::env::var_os("FS_EXPAND_DUMP");
    let folders = [Some(dir.path().as_os_str()), dump.as_deref()];
    for to in folders.into_iter().flatten() {
        for (name, b) in &given {
            std::fs::write(Path::new(to).join(name), b).unwrap();
        }
    }
    if let Some(to) = &dump {
        let calls: Vec<&str> = CASES.iter().map(|c| c.0).collect();
        std::fs::write(Path::new(to).join("calls"), calls.join("\n")).unwrap();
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

/// What a program prints, kept.
#[derive(Clone, Default)]
struct Kept(Arc<Mutex<Vec<u8>>>);

impl Write for Kept {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().write(b)
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// `-v`: every term says what it does to one vertex, and the surface is the one of the call without it.
#[test]
fn one_vertex_told() {
    let dir = tempfile::tempdir().unwrap();
    let (at, faces) = surface(8);
    for (name, b) in given(&at, &faces) {
        std::fs::write(dir.path().join(name), b).unwrap();
    }
    for (words, lines) in [
        (
            "-convex 0.1 -spring_norm 0.1 -max_spring 0.05 -navgs 2 1 lh.a 0.5 lh.out",
            &[
                "v 40: moving outwards 0.50mm\n",
                "v40, target - ",
                "\nl_location: targ (",
                "\nv 40 spring term:         (",
                "\nv 40 convexity term: (",
                "\nv 40 spring norm term: (",
                "\nv 40 spring max term:     (",
                "\nbefore averaging 2 times dot = ",
            ][..],
        ),
        (
            "-thickness -navgs 1 1 -intensity 90 t1.mgh lh.a 1 lh.out",
            &[
                "E_parallel: vno = 40, E = ",
                "\nl_thick_parallel: v 40: E0=",
                ", orig area ",
                "v 40: thickness=",
                "\nv 40: orig (",
            ],
        ),
    ] {
        let plain = expanded(dir.path(), words, 2);
        let kept = Kept::default();
        let watched = told(
            dir.path(),
            &format!("-v 40 {words}"),
            2,
            Box::new(kept.clone()),
        );
        assert!(positions(&plain) == positions(&watched), "{words}");
        let text = String::from_utf8(kept.0.lock().unwrap().clone()).unwrap();
        for line in lines {
            assert!(text.contains(line), "{words}: {line:?} is not in\n{text}");
        }
    }
}
