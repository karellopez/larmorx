// SPDX-License-Identifier: Apache-2.0
//! `mris_sphere` operation by operation (`specs/mris_sphere.md`): every kind of step, term and surface, each with the hash of its status,
//! its lines (every energy among them) and its sphere. Recorded on Linux x64 beside FreeSurfer's own program, which gives the same
//! (`validation/investigations/freesurfer-cleanroom-surfaces/golden.py --sphere`); every platform repeats them.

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

type Shape = (Vec<[f32; 3]>, Vec<[u32; 3]>);

/// An octahedron of side `n` cut into triangles and blown up to a ball of 60 mm, with dents of `dent` mm that whole numbers decide.
fn ball(n: i32, dent: f32, seed: i32) -> Shape {
    let mut number = std::collections::HashMap::new();
    let mut at = Vec::new();
    let mut of = |p: [i32; 3]| {
        *number.entry(p).or_insert_with(|| {
            let q = p.map(|c| c as f32);
            let l = (q[0] * q[0] + q[1] * q[1] + q[2] * q[2]).sqrt();
            let k = (p[0] * 7 + p[1] * 13 + p[2] * 29 + seed).rem_euclid(11) as f32 / 5.0 - 1.0;
            let r = 60.0 + dent * k;
            at.push(q.map(|c| c * (r / l)));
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

/// A square ring, `n` pieces around and 8 across it: a surface with a handle, which no sphere takes without folds.
fn ring(n: usize) -> Shape {
    // (a square's corners and sides, walked in `n` equal steps)
    let around = |t: usize, of: usize| -> [f32; 2] {
        let s = 4.0 * t as f32 / of as f32;
        let k = s as usize;
        let f = 2.0 * (s - k as f32) - 1.0;
        match k {
            0 => [f, -1.0],
            1 => [1.0, f],
            2 => [-f, 1.0],
            _ => [-1.0, -f],
        }
    };
    let mut at = Vec::new();
    for i in 0..n {
        let [x, y] = around(i, n);
        for j in 0..8 {
            let [u, w] = around(j, 8);
            let r = 40.0 + 14.0 * u + (i * 5 + j * 3) as f32 % 7.0 / 10.0;
            at.push([r * x, r * y, 14.0 * w]);
        }
    }
    let place = |i: usize, j: usize| ((i % n) * 8 + j % 8) as u32;
    let mut faces = Vec::new();
    for i in 0..n {
        for j in 0..8 {
            let [a, b, c, d] = [
                place(i, j),
                place(i + 1, j),
                place(i + 1, j + 1),
                place(i, j + 1),
            ];
            faces.extend([[a, b, c], [a, c, d]]);
        }
    }
    (at, faces)
}

fn write(path: &Path, (at, faces): &Shape) {
    let mut b = b"\xff\xff\xfecreated by larmorx\n\n".to_vec();
    b.extend((at.len() as i32).to_be_bytes());
    b.extend((faces.len() as i32).to_be_bytes());
    b.extend(at.iter().flatten().flat_map(|v| v.to_be_bytes()));
    b.extend(faces.iter().flatten().flat_map(|v| v.to_be_bytes()));
    std::fs::write(path, b).expect("a surface");
}

/// The surfaces by their names: the inflated one, the original.
fn surfaces(name: &str) -> (Shape, Shape) {
    let far = |(mut at, faces): Shape, by: [f32; 3]| {
        for p in &mut at {
            *p = std::array::from_fn(|k| p[k] * by[k]);
        }
        (at, faces)
    };
    match name {
        "ball" => (far(ball(5, 6.0, 0), [1.0, 1.25, 0.75]), ball(5, 14.0, 3)),
        // rough: folds on the sphere from the start
        "rough" => (ball(5, 26.0, 0), ball(5, 14.0, 3)),
        "inside-out" => (far(ball(5, 6.0, 0), [-1.0, 1.25, 0.75]), ball(5, 14.0, 3)),
        "ring" => (far(ring(12), [1.5, 1.375, 1.5]), ring(12)),
        _ => unreachable!("{name}"),
    }
}

/// A run in a folder: its status, its two streams without the times and the memory.
fn sphere(dir: &Path, words: &str, mode: UpstreamDefects, threads: usize) -> (i32, String, String) {
    let mut env = Environment::new();
    env.set(b"OMP_NUM_THREADS", threads.to_string().as_bytes());
    env.set(b"SURFER_SIDEDOOR", b"1");
    env.set(b"FREESURFER_logSSE", b"1");
    let (out, err) = (Text::default(), Text::default());
    let mut args: Vec<Vec<u8>> = words
        .split_whitespace()
        .map(|w| w.as_bytes().to_vec())
        .collect();
    for name in ["lh.i", "lh.o"] {
        args.push(dir.join(name).display().to_string().into_bytes());
    }
    let [a, b] = [&out, &err].map(|t| Box::new(t.clone()));
    let status = larmorx_fs_surfaces::run("mris_sphere", &args, env, mode, a, b);
    let text = |t: &Text| -> String {
        let t = String::from_utf8_lossy(&t.0.lock().expect("the text")).into_owned();
        let t = t.replace(&dir.display().to_string(), "<dir>");
        let hidden = [
            "VmPeak",
            "FSRUNTIME@",
            "spherical transformation took",
            "available threads",
        ];
        t.split_inclusive('\n')
            .filter(|l| !hidden.iter().any(|h| l.contains(h)))
            // (the folder's separator is the platform's)
            .map(|l| {
                if l.contains("<dir>") {
                    l.replace('\\', "/")
                } else {
                    l.to_owned()
                }
            })
            .collect()
    };
    (status.expect("the program"), text(&out), text(&err))
}

const CASES: [(&str, &str, UpstreamDefects, &str); 19] = [
    (
        "ball",
        "-seed 1 -a 4",
        Reproduce,
        "13f69659d30561743a0210e33ccf956cfcd83f26194375b76a5cad22ee9fc6ab",
    ),
    (
        "rough",
        "-seed 2 -a 16 -n 4",
        Reproduce,
        "29dc1cbaac9884764d80c085526a9ffd9ce5aea31203f2b367d9537fd37b7fbb",
    ),
    (
        "inside-out",
        "-seed 3 -a 1 -n 3",
        Reproduce,
        "15aa8695e7e2134366820218c13d7d5dccf547a76549b15eefd73153d9b8e58f",
    ),
    (
        "ring",
        "-seed 4 -a 1 -n 3 -vnum 4 3",
        Reproduce,
        "011f38620106ae7b883f370c345fe67374565e7162c9379650df9a63e2641340",
    ),
    (
        "rough",
        "-q -seed 1 -a 4 -in 12",
        Reproduce,
        "a88839bb79fb02f3391f941202f20f3ca24c30ea69349b14d995fc48138905b5",
    ),
    (
        "ring",
        "-q -seed 1 -a 1 -in 9 -lm",
        Reproduce,
        "3fc473d953b1b3d40e1500eabdd0a569ac151fa19e17938fd38b01e0b4c21e6d",
    ),
    (
        "rough",
        "-seed 5 -a 1 -n 3 -lm",
        Reproduce,
        "117c1af4f39dbf03a28ba3532a40d59d831a6008e51b76de76736ac30fc644bf",
    ),
    (
        "rough",
        "-seed 6 -a 1 -n 4 -m 0.7",
        Reproduce,
        "94021934308e58b7e2f7c38142630e7b6c79127cc8bdd19e73690d8dad651ab1",
    ),
    (
        "ball",
        "-q -adaptive -seed 1 -a 1 -in 5 -tol 0.001",
        Reproduce,
        "15521656f6c61c1e9a0a479d77df975c68e55db6d64f90d7e70e14a9e02a3bb3",
    ),
    (
        "rough",
        "-q -adaptive -dt 0.7 -b 0.3 -dt_inc 1.3 -dt_dec 0.33 -error_ratio 1.01 -seed 1 -n 5 -a 4 -in 3",
        Reproduce,
        "cc97bc2a446ee1e940c73c6080a6a846d661d02892ebb7f2dc4385178a69fc08",
    ),
    (
        "rough",
        "-seed 1 -a 1 -n 2 -parea 0.1 -nldist 0.2 -spring 0.3 -tspring 0.4 -curv 0.5 -angle 0.6 -nlarea 0.7",
        Reproduce,
        "a4bb74cb209b62e7fa127ef9d78a35d5eb39baec81c96b138e0eddb62c80a67b",
    ),
    (
        "rough",
        "-seed 1 -a 1 -n 2 -p 2 -nlarea 1 -area 0 -nbrs 1",
        Reproduce,
        "d0d799606ee521a7054aeaf32b5f71e14b9c10bee66f403cacbd6b3ae3b4ff1f",
    ),
    (
        "rough",
        "-seed 1 -a 1 -n 2 -area 0 -remove_negative 0",
        Reproduce,
        "5c0d2ce03c9b5822401ea085efee423a9802e770f4a739a7522571b059981460",
    ),
    (
        "ball",
        "-seed 1 -a 0 -n 2 -d 0.5 -rotate 10 20 30 -left-right-reverse -ra",
        Reproduce,
        "cdf6edd2d11a8d4e782bd0c3f88d1de5d1dedc88c95177a3f178070f0a53d4d8",
    ),
    (
        "ball",
        "-seed 1 -a 0 -n 2 -i -in 12 -iavgs 4 -iarea 0.5 -inlarea 0.5 -ispring 0.2 -itspring 0.1 -spring_norm 0.3 -sphere 0.1 -convex 0.4 -idt 0.7",
        Reproduce,
        "b58460160fc20c4229aee831d1d05e1b691f4b6bb23c4326d0725a3180a1fe8e",
    ),
    (
        "ball",
        "-seed 1 -a 0 -n 1 -avgs 2 -nbrs 3 -vnum 5 4 -radius 80",
        Reproduce,
        "514c67a0d1d052784a8de21b0f893f108901403282d623745d44ef30dee01157",
    ),
    (
        "rough",
        "-seed 7 -a 1 -n 2 -nldist 0.5",
        Fix,
        "bcc10385ac07e49ebc50481f629a47c00dc77bbf2b3130bf74a9fab7619d2313",
    ),
    (
        "ball",
        "-q -seed 1 -a 0 -n 1 -in 2 -dist 1",
        Fix,
        "a42a9fe4d325b93738e06572026b007995ac19a9ca7fb2561857a645d711c045",
    ),
    (
        "ball",
        "-q -adaptive -dist 1 -seed 1 -a 0 -n 1 -in 2",
        Fix,
        "b662c20ebc25567e30cc996cdb295947f514c5b34fea505618e91c472eb45735",
    ),
];

/// (the only test of this program: it runs in a folder of its own, where `-rotate` leaves the surface `rot`)
#[test]
fn golden() {
    let mut wrong = Vec::new();
    let home = std::env::current_dir().expect("the folder");
    let work = tempfile::tempdir().expect("a folder");
    std::env::set_current_dir(work.path()).expect("the folder");
    for (k, (name, words, mode, expected)) in CASES.into_iter().enumerate() {
        let dir = tempfile::tempdir().expect("a folder");
        let (inflated, original) = surfaces(name);
        write(&dir.path().join("lh.i"), &inflated);
        write(&dir.path().join("lh.smoothwm"), &original);
        let mut hashes = Vec::new();
        for threads in [1, 3] {
            let (status, out, err) = sphere(dir.path(), words, mode, threads);
            let made = std::fs::read(dir.path().join("lh.o")).unwrap_or_default();
            // (the head names nobody; the last command line holds the folder)
            let from = made
                .windows(2)
                .position(|w| w == b"\n\n")
                .map_or(0, |i| i + 2);
            let numbers = 8 + 12 * (inflated.0.len() + inflated.1.len());
            let mut h = Sha256::new();
            h.update(format!("{status}\n{out}\n{err}\n"));
            h.update(&made[from..made.len().min(from + numbers)]);
            hashes.push(
                h.finalize()
                    .iter()
                    .map(|b| format!("{b:02x}"))
                    .collect::<String>(),
            );
            if threads == 1
                && let Some(dump) = std::env::var_os("FS_SURFACES_SPHERE_DUMP")
            {
                let to = Path::new(&dump).join(format!("{k:02}"));
                std::fs::create_dir_all(&to).expect("the case's folder");
                for f in ["lh.i", "lh.smoothwm", "lh.o"] {
                    let _ = std::fs::copy(dir.path().join(f), to.join(f));
                }
                let mode = if mode == Fix { "fix" } else { "reproduce" };
                let said =
                    format!("{words}\n=====\n{mode}\n=====\n{status}\n=====\n{out}\n=====\n{err}");
                std::fs::write(to.join("said"), said).expect("what was said");
            }
            let _ = std::fs::remove_file(dir.path().join("lh.o"));
            assert_eq!(
                std::fs::remove_file(work.path().join("rot")).is_ok(),
                words.contains("-rotate")
            );
        }
        assert_eq!(hashes[0], hashes[1], "{name} {words}: one thread and three");
        if hashes[0] != expected {
            wrong.push(format!("{k}: {}", hashes[0]));
        }
    }
    std::env::set_current_dir(home).expect("the folder");
    assert!(wrong.is_empty(), "{wrong:#?}");
}
