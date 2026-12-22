// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mris_label2annot`'s golden cases: labels with values on a subject's surface (the ball of
//! `tests/shared/ball.rs`), overlapping, with values below 0, repeated vertices, a vertex out of
//! range; colour tables whose entry 0 has a colour or none. The program run on them (recon-all's
//! call, every option, the labels found through the table, the failures).
#![allow(dead_code)]

use std::path::Path;

#[path = "../shared/ball.rs"]
mod ball;
#[path = "../shared/golden.rs"]
pub mod golden;

use golden::{Case, Golden, c};

/// The program's cases.
pub const GOLDEN: Golden = Golden {
    run: larmorx_freesurfer_cortex::mris_label2annot::main::run,
    env: &[
        ("OMP_NUM_THREADS", "1"),
        ("USER", "golden"),
        ("SUBJECTS_DIR", "."),
        // (the random colours of the table made without --l)
        ("FREESURFER_SEED", "7"),
    ],
    port_env: &[],
    volatile: &["cwd ", "sysname ", "hostname ", "machine ", "user "],
    inputs: write_inputs,
    cases,
    fix_cases,
};

/// The options every working call needs, with the table `t.txt`.
const T: &str = "--s subj --h lh --ctab t.txt";
/// The same with the table without a colour at entry 0.
const Z: &str = "--s subj --h lh --ctab z.txt";
const OUT: &str = "subj/label/lh.x.annot";

fn cases() -> Vec<Case> {
    let one = |head: &str, tail: &str| c(&format!("{head} --a x {tail}"), OUT);
    let ab = "--l lh.a.label --l lh.b.label";
    let abc = "--l lh.a.label --l lh.b.label --l lh.c.label --l rh.d.label";
    let mut v = vec![
        // recon-all's calls
        one(T, &format!("{abc} --maxstatwinner --noverbose")),
        c(
            &format!("--s subj --ctab t.txt --hemi lh --a x --maxstatwinner --noverbose {ab}"),
            OUT,
        ),
        // the later label wins; the report
        one(T, ab),
        one(T, abc),
        one(T, &format!("{abc} --maxstatwinner")),
        one(T, "--l lh.a.label --l lh.a.label --l A.label"),
        one(T, "--l dir/lh.a.label --l lh.twice.label"),
        // the threshold, the unknown value
        one(T, &format!("{abc} --thresh 0.4")),
        one(T, &format!("{abc} --thresh 0.4 --maxstatwinner")),
        one(T, &format!("{abc} --thresh none")),
        one(T, &format!("{abc} --maxstatwinner --do-unknown-stat")),
        one(
            T,
            &format!("{abc} --maxstatwinner --do-unknown-stat --noverbose"),
        ),
        one(
            T,
            &format!("{abc} --maxstatwinner --do-unknown-stat --thresh 0.4 --noverbose"),
        ),
        one(
            T,
            &format!("{abc} --do-unknown-stat --thresh 0.4 --noverbose"),
        ),
        one(T, &format!("{abc} --offset 1 --noverbose")),
        // without unknown, grown into it
        one(T, &format!("{ab} --no-unknown --noverbose")),
        one(Z, &format!("{ab} --dilate-into-unknown a --noverbose")),
        one(
            T,
            &format!("{ab} --dilate-into-unknown A --no-unknown --noverbose"),
        ),
        one(T, &format!("{ab} --dilate-into-unknown a --noverbose")),
        one(
            T,
            &format!("{ab} --dilate-into-unknown d --no-unknown --noverbose"),
        ),
        one(T, &format!("{ab} --dilate-into-unknown zz --noverbose")),
        one(
            Z,
            &format!("{ab} --dilate-into-unknown unknown --noverbose"),
        ),
        one(T, &format!("{ab} --noverbose --dilate-into-unknown")),
        // the other outputs, the other names
        c(
            &format!("{T} --annot x {abc} --nhits hits.mgh --prn-ctab p.txt --noverbose"),
            &format!("{OUT} hits.mgh p.txt"),
        ),
        c(
            &format!("{T} --annot-path here.annot {ab} --nhits hits --noverbose"),
            "here.annot hits",
        ),
        c(
            &format!("{T} --annot-path ./here {ab} --noverbose --surf white"),
            "here.annot",
        ),
        c(
            &format!("{T} --annot-path ./h.mgz {ab} --noverbose"),
            "h.mgz",
        ),
        c(
            &format!("--subject subj --hemi rh --ctab t.txt --a x --sd ./. {abc} --noverbose"),
            "subj/label/rh.x.annot",
        ),
        // the labels found through the table
        one(T, "--ldir dir --noverbose"),
        one(T, "--ldir-default"),
        one(T, "--ldir nowhere"),
        one(T, "--noverbose"),
        one("--s subj --h lh --ctab holes.txt", "--ldir dir --noverbose"),
        one(
            "--s subj --h lh --ctab holes.txt",
            &format!("{ab} --noverbose"),
        ),
        // the checks
        one(T, "--l lh.a.label --l lh.far.label"),
        one(T, "--l lh.minus.label"),
        one(T, "--l lh.notintable.label"),
        one(T, "--l lh.bad.label"),
        one(T, "--l lh.missing.label"),
        c(&format!("{T} --a there {ab}"), ""),
        one("--s nobody --h lh --ctab t.txt", ab),
        one("--s subj --h lh --ctab t.txt --surf gone", ab),
        one("--s subj --h lh --ctab missing.txt", ab),
        one("--s subj --h lh --ctab bad.txt", ab),
        one(
            "--s nolabel --h lh --ctab t.txt",
            &format!("{ab} --noverbose"),
        ),
        c(
            &format!("{T} --a x {ab} --noverbose --nhits no/hits.mgh --prn-ctab no/p.txt"),
            OUT,
        ),
        c(&format!("{T} --annot-path no/x.annot {ab} --noverbose"), ""),
        c(&format!("{T} --a x --annot-path y {ab}"), ""),
        c(&format!("{T} {ab}"), ""),
        c("--h lh --ctab t.txt --a x", ""),
        c("--s subj --ctab t.txt --a x", ""),
        c("--s subj --h lh --a x", ""),
        one(T, &format!("{ab} --checkopts")),
        one(
            T,
            &format!("{ab} --checkopts --nocheckopts --debug --noverbose"),
        ),
        // the usage, the help, the version, the errors
        c("", ""),
        c("--help", ""),
        c("--version", ""),
        c("--s subj --version", ""),
        c("--x", ""),
        c("-l lh.a.label", ""),
        c("- x", ""),
        c("subj", ""),
    ];
    for o in [
        "--s",
        "--subject",
        "--h",
        "--hemi",
        "--ctab",
        "--prn-ctab",
        "--l",
        "--thresh",
        "--offset",
        "--sd",
        "--ldir",
        "--surf",
        "--a",
        "--annot",
        "--annot-path",
        "--nhits",
    ] {
        v.push(c(o, ""));
    }
    v
}

/// The cases FreeSurfer cannot be compared on: a vertex one past the last (FS-1648: it writes
/// outside its memory).
fn fix_cases() -> Vec<Case> {
    vec![c(&format!("{T} --a x --l lh.end.label"), OUT)]
}

/// A label file of the vertices and their values.
fn label(points: impl IntoIterator<Item = (i32, &'static str)>) -> String {
    let rows: Vec<String> = points
        .into_iter()
        .map(|(v, s)| format!("{v}  1.000  2.000  3.000 {s}\n"))
        .collect();
    format!(
        "#!ascii label  , from subject subj vox2ras=TkReg\n{}\n{}",
        rows.len(),
        rows.concat()
    )
}

fn write_inputs(dir: &Path) {
    let (v, f) = ball::boundary(&ball::ball());
    let surface = ball::triangle_file(&ball::corners(&v, true), &f);
    let n = v.len() as i32;
    let w = |file: &str, b: &[u8]| {
        let p = dir.join(file);
        std::fs::create_dir_all(p.parent().expect("a folder")).expect("a folder");
        std::fs::write(p, b).expect("written");
    };
    for s in ["subj", "nolabel"] {
        for name in ["lh.orig", "rh.orig", "lh.white"] {
            w(&format!("{s}/surf/{name}"), &surface);
        }
    }
    w("subj/label/lh.there.annot", b"an annotation");
    let a = label((0..60).map(|k| (k, "0.5000000000")));
    let b = label((40..100).map(|k| {
        (
            k,
            if k % 2 == 0 {
                "0.7500000000"
            } else {
                "0.2500000000"
            },
        )
    }));
    let cc = label((90..130).map(|k| {
        (
            3 * k,
            if k % 3 == 0 {
                "-0.5000000000"
            } else {
                "0.1250000000"
            },
        )
    }));
    let d = label((95..140).rev().map(|k| (k, "0.6250000000")));
    for (name, text) in [
        ("lh.a.label", &a),
        ("A.label", &b),
        ("lh.b.label", &b),
        ("lh.c.label", &cc),
        ("rh.d.label", &d),
        ("rh.a.label", &a),
        ("dir/lh.a.label", &a),
        ("dir/lh.b.label", &b),
        ("dir/lh.rh.d.label", &d),
        ("subj/label/lh.b.label", &cc),
        ("full/lh.unknown.label", &cc),
        ("full/lh.a.label", &a),
        ("full/lh.b.label", &b),
        ("lh.notintable.label", &a),
    ] {
        w(name, text.as_bytes());
    }
    let twice = [
        (5, "0.5000000000"),
        (6, "0.2500000000"),
        (5, "1.0000000000"),
    ];
    w("lh.twice.label", label(twice).as_bytes());
    w(
        "lh.far.label",
        label([(5, "0.5000000000"), (n + 1, "0.5000000000")]).as_bytes(),
    );
    w(
        "lh.end.label",
        label([(5, "0.5000000000"), (n, "0.5000000000")]).as_bytes(),
    );
    w("lh.minus.label", label([(-1, "0.5000000000")]).as_bytes());
    w("lh.bad.label", b"#!ascii label\nnothing\n");
    let rows = [
        "1  a          10  20  30 0",
        "2  b          40  50  60 0",
        "3  c          70  80  90 0",
        "4  rh.d        1   2   3 0",
        "5  twice     200 100 50 128",
        "6  far         9   9   9 0",
        "7  minus       8   8   8 0",
        "8  end         7   7   7 0",
        "9  bad         6   6   6 0",
    ];
    w(
        "t.txt",
        format!("# a table\n0  unknown  25 5 25 0\n{}\n", rows.join("\n")).as_bytes(),
    );
    w(
        "z.txt",
        format!("0  unknown  0 0 0 0\n{}\n", rows[..2].join("\n")).as_bytes(),
    );
    w(
        "holes.txt",
        b"2  a  10 20 30 0\n4  b  40 50 60 0\n9  rh.d  1 2 3 0\n",
    );
    w("bad.txt", b"no table\n");
    // (for the probe's `--extra`)
    w(
        "three.txt",
        b"0  unknown  25 5 25 0\n1  a  10 20 30 0\n2  b  40 50 60 0\n",
    );
    w("subj/surf/abcdefghijklmno.orig", &surface);
}
