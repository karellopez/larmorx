// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mri_segstats`' golden cases of the brain volume statistics computed from a subject's surfaces
//! and volumes (queue item 3.5-36: no `stats/brainvol.stats`, or `--no-cached`; the program itself
//! is `larmorx-freesurfer-volumes`', with its own golden cases): the ball of
//! `tests/shared/ball.rs` moved to a sphere, a segmentation of every kind of label the statistics
//! tell apart, a ribbon, and one file missing in each of the other subjects.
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
    run: larmorx_freesurfer_volumes::mri_segstats::main::run,
    env: &[
        ("OMP_NUM_THREADS", "1"),
        ("USER", "golden"),
        ("SUBJECTS_DIR", "."),
    ],
    port_env: &[],
    volatile: &[
        "cwd ",
        "sysname ",
        "hostname ",
        "machine ",
        "user ",
        "# CreationTime",
        "# sysname",
        "# hostname",
        "# machine",
        "# user",
        "*TimeStamp",
    ],
    inputs: write_inputs,
    cases,
    fix_cases,
};

/// The files a subject needs, and the one the subject `no-<k>` lacks.
const FILES: [&str; 9] = [
    "surf/lh.white",
    "surf/rh.white",
    "surf/lh.pial",
    "surf/rh.pial",
    "mri/brainmask.mgz",
    "mri/aseg.presurf.mgz",
    "mri/ribbon.mgz",
    "mri/transforms/talairach.xfm",
    "mri/aseg.mgz",
];

/// Every measure of the statistics, on the subject's segmentation.
const ALL: &str = "--seg seg.mgz --brainmask mask.mgz --surf-wm-vol --surf-ctx-vol --totalgray \
                   --subcortgray --supratent --brain-vol-from-seg --etiv";

fn cases() -> Vec<Case> {
    let mut v = vec![
        // no cache: computed, and written for the next run
        c(
            &format!("{ALL} --subject fresh --sum s1.stats"),
            "s1.stats fresh/stats/brainvol.stats",
        ),
        // the voxels' volume
        c(
            &format!("{ALL} --subject coarse --sum s2.stats"),
            "s2.stats coarse/stats/brainvol.stats",
        ),
        // `--no-cached`: without a cache (none is written), and beside one with other numbers
        c(
            &format!("{ALL} --no-cached --subject fresh --sum s3.stats"),
            "s3.stats fresh/stats/brainvol.stats",
        ),
        c(
            &format!("{ALL} --no-cached --subject cached --sum s4.stats"),
            "s4.stats cached/stats/brainvol.stats",
        ),
        c(
            &format!("{ALL} --subject cached --sum s5.stats"),
            "s5.stats",
        ),
        // one measure each
        c(
            "--seg seg.mgz --surf-wm-vol --subject fresh --sum s6.stats --no-cached",
            "s6.stats",
        ),
        c(
            "--seg seg.mgz --subcortgray --subject fresh --sum s7.stats --no-cached",
            "s7.stats",
        ),
        c(
            "--seg seg.mgz --supratent --subject fresh --sum s8.stats --no-cached",
            "s8.stats",
        ),
        // (`--totalgray` alone does not ask for the statistics)
        c(
            "--seg seg.mgz --totalgray --subject fresh --sum s9.stats",
            "s9.stats fresh/stats/brainvol.stats",
        ),
        // the folder for the cache is missing
        c(
            "--seg seg.mgz --surf-wm-vol --subject nostats --sum s10.stats",
            "s10.stats",
        ),
        // the segmentation under its other names
        c(
            "--seg seg.mgz --surf-ctx-vol --subject long --sum s11.stats",
            "s11.stats long/stats/brainvol.stats",
        ),
        c(
            "--seg seg.mgz --surf-ctx-vol --subject noaseg --sum s12.stats",
            "s12.stats noaseg/stats/brainvol.stats",
        ),
        // the table names another subjects folder
        c(
            "--sd ./fresh/.. --seg seg.mgz --brain-vol-from-seg --subject fresh --sum s13.stats",
            "s13.stats fresh/stats/brainvol.stats",
        ),
        // the surfaces read twice: the Euler numbers before
        c(
            "--seg seg.mgz --surf-wm-vol --euler --subject fresh --sum s14.stats --no-cached",
            "s14.stats",
        ),
    ];
    for k in 0..FILES.len() {
        let sum = format!("n{k}.stats");
        v.push(c(
            &format!("--seg seg.mgz --surf-wm-vol --subject no-{k} --sum {sum}"),
            &format!("{sum} no-{k}/stats/brainvol.stats"),
        ));
        v.push(c(
            &format!("--seg seg.mgz --surf-wm-vol --no-cached --subject no-{k} --sum {sum}"),
            &format!("{sum} no-{k}/stats/brainvol.stats"),
        ));
    }
    v
}

/// The cases FreeSurfer cannot be compared on: a brain mask smaller than the segmentation
/// (FS-1639).
fn fix_cases() -> Vec<Case> {
    vec![c(
        "--seg seg.mgz --brain-vol-from-seg --subject small --sum f1.stats",
        "f1.stats small/stats/brainvol.stats",
    )]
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
    // (another segmentation in `aseg.mgz`: which of the two is read shows)
    let other = |c: i32, r: i32, s: i32| value(c, r, (s + 1) % 10);
    let ribbon = |c: i32, r: i32, s: i32| [0u8, 2, 3, 41, 42][((c + 2 * r + 3 * s) % 5) as usize];
    let mask = |c: i32, r: i32, _: i32| (c + r) as u8 % 3;
    let mut names: Vec<String> = [
        "fresh", "coarse", "cached", "nostats", "small", "long", "noaseg",
    ]
    .map(str::to_owned)
    .to_vec();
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
            surface(1.0),
            surface(1.0),
            surface(1.5),
            surface(1.25),
            subject::mgh_u8(masked, size, mask),
            subject::mgh_u8(dims, size, value),
            subject::mgh_u8(dims, size, ribbon),
            subject::TALAIRACH.as_bytes().to_vec(),
            subject::mgh_u8(dims, size, other),
        ];
        for (k, (file, b)) in FILES.iter().zip(contents).enumerate() {
            let left_out = match name.as_str() {
                "long" | "noaseg" => k == 5 || k == 8,
                _ => *name == format!("no-{k}"),
            };
            if !left_out {
                std::fs::write(base.join(file), b).expect("written");
            }
        }
        if name == "long" {
            let b = subject::mgh_u8(dims, size, value);
            std::fs::write(base.join("mri/aseg.long.mgz"), b).expect("written");
        }
        if name == "cached" {
            std::fs::write(base.join("stats/brainvol.stats"), subject::brainvol())
                .expect("written");
        }
        for h in ["lh", "rh"] {
            std::fs::write(base.join(format!("surf/{h}.orig.nofix")), surface(1.0))
                .expect("written");
        }
    }
    std::fs::write(dir.join("seg.mgz"), subject::mgh_u8(dims, 1.0, value)).expect("written");
    std::fs::write(dir.join("mask.mgz"), subject::mgh_u8(dims, 1.0, mask)).expect("written");
}
