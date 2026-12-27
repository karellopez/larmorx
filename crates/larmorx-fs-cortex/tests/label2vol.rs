// SPDX-License-Identifier: Apache-2.0
//! `mri_label2vol` on a subject made with whole numbers: the hashes of what FreeSurfer's program writes too (each compared on Linux x64 by
//! `validation/investigations/freesurfer-cleanroom-cortex/golden.py`), every number of threads and every vector width, the messages, and
//! the defects' two ways. Every name is absolute (on Windows with its drive).

use std::collections::BTreeMap;
use std::io::Write;
use std::path::Path;

mod made;

use larmorx_core::defects::UpstreamDefects::{self, Fix, Reproduce};
use larmorx_core::wide::{self, Width};
use larmorx_fs_core::Environment;
use sha2::{Digest, Sha256};

use made::{Stream, made};

struct Run {
    status: i32,
    out: String,
    err: String,
    files: BTreeMap<String, Vec<u8>>,
}

fn big(v: &[i32]) -> Vec<u8> {
    v.iter().flat_map(|v| v.to_be_bytes()).collect()
}

/// A volume of whole numbers with an anatomical volume's axes.
fn grid(n: [i32; 3], size: f32, centre: [f32; 3], v: &[i32]) -> Vec<u8> {
    let mut b = big(&[
        1,
        n[0],
        n[1],
        n[2],
        v.len() as i32 / (n[0] * n[1] * n[2]),
        1,
        0,
    ]);
    b.extend(1i16.to_be_bytes());
    let axes = [-1.0, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 1.0, 0.0];
    let numbers = [size; 3].into_iter().chain(axes).chain(centre);
    b.extend(numbers.flat_map(f32::to_be_bytes));
    b.resize(284, 0);
    b.extend(big(v));
    b.extend([0u8; 20]);
    b
}

/// The kinds of tissue a made head has, by its distance from the middle of either side (as the octahedra of the surfaces lie).
fn head(n: i32, size: i32, parts: [i32; 6]) -> Vec<i32> {
    let mut v = Vec::new();
    for k in 0..n {
        for j in 0..n {
            for i in 0..n {
                // (twice the places in mm; rows go down, slices forward)
                let at = [n - 2 * i, 2 * k - n, n - 2 * j].map(|c| c * size);
                let far = [-18, 18].map(|x: i32| (at[0] - 2 * x).abs() + at[1].abs() + at[2].abs());
                let right = usize::from(far[1] < far[0]);
                v.push(match far[0].min(far[1]) {
                    ..=8 => parts[4 + right],
                    9..=28 => parts[right],
                    29..=40 => parts[2 + right],
                    _ => 0,
                });
            }
        }
    }
    v
}

/// The made subject `s` and beside it: labels of vertices, of places and in the scanner's coordinates, a parcellation with a region that
/// no vertex has, segmentations with a colour table's labels and without, the ribbon, defects, a folder like FreeSurfer's.
fn more(at: &Path) {
    made(at);
    let write = |n: &str, b: &[u8]| {
        let to = at.join(n);
        std::fs::create_dir_all(to.parent().expect("a folder")).expect("made");
        std::fs::write(to, b).expect("written");
    };
    let white = std::fs::read(at.join("s/surf/lh.white")).expect("a surface");
    let title = white
        .windows(2)
        .position(|w| w == b"\n\n")
        .expect("a title")
        + 2;
    let n = i32::from_be_bytes(*white[title..].first_chunk().expect("a count")) as usize;
    let place = |v: usize| -> [f32; 3] {
        std::array::from_fn(|k| {
            let b = &white[title + 8 + 12 * v + 4 * k..];
            f32::from_be_bytes(*b.first_chunk().expect("a place"))
        })
    };
    let label = |space: &str, rows: &[(i32, [f32; 3], String)]| {
        let mut t = format!(
            "#!ascii label  , from subject s vox2ras={space}\n{}\n",
            rows.len()
        );
        for (v, [x, y, z], s) in rows {
            t += &format!("{v} {x} {y} {z} {s}\n");
        }
        t.into_bytes()
    };
    let up: Vec<_> = (0..n)
        .filter(|&v| place(v)[2] > 2.0)
        .map(|v| (v as i32, place(v), format!("{}", v as f32 / 64.0 - 3.0)))
        .collect();
    write("up.label", &label("TkReg", &up));
    let odd = ["nan", "inf", "-inf", "-0"];
    let front: Vec<_> = (0..n)
        .filter(|&v| place(v)[1] > 1.0)
        .enumerate()
        .map(|(k, v)| {
            let s = odd.get(k).map_or(format!("{}", k % 7), |s| (*s).into());
            (v as i32, place(v), s)
        })
        .collect();
    write("front.label", &label("TkReg", &front));
    let moved = |[x, y, z]: [f32; 3]| [x + 1.0, y - 2.0, z + 3.0];
    let scanner: Vec<_> = up
        .iter()
        .map(|(v, x, s)| (*v, moved(*x), s.clone()))
        .collect();
    write("scanner.label", &label("scanner", &scanner));
    let mut state = 5u32;
    let mut next = |m: u32| {
        state = state.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        (state >> 16) % m
    };
    let any: Vec<_> = (0..700)
        .map(|k| {
            let x = [0; 3].map(|_| next(321) as f32 / 8.0 - 20.0);
            (-1, x, format!("{}", k % 5))
        })
        .collect();
    write("places.label", &label("TkReg", &any));
    let few = [
        (3, [0.0; 3], "1".to_owned()),
        (n as i32, [1.0; 3], "1".into()),
    ];
    write("over.label", &label("TkReg", &few));
    // the regions 1 and 3 of four
    let mut b = big(&[n as i32]);
    let colour = |k: i32| k * 20 + (9 << 8) + ((200 - k) << 16);
    for v in 0..n {
        let k = if place(v)[2] > 0.0 { 1 } else { 3 };
        b.extend(big(&[v as i32, colour(k)]));
    }
    b.extend(big(&[1, -2, 4, 5]));
    b.extend(b"made\0");
    b.extend(big(&[4]));
    for k in 0..4 {
        b.extend(big(&[k, 2]));
        b.extend([b'a' + k as u8, 0]);
        b.extend(big(&[k * 20, 9, 200 - k, 0]));
    }
    write("s/label/lh.gaps.annot", &b);
    let centre = [1.0, -2.0, 3.0];
    let seg = head(22, 3, [2, 41, 3, 42, 4, 77]);
    write("seg.mgh", &grid([22; 3], 3.0, centre, &seg));
    write(
        "other.mgh",
        &grid([22; 3], 3.0, centre, &head(22, 3, [2, 41, 5, 42, -4, 7])),
    );
    write("fine.mgh", &grid([22; 3], 0.4, centre, &seg));
    let both: Vec<i32> = seg.iter().chain(&seg).copied().collect();
    write("two.mgh", &grid([22; 3], 3.0, centre, &both));
    write("coarse.mgh", &grid([6; 3], 11.0, centre, &[0; 6 * 6 * 6]));
    let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
    let ribbon = head(32, 2, [2, 41, 3, 42, 2, 41]);
    gz.write_all(&grid([32; 3], 2.0, centre, &ribbon))
        .expect("compressed");
    write("s/mri/ribbon.mgz", &gz.finish().expect("compressed"));
    let numbers: Vec<i32> = (0..n)
        .map(|v| if v % 97 < 9 { (v / 97 % 4) as i32 } else { 0 })
        .collect();
    write("d.mgh", &grid([n as i32, 1, 1], 1.0, [0.0; 3], &numbers));
    write(
        "short.mgh",
        &grid([n as i32 - 1, 1, 1], 1.0, [0.0; 3], &numbers[1..]),
    );
    let mut table = String::new();
    for (k, name) in [
        (0, "Unknown"),
        (2, "Left-Cerebral-White-Matter"),
        (3, "Left-Cerebral-Cortex"),
        (4, "Left-Lateral-Ventricle"),
        (5, "Left-Inf-Lat-Vent"),
        (7, "Left-Cerebellum-White-Matter"),
        (41, "Right-Cerebral-White-Matter"),
        (42, "Right-Cerebral-Cortex"),
        (77, "WM-hypointensities"),
    ] {
        table += &format!("{k} {name} {} {} {} 0\n", 3 * k, 255 - k, k);
    }
    write("FreeSurferColorLUT.txt", table.as_bytes());
}

/// A file without the command line it records: its time, its user, its machine.
fn undated(mut b: Vec<u8>) -> Vec<u8> {
    let mark = b"ProgramName: ";
    while let Some(at) = b.windows(mark.len()).position(|w| w == mark) {
        let end = b[at..]
            .iter()
            .position(|&c| c == 0)
            .map_or(b.len(), |k| at + k + 1);
        // (the tag's number and length stand before it)
        b.drain(at - 12..end);
    }
    b
}

/// A call in a folder of its own, `@` the folder.
fn call(words: &str, mode: UpstreamDefects, threads: usize) -> Run {
    let dir = tempfile::tempdir().expect("a folder");
    let at = dir.path();
    more(at);
    std::fs::create_dir(at.join("o")).expect("a folder");
    let name = at.to_str().expect("a plain name").replace('\\', "/");
    let words: Vec<Vec<u8>> = words
        .split_whitespace()
        .map(|w| w.replace('@', &name).into_bytes())
        .collect();
    let env = Environment::from_pairs([
        ("OMP_NUM_THREADS", threads.to_string().as_str()),
        ("SUBJECTS_DIR", &name),
        ("FREESURFER_HOME", &name),
        ("FREESURFER_SEED", "7"),
    ]);
    let (o, e) = (Stream::default(), Stream::default());
    let (out, err) = (Box::new(o.clone()), Box::new(e.clone()));
    let status = larmorx_fs_cortex::run("mri_label2vol", &words, env, mode, out, err);
    let of = |s: &Stream| {
        let b = s.0.lock().expect("the text");
        let text = String::from_utf8_lossy(&b).replace(&name, "@");
        let steady = |l: &&str| !l.starts_with("larmorx: ") && !l.contains("done t = ");
        let lines = text.split_inclusive('\n').filter(steady);
        // (FreeSurfer's lines were taken on one thread)
        lines
            .map(|l| l.replace(&format!("nthreads={threads},"), "nthreads=1,"))
            .collect::<String>()
    };
    let files = std::fs::read_dir(at.join("o"))
        .expect("the folder")
        .map(|f| {
            let f = f.expect("a file");
            let b = std::fs::read(f.path()).expect("read");
            (f.file_name().to_string_lossy().into_owned(), undated(b))
        });
    Run {
        status: status.expect("the program"),
        out: of(&o),
        err: of(&e),
        files: files.collect(),
    }
}

fn hash(r: &Run) -> String {
    let mut h = Sha256::new();
    h.update(r.status.to_le_bytes());
    h.update(&r.out);
    h.update(&r.err);
    for (name, b) in &r.files {
        h.update(name);
        h.update(b);
    }
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

const T: &str = "--temp @/mov.mgh --o @/o/a.mgh";
const S: &str = "--subject s --hemi lh";
const EVERY: &str = "--hits @/o/h.mgh --label-stat @/o/s.mgh";
const SEG: &str = "--seg @/seg.mgh --temp @/mov.mgh --o @/o/a.mgh --regheader @/seg.mgh";
const FILL: &str = "--fill-ribbon --identity --o @/o/a.mgh";

/// The calls and the hashes of FreeSurfer's answers.
fn cases() -> Vec<(String, &'static str)> {
    vec![
        (format!("--label @/up.label --label @/front.label {T} --identity {EVERY}"), "e1878e990b4c1fd42dd99ce214e7eb481fa784a9a56cb7a5354b04c3df6fc515"),
        (format!("--label @/places.label --label @/up.label {T} --reg @/start.dat {EVERY} --fillthresh 0.05 --labvoxvol 0.7 --offset 10"), "43bc01a65f06a6add1a072dc0852f0d3e0bd07de7fb2430ddefb0409dfb427b2"),
        (format!("--label @/front.label {T} --identity --stat-thresh 2 {EVERY}"), "3957d3cf57553680a037417ed748b981edbb84972be2f75f172c47218dde174a"),
        (format!("--label @/scanner.label --tkr-template @/s/mri/orig.mgh {T} --regheader @/s/mri/orig.mgh"), "a032149f9d592feedcd399590270634e0d82c5b4d944bb988e7ade2ed391304b"),
        (format!("--label @/up.label --label @/front.label {T} --regheader @/s/mri/orig.mgh {S} --proj frac 0 1 0.1 --fillthresh 0.2 {EVERY}"), "c795ab117c4948445504df6e99e3a80bca24ffa658e883a209d48f64b31f508b"),
        (format!("--label @/up.label {T} --identity --invertmtx --native-vox2ras {S} --proj abs -1 2 0.75 --pvf @/o/p.mgh"), "44af4e87c29c1e141f0f6a67717c3a4c4bd222e7132d4f233dd5c0051db2cf62"),
        (format!("--annot @/s/label/lh.aparc.annot {T} --reg @/start.dat {S} --proj frac 0 1 0.25 --hits @/o/h.mgh"), "3e8155a099b15fe2b78cc6d0149412249291c3b1893d7cb58a5a0d46ef5fa60f"),
        (format!("--annot @/s/label/lh.gaps.annot --temp @/s/mri/orig.mgh --identity --o @/o/a.mgh {S} --offset 1000"), "c83208e133db090b31cf119ddcd418153e48972e1e8ee24121fa39a4f89a3b28"),
        (format!("{SEG} --hits @/o/h.mgh --pvf @/o/p.mgh"), "638e330edf55c34bdf5e5a06541b7a4ceb1dfa87aac775a9b2ad7ac75feb8651"),
        (format!("{SEG} --fillthresh 0.6 --upsample 2"), "d055b163184a436d1469b4b69b78733691bafe5826e8a1143ef422290414a9df"),
        (format!("{SEG} --ttype"), "ccf0657ee4bf90d3d6c42461c8879eeffc5ee2c26096de3606c8c9936675858a"),
        ("--seg @/seg.mgh --temp @/fine.mgh --o @/o/a.mgh --regheader @/seg.mgh --hits @/o/h.mgh".into(), "75ad9f33a03784ef0a2837ba3782cfd715182e4ca978cd3e3013f6a56351901d"),
        ("--seg @/two.mgh --temp @/mov.mgh --o @/o/a.mgh --reg @/start.dat --invertmtx".into(), "c4fef75bdce25449787ff8fcbdf6443750810e5af019c55612520823aca5b280"),
        (format!("--new-aseg2vol {SEG} --resmm 1"), "bc725b418c9bf6ba6e38eaa7ef46d7609552d3f947513aaf7f232403768cf737"),
        (format!("--new-aseg2vol {SEG} --resmm 0.9 --ttype"), "23fcd0267fc7abcf0ecd51146fe7fb97a9663f10b2190587ba238491b90bcb3f"),
        (format!("--new-aseg2vol {SEG} --resmm -2 --ttype+head"), "91c2e1c40a4287d10a61cc2bd7472af1ffeb485bfda2311864585937a101b143"),
        ("--new-aseg2vol --seg @/fine.mgh --temp @/seg.mgh --o @/o/a.mgh --identity".into(), "05872d65c4ede5b7a18f02207201ffac65fb9eb01cc89a23e8e0815c761adee5"),
        (format!("--label @/up.label --label @/front.label {FILL} {S} --label-stat @/o/s.mgh"), "0a4484797a1f3e9399ce94bd26bd2e91fbc95ac16afd9a45033046315f5083ad"),
        (format!("--annot @/s/label/lh.aparc.annot {FILL} {S}"), "a55d20c0ad9e11219caf588a8762f0d0f21031083a8362c6fafc5c0bf7b67cc0"),
        ("--defects @/s/surf/lh.white @/d.mgh @/s/mri/orig.mgh 1000 0 @/o/a.mgh".into(), "45c55cb1dd8bc9b2c44506c9399974704905523f6b8ea5d17e8970fce8621b90"),
        ("--defects @/s/surf/lh.white @/d.mgh @/two.mgh 60 1 @/o/a.mgh @/up.label".into(), "cba99b65c09d99cf4cb936c09cba6e1863408eca69bf8b1956e53eb42e860a64"),
    ]
}

#[test]
fn golden() {
    let record = std::env::var_os("FS_CORTEX_GOLDEN_RECORD").is_some();
    let mut wrong = Vec::new();
    for (k, (words, expected)) in cases().iter().enumerate() {
        let r = call(words, Reproduce, 2);
        let h = hash(&r);
        if let Some(dump) = std::env::var_os("FS_CORTEX_GOLDEN_DUMP") {
            let to = Path::new(&dump).join(format!("l{k:02}"));
            std::fs::create_dir_all(to.join("mine")).expect("a folder");
            more(&to);
            for (name, b) in &r.files {
                std::fs::write(to.join("mine").join(name), b).expect("written");
            }
            let said = format!(
                "{words}\n=====\n{}\n=====\n{}\n=====\n{}",
                r.status, r.out, r.err
            );
            std::fs::write(to.join("said"), said).expect("written");
            std::fs::write(to.join("program"), "mri_label2vol").expect("written");
        }
        if record {
            println!("GOLDEN {h}");
        } else if h != *expected {
            wrong.push(format!("{k}: {h}\n{}{}", r.out, r.err));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// One answer for every number of threads and every vector width.
#[test]
fn one_answer() {
    for (words, _) in &cases() {
        let one = call(words, Fix, 1);
        assert_eq!(one.status, 0, "{}{}", one.out, one.err);
        let same = |r: &Run| r.out == one.out && r.files == one.files;
        for threads in [3, 8] {
            assert!(
                same(&call(words, Fix, threads)),
                "{words}: {threads} threads"
            );
        }
        for width in [Width::Ordinary, Width::Avx2] {
            wide::limit(width);
            let r = call(words, Fix, 1);
            wide::limit(Width::Avx512);
            assert!(same(&r), "{words}: {width:?}");
        }
    }
}

/// Each call's end by default beside FreeSurfer's.
#[test]
fn corrected() {
    let up = "--label @/up.label";
    for (words, fix, reproduce) in [
        (format!("{up} {T} --identity --pvf @/o/p.mgh"), 0, 1),
        (format!("{up} {T} --identity {S} --proj none 0 1 1"), 1, 0),
        (format!("{up} {T} --identity {S} --proj abs 0 inf 1"), 1, 1),
        (
            format!("{up} {T} --identity {S} --proj abs 0 1 1e-300"),
            1,
            1,
        ),
        (
            format!("--label @/over.label {T} --identity {S} --proj abs 0 1 1"),
            1,
            0,
        ),
        (format!("--label @/over.label {FILL} {S}"), 1, 0),
        (format!("{up} {T} --identity --offset 2147483647"), 1, 0),
        (format!("--seg @/seg.mgh {FILL} {S}"), 1, 139),
        (
            format!("--label @/scanner.label --tkr-template @/s/mri/orig.mgh {FILL} {S}"),
            0,
            139,
        ),
        (
            format!("--annot @/s/label/lh.gaps.annot {FILL} {S}"),
            0,
            139,
        ),
        (format!("{up} {FILL} {S} --sd @/none"), 1, 1),
        (format!("--new-aseg2vol {SEG} --resmm 1e-300"), 1, 0),
        (format!("--new-aseg2vol {SEG} --resmm -inf"), 1, 0),
        (format!("--new-aseg2vol {SEG} --resmm -0.4"), 0, 0),
        (
            "--new-aseg2vol --seg @/other.mgh --temp @/coarse.mgh --o @/o/a.mgh --identity --resmm 2 --ttype".into(),
            1,
            139,
        ),
        (
            format!("--new-aseg2vol --seg @/other.mgh {T} --identity --resmm 2"),
            0,
            0,
        ),
        (
            "--defects @/s/surf/lh.white @/d.mgh @/seg.mgh -1 0 @/o/a.mgh".into(),
            1,
            139,
        ),
        (
            "--defects @/s/surf/lh.white @/d.mgh @/seg.mgh 2147483647 0 @/o/a.mgh".into(),
            1,
            139,
        ),
        (
            "--defects @/s/surf/lh.white @/d.mgh @/seg.mgh x 0 @/o/a.mgh".into(),
            1,
            0,
        ),
        (
            "--defects @/s/surf/lh.white @/d.mgh @/seg.mgh 1 0 @/o/a.mgh @/over.label".into(),
            1,
            139,
        ),
        (
            "--defects @/s/surf/lh.white @/d.mgh @/seg.mgh 1 0 @/o/a.mgh --bogus".into(),
            0,
            1,
        ),
        (
            "--defects @/s/surf/lh.white @/short.mgh @/seg.mgh 1 0 @/o/a.mgh".into(),
            1,
            1,
        ),
    ] {
        let both = [Fix, Reproduce].map(|m| call(&words, m, 1));
        let ends = [both[0].status, both[1].status];
        assert_eq!(
            ends,
            [fix, reproduce],
            "{words}: {}{}",
            both[0].out,
            both[0].err
        );
    }
    // 33,000 points in one voxel: FreeSurfer's count turns below 0
    let many = format!("--label @/up.label {T} --identity {S} --proj abs 0 0.0033 1e-7");
    let [stopped, wrapped] = [Fix, Reproduce].map(|m| call(&many, m, 4).files);
    assert_ne!(stopped, wrapped);
}

#[test]
fn messages() {
    for (words, status, said) in [
        ("", 1, "USAGE: mri_label2vol\n"),
        ("--version", 0, "mri_label2vol freesurfer 8.2.0\n"),
        ("--foo", 255, "ERROR: Option --foo unknown\n"),
        ("-seg x", 255, "       Did you really mean --seg ?\n"),
        (
            "--proj abs 1",
            255,
            "ERROR: --proj flag needs 4 arguments\n",
        ),
        ("--defects 1", 255, "usage: --defects surf"),
        (
            "--proj x 0 1 1",
            1,
            "ERROR: projtype = x, must be abs or frac\n",
        ),
        (
            "--proj abs 2 1 1",
            1,
            "ERROR: projection start must be <= stop\n",
        ),
        ("--hemi both", 1, "ERROR: hemi = both, must be lh or rh\n"),
        ("--regheader", 1, "are going to use a --seg."),
        ("--o a", 1, "ERROR: you must spec at least one label"),
        ("--label a", 1, "ERROR: no output specified\n"),
        (
            "--label a --o b",
            1,
            "ERROR: you must specify a registration method:\n",
        ),
        (
            "--label a --o b --identity",
            1,
            "ERROR: must specify template volume",
        ),
        (
            "--label a --annot c --o b",
            1,
            "a label AND an annot file\n",
        ),
        (
            "--annot c --o b",
            1,
            "ERROR: subject needed in order to load surface.\n",
        ),
        (
            "--label @/none.label --temp @/mov.mgh --identity --o @/o/a.mgh",
            1,
            "ERROR reading @/none.label\n",
        ),
        (
            "--label @/scanner.label --temp @/mov.mgh --identity --o @/o/a.mgh",
            1,
            "ERROR: label is not in tkreg coords",
        ),
        (
            "--label @/places.label --temp @/mov.mgh --identity --o @/o/a.mgh --proj abs 0 1 1 --subject s --hemi lh",
            1,
            "@/places.label is not a surface label.\n",
        ),
        (
            "--debug --label @/over.label --temp @/mov.mgh --identity --o @/o/a.mgh",
            0,
            "7 --label\n",
        ),
        (
            "--debug --label @/over.label --temp @/mov.mgh --identity --o @/o/a.mgh",
            0,
            "  nthpoint = 1\n   1 1 1 ",
        ),
    ] {
        let r = call(words, Fix, 1);
        assert_eq!(r.status, status, "{words}: {}{}", r.out, r.err);
        assert!(
            r.out.contains(said) || r.err.contains(said),
            "{words}: {}{}",
            r.out,
            r.err
        );
    }
}
