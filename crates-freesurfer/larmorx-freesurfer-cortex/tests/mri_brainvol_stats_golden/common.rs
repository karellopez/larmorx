// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mri_brainvol_stats`' golden cases: subjects whose surfaces are the ball of
//! `tests/shared/ball.rs` moved to a sphere (the pial ones a half and a quarter larger), whose
//! segmentation holds every kind of label the statistics tell apart (voxels of 1 mm^3, of 1.5
//! mm^3), and one file missing in each of the others. The program run on them (recon-all's call,
//! the options, the failures).
#![allow(dead_code)]

use std::path::Path;

#[path = "../shared/ball.rs"]
mod ball;
#[path = "../shared/golden.rs"]
pub mod golden;
#[path = "../shared/subject.rs"]
mod subject;

use golden::{Case, Golden, c};

/// The program's cases.
pub const GOLDEN: Golden = Golden {
    run: larmorx_freesurfer_cortex::mri_brainvol_stats::main::run,
    env: &[
        ("OMP_NUM_THREADS", "1"),
        ("USER", "golden"),
        ("SUBJECTS_DIR", "."),
    ],
    // (the official program reads its own `ASegStatsLUT.txt`, whose labels are these)
    port_env: &[("FREESURFER_HOME", "home")],
    volatile: &[],
    inputs: write_inputs,
    cases,
    fix_cases,
};

/// The files a subject needs, and the one the subject `no-<k>` lacks.
const FILES: [&str; 7] = [
    "mri/aseg.mgz",
    "surf/lh.white",
    "surf/rh.white",
    "surf/lh.pial",
    "surf/rh.pial",
    "mri/brainmask.mgz",
    "mri/transforms/talairach.xfm",
];

fn cases() -> Vec<Case> {
    let mut v = vec![
        // recon-all's call; the voxels' volume
        c("--subject subj", "subj/stats/brainvol.stats"),
        c("-s coarse", "coarse/stats/brainvol.stats"),
        c("--sd . --subject subj", "subj/stats/brainvol.stats"),
        // the folder for the file is missing
        c("--subject nostats", ""),
        c("--sd nodir --subject subj", ""),
        // the parser's answers
        c("", ""),
        c("subj", ""),
        c("--subject", ""),
        c("--subject subj more", ""),
        c("--subject subj --sd", ""),
        c("--subject subj --keep", ""),
        c("--help", ""),
        c("--version", ""),
    ];
    for k in 0..FILES.len() {
        v.push(c(&format!("--subject no-{k}"), ""));
    }
    v
}

/// The cases FreeSurfer cannot be compared on: a brain mask smaller than the segmentation
/// (FS-1639).
fn fix_cases() -> Vec<Case> {
    vec![c("--subject small", "small/stats/brainvol.stats")]
}

fn write_inputs(dir: &Path) {
    use ball::{boundary, corners, triangle_file};
    let (v, f) = boundary(&ball::ball());
    let round = corners(&v, true);
    let surface = |by: f32| {
        let p: Vec<[f32; 3]> = round.iter().map(|p| p.map(|x| x * by)).collect();
        triangle_file(&p, &f)
    };
    let dims = [16, 12, 10];
    let value =
        |c: i32, r: i32, s: i32| subject::LABELS[((7 * c + 5 * r + 3 * s + c * s) % 32) as usize];
    let mask = |c: i32, r: i32, _: i32| (c + r) as u8 % 3;
    let mut names = vec![
        "subj".to_owned(),
        "coarse".to_owned(),
        "nostats".to_owned(),
        "small".to_owned(),
    ];
    names.extend((0..FILES.len()).map(|k| format!("no-{k}")));
    for name in &names {
        let base = dir.join(name);
        for d in ["surf", "mri/transforms", "stats"] {
            if d != "stats" || name != "nostats" {
                std::fs::create_dir_all(base.join(d)).expect("a folder");
            }
        }
        let size = if name == "coarse" { 1.5 } else { 1.0 };
        let masked = if name == "small" { [16, 12, 8] } else { dims };
        let contents = [
            subject::mgh_u8(dims, size, value),
            surface(1.0),
            surface(1.0),
            surface(1.5),
            surface(1.25),
            subject::mgh_u8(masked, size, mask),
            subject::TALAIRACH.as_bytes().to_vec(),
        ];
        for (k, (file, b)) in FILES.iter().zip(contents).enumerate() {
            if *name != format!("no-{k}") {
                std::fs::write(base.join(file), b).expect("written");
            }
        }
    }
    std::fs::create_dir_all(dir.join("home")).expect("a folder");
    let named: String = subject::LABELS
        .iter()
        .filter(|&&l| subject::in_stats_table(l))
        .map(|l| format!("{l:<4} label-{l:<20} 1 2 3 0\n"))
        .collect();
    std::fs::write(dir.join("home").join("ASegStatsLUT.txt"), named).expect("written");
}
