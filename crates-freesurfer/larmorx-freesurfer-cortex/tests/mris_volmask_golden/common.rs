// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The golden cases of `mris_volmask`: a segmentation of 26 x 22 x 20 voxels and two hemispheres, each the
//! boundary of a ball of voxels rounded to quarter steps (`shared/ball.rs`) with a smaller copy as
//! the white surface; a second pair that crosses each other, with a volume geometry of its own. The
//! coordinates are exact, so the inputs are the same bytes everywhere. Shared by the test
//! `mris_volmask_golden` and the example `fs_volmask_golden`.

#[path = "../shared/ball.rs"]
mod ball;
#[path = "../shared/golden.rs"]
pub mod golden;

use golden::Golden;
use larmorx_freesurfer_cortex::mris_volmask::main as program;

/// The program's cases.
pub const GOLDEN: Golden = Golden {
    run: program::run,
    cases: CASES,
    inputs,
    mask,
};

const CASES: &[&[&str]] = &[
    // recon-all's call
    &[
        "--label_left_white",
        "2",
        "--label_left_ribbon",
        "3",
        "--label_right_white",
        "41",
        "--label_right_ribbon",
        "42",
        "--save_ribbon",
        "--parallel",
        "s",
    ],
    &[
        "--save_distance",
        "--cap_distance",
        "1.75",
        "--out_root",
        "x",
        "s",
    ],
    &[
        "--surf_white",
        "w2",
        "--surf_pial",
        "p2",
        "--save_distance",
        "--save_ribbon",
        "s",
    ],
    &["--lh-only", "--save_ribbon", "--save_distance", "s"],
    &["--edit_aseg", "s"],
    // the right hemisphere alone (FS-1698), both alone (FS-1699), a background label (FS-1900)
    &["--rh-only", "--save_ribbon", "s"],
    &["--lh-only", "--rh-only", "s"],
    &["--label_background", "5", "s"],
    // values out of range (FS-1902, FS-1903), missing (FS-1904), a surface not there (FS-1905)
    &["--label_left_white", "300", "s"],
    &["--cap_distance", "-1", "--save_distance", "s"],
    &["--sd"],
    &["--label_right_white"],
    &["--surf_pial", "nosuch", "s"],
    &["--save_ribbon"],
    &["--zz", "s"],
]; // fmt: skip

const DIMS: [i32; 3] = [26, 22, 20];

/// The seconds of the last line, and the order of the threads' lines.
fn mask(text: &str) -> String {
    let (mut out, mut block) = (String::new(), Vec::new());
    for l in text.split_inclusive('\n') {
        if l.starts_with("[thread ") {
            block.push(l);
            continue;
        }
        block.sort_unstable();
        out.extend(block.drain(..));
        out.push_str(if l.starts_with("mris_volmask took ") {
            "mris_volmask took T\n"
        } else {
            l
        });
    }
    block.sort_unstable();
    out.extend(block);
    out
}

/// A surface: the ball's boundary times `scale`, moved to `at`, with `tags` after its faces.
fn surface(scale: f32, at: [f32; 3], tags: &str) -> Vec<u8> {
    let (points, faces) = ball::boundary(&ball::ball());
    let v: Vec<[f32; 3]> = ball::corners(&points, true)
        .iter()
        .map(|p| std::array::from_fn(|i| p[i] * scale + at[i]))
        .collect();
    let mut b = ball::triangle_file(&v, &faces);
    if !tags.is_empty() {
        // TAG_OLD_USEREALRAS, TAG_OLD_SURF_GEOM
        b.extend_from_slice(&2i32.to_be_bytes());
        b.extend_from_slice(&0i32.to_be_bytes());
        b.extend_from_slice(&20i32.to_be_bytes());
        b.extend_from_slice(tags.as_bytes());
    }
    b
}

fn inputs() -> Vec<(String, Vec<u8>)> {
    let geometry = "valid = 1  # volume info valid\nfilename = golden.mgz\nvolume = 26 22 20\n\
                    voxelsize = 1.0 1.0 1.0\nxras   = -1.0 0.0 0.0\nyras   = 0.0 0.0 -1.0\n\
                    zras   = 0.0 1.0 0.0\ncras   = 0.5 0.0 -1.0\n";
    let mut out = Vec::new();
    for (hemi, x) in [("lh", -6.5f32), ("rh", 6.25)] {
        for (name, scale) in [("white", 0.625), ("pial", 1.0)] {
            out.push((
                format!("s/surf/{hemi}.{name}"),
                surface(scale, [x, 0.25, -0.5], ""),
            ));
        }
        for (name, scale) in [("w2", 1.0), ("p2", 1.25)] {
            let at = [x * 0.5, 1.0, 0.125 * x];
            out.push((
                format!("s/surf/{hemi}.{name}"),
                surface(scale, at, geometry),
            ));
        }
    }
    let [w, h, d] = DIMS;
    let mut v = Vec::new();
    for x in [1, w, h, d, 1, 0, 0] {
        v.extend_from_slice(&x.to_be_bytes());
    }
    v.extend_from_slice(&1i16.to_be_bytes());
    for x in [
        1.0f32, 1.0, 1.0, -1.0, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0,
    ] {
        v.extend_from_slice(&x.to_be_bytes());
    }
    v.resize(284, 0);
    for k in 0..d {
        for j in 0..h {
            for i in 0..w {
                let side = i >= w / 2;
                let c = [if side { 19 } else { 7 }, 11, 10];
                let r = (i - c[0]).pow(2) + (j - c[1]).pow(2) + (k - c[2]).pow(2);
                v.push(match (r, side) {
                    (0..=2, true) => 17, // a hippocampus
                    (0..=10, true) => 2,
                    (0..=40, true) => 3,
                    (0..=10, false) => 41,
                    (0..=40, false) => 42,
                    _ => u8::from((i + 3 * j + 5 * k) % 11 == 0) * 3,
                });
            }
        }
    }
    out.push(("s/mri/aseg.mgz".to_owned(), golden::gz(&v)));
    let table = "#No. Label Name:  R G B A\n0 Unknown 0 0 0 0\n2 White 245 245 245 0\n3 Cortex 205 62 78 0\n";
    out.push((
        "home/FreeSurferColorLUT.txt".to_owned(),
        table.as_bytes().to_vec(),
    ));
    out
}
