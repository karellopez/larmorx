// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mris_extract_main_component`'s golden cases: surfaces made with integer arithmetic only (the
//! same bytes on every platform), written by the port: the tessellations (`mri_tessellate`, the
//! port, `reproduce`) of a 32^3 volume holding several separate pieces of the label 255 (a ball,
//! a smaller ball, a 2^3 cube, a lone voxel, two voxels meeting at an edge, two at a corner, a
//! ring) and one ball of the label 127, in tkregister and in scanner space, and a triangle file
//! of a lone vertex, two tetrahedra and a strip. The program run on them, and each output's
//! digest. Shared by the test `mris_extract_main_component_golden` and the example
//! `fs_extract_main_golden`, with which `validation/probes/fs-extract-main/prog.py --golden` runs
//! the official program on the same inputs.
#![allow(dead_code)]

use std::path::Path;

use larmorx_core::defects::UpstreamDefects;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::run::{Environment, Settings};
use larmorx_freesurfer_io::mriio::mri_write;
use larmorx_freesurfer_mri::mri::{MRI_UCHAR, Mri, mri_alloc};
use sha2::{Digest, Sha256};

/// The size of the coronal volume.
pub const N: i32 = 32;

/// The command lines: the pieces' main component (a quadrangle file in, a triangle file out); one
/// component; scanner space; the triangle file (a lone vertex, a tie between two tetrahedra);
/// ASCII, GIFTI, STL and VTK outputs; recon-all's call in place; the help (no argument, one); a
/// missing input; a volume as the input; an output into a missing folder (FS-1396), also as
/// STL; an argument more.
pub fn cases() -> Vec<Vec<String>> {
    let c: [&[&str]; 16] = [
        &["lh.pieces.nofix", "lh.main"],
        &["rh.one.nofix", "rh.one"],
        &["lh.pieces.real", "lh.main.real"],
        &["tri.surf", "tri.main"],
        &["lh.pieces.nofix", "lh.main.asc"],
        &["lh.pieces.nofix", "lh.main.gii"],
        &["lh.pieces.nofix", "lh.main.stl"],
        &["lh.pieces.nofix", "lh.main.vtk"],
        &["lh.inplace", "lh.inplace"],
        &[],
        &["lh.pieces.nofix"],
        &["missing", "lh.x"],
        &["pieces.mgz", "lh.x"],
        &["lh.pieces.nofix", "nodir/lh.x"],
        &["lh.pieces.nofix", "nodir/lh.x.stl"],
        &["lh.pieces.nofix", "lh.more", "more"],
    ];
    c.iter()
        .map(|a| a.iter().map(|w| (*w).to_owned()).collect())
        .collect()
}

/// The files each case may write (compared by digest).
pub const OUTPUTS: [&[&str]; 16] = [
    &["lh.main"],
    &["rh.one"],
    &["lh.main.real"],
    &["tri.main"],
    &["lh.main.asc"],
    &["lh.main.gii"],
    &["lh.main.stl"],
    &["lh.main.vtk"],
    &["lh.inplace"],
    &[],
    &[],
    &["lh.x"],
    &["lh.x"],
    &[],
    &[],
    &["lh.more", "more"],
];

/// The inputs [`write_inputs`] writes.
pub const INPUTS: [&str; 6] = [
    "pieces.mgz",
    "lh.pieces.nofix",
    "lh.pieces.real",
    "rh.one.nofix",
    "lh.inplace",
    "tri.surf",
];

fn io() -> (std::io::Sink, std::io::Sink) {
    (std::io::sink(), std::io::sink())
}

/// `(2x - 2a)^2 + (2y - 2b)^2 + (2z - 2c)^2 < 4 r^2`: inside the ball of centre `(a, b, c)`
/// (voxel corners at half steps) and radius `r`.
fn ball(x: i32, y: i32, z: i32, c: (i32, i32, i32), r: i32) -> bool {
    let (dx, dy, dz) = (2 * (x - c.0) + 1, 2 * (y - c.1) + 1, 2 * (z - c.2) + 1);
    dx * dx + dy * dy + dz * dz < 4 * r * r
}

/// The volume's label at a voxel: 255 in the pieces, 127 in the one ball, else 0.
pub fn label(x: i32, y: i32, z: i32) -> u32 {
    let ring = z == 26 && (18..24).contains(&x) && (14..20).contains(&y) && {
        let inner = (19..23).contains(&x) && (15..19).contains(&y);
        !inner
    };
    let pieces = ball(x, y, z, (10, 16, 14), 6)
        || ball(x, y, z, (24, 8, 8), 3)
        || ((23..25).contains(&x) && (23..25).contains(&y) && (22..24).contains(&z))
        || (x, y, z) == (28, 4, 28)
        || (x, y, z) == (4, 28, 4)
        || (x, y, z) == (5, 29, 4)
        || (x, y, z) == (28, 28, 10)
        || (x, y, z) == (29, 29, 11)
        || ring;
    if pieces {
        255
    } else if ball(x, y, z, (6, 6, 26), 3) {
        127
    } else {
        0
    }
}

fn volume(g: &mut Globals) -> Mri {
    let (mut o, mut e) = io();
    let mut m = mri_alloc(g, &mut o, &mut e, N, N, N, MRI_UCHAR).expect("a volume");
    m.vg.xsize = 1.0;
    m.vg.ysize = 1.0;
    m.vg.zsize = 1.0;
    [m.vg.x_r, m.vg.x_a, m.vg.x_s] = [-1.0, 0.0, 0.0];
    [m.vg.y_r, m.vg.y_a, m.vg.y_s] = [0.0, 0.0, -1.0];
    [m.vg.z_r, m.vg.z_a, m.vg.z_s] = [0.0, 1.0, 0.0];
    // a scanner centre off the origin, so scanner and tkregister coordinates differ
    [m.vg.c_r, m.vg.c_a, m.vg.c_s] = [3.0, -5.0, 7.0];
    let c = m.chunk.as_mut().expect("voxels");
    for z in 0..N {
        for y in 0..N {
            for x in 0..N {
                c[((z * N + y) * N + x) as usize] = label(x, y, z) as u8;
            }
        }
    }
    m
}

/// A binary triangle file: no tags (no volume geometry), coordinates small integers.
fn triangle_file(v: &[[i32; 3]], f: &[[i32; 3]]) -> Vec<u8> {
    let mut b = vec![0xff, 0xff, 0xfe];
    b.extend_from_slice(b"created by golden on Mon Dec 14 12:00:00 2026\n\n");
    b.extend_from_slice(&(v.len() as i32).to_be_bytes());
    b.extend_from_slice(&(f.len() as i32).to_be_bytes());
    for p in v {
        for &c in p {
            b.extend_from_slice(&(c as f32).to_be_bytes());
        }
    }
    for q in f {
        for &x in q {
            b.extend_from_slice(&x.to_be_bytes());
        }
    }
    b
}

/// The triangle file's surface: a lone vertex (0), a tetrahedron (1-4), another (5-8), a strip of
/// two triangles (9-12): the tetrahedra and the strip tie at 4 vertices; the first is kept.
fn tri_surf() -> Vec<u8> {
    let v = [
        [0, 0, 0],
        [10, 0, 0],
        [12, 0, 0],
        [10, 2, 0],
        [10, 0, 2],
        [-10, 0, 0],
        [-8, 0, 0],
        [-10, 2, 0],
        [-10, 0, 2],
        [0, 10, 0],
        [2, 10, 0],
        [0, 12, 0],
        [2, 12, 1],
    ];
    let f = [
        [1, 3, 2],
        [1, 2, 4],
        [1, 4, 3],
        [2, 3, 4],
        [5, 7, 6],
        [5, 6, 8],
        [5, 8, 7],
        [6, 7, 8],
        [9, 10, 11],
        [10, 12, 11],
    ];
    triangle_file(&v, &f)
}

/// Runs the port's `mri_tessellate` (`reproduce`) in `dir`.
fn tessellate(dir: &Path, args: &[&str]) {
    let settings = Settings {
        threads: 1,
        mode: UpstreamDefects::Reproduce,
        env: Environment::from_pairs([("OMP_NUM_THREADS", "1")]),
        dir: Some(dir.to_path_buf()),
    };
    let args: Vec<String> = args.iter().map(|w| (*w).to_owned()).collect();
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let status = larmorx_freesurfer_topology::mri_tessellate::main::run(
        &args, &settings, &mut out, &mut err,
    );
    assert_eq!(status, 0, "{}", String::from_utf8_lossy(&err));
}

/// Writes the inputs into `dir` (the same bytes every time but for the tessellations' dates).
pub fn write_inputs(dir: &Path) {
    let mut g = Globals::new(UpstreamDefects::Reproduce);
    let env = Environment::default();
    let mut m = volume(&mut g);
    let (mut o, mut e) = io();
    std::fs::create_dir_all(dir).expect("a folder");
    for name in INPUTS {
        let _ = std::fs::remove_file(dir.join(name));
    }
    let p = dir.join(INPUTS[0]);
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
    tessellate(dir, &["pieces.mgz", "255", "lh.pieces.nofix"]);
    tessellate(dir, &["-n", "pieces.mgz", "255", "lh.pieces.real"]);
    tessellate(dir, &["pieces.mgz", "127", "rh.one.nofix"]);
    std::fs::copy(dir.join("lh.pieces.nofix"), dir.join("lh.inplace")).expect("a copy");
    std::fs::write(dir.join("tri.surf"), tri_surf()).expect("written");
}

/// A surface file's digest: its bytes with the volatile parts left out (a triangle file's
/// `created by <user> on <date>` line; a GIFTI file's `UserName` and `Date` values), as SHA-256
/// hex; `absent` for a file the run did not write.
pub fn digest(path: &Path) -> String {
    let Ok(mut b) = std::fs::read(path) else {
        return "absent".to_owned();
    };
    if b.starts_with(b"<?xml") {
        for name in ["UserName", "Date"] {
            b = without_gifti_value(&b, name);
        }
    }
    let mut h = Sha256::new();
    if b.starts_with(&[0xff, 0xff, 0xfe])
        && let Some(k) = b.windows(2).position(|w| w == b"\n\n")
    {
        h.update(&b[..3]);
        h.update(&b[k..]);
    } else {
        h.update(&b);
    }
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

/// A GIFTI file's bytes without the value of its first metadata entry `name`.
fn without_gifti_value(b: &[u8], name: &str) -> Vec<u8> {
    let key = format!("<Name><![CDATA[{name}]]></Name>");
    let find = |hay: &[u8], pat: &[u8]| hay.windows(pat.len()).position(|w| w == pat);
    let Some(k) = find(b, key.as_bytes()) else {
        return b.to_vec();
    };
    let open = b"<Value><![CDATA[";
    let Some(v) = find(&b[k..], open).map(|v| k + v + open.len()) else {
        return b.to_vec();
    };
    let Some(e) = find(&b[v..], b"]]></Value>").map(|e| v + e) else {
        return b.to_vec();
    };
    [&b[..v], &b[e..]].concat()
}

/// The two streams as the golden hash takes them: standard output, then standard error without
/// larmorx's notices.
pub fn mask(out: &str, err: &str) -> String {
    let mut t = String::new();
    t.push_str(out);
    t.push_str("--\n");
    for l in err.split_inclusive('\n') {
        if !l.starts_with("larmorx: ") {
            t.push_str(l);
        }
    }
    t
}

/// Runs `args` in `dir` (the inputs written again there, every case's outputs removed first) with
/// `mode`: the exit status and the two streams (masked by [`mask`]).
pub fn run_args(dir: &Path, args: &[String], mode: UpstreamDefects) -> (u8, String) {
    for outs in OUTPUTS {
        for name in outs {
            let _ = std::fs::remove_file(dir.join(name));
        }
    }
    write_inputs(dir);
    let settings = Settings {
        threads: 1,
        mode,
        env: Environment::from_pairs([("OMP_NUM_THREADS", "1"), ("USER", "golden")]),
        dir: Some(dir.to_path_buf()),
    };
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let status = larmorx_freesurfer_topology::mris_extract_main_component::main::run(
        args, &settings, &mut out, &mut err,
    );
    let text = mask(
        &String::from_utf8_lossy(&out),
        &String::from_utf8_lossy(&err),
    );
    (status, text)
}

/// Runs case `k` in `dir` with `mode` ([`run_args`]).
pub fn run_case(dir: &Path, k: usize, mode: UpstreamDefects) -> (u8, String) {
    run_args(dir, &cases().swap_remove(k), mode)
}
