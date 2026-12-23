// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mri_surf2volseg`'s golden cases: two hemispheres, each the ball of `tests/shared/ball.rs` moved
//! to a sphere and to its side (the pial surface half larger), in a segmentation of cortex, white
//! matter, hypointensities, cerebellum and other labels, a ribbon that disagrees with it in places,
//! annotations with vertices without a structure. The surfaces' corners lie on quarters of a
//! millimetre and the voxels on whole ones, so many voxels have two closest vertices, or one
//! straight along an axis. The program run on them (recon-all's calls, every option, one voxel's
//! lines, the failures; a volume that is missing is in the probe's `--extra`: its message holds the
//! whole path).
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
    run: larmorx_freesurfer_cortex::mri_surf2volseg::main::run,
    env: &[
        ("OMP_NUM_THREADS", "1"),
        ("USER", "golden"),
        ("SUBJECTS_DIR", "."),
    ],
    // (the official program reads its own FreeSurferColorLUT.txt; `--ctab`'s table replaces it)
    port_env: &[("FREESURFER_HOME", "home")],
    volatile: &["*avail.processors", "#VMPC#", "*read_annotation_table("],
    inputs: write_inputs,
    cases,
    fix_cases,
};

const LH: &str = "--lh-white lh.white --lh-pial lh.pial --lh-cortex-mask lh.cortex.label";
const RH: &str = "--rh-white rh.white --rh-pial rh.pial --rh-cortex-mask rh.cortex.label";
const HEAD: &str = "--o o.mgh --ctab t.txt";

/// The two hemispheres' files with annotations of these base offsets.
fn both(lh: i32, rh: i32) -> String {
    format!("{LH} {RH} --lh-annot lh.parts.annot {lh} --rh-annot rh.parts.annot {rh}")
}

fn cases() -> Vec<Case> {
    let o = |s: &str| c(&format!("{HEAD} {s}"), "o.mgh");
    let ribbon = format!("--i aseg.mgh --fix-presurf-with-ribbon ribbon.mgh {LH} {RH}");
    let cortex = format!("--i aseg.mgh --label-cortex {}", both(1000, 2000));
    let wm = format!("--i aseg.mgh --label-wm {}", both(3000, 4000));
    let mut v = vec![
        // recon-all's calls
        o(&ribbon),
        o(&cortex),
        o(&wm),
        // the options of each
        o(&format!("{ribbon} --hypo-as-wm")),
        o(&format!(
            "{ribbon} --HYPO-AS-WM --no-hypo-as-wm --threads 1"
        )),
        o(&format!("{ribbon} --lh")),
        o(&format!("{ribbon} --RH")),
        o(&format!("{cortex} --lh")),
        o(&format!("{cortex} --rh")),
        o(&format!("{wm} --lh --label-wm-unknown 11 12")),
        o(&format!("{wm} --rh --label-wm-unknown x 12")),
        o(&format!("{wm} --wmparc-dmax 1.5")),
        o(&format!("{wm} --wmparc-dmax 100")),
        o(&format!("{wm} --no-hypo-as-wm")),
        o(&format!("{cortex} --hashres 1")),
        o(&format!("{wm} --hashres 1")),
        o(&format!("{wm} --hashres 2.5")),
        o(&format!("{cortex} --hashres 100 --nhops 2")),
        o(&format!("{cortex} --nhops 1")),
        o(&format!(
            "--i aseg.mgh --label-cortex {LH} {RH} --lh-annot lh.bare.annot 7 --rh-annot rh.parts.annot x"
        )),
        o(&format!("{cortex} --src float.mgh")),
        o(&format!("{ribbon} --src float.mgh --sd nowhere")),
        o(&format!("--i float.mgh --label-cortex {}", both(-5, 0))),
        o(&format!(
            "--i short.mgh --fix-presurf-with-ribbon float.mgh {LH} {RH}"
        )),
        c(
            &format!("{HEAD} --i aseg.mgh --lh --label-cortex {LH} --lh-annot lh.parts.annot 20"),
            "o.mgh",
        ),
        // the failures
        o(&format!("{ribbon} --rip-unknown")),
        o(&format!(
            "--i aseg.mgh --fix-presurf-with-ribbon ribbon.mgh {LH} --rh-white missing --rh-pial rh.pial --rh-cortex-mask rh.cortex.label"
        )),
        o(&format!(
            "--i aseg.mgh --fix-presurf-with-ribbon ribbon.mgh --lh-white lh.white --lh-pial missing --lh-cortex-mask lh.cortex.label {RH}"
        )),
        o(&format!(
            "--i aseg.mgh --fix-presurf-with-ribbon ribbon.mgh --lh-white lh.white --lh-pial lh.pial --lh-cortex-mask missing.label {RH}"
        )),
        o(&format!(
            "--i aseg.mgh --label-cortex {LH} {RH} --lh-annot missing.annot 1 --rh-annot rh.parts.annot 2"
        )),
        o(&format!(
            "--i aseg.mgh --label-cortex {LH} {RH} --lh-annot lh.parts.annot 1 --rh-annot missing.annot 2"
        )),
        c(&format!("--ctab t.txt --o no/o.mgh {ribbon}"), ""),
        c("--ctab missing.txt", ""),
        c("--i aseg.mgh", ""),
        c("--o o.mgh", ""),
        o("--i aseg.mgh"),
        o(&format!("--i aseg.mgh {LH}")),
        o(
            "--i aseg.mgh --lh-white lh.white --lh-pial lh.pial --rh-white rh.white --rh-pial rh.pial",
        ),
        o(&format!(
            "--i aseg.mgh {LH} --rh-white rh.white --rh-pial rh.pial"
        )),
        o(&format!("--i aseg.mgh {LH} {RH}")),
        o(&format!("--i aseg.mgh {LH} {RH} --label-cortex --label-wm")),
        o(&format!(
            "--i aseg.mgh {LH} {RH} --label-cortex --lh-annot lh.parts.annot 1"
        )),
        o(&format!("{ribbon} --lh-annot lh.parts.annot 1")),
        // the help, the version, the errors
        c("", ""),
        c("--help", ""),
        c("-U", ""),
        c("--version", ""),
        c("--Version --o x", ""),
        c("--debug --o x", ""),
        c("-o x", ""),
        c("x", ""),
    ];
    // one voxel's lines: cortex and white matter of each side, near two vertices, along an axis,
    // far, a hypointensity of no side
    for (what, at) in [
        (&cortex, "26 10 10"),
        (&cortex, "6 9 12"),
        (&cortex, "22 4 10"),
        (&cortex, "10 14 5"),
        (&cortex, "16 10 10"),
        (&wm, "22 10 10"),
        (&wm, "9 8 11"),
        (&wm, "10 12 12"),
        (&wm, "31 0 0"),
        (&wm, "24 11 9"),
    ] {
        v.push(c(&format!("{HEAD} {what} --crs-test {at}"), ""));
    }
    for (option, n) in [
        ("--i", 1),
        ("--fix-presurf-with-ribbon", 1),
        ("--label-wm-unknown", 2),
        ("--lh-white", 1),
        ("--lh-pial", 1),
        ("--rh-white", 1),
        ("--rh-pial", 1),
        ("--lh-cortex-mask", 1),
        ("--rh-cortex-mask", 1),
        ("--lh-annot", 2),
        ("--rh-annot", 2),
        ("--o", 1),
        ("--src", 1),
        ("--ctab", 1),
        ("--sd", 1),
        ("--hashres", 1),
        ("--wmparc-dmax", 1),
        ("--nhops", 1),
        ("--crs-test", 3),
        ("--threads", 1),
        ("--nthreads", 1),
    ] {
        v.push(c(&format!("{option}{}", " 1".repeat(n - 1)), ""));
    }
    v
}

/// The cases FreeSurfer cannot be compared on: volumes and surfaces that do not go together
/// (FS-1949: it reads outside its memory), `--debug` (FS-1954: it prints memory contents), several
/// threads (its columns' numbers in the threads' order).
fn fix_cases() -> Vec<Case> {
    let cortex = format!("--i aseg.mgh --label-cortex {}", both(1000, 2000));
    vec![
        c(
            &format!("{HEAD} --i aseg.mgh --fix-presurf-with-ribbon small.mgh {LH} {RH}"),
            "o.mgh",
        ),
        c(&format!("{HEAD} {cortex} --src small.mgh"), "o.mgh"),
        c(
            &format!(
                "{HEAD} --i aseg.mgh --lh --label-cortex --lh-white lh.white --lh-pial lh.fewer --lh-cortex-mask lh.cortex.label --lh-annot lh.parts.annot 20"
            ),
            "o.mgh",
        ),
        c(
            &format!(
                "{HEAD} --i tiny.mgh --label-cortex {} --debug",
                both(1000, 2000)
            ),
            "o.mgh",
        ),
        c(
            &format!(
                "{HEAD} --i tiny.mgh --label-wm {} --debug",
                both(1000, 2000)
            ),
            "o.mgh",
        ),
        c(&format!("{HEAD} {cortex} --threads 3"), "o.mgh"),
        c(&format!("{HEAD} {cortex} --nhops 0"), "o.mgh"),
    ]
}

/// An MGH volume of 16-bit integers or floats, the header of [`subject::mgh_u8`]'s volumes.
fn wide(dims: [i32; 3], float: bool, value: impl Fn(i32, i32, i32) -> i32) -> Vec<u8> {
    let mut b = subject::mgh_u8(dims, 1.0, |_, _, _| 0);
    b.truncate(284);
    b[20..24].copy_from_slice(&(if float { 3i32 } else { 4 }).to_be_bytes());
    for s in 0..dims[2] {
        for r in 0..dims[1] {
            for c in 0..dims[0] {
                let v = value(c, r, s);
                if float {
                    b.extend_from_slice(&(v as f32).to_be_bytes());
                } else {
                    b.extend_from_slice(&(v as i16).to_be_bytes());
                }
            }
        }
    }
    b
}

fn write_inputs(dir: &Path) {
    let (v, f) = ball::boundary(&ball::ball());
    let round = ball::corners(&v, true);
    let n = v.len();
    // the left hemisphere's centre is at x = -7 mm, the right one's at 7
    let surface = |x: f32, by: f32| {
        let p: Vec<[f32; 3]> = round
            .iter()
            .map(|p| [p[0] * by + x, p[1] * by, p[2] * by])
            .collect();
        ball::triangle_file(&p, &f)
    };
    let w = |file: &str, b: &[u8]| std::fs::write(dir.join(file), b).expect("written");
    let names = [
        ("unknown", 25, 5, 25),
        ("frontal", 25, 100, 40),
        ("temporal", 100, 25, 0),
        ("insula", 255, 192, 32),
    ];
    // a patch and some vertices without a structure
    let of = |k: usize| match (k / 60, k % 7) {
        (2, _) | (_, 0) => None,
        (0 | 5, _) => Some(1),
        (3, _) => Some(0),
        (_, 1..=3) => Some(2),
        _ => Some(3),
    };
    let annotation = subject::annotation(n, &names, of, true);
    let bare = subject::annotation(n, &names, of, false);
    let cortex: Vec<i32> = (0..n as i32).filter(|k| !(400..440).contains(k)).collect();
    for (h, x) in [("lh", -7.0f32), ("rh", 7.0)] {
        w(&format!("{h}.white"), &surface(x, 1.0));
        w(&format!("{h}.pial"), &surface(x, 1.5));
        w(&format!("{h}.parts.annot"), &annotation);
        w(&format!("{h}.bare.annot"), &bare);
        w(&format!("{h}.cortex.label"), &subject::label(&cortex));
    }
    let last = n as i32 - 1;
    let fewer: Vec<[i32; 3]> = f.iter().filter(|t| !t.contains(&last)).copied().collect();
    let p: Vec<[f32; 3]> = round[..n - 1]
        .iter()
        .map(|p| [p[0] * 1.5 - 7.0, p[1] * 1.5, p[2] * 1.5])
        .collect();
    w("lh.fewer", &ball::triangle_file(&p, &fewer));
    let dims = [32, 20, 20];
    // twice the squared distance from the nearer hemisphere's centre, in voxels, and its side
    let place = |c: i32, r: i32, s: i32| {
        let x = -(c - 16);
        let right = x > 0;
        let dx = if right { x - 7 } else { x + 7 };
        (dx * dx + (r - 10) * (r - 10) + (s - 10) * (s - 10), right)
    };
    let aseg = |c: i32, r: i32, s: i32| {
        let (d, right) = place(c, r, s);
        let side = |l: i32, rr: i32| if right { rr } else { l };
        let k = (7 * c + 5 * r + 3 * s + c * s) % 23;
        match (d, k) {
            (0..=20, 0) => 77,
            (0..=20, 1) => side(78, 79),
            (0..=20, _) => side(2, 41),
            (21..=30, 2) => side(2, 41),
            (21..=56, 3) => side(8, 47),
            (21..=56, 4) => 77,
            (21..=56, _) => side(3, 42),
            (57..=80, 5 | 6) => side(2, 41),
            (57..=80, 7) => side(3, 42),
            (57.., 8) => side(8, 47),
            (57.., 9) => side(17, 53),
            (57.., 10) => side(2, 41),
            _ => 0,
        }
    };
    let ribbon = |c: i32, r: i32, s: i32| {
        let (d, right) = place(c, r, s);
        let side = |l: i32, rr: i32| if right { rr } else { l };
        match (d, (3 * c + 5 * r + 11 * s) % 17) {
            (0..=26, 0) => 0,
            (0..=24, _) => side(2, 41),
            (25..=56, _) => side(3, 42),
            (57..=70, 1) => side(3, 42),
            _ => 0,
        }
    };
    w(
        "aseg.mgh",
        &subject::mgh_u8(dims, 1.0, |c, r, s| aseg(c, r, s) as u8),
    );
    w(
        "ribbon.mgh",
        &subject::mgh_u8(dims, 1.0, |c, r, s| ribbon(c, r, s) as u8),
    );
    w("short.mgh", &wide(dims, false, aseg));
    w("float.mgh", &wide(dims, true, ribbon));
    w(
        "small.mgh",
        &subject::mgh_u8([32, 20, 16], 1.0, |c, r, s| ribbon(c, r, s) as u8),
    );
    // (the volume's middle: a few voxels of every kind, for `--debug`)
    w(
        "tiny.mgh",
        &subject::mgh_u8([6, 4, 4], 4.0, |c, r, s| {
            [2, 3, 41, 42, 77, 0, 17][((c + 2 * r + 3 * s) % 7) as usize]
        }),
    );
    w("t.txt", b"0  Unknown  0 0 0 0\n2  Left-WM  245 245 245 0\n3  Left-Cortex  205 62 78 0\n1001  lh-frontal  25 100 40 0\n");
    std::fs::create_dir_all(dir.join("home")).expect("a folder");
    w(
        "home/FreeSurferColorLUT.txt",
        b"0  Unknown  0 0 0 0\n1  Other  70 130 180 0\n",
    );
    // (FreeSurfer's own table of annotations: it does not hold the test's colours either)
    w(
        "home/Simple_surface_labels2009.txt",
        b"0  Unknown  0 0 0 0\n1  G_and_S_frontomargin  23 220 60 0\n",
    );
}
