// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mris_fix_topology`'s golden cases: a subject `golden` made with exact arithmetic (the same
//! bytes on every platform): a sphere of 98 vertices (a cube of 4 x 4 squares per side, two
//! triangles each, its corners pushed to the radius: `sqrt` and division only) with a handle (two
//! nearby triangles of its top replaced by a tube of six triangles: genus 1), as the white surface
//! (radius 9 mm, `lh.orig.nofix`), inflated (radius 13.5 mm, `lh.inflated.nofix`) and on the
//! sphere (radius 100, `lh.qsphere.nofix`, where the tube overlaps the faces it spans); a 32^3
//! brain volume (white 110 inside the radius 9, gray 70 out to 12, 20 beyond, a small jitter) and
//! its white-matter volume (110 inside, 0 outside). The program run on them (recon-all's call
//! with a short search, at 4 threads in the test, a missing subject, no hemisphere), and each
//! output's digest. Shared by the test `mris_fix_topology_golden` and the example `fs_fix_topology_golden`,
//! with which `validation/probes/fs-fix-topology/prog.py --golden` runs the official program on
//! the same inputs.
#![allow(dead_code)]

use std::collections::HashMap;
use std::path::Path;

use larmorx_core::defects::UpstreamDefects;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::run::{Environment, Settings};
use larmorx_freesurfer_io::mriio::mri_write;
use larmorx_freesurfer_mri::mri::{MRI_UCHAR, Mri, mri_alloc};
use sha2::{Digest, Sha256};

/// The volumes' extent.
pub const N: i32 = 32;
/// The cube's squares per side.
const Q: i32 = 4;

/// The environment of every run (the probe gives the official program the same values).
pub const ENV: [(&str, &str); 2] = [("OMP_NUM_THREADS", "1"), ("USER", "golden")];

/// One case: its arguments and the files it may write.
#[derive(Clone)]
pub struct Case {
    pub args: Vec<String>,
    pub outputs: Vec<String>,
}

const OUTS: [&str; 4] = [
    "golden/surf/lh.orig.premesh",
    "golden/surf/lh.defect_labels",
    "golden/surf/lh.defect_borders",
    "golden/surf/lh.defect_chull",
];

fn c(args: &[&str], outputs: &[&str]) -> Case {
    Case {
        args: args.iter().map(|w| (*w).to_owned()).collect(),
        outputs: outputs.iter().map(|w| (*w).to_owned()).collect(),
    }
}

/// The cases (FreeSurfer is deterministic on them at one thread): recon-all's call (the genetic
/// search, seed 1234) with 4 patches for 3 generations; a missing subject; no hemisphere. Each run
/// first finds the sphere's overlapping faces through a hash table of its whole area (radius 100),
/// a few seconds in a debug build: one full run per digest. The recorded steps' replays run
/// recon-all's whole search and `-diagonly`.
pub fn cases() -> Vec<Case> {
    let call = [
        "-threads",
        "1",
        "-mgz",
        "-sdir",
        ".",
        "-sphere",
        "qsphere.nofix",
        "-inflated",
        "inflated.nofix",
        "-orig",
        "orig.nofix",
        "-out",
        "orig.premesh",
        "-ga",
        "-seed",
        "1234",
    ];
    let with = |extra: &[&'static str], tail: &[&'static str]| -> Vec<&'static str> {
        let mut v: Vec<&'static str> = call.to_vec();
        v.extend_from_slice(extra);
        v.extend_from_slice(tail);
        v
    };
    vec![
        c(
            &with(&["-niters", "3", "-patches", "4"], &["golden", "lh"]),
            &OUTS,
        ),
        c(&with(&[], &["nobody", "lh"]), &[]),
        c(&with(&[], &["golden"]), &[]),
    ]
}

/// The greedy search's cases (`tests/mris_fix_topology_greedy_golden.rs`), the program without
/// `-ga`: the greedy retessellation with `-noadd`; then the default, whose division of the long
/// edges (12, 6, 3 and 1.5 mm) needs more vertices than the corrected surface has room for (half
/// as many again as it keeps): FreeSurfer's assertion ends it (status 139 with `reproduce`).
pub fn greedy_cases() -> Vec<Case> {
    let call = |extra: &[&'static str]| -> Vec<&'static str> {
        let mut v = vec![
            "-threads",
            "1",
            "-mgz",
            "-sdir",
            ".",
            "-sphere",
            "qsphere.nofix",
            "-inflated",
            "inflated.nofix",
            "-orig",
            "orig.nofix",
            "-out",
            "orig.premesh",
            "-seed",
            "1234",
        ];
        v.extend_from_slice(extra);
        v.extend_from_slice(&["golden", "lh"]);
        v
    };
    vec![c(&call(&["-noadd"]), &OUTS), c(&call(&[]), &OUTS)]
}

/// `-save`'s files of the genetic search's save case (in `golden/surf`; the official run's list).
const SAVE_GA: &str = "gray_0.mgh rh.annotation0.annot rh.defect_0_best_0 rh.defect_0_best_0s \
     rh.defect_0_best_0sm rh.defect_0_best_0sm_c rh.defect_0_best_1 rh.defect_0_best_1_1c0_1 \
     rh.defect_0_best_1_1c0_1s rh.defect_0_best_1_1c0_1sm rh.defect_0_best_1_1c0_1sm_c \
     rh.defect_0_best_1s rh.defect_0_best_1sm rh.defect_0_best_1sm_c rh.defect_0_generation_0 \
     rh.defect_0_generation_0s rh.defect_0_generation_0sm rh.defect_0_generation_0sm_c \
     rh.defect_0_generation_1 rh.defect_0_generation_1s rh.defect_0_generation_1sm \
     rh.defect_0_generation_1sm_c rh.defect_0_generation_2 rh.defect_0_generation_2s \
     rh.defect_0_generation_2sm rh.defect_0_generation_2sm_c rh.defect_0_movie_1 \
     rh.defect_0_movie_1s rh.defect_0_movie_1sm rh.defect_0_movie_1sm_c rh.defect_0_movie_2 \
     rh.defect_0_movie_2s rh.defect_0_movie_2sm rh.defect_0_movie_2sm_c rh.defect_0_movie_3 \
     rh.defect_0_movie_3s rh.defect_0_movie_3sm rh.defect_0_movie_3sm_c rh.defect_0_movie_4 \
     rh.defect_0_movie_4s rh.defect_0_movie_4sm rh.defect_0_movie_4sm_c rh.defect_0_movie_5 \
     rh.defect_0_movie_5s rh.defect_0_movie_5sm rh.defect_0_movie_5sm_c rh.defect_0_select0 \
     rh.defect_0_select0s rh.defect_0_select0sm rh.defect_0_select0sm_c rh.defect_0_select1 \
     rh.defect_0_select1s rh.defect_0_select1sm rh.defect_0_select1sm_c rh.defect_0_select2 \
     rh.defect_0_select2s rh.defect_0_select2sm rh.defect_0_select2sm_c rh.defect_0_select3 \
     rh.defect_0_select3s rh.defect_0_select3sm rh.defect_0_select3sm_c rh.defect_0_surf_0_0 \
     rh.defect_0_surf_0_0s rh.defect_0_surf_0_0sm rh.defect_0_surf_0_0sm_c \
     rh.defect_0_surf_0_1 rh.defect_0_surf_0_1s rh.defect_0_surf_0_1sm \
     rh.defect_0_surf_0_1sm_c rh.eliminated_0 rh.rp_fitness_0 white_0.mgh";

/// The cases of `-save <folder> <defect>`, `-movie` and `-mappings`
/// (`tests/mris_fix_topology_save_golden.rs`; two, since every run of a debug build takes seconds
/// before its search): recon-all's call with 4 patches for 3 generations, every defect's files
/// saved in the subject's `surf` folder with the movie frames and `-smooth 3`'s curvature files (77
/// files: the patches' three surfaces at each selection, best patch, generation, crossover and
/// frame, the edge clusters' annotation, the white and gray volumes, the eliminated vertices and
/// fitnesses); the random search (`-noadd -random 3`) saving into a folder that does not exist
/// (every write fails with its message and the program goes on) with `-mappings 1` (FS-1579:
/// FreeSurfer's first search, then status 139). `save_cases.py` compares many more with the
/// official program.
pub fn save_cases() -> Vec<Case> {
    let call = |extra: &[&'static str]| -> Vec<&'static str> {
        let mut v = vec![
            "-threads",
            "1",
            "-mgz",
            "-sdir",
            ".",
            "-sphere",
            "qsphere.nofix",
            "-inflated",
            "inflated.nofix",
            "-orig",
            "orig.nofix",
            "-out",
            "orig.premesh",
            "-seed",
            "1234",
        ];
        v.extend_from_slice(extra);
        v.extend_from_slice(&["golden", "lh"]);
        v
    };
    let mut cases = vec![
        c(
            &call(&[
                "-ga",
                "-niters",
                "3",
                "-patches",
                "4",
                "-save",
                "golden/surf",
                "-1",
                "-movie",
                "-smooth",
                "3",
            ]),
            &[],
        ),
        c(
            &call(&[
                "-noadd",
                "-random",
                "3",
                "-save",
                "nosuch",
                "-1",
                "-mappings",
                "1",
            ]),
            &OUTS,
        ),
    ];
    cases[0].outputs = OUTS.iter().map(|w| (*w).to_owned()).collect();
    cases[0].outputs.extend(
        SAVE_GA
            .split_whitespace()
            .map(|f| format!("golden/surf/{f}")),
    );
    cases
}

/// The genetic search with its first patches in the table's order (`-select 0`), 2 patches for one
/// generation: the call the diagnostic snapshot (`DIAG=0x1000000`) is checked on.
pub fn snapshot_case() -> Case {
    let args = "-threads 1 -mgz -sdir . -sphere qsphere.nofix -inflated inflated.nofix -orig \
                orig.nofix -out orig.premesh -seed 1234 -ga -niters 1 -patches 2 -select 0 golden lh";
    let mut outs: Vec<&str> = OUTS.to_vec();
    outs.push(SNAPSHOT);
    c(&args.split_whitespace().collect::<Vec<_>>(), &outs)
}

/// recon-all's call with the short search on a white surface that crosses itself far from the defect
/// (`lh.orig.cross`: [`write_inputs`]), then the same with `-int`
/// (`tests/mris_fix_topology_crossing_golden.rs`): FreeSurfer's two files are the same (FS-1756).
pub fn crossing_cases() -> Vec<Case> {
    let call = |extra: &str| -> Case {
        let args = format!(
            "-threads 1 -mgz -sdir . -sphere qsphere.nofix -inflated inflated.nofix -orig \
             orig.cross -out orig.premesh -ga -seed 1234 -niters 3 -patches 4 {extra} golden lh"
        );
        c(&args.split_whitespace().collect::<Vec<_>>(), &OUTS)
    };
    vec![call(""), call("-int")]
}

/// The snapshot's file: the sphere's name with the defect and the snapshot's number.
pub const SNAPSHOT: &str = "golden/surf/lh.qsphere.nofix_defect0_000";

/// Further cases `prog.py --extra` compares with the official program (not in the golden digest:
/// each runs a whole search): the verbose modes (`-verbose`, `-verbose_low`, `-warnings`,
/// `-errors`), `-intersect 1`, `-correct_defect 0`, `-wi` with a suffix, `-int`, recon-all's whole
/// call (the generations to the end, the vertex elimination), 3 patches, no elimination, the first
/// patches by mutation (`-select 0`), no volume term (`-unmri 0`), another seed, 2 unchanged
/// generations, smoothing type 1 without matching, `-diagonly`, the long edges divided after the
/// genetic search (`-add`: the division's assertion, as in [`greedy_cases`]), no patch (`-patches
/// 0`: the table's order alone), the retessellation with some of the defect's vertices (`-variable
/// 1`: short, without patches, recon-all's whole search); the greedy search (no
/// `-ga`, with `-noadd`) verbose, with warnings, with `-wi` and a suffix, `-correct_defect 0`,
/// `-int` with smoothing type 1, `-verbose_low`; the random search (`-random <n>`, with `-noadd`)
/// with 0, 3, 2 (low verbose mode; `-variable 1`) and 1 (no volume term, another seed)
/// reorderings.
pub fn extra_cases() -> Vec<Case> {
    let base: Vec<&'static str> = vec![
        "-threads",
        "1",
        "-mgz",
        "-sdir",
        ".",
        "-sphere",
        "qsphere.nofix",
        "-inflated",
        "inflated.nofix",
        "-orig",
        "orig.nofix",
        "-out",
        "orig.premesh",
        "-ga",
        "-seed",
        "1234",
    ];
    let short = ["-niters", "3", "-patches", "4"];
    let with = |extra: &[&'static str], full: bool| -> Vec<&'static str> {
        let mut v = base.clone();
        if !full {
            v.extend_from_slice(&short);
        }
        v.extend_from_slice(extra);
        v.extend_from_slice(&["golden", "lh"]);
        v
    };
    let greedy = |extra: &[&'static str]| -> Vec<&'static str> {
        let mut v: Vec<&'static str> = base.iter().copied().filter(|w| *w != "-ga").collect();
        v.push("-noadd");
        v.extend_from_slice(extra);
        v.extend_from_slice(&["golden", "lh"]);
        v
    };
    let wig = [
        "golden/surf/lh.orig.premesh.g",
        "golden/surf/lh.inflated.nofix.g",
        "golden/surf/lh.defect_labels",
        "golden/surf/lh.defect_borders",
        "golden/surf/lh.defect_chull",
    ];
    let wi = [
        "golden/surf/lh.orig.premesh.x",
        "golden/surf/lh.inflated.nofix.x",
        "golden/surf/lh.defect_labels",
        "golden/surf/lh.defect_borders",
        "golden/surf/lh.defect_chull",
    ];
    vec![
        c(&with(&["-verbose"], false), &OUTS),
        c(&with(&["-verbose_low"], false), &OUTS),
        c(&with(&["-warnings"], false), &OUTS),
        c(&with(&["-errors"], false), &OUTS),
        c(&with(&["-intersect", "1"], false), &OUTS),
        c(&with(&["-correct_defect", "0"], false), &OUTS),
        c(&with(&["-wi", "-suffix", ".x"], false), &wi),
        c(&with(&["-int"], false), &OUTS),
        c(&with(&[], true), &OUTS),
        c(&with(&["-verbose_low"], true), &OUTS),
        c(&with(&["-patches", "3"], false), &OUTS),
        c(&with(&["-eliminate", "0"], true), &OUTS),
        c(&with(&["-select", "0"], false), &OUTS),
        c(&with(&["-unmri", "0"], false), &OUTS),
        c(&with(&["-seed", "7"], false), &OUTS),
        c(&with(&["-generations", "2"], true), &OUTS),
        c(&with(&["-smooth", "1", "-match", "0"], false), &OUTS),
        c(&with(&["-diagonly"], false), &OUTS),
        c(&with(&["-add"], false), &OUTS),
        c(&with(&["-patches", "0"], false), &OUTS),
        c(&with(&["-variable", "1"], false), &OUTS),
        c(&with(&["-variable", "1", "-patches", "0"], false), &OUTS),
        c(&with(&["-variable", "1", "-verbose_low"], true), &OUTS),
        c(&greedy(&["-verbose"]), &OUTS),
        c(&greedy(&["-warnings"]), &OUTS),
        c(&greedy(&["-wi", "-suffix", ".g"]), &wig),
        c(&greedy(&["-correct_defect", "0"]), &OUTS),
        c(&greedy(&["-int", "-smooth", "1"]), &OUTS),
        c(&greedy(&["-verbose_low"]), &OUTS),
        c(&greedy(&["-random", "0"]), &OUTS),
        c(&greedy(&["-random", "3"]), &OUTS),
        c(&greedy(&["-random", "2", "-verbose_low"]), &OUTS),
        c(&greedy(&["-random", "2", "-variable", "1"]), &OUTS),
        c(
            &greedy(&["-random", "1", "-unmri", "0", "-seed", "7"]),
            &OUTS,
        ),
    ]
}

/// The inputs' names under the case folder.
pub const INPUTS: [&str; 5] = [
    "golden/surf/lh.qsphere.nofix",
    "golden/surf/lh.orig.nofix",
    "golden/surf/lh.inflated.nofix",
    "golden/mri/brain.mgz",
    "golden/mri/wm.mgz",
];

/// The sphere with a handle: unit vectors (as `f64`) and triangles (outward, counter-clockwise).
fn handle_sphere() -> (Vec<[f64; 3]>, Vec<[i32; 3]>) {
    let mut index: HashMap<[i32; 3], i32> = HashMap::new();
    let mut pts: Vec<[i32; 3]> = Vec::new();
    let mut id = |p: [i32; 3], pts: &mut Vec<[i32; 3]>| -> i32 {
        *index.entry(p).or_insert_with(|| {
            pts.push(p);
            pts.len() as i32 - 1
        })
    };
    let mut faces: Vec<[i32; 3]> = Vec::new();
    // each side: its axis, sign and the two in-plane axes with b x c outward
    let sides: [(usize, i32, usize, usize); 6] = [
        (0, 1, 1, 2),
        (0, -1, 2, 1),
        (1, 1, 2, 0),
        (1, -1, 0, 2),
        (2, 1, 0, 1),
        (2, -1, 1, 0),
    ];
    let mut top: HashMap<(i32, i32), i32> = HashMap::new();
    for &(a, s, b, cc) in &sides {
        let at = |u: i32, v: i32| {
            let mut p = [0i32; 3];
            p[a] = s * Q;
            p[b] = 2 * u - Q;
            p[cc] = 2 * v - Q;
            p
        };
        for u in 0..Q {
            for v in 0..Q {
                let p00 = id(at(u, v), &mut pts);
                let p10 = id(at(u + 1, v), &mut pts);
                let p11 = id(at(u + 1, v + 1), &mut pts);
                let p01 = id(at(u, v + 1), &mut pts);
                if a == 2 && s == 1 {
                    top.insert((u, v), faces.len() as i32);
                }
                faces.push([p00, p10, p11]);
                faces.push([p00, p11, p01]);
            }
        }
    }
    // the handle: the first triangles of the top's squares (1, 1) and (3, 1) replaced by a tube
    let t1 = top[&(1, 1)] as usize;
    let t2 = top[&(3, 1)] as usize;
    let a = faces[t1];
    let b = faces[t2];
    let cring = [b[0], b[2], b[1]];
    faces.remove(t2);
    faces.remove(t1);
    for k in 0..3 {
        let (a0, a1) = (a[k], a[(k + 1) % 3]);
        let (c0, c1) = (cring[k], cring[(k + 1) % 3]);
        faces.push([a0, a1, c1]);
        faces.push([a0, c1, c0]);
    }
    let unit = pts
        .iter()
        .map(|p| {
            let (x, y, z) = (f64::from(p[0]), f64::from(p[1]), f64::from(p[2]));
            let r = (x * x + y * y + z * z).sqrt();
            [x / r, y / r, z / r]
        })
        .collect();
    (unit, faces)
}

/// A binary triangle file without tags: the unit vectors times `radius` (`f64`, then `float`).
fn triangle_file(v: &[[f64; 3]], f: &[[i32; 3]], radius: f64) -> Vec<u8> {
    let mut b = vec![0xff, 0xff, 0xfe];
    b.extend_from_slice(b"created by golden on Sun Dec 20 12:00:00 2026\n\n");
    b.extend_from_slice(&(v.len() as i32).to_be_bytes());
    b.extend_from_slice(&(f.len() as i32).to_be_bytes());
    for p in v {
        for &q in p {
            b.extend_from_slice(&((q * radius) as f32).to_be_bytes());
        }
    }
    for t in f {
        for &x in t {
            b.extend_from_slice(&x.to_be_bytes());
        }
    }
    b
}

/// A small pseudo-random integer of the voxel, 0 to `n - 1`.
fn jitter(x: i32, y: i32, z: i32, n: i32) -> i32 {
    (x * 73 + y * 151 + z * 283 + x * y * 7 + y * z * 13 + x * z * 3) % n
}

/// The squared distance of a voxel's centre from the volume's centre, in half voxels.
fn r2(x: i32, y: i32, z: i32) -> i32 {
    (2 * x - 31) * (2 * x - 31) + (2 * y - 31) * (2 * y - 31) + (2 * z - 31) * (2 * z - 31)
}

/// The brain volume: white 110 inside the radius 9, gray 70 out to 12, 20 beyond, each with a
/// jitter of up to 4.
pub fn brain_value(x: i32, y: i32, z: i32) -> u32 {
    let r = r2(x, y, z);
    let base = if r < 4 * 81 {
        110
    } else if r < 4 * 144 {
        70
    } else {
        20
    };
    (base + jitter(x, y, z, 5) - 2) as u32
}

/// The white-matter volume: 110 inside the radius 9.
pub fn wm_value(x: i32, y: i32, z: i32) -> u32 {
    if r2(x, y, z) < 4 * 81 { 110 } else { 0 }
}

/// A 32^3 byte volume whose voxel `(x, y, z)` holds `f(x, y, z)`, with coronal voxels of 1 mm
/// centred on the origin.
fn volume(g: &mut Globals, f: impl Fn(i32, i32, i32) -> u32) -> Mri {
    let (mut o, mut e) = (std::io::sink(), std::io::sink());
    let mut m = mri_alloc(g, &mut o, &mut e, N, N, N, MRI_UCHAR).expect("a volume");
    m.vg.xsize = 1.0;
    m.vg.ysize = 1.0;
    m.vg.zsize = 1.0;
    [m.vg.x_r, m.vg.x_a, m.vg.x_s] = [-1.0, 0.0, 0.0];
    [m.vg.y_r, m.vg.y_a, m.vg.y_s] = [0.0, 0.0, -1.0];
    [m.vg.z_r, m.vg.z_a, m.vg.z_s] = [0.0, 1.0, 0.0];
    let c = m.chunk.as_mut().expect("voxels");
    for z in 0..N {
        for y in 0..N {
            for x in 0..N {
                c[((z * N + y) * N + x) as usize] = f(x, y, z) as u8;
            }
        }
    }
    m
}

/// Writes the inputs into `dir` (the same bytes every time). `lh.orig.cross` is `lh.orig.nofix` with
/// the lowest vertex pulled far up through the sphere: once the program has smoothed the positions
/// twice, the triangles around it still cut the sphere's top.
pub fn write_inputs(dir: &Path) {
    let (v, f) = handle_sphere();
    let surf = dir.join("golden").join("surf");
    let mri = dir.join("golden").join("mri");
    std::fs::create_dir_all(&surf).expect("a folder");
    std::fs::create_dir_all(&mri).expect("a folder");
    for (name, radius) in [
        ("lh.qsphere.nofix", 100.0),
        ("lh.orig.nofix", 9.0),
        ("lh.inflated.nofix", 13.5),
    ] {
        std::fs::write(surf.join(name), triangle_file(&v, &f, radius)).expect("written");
    }
    let mut crossing = v;
    let lowest = crossing.iter().position(|p| *p == [0.0, 0.0, -1.0]);
    crossing[lowest.expect("the lowest vertex")] = [0.0, 0.0, 16.0];
    std::fs::write(
        surf.join("lh.orig.cross"),
        triangle_file(&crossing, &f, 9.0),
    )
    .expect("written");
    let mut g = Globals::new(UpstreamDefects::Reproduce);
    let env = Environment::default();
    let (mut o, mut e) = (std::io::sink(), std::io::sink());
    for (name, fv) in [
        ("brain.mgz", brain_value as fn(i32, i32, i32) -> u32),
        ("wm.mgz", wm_value),
    ] {
        let mut m = volume(&mut g, fv);
        let p = mri.join(name);
        let _ = std::fs::remove_file(&p);
        mri_write(
            &mut g,
            &mut o,
            &mut e,
            &env,
            None,
            &mut m,
            p.to_str().expect("a UTF-8 name"),
            None,
            -1,
        )
        .expect("written");
    }
}

/// An output's digest: its bytes with the volatile parts left out (a triangle file's `created by
/// <user> on <date>` line; from the command-line tag on, everything but its `ProgramArguments`), as
/// SHA-256 hex; `absent` for a file the run did not write.
pub fn digest(path: &Path) -> String {
    let Ok(b) = std::fs::read(path) else {
        return "absent".to_owned();
    };
    let mut h = Sha256::new();
    let mut rest: &[u8] = &b;
    if b.starts_with(&[0xff, 0xff, 0xfe])
        && let Some(k) = b.windows(2).position(|w| w == b"\n\n")
    {
        h.update(&b[..3]);
        rest = &b[k..];
    }
    if let Some(k) = rest.windows(12).position(|w| w == b"ProgramName:") {
        let cut = k.saturating_sub(12);
        h.update(&rest[..cut]);
        let text = String::from_utf8_lossy(&rest[k..]);
        if let Some(a) = text.find("ProgramArguments:") {
            let tail = &text[a..];
            let end = tail.find("  ProgramVersion").unwrap_or(tail.len());
            h.update(&tail.as_bytes()[..end]);
        }
    } else {
        h.update(rest);
    }
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

/// The two streams as the golden hash takes them: standard output with its times masked
/// (`topology fixing took <m> minutes`, `FSRUNTIME@ ... <h> hours`, `#VMPC# ... VmPeak <kB>`), then
/// standard error without larmorx's notices.
pub fn mask(out: &str, err: &str) -> String {
    let mut t = String::new();
    for l in out.split_inclusive('\n') {
        if l.starts_with("topology fixing took ") {
            t.push_str("topology fixing took <m> minutes\n");
        } else if l.starts_with("FSRUNTIME@ ") {
            t.push_str("FSRUNTIME@ <h>\n");
        } else if l.starts_with("#VMPC# ") {
            t.push_str("#VMPC# <kB>\n");
        } else {
            t.push_str(l);
        }
    }
    t.push_str("--\n");
    for l in err.split_inclusive('\n') {
        if !l.starts_with("larmorx: ") {
            t.push_str(l);
        }
    }
    t
}

/// Runs `args` in `dir` (the inputs written again there, the outputs `outs` removed first) with
/// `mode` at `threads`: the exit status and the two streams (masked by [`mask`]).
pub fn run_args(
    dir: &Path,
    args: &[String],
    outs: &[String],
    mode: UpstreamDefects,
    threads: usize,
) -> (u8, String) {
    run_with(dir, args, outs, mode, threads, &ENV)
}

/// [`run_args`] with the environment `env`.
pub fn run_with(
    dir: &Path,
    args: &[String],
    outs: &[String],
    mode: UpstreamDefects,
    threads: usize,
    env: &[(&str, &str)],
) -> (u8, String) {
    for name in outs.iter().map(String::as_str).chain(OUTS) {
        let _ = std::fs::remove_file(dir.join(name));
    }
    write_inputs(dir);
    let settings = Settings {
        threads,
        mode,
        env: Environment::from_pairs(env.iter().copied()),
        dir: Some(dir.to_path_buf()),
    };
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let status = larmorx_freesurfer_topology::mris_fix_topology::main::run(
        args, &settings, &mut out, &mut err,
    );
    let text = mask(
        &String::from_utf8_lossy(&out),
        &String::from_utf8_lossy(&err),
    );
    (status, text)
}

/// The digest of the cases run in `dir` with `mode`: each case's status, masked streams (without
/// their last new lines, as `prog.py --golden` takes the official's) and outputs' digests. With
/// `threads`, the cases without their `-threads 1` (the run's count instead: the outputs' command
/// lines differ from the recorded call's), the first case alone.
pub fn cases_digest(dir: &Path, mode: UpstreamDefects, threads: Option<usize>) -> String {
    digest_of(&cases(), dir, mode, threads)
}

/// [`cases_digest`] of other cases (the greedy search's: [`greedy_cases`]).
pub fn digest_of(
    cases: &[Case],
    dir: &Path,
    mode: UpstreamDefects,
    threads: Option<usize>,
) -> String {
    let mut h = Sha256::new();
    for (k, case) in cases.iter().enumerate() {
        let mut args = case.args.clone();
        if threads.is_some() {
            if k > 0 {
                break;
            }
            args.drain(0..2);
        }
        let (status, text) = run_args(dir, &args, &case.outputs, mode, threads.unwrap_or(1));
        h.update(format!(
            "case {k} {status}\n{}\n",
            text.trim_end_matches('\n')
        ));
        for name in &case.outputs {
            h.update(format!("{name} {}\n", digest(&dir.join(name))));
        }
    }
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}
