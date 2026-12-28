// SPDX-License-Identifier: Apache-2.0
//! `mri_surf2surf` on subjects made with whole numbers: the hashes of what FreeSurfer's program writes too (each compared on Linux x64 by
//! `validation/investigations/freesurfer-cleanroom-cortex/golden.py`), every number of threads and every vector width, the messages, and
//! the defects' two ways. Every name is absolute (on Windows with its drive).

use std::collections::BTreeMap;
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

/// The frames of the values: past sixteen, so that both of the averages' loops run.
const FRAMES: usize = 18;

fn big(v: &[i32]) -> Vec<u8> {
    v.iter().flat_map(|v| v.to_be_bytes()).collect()
}

/// A volume of a voxel a vertex, frame after frame.
fn row(n: usize, values: &[f32]) -> Vec<u8> {
    let frames = values.len() / n;
    let mut b = big(&[1, n as i32, 1, 1, frames as i32, 3, 0]);
    b.extend(1i16.to_be_bytes());
    let axes = [
        1.0f32, 1.0, 1.0, -1.0, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 1.0, 0.0,
    ];
    b.extend(axes.iter().flat_map(|v| v.to_be_bytes()));
    b.resize(284, 0);
    b.extend(values.iter().flat_map(|v| v.to_be_bytes()));
    b.extend([0u8; 20]);
    b
}

/// Where a surface file's counts begin, and its vertices.
fn vertices(b: &[u8]) -> (usize, usize) {
    let title = b.windows(2).position(|w| w == b"\n\n").expect("a title");
    let n = i32::from_be_bytes(*b[title + 2..].first_chunk().expect("a count"));
    (title + 2, n as usize)
}

/// A surface with every place taken through `f`.
fn moved(b: &[u8], f: impl Fn([f32; 3]) -> [f32; 3]) -> Vec<u8> {
    let mut b = b.to_vec();
    let (at, n) = vertices(&b);
    for v in 0..n {
        let to = &mut b[at + 8 + 12 * v..][..12];
        let numbers = to.as_chunks_mut::<4>().0;
        let place = [0, 1, 2].map(|k| f32::from_be_bytes(numbers[k]));
        for (to, x) in numbers.iter_mut().zip(f(place)) {
            *to = x.to_be_bytes();
        }
    }
    b
}

/// The made subject `s` and beside it: spheres of its two sides around the middle, a subject `t` with fewer vertices' places changed, values
/// (whole ones, some that are no numbers, a paint file, a selective average), a patch, registrations, an icosahedron.
fn more(at: &Path) {
    made(at);
    let read = |n: &str| std::fs::read(at.join(n)).expect("a file");
    let write = |n: &str, b: &[u8]| {
        let to = at.join(n);
        std::fs::create_dir_all(to.parent().expect("a folder")).expect("made");
        std::fs::write(to, b).expect("written");
    };
    let (left, right) = (read("s/surf/lh.white"), read("s/surf/rh.white"));
    write(
        "s/surf/lh.sphere.reg",
        &moved(&left, |[x, y, z]| [4.0 * (x + 18.0), 4.0 * y, 4.0 * z]),
    );
    write("s/surf/lh.orig", &left);
    write(
        "t/surf/lh.sphere.reg",
        &moved(&right, |[x, y, z]| {
            [4.0 * (x - 18.0) + 2.0, 4.0 * z, -4.0 * y]
        }),
    );
    write("t/surf/lh.white", &right);
    write("t/surf/lh.orig", &right);
    write("t/label/lh.cortex.label", &read("s/label/rh.cortex.label"));
    let n = vertices(&left).1;
    let mut state = 9u32;
    let mut next = |m: u32| {
        state = state.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        (state >> 16) % m
    };
    let values: Vec<f32> = (0..n * FRAMES)
        .map(|k| {
            if k % n % 9 == 4 {
                0.0
            } else {
                next(1601) as f32 / 16.0 - 40.0
            }
        })
        .collect();
    write("v.mgh", &row(n, &values));
    let odd = [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, -0.0, -0.0];
    let strange = values[..2 * n].iter().enumerate();
    let strange = strange.map(|(k, &v)| if k % 97 == 7 { odd[k / 97 % 5] } else { v });
    write("odd.mgh", &row(n, &strange.collect::<Vec<f32>>()));
    let averages: Vec<f32> = values[..4 * n].iter().map(|v| v.abs()).collect();
    write("avg.mgh", &row(n, &averages));
    let header = "TR 2\nTimeWindow 20\nTPreStim 4\nnCond 2\nNh 1\nversion 2\nTER 2\nDOF 100\nNPerCond 10 12\nnruns 1\nntp 90\nnrows 1\nncols 9\nnskip 0\nDTOrder 0\nRescaleFactor 1\nHanningRadius 0\nnNoiseAC 0\nBrainAirSeg 0\nGammaFit 0\nNullCondId 0\nSumXtX\n5\nhCovMtx\n0.25\nCondIdMap 0 1\n";
    write("avg.dat", header.as_bytes());
    let three = |k: usize| [(k >> 16) as u8, (k >> 8) as u8, k as u8];
    let some: Vec<usize> = (0..n).filter(|k| k % 3 == 0).collect();
    let mut paint = vec![0, 0];
    paint.extend(three(some.len()));
    for &k in &some {
        paint.extend(three(k));
        paint.extend((k as f32 / 8.0 + 0.5).to_be_bytes());
    }
    write("p.w", &paint);
    // (the half of the left side that looks up)
    let (begin, _) = vertices(&left);
    let place = |v: usize| &left[begin + 8 + 12 * v..][..12];
    let up = |v: usize| f32::from_be_bytes(*place(v)[8..].first_chunk().expect("z")) > 3.0;
    let kept: Vec<usize> = (0..n).filter(|&v| up(v)).collect();
    let mut patch = big(&[-1, kept.len() as i32]);
    for &v in &kept {
        patch.extend((v as i32 + 1).to_be_bytes());
        patch.extend(place(v));
    }
    write("s/surf/lh.up.patch", &patch);
    let rows = "0 -1 0 0.5\n1 0 0 -1\n0 0 1 0.25\n0 0 0 1\n";
    write("tk.dat", format!("s\n2\n2\n0.1\n{rows}round\n").as_bytes());
    write(
        "mirror.dat",
        format!(
            "s\n2\n2\n0.1\n{}round\n",
            rows.replace("-1 0 0.5", "1 0 0.5")
        )
        .as_bytes(),
    );
    write("s/mri/transforms/talairach.xfm", b"MNI Transform File\n\nTransform_Type = Linear;\nLinear_Transform =\n1.125 0 0 2\n0 0.875 0.0625 -5\n0 0 1.25 3.5;\n");
    write("s/mri/orig.mgz", &read("s/mri/orig.mgh"));
    let (a, b) = (0.5257f32, 0.8507f32);
    let ico = [
        [0.0, 0.0, 1.0],
        [0.8944, 0.0, 0.4472],
        [0.2764, b, 0.4472],
        [-0.7236, a, 0.4472],
        [-0.7236, -a, 0.4472],
        [0.2764, -b, 0.4472],
        [0.7236, -a, -0.4472],
        [0.7236, a, -0.4472],
        [-0.2764, b, -0.4472],
        [-0.8944, 0.0, -0.4472],
        [-0.2764, -b, -0.4472],
        [0.0, 0.0, -1.0],
    ];
    let faces = [
        [1, 5, 4],
        [1, 6, 5],
        [1, 2, 6],
        [1, 3, 2],
        [1, 4, 3],
        [4, 9, 3],
        [4, 10, 9],
        [4, 5, 10],
        [5, 11, 10],
        [5, 6, 11],
        [6, 7, 11],
        [6, 2, 7],
        [2, 8, 7],
        [2, 3, 8],
        [3, 9, 8],
        [9, 10, 12],
        [10, 11, 12],
        [11, 7, 12],
        [7, 8, 12],
        [8, 9, 12],
    ];
    let mut text = "12\n".to_owned();
    for (k, [x, y, z]) in (1..).zip(ico) {
        text += &format!("{k} {x} {y} {z}\n");
    }
    text += "20\n";
    for (k, [a, b, c]) in (1..).zip(faces) {
        text += &format!("{k} {a} {b} {c}\n");
    }
    write("lib/bem/ic0.tri", text.as_bytes());
}

/// What the machine and the moment say.
const OWN: [&str; 6] = [
    "larmorx: ",
    "cd ",
    "sysname ",
    "hostname ",
    "machine ",
    "user ",
];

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
    ]);
    let (o, e) = (Stream::default(), Stream::default());
    let (out, err) = (Box::new(o.clone()), Box::new(e.clone()));
    let status = larmorx_fs_cortex::run("mri_surf2surf", &words, env, mode, out, err);
    let of = |s: &Stream| {
        let b = s.0.lock().expect("the text");
        let text = String::from_utf8_lossy(&b).replace(&name, "@");
        let steady = |l: &&str| !OWN.iter().any(|own| l.starts_with(own));
        text.split_inclusive('\n')
            .filter(steady)
            .collect::<String>()
    };
    let files = std::fs::read_dir(at.join("o"))
        .expect("the folder")
        .map(|f| {
            let f = f.expect("a file");
            let b = std::fs::read(f.path()).expect("read");
            let named = f.file_name().to_string_lossy().into_owned();
            // (a text file names the folder too)
            match String::from_utf8(b) {
                Ok(text) => (named, text.replace(&name, "@").into_bytes()),
                Err(b) => (named, b.into_bytes()),
            }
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

/// The way from the one subject to the other, the values, the output.
const WAY: &str = "--srcsubject s --trgsubject t --hemi lh";
const V: &str = "--sval @/v.mgh --tval @/o/a.mgh";
const S: &str = "--s s --hemi lh";

/// The cases, `@` the folder: the options, the hash.
fn cases() -> Vec<(String, &'static str)> {
    vec![
        (
            format!(
                "{WAY} {V} --srchits @/o/h --srcdist @/o/i --trghits @/o/j --trgdist @/o/d.mgh --vtxmap @/o/m"
            ),
            "11bf2cc4787e4d60704375c8b0004ed23a2cd68f2cf9d4f34b9afb3febd240b9",
        ),
        (
            format!("{WAY} {V} --new --mapmethod nnf --nsmooth 2"),
            "77d05860814468cd022f7271d45defb0044f6052c304fe045d3988e1f69be28a",
        ),
        (
            format!("{WAY} {V} --jac --mul 1.5 --srchits @/o/h"),
            "a926855c4dc3f81d6f1eb49558ad5e1b4eefdf25a78b3cbbfa34bcbf89c80194",
        ),
        (
            format!("{S} {V} --fwhm-src 9 --cortex --reshape-factor 5"),
            "e78dce8034b303b9bd0d7251e26245f27a51eed5b91961e51a15cd4cbc4862c8",
        ),
        (
            format!(
                "{S} {V} --prune --nsmooth-in 3 --nsmooth-out 2 --label-src lh.cortex --label-invert"
            ),
            "a4eec16027c3c0aa2fff487f66f8af8e56eea9df3a0142c0a23513f3095cdbd3",
        ),
        (
            format!("{S} {V} --conv --fwhm 20"),
            "374b4994e1b6feb67f30b6df93b5ac77ae2a5e784e890334b8124307a6611f7b",
        ),
        (
            format!(
                "{WAY} --sval-xyz white --reg @/tk.dat --tval-xyz @/s/mri/orig.mgh --tval @/o/a.asc"
            ),
            "6389e8dc267c96b41777a74784414126a544958ea025063fa312268d9ecf2466",
        ),
        (
            format!(
                "{S} --sval-xyz white --reg-inv @/mirror.dat --tval-xyz @/s/mri/orig.mgh --tval @/o/a.asc"
            ),
            "17575e5d6d8f333e2a471784159901a05f2823d255e6e5ec460d60da6f53458e",
        ),
        (
            format!("{WAY} --sval-area white --tval @/o/a.mgh --norm-var --fwhm 6"),
            "43809930c4e2618846762f6abb6f7e3cc8f0f32860004d265edd88af5369a7c1",
        ),
        (
            format!("{WAY} --sval @/avg.mgh --tval @/o/a.mgh --nsmooth 1"),
            "30476da40aec68e8e8d5c14f6dd4bed11126c29126a6ac94bec380a8dbb778ca",
        ),
        (
            format!("{S} --projfrac white 0.5 --tval @/o/a.asc"),
            "0240cf6833ff0cd6f7132c5652f3c74a15908cac2af8fa73efc2b8e044387e34",
        ),
        (
            format!("{S} --sval-nxyz white --tval @/o/a --tfmt w --frame 2"),
            "ed6006c09c1d9ccd30ff48f6432b6cf6eed8eca09072b58a3aa20c00a712cda9",
        ),
        (
            format!(
                "{S} --sval-tal-xyz white --projabs white -1.25 --sval-tal-xyz white --tval @/o/a.asc"
            ),
            "d34ac37a73792d26669a0510a58b42a7392227a318a91f74147ac19115bbf94d",
        ),
        (
            format!("{WAY} --patch up.patch white 1 --tval @/o/a.patch"),
            "c854fce0cd24022c8176dafdbb5671e693568363f21a6b8db3a946c686f7ef2d",
        ),
        (
            format!("{S} --patch up.patch white 2 --tval @/o/a.asc"),
            "5ba584084b1b8879332ac1407c14cf6c796585373a79cac714027d9651b64586",
        ),
        (
            format!("{S} --sval-xyz white --reg @/tk.dat --reg-diff @/mirror.dat --rms @/o/r"),
            "a32b7f3f9d3aae3e86aa48cfb541ab36fdf981b5dc9b2dee60352b2a2684464d",
        ),
        (
            format!("{WAY} --sval-annot aparc.annot --tval @/o/a.annot"),
            "d59ec00f67cad27ae3674416af28c404c82bda2172433c586dd9496fd4955b01",
        ),
        (
            format!("{WAY} --sval thickness --sfmt curv --tval @/o/lh.a --tfmt curv"),
            "d6dd62f4999a3453296e81770b54192a2a0ca99834526b1a45bff96ee4a163e4",
        ),
        (
            format!("{S} --sval @/p.w --sfmt w --tval @/o/a.mgh --srcdump @/o/1 --trgdump @/o/2"),
            "64c39cc619861c8a8cd3fe5c989e8d3174e0953838f8555622b97d7e80263684",
        ),
        (
            format!("{WAY} --sval @/odd.mgh --tval @/o/a.mgh --nsmooth 3"),
            "badcb09dd0395ba620abdfb77d55c974d4d2e2b8d2d325236858729f8a045027",
        ),
        (
            format!("{S} --sval @/odd.mgh --tval @/o/a.mgh --conv --fwhm 15"),
            "ca03238015a97fb7eecddee708103bee1bb97235eb9d1a9c7d68938591db9982",
        ),
        (
            format!("--srcsubject s --trgsubject ico --hemi lh {V} --split --nohash"),
            "5033aabeaec50a10f0d52c29a404fb09d7734059fa47c4bb475a63eade813e3d",
        ),
        (
            format!("{S} {V} --synth --seed 11 --norm-var"),
            "435b73b55e9a60653d40a90b8bd3f60b2edcf8e90a7432e36152edf33018e6e1",
        ),
        (
            format!("{S} --sval @/v.mgh --tval @/o/a.w --tfmt w --frame 40 --cavtx 3"),
            "3be2875967623aac1ec498771938eab8eab75006778445a259ad2df71b1b6c03",
        ),
        (
            "--proj-surf @/s/surf/lh.white @/v.mgh 0.25 @/o/a.asc".into(),
            "207fd93674963b88fc5f58531e3e04ff9aee4205ee8b17232d1ba78f469ee8a5",
        ),
        (
            "--proj-norm @/s/surf/lh.white 1.5 @/o/a.asc".into(),
            "a217dc3771f1bbdb4e6ab2fcfe28b43089e4920a282f552a0bbf844dc8d4a8da",
        ),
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
            let to = Path::new(&dump).join(format!("w{k:02}"));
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
            std::fs::write(to.join("program"), "mri_surf2surf").expect("written");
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
    for (words, _) in &cases()[..10] {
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
    let to = "--tval @/o/a.mgh";
    for (words, fix, reproduce) in [
        (format!("{S} {to} --sval @/none.mgh"), 1, 139),
        (format!("{S} {to} --sval @/none.w --sfmt w"), 1, 0),
        (format!("{S} {to} --sval @/tk.w --sfmt w"), 1, 139),
        (format!("--s s --srchemi lh {V}"), 1, 139),
        (format!("{S} {V} --cavtx 99999"), 1, 1),
        (format!("{S} {V} --cavtx 5 --surfreg none"), 255, 139),
        (format!("{S} --sval-xyz white --reg @/none.lta {to}"), 1, 1),
        (
            format!("{S} --sval-xyz white --reg @/tk.dat --rms @/none/r"),
            1,
            139,
        ),
        (
            format!("{S} --sval-xyz white --tval-xyz @/s/mri/orig.mgh --tval @/none/a"),
            1,
            0,
        ),
        (
            format!("{S} --sval @/v.mgh --tval @/o/a --tfmt w --frame 40"),
            1,
            0,
        ),
        (
            format!("{S} --sval @/v.mgh --tval @/o/a --tfmt w --frame -1"),
            1,
            1,
        ),
        (
            format!("{S} --patch up.patch white 0 --sval-area white --tval @/o/a"),
            1,
            0,
        ),
        (format!("{S} {V} --conv --nsmooth 2"), 1, 0),
        ("--proj-surf @/s/surf/lh.white @/v.mgh 1".into(), 255, 139),
        (
            format!("--srcsubject ico --trgsubject s --hemi lh --sval-xyz white {to}"),
            1,
            139,
        ),
    ] {
        let both = [Fix, Reproduce].map(|m| call(&words, m, 1).status);
        assert_eq!(both, [fix, reproduce], "{words}");
    }
    let files = |words: &str| [Fix, Reproduce].map(|m| call(words, m, 1).files);
    // the reports that FreeSurfer leaves out
    let [all, few] = files(&format!("{WAY} {V} --new --srchits @/o/h.w --vtxmap @/o/m"));
    assert_eq!([all.len(), few.len()], [3, 1]);
    // a registration after the Talairach transform
    let [own, twice] = files(&format!("{S} --sval-tal-xyz white --reg @/tk.dat {to}"));
    let [_, alone] = files(&format!("{S} --sval-tal-xyz white {to}"));
    assert!(own != twice && twice != alone);
    // the threshold, and the output's own values
    let [used, zero] = files(&format!("{S} {V} --prune --prune_thr 9 --nsmooth 1"));
    assert_ne!(used, zero);
    let [own, source] = files(&format!("{WAY} {V} --prune --nsmooth 1"));
    assert_ne!(own, source);
    // the target's mean distance
    let [mean, sum] = files(&format!("{WAY} {V} --jac --trgdist @/o/d.mgh"));
    assert_ne!(mean["d.mgh"], sum["d.mgh"]);
}

#[test]
fn messages() {
    for (words, status, said) in [
        ("", 1, "USAGE: mri_surf2surf \n"),
        ("--version", 0, "mri_surf2surf freesurfer 8.2.0\n"),
        ("--foo", 255, "ERROR: Option --foo unknown\n"),
        ("-sval x", 255, "       Did you really mean --sval ?\n"),
        ("--patch 1", 255, "ERROR: --patch flag needs 3 arguments\n"),
        (
            "--mul x",
            1,
            "ERROR: value passed to the --mul flag must be a number\n",
        ),
        ("--hemi lh", 1, "ERROR: no source subject specified\n"),
        ("--s a", 1, "A source value path must be supplied\n"),
        (
            "--s a --sval b",
            1,
            "ERROR: could not determine type of b\n",
        ),
        (
            "--srcsubject a --sval b.mgh",
            1,
            "ERROR: no target subject specified\n",
        ),
        (
            "--s a --sval b.mgh",
            1,
            "A target value path must be supplied\n",
        ),
        (
            "--s a --sval b.mgh --tval c.mgh",
            1,
            "ERROR: no hemifield specified\n",
        ),
        ("--mapmethod x", 1, "ERROR: mapmethod must be nnfr or nnf\n"),
        (
            "--s none --hemi lh --sval b.mgh --tval c.mgh",
            255,
            "could not read surface",
        ),
        (
            "--s s --hemi lh --sval-tal-xyz none --rms @/o/r",
            1,
            "ERROR: --rms needs a registration",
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
