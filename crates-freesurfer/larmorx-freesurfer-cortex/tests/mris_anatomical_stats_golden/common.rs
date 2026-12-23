// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mris_anatomical_stats`' golden cases: a subject whose white surface is the ball of
//! `tests/shared/ball.rs` moved to a sphere and whose pial surface is that sphere a half larger,
//! with a thickness file, annotations (with every kind of name, without a colour table), labels,
//! small volumes and a cached `brainvol.stats`; a second one without the cache (its volumes
//! counted). The program run on them (recon-all's calls, every option, the help, the failures).
#![allow(dead_code)]

use std::path::Path;

#[path = "../shared/ball.rs"]
mod ball;
#[path = "../shared/golden.rs"]
pub mod golden;
#[path = "../shared/maps.rs"]
mod maps;
#[path = "../shared/subject.rs"]
mod subject;

use golden::{Case, Golden, c};

/// The program's cases.
pub const GOLDEN: Golden = Golden {
    run: larmorx_freesurfer_cortex::mris_anatomical_stats::main::run,
    env: &[
        ("OMP_NUM_THREADS", "1"),
        ("USER", "golden"),
        ("SUBJECTS_DIR", "."),
    ],
    port_env: &[],
    volatile: &[
        "Time ",
        "exec_time_sec ",
        "# CreationTime ",
        "# sysname ",
        "# hostname ",
        "# machine ",
        "# user ",
        "# AnnotationFileTimeStamp ",
    ],
    inputs: write_inputs,
    cases,
    fix_cases,
};

fn cases() -> Vec<Case> {
    let mut v = vec![
        // recon-all's calls: the cortex's measures, an annotation, its colour table
        c(
            "-no-th3 -mgz -cortex subj/label/lh.cortex.label -f t1 -b -a subj/label/lh.parts.annot -c c1 subj lh white",
            "t1 c1",
        ),
        c(
            "-no-th3 -mgz -cortex subj/label/lh.cortex.label -f t2 -b -a subj/label/lh.parts.annot -c c2 subj lh pial",
            "t2 c2",
        ),
        c("-no-th3 -mgz -f t3 -b -a parts.annot subj lh white", "t3"),
        // the vertices' volumes between the surfaces, by default
        c("subj lh", ""),
        c("-th3 -a parts.annot -f t4 -noglobal subj lh mid", "t4"),
        c("-TH3 -b subj lh pial", ""),
        // the whole surface
        c("-no-th3 -f t5 subj lh", "t5"),
        c("-no-th3 -white pial -pial white subj lh mid", ""),
        // the brain's volumes counted, and kept for the next run
        c("-no-th3 -f t6 fresh lh", "t6 fresh/stats/brainvol.stats"),
        c("-no-th3 -f t6 bare lh", "t6 bare/stats/brainvol.stats"),
        // a label: the subject's, a path; a point beyond the surface, no such label
        c("-l lh.part.label -f t7 -log l7 subj lh", "t7 l7"),
        c("-l ./subj/label/lh.part.label -no-th3 -f t8 subj lh", "t8"),
        c("-l lh.part -f t9 subj lh", "t9"),
        c("-l lh.beyond.label subj lh", ""),
        c("-l lh.none.label -no-th3 subj lh", ""),
        c(
            "-l lh.part.label -a parts.annot -no-th3 -f t10 subj lh",
            "t10",
        ),
        // the log: of the whole surface
        c("-log l1 -no-th3 subj lh", "l1"),
        c("-log l2 -noheader -b -no-th3 subj lh", "l2"),
        c("-log nodir/l -no-th3 subj lh", ""),
        // the thickness: smoothed, another file, a range (FS-1638), none (FS-1636)
        c("-nsmooth 3 -no-th3 subj lh", ""),
        c("-nsmooth 0 -t other -no-th3 subj lh", ""),
        c("-i 1 2.5 -no-th3 -a parts.annot subj lh", ""),
        c("-t missing -no-th3 subj lh", ""),
        // the annotation: missing, without a colour table (FS-1641), its table not written
        c("-a missing.annot -no-th3 subj lh", ""),
        c("-a bare.annot -no-th3 subj lh", ""),
        c("-a parts.annot -c nodir/c -no-th3 subj lh", ""),
        // the cross-check
        c(
            "-crosscheck -cortex subj/label/lh.cortex.label -a parts.annot -f t12 -no-th3 subj lh",
            "t12",
        ),
        c(
            "-crosscheck -cortex subj/label/lh.part.label -a parts.annot -f t13 -no-th3 subj lh",
            "t13",
        ),
        c("-crosscheck -no-th3 -f t14 subj lh mid", "t14"),
        // the histogram, which holds nothing
        c("-h h1 -no-th3 subj lh", "h1"),
        c("-m aseg -h h2 -no-th3 subj lh", "h2"),
        c("-h h3 -COR -no-th3 subj lh", "h3"),
        c("-h h4 -m missing -no-th3 subj lh", "h4"),
        // the subjects folder, the removed option, the usage (which goes on)
        c("-sdir . -no-th3 subj lh", ""),
        c("-suffix x -u -no-th3 subj lh", ""),
        // files that are missing
        c("none lh", ""),
        c("subj rh", ""),
        c("subj lh inflated", ""),
        c("half lh mid", ""),
        c("half lh", ""),
        c("-pial missing -no-th3 subj lh", ""),
        c("-white missing -no-th3 subj lh", ""),
        c("-no-th3 -f nodir/t subj lh", ""),
        c("-no-th3 -f t15 half lh mid", "t15"),
        c("-cortex missing.label subj lh", ""),
        // the help, the version, the errors
        c("", ""),
        c("subj", ""),
        c("subj lh white more", ""),
        c("--help", ""),
        c("--usage", ""),
        c("--version", ""),
        c("---version", ""),
        c("-?", ""),
        c("-x subj lh", ""),
        c("- subj lh", ""),
    ];
    // options without their values: the help, or a crash (FS-1635)
    for o in [
        "-t", "-l", "-m", "-h", "-a", "-c", "-f", "-log", "-white", "-pial", "-suffix", "-nsmooth",
        "-sdir", "-cortex", "-i", "-i 2",
    ] {
        v.push(c(o, ""));
    }
    v
}

/// The cases FreeSurfer cannot be compared on: a log of more than one structure (FS-1637: it
/// crashes or aborts, as its memory falls), surfaces and volumes of different sizes (FS-1639),
/// `-v` without its value (no official run passes `-v`).
fn fix_cases() -> Vec<Case> {
    vec![
        c("-log l3 -no-th3 -a parts.annot -f t11 subj lh", "l3 t11"),
        c("odd lh", ""),
        c("-no-th3 -f p1 odd lh", "p1 odd/stats/brainvol.stats"),
        c("-v", ""),
    ]
}

fn write_inputs(dir: &Path) {
    use ball::{boundary, corners, triangle_file};
    let (v, f) = boundary(&ball::ball());
    let round = corners(&v, true);
    let scaled = |by: f32| -> Vec<[f32; 3]> { round.iter().map(|p| p.map(|x| x * by)).collect() };
    let white = triangle_file(&round, &f);
    let pial = triangle_file(&scaled(1.5), &f);
    let names = [
        ("unknown", 25, 5, 25),
        ("frontal", 25, 100, 40),
        ("corpuscallosum", 120, 70, 50),
        ("a/temporal", 100, 25, 0),
        ("Medial_wall", 25, 25, 25),
        ("insula", 255, 192, 32),
        ("Unknown", 1, 2, 3),
    ];
    let n = v.len();
    // structures of different sizes, one unused, some vertices without one
    let of = |k: usize| match k % 13 {
        0 => None,
        1..=4 => Some(1),
        5 => Some(2),
        6..=8 => Some(3),
        9 => Some(4),
        10 => Some(0),
        11 => Some(6),
        _ => Some(5),
    };
    let parts = subject::annotation(n, &names, of, true);
    let bare = subject::annotation(n, &names, of, false);
    let cortex: Vec<i32> = (0..n)
        .filter(|&k| matches!(of(k), Some(1 | 3 | 5)))
        .map(|k| k as i32)
        .collect();
    let part: Vec<i32> = (1..200).filter(|k| k % 3 != 0).collect();
    let value =
        |c: i32, r: i32, s: i32| subject::LABELS[((7 * c + 5 * r + 3 * s + c * s) % 32) as usize];
    let ribbon = |c: i32, r: i32, s: i32| [0u8, 2, 3, 41, 42][((c + 2 * r + 3 * s) % 5) as usize];
    let dims = [16, 12, 10];
    for (name, size) in [
        ("subj", 1.0f32),
        ("fresh", 1.5),
        ("bare", 1.0),
        ("half", 1.0),
        ("odd", 1.0),
    ] {
        let base = dir.join(name);
        for d in ["surf", "label", "stats", "mri/transforms"] {
            std::fs::create_dir_all(base.join(d)).expect("a folder");
        }
        let w = |file: &str, b: &[u8]| std::fs::write(base.join(file), b).expect("written");
        w("surf/lh.mid", &triangle_file(&scaled(1.25), &f));
        w(
            "mri/transforms/talairach.xfm",
            subject::TALAIRACH.as_bytes(),
        );
        if name == "half" {
            // (the surface asked for alone)
            continue;
        }
        w("surf/lh.white", &white);
        w("surf/rh.white", &white);
        w("surf/rh.pial", &pial);
        if name == "odd" {
            let mut fewer = f.clone();
            let last = n as i32 - 1;
            fewer.retain(|t| !t.contains(&last));
            w(
                "surf/lh.pial",
                &triangle_file(&scaled(1.5)[..n - 1], &fewer),
            );
        } else {
            w("surf/lh.pial", &pial);
        }
        w("surf/lh.thickness", &maps::curvature(n, f.len(), 0.5));
        w("surf/lh.other", &maps::curvature(n, f.len(), 1.0));
        w("label/lh.parts.annot", &parts);
        w("label/lh.bare.annot", &bare);
        w("label/lh.cortex.label", &subject::label(&cortex));
        w("label/lh.part.label", &subject::label(&part));
        w("label/lh.beyond.label", &subject::label(&[3, n as i32]));
        w(
            "mri/brainmask.mgz",
            &subject::mgh_u8(dims, size, |c, r, _| (c + r) as u8 % 3),
        );
        if name == "odd" {
            w(
                "mri/aseg.presurf.mgz",
                &subject::mgh_u8([18, 12, 11], size, value),
            );
        } else if name == "fresh" {
            w("mri/aseg.presurf.mgz", &subject::mgh_u8(dims, size, value));
        } else {
            w("mri/aseg.mgz", &subject::mgh_u8(dims, size, value));
            w(
                "mri/T1.mgz",
                &subject::mgh_u8(dims, size, |c, r, s| (c * r + s) as u8),
            );
        }
        if name != "bare" {
            w("mri/ribbon.mgz", &subject::mgh_u8(dims, size, ribbon));
        }
        if name == "subj" {
            w("stats/brainvol.stats", subject::brainvol().as_bytes());
        }
    }
}
