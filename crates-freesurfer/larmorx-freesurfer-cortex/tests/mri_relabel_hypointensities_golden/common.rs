// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mri_relabel_hypointensities`' golden cases: a segmentation of 2 mm voxels with both cortices, the
//! three hypointensities' labels and others mixed through it, and white surfaces made with exact
//! arithmetic (the ball of `tests/shared/ball.rs`, 5 times larger, 4 times): voxels near their
//! vertices and voxels deep inside, without a vertex near. The program run on them (recon-all's call,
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
    run: larmorx_freesurfer_cortex::mri_relabel_hypointensities::main::run,
    env: &[("OMP_NUM_THREADS", "1"), ("USER", "golden")],
    port_env: &[],
    volatile: &[],
    inputs: write_inputs,
    cases,
    fix_cases,
};

fn cases() -> Vec<Case> {
    vec![
        // recon-all's call; one hemisphere; none
        c("aseg.mgh surf o1.mgh", "o1.mgh"),
        c("-lh aseg.mgh surf o2.mgh", "o2.mgh"),
        c("-RH-only aseg.mgh surf/ o3.mgh", "o3.mgh"),
        c("-lh-only -rh aseg.mgh surf o4.mgh", "o4.mgh"),
        c(
            "-debug_voxel 3 4 5 -lh aseg.mgh small o5.mgh more",
            "o5.mgh",
        ),
        // missing files
        c("aseg.mgh none o6.mgh", "o6.mgh"),
        c("aseg.mgh half o6.mgh", "o6.mgh"),
        c("-lh aseg.mgh half o7.mgh", "o7.mgh"),
        // the help, the version, the errors
        c("", ""),
        c("aseg.mgh", ""),
        c("-?", ""),
        c("-u aseg.mgh surf o8.mgh", ""),
        c("--help", ""),
        c("--version", ""),
        c("---version a b", ""),
        c("-x aseg.mgh surf o8.mgh", ""),
        c("-debug_voxel", ""),
        c("-debug_voxel 1", ""),
        c("-debug_voxel 1 2", ""),
    ]
}

/// The cases FreeSurfer cannot be compared on: none.
fn fix_cases() -> Vec<Case> {
    Vec::new()
}

fn write_inputs(dir: &Path) {
    use ball::{boundary, corners, triangle_file};
    let (v, f) = boundary(&ball::ball());
    let round = corners(&v, true);
    let surface = |by: f32, to: f32| {
        let p: Vec<[f32; 3]> = round
            .iter()
            .map(|p| [p[0] * by + to, p[1] * by, p[2] * by])
            .collect();
        triangle_file(&p, &f)
    };
    for (folder, by, sides) in [
        ("surf", [5.0, 4.0], ["lh", "rh"].as_slice()),
        ("small", [2.0, 1.0], &["lh", "rh"]),
        ("half", [5.0, 4.0], &["lh"]),
    ] {
        std::fs::create_dir_all(dir.join(folder)).expect("a folder");
        for (hemi, by) in sides.iter().zip(by) {
            let to = if *hemi == "lh" { -3.0 } else { 6.0 };
            std::fs::write(
                dir.join(folder).join(format!("{hemi}.white")),
                surface(by, to),
            )
            .expect("written");
        }
    }
    let labels = [3u8, 42, 77, 3, 42, 2, 78, 3, 0, 42, 79, 41];
    let aseg = subject::mgh_u8([28, 26, 24], 2.0, |c, r, s| {
        labels[((c + 3 * r + 5 * s + (c * r) / 7) % 12) as usize]
    });
    std::fs::write(dir.join("aseg.mgh"), aseg).expect("written");
}
