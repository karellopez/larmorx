// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The golden cases of `mris_defects_pointset`, shared by the test
//! (`tests/mris_defects_pointset_golden.rs`) and the example `fs_defects_pointset_golden`, which
//! writes the same inputs for the official program (`validation/probes/fs-defects-pointset/
//! prog.py --golden`). The surfaces are `mris_extract_main_component`'s golden inputs (a
//! tessellated 32^3 volume with a valid volume geometry, and a hand-made surface of 13 vertices
//! without one); the defect numbers, labels and overlays are made with integer arithmetic, the
//! special values from their bits.

#![allow(dead_code)]

use std::path::Path;

use larmorx_core::defects::UpstreamDefects;
use larmorx_freesurfer_core::run::{Environment, Settings};
use sha2::{Digest, Sha256};

#[path = "../mris_extract_main_component_golden/common.rs"]
mod emc;

/// The arguments of each case.
pub fn cases() -> Vec<Vec<String>> {
    let c: [&[&str]; 20] = [
        &["-s", "lh.pieces.nofix", "-d", "defects.mgh", "-o", "a.json"],
        &[
            "--surf",
            "lh.pieces.nofix",
            "--defects",
            "defects.mgh",
            "--out",
            "b.json",
            "--label",
            "cortex.label",
        ],
        &[
            "-s",
            "lh.pieces.nofix",
            "-d",
            "defects.int.mgh",
            "-o",
            "c.pts",
            "-c",
        ],
        &["-s", "tri.surf", "-d", "tri.defect_labels", "-o", "d.json"],
        &["-s", "lh.pieces.nofix", "-d", "frac.mgh", "-o", "e.json"],
        &[
            "-s",
            "lh.pieces.nofix",
            "-d",
            "fraconly.mgh",
            "-o",
            "f.json",
        ],
        &["-s", "lh.pieces.nofix", "-d", "odd.mgh", "-o", "g.json"],
        &["-s", "lh.pieces.nofix", "-d", "short.mgh", "-o", "h.json"],
        &[
            "-s",
            "lh.pieces.nofix",
            "-d",
            "defects.mgh",
            "-o",
            "i.json",
            "-l",
            "bad.label",
        ],
        &[
            "-s",
            "lh.pieces.nofix",
            "-d",
            "defects.mgh",
            "-o",
            "nodir/j.json",
        ],
        &["-s", "missing.surf", "-d", "defects.mgh", "-o", "k.json"],
        &["-s", "lh.pieces.nofix", "-d", "missing.mgh", "-o", "k.json"],
        &[
            "-s",
            "lh.pieces.nofix",
            "-d",
            "defects.mgh",
            "-o",
            "k.json",
            "-l",
            "missing.label",
        ],
        &[],
        &["-h"],
        &["-s", "lh.pieces.nofix", "-d", "defects.mgh"],
        &[
            "-s",
            "lh.pieces.nofix",
            "-d",
            "defects.mgh",
            "-o",
            "l.json",
            "--bogus",
        ],
        &[
            "-s",
            "tri.surf",
            "-d",
            "tri.defect_labels",
            "-o",
            "m.pts",
            "--control",
        ],
        &["--version"],
        &["-s", "tri.badvg", "-d", "tri.defect_labels", "-o", "n.json"],
    ];
    c.iter()
        .map(|a| a.iter().map(|w| (*w).to_owned()).collect())
        .collect()
}

/// The files each case may write.
pub const OUTPUTS: [&[&str]; 20] = [
    &["a.json"],
    &["b.json"],
    &["c.pts"],
    &["d.json"],
    &["e.json"],
    &["f.json"],
    &["g.json"],
    &["h.json"],
    &["i.json"],
    &[],
    &["k.json"],
    &["k.json"],
    &["k.json"],
    &[],
    &[],
    &[],
    &["l.json"],
    &["m.pts"],
    &[],
    &["n.json"],
];

/// The vertex count of a binary surface: a quadrangle file's three-byte count after its magic
/// number, or a triangle file's four-byte count after its two text lines.
fn vertex_count(path: &Path) -> usize {
    let b = std::fs::read(path).expect("a surface");
    if b[..3] == [0xff, 0xff, 0xfe] {
        let k = b
            .windows(2)
            .position(|w| w == b"\n\n")
            .expect("the creation line")
            + 2;
        return i32::from_be_bytes(b[k..k + 4].try_into().expect("4 bytes")) as usize;
    }
    (usize::from(b[3]) << 16) | (usize::from(b[4]) << 8) | usize::from(b[5])
}

/// An MGH file of `width` x 1 x 1 voxels of `mtype` (1 int, 3 float), the voxels' big-endian
/// bits given, no geometry.
fn mgh(width: usize, mtype: i32, bits: &[u32]) -> Vec<u8> {
    let mut b = Vec::new();
    for v in [1, width as i32, 1, 1, 1, mtype, 0] {
        b.extend_from_slice(&v.to_be_bytes());
    }
    b.extend_from_slice(&0i16.to_be_bytes());
    b.resize(284, 0);
    for &x in bits {
        b.extend_from_slice(&x.to_be_bytes());
    }
    b
}

/// A curvature file ("new" format) of the values' bits.
fn curv(faces: i32, bits: &[u32]) -> Vec<u8> {
    let mut b = vec![0xff, 0xff, 0xff];
    for v in [bits.len() as i32, faces, 1] {
        b.extend_from_slice(&v.to_be_bytes());
    }
    for &x in bits {
        b.extend_from_slice(&x.to_be_bytes());
    }
    b
}

/// The defect number of vertex `v` (as a float's bits): 1, 2, 2, -, -, 4 by `v` mod 13, else 0
/// (defect 3 has no vertex).
fn defect(v: usize) -> f32 {
    match v % 13 {
        0 => 1.0,
        1 | 2 => 2.0,
        5 => 4.0,
        _ => 0.0,
    }
}

const NAN_BITS: u32 = 0x7fc0_0000;

/// An ASCII label of the vertices `vnos` (coordinates 0, statistic 0).
fn label(vnos: &[usize]) -> Vec<u8> {
    let mut s = String::from("#!ascii label  , from subject golden vox2ras=TkReg\n");
    s.push_str(&format!("{}\n", vnos.len()));
    for v in vnos {
        s.push_str(&format!("{v}  0.000  0.000  0.000 0.0000000000\n"));
    }
    s.into_bytes()
}

/// Writes the inputs into `dir`: `mris_extract_main_component`'s golden inputs, then the
/// overlays and labels.
pub fn write_inputs(dir: &Path) {
    emc::write_inputs(dir);
    let nv = vertex_count(&dir.join("lh.pieces.nofix"));
    let w = |name: &str, b: Vec<u8>| std::fs::write(dir.join(name), b).expect("written");
    let f = |vals: &dyn Fn(usize) -> u32| (0..nv).map(vals).collect::<Vec<u32>>();
    w("defects.mgh", mgh(nv, 3, &f(&|v| defect(v).to_bits())));
    w(
        "defects.int.mgh",
        mgh(nv, 1, &f(&|v| defect(v) as i32 as u32)),
    );
    let half = 0.5f32.to_bits();
    w(
        "frac.mgh",
        mgh(
            nv,
            3,
            &f(&|v| {
                if v % 13 == 7 {
                    half
                } else {
                    defect(v).to_bits()
                }
            }),
        ),
    );
    w(
        "fraconly.mgh",
        mgh(nv, 3, &f(&|v| if v % 13 == 7 { half } else { 0 })),
    );
    w(
        "odd.mgh",
        mgh(
            nv,
            3,
            &f(&|v| match v % 13 {
                0 => NAN_BITS,
                1 => 3.0e9f32.to_bits(),
                2 => (-5.0f32).to_bits(),
                3 => 2.5f32.to_bits(),
                4 => (-0.5f32).to_bits(),
                _ => 0,
            }),
        ),
    );
    w(
        "short.mgh",
        mgh(nv - 1, 3, &f(&|v| defect(v).to_bits())[1..]),
    );
    let cortex: Vec<usize> = (0..nv).filter(|v| v % 3 == 0).collect();
    w("cortex.label", label(&cortex));
    w("bad.label", label(&[0, 3, nv + 5]));
    let tri: Vec<u32> = [1, 1, 0, 2, 0, 2, 2, 0, 0, 3, 3, 3, 0]
        .iter()
        .map(|&x| (x as f32).to_bits())
        .collect();
    w("tri.defect_labels", curv(10, &tri));
    // the 13-vertex surface with a volume geometry whose voxels have no size (a tkregister
    // vox2ras that cannot be inverted)
    let mut badvg = std::fs::read(dir.join("tri.surf")).expect("the surface");
    badvg.extend_from_slice(&20i32.to_be_bytes());
    badvg.extend_from_slice(
        b"valid = 1  # volume info valid\nfilename = none\nvolume = 8 8 8\n\
          voxelsize = 0 0 0\nxras   = -1 0 0\nyras   = 0 0 -1\nzras   = 0 1 0\n\
          cras   = 0 0 0\n",
    );
    w("tri.badvg", badvg);
}

/// A file's SHA-256, or `absent`.
pub fn digest(path: &Path) -> String {
    let Ok(b) = std::fs::read(path) else {
        return "absent".to_owned();
    };
    Sha256::digest(&b)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// A line with the folder of `missing.mgh` (the MGH reader names the file by its full path)
/// masked: `mghRead(<dir>/missing.mgh, ...`, whatever form the folder takes on the platform.
fn without_folder(l: &str) -> String {
    match (l.find("mghRead("), l.find("missing.mgh")) {
        (Some(a), Some(b)) if a + 8 <= b => format!("{}<dir>/{}", &l[..a + 8], &l[b..]),
        _ => l.to_owned(),
    }
}

/// The two streams as the golden hash takes them: standard output (the peak virtual memory of
/// `#VMPC#` masked), then standard error without larmorx's notices (the folder of a missing
/// overlay masked: [`without_folder`]).
pub fn mask(out: &str, err: &str) -> String {
    let mut t = String::new();
    for l in out.split_inclusive('\n') {
        match l.strip_prefix("#VMPC# mris_defects_pointset ") {
            Some(_) => t.push_str("#VMPC# mris_defects_pointset <peak>\n"),
            None => t.push_str(&without_folder(l)),
        }
    }
    t.push_str("--\n");
    for l in err.split_inclusive('\n') {
        if !l.starts_with("larmorx: ") {
            t.push_str(&without_folder(l));
        }
    }
    t
}

/// Runs `args` in `dir` (whose inputs were written) with `mode` on `threads` threads, every
/// case's outputs removed first: the exit status and the two streams (masked by [`mask`]).
pub fn run_args(
    dir: &Path,
    args: &[String],
    mode: UpstreamDefects,
    threads: usize,
) -> (u8, String) {
    for outs in OUTPUTS {
        for name in outs {
            let _ = std::fs::remove_file(dir.join(name));
        }
    }
    let settings = Settings {
        threads,
        mode,
        env: Environment::from_pairs([("OMP_NUM_THREADS", "1"), ("USER", "golden")]),
        dir: Some(dir.to_path_buf()),
    };
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let status = larmorx_freesurfer_topology::mris_defects_pointset::main::run(
        args, &settings, &mut out, &mut err,
    );
    let text = mask(
        &String::from_utf8_lossy(&out),
        &String::from_utf8_lossy(&err),
    );
    (status, text)
}

/// Runs case `k` in `dir` with `mode` ([`run_args`], one thread).
pub fn run_case(dir: &Path, k: usize, mode: UpstreamDefects) -> (u8, String) {
    run_args(dir, &cases().swap_remove(k), mode, 1)
}
