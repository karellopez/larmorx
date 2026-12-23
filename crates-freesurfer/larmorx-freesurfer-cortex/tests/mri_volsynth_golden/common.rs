// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mri_volsynth`'s golden cases (the program is `larmorx-freesurfer-volumes`', the shared inputs
//! this crate's): every distribution on small grids and on templates, every option, the failures.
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
    run: larmorx_freesurfer_volumes::mri_volsynth::main::run,
    env: &[
        ("OMP_NUM_THREADS", "1"),
        ("USER", "golden"),
        ("SUBJECTS_DIR", "."),
    ],
    port_env: &[],
    // (a seed from the clock: every other seed of the cases starts with another digit)
    volatile: &["seed 1"],
    inputs: write_inputs,
    cases,
    fix_cases,
};

fn cases() -> Vec<Case> {
    let mut v = Vec::new();
    let mut one = |args: &str, outputs: &str| v.push(c(args, outputs));
    let grid = "--dim 7 6 5 2 --seed 53 --o x.mgz";
    let temp = "--template t.mgz --seed 53 --o x.mgz";
    // the distributions, on a grid and on a template
    for pdf in [
        "gaussian",
        "uniform",
        "const",
        "sphere",
        "delta",
        "chi2",
        "z",
        "t",
        "tr",
        "F",
        "Fr",
        "voxcrs",
        "boundingbox",
        "checker",
        "grid",
        "cube",
        "sliceno",
        "indexno",
        "crs",
        "cp",
        "normal",
    ] {
        one(&format!("{grid} --pdf {pdf}"), "x.mgz");
        one(&format!("{temp} --pdf {pdf}"), "x.mgz");
    }
    for more in [
        "--gmean 3.5 --gstd 0.25",
        "--pdf const --val-a -2.5",
        "--pdf const --val-a x",
        "--pdf const --val-a nan",
        "--pdf sphere --radius 1.5 --val-a 7",
        "--pdf sphere --vox-radius 0",
        "--pdf sphere --mm-radius 2 --sphere-center 1 2 3",
        "--pdf delta --delta-crsf 1 2 3 1 --delta-val 4 --delta-val-off 0.5",
        "--pdf chi2 --dof 3",
        "--pdf chi2 --dof-den 31",
        "--pdf t --dof 1",
        "--pdf F --dof-num 5 --dof 30",
        "--pdf Fr --dof-num 5 --dof 30",
        "--pdf tr --dof 4",
        "--bb 1 1 1 2 3 1 --val-a 5 --val-b -1",
        "--bb -1 -1 -1 2 3 1",
        "--bb 1 1 1 -1 1 1",
        "--bb 9 1 1 1 1 1",
        "--bb 1 9 1 1 1 1",
        "--bb 1 1 9 1 1 1",
        "--bb 1 1 1 1 5 1",
        "--bb 1 1 1 1 1 4",
        "--grid 2 3 1 --val-a 9",
        "--cube 2.5 --val-a 3",
        "--cube 9",
        "--val-b .5",
        "--val-b 0.5 --pdf boundingbox",
        "--hsc 0.5 2",
        "--debug --hsc 0.5 2 --abs",
        "--abs --ABS",
        "--spike 1",
        "--spike 0",
        "--spike -3",
        "--fwhm 2",
        "--fwhm 2.5 --fft",
        "--fwhm 2.5 --fft --nogmnnorm",
        "--fwhm 2.5 --nogmnnorm",
        "--fwhm 0 --rescale",
        "--fwhm 2 --rescale",
        "--fwhm 2 --rescale --norescale --pdf z",
        "--fwhm 2 --rescale --pdf z",
        "--fwhm 2 --rescale --pdf chi2",
        "--fwhm 2 --rescale --pdf t",
        "--fwhm 2 --rescale --pdf tr",
        "--fwhm 2 --rescale --pdf F --dof-num 6",
        "--fwhm 2 --rescale --pdf F",
        "--fwhm 2 --rescale --pdf Fr",
        "--precision UCHAR --pdf const --val-a 3.6",
        "--precision short --gstd 1000",
        "--precision int --gstd 1000",
        "--precision Float",
        "--precision double",
        "--ctab colours.txt --pdf const",
        "--ctab missing.txt",
        "--tr 1500",
        "--TR 0",
        "--res 2 1.5 1 3",
        "--res 2 x 1 3",
        "--vox-size 2 1 1",
        "--vox-size 2 1 1 9",
        "--c_ras 1 2 3",
        "--cdircos 0 1 0 --rdircos 0 0 1 --sdircos 1 0 0 --p0 1 2 3",
        "--nframes 1",
        "--nframes 3",
        "--nframes 0",
        "--sum2 s.txt",
        "--sum2 s.txt --fwhm 2",
        "--sum2 nodir/s.txt",
        "--seedfile seed.txt",
        "--seedfile nodir/seed.txt",
        "--no-output",
        "--o x.nii.gz",
        "--o x.img nii",
        "--o x.mgz foo",
        "--o x.mgz paint",
        "--o x.foo",
        "--o nodir/x.mgz",
        "--vol y.mgh",
        "--cp points.dat",
        "--cp real.dat",
        "--cp missing.dat",
        "--dim-surf subj/surf/lh.orig",
        "--dim-surf missing",
        "--curv subj lh",
        "--temp",
        "-pdf",
        "word",
    ] {
        let outputs = "x.mgz s.txt seed.txt x.nii.gz x.img y.mgh";
        one(&format!("{grid} {more}"), outputs);
        one(&format!("{temp} {more}"), outputs);
    }
    for more in [
        "--offset",
        "--offset-mid",
        "--offset --nframes 1",
        "--offset --dim 4 4 4 1",
        "--dim 4 4 4 1 --res 1 2 3 4",
        "--vox-size 0.5 2 2",
        "--vox-size 0 0 0",
        "--spike 7",
        "--nframes 5",
        "--pdf crs --nframes 2",
        "--pdf checker --nframes 2",
        "--delta-crsf 9 0 0 0 --pdf delta",
        "--vox-size 2 2 2 --pdf const",
    ] {
        one(&format!("{temp} {more}"), "x.mgz");
    }
    for args in [
        "",
        "--help",
        "--version",
        "--debug --version",
        "--o x.mgz",
        "--pdf const",
        "--seed 53 --o x.mgz",
        "--seed 53 --dim 0 4 4 1 --o x.mgz",
        "--seed 53 --dim 4 4 4 0 --o x.mgz",
        "--seed 53 --dim -1 4 4 1 --o x.mgz",
        "--seed 53 --dim 1 1 1 1 --fwhm 2 --fft --o x.mgz",
        "--seed 53 --dim 2 2 2 1 --fwhm 2 --fft --o x.mgz",
        "--seed 53 --dim 8 8 8 2 --fwhm 2 --fft --o x.mgz",
        "--seed 53 --dim 4 4 4 2 --spike 5 --o x.mgz",
        "--seed 0 --pdf uniform --dim 4 4 4 2 --o x.mgz",
        "--seed 2 --seed x --dim 4 4 4 2 --o x.mgz",
        "--pdf const --dim 4 4 4 2 --o x.mgz",
        "--seed 53 --template missing.foo --o x.mgz",
        "--seed 53 --template t.mgz foo --o x.mgz",
        "--seed 53 --template t.mgz mgz --o x.mgz",
        "--seed 53 --template subj/surf/lh.thickness --o x.mgz",
        // `--curv`
        "--seed 53 --curv subj lh --o x.curv",
        "--seed 53 --curv subj lh --pdf const --fwhm 2 --o x.curv",
        "--seed 53 --curv subj lh --nframes 2 --o x.curv",
        "--seed 53 --curv odd lh --o x.curv",
        "--seed 53 --curv none lh --o x.curv",
        "--seed 53 --curv subj lh --template t.mgz --o x.curv",
        "--seed 53 --template t.mgz --curv subj lh --o x.curv",
        "--seed 53 --curv subj lh --o nodir/x.curv",
        "--seed 53 --curv subj lh --no-output",
        // `--hsynth`
        "--hsynth t.mgz ones.mgz 0 h.mgz",
        "--hsynth t.mgz ones.mgz 1 h.mgz",
        "--hsynth t.mgz half.mgz 1 h.mgz",
        "--hsynth t.mgz half.mgz x h.mgz more",
        "--hsynth t.mgz ones.mgz 0 nodir/h.mgz",
        "--hsynth ones.mgz ones.mgz 1 h.mgz",
        "--hsynth t.mgz ones.mgz 0",
    ] {
        one(args, "x.mgz x.curv h.mgz");
    }
    // each option without its values
    for o in [
        "--hsc",
        "--hsc 1",
        "--sum2",
        "--hsynth",
        "--hsynth a b",
        "--vol",
        "--o",
        "--temp",
        "--template",
        "--curv",
        "--curv a",
        "--dim",
        "--dim 1 2 3",
        "--dim-surf",
        "--nframes",
        "--TR",
        "--tr",
        "--res",
        "--res 1 2 3",
        "--vox-size",
        "--vox-size 1 2",
        "--c_ras 1 2",
        "--p0 1 2",
        "--cdircos 1 2",
        "--rdircos 1 2",
        "--sdircos 1 2",
        "--fwhm",
        "--precision",
        "--seed",
        "--seedfile",
        "--pdf",
        "--bb 1 2 3 4 5",
        "--dof-num",
        "--val-a",
        "--val-b",
        "--radius",
        "--vox-radius",
        "--mm-radius",
        "--sphere-center 1 2",
        "--dof-den",
        "--dof",
        "--gmean",
        "--gstd",
        "--grid 1 2",
        "--cube",
        "--delta-crsf 1 2 3",
        "--delta-val",
        "--delta-val-off",
        "--spike",
        "--cp",
        "--ctab",
    ] {
        one(o, "");
    }
    v
}

/// The cases FreeSurfer cannot be compared on: its reads and writes outside the volume (FS-2000,
/// FS-2007), a grid that never ends (FS-2004), a seed of 0 from the clock (FS-29).
fn fix_cases() -> Vec<Case> {
    [
        "--seed 53 --dim 4 8 8 1 --fwhm 2 --fft --o x.mgz",
        "--seed 53 --dim 8 8 4 1 --fwhm 2 --fft --o x.mgz",
        "--seed 53 --template t.mgz --pdf voxcrs --nframes 5 --o x.mgz",
        "--seed 53 --template t.mgz --pdf sliceno --nframes 2 --o x.mgz",
        "--seed 53 --template t.mgz --grid 0 1 1 --o x.mgz",
        "--seed 0 --pdf z --dim 4 4 4 2 --o x.mgz",
    ]
    .iter()
    .map(|a| c(a, "x.mgz"))
    .collect()
}

fn write_inputs(dir: &Path) {
    use ball::{boundary, corners, triangle_file};
    let dims = [6, 5, 4];
    let noise = |c: i32, r: i32, s: i32, f: i32| {
        ((c * 131 + r * 57 + s * 23 + f * 211 + c * r * 7 + s * f * 3) % 97) as f32 / 8.0 - 6.0
    };
    std::fs::write(dir.join("t.mgz"), frames(dims, 3, noise)).expect("written");
    let ones = |_: i32, _: i32, _: i32, _: i32| 1.0;
    std::fs::write(dir.join("ones.mgz"), frames(dims, 1, ones)).expect("written");
    let half = |c: i32, _: i32, _: i32, _: i32| if c < 3 { 1.0 } else { 0.0 };
    std::fs::write(dir.join("half.mgz"), frames(dims, 1, half)).expect("written");
    std::fs::write(
        dir.join("colours.txt"),
        "0 Unknown 0 0 0 0\n1 First 10 20 30 0\n4 Fourth 40 50 60 0\n",
    )
    .expect("written");
    // the template's middle in both coordinate systems; one point outside it
    std::fs::write(
        dir.join("points.dat"),
        "0 0 0\n1 -1 1\n1 -1 1\ninfo\nnumpoints 3\nuseRealRAS 0\n",
    )
    .expect("written");
    std::fs::write(
        dir.join("real.dat"),
        "0 0 0\n1 1 -1\n90 0 0\ninfo\nnumpoints 3\nuseRealRAS 1\n",
    )
    .expect("written");
    let (v, f) = boundary(&ball::ball());
    let surface = triangle_file(&corners(&v, true), &f);
    for (name, n) in [("subj", v.len()), ("odd", v.len() - 3)] {
        let d = dir.join(name).join("surf");
        std::fs::create_dir_all(&d).expect("a folder");
        std::fs::write(d.join("lh.orig"), &surface).expect("written");
        std::fs::write(d.join("lh.thickness"), curvature(n, f.len())).expect("written");
    }
}

/// A new-format curvature file of quarters.
fn curvature(n: usize, faces: usize) -> Vec<u8> {
    let mut b = vec![0xff, 0xff, 0xff];
    for x in [n as i32, faces as i32, 1] {
        b.extend_from_slice(&x.to_be_bytes());
    }
    for k in 0..n {
        b.extend_from_slice(&((k % 17) as f32 / 4.0).to_be_bytes());
    }
    b
}

/// An MGH volume of floats of several frames, the header of `subject`'s volumes of 1 mm.
fn frames(dims: [i32; 3], n: i32, value: impl Fn(i32, i32, i32, i32) -> f32) -> Vec<u8> {
    let mut b = subject::mgh_u8(dims, 1.0, |_, _, _| 0);
    b.truncate(284);
    b[16..20].copy_from_slice(&n.to_be_bytes());
    b[20..24].copy_from_slice(&3i32.to_be_bytes());
    for f in 0..n {
        for s in 0..dims[2] {
            for r in 0..dims[1] {
                for c in 0..dims[0] {
                    b.extend_from_slice(&value(c, r, s, f).to_be_bytes());
                }
            }
        }
    }
    b
}
