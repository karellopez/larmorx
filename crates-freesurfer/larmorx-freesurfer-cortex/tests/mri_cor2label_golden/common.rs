// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mri_cor2label`'s golden cases: a small volume of labels and one of values (some negative, one
//! not a number), and overlays of the surface of a subject (the ball of `tests/shared/ball.rs`): a
//! patch with holes and an island, a probability, an area. The program run on them (label-cortex's
//! call, every option, the failures; a volume that is missing is in the probe's `--extra`: its
//! message holds the whole path).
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
    run: larmorx_freesurfer_cortex::mri_cor2label::main::run,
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

fn cases() -> Vec<Case> {
    let l = |s: &str| c(&format!("{s} --l ./o.label"), "o.label");
    let s = |tail: &str| l(&format!("--i patch.mgh --surf subj lh --id 1 {tail}"));
    let mut v = vec![
        // label-cortex's call
        c(
            "--i patch.mgh --l ./o.label --surf-path subj/surf/lh.white --id 1 --thresh 0.5",
            "o.label",
        ),
        // a volume: a label, a threshold, the values
        l("--i labels.mgh --id 3"),
        l("--c labels.mgh --id 7 --v o.txt"),
        c("--i labels.mgh --id 3 --v o.txt", "o.txt"),
        c("--i coarse.mgh --id 3 --v o.txt", "o.txt"),
        l("--i values.mgh --id 1"),
        l("--i values.mgh --id 0"),
        l("--i values.mgh --thresh 1.5"),
        l("--i values.mgh --thresh none"),
        l("--i values.mgh --stat"),
        l("--i labels.mgh --id 5 --verbose --synthlabel"),
        l("--i labels.mgh --id 99"),
        c("--i labels.mgh --id 99 --v o.txt", "o.txt"),
        c("--i labels.mgh --id 3 --l o", "o.label o"),
        // a surface
        s(""),
        s("--m mask.mgh 7"),
        l("--i patch.mgh --surf subj lh pial --id 1"),
        l("--i patch.mgh --surf subj lh --thresh 0.5"),
        l("--i prob.mgh --surf subj lh --stat --sd ."),
        s("--dilate 2"),
        s("--erode 1"),
        s("--dilate 2 --erode 1"),
        s("--ring 2"),
        s("--ring 1 --dilate 1 --erode 2 --remove-holes-islands"),
        s("--remove-holes-islands"),
        s("--dilate -1 --erode -2 --ring -3"),
        c(
            "--i patch.mgh --surf subj lh --id 1 --l made --ring 2 --m mask.mgh 1",
            "subj/label/made.label mask.mgh",
        ),
        l("--i prob.mgh --surf subj lh --opt 40 0.05 area.mgh"),
        l("--i prob.mgh --opt 40 0.05 area.mgh --surf-path subj/surf/lh.pial"),
        l("--i prob.mgh --surf subj lh --opt 1e9 0.3 area.mgh --verbose"),
        // the failures
        l("--i labels.mgh --surf subj lh --id 3"),
        l("--i patch.mgh --surf nobody lh --id 1"),
        l("--i patch.mgh --surf subj lh gone --id 1"),
        l("--i patch.mgh --surf-path gone --id 1"),
        c("--i labels.mgh --id 3 --v no/o.txt", ""),
        c("--i labels.mgh --id 3 --l no/o.label", ""),
        c(
            "--i patch.mgh --surf subj lh --id 1 --l ./o.label --m no/mask.mgh 2",
            "o.label",
        ),
        c("--id 3 --l ./o.label", ""),
        c("--i labels.mgh --id 3", ""),
        c("--i labels.mgh --l ./o.label", ""),
        c("--i labels.mgh --l ./o.label --id -1", ""),
        c("--i labels.mgh --l ./o.label --id 2 --stat", ""),
        l("--i labels.mgh --id 3 --dilate 1"),
        l("--i labels.mgh --id 3 --erode 1"),
        l("--i labels.mgh --id 3 --remove-holes-islands"),
        l("--i labels.mgh --id 3 --ring 1"),
        l("--i labels.mgh --id 3 --m mask.mgh 1"),
        // --surf-path after options of other numbers of values
        c("--stat --surf-path subj/surf/lh.white", ""),
        c(
            "--i patch.mgh --l ./o.label --m mask.mgh 3 --surf-path subj/surf/lh.white --thresh 0.5",
            "o.label mask.mgh",
        ),
        c(
            "--i patch.mgh --l ./o.label --id 1 --opt 40 0.2 area.mgh --surf-path subj/surf/lh.white --dilate 1",
            "o.label",
        ),
        c("--surf-path", ""),
        c("--i patch.mgh --id 1 --l ./o.label --surf subj", "o.label"),
        // the usage, the help, the version, the errors
        c("", ""),
        c("--HELP", ""),
        c("--version", ""),
        c("--Version", ""),
        c("--x", ""),
        c("x", ""),
    ];
    for (option, n) in [
        ("--c", 1),
        ("--i", 1),
        ("--l", 1),
        ("--m", 1),
        ("--m x", 1),
        ("--v", 1),
        ("--id", 1),
        ("--thresh", 1),
        ("--surf", 1),
        ("--sd", 1),
        ("--opt 1 2", 1),
        ("--dilate", 1),
        ("--erode", 1),
        ("--ring", 1),
    ] {
        v.extend((0..n).map(|_| c(option, "")));
    }
    v
}

/// The cases FreeSurfer cannot be compared on: a search without an end, `--surf-path` as the first
/// option, a map smaller than the input (FS-1959, FS-1955).
fn fix_cases() -> Vec<Case> {
    vec![
        c(
            "--i prob.mgh --l ./o.label --surf subj lh --opt 40 0 area.mgh",
            "o.label",
        ),
        c(
            "--i prob.mgh --l ./o.label --surf subj lh --opt 40 0.1 labels.mgh",
            "o.label",
        ),
        c(
            "--surf-path subj/surf/lh.white --i patch.mgh --l ./o.label --id 1",
            "o.label",
        ),
    ]
}

fn write_inputs(dir: &Path) {
    let (v, f) = ball::boundary(&ball::ball());
    let round = ball::corners(&v, true);
    let surface = |by: f32| {
        let p: Vec<[f32; 3]> = round.iter().map(|p| p.map(|x| x * by)).collect();
        ball::triangle_file(&p, &f)
    };
    for d in ["subj/surf", "subj/label"] {
        std::fs::create_dir_all(dir.join(d)).expect("a folder");
    }
    let w = |file: &str, b: &[u8]| std::fs::write(dir.join(file), b).expect("written");
    w("subj/surf/lh.white", &surface(1.0));
    w("subj/surf/lh.pial", &surface(1.5));
    let label = |c: i32, r: i32, s: i32| ((5 * c + 3 * r + 7 * s) % 11) as u8;
    w("labels.mgh", &subject::mgh_u8([9, 7, 5], 1.0, label));
    w("coarse.mgh", &subject::mgh_u8([9, 7, 5], 1.5, label));
    w(
        "values.mgh",
        &subject::mgh_f32([6, 5, 4], |c, r, s| {
            if (c, r, s) == (2, 2, 2) {
                return f32::from_bits(0x7fc0_0000);
            }
            ((7 * c + 5 * r + 3 * s) % 19) as f32 / 4.0 - 1.5
        }),
    );
    let n = v.len() as i32;
    // on the upper half: a patch with holes, and islands below it
    let patch = |k: i32| {
        let [x, y, z] = round[k as usize];
        let inside = z > 1.0 && !(x * x + y * y < 4.0) && !(x > 2.0 && y > 1.5);
        let island = z < -4.0 && x > 0.0;
        f32::from(u8::from(inside || island))
    };
    let prob = |k: i32| {
        let [_, y, z] = round[k as usize];
        ((z + 5.0) / 10.0 + (y + 5.0) / 40.0).min(1.0)
    };
    w(
        "patch.mgh",
        &subject::mgh_f32([n, 1, 1], |k, _, _| patch(k)),
    );
    w("prob.mgh", &subject::mgh_f32([n, 1, 1], |k, _, _| prob(k)));
    w(
        "area.mgh",
        &subject::mgh_f32([n, 1, 1], |k, _, _| 0.25 + (k % 5) as f32 / 8.0),
    );
}
