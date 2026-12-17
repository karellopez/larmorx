// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mri_tessellate`'s golden cases: 32^3 volumes made with integer arithmetic only (the same bytes
//! on every platform) on a coronal 1 mm grid centred on the origin, written by the port: a filled
//! volume (`filled.mgz`, bytes: a rough ball whose columns below 16 hold 255 and the others 127,
//! touching the volume's sides), its `float` form with fractions and values above 255
//! (`filled_float.mgz`), and a segmentation (`aseg.mgz`, bytes: several labels, the hippocampi 17
//! and 53 among them). The program run on them, and each output's digest. Shared by the test
//! `mri_tessellate_golden` and the example `fs_tessellate_golden`, with which
//! `validation/probes/fs-tessellate/prog.py --golden` runs the official program on the same inputs.
#![allow(dead_code)]

use std::path::Path;

use larmorx_core::defects::UpstreamDefects;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::run::{Environment, Settings};
use larmorx_freesurfer_io::mriio::mri_write;
use larmorx_freesurfer_mri::mri::{MRI_FLOAT, MRI_UCHAR, Mri, mri_alloc};
use sha2::{Digest, Sha256};

/// The size of the coronal volumes.
pub const N: i32 = 32;

/// The command lines: recon-all's two calls; the label from the output's name; `-a`, `-n`, `-h`;
/// a `float` input; `-new` (the library's tessellation, a triangle file); a label without voxels;
/// the vertex limit reached and a negative one (FS-174); `-seed` then an unknown option; a label
/// that is not a number (FS-1339); a name starting with `h.` (FS-1338) and one without a
/// hemisphere; a missing input; an output into a missing folder; no arguments; `-u`; `-maxv`
/// without its value (FS-1337: a crash); `--VERSION`.
pub fn cases() -> Vec<Vec<String>> {
    let c: [&[&str]; 22] = [
        &["filled.mgz", "255", "lh.orig.nofix"],
        &["filled.mgz", "127", "rh.orig.nofix"],
        &["filled.mgz", "lh.auto"],
        &["filled.mgz", "sub.rh.auto"],
        &["-a", "aseg.mgz", "0", "all.surf"],
        &["-n", "filled.mgz", "255", "lh.real"],
        &["-h", "aseg.mgz", "17", "lh.hippo"],
        &["filled_float.mgz", "255", "lh.float"],
        &["-new", "filled.mgz", "127", "rh.new"],
        &["filled.mgz", "200", "lh.empty"],
        &["-maxv", "40", "filled.mgz", "255", "lh.maxv"],
        &["-max_vertices", "-1", "filled.mgz", "255", "lh.neg"],
        &["-seed", "5", "-z"],
        &["filled.mgz", "abc", "lh.abc"],
        &["filled.mgz", "h.orig"],
        &["filled.mgz", "out.surf"],
        &["missing.mgz", "255", "lh.missing"],
        &["filled.mgz", "255", "nodir/lh.x"],
        &[],
        &["-u"],
        &["-maxv"],
        &["--VERSION"],
    ];
    c.iter()
        .map(|a| a.iter().map(|w| (*w).to_owned()).collect())
        .collect()
}

/// The files each case may write (compared by digest).
pub const OUTPUTS: [&[&str]; 22] = [
    &["lh.orig.nofix"],
    &["rh.orig.nofix"],
    &["lh.auto"],
    &["sub.rh.auto"],
    &["all.surf"],
    &["lh.real"],
    &["lh.hippo"],
    &["lh.float"],
    &["rh.new"],
    &["lh.empty"],
    &["lh.maxv"],
    &["lh.neg"],
    &[],
    &["lh.abc"],
    &["h.orig"],
    &["out.surf"],
    &["lh.missing"],
    &[],
    &[],
    &[],
    &[],
    &[],
];

/// The inputs' names, removed before they are written again.
pub const INPUTS: [&str; 3] = ["filled.mgz", "filled_float.mgz", "aseg.mgz"];

fn io() -> (std::io::Sink, std::io::Sink) {
    (std::io::sink(), std::io::sink())
}

/// A 32^3 volume of `mtype` whose voxel `(x, y, z)` holds the bits `f(x, y, z)`, with coronal
/// voxels of 1 mm centred on the origin.
fn volume(g: &mut Globals, mtype: i32, f: impl Fn(i32, i32, i32) -> u32) -> Mri {
    let (mut o, mut e) = io();
    let mut m = mri_alloc(g, &mut o, &mut e, N, N, N, mtype).expect("a volume");
    m.vg.xsize = 1.0;
    m.vg.ysize = 1.0;
    m.vg.zsize = 1.0;
    [m.vg.x_r, m.vg.x_a, m.vg.x_s] = [-1.0, 0.0, 0.0];
    [m.vg.y_r, m.vg.y_a, m.vg.y_s] = [0.0, 0.0, -1.0];
    [m.vg.z_r, m.vg.z_a, m.vg.z_s] = [0.0, 1.0, 0.0];
    let bytes = m.bytes_per_vox;
    let c = m.chunk.as_mut().expect("voxels");
    for z in 0..N {
        for y in 0..N {
            for x in 0..N {
                let i = ((z * N + y) * N + x) as usize * bytes;
                let v = f(x, y, z);
                if bytes == 1 {
                    c[i] = v as u8;
                } else {
                    c[i..i + 4].copy_from_slice(&v.to_le_bytes());
                }
            }
        }
    }
    m
}

/// A small pseudo-random integer of the voxel, 0 to `n - 1`.
fn jitter(x: i32, y: i32, z: i32, n: i32) -> i32 {
    (x * 73 + y * 151 + z * 283 + x * y * 7 + y * z * 13 + x * z * 3) % n
}

/// Inside the ball of squared radius 169 (in half voxels: 4 * 169) around the centre, with a rough
/// edge; a bar along the columns at rows 15 and 16, slices 15 and 16 reaches both sides.
fn inside(x: i32, y: i32, z: i32) -> bool {
    let r = (2 * x - 31) * (2 * x - 31) + (2 * y - 31) * (2 * y - 31) + (2 * z - 31) * (2 * z - 31);
    let rough = 4 * (169 + 12 * jitter(x, y, z, 5) - 24);
    r < rough || ((15..17).contains(&y) && (15..17).contains(&z))
}

/// The filled volume: 255 in the columns below 16 and 127 in the others, inside the ball and its
/// bar, with a hole now and then.
pub fn filled_value(x: i32, y: i32, z: i32) -> u32 {
    if !inside(x, y, z) || jitter(x + 2, y, z + 1, 23) == 0 {
        0
    } else if x < 16 {
        255
    } else {
        127
    }
}

/// The segmentation: shells of labels by the distance from the centre (2, 3, 41, 4, 10) and the
/// hippocampi (17 below column 16, 53 above) in a small block.
pub fn aseg_value(x: i32, y: i32, z: i32) -> u32 {
    let r = (2 * x - 31) * (2 * x - 31) + (2 * y - 31) * (2 * y - 31) + (2 * z - 31) * (2 * z - 31);
    if (10..22).contains(&x) && (18..23).contains(&y) && (12..19).contains(&z) {
        return if x < 16 { 17 } else { 53 };
    }
    match r / 4 {
        0..=20 => 10,
        21..=60 => 4,
        61..=120 => {
            if x < 16 {
                2
            } else {
                41
            }
        }
        121..=200 => 3,
        _ => 0,
    }
}

/// Writes the inputs into `dir` (the same bytes every time).
pub fn write_inputs(dir: &Path) {
    let mut g = Globals::new(UpstreamDefects::Reproduce);
    let env = Environment::default();
    let mut filled = volume(&mut g, MRI_UCHAR, filled_value);
    let mut ff = volume(&mut g, MRI_FLOAT, |x, y, z| {
        let v = filled_value(x, y, z) as f32;
        let v = match jitter(x, y, z, 29) {
            0 => v + 0.25,
            1 => v * 2.0,
            _ => v,
        };
        v.to_bits()
    });
    let mut aseg = volume(&mut g, MRI_UCHAR, aseg_value);
    let (mut o, mut e) = io();
    std::fs::create_dir_all(dir).expect("a folder");
    for (m, name) in [&mut filled, &mut ff, &mut aseg].into_iter().zip(INPUTS) {
        let p = dir.join(name);
        let _ = std::fs::remove_file(&p);
        mri_write(
            &mut g,
            &mut o,
            &mut e,
            &env,
            None,
            m,
            p.to_str().expect("a UTF-8 name"),
            None,
            -1,
        )
        .expect("written");
    }
}

/// A surface file's digest: its bytes with the volatile parts left out (a triangle file's
/// `created by <user> on <date>` line; from the command-line tag on, everything but its
/// `ProgramArguments`; a GIFTI file's `UserName` and `Date` values), as SHA-256 hex; `absent` for
/// a file the run did not write.
pub fn digest(path: &Path) -> String {
    let Ok(mut b) = std::fs::read(path) else {
        return "absent".to_owned();
    };
    if b.starts_with(b"<?xml") {
        // relay 64: the official program's run comes from the oracle-output cache, so its date is
        // the day it was stored
        for name in ["UserName", "Date"] {
            b = without_gifti_value(&b, name);
        }
    }
    let mut h = Sha256::new();
    let mut rest: &[u8] = &b;
    if b.starts_with(&[0xff, 0xff, 0xfe])
        && let Some(k) = b.windows(2).position(|w| w == b"\n\n")
    {
        h.update(&b[..3]);
        rest = &b[k..];
    }
    if let Some(k) = rest.windows(12).position(|w| w == b"ProgramName:") {
        // the tag's 12-byte head (its number and length) and the whole line are volatile but for
        // the arguments
        let cut = k.saturating_sub(12);
        h.update(&rest[..cut]);
        let line = &rest[k..];
        let text = String::from_utf8_lossy(line);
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

/// A GIFTI file's bytes without the value of its first metadata entry `name` (the text between
/// the entry's `<Value><![CDATA[` and `]]></Value>`); the bytes as they are when it has none.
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
/// larmorx's notices, the case folder of the reader's message (`mghRead(<folder>/<name>, -1)`)
/// left out.
pub fn mask(out: &str, err: &str) -> String {
    let mut t = String::new();
    t.push_str(out);
    t.push_str("--\n");
    for l in err.split_inclusive('\n') {
        if l.starts_with("larmorx: ") {
            continue;
        }
        match (l.find("mghRead("), l.find(", -1)")) {
            (Some(a), Some(b)) if a + 8 < b => {
                let path = &l[a + 8..b];
                let name = path.rsplit(['/', '\\']).next().unwrap_or(path);
                t.push_str(&l[..a + 8]);
                t.push_str(name);
                t.push_str(&l[b..]);
            }
            _ => t.push_str(l),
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
        env: Environment::from_pairs([("OMP_NUM_THREADS", "1")]),
        dir: Some(dir.to_path_buf()),
    };
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let status =
        larmorx_freesurfer_topology::mri_tessellate::main::run(args, &settings, &mut out, &mut err);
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
