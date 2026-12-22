// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mris_curvature_stats`' golden cases: a subject's folder with the ball of
//! `tests/shared/ball.rs` moved to a sphere (`lh.smoothwm`), in whole steps (`lh.ball`), curvature
//! files of eighths, one with values that are not finite, one of another size, and labels: a part
//! of the surface without its first vertex, one vertex, none. The program run on them
//! (recon-all's call, every option, the help, the failures).
#![allow(dead_code)]

use std::path::Path;

#[path = "../shared/ball.rs"]
mod ball;
#[path = "../shared/golden.rs"]
pub mod golden;
#[path = "../shared/maps.rs"]
mod maps;

use golden::{Case, Golden, c};

/// The program's cases.
pub const GOLDEN: Golden = Golden {
    run: larmorx_freesurfer_cortex::mris_curvature_stats::main::run,
    env: &[
        ("OMP_NUM_THREADS", "1"),
        ("USER", "golden"),
        ("SUBJECTS_DIR", "."),
    ],
    port_env: &[],
    volatile: &[],
    inputs: write_inputs,
    cases,
    fix_cases,
};

/// The curvature files `-G` writes.
fn crv(suffixes: &str) -> String {
    suffixes
        .split(' ')
        .map(|s| format!("subj/surf/lh.smoothwm.{s}.crv "))
        .collect()
}

/// The histogram files of the stem `stem`.
fn hist(stem: &str, suffixes: &str) -> String {
    suffixes
        .split(' ')
        .map(|s| format!("{stem}.lh.smoothwm.{s}.hist "))
        .collect()
}

fn cases() -> Vec<Case> {
    let all = crv("K H K1 K2 S C BE FI");
    let mut v = vec![
        // recon-all's call
        c(
            "-m --writeCurvatureFiles -G -o log1 -F smoothwm subj lh curv sulc",
            &format!("log1 {all}"),
        ),
        // on standard output: a file, none, the surface's own maps
        c("subj lh curv", ""),
        c("subj lh", ""),
        c("-m -F ball subj lh curv sulc", ""),
        c("-G subj lh", ""),
        c(
            "-g -M --SIGNEDprincipals --writecurvaturefiles subj lh",
            &all,
        ),
        c(
            "-G --continuous -m --discrete --continuous subj lh curv",
            "",
        ),
        c(
            "-G --shapeIndex --signedPrincipals -o log2 -h 5 subj lh",
            &format!(
                "log2 {all}{}{}",
                crv("SI"),
                hist("log2", "K H K1 K2 S C BE SI FI raw")
            ),
        ),
        c(
            "-G -p 3 -o log3 subj lh curv",
            &format!(
                "log3 {}",
                hist("log3", "K H K1 K2 S C BE SI FI raw norm scaled")
            ),
        ),
        // histograms
        c("-h 7 subj lh curv sulc", ""),
        c("-p 4 -i -0.5 -j 1 subj lh curv", ""),
        c("-h 5 -b 0.25 -i -1 subj lh curv", ""),
        c("-h 5 -b 100 subj lh curv", ""),
        c("-h 5 -b -1 subj lh curv", ""),
        c("-h 3 -q 4 subj lh curv", ""),
        c("-h 9 -q 0 subj lh curv", ""),
        c("-h 3 -q -1 -i -99 -j 99 subj lh sulc", ""),
        c("-h 5 -i 9 -j 8 subj lh curv", ""),
        // values of 1e7: the last bin's end a rounding error above the largest (FS-1634)
        c("-c 1234567 -i 0.3 -h 11 subj lh curv", ""),
        c("-c 1234567 -i 0.3 -h 10 subj lh curv", ""),
        c("-h 0 subj lh curv", ""),
        c("-help subj lh curv", ""),
        c("-h", ""),
        c("-p 0 subj lh curv", ""),
        c("-p -3 subj lh curv", ""),
        // averaged, scaled, stretched, normalized
        c(
            "-a 3 -c 2 -o log4 -h 3 subj lh curv",
            &format!(
                "log4 {}{}",
                crv("scaled norm"),
                hist("log4", "raw norm scaled")
            ),
        ),
        c(
            "-d -1 -e 1.5 -n -o log5 -h 4 subj lh curv",
            &format!(
                "log5 {}{}",
                crv("scaled norm"),
                hist("log5", "raw norm scaled")
            ),
        ),
        c("-d -1 --writeCurvatureFiles subj lh curv", &crv("scaled")),
        c("-n subj lh curv sulc", ""),
        c("--postScale 3 subj lh curv", ""),
        c("--vertexAreaWeigh -m -h 3 subj lh curv", ""),
        c("--vertexAreaNormalize -m subj lh curv", ""),
        c("--vertexAreaWeighFrac -m subj lh curv", ""),
        c("--vertexAreaNormalizeFrac -m -G subj lh", ""),
        c(
            "--vertexAreaNormalize --vertexAreaWeighFrac -m subj lh curv",
            "",
        ),
        // a label: a part, one vertex, none; its shares of the region
        c("-l part -m -h 3 subj lh curv", ""),
        c("-l part --regionalPercentages -G -p 2 subj lh", ""),
        c("-l subj/label/one -m -G subj lh curv", ""),
        c("-l none subj lh curv", ""),
        c("-l none -m -G subj lh", ""),
        c("-l far subj lh curv", ""),
        c("-l missing subj lh curv", ""),
        // the filters
        c("--lowPassFilter 1 -m subj lh curv sulc", ""),
        c("--highPassFilter 1 -h 3 -G subj lh", ""),
        c("--lowPassFilterGaussian 0.03 -m -G subj lh curv", ""),
        c("--highPassFilterGaussian -0.03 -G -m subj lh", ""),
        c(
            "--lowPassFilter 1 --filterLabel hits.label --regionalPercentages -l part subj lh curv",
            "hits.label",
        ),
        c("--filterLabel hits2 -G subj lh", "hits2.label"),
        // a vertex set to 0
        c("-z 5 -m subj lh curv", ""),
        c("-z 5 -m -G subj lh curv", ""),
        c("-z 5000 subj lh curv", ""),
        // values that are not finite, files that cannot be read
        c("-m -h 3 subj lh nan", ""),
        c("-n -m subj lh nan sulc", ""),
        c("-m subj lh inf", ""),
        c("subj lh curv short sulc", ""),
        c("subj lh missing", ""),
        c("subj rh curv", ""),
        c("-F inflated subj lh curv", ""),
        c("-F -x subj lh sulc", ""),
        c("-G -o nodir/log subj lh", ""),
        // the help, the version, options of no effect, the errors
        c("", ""),
        c("subj", ""),
        c("-u subj lh", ""),
        c("-?", ""),
        c("-v", ""),
        c("--version", ""),
        c("--help subj lh sulc", ""),
        c("-- -s 3 --bogus subj lh sulc", ""),
        c("-x subj lh", ""),
        c("- subj lh", ""),
    ];
    // options without their values
    for o in [
        "-o", "-l", "-F", "-a", "-c", "-d", "-e", "-s", "-p", "-b", "-i", "-j", "-z", "-q",
    ] {
        v.push(c(o, ""));
    }
    for o in ["low", "lowG", "high", "highG"] {
        let gaussian = if o.ends_with('G') { "Gaussian" } else { "" };
        v.push(c(
            &format!("--{}PassFilter{gaussian}", o.trim_end_matches('G')),
            "",
        ));
    }
    v.push(c("--postScale", ""));
    v.push(c("--filterLabel", ""));
    v
}

/// The cases FreeSurfer cannot be compared on: `-z` outside the surface's memory (FS-1627).
fn fix_cases() -> Vec<Case> {
    vec![c("-z -1 subj lh curv", ""), c("-z 482 subj lh curv", "")]
}

/// A label file of the vertices `vno` (their positions 0: the surface's are taken).
fn label(vno: &[i32]) -> Vec<u8> {
    let mut t = format!(
        "#!ascii label  , from subject subj vox2ras=TkReg\n{}\n",
        vno.len()
    );
    for v in vno {
        t.push_str(&format!("{v}  1.000  2.000  3.000 0.0000000000\n"));
    }
    t.into_bytes()
}

fn write_inputs(dir: &Path) {
    use ball::{boundary, corners, triangle_file};
    let surf = dir.join("subj").join("surf");
    let labels = dir.join("subj").join("label");
    std::fs::create_dir_all(&surf).expect("a folder");
    std::fs::create_dir_all(&labels).expect("a folder");
    let w = |name: &str, b: &[u8]| std::fs::write(surf.join(name), b).expect("written");
    let (v, f) = boundary(&ball::ball());
    assert_eq!(v.len(), 482, "the ball's vertices (fix_cases' -z)");
    w("lh.smoothwm", &triangle_file(&corners(&v, true), &f));
    w("lh.ball", &triangle_file(&corners(&v, false), &f));
    let curv = maps::curvature(v.len(), f.len(), -1.25);
    w("lh.curv", &curv);
    w("lh.sulc", &maps::curvature(v.len(), f.len(), -2.0));
    w("lh.short", &maps::curvature(v.len() - 3, f.len(), 0.5));
    let with = |at: usize, bits: u32| {
        let mut b = curv.clone();
        b[15 + 4 * at..19 + 4 * at].copy_from_slice(&bits.to_be_bytes());
        b
    };
    w("lh.nan", &with(9, 0x7fc0_0000));
    w("lh.inf", &with(9, 0x7f80_0000));
    let part: Vec<i32> = (1..200).filter(|k| k % 3 != 0).collect();
    for (name, vno) in [
        ("part", part),
        ("one", vec![7]),
        ("none", vec![]),
        ("far", vec![-1]),
    ] {
        std::fs::write(labels.join(format!("{name}.label")), label(&vno)).expect("written");
    }
}
