// SPDX-License-Identifier: Apache-2.0
//! `mris_register` on small spheres and a small map made here. **Operation by operation** (`specs/mris_register.md`): every kind of step,
//! feature and search, each with the hash of its status, its lines (every energy among them) and its sphere, recorded on Linux x64 beside
//! FreeSurfer's own program, which gives the same (`validation/investigations/freesurfer-cleanroom-surfaces/golden.py --register`).
//! **larmorx's own way** (recon-all's call): one sphere for every number of threads, every vector width and every platform. How far that
//! one is from FreeSurfer's is judged on heads (`validation/investigations/freesurfer-mris-register-compare/`).

use std::io::Write;
use std::path::Path;

use larmorx_core::defects::UpstreamDefects::{self, Fix, Reproduce};
use larmorx_core::wide;
use larmorx_fs_core::Environment;
use sha2::{Digest, Sha256};

mod register_parts;
use register_parts::{Text, folder};

/// The folder's own name (`%` in the words).
fn own_name(dir: &Path) -> String {
    let name = dir.file_name().expect("a name");
    name.to_string_lossy().into_owned()
}

/// A run in a folder: its status, its two streams without the times, the memory and the folder's name.
fn register(
    dir: &Path,
    words: &str,
    mode: UpstreamDefects,
    threads: usize,
    told: bool,
) -> (i32, String, String) {
    let mut env = Environment::new();
    env.set(b"OMP_NUM_THREADS", threads.to_string().as_bytes());
    env.set(b"SURFER_SIDEDOOR", b"1");
    if told {
        env.set(b"FREESURFER_logSSE", b"1");
    }
    let (out, err) = (Text::default(), Text::default());
    let args: Vec<Vec<u8>> = words
        .split_whitespace()
        .map(|w| w.replace('@', &format!("{}/", dir.display())))
        .map(|w| w.replace('%', &own_name(dir)).into_bytes())
        .collect();
    let [a, b] = [&out, &err].map(|t| Box::new(t.clone()));
    let status = larmorx_fs_surfaces::run("mris_register", &args, env, mode, a, b);
    let text = |t: &Text| -> String {
        let t = String::from_utf8_lossy(&t.0.lock().expect("the text")).into_owned();
        let t = t.replace(&dir.display().to_string(), "<dir>");
        let t = t.replace(&own_name(dir), "<name>");
        let hidden = [
            "VmPeak",
            "FSRUNTIME@",
            "registration took",
            "elapsed since",
            "Global() done",
            // (it begins with the test program's own file name)
            "supposed to be reproducible",
            "cwd ",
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

/// The coordinates and the faces of a surface file, without its head and its tags.
fn numbers(path: &Path) -> Vec<u8> {
    let b = std::fs::read(path).unwrap_or_default();
    let Some(from) = b.windows(2).position(|w| w == b"\n\n") else {
        return b;
    };
    let from = from + 2;
    let word = |i: usize| i32::from_be_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]) as usize;
    let many = 8 + 12 * (word(from) + word(from + 4));
    b[from..b.len().min(from + many)].to_vec()
}

fn hash(parts: &[&[u8]]) -> String {
    let mut h = Sha256::new();
    parts.iter().for_each(|p| h.update(p));
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

const FILES: &str = "@lh.sphere @map.mgh @lh.o";
/// A sphere so rough, and so fine, that folds are left at the end which only wider rings around them take out.
const MANY_FOLDS: f32 = 20.0;
/// The options, the sphere's roughness (mm), the mode, the hash.
const CASES: [(&str, f32, UpstreamDefects, &str); 38] = [
    (
        "-curv -threads 1",
        0.5,
        Reproduce,
        "d29683a21efa7e65a4146d76634e170c286e8d28abf18abbd2d5f2e4b36540e1",
    ),
    (
        "-a 16",
        9.0,
        Reproduce,
        "b85a41a5259b4bfeb222a2dc29e75d5d503f07db30e140385c1961a9a34865bf",
    ),
    (
        "-n 2 -a 4 -median",
        0.5,
        Reproduce,
        "9e788279453f9a0467a5a876f37e9700affd7442f480d4b2e0d84f5d5018a36a",
    ),
    (
        "-n 2 -a 4 -nonorm",
        0.5,
        Reproduce,
        "95b8c229df7aa59cfc36cd7e6e5e25a89af4f8fe121fac9d0be07fc6bd1ea734",
    ),
    (
        "-n 2 -a 4 -trinarize 0.5 -norot",
        0.5,
        Reproduce,
        "4d5df6d1bd6df74c25dec829966290a471d41fbe4c1927591c43b783da8a5577",
    ),
    (
        "-n 2 -a 4 -rotate 10 -20 30 -reverse",
        0.5,
        Reproduce,
        "4da35cb37dbec8a1d5ac14713a4b315844e647462d3833cfaf3249a232d63767",
    ),
    (
        "-n 2 -a 4 -min_degrees 1 -max_degrees 16 -nangles 4",
        0.5,
        Reproduce,
        "3e93ad0ec416bc5b6c37751dca91403815b74f11ba04288a8ebb0c4038b20eac",
    ),
    (
        "-n 2 -a 4 -parea 0.3 -nlarea 0.4 -area 0.5 -spring 0.2 -corr 2 -dist 3",
        0.5,
        Reproduce,
        "2bf283ceb00758e6f9692f1c43ecd9b97bffc338409b40c94170348a10b9f499",
    ),
    (
        "-n 1 -a 256 -inflated",
        0.5,
        Reproduce,
        "68d02d1dd41d4d8356b729e1b71f047cbc21dbc5c01c006568be6bbb965bd5ab",
    ),
    (
        "-n 2 -a 4 -nosulc -tol 0.01",
        0.5,
        Reproduce,
        "852a93bc4f1f3cd49e8a7a04860da35be1dabe5ebbf7d24bc04cea6659df87f6",
    ),
    (
        "-n 2 -a 4 -m 0.5 -dt 0.1",
        0.5,
        Reproduce,
        "032469b94ee4fd4bfda895259fc52c701a58a98f7e98bc2aa7de764f3e46e0f8",
    ),
    (
        "-n 2 -a 4 -search -nocurv",
        0.5,
        Reproduce,
        "e29773e44212507cd2dd5b5c0af81bb3362181099e67183133dd10bb785310da",
    ),
    (
        "-n 2 -a 4 -sreg smoothwm -nbrs 2",
        0.5,
        Reproduce,
        "5457a537d00980838701f77a39e88d960fc35f2f6246e039610519207687fce1",
    ),
    (
        "-n 2 -a 4 -sigma 2.05 -sigma 2 -nocurv",
        0.5,
        Reproduce,
        "141e66d4d7a1f3e6909c56ebca2283331e0ad0fc63e709fff987777299316e0b",
    ),
    (
        "-n 2 -a 4 -sigma 2.05 -sigma 2 -nocurv",
        0.5,
        Fix,
        "6de9842b8987e467c7cf0f910b5170a75dd08009f2528bf9631ea65cb7347a67",
    ),
    (
        "-n 2 -a 4 -curv1 inflated.H -remove_negative 0 -jacobian @lh.jac",
        0.5,
        Reproduce,
        "cd5f7bc86b3c6d7a17d4d38c51bca35ab96b79d814b7e544c440453b1062d1ca",
    ),
    (
        "-n 0",
        0.5,
        Reproduce,
        "374e1a6ab89697bfb830a872236b5e2eed357d2482d4f9e34d833ba44c76df84",
    ),
    (
        "-n 1 -a 4 -curv1 none",
        0.5,
        Reproduce,
        "56b979746d45aaaca208637849bafce9d5b0c161af55575f94574ec517f80349",
    ),
    (
        "-n 1 -a 4 -sreg none",
        0.5,
        Reproduce,
        "3599075d1373498af2d117f6af51901478b72dd98a73b0990c6068d13f588797",
    ),
    (
        "-n 1 -a 4 -vnum 3 2 -nsurfaces 2",
        0.5,
        Reproduce,
        "b15564312f006fde0557a97206703163801573c3776bc87e72745773bbd296aa",
    ),
    (
        "-n 1 -a 4 -1 -s 0.125 @lh.sphere @lh.sphere @lh.o",
        3.0,
        Reproduce,
        "1ac0bb26cda34430d0042ad4ee8c26606ffd584e663762acccfd5cfbb6b427e0",
    ),
    (
        "-n 2 -a 4 -lap 2 -nonmax -nocurv",
        0.5,
        Reproduce,
        "9a07ab28f89a9996f143ee9a2412a490fdc93adc2eb51e07a4c38d3496e12e4e",
    ),
    (
        "-n 2 -a 4 -keep-label @lh.keep.label -jacobian @lh.jac",
        0.5,
        Reproduce,
        "523411d2686725967828edb810ca157ee5d95b86d22bccd6fcba56897fcc4253",
    ),
    (
        "-n 1 -a 1 -multi_scale 1",
        0.5,
        Reproduce,
        "bc50c0d1215eb7554cc67af385a333cf088a88337998cb2812f24ef8b067668e",
    ),
    (
        "-n 2 -a 4 -vsmooth -corr 3 -norot",
        0.5,
        Reproduce,
        "e9c671748e44631af12b5ba7e2544b7763f720b153667a35af83985967df9548",
    ),
    (
        "-n 1 -a 1 -multi_scale 2 -norot",
        0.5,
        Fix,
        "de62b72a8f21a1fecf8e6540ed65de2c560c3ec34dc848a5b83e7cae345c0c47",
    ),
    (
        "-n 2 -a 4 -topology -nocurv",
        9.0,
        Fix,
        "48d2450a31eb2c819ae6959778569ad7bde3ce5dce8e9356749a5bcb10638890",
    ),
    (
        "-n 1 -a 1 -norot -reg @turn.lta",
        0.5,
        Reproduce,
        "4fe1bc2565d99e576dd3d9c282725a7da011f5ca0894a481b051d2476ef13d72",
    ),
    (
        "-n 1 -a 1 -norot -canon smoothwm",
        0.5,
        Reproduce,
        "39df07f0f0e4028a121e29a0e2e9b58f368013d035ec6926e13c9982e3a9463c",
    ),
    (
        "-n 1 -a 1 -dist 0 -norot -addframe 1 1 1 0.5 -addframe 3 2 0.5 0",
        0.5,
        Reproduce,
        "a73db4a66653ef9c99ecd0fa6b74773e0527dc15a4b749616645c6e91d5892c8",
    ),
    (
        "-n 1 -a 1 -dist 0 -sigma 2 -init -addframe 8 0 1 0 -nangles 2 -min_degrees 8",
        0.5,
        Reproduce,
        "62103316d0d393209c62ddcd0fdb29e9a5d02019df74f9e9a43dc4f27bef3345",
    ),
    (
        "-n 1 -a 1 -dist 0 -norot -keep-label @lh.keep.label -overlay-dir % -overlay graymid 2 -distance hippocampus_dist 0 -ocorr 2 -overlay sulc 0",
        0.5,
        Reproduce,
        "a8b3eaa087345ad11341ef901a77954f6fa3ed4f16f04b2b31a0405b784be9f6",
    ),
    (
        "-n 1 -a 1 -dist 0 -norot -addframe 3 1 1 0 -addframe 1 1 1 0",
        0.5,
        Reproduce,
        "77415db0fe10d17d2d5b46b69400e25d72aa79938806934c532dda26c4f5eb38",
    ),
    (
        "-n 1 -a 1 -norot -addframe 1 1 1 0 -addframe 2 2 1 0",
        0.5,
        Fix,
        "da269dca0ed155bd14d1bc10238762d8f3e04cb300357c054ae9e39b05317879",
    ),
    (
        "-n 1 -a 1 -norot -overlay-dir % -overlay graymid 2 -distance hippocampus_dist 0 -addframe 1 0 1 0 -overlay sulc 0",
        0.5,
        Fix,
        "f52cd2e69ac46f470e396aed534cf007954b4b2e339b3798875a1f042f9c0834",
    ),
    // (the last folds lie beside the vertices that were left out: their marks stay)
    (
        "-n 1 -a 1 -nocurv -norot -keep-label @lh.keep.label",
        MANY_FOLDS,
        Reproduce,
        "834c5e99d97f07e74494848fa1641a7ef40c22517baca4fc58761111df830d97",
    ),
    (
        "-n 2 -a 4 -lap 0.4 -norot -nocurv -keep-label @lh.keep.label",
        14.0,
        Reproduce,
        "b7d9ab5a9806a1848d6a9fc7598f5c25a1013c9a5b133b01df648229f0703bb8",
    ),
    (
        "-n 1 -a 1 -nocurv -norot -keep-label @lh.keep.label",
        MANY_FOLDS,
        Fix,
        "afd450e81580ad85e28c4d7aae2cb9c1a7cfc7840a6426abd737559c0048a83e",
    ),
];

#[test]
fn operation_by_operation() {
    let mut wrong = Vec::new();
    for (k, (words, rough, mode, expected)) in CASES.into_iter().enumerate() {
        // (a build without optimization takes minutes for all of them)
        if cfg!(debug_assertions) && ![2, 14, 22, 35].contains(&k) {
            continue;
        }
        let fine = if rough == MANY_FOLDS { 7 } else { 5 };
        let (dir, _) = folder(fine, rough, 32);
        let mut hashes = Vec::new();
        for threads in if cfg!(debug_assertions) { 3..4 } else { 1..3 } {
            let line = format!("{words} {FILES}");
            let (status, out, err) = register(dir.path(), &line, mode, threads, true);
            let made = ["lh.o", "lh.jac"].map(|f| numbers(&dir.path().join(f)));
            let said = format!("{status}\n{out}\n{err}\n");
            hashes.push(hash(&[said.as_bytes(), &made[0], &made[1]]));
            if threads == 1
                && let Some(dump) = std::env::var_os("FS_SURFACES_REGISTER_DUMP")
            {
                let to = Path::new(&dump).join(format!("{k:02}"));
                std::fs::create_dir_all(&to).expect("the case's folder");
                for f in std::fs::read_dir(dir.path()).expect("the files") {
                    let f = f.expect("a file");
                    std::fs::copy(f.path(), to.join(f.file_name())).expect("a copy");
                }
                let mode = if mode == Fix { "fix" } else { "reproduce" };
                let said =
                    format!("{words}\n=====\n{mode}\n=====\n{status}\n=====\n{out}\n=====\n{err}");
                std::fs::write(to.join("said"), said).expect("what was said");
            }
            for f in ["lh.o", "lh.jac"] {
                let _ = std::fs::remove_file(dir.path().join(f));
            }
        }
        assert!(
            hashes.iter().all(|h| *h == hashes[0]),
            "{words}: one thread and two"
        );
        if hashes[0] != expected {
            wrong.push(format!("{k}: {}", hashes[0]));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// Both streams in one log, standard output held back until it is flushed, as the C library does with a pipe.
#[derive(Clone, Default)]
struct Log {
    log: Text,
    waits: Text,
}

struct Out(Log);
struct Err(Log);

impl Write for Out {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        self.0.waits.write(b)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        let held = std::mem::take(&mut *self.0.waits.0.lock().expect("what waits"));
        self.0.log.write_all(&held)
    }
}

impl Write for Err {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        self.0.log.write(b)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// The lines of both streams in the order a log of FreeSurfer's has them (`one_log.py` compares them), whatever a team's size.
#[test]
fn one_log() {
    let (dir, _) = folder(5, 9.0, 32);
    let log = Log::default();
    let mut env = Environment::new();
    env.set(b"SURFER_SIDEDOOR", b"1");
    let at = |name: &str| dir.path().join(name).display().to_string().into_bytes();
    let words = "-n 1 -a 1 -threads 1"
        .split(' ')
        .map(|w| w.as_bytes().to_vec());
    let files = ["lh.sphere", "map.mgh", "lh.o"].map(at);
    let args: Vec<_> = words.chain(files).collect();
    let (out, err) = (Box::new(Out(log.clone())), Box::new(Err(log.clone())));
    let status = larmorx_fs_surfaces::run("mris_register", &args, env, Reproduce, out, err);
    assert_eq!(status, Some(0));
    let text = String::from_utf8_lossy(&log.log.0.lock().expect("the log")).into_owned();
    let kinds = [
        ("reading surface", 's'),
        ("reading template", 't'),
        ("reading MRISP", 'm'),
        ("MRISregister() --", 'R'),
        ("randomSeed", 'e'),
        ("tol=", 'l'),
        ("--------------------", '-'),
        ("1 Reading", '1'),
        ("2 Reading", '2'),
        ("curvature mean", 'c'),
        ("warning: Sphere", 'w'),
        ("Starting new", 'S'),
        ("MRISregister() return", 'r'),
        ("writing registered", 'o'),
        ("-01: ", '0'),
        ("FSRUNTIME@", 'f'),
    ];
    let of = |l: &str| kinds.iter().find(|(k, _)| l.trim_start().starts_with(k));
    let order: String = text.lines().filter_map(of).map(|&(_, c)| c).collect();
    assert_eq!(
        order,
        "stmRlel-1cwwcwwcwSwwcwwcwwwcwwcwwwcwwcwl2cwwcwwcwwwcwwcwwwcwwcwwwcwwcwro0f"
    );
}

/// The faces turned over on a sphere.
fn turned_over(numbers: &[u8], faces: &[[u32; 3]]) -> usize {
    let at = |v: u32| -> [f64; 3] {
        std::array::from_fn(|k| {
            let i = 8 + 12 * v as usize + 4 * k;
            let b = [numbers[i], numbers[i + 1], numbers[i + 2], numbers[i + 3]];
            f64::from(f32::from_be_bytes(b))
        })
    };
    let turned = |f: &&[u32; 3]| {
        let [a, b, c] = f.map(at);
        let n = [
            b[1] * c[2] - b[2] * c[1],
            b[2] * c[0] - b[0] * c[2],
            b[0] * c[1] - b[1] * c[0],
        ];
        a[0] * n[0] + a[1] * n[1] + a[2] * n[2] < 0.0
    };
    faces.iter().filter(turned).count()
}

const OWN: [(&str, f32, &str); 3] = [
    (
        "-curv -n 4 -threads",
        0.3,
        "773b3bd8114e2999c329193863cf3ac572aabeeabe9f7888eb8aaaace9ef99bf",
    ),
    (
        "-curv -n 4 -threads",
        3.0,
        "d0b0fe51cb71f6fc302152ec5308c14172fc7b35cacaeb463d7dcca226fedd74",
    ),
    (
        "-nocurv -a 64 -n 3 -norot -threads",
        0.3,
        "cf198be35dae83fc4593dd89d0d73793237d74fab286dd6e3c7fcef08380f119",
    ),
];

#[test]
fn its_own_way() {
    let mut wrong = Vec::new();
    // (a build without optimization makes a map's blur in seconds: the shortest call alone, in two widths)
    let slow = cfg!(debug_assertions);
    for (words, rough, expected) in OWN.into_iter().skip(if slow { 2 } else { 0 }) {
        let (dir, faces) = folder(16, rough, 256);
        let widest = wide::width();
        let mut all = Vec::new();
        let widths = wide::widths().map(|w| (1, w));
        let widths = widths.take(if slow { 1 } else { usize::MAX });
        for (threads, width) in [(3, widest)].into_iter().chain(widths) {
            wide::limit(width);
            let line = format!("{words} {threads} {FILES}");
            let (status, out, err) = register(dir.path(), &line, Fix, 1, false);
            assert_eq!(status, 0, "{out}{err}");
            all.push(numbers(&dir.path().join("lh.o")));
        }
        wide::limit(widest);
        assert!(all.iter().all(|a| *a == all[0]), "{words} {rough}");
        assert_eq!(turned_over(&all[0], &faces), 0, "{words} {rough}");
        let h = hash(&[&all[0]]);
        if h != expected {
            wrong.push(format!("{words} {rough}: {h}"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// With `reproduce` recon-all's call goes operation by operation, whether it tells its energies or not; by default it gives another sphere,
/// which lies near that one.
#[test]
fn reproduce_is_exact() {
    let (dir, _) = folder(8, 0.3, 256);
    let slow = cfg!(debug_assertions);
    let run = |mode, told| {
        // (the first rotation may end in another low point)
        let line = format!(
            "-norot -n 3 {} {FILES}",
            if slow { "-nocurv" } else { "-curv" }
        );
        let (status, out, _) = register(dir.path(), &line, mode, 2, told);
        assert_eq!(status, 0, "{out}");
        numbers(&dir.path().join("lh.o"))
    };
    let (exact, told, own) = (run(Reproduce, false), run(Reproduce, true), run(Fix, false));
    assert!(exact == told, "the energies told change the sphere");
    assert!(exact != own, "the engine gives the exact sphere");
    let float = |b: &[u8], i: usize| f32::from_be_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]);
    let vertices = i32::from_be_bytes([exact[0], exact[1], exact[2], exact[3]]) as usize;
    let far = (0..3 * vertices)
        .map(|i| (float(&exact, 8 + 4 * i) - float(&own, 8 + 4 * i)).abs())
        .fold(0f32, f32::max);
    assert!(far < 5.0, "{far} mm");
}

/// What cannot be done, and how the program ends.
#[test]
fn ends() {
    let (dir, _) = folder(4, 0.3, 32);
    let run = |words: &str, mode| register(dir.path(), words, mode, 1, false);
    assert_eq!((run("-a", Fix).0, run("-a", Reproduce).0), (1, 139));
    assert!(
        run("-a", Fix)
            .2
            .starts_with("mris_register: option -a needs a value")
    );
    assert_eq!(
        run("-zzz @lh.sphere @map.mgh @lh.o", Fix).2,
        "unknown option -zzz\n"
    );
    assert_eq!(run("-tol x @lh.sphere @map.mgh @lh.o", Fix).0, 252);
    assert_eq!(run("@none @map.mgh @lh.o", Fix).0, 255);
    assert_eq!(run("@lh.sphere @none.tif @lh.o", Fix).0, 255);
    assert_eq!(run("@lh.sphere @map.mgh", Fix).0, 1);
    // a template that is no map
    let odd = "@lh.sphere @lh.sulc @lh.o";
    assert_eq!((run(odd, Fix).0, run(odd, Reproduce).0), (251, 139));
    // fewer frames than the features need: an error in both modes, whatever stays in FreeSurfer's memory
    let mut short = std::fs::read(dir.path().join("map.mgh")).expect("the map");
    // (two features' six slices of the nine)
    short[12..16].copy_from_slice(&6i32.to_be_bytes());
    short.truncate(284 + 6 * 32 * 64 * 4);
    std::fs::write(dir.path().join("short.mgh"), short).expect("written");
    for mode in [Fix, Reproduce] {
        let (status, _, said) = run("-n 1 -a 1 @lh.sphere @short.mgh @lh.o", mode);
        assert_eq!(status, 251);
        assert!(
            said.contains("6 frames of the 8 this registration reads"),
            "{said}"
        );
        assert_eq!(
            run("-n 1 -a 1 -nocurv -norot @lh.sphere @short.mgh @lh.o", mode).0,
            0
        );
    }
    // the depth, or the start, cannot be read
    for words in ["-curv1 none", "-sreg none"] {
        let line = format!("{words} {FILES}");
        assert_eq!(
            (run(&line, Fix).0, run(&line, Reproduce).0),
            (1, 0),
            "{words}"
        );
    }
    // several fields: a number nobody knows, one twice, a place the map does not have, an overlay that is not there, too few frames, a
    // transform that is not there
    let one = "-n 1 -a 1 -dist 0 -norot";
    for (words, expected) in [
        ("-addframe 99 0 1 0", (255, 255)),
        ("-addframe 1 0 1 0 -addframe 1 1 1 0", (1, 1)),
        ("-addframe 1 9 1 0", (252, 139)),
        ("-addframe 2 0 1 0", (0, 139)),
        (
            "-overlay none 1 -overlay none 2 -overlay none 3",
            (252, 252),
        ),
        ("-overlay none 1", (252, 252)),
        ("-reg @none.lta", (1, 1)),
    ] {
        let line = format!("{one} {words} {FILES}");
        assert_eq!(
            (run(&line, Fix).0, run(&line, Reproduce).0),
            expected,
            "{words}"
        );
    }
    assert!(
        run("-vector", Fix)
            .2
            .contains("field 13 is 'inflatventricle_dist'")
    );
}
