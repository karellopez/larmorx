// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The golden cases of FreeSurfer's two ITK programs, `AntsN4BiasFieldCorrectionFs` and
//! `AntsDenoiseImageFs`: 32^3 volumes made with integer arithmetic and divisions only (the same
//! bytes on every platform; NaNs and infinities as bit patterns), written by the port; the
//! programs run on them, and each output's digest (a volume's extent, type, voxel sizes, direction
//! cosines, centre and voxels). Shared by the test `ants_golden` and the example `fs_ants_golden`,
//! with which `validation/probes/fs-ants/prog.py --golden` runs the official programs on the same
//! inputs.
#![allow(dead_code)]

use std::path::Path;

use larmorx_core::defects::UpstreamDefects;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::run::{Environment, Settings};
use larmorx_freesurfer_io::mriio::{mri_read_volume, mri_write};
use larmorx_freesurfer_mri::mri::{MRI_FLOAT, MRI_INT, MRI_UCHAR, Mri, mri_alloc_sequence};
use sha2::{Digest, Sha256};

/// The size of the volumes.
pub const N: i32 = 32;
/// The denoiser's smaller volumes (and the two frames'): its patches cost more per voxel.
pub const DN_DIMS: [i32; 3] = [14, 12, 10];

/// One case: the program, its arguments, the files it writes.
pub struct Case {
    pub program: &'static str,
    pub args: &'static [&'static str],
    pub outputs: &'static [&'static str],
}

const N4: &str = "AntsN4BiasFieldCorrectionFs";
const DN: &str = "AntsDenoiseImageFs";

/// The command lines, one per path: `mri_nu_correct.mni`'s call (`uchar` output); a `uchar` input
/// with a `float` output and two levels; a mask with shrink 2 and an `int` output; the zeros
/// replaced and remasked; `--rescale` with a mask (FS-1329); `--rescale-only`; NaNs, infinities
/// and negative values; `-e 1`; a first level of 0 iterations and a single slice (ITK's
/// exceptions, FS-1330); a smaller mask and one of other voxel sizes (FS-1330); an unreadable
/// input (FS-1328); a 4D input; an unknown type; then the
/// denoiser: Gaussian, Rician, two frames, NaNs.
pub const CASES: &[Case] = &[
    Case {
        program: N4,
        args: &[
            "-i", "vf.mgz", "-o", "out.mgz", "--dtype", "uchar", "-t", "8", "6", "4", "4",
        ],
        outputs: &["out.mgz"],
    },
    Case {
        program: N4,
        args: &["-i", "vu.mgz", "-o", "out.mgz", "-t", "10", "5"],
        outputs: &["out.mgz"],
    },
    Case {
        program: N4,
        args: &[
            "-i", "vf.mgz", "-o", "out.mgz", "-m", "mask.mgz", "-s", "2", "-t", "4", "3", "-d",
            "INT",
        ],
        outputs: &["out.mgz"],
    },
    Case {
        program: N4,
        args: &[
            "-i", "vu.mgz", "-o", "out.mgz", "-r", "0", "1", "1", "-t", "5", "5",
        ],
        outputs: &["out.mgz"],
    },
    Case {
        program: N4,
        args: &[
            "-i", "vf.mgz", "-o", "out.mgz", "-c", "110", "seg.mgz", "2", "3", "-m", "mask.mgz",
            "-t", "6",
        ],
        outputs: &["out.mgz"],
    },
    Case {
        program: N4,
        args: &[
            "-i",
            "vu.mgz",
            "-o",
            "out.mgz",
            "-c",
            "90.5",
            "seg.mgz",
            "2",
            "--rescale-only",
        ],
        outputs: &["out.mgz"],
    },
    Case {
        program: N4,
        args: &[
            "-i", "vn.mgz", "-o", "out.mgz", "-t", "4", "4", "-r", "5", "0.5", "0",
        ],
        outputs: &["out.mgz"],
    },
    Case {
        program: N4,
        args: &["-i", "vf.mgz", "-o", "out.mgz", "-e", "1", "-t", "3", "3"],
        outputs: &["out.mgz"],
    },
    Case {
        program: N4,
        args: &["-i", "vf.mgz", "-o", "out.mgz", "-t", "0", "5"],
        outputs: &["out.mgz"],
    },
    Case {
        program: N4,
        args: &["-i", "vsl.mgz", "-o", "out.mgz", "-t", "2"],
        outputs: &["out.mgz"],
    },
    Case {
        program: N4,
        args: &[
            "-i",
            "vf.mgz",
            "-o",
            "out.mgz",
            "-m",
            "msmall.mgz",
            "-t",
            "2",
        ],
        outputs: &["out.mgz"],
    },
    Case {
        program: N4,
        args: &["-i", "vf.mgz", "-o", "out.mgz", "-m", "msp.mgz", "-t", "2"],
        outputs: &["out.mgz"],
    },
    Case {
        program: N4,
        args: &["-i", "nope.mgz", "-o", "out.mgz", "-t", "2"],
        outputs: &["out.mgz"],
    },
    Case {
        program: N4,
        args: &["-i", "v4d.mgz", "-o", "out.mgz"],
        outputs: &["out.mgz"],
    },
    Case {
        program: N4,
        args: &["-i", "vf.mgz", "-o", "out.mgz", "-d", "short"],
        outputs: &["out.mgz"],
    },
    Case {
        program: DN,
        args: &["-i", "df.mgz", "-o", "out.mgz"],
        outputs: &["out.mgz"],
    },
    Case {
        program: DN,
        args: &["--rician", "-i", "du.mgz", "-o", "out.mgz"],
        outputs: &["out.mgz"],
    },
    Case {
        program: DN,
        args: &["-i", "v4d.mgz", "-o", "out.mgz", "--rician"],
        outputs: &["out.mgz"],
    },
    Case {
        program: DN,
        args: &["-i", "dn.mgz", "-o", "out.mgz"],
        outputs: &["out.mgz"],
    },
];

fn io() -> (std::io::Sink, std::io::Sink) {
    (std::io::sink(), std::io::sink())
}

/// A volume of `mtype` with `frames` frames whose voxel `(x, y, z, f)` holds the bits
/// `v(x, y, z, f)`, voxels of `size` mm (x, y, z), coronal direction cosines, centred on the
/// origin.
fn volume(
    g: &mut Globals,
    dims: [i32; 3],
    frames: i32,
    mtype: i32,
    size: [f32; 3],
    v: impl Fn(i32, i32, i32, i32) -> u32,
) -> Mri {
    let (mut o, mut e) = io();
    let mut m = mri_alloc_sequence(g, &mut o, &mut e, dims[0], dims[1], dims[2], mtype, frames)
        .expect("a volume");
    [m.vg.xsize, m.vg.ysize, m.vg.zsize] = size;
    [m.vg.x_r, m.vg.x_a, m.vg.x_s] = [-1.0, 0.0, 0.0];
    [m.vg.y_r, m.vg.y_a, m.vg.y_s] = [0.0, 0.0, -1.0];
    [m.vg.z_r, m.vg.z_a, m.vg.z_s] = [0.0, 1.0, 0.0];
    let bytes = m.bytes_per_vox;
    let c = m.chunk.as_mut().expect("voxels");
    let mut i = 0usize;
    for f in 0..frames {
        for z in 0..dims[2] {
            for y in 0..dims[1] {
                for x in 0..dims[0] {
                    let b = v(x, y, z, f);
                    if bytes == 1 {
                        c[i] = b as u8;
                    } else {
                        c[i..i + 4].copy_from_slice(&b.to_le_bytes());
                    }
                    i += bytes;
                }
            }
        }
    }
    m
}

/// A head-like intensity with a smooth multiplicative field: 0 outside an ellipsoid, inside one
/// of three tissue levels with a small integer texture, times `(400 + 3x + 2y − z) / 400`.
pub fn intensity(x: i32, y: i32, z: i32) -> f32 {
    let (dx, dy, dz) = (x - 16, y - 15, z - 16);
    if 4 * dx * dx + 5 * dy * dy + 4 * dz * dz > 4 * 196 {
        return 0.0;
    }
    let tissue = match (dx * dx + dy * dy + dz * dz) / 30 {
        0..=1 => 110.0f32,
        2..=4 => 75.0,
        _ => 40.0,
    };
    let texture = ((x * 7 + y * 13 + z * 29) % 17) as f32;
    let field = (400 + 3 * x + 2 * y - z) as f32 / 400.0;
    (tissue + texture) * field
}

/// Writes the inputs into `dir`: `vf.mgz` (`float`), `vu.mgz` (`uchar`, the values rounded down
/// and cut at 255), `vn.mgz` (`float`, NaNs, infinities and negative values at some voxels),
/// `mask.mgz` (`uchar`: the head and its border, values 0 to 3), `seg.mgz` (`int` labels 0 to 3),
/// `msmall.mgz` (a mask 28 voxels deep), `msp.mgz` (a mask of other voxel sizes), `vsl.mgz` (one
/// slice), and the denoiser's 14 x 12 x 10 crops of the head: `v4d.mgz` (two frames), `df.mgz`,
/// `du.mgz`, `dn.mgz` (NaN, infinity and a negative value at some voxels); 2 x 2 x 2.5 mm voxels.
pub fn write_inputs(dir: &Path) {
    let mut g = Globals::new(UpstreamDefects::Reproduce);
    let env = Environment::default();
    let sz = [2.0f32, 2.0, 2.5];
    let d3 = [N, N, N];
    let mut vols: Vec<(Mri, &str)> = vec![
        (
            volume(&mut g, d3, 1, MRI_FLOAT, sz, |x, y, z, _| {
                intensity(x, y, z).to_bits()
            }),
            "vf.mgz",
        ),
        (
            volume(&mut g, d3, 1, MRI_UCHAR, sz, |x, y, z, _| {
                intensity(x, y, z).min(255.0) as u32
            }),
            "vu.mgz",
        ),
        (
            volume(&mut g, d3, 1, MRI_FLOAT, sz, |x, y, z, _| {
                match (x * 5 + y * 3 + z * 11) % 97 {
                    0 => 0x7fc0_0000,
                    1 => 0xffc0_0001,
                    2 => 0x7f80_0000,
                    3 => 0xff80_0000,
                    4 => (-30.0f32).to_bits(),
                    _ => intensity(x, y, z).to_bits(),
                }
            }),
            "vn.mgz",
        ),
        (
            volume(&mut g, d3, 1, MRI_UCHAR, sz, |x, y, z, _| {
                let v = intensity(x, y, z);
                if v > 60.0 {
                    1 + ((x + y) % 3) as u32
                } else {
                    0
                }
            }),
            "mask.mgz",
        ),
        (
            volume(&mut g, d3, 1, MRI_INT, sz, |x, y, z, _| {
                let (dx, dy, dz) = (x - 16, y - 15, z - 16);
                if intensity(x, y, z) == 0.0 {
                    0
                } else if dx * dx + dy * dy + dz * dz < 60 {
                    2
                } else if x < 16 {
                    3
                } else {
                    1
                }
            }),
            "seg.mgz",
        ),
        (
            volume(&mut g, [N, N, 28], 1, MRI_UCHAR, sz, |x, y, z, _| {
                u32::from(intensity(x, y, z) > 60.0)
            }),
            "msmall.mgz",
        ),
        (
            volume(&mut g, d3, 1, MRI_UCHAR, [2.5, 2.0, 2.5], |x, y, z, _| {
                u32::from(intensity(x, y, z) > 60.0)
            }),
            "msp.mgz",
        ),
        (
            volume(&mut g, [N, N, 1], 1, MRI_FLOAT, sz, |x, y, _, _| {
                intensity(x, y, 16).to_bits()
            }),
            "vsl.mgz",
        ),
        (
            volume(&mut g, DN_DIMS, 2, MRI_FLOAT, sz, |x, y, z, f| {
                let (x, y, z) = (x + 9, y + 10, z + 11);
                (intensity(x, y, z) + (f * ((x + 2 * y + 3 * z) % 7)) as f32).to_bits()
            }),
            "v4d.mgz",
        ),
        (
            volume(&mut g, DN_DIMS, 1, MRI_FLOAT, sz, |x, y, z, _| {
                intensity(x + 9, y + 10, z + 11).to_bits()
            }),
            "df.mgz",
        ),
        (
            volume(&mut g, DN_DIMS, 1, MRI_UCHAR, sz, |x, y, z, _| {
                intensity(x + 9, y + 10, z + 11).min(255.0) as u32
            }),
            "du.mgz",
        ),
        (
            volume(&mut g, DN_DIMS, 1, MRI_FLOAT, sz, |x, y, z, _| {
                match (x * 5 + y * 3 + z * 11) % 23 {
                    0 => 0x7fc0_0000,
                    1 => 0x7f80_0000,
                    2 => (-30.0f32).to_bits(),
                    _ => intensity(x + 9, y + 10, z + 11).to_bits(),
                }
            }),
            "dn.mgz",
        ),
    ];
    let (mut o, mut e) = io();
    for (m, name) in vols.iter_mut() {
        let p = dir.join(*name);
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

/// A volume file's digest: extent, frames, type, voxel sizes, direction cosines, centre (their
/// bits) and the voxels' bytes, as SHA-256 hex; `absent` for a file the run did not write.
pub fn digest(path: &Path) -> String {
    if !path.exists() {
        return "absent".to_owned();
    }
    let mut g = Globals::new(UpstreamDefects::Reproduce);
    let (mut o, mut e) = io();
    let m = mri_read_volume(
        &mut g,
        &mut o,
        &mut e,
        &Environment::from_pairs([("FS_LEAVE_NANS", "1")]),
        None,
        path.to_str().expect("a UTF-8 name"),
    )
    .expect("read")
    .expect("a volume");
    let mut h = Sha256::new();
    let v = &m.vg;
    for i in [v.width, v.height, v.depth, m.nframes, m.mtype] {
        h.update(i.to_le_bytes());
    }
    for f in [
        v.xsize, v.ysize, v.zsize, v.x_r, v.x_a, v.x_s, v.y_r, v.y_a, v.y_s, v.z_r, v.z_a, v.z_s,
        v.c_r, v.c_a, v.c_s,
    ] {
        h.update(f.to_bits().to_le_bytes());
    }
    h.update(m.chunk.as_ref().expect("voxels"));
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

/// The two streams as the golden hash takes them: standard output, then standard error without
/// larmorx's notices, an object's address (`(0x...)`) as `(<address>)` and the case's folder as
/// `<DIR>`.
pub fn mask(out: &str, err: &str, dir: &str) -> String {
    let mut t = String::from(out);
    t.push_str("--\n");
    for l in err.split_inclusive('\n') {
        if !l.starts_with("larmorx: ") {
            t.push_str(l);
        }
    }
    let mut s = t.replace(dir, "<DIR>");
    // ITK's object addresses
    while let Some(a) = s.find("(0x") {
        let Some(b) = s[a..].find(')') else { break };
        s.replace_range(a..a + b + 1, "(<address>)");
    }
    s
}

/// Runs case `k` in `dir` (the inputs there, the earlier cases' outputs removed) with `mode` on
/// `threads` threads: the exit status and the two streams (masked by [`mask`]).
pub fn run_case(dir: &Path, k: usize, mode: UpstreamDefects, threads: usize) -> (u8, String) {
    for name in CASES[k].outputs {
        let _ = std::fs::remove_file(dir.join(name));
    }
    let args: Vec<String> = CASES[k].args.iter().map(|s| (*s).to_owned()).collect();
    let settings = Settings {
        threads,
        mode,
        env: Environment::from_pairs([("OMP_NUM_THREADS", "1")]),
        dir: Some(dir.to_path_buf()),
    };
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let run = match CASES[k].program {
        N4 => larmorx_freesurfer_volumes::ants_n4::main::run,
        _ => larmorx_freesurfer_volumes::ants_denoise::main::run,
    };
    let status = run(&args, &settings, &mut out, &mut err);
    let d = dir.to_str().expect("a UTF-8 folder");
    let text = mask(
        &String::from_utf8_lossy(&out),
        &String::from_utf8_lossy(&err),
        d,
    );
    (status, text)
}
