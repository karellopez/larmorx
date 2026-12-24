// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mri_watershed`'s golden cases: a head of 88^3 voxels made with integer arithmetic (skin, a
//! dark skull, fluid, cortex, white matter, a cerebellum; seeded noise), an atlas of it in
//! `GCAwrite`'s format 5, the identity as its transform, and a `FREESURFER_HOME` of its own: a
//! small sphere in place of `ic4.tri` and `ic5.tri` (an octahedron divided three times, 258
//! vertices, made with additions and square roots only) and a small template of the
//! shape (a six-page TIFF). The program run on them without its conformation to 256^3
//! ([`Run::no_conform`]: such a head would take minutes in a debug build), and each output's
//! digest. Shared by the test `mri_watershed_golden` and the example `fs_watershed_golden`, with
//! which `validation/probes/fs-watershed/golden.py` runs FreeSurfer's code (the harness `ws_unit`,
//! the same change made to its `main`) on the same inputs.
#![allow(dead_code)]

use std::fmt::Write as _;
use std::path::Path;

use larmorx_core::defects::UpstreamDefects;
use larmorx_freesurfer_classic::mri_watershed::main::{Run, main as ws_main};
use larmorx_freesurfer_core::cstdout;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log;
use larmorx_freesurfer_core::run::{Environment, Settings};
use larmorx_freesurfer_io::mriio::{mri_read_volume, mri_write};
use larmorx_freesurfer_mri::mri::{MGZ_INTENT_UNKNOWN, MRI_UCHAR, Mri, mri_alloc};
use sha2::{Digest, Sha256};

/// The head's size (voxels of 1 mm).
pub const N: i32 = 88;

/// The command lines (relative to the inputs' folder): recon-all's call; the surfaces and labels
/// without the atlas; `-atlas` with a wide surface and few last passes, the brain's centre and
/// radius given; the watershed alone; an option without its value (FS-1654); an unknown option; no
/// arguments; a copy; a missing input.
pub fn cases() -> Vec<Vec<String>> {
    let c: [&[&str]; 9] = [
        &[
            "-T1",
            "-brain_atlas",
            "head.gca",
            "id.lta",
            "head.mgz",
            "o0.mgz",
        ],
        &["-T1", "-surf", "./s1", "-LABEL", "head.mgz", "o1.mgz"],
        &[
            "-T1",
            "-atlas",
            "-more",
            "-dark",
            "2",
            "-c",
            "44",
            "46",
            "43",
            "-r",
            "29",
            "-brain_atlas",
            "head.gca",
            "id.lta",
            "head.mgz",
            "o2.mgz",
        ],
        &["-wat", "-h", "20", "-xthresh", "118", "head.mgz", "o3.mgz"],
        &["-man", "3"],
        &["-zz", "head.mgz", "o5.mgz"],
        &[],
        &["-copy", "head.mgz", "o7.mgz"],
        &["nosuch.mgz", "o8.mgz"],
    ];
    c.iter()
        .map(|a| a.iter().map(|s| (*s).to_owned()).collect())
        .collect()
}

/// Each case's outputs.
pub const OUTPUTS: [&[&str]; 9] = [
    &["o0.mgz"],
    &[
        "o1.mgz",
        "s1_brain_surface",
        "s1_inner_skull_surface",
        "s1_outer_skin_surface",
        "s1_outer_skull_surface",
    ],
    &["o2.mgz"],
    &["o3.mgz"],
    &[],
    &[],
    &[],
    &["o7.mgz"],
    &["o8.mgz"],
];

/// A seeded linear congruential generator (Knuth's MMIX constants).
struct Lcg(u64);

impl Lcg {
    /// A whole number in `0..n`.
    fn below(&mut self, n: u64) -> i32 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ((self.0 >> 33) % n) as i32
    }
}

/// The atlas label and the intensity at voxel `(x, y, z)`: ellipsoids by the squared distance
/// from the centre, in thousandths of a voxel squared.
pub fn tissue(x: i32, y: i32, z: i32) -> (i32, i32) {
    let c = N / 2;
    let (dx, dy, dz) = (x - c, y - c, z - c);
    let r2 = 1100 * dx * dx + 900 * dy * dy + 1000 * dz * dz;
    let left = dx < 0;
    let side = |l: i32, r: i32| if left { l } else { r };
    // the cerebellum: a ball low (large y) and behind, inside the brain's outline
    let (cx, cy, cz) = (dx, dy - 20, dz + 14);
    let cer = cx * cx + cy * cy + cz * cz;
    match r2 {
        _ if r2 >= 1_650_000 => (0, 1),
        // skin, then a dark skull, then fluid
        _ if r2 >= 1_330_000 => (0, 78),
        _ if r2 >= 1_120_000 => (0, 1),
        _ if r2 >= 980_000 => (24, 28),
        _ if cer < 90 => (side(7, 46), 104),
        _ if cer < 169 => (side(8, 47), 82),
        _ if r2 < 60_000 => (side(4, 43), 30),
        _ if r2 < 640_000 => (side(2, 41), 110),
        _ => (side(3, 42), 74),
    }
}

/// The head, with noise of -3 to 3 (0 at least).
fn head() -> Mri {
    let mut g = Globals::new(UpstreamDefects::Fix);
    let (mut o, mut e) = (Vec::new(), Vec::new());
    let mut m = mri_alloc(&mut g, &mut o, &mut e, N, N, N, MRI_UCHAR).expect("a volume");
    let v = &mut m.vg;
    (v.xsize, v.ysize, v.zsize) = (1.0, 1.0, 1.0);
    (v.x_r, v.x_a, v.x_s) = (-1.0, 0.0, 0.0);
    (v.y_r, v.y_a, v.y_s) = (0.0, 0.0, -1.0);
    (v.z_r, v.z_a, v.z_s) = (0.0, 1.0, 0.0);
    (v.c_r, v.c_a, v.c_s) = (2.0, -3.0, 5.0);
    v.ras_good_flag = 1;
    v.valid = 1;
    (v.i_to_r, v.r_to_i) = (None, None);
    let mut rng = Lcg(2026);
    let data = m.chunk.as_mut().expect("voxels");
    for z in 0..N {
        for y in 0..N {
            for x in 0..N {
                let t = tissue(x, y, z).1;
                let t = if t > 1 {
                    t + rng.below(7) - 3
                } else {
                    rng.below(3)
                };
                data[(x + N * (y + N * z)) as usize] = t.clamp(0, 255) as u8;
            }
        }
    }
    m
}

/// The atlas's bytes: priors every 2 mm (44^3), nodes every 4 (22^3); each prior point the label
/// of its block's corner and centre; each node one class for every label of its priors.
fn atlas() -> Vec<u8> {
    let (np, nn) = (N / 2, N / 4);
    let labels = |x: i32, y: i32, z: i32| -> Vec<(i32, f32)> {
        let a = tissue(2 * x + 1, 2 * y + 1, 2 * z + 1).0;
        let b = tissue(2 * x, 2 * y, 2 * z).0;
        if a == b {
            vec![(a, 1.0)]
        } else {
            vec![(a, 0.75), (b, 0.25)]
        }
    };
    let mut d = Vec::new();
    let i = |d: &mut Vec<u8>, v: i32| d.extend_from_slice(&v.to_be_bytes());
    let f = |d: &mut Vec<u8>, v: f32| d.extend_from_slice(&v.to_be_bytes());
    f(&mut d, 5.0);
    f(&mut d, 2.0);
    f(&mut d, 4.0);
    // the grids, one input, no neighbour statistics (GCA_NO_MRF)
    for v in [np, np, np, nn, nn, nn, 1, 1] {
        i(&mut d, v);
    }
    for x in 0..nn {
        for y in 0..nn {
            for z in 0..nn {
                let mut ls: Vec<i32> = Vec::new();
                for k in 0..8 {
                    for (l, _) in labels(2 * x + (k & 1), 2 * y + (k >> 1 & 1), 2 * z + (k >> 2)) {
                        if !ls.contains(&l) {
                            ls.push(l);
                        }
                    }
                }
                i(&mut d, ls.len() as i32);
                i(&mut d, 20);
                for l in ls {
                    let mean = match l {
                        0 => 10,
                        24 => 28,
                        4 | 43 => 30,
                        2 | 41 => 110,
                        3 | 42 => 74,
                        7 | 46 => 104,
                        _ => 82,
                    };
                    i(&mut d, l);
                    f(&mut d, mean as f32);
                    f(&mut d, 25.0);
                }
            }
        }
    }
    for x in 0..np {
        for y in 0..np {
            for z in 0..np {
                let ls = labels(x, y, z);
                i(&mut d, ls.len() as i32);
                i(&mut d, 20);
                for (l, p) in ls {
                    i(&mut d, l);
                    f(&mut d, p);
                }
            }
        }
    }
    // the geometry (FILE_TAG, TAG_GCA_DIRCOS): the head's
    i(&mut d, 0xab2c);
    i(&mut d, 3);
    for v in [
        -1.0, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 1.0, 0.0, 2.0, -3.0, 5.0,
    ] {
        f(&mut d, v);
    }
    for v in [N, N, N] {
        i(&mut d, v);
    }
    for v in [1.0f32; 3] {
        f(&mut d, v);
    }
    d
}

/// The identity from the head's voxels to the atlas's.
fn transform() -> String {
    let info = "valid = 1  # volume info valid\nfilename = head.mgz\nvolume = 88 88 88\n\
                voxelsize = 1.0 1.0 1.0\nxras   = -1.0 0.0 0.0\nyras   = 0.0 0.0 -1.0\n\
                zras   = 0.0 1.0 0.0\ncras   = 2.0 -3.0 5.0\n";
    format!(
        "type      = 0 # LINEAR_VOX_TO_VOX\nnxforms   = 1\nmean      = 0.0 0.0 0.0\nsigma     = \
         10000.0\n1 4 4\n1.0 0.0 0.0 0.0 \n0.0 1.0 0.0 0.0 \n0.0 0.0 1.0 0.0 \n0.0 0.0 0.0 1.0 \n\
         src volume info\n{info}dst volume info\n{info}"
    )
}

/// The octahedron's sphere divided `n` times, as an icosahedron file: every edge's middle put on
/// the unit sphere.
fn sphere(n: usize) -> String {
    let mut v: Vec<[f64; 3]> = vec![
        [1.0, 0.0, 0.0],
        [-1.0, 0.0, 0.0],
        [0.0, 1.0, 0.0],
        [0.0, -1.0, 0.0],
        [0.0, 0.0, 1.0],
        [0.0, 0.0, -1.0],
    ];
    let mut f: Vec<[usize; 3]> = vec![
        [0, 2, 4],
        [2, 1, 4],
        [1, 3, 4],
        [3, 0, 4],
        [2, 0, 5],
        [1, 2, 5],
        [3, 1, 5],
        [0, 3, 5],
    ];
    for _ in 0..n {
        let mut middle = std::collections::HashMap::new();
        let mut mid = |a: usize, b: usize, v: &mut Vec<[f64; 3]>| {
            *middle.entry((a.min(b), a.max(b))).or_insert_with(|| {
                let (p, q) = (v[a.min(b)], v[a.max(b)]);
                let m = [p[0] + q[0], p[1] + q[1], p[2] + q[2]];
                let l = (m[0] * m[0] + m[1] * m[1] + m[2] * m[2]).sqrt();
                v.push([m[0] / l, m[1] / l, m[2] / l]);
                v.len() - 1
            })
        };
        let mut next = Vec::with_capacity(4 * f.len());
        for &[a, b, c] in &f {
            let (ab, bc, ca) = (mid(a, b, &mut v), mid(b, c, &mut v), mid(c, a, &mut v));
            next.extend([[a, ab, ca], [b, bc, ab], [c, ca, bc], [ab, bc, ca]]);
        }
        f = next;
    }
    let mut t = format!("{:8}\n", v.len());
    for (k, p) in v.iter().enumerate() {
        let _ = writeln!(t, "{:6} {:8.4} {:8.4} {:8.4}", k + 1, p[0], p[1], p[2]);
    }
    let _ = writeln!(t, "{:8}", f.len());
    for (k, x) in f.iter().enumerate() {
        let _ = writeln!(
            t,
            "{:6} {:6} {:6} {:6}",
            k + 1,
            x[0] + 1,
            x[1] + 1,
            x[2] + 1
        );
    }
    t
}

/// The shape's template: six pages of 16 x 32 floats (the curvature's mean and variance, its
/// count, the distance's), whole numbers over 16.
fn template() -> Vec<u8> {
    let (w, h) = (16u32, 32u32);
    let mut b: Vec<u8> = b"II*\0\x08\0\0\0".to_vec();
    let size = w * h * 4;
    for page in 0..6u32 {
        let at = b.len() as u32;
        let data = at + 2 + 10 * 12 + 4;
        b.extend_from_slice(&10u16.to_le_bytes());
        for (tag, ty, v) in [
            (256u16, 3u16, w),
            (257, 3, h),
            (258, 3, 32),
            (259, 3, 1),
            (262, 3, 1),
            (273, 4, data),
            (274, 3, 4),
            (277, 3, 1),
            (279, 4, size),
            (284, 3, 1),
        ] {
            b.extend_from_slice(&tag.to_le_bytes());
            b.extend_from_slice(&ty.to_le_bytes());
            b.extend_from_slice(&1u32.to_le_bytes());
            b.extend_from_slice(&v.to_le_bytes());
        }
        let next = if page == 5 { 0 } else { data + size };
        b.extend_from_slice(&next.to_le_bytes());
        for v in 0..h {
            for u in 0..w {
                let wave = ((u * 3 + v * 5) % 16) as f32;
                let x = match page {
                    0 | 3 => (wave - 8.0) / 16.0,
                    1 | 4 => (wave + 4.0) / 8.0,
                    _ => 40.0,
                };
                b.extend_from_slice(&x.to_le_bytes());
            }
        }
    }
    b
}

/// Writes the inputs into `dir`.
pub fn write_inputs(dir: &Path) {
    let home = dir.join("home");
    std::fs::create_dir_all(home.join("lib/bem")).expect("a folder");
    std::fs::create_dir_all(home.join("average")).expect("a folder");
    let put = |p: &str, b: &[u8]| std::fs::write(dir.join(p), b).expect("an input");
    put("home/lib/bem/ic4.tri", sphere(3).as_bytes());
    put("home/lib/bem/ic5.tri", sphere(3).as_bytes());
    put(
        "home/average/rigidly_aligned_brain_template.tif",
        &template(),
    );
    put("head.gca", &atlas());
    put("id.lta", transform().as_bytes());
    let mut g = Globals::new(UpstreamDefects::Fix);
    let (mut o, mut e) = (Vec::new(), Vec::new());
    mri_write(
        &mut g,
        &mut o,
        &mut e,
        &Environment::default(),
        Some(dir),
        &mut head(),
        "head.mgz",
        None,
        MGZ_INTENT_UNKNOWN,
    )
    .expect("the head");
}

/// An output's digest as SHA-256 hex: a volume's dimensions, voxels and geometry; a surface's
/// bytes without its creation line; `absent` for a file the run did not write.
pub fn digest(path: &Path) -> String {
    let mut h = Sha256::new();
    if path.extension().is_some_and(|e| e == "mgz") {
        if !path.exists() {
            return "absent".to_owned();
        }
        let mut g = Globals::new(UpstreamDefects::Fix);
        let (mut o, mut e) = (Vec::new(), Vec::new());
        let env = Environment::default();
        let name = path.to_str().expect("a name");
        let m = mri_read_volume(&mut g, &mut o, &mut e, &env, None, name)
            .expect("a volume")
            .expect("a volume");
        let v = &m.vg;
        h.update(format!(
            "{} {} {} {}\n",
            v.width, v.height, v.depth, m.mtype
        ));
        for x in [
            v.xsize, v.ysize, v.zsize, v.x_r, v.x_a, v.x_s, v.y_r, v.y_a, v.y_s, v.z_r, v.z_a,
            v.z_s, v.c_r, v.c_a, v.c_s,
        ] {
            h.update(x.to_bits().to_le_bytes());
        }
        h.update(m.chunk.as_ref().expect("voxels"));
    } else {
        let Ok(b) = std::fs::read(path) else {
            return "absent".to_owned();
        };
        let k = b.windows(2).position(|w| w == b"\n\n").expect("a surface");
        h.update(&b[..3]);
        h.update(&b[k..]);
    }
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

/// The two streams as the golden hash takes them: standard output, then standard error without
/// larmorx's notices; the process's memory (the `heap usage = ` line on Linux, `getting memoryused
/// failed`, without a new line, on standard error where it cannot be read) and the main
/// basin's size (FS-1656: heap addresses in FreeSurfer) left out.
pub fn mask(out: &str, err: &str) -> String {
    let mut t = String::new();
    let mut size = false;
    for l in out.split_inclusive('\n') {
        if l.contains("heap usage = ") {
            // printed only where the process's memory can be read (Linux)
            continue;
        } else if let Some(k) = l.find("main basin size=") {
            t.push_str(&l[..k]);
            t.push_str("main basin size\n");
            size = true;
            continue;
        } else if size {
            t.push_str("its volume\n");
        } else {
            t.push_str(l);
        }
        size = false;
    }
    t.push_str("--\n");
    let err = err.replace("getting memoryused failed", "");
    for l in err.split_inclusive('\n') {
        // the missing input's whole path is the folder's
        if let Some(k) = l.find("nosuch.mgz") {
            t.push_str("..");
            t.push_str(&l[k..]);
        } else if !l.starts_with("larmorx: ") {
            t.push_str(l);
        }
    }
    t
}

/// Runs case `k` in `dir` (which holds the inputs) with `mode` and `--rounding`'s value on
/// `threads` threads: the exit status and the two streams (masked by [`mask`]).
pub fn run_case(
    dir: &Path,
    k: usize,
    mode: UpstreamDefects,
    threads: usize,
    rounding: &str,
) -> (i32, String) {
    for name in OUTPUTS[k] {
        let _ = std::fs::remove_file(dir.join(name));
    }
    let home = dir.join("home");
    let env = Environment::from_pairs([
        ("FREESURFER_HOME", home.to_str().expect("a name")),
        ("LARMORX_ROUNDING", rounding),
    ]);
    let mut g = Globals::of_original_rounding(&Settings {
        mode,
        env: env.clone(),
        ..Settings::default()
    });
    g.threads = threads;
    let mut said: Vec<u8> = Vec::new();
    let streams = cstdout::streams(&g, &mut said);
    let mut err: Vec<u8> = Vec::new();
    let status = {
        let mut terr = log::TrackedErr::new(&g, &mut err);
        let mut cerr = streams.err(&mut terr);
        let mut cout = streams.out();
        let mut r = Run {
            out: &mut cout,
            err: &mut cerr,
            env: &env,
            dir: Some(dir),
            hook: None,
            surf_hook: None,
            corrected: Vec::new(),
            no_conform: true,
        };
        match ws_main(&mut g, &mut r, &cases()[k]) {
            Ok(code) => i32::from(code),
            Err(f) => i32::from(f.status()),
        }
    };
    streams.finish(status == 139 && g.notices.reproduce());
    let text = mask(
        &String::from_utf8_lossy(&said),
        &String::from_utf8_lossy(&err),
    );
    (
        status,
        text.replace(home.to_str().expect("a name"), "@HOME@"),
    )
}

/// The golden text of every case's status, streams and outputs' digests.
pub fn cases_text(dir: &Path, mode: UpstreamDefects, threads: usize, rounding: &str) -> String {
    let mut t = String::new();
    for (k, outputs) in OUTPUTS.iter().enumerate() {
        let (status, text) = run_case(dir, k, mode, threads, rounding);
        let _ = write!(t, "case {k} {status}\n{}\n", text.trim_end_matches('\n'));
        for name in *outputs {
            let _ = writeln!(t, "{name} {}", digest(&dir.join(name)));
        }
    }
    t
}
