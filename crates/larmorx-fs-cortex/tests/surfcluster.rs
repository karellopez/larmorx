// SPDX-License-Identifier: Apache-2.0
//! `mri_surfcluster` on a subject made with whole numbers: the hashes of what FreeSurfer's program writes too (each compared on Linux x64
//! by `validation/investigations/freesurfer-cleanroom-cortex/golden.py`), every number of threads and every vector width, the messages,
//! and the defects' two ways. Every name is absolute (on Windows with its drive).

use std::collections::BTreeMap;
use std::fmt::Write;
use std::path::Path;

mod made;

use larmorx_core::defects::UpstreamDefects::{self, Fix, Reproduce};
use larmorx_core::wide::{self, Width};
use larmorx_fs_core::Environment;
use sha2::{Digest, Sha256};

use made::Stream;
use made::values::{more, row, vertices};

struct Run {
    status: i32,
    out: String,
    err: String,
    files: BTreeMap<String, Vec<u8>>,
}

/// What the machine and the moment say, in the lines and in the table.
const OWN: [&str; 7] = [
    "larmorx: ",
    "# CreationTime ",
    "# cmdline ",
    "# cwd ",
    "# sysname ",
    "# hostname ",
    "# machine ",
];

/// A file of simulations: the largest cluster and the largest significance of each.
fn simulations(n: u32, seed: u32, largest: u32, more: &str) -> String {
    let mut t = format!(
        "# simtype null-z\n# anattype surface  s lh\n# FixGroupSubjectArea 0\n# merged      0\n# contrast    osgm\n# seed        {seed}\n\
         # thresh      1.500000\n{more}# searchspace 1868.250000\n# nullfwhm    5.000000\n# varfwhm     0.000000\n# nrepetitions {n}\n\
         # NOTE: made\n# nreps       -1\n# LoopNo nClusters MaxClustSize        MaxSig    MaxStat\n"
    );
    let mut state = seed;
    let mut next = |m: u32| {
        state = state.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        (state >> 16) % m
    };
    for k in 0..n {
        let (count, size) = (next(9), next(16 * largest));
        let (sig, side) = (next(64) + 16, ["", "-"][next(2) as usize]);
        writeln!(
            t,
            "{k:7} {count:3} {} {side}{} 3.5",
            f64::from(size) / 16.0,
            f64::from(sig) / 16.0
        )
        .expect("a text");
    }
    t
}

/// The made subject and beside it: a map of hills and hollows, one that is flat but for one place, a map of the smoothness, a mask, a
/// group's areas (`t`), many small clusters, simulations.
fn all(at: &Path) {
    more(at);
    let write = |n: &str, b: &[u8]| std::fs::write(at.join(n), b).expect("written");
    let white = std::fs::read(at.join("s/surf/lh.white")).expect("a surface");
    let (begin, n) = vertices(&white);
    let place = |v: usize| -> [f32; 3] {
        std::array::from_fn(|k| {
            let b = &white[begin + 8 + 12 * v + 4 * k..];
            f32::from_be_bytes(*b.first_chunk().expect("a place"))
        })
    };
    // (whole steps down from each hill's top, by the distance along the axes)
    let hill = |v: usize, c: [f32; 3], top: f32| {
        let p = place(v);
        let far: f32 = (0..3).map(|k| (p[k] - c[k]).abs()).sum();
        (top - far * 0.5).max(0.0)
    };
    let hills = |v: usize| {
        hill(v, [-18.0, 0.0, 10.0], 5.0) - hill(v, [-26.0, 2.0, 0.0], 4.0)
            + hill(v, [-10.0, -3.0, 0.0], 3.5)
            - hill(v, [-18.0, -9.0, -2.0], 2.75)
            + ((v * 7919) % 5) as f32 / 16.0
    };
    let map: Vec<f32> = (0..n).map(hills).collect();
    let other = map.iter().rev().copied();
    write(
        "map.mgh",
        &row(n, &map.iter().copied().chain(other).collect::<Vec<_>>()),
    );
    let lone: Vec<f32> = (0..n).map(|v| if v == 40 { 3.0 } else { 0.0 }).collect();
    write("lone.mgh", &row(n, &lone));
    let wide: Vec<f32> = (0..n).map(|v| ((v * 31) % 7) as f32 + 2.0).collect();
    write("wide.mgh", &row(n, &wide));
    let many: Vec<f32> = (0..n)
        .map(|v| ((v * 7919) % 97) as f32 / 16.0 - 3.0)
        .collect();
    write("many.mgh", &row(n, &many));
    let mask: Vec<f32> = (0..n)
        .map(|v| if place(v)[1] > 0.0 { 1.0 } else { -0.75 })
        .collect();
    write("mask.mgh", &row(n, &mask));
    let own: Vec<f32> = (0..n).map(|v| 2.0 + (v % 4) as f32 / 4.0).collect();
    write("t/surf/lh.white.avg.area.mgh", &row(n, &own));
    std::fs::create_dir_all(at.join("t/mri/transforms")).expect("a folder");
    for f in ["mri/orig.mgz", "mri/transforms/talairach.xfm"] {
        std::fs::copy(at.join("s").join(f), at.join("t").join(f)).expect("copied");
    }
    let sign = |s: &str| format!("# threshsign  {s}\n");
    write("a.csd", simulations(40, 7, 300, &sign("0")).as_bytes());
    write("b.csd", simulations(25, 8, 500, &sign("0")).as_bytes());
    write("neg.csd", simulations(30, 9, 200, &sign("-1")).as_bytes());
    write("small.csd", simulations(20, 10, 1, &sign("0")).as_bytes());
    write("none.csd", simulations(0, 11, 1, &sign("0")).as_bytes());
    let late = simulations(9, 12, 90, "").replace("# nrepetitions 9\n", "");
    write("late.csd", late.as_bytes());
    let over = simulations(9, 12, 90, "").replace("nrepetitions 9", "nrepetitions 7");
    write("over.csd", over.as_bytes());
}

/// A call in a folder of its own, `@` the folder.
fn call(words: &str, mode: UpstreamDefects, threads: usize) -> Run {
    let dir = tempfile::tempdir().expect("a folder");
    let at = dir.path();
    all(at);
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
    let status = larmorx_fs_cortex::run("mri_surfcluster", &words, env, mode, out, err);
    let steady = |text: &str| {
        let text = text.replace(&name, "@");
        let lines = text.split_inclusive('\n');
        let lines = lines.filter(|l| !OWN.iter().any(|own| l.starts_with(own)));
        lines.collect::<String>()
    };
    let of = |s: &Stream| steady(&String::from_utf8_lossy(&s.0.lock().expect("the text")));
    let files = std::fs::read_dir(at.join("o"))
        .expect("the folder")
        .map(|f| {
            let f = f.expect("a file");
            let b = std::fs::read(f.path()).expect("read");
            let named = f.file_name().to_string_lossy().into_owned();
            match String::from_utf8(b) {
                Ok(text) => (named, steady(&text).into_bytes()),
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

/// The map on its surface; the table; every other output.
const S: &str = "--in @/map.mgh --subject s --hemi lh";
const T: &str = "--sum @/o/t";
const MAPS: &str = "--o @/o/o.mgh --ocn @/o/n.mgh --cwsig @/o/p.mgh --olab @/o/l --oannot @/o/a.annot --pointset @/o/s";

/// The cases, `@` the folder: the options, the hash.
fn cases() -> Vec<(String, &'static str)> {
    vec![
        (
            format!("{S} --thmin 1.5 {T} --annot aparc --maxareafile @/o/m"),
            "963771502b2d4ee6a53885f9b342f75c59c23a958759525fcac2fc653630fdc9",
        ),
        (
            format!("{S} --csd @/a.csd {T} {MAPS} --maxcwpval @/o/c"),
            "235f9d8c0ce5cfb6219330bce14cdf4cb3ea0b505aba6df1e0693c26d7a760d7",
        ),
        (
            format!(
                "{S} --csd @/a.csd --csd @/b.csd --csd-out @/o/c --csdpdf @/o/d --bonferroni 2 --cwpvalthresh 0.9 --vwsig @/o/v.mgh --vwsigmax @/o/w {T} {MAPS}"
            ),
            "1d76a8d2d7cefd8a6743258c59d3f8a790a517dc5f9d06a1f566ed323f1494d2",
        ),
        (
            format!(
                "{S} --csd @/neg.csd --frame 1 --csdpdf @/o/d --vwsig @/o/v.mgh --centroid {T}"
            ),
            "1f9abc32f56d9fe3c5320432fd6fbb9b48523c44cac89bfb20284bdcf60e43bf",
        ),
        (
            format!(
                "{S} --thmin 1 --fwhm 6 --mask @/mask.mgh --mask-inv {T} --o @/o/o.w --ocn @/o/n.w"
            ),
            "48629a6df7e9ad576ea90e302f97939da74929d898c6dfda20b3af9b340a1c23",
        ),
        (
            format!("{S} --thmin 2 --sign pos --fwhm 3 --fwhm-map @/wide.mgh --cortex {T} {MAPS}"),
            "787a7084a67b0540d15d0ea213de893c4937c73f4c1d455977fb10ee1fda492d",
        ),
        (
            format!(
                "{S} --fdr 0.1 --sign neg --minarea 10 --nofixmni --sig2p-max --bonferroni-max 3 {T}"
            ),
            "f6e1d9b1724f37fcf1506d4e3c4f400a91bec6b435a523bd1bc7149da227e35e",
        ),
        (
            format!(
                "{S} --thmin 0.5 --thmax 3 --nclusters-max 2 --clabel @/s/label/lh.cortex.label --clabelinv {T} --ocn @/o/n.mgh"
            ),
            "0286b8c7ff4858219b5f6100519b63adcb74a848e7a3d754b327cd3ac3e568d4",
        ),
        (
            format!("--in @/map.mgh --subject t --hemi lh --thmin 1.5 --use-avg-vertex-area {T}"),
            "bee5d3994cd1c0cea3bd69806018f06b2cb08a85d3b9cd6413b8493b30c2f2c7",
        ),
        (
            format!("--in @/v.mgh --subject t --hemi lh --thmin 20 --minarea 5 {T}"),
            "a3f4b0893687a59c716dc14c22e84c4477f4e104a57fcdc39fb51c54033fa6d3",
        ),
        (
            format!("{S} --thmin 1.5 --no-fix-vertex-area {T}"),
            "b8c4af25789f75a377e3249ad8530a076675f1d8e9ec6592018a34d34ad4e700",
        ),
        (
            format!("--in @/map.mgh --surfpath @/s/surf/lh.white --thmin 1.5 {T}"),
            "3827c419d26b8837a97391997691663d1517f4d0becdfd7538b0081c213d4f04",
        ),
        (
            format!("--in @/p.w w --subject s --hemi lh --thmin 9 --thmax 40 {T} --o @/o/o.mgh"),
            "c4b6cb022cf21dcf4161eae9dbc7a1b2138709c18e3d8421dc937903a0ef704f",
        ),
        (
            format!("--in @/odd.mgh --subject s --hemi lh --csd @/small.csd --vwsig @/o/v.mgh {T}"),
            "6bb1ae559ab4bf34ef461fb41196167bebae23bb0c21f96afbfe21147874278b",
        ),
        (
            format!("--in @/lone.mgh --subject s --hemi lh --csd @/a.csd --maxcwpval @/o/c {T}"),
            "767fb19a9626a313ac25f2106bc2e6079da97750b0865529c3b70d8301f994c9",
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
            let to = Path::new(&dump).join(format!("c{k:02}"));
            std::fs::create_dir_all(to.join("mine")).expect("a folder");
            all(&to);
            for (name, b) in &r.files {
                std::fs::write(to.join("mine").join(name), b).expect("written");
            }
            let said = format!(
                "{words}\n=====\n{}\n=====\n{}\n=====\n{}",
                r.status, r.out, r.err
            );
            std::fs::write(to.join("said"), said).expect("written");
            std::fs::write(to.join("program"), "mri_surfcluster").expect("written");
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
    for (words, _) in &cases()[..6] {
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
    let csd = format!("{S} --csd @/a.csd");
    for (words, fix, reproduce) in [
        (format!("{S} --thmin 1.5 --cwsig @/o/p.mgh"), 1, 0),
        (format!("{S} --thmin 0.25 --fwhm 5 {T}"), 1, 0),
        (format!("{S} --csd @/none.csd {T}"), 1, 0),
        (format!("{S} --csd @/late.csd {T}"), 1, 139),
        (format!("{S} --csd @/over.csd {T}"), 1, 0),
        (format!("{csd} --maxcwpval @/none/x"), 1, 139),
        (format!("{csd} --pointset @/none/x"), 1, 139),
        (format!("{csd} --cwsig @/none/x.mgh"), 1, 0),
        (format!("{csd} --csdpdf @/none/x"), 1, 0),
        (format!("{S} --thmin 1 --clabel @/v.none"), 1, 1),
        (
            format!("--in @/map.mgh --surfpath @/s/surf/none --thmin 1 {T}"),
            255,
            255,
        ),
    ] {
        let both = [Fix, Reproduce].map(|m| call(&words, m, 1).status);
        assert_eq!(both, [fix, reproduce], "{words}");
    }
    let files = |words: &str| [Fix, Reproduce].map(|m| call(words, m, 1).files);
    // one cluster's own probability
    let lone = "--in @/lone.mgh --subject s --hemi lh";
    let [own, one] = files(&format!("{lone} --csd @/a.csd --maxcwpval @/o/c"));
    assert!(own["c"] != one["c"] && one["c"] == b"1.0\n");
    // the limit below a probability of 1, the places without a subject
    let rows = |f: &BTreeMap<String, Vec<u8>>| {
        let text = String::from_utf8(f["t"].clone()).expect("a table");
        let rows = text.lines().filter(|l| !l.starts_with('#'));
        rows.map(str::to_owned).collect::<Vec<String>>()
    };
    let [upper, below] = files(&format!("{S} --csd @/small.csd --thmin 1.5 {T}")).map(|f| rows(&f));
    assert!(
        below
            .iter()
            .all(|r| !r.contains(" 1.00000") || r.contains(" -0.05000"))
    );
    assert!(upper.iter().all(|r| !r.contains(" -0.05000")));
    let [there, zeros] = files(&format!(
        "--in @/map.mgh --surfpath @/s/surf/lh.white --thmin 1.5 {T}"
    ))
    .map(|f| rows(&f));
    assert!(
        zeros[0].contains("   0.0    0.0    0.0 ") && !there[0].contains("   0.0    0.0    0.0 ")
    );
    // a label's statistic beside another output
    let labels = format!("{S} --thmin 1.5 --olab @/o/l");
    let [value, number] = files(&format!("{labels} --ocn @/o/n.mgh"));
    let [alone, _] = files(&labels);
    assert!(value["l-0001.label"] == alone["l-0001.label"]);
    assert!(number["l-0001.label"] != alone["l-0001.label"]);
    // the mask by its sign
    let [sign, size] = files(&format!(
        "{S} --thmin 1 --mask @/mask.mgh --mask-sign neg {T}"
    ));
    assert_ne!(sign["t"], size["t"]);
}

/// The clusters in another order by their probability than by their area: one numbering in the table and the maps by default (FS-2377).
#[test]
fn one_numbering() {
    let words = format!(
        "--in @/many.mgh --subject s --hemi lh --thmin 2 --fwhm 2 --fwhm-map @/wide.mgh {T} --ocn @/o/n.mgh"
    );
    let same = [Fix, Reproduce].map(|mode| {
        let r = call(&words, mode, 1);
        assert_eq!(r.status, 0, "{}{}", r.out, r.err);
        let table = String::from_utf8(r.files["t"].clone()).expect("a table");
        let rows = table.lines().filter(|l| !l.starts_with('#'));
        // (the column of a cluster's count of vertices is the last but one)
        let said: Vec<usize> = rows
            .map(|l| l.split_whitespace().rev().nth(1).expect("a count"))
            .map(|n| n.parse().expect("a number"))
            .collect();
        let map = &r.files["n.mgh"];
        let (n, _) = map[284..284 + 4 * 786].as_chunks::<4>();
        let seen: Vec<usize> = (1..=said.len())
            .map(|k| {
                n.iter()
                    .filter(|b| f32::from_be_bytes(**b) == k as f32)
                    .count()
            })
            .collect();
        assert!(said.len() > 5, "{table}");
        said == seen
    });
    assert_eq!(same, [true, false]);
}

#[test]
fn messages() {
    for (words, status, said) in [
        ("", 1, "USAGE: mri_surfcluster \n"),
        ("--version", 0, "mri_surfcluster freesurfer 8.2.0\n"),
        ("--foo", 255, "ERROR: Option --foo unknown\n"),
        ("-in x", 255, "       Did you really mean --in ?\n"),
        ("--thmin", 255, "ERROR: --thmin flag needs 1 argument\n"),
        ("--hemi x", 1, "ERROR: hemi = x, must be lh or rh\n"),
        ("--thmin -1", 1, "ERROR: thmin = -1, must be >= 0\n"),
        ("--in x", 1, "ERROR: hemi must be supplied\n"),
        ("--in x --hemi lh", 1, "ERROR: srcsubjid must be supplied\n"),
        (
            "--in x --hemi lh --subject s",
            1,
            "ERROR: thmin or fdr must be supplied\n",
        ),
        ("--csd @/none", 1, "ERROR: CSDread(): could not open @/none"),
        (
            "--csd @/a.csd --csd @/a.csd",
            1,
            "ERROR: CSDmerge: CSDs have same seed\n",
        ),
        (
            "--csd @/a.csd --csd @/neg.csd",
            1,
            "ERROR: CSDmerge: CSDs have different threshold signs\n",
        ),
        (
            "--in @/lone.mgh --hemi rh --csd @/a.csd",
            1,
            "CSD file was created with lh\n",
        ),
        (
            "--in @/map.mgh --subject s --hemi lh --thmin 1 --mask @/lone.mgh --mask-thresh 9",
            0,
            "No voxels found in mask, so exiting now\n",
        ),
        (
            "--in @/map.mgh --subject s --hemi lh --thmin 1 --frame 5",
            1,
            "ERROR: desired frame (5) exceeds number available (2)\n",
        ),
        (
            "--in @/lone.mgh --subject s --hemi lh --fdr 0.1 --sign neg --mask @/lone.mgh",
            1,
            "ERROR: computing FDR threshold\n",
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
