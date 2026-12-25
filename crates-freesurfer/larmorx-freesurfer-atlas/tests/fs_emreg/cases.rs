// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The fs-emreg probe's cases (`validation/probes/fs-emreg/`): `mri_em_register` command lines
//! with the files they read (a small atlas written as `GCAwrite` writes one, head-like volumes of
//! integer arithmetic), and the port's answer to each, printed as `check.py` prints the official
//! program's (`<status> | <stdout> | <stderr> | <files>`, C-escaped; the times and the memory
//! line masked).
//!
//! A case line is `emreg <env> <nfiles> [<name> <hex>]... <ndirs> [<hex>]... <nargs> [<hex>]...`
//! (`<env>`: `-` or the hex of `NAME=value` assignments joined by `;`, `@DIR@` the case's
//! folder), as `fs_coreg/cases.rs`' lines. The atlas covers a 32^3 head of 1 mm voxels (priors
//! every 2 mm, nodes every 4 mm): white matter, cortex, ventricles, cerebrospinal fluid,
//! cerebellum and brain stem in both hemispheres, the unknown label outside; the input volumes
//! are the same head moved by a few voxels, with seeded noise.
#![allow(dead_code)]

#[path = "../../../larmorx-freesurfer-volumes/tests/fs_info/cases.rs"]
mod info;

use std::path::Path;

use larmorx_core::defects::UpstreamDefects;
use larmorx_freesurfer_atlas::mri_em_register::main::run_with;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::run::Environment;
use larmorx_freesurfer_io::mriio::mri_write;
use larmorx_freesurfer_mri::mri::{MGZ_INTENT_UNKNOWN, MRI_FLOAT, MRI_UCHAR, Mri};
use larmorx_freesurfer_mri::voxel::mri_set_vox_val;

pub use info::{Gen, escape, hex, unhex};
use info::{Spec, build, fnv};

/// The head's size (voxels of 1 mm).
pub const N: i32 = 32;
/// LIA, as `mri_convert --conform` gives.
const LIA: [f32; 9] = [-1.0, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 1.0, 0.0];
/// The colour table `FSENVgetenv` reads (`$FREESURFER_HOME/FreeSurferColorLUT.txt`).
const LUT: &[u8] = b"0 Unknown 0 0 0 0\n2 Left-Cerebral-White-Matter 245 245 245 0\n3 Left-Cerebral-Cortex 205 62 78 0\n41 Right-Cerebral-White-Matter 0 225 0 0\n42 Right-Cerebral-Cortex 205 62 78 0\n";
/// `FILE_TAG`, `TAG_GCA_DIRCOS`.
const FILE_TAG: i32 = 0xab2c;
const TAG_GCA_DIRCOS: i32 = 3;

/// The label and intensity of the head at voxel `(x, y, z)` (a head of `n` voxels, centred).
pub fn tissue(x: i32, y: i32, z: i32, n: i32) -> (i32, i32) {
    let c = n / 2;
    let (dx, dy, dz) = (x - c, y - c, z - c);
    let r2 = 16 * (dx * dx * 100 + dy * dy * 81 + dz * dz * 64) / (n * n);
    let left = dx < 0;
    let side = |l: i32, r: i32| if left { l } else { r };
    if r2 >= 900 {
        return (0, 2);
    }
    if r2 >= 600 {
        return (24, 30);
    }
    if dx.abs() <= 1 && dz < 0 && r2 < 300 {
        return (16, 95);
    }
    if dz < -n / 6 {
        return if r2 < 300 {
            (side(7, 46), 100)
        } else {
            (side(8, 47), 80)
        };
    }
    if r2 < 40 {
        return (side(4, 43), 35);
    }
    if r2 < 300 {
        (side(2, 41), 110)
    } else {
        (side(3, 42), 75)
    }
}

/// A head volume: the pattern moved by `shift` voxels, `noise` (0 to it) added, of type `ty`
/// (`MRI_FLOAT`: a quarter's steps added), LIA, 1 mm.
pub fn head(g: &mut Gen, shift: [i32; 3], ty: i32, noise: i64, gain: i32) -> Mri {
    let s = Spec {
        dims: [N, N, N, 1],
        ty,
        size: [1.0, 1.0, 1.0],
        mdc: LIA,
        c: [0.5, -2.0, 1.0],
        good: 1,
        tr: 2300.0,
        flip: 0.157_079_632_679_489_66,
        te: 2.98,
        ti: 900.0,
        fov: 256.0,
        dof: 1,
        xform: None,
        pedir: None,
        cmds: Vec::new(),
        auto_align: None,
        orig: None,
        field: 3.0,
        frames: Vec::new(),
        ctab: false,
        seg: false,
    };
    let mut m = build(g, &s);
    let mut fs = Globals::new(UpstreamDefects::Fix);
    let mut e: Vec<u8> = Vec::new();
    for z in 0..N {
        for y in 0..N {
            for x in 0..N {
                let (px, py, pz) = (x - shift[0], y - shift[1], z - shift[2]);
                let (l, mut v) = tissue(px, py, pz, N);
                // bright vessels in the white matter: the histograms reach past its peak, as a
                // real head's do
                if (l == 2 || l == 41) && (px * 7 + py * 5 + pz * 3).rem_euclid(29) == 0 {
                    v = 175;
                }
                let v = v * gain / 16 + g.int(0, noise) as i32;
                let val = if ty == MRI_FLOAT {
                    v as f32 + 0.25 * (g.int(0, 3) as f32)
                } else {
                    v as f32
                };
                mri_set_vox_val(&mut fs, &mut e, &mut m, x, y, z, 0, val, 0).expect("a voxel");
            }
        }
    }
    m
}

/// A label volume of the head (`shift` as [`head`]), `MRI_UCHAR` (the labels below 256).
pub fn labels(g: &mut Gen, shift: [i32; 3]) -> Mri {
    let mut m = head(g, shift, MRI_UCHAR, 0, 16);
    let mut fs = Globals::new(UpstreamDefects::Fix);
    let mut e: Vec<u8> = Vec::new();
    for z in 0..N {
        for y in 0..N {
            for x in 0..N {
                let (l, _) = tissue(x - shift[0], y - shift[1], z - shift[2], N);
                mri_set_vox_val(&mut fs, &mut e, &mut m, x, y, z, 0, l as f32, 0).expect("a voxel");
            }
        }
    }
    m
}

/// The bytes of `m` written as `name` (`mri_write`, the format the name gives).
pub fn write_as(m: &mut Mri, name: &str) -> Vec<u8> {
    let t = tempfile::tempdir().expect("a temporary folder");
    let mut fs = Globals::new(UpstreamDefects::Fix);
    let (mut o, mut e) = (Vec::new(), Vec::new());
    let env = Environment::default();
    let _ = mri_write(
        &mut fs,
        &mut o,
        &mut e,
        &env,
        Some(t.path()),
        m,
        name,
        None,
        MGZ_INTENT_UNKNOWN,
    );
    std::fs::read(t.path().join(name)).expect("the written volume")
}

/// How the atlas is made.
#[derive(Clone)]
pub struct Atlas {
    /// the variances' base
    pub var: i32,
    /// the classes' means shifted (intensity units)
    pub offset: i32,
    /// a node class with a mean beyond 255 (FS-1377's case) at one node
    pub bright: bool,
    /// the brain stem left out of every node and prior (a label the atlas lacks)
    pub no_stem: bool,
    /// with neighbour statistics (flags 0): each class's six neighbours list the node's labels,
    /// rotated by the neighbour's index, with priors 1, 2, ... over their sum
    pub mrf: bool,
    /// the atlas's type: 0 normal, 1 FLASH (with `seq`'s sequences), 2 parameters (T1, PD)
    pub kind: i32,
    /// FLASH sequences (TR, flip angle in radians, TE), one per input
    pub seq: Vec<(f32, f32, f32)>,
}

impl Atlas {
    pub fn base() -> Atlas {
        Atlas {
            var: 25,
            offset: 0,
            bright: false,
            no_stem: false,
            mrf: false,
            kind: 0,
            seq: Vec::new(),
        }
    }
}

/// An atlas file of version 5 (no neighbour statistics), raw: prior grid 16^3 (spacing 2), node
/// grid 8^3 (spacing 4) over the 32^3 head; each prior point the label at its block's centre
/// (prior 0.75) and at its corner when different (0.25); each node every label of its eight prior
/// points, the tissue's mean (plus a small node-dependent change) and a variance.
pub fn atlas(a: &Atlas) -> Vec<u8> {
    let (np, nn) = (N / 2, N / 4);
    let fix = |l: i32| if a.no_stem && l == 16 { 2 } else { l };
    let prior_labels = |xp: i32, yp: i32, zp: i32| -> Vec<(i32, f32)> {
        let (c, _) = tissue(2 * xp + 1, 2 * yp + 1, 2 * zp + 1, N);
        let (k, _) = tissue(2 * xp, 2 * yp, 2 * zp, N);
        let (c, k) = (fix(c), fix(k));
        if c == k {
            vec![(c, 1.0)]
        } else {
            vec![(c, 0.75), (k, 0.25)]
        }
    };
    let mut d = Vec::new();
    let i = |d: &mut Vec<u8>, v: i32| d.extend_from_slice(&v.to_be_bytes());
    let f = |d: &mut Vec<u8>, v: f32| d.extend_from_slice(&v.to_be_bytes());
    f(&mut d, 5.0);
    f(&mut d, 2.0);
    f(&mut d, 4.0);
    let ninputs = match a.kind {
        2 => 2,
        1 => a.seq.len().max(1) as i32,
        _ => 1,
    };
    for v in [np, np, np, nn, nn, nn, ninputs, i32::from(!a.mrf)] {
        i(&mut d, v);
    }
    for x in 0..nn {
        for y in 0..nn {
            for z in 0..nn {
                let mut ls: Vec<i32> = Vec::new();
                for (dx, dy, dz) in [
                    (0, 0, 0),
                    (1, 0, 0),
                    (0, 1, 0),
                    (1, 1, 0),
                    (0, 0, 1),
                    (1, 0, 1),
                    (0, 1, 1),
                    (1, 1, 1),
                ] {
                    for (l, _) in prior_labels(2 * x + dx, 2 * y + dy, 2 * z + dz) {
                        if !ls.contains(&l) {
                            ls.push(l);
                        }
                    }
                }
                i(&mut d, ls.len() as i32);
                i(&mut d, 20 + x + y);
                for (k, &l) in ls.iter().enumerate() {
                    let base = match l {
                        0 => 2,
                        24 => 30,
                        4 | 43 => 35,
                        2 | 41 => 110,
                        3 | 42 => 75,
                        7 | 46 => 100,
                        8 | 47 => 80,
                        _ => 95,
                    };
                    let mut mean = base + a.offset + ((x + 2 * y + 3 * z + k as i32) % 5) - 2;
                    if a.bright && x == 3 && y == 3 && z == 3 && k == 0 {
                        mean = 300;
                    }
                    i(&mut d, l);
                    let var = (a.var + (l % 7) + k as i32) as f32;
                    match a.kind {
                        2 => {
                            // T1 (ms) and PD from the tissue's intensity: bright tissue short T1
                            let t1 = 3000.0 - 18.0 * mean as f32;
                            let pd = 60.0 + 0.3 * mean as f32;
                            f(&mut d, t1);
                            f(&mut d, pd);
                            f(&mut d, 40.0 * var);
                            f(&mut d, 2.0);
                            f(&mut d, var / 4.0);
                        }
                        1 => {
                            for (q, _) in a.seq.iter().enumerate() {
                                f(
                                    &mut d,
                                    (mean + 7 * q as i32) as f32 * (1.0 - 0.2 * q as f32),
                                );
                            }
                            for r in 0..a.seq.len() {
                                for c in r..a.seq.len() {
                                    f(&mut d, if r == c { var } else { 3.0 });
                                }
                            }
                        }
                        _ => {
                            f(&mut d, mean as f32);
                            f(&mut d, var);
                        }
                    }
                    if a.mrf {
                        let nl = ls.len();
                        let sum = (nl * (nl + 1) / 2) as f32;
                        for nb in 0..6usize {
                            i(&mut d, nl as i32);
                            for j in 0..nl {
                                i(&mut d, ls[(j + nb) % nl]);
                                f(&mut d, (j + 1) as f32 / sum);
                            }
                        }
                    }
                }
            }
        }
    }
    for x in 0..np {
        for y in 0..np {
            for z in 0..np {
                let ls = prior_labels(x, y, z);
                i(&mut d, ls.len() as i32);
                i(&mut d, 20);
                for (l, p) in ls {
                    i(&mut d, l);
                    f(&mut d, p);
                }
            }
        }
    }
    i(&mut d, FILE_TAG);
    if a.kind != 0 {
        // TAG_GCA_TYPE, one value
        i(&mut d, 2);
        i(&mut d, 1);
        i(&mut d, a.kind);
    }
    if a.kind == 1 {
        // TAG_PARAMETERS: three per input
        i(&mut d, 1);
        i(&mut d, 3);
        for &(tr, fa, te) in &a.seq {
            f(&mut d, tr);
            f(&mut d, fa);
            f(&mut d, te);
        }
    }
    i(&mut d, TAG_GCA_DIRCOS);
    for v in [
        -1.0, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 1.0, 0.0, 0.5, -2.0, 1.0,
    ] {
        f(&mut d, v);
    }
    for v in [N, N, N] {
        i(&mut d, v);
    }
    for _ in 0..3 {
        f(&mut d, 1.0);
    }
    d
}

/// The text of a one-transform LTA with the matrix `m` (row by row) and its type, without volume
/// geometries.
pub fn lta_text(m: &[f64; 16], ltype: i32) -> Vec<u8> {
    let tname = if ltype == 0 {
        "LINEAR_VOX_TO_VOX"
    } else {
        "LINEAR_RAS_TO_RAS"
    };
    let mut t = format!(
        "# transform file x.lta\ntype      = {ltype} # {tname}\nnxforms   = 1\nmean      = 0.0000 0.0000 0.0000\nsigma     = 1.0000\n1 4 4\n"
    );
    for r in 0..4 {
        for c in 0..4 {
            t.push_str(&format!("{:.15e} ", m[4 * r + c]));
        }
        t.push('\n');
    }
    t.push_str("src volume info\nvalid = 0  # volume info invalid\ndst volume info\nvalid = 0  # volume info invalid\nsubject unknown\nfscale 0.100000\n");
    t.into_bytes()
}

/// A case line: the environment's assignments, the files (name, bytes), the folders and the
/// arguments. `FREESURFER_HOME=@DIR@/fsh` (with its colour table) unless `env` names one.
pub fn line(env: &[&str], files: &[(String, Vec<u8>)], dirs: &[&str], args: &[String]) -> String {
    let mut all: Vec<String> = Vec::new();
    let mut files: Vec<(String, Vec<u8>)> = files.to_vec();
    if !env.iter().any(|e| e.starts_with("FREESURFER_HOME=")) {
        all.push("FREESURFER_HOME=@DIR@/fsh".to_owned());
        files.push(("fsh/FreeSurferColorLUT.txt".to_owned(), LUT.to_vec()));
    }
    all.extend(env.iter().map(|e| (*e).to_owned()));
    let mut t = vec!["emreg".to_owned(), hex(all.join(";").as_bytes())];
    t.push(files.len().to_string());
    for (n, b) in &files {
        t.push(n.clone());
        t.push(hex(b));
    }
    t.push(dirs.len().to_string());
    for d in dirs {
        t.push(hex(d.as_bytes()));
    }
    t.push(args.len().to_string());
    for a in args {
        t.push(hex(a.as_bytes()));
    }
    t.join(" ")
}

pub fn s(a: &[&str]) -> Vec<String> {
    a.iter().map(|x| (*x).to_owned()).collect()
}

/// The files most cases read: the atlas, the input head (moved by (2, -1, 1)), a mask, a T2-like
/// volume, a label volume, transforms and renormalization tables.
pub fn files(g: &mut Gen) -> Vec<(String, Vec<u8>)> {
    let mut v = Vec::new();
    v.push(("atlas.gca".to_owned(), atlas(&Atlas::base())));
    let mut inp = head(g, [2, -1, 1], MRI_UCHAR, 4, 16);
    v.push(("in.mgz".to_owned(), write_as(&mut inp, "in.mgz")));
    let mut fl = head(g, [1, 0, -1], MRI_FLOAT, 3, 15);
    v.push(("inf.mgz".to_owned(), write_as(&mut fl, "inf.mgz")));
    // a mask: 0 outside the cerebrospinal fluid's shell, 110 inside
    let mut mask = head(g, [2, -1, 1], MRI_UCHAR, 0, 16);
    {
        let mut fs = Globals::new(UpstreamDefects::Fix);
        let mut e: Vec<u8> = Vec::new();
        for z in 0..N {
            for y in 0..N {
                for x in 0..N {
                    let (l, _) = tissue(x - 2, y + 1, z - 1, N);
                    let v = if l == 0 || l == 24 { 0.0 } else { 110.0 };
                    mri_set_vox_val(&mut fs, &mut e, &mut mask, x, y, z, 0, v, 0).expect("a voxel");
                }
            }
        }
    }
    v.push(("mask.mgz".to_owned(), write_as(&mut mask, "mask.mgz")));
    // a T2-like volume: the fluid bright
    let mut t2 = head(g, [2, -1, 1], MRI_UCHAR, 2, 16);
    {
        let mut fs = Globals::new(UpstreamDefects::Fix);
        let mut e: Vec<u8> = Vec::new();
        for z in 0..N {
            for y in 0..N {
                for x in 0..N {
                    let (l, _) = tissue(x - 2, y + 1, z - 1, N);
                    let v = match l {
                        0 => 3.0,
                        24 | 4 | 43 => 200.0,
                        _ => 60.0,
                    };
                    mri_set_vox_val(&mut fs, &mut e, &mut t2, x, y, z, 0, v, 0).expect("a voxel");
                }
            }
        }
    }
    v.push(("t2.mgz".to_owned(), write_as(&mut t2, "t2.mgz")));
    let mut seg = labels(g, [2, -1, 1]);
    v.push(("aseg.mgz".to_owned(), write_as(&mut seg, "aseg.mgz")));
    let ident = [
        1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
    ];
    let init = [
        1.0, 0.01, 0.0, -2.0, -0.01, 1.0, 0.0, 1.0, 0.0, 0.0, 1.0, -1.0, 0.0, 0.0, 0.0, 1.0,
    ];
    v.push(("init.lta".to_owned(), lta_text(&init, 0)));
    v.push(("ident.lta".to_owned(), lta_text(&ident, 0)));
    v.push(("ras.lta".to_owned(), lta_text(&init, 1)));
    let reg = [
        1.0, 0.0, 0.0, 0.5, 0.0, 1.0, 0.0, -0.25, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
    ];
    v.push(("reg.lta".to_owned(), lta_text(&reg, 0)));
    v.push((
        "renorm.txt".to_owned(),
        b"# label intensity\n2 105\n41  100.5\n3 70\n17 80\n4 0\n".to_vec(),
    ));
    v.push(("renorm_bad.txt".to_owned(), b"2 105\n41\n3 70\n".to_vec()));
    v.push(("renorm_first.txt".to_owned(), b"x 1\n2 105\n".to_vec()));
    v
}

/// The case files and an atlas with neighbour statistics (`atlas_mrf.gca`).
pub fn mrf_files(fs: &[(String, Vec<u8>)]) -> Vec<(String, Vec<u8>)> {
    let mut fx = fs.to_vec();
    fx.push((
        "atlas_mrf.gca".to_owned(),
        atlas(&Atlas {
            mrf: true,
            ..Atlas::base()
        }),
    ));
    fx
}

/// [`mrf_files`] and the FLASH files: two inputs with their sequences (`flash20.mgz`,
/// `flash25.mgz`), parameter atlases with and without neighbour statistics, FLASH atlases of one
/// and two sequences, tissue files for `-flash_parms`.
// the flip angles as the files store them (30 and 20 degrees, rounded to float)
#[allow(clippy::approx_constant)]
pub fn flash_files(fx: &[(String, Vec<u8>)]) -> Vec<(String, Vec<u8>)> {
    let mut g2 = Gen::new(23);
    let mut fq = fx.to_vec();
    for (name, tr, fa, te) in [
        ("flash20.mgz", 20.0f32, 0.523_598_8f64, 3.0f32),
        ("flash25.mgz", 25.0, 0.349_065_9, 3.0),
    ] {
        let mut m = head(&mut g2, [2, -1, 1], MRI_UCHAR, 3, 16);
        m.tr = tr;
        m.flip_angle = fa;
        m.te = te;
        fq.push((name.to_owned(), write_as(&mut m, name)));
    }
    let s20 = (20.0f32, 0.523_598_8f32, 3.0f32);
    let s25 = (25.0f32, 0.349_065_9f32, 3.0f32);
    for (name, at) in [
        (
            "atlas_param.gca",
            Atlas {
                kind: 2,
                mrf: true,
                ..Atlas::base()
            },
        ),
        (
            "atlas_param_nomrf.gca",
            Atlas {
                kind: 2,
                ..Atlas::base()
            },
        ),
        (
            "atlas_flash.gca",
            Atlas {
                kind: 1,
                mrf: true,
                seq: vec![s20],
                ..Atlas::base()
            },
        ),
        (
            "atlas_flash2.gca",
            Atlas {
                kind: 1,
                mrf: true,
                seq: vec![s20, s25],
                ..Atlas::base()
            },
        ),
    ] {
        fq.push((name.to_owned(), atlas(&at)));
    }
    fq.push((
        "tissue.txt".to_owned(),
        b"# label T1 PD\n2 800 80\n41 820 78\n3 1300 90\n42 1290 91\n4 3000 100\n".to_vec(),
    ));
    fq.push(("tissue_bad.txt".to_owned(), b"2 800 80\nx 1 2\n".to_vec()));
    fq
}

/// The cases every run makes, in order: the command line, then every option on the head.
pub fn prelude() -> Vec<String> {
    let mut g = Gen::new(7);
    let fs = files(&mut g);
    let mut out = Vec::new();
    // the command line
    for a in [
        &[][..],
        &["-u"][..],
        &["--help"][..],
        &["-zzz", "in.mgz", "atlas.gca", "out.lta"][..],
        &["in.mgz", "atlas.gca"][..],
        &["-s", "1", "in.mgz", "atlas.gca", "out.lta", "-clamp"][..],
        &["-s", "1", "-clamp"][..],
        &["-s", "1", "nothere.mgz", "atlas.gca", "out.lta"][..],
        &["-s", "1", "in.mgz", "nothere.gca", "out.lta"][..],
        &["-s", "1", "in.mgz", "in.mgz", "atlas.gca", "out.lta"][..],
    ] {
        out.push(line(&[], &fs, &[], &s(a)));
    }
    let base = ["in.mgz", "atlas.gca", "out.lta"];
    let mut add = |opts: &[&str]| {
        let mut a = s(opts);
        a.extend(s(&base));
        out.push(line(&[], &fs, &[], &a));
    };
    add(&["-s", "1"]);
    add(&["-s", "1", "-uns", "3", "-mask", "mask.mgz"]);
    add(&["-s", "1", "-skull"]);
    add(&["-s", "1", "-var"]);
    add(&["-s", "1", "-robust"]);
    add(&["-s", "1", "-robust", "-var"]);
    add(&["-s", "1", "-lh"]);
    add(&["-s", "1", "-rh"]);
    add(&["-s", "1", "-nocerebellum"]);
    add(&["-s", "1", "-baby"]);
    add(&["-s", "1", "-renorm", "renorm.txt"]);
    add(&["-s", "1", "-renorm", "renorm_bad.txt"]);
    add(&["-s", "1", "-renorm", "renorm_first.txt"]);
    add(&["-s", "1", "-renorm", "nothere.txt"]);
    add(&["-s", "1", "-renorm", "fsh"]);
    add(&["-s", "1", "-t2mask", "t2.mgz", "150"]);
    add(&["-s", "1", "-amask", "aseg.mgz", "t2.mgz", "150"]);
    add(&["-s", "1", "-t2mask", "nothere.mgz", "150"]);
    add(&[
        "-s",
        "1",
        "-mask",
        "mask.mgz",
        "-t2mask",
        "nothere.mgz",
        "150",
    ]);
    add(&["-s", "1", "-d", "2", "-1", "0.5"]);
    add(&["-s", "1", "-r", "4", "0", "-3"]);
    add(&["-s", "1", "-b", "1.5"]);
    add(&["-s", "1", "-t", "init.lta"]);
    add(&["-s", "1", "-t", "ras.lta"]);
    add(&["-s", "1", "-t", "nothere.lta"]);
    add(&["-s", "1", "-l", "init.lta", "reg.lta"]);
    add(&["-s", "1", "-write_mean", "mean.mgz"]);
    add(&["-s", "1", "-contrast"]);
    add(&["-s", "1", "-rigid", "-clamp", "4"]);
    add(&["-s", "1", "-samples", "samples.mgz"]);
    add(&["-s", "1", "-fsamples", "fs.mgz"]);
    add(&["-s", "1", "-norm", "norm.mgz"]);
    add(&[
        "-s",
        "1",
        "-norm",
        "norm.mgz",
        "-p",
        "0.5",
        "-nsamples",
        "ns.mgz",
    ]);
    add(&["-s", "1", "-norm", "norm.mgz", "-p", "0"]);
    add(&[
        "-s",
        "1",
        "-fsamples",
        "fs.mgz",
        "-norm",
        "norm.mgz",
        "-t",
        "init.lta",
    ]);
    add(&["-s", "1", "-example", "in.mgz", "aseg.mgz"]);
    add(&["-s", "1", "-example", "in.mgz", "nothere.mgz"]);
    add(&["-s", "1", "-example", "nothere.mgz", "aseg.mgz"]);
    add(&["-s", "1", "-insert", "17", "90", "16", "16", "16", "1"]);
    add(&[
        "-s", "1", "-insert", "17", "90", "16", "16", "16", "1", "-insert", "53", "85", "20", "14",
        "16", "0",
    ]);
    // -exvivo (relay 59): an atlas with and without neighbour statistics, -insert into one with
    // them, a transform read with -t (FS-1441's stale inverse is then -t's)
    let fx = mrf_files(&fs);
    for opts in [
        &["-s", "1", "-exvivo", "in.mgz", "atlas_mrf.gca", "out.lta"][..],
        &["-s", "1", "-exvivo", "in.mgz", "atlas.gca", "out.lta"][..],
        &[
            "-s",
            "1",
            "-exvivo",
            "-insert",
            "17",
            "90",
            "16",
            "16",
            "16",
            "1",
            "in.mgz",
            "atlas_mrf.gca",
            "out.lta",
        ][..],
        &[
            "-s",
            "1",
            "-insert",
            "17",
            "90",
            "16",
            "16",
            "16",
            "1",
            "in.mgz",
            "atlas_mrf.gca",
            "out.lta",
        ][..],
        &[
            "-s",
            "1",
            "-exvivo",
            "-t",
            "init.lta",
            "inf.mgz",
            "atlas_mrf.gca",
            "out.lta",
        ][..],
        &[
            "-s",
            "1",
            "-exvivo",
            "-robust",
            "-lh",
            "in.mgz",
            "atlas.gca",
            "out.lta",
        ][..],
        // the identity read with -t and no scales: FreeSurfer's stale inverse is right here, so
        // its update runs and writes exvivo.gca
        &[
            "-s",
            "1",
            "-exvivo",
            "-t",
            "ident.lta",
            "-scales",
            "0",
            "in.mgz",
            "atlas_mrf.gca",
            "out.lta",
        ][..],
        &[
            "-s",
            "1",
            "-exvivo",
            "-t",
            "ident.lta",
            "-scales",
            "0",
            "-noscale",
            "in.mgz",
            "atlas.gca",
            "out.lta",
        ][..],
    ] {
        out.push(line(&[], &fx, &[], &s(opts)));
    }
    // -w (relay 59): the snapshots, their image views (64 rows, and the default 512 once), the
    // EM steps' snapshots every 1 or 3 steps, a negative count (no histogram or EM snapshots), a
    // transform read with -t (no centring snapshot), -exvivo's atlas update beside them
    for (env, opts) in [
        (
            &["IMAGE_SIZE=64"][..],
            &["-s", "1", "-w", "1", "in.mgz", "atlas.gca", "out.lta"][..],
        ),
        (
            &[][..],
            &["-s", "1", "-w", "3", "in.mgz", "atlas.gca", "out.lta"][..],
        ),
        (
            &["IMAGE_SIZE=32"][..],
            &["-s", "1", "-w", "-1", "in.mgz", "atlas.gca", "out.lta"][..],
        ),
        (
            &["IMAGE_SIZE=48"][..],
            &[
                "-s",
                "1",
                "-w",
                "2",
                "-noiscale",
                "-t",
                "init.lta",
                "inf.mgz",
                "atlas.gca",
                "out.lta",
            ][..],
        ),
        (
            &["IMAGE_SIZE=64"][..],
            &[
                "-s",
                "1",
                "-w",
                "2",
                "-exvivo",
                "-t",
                "ident.lta",
                "-scales",
                "0",
                "in.mgz",
                "atlas_mrf.gca",
                "out.lta",
            ][..],
        ),
    ] {
        out.push(line(env, &fx, &[], &s(opts)));
    }
    // FLASH and parameter atlases (relay 59): inputs with their sequences (TR, flip angle, TE),
    // a parameter atlas (T1, PD; with and without neighbour statistics), FLASH atlases of one and
    // two sequences, -flash, -nomap, -novar, -flash_parms, -debug_voxel; the two-input cases run
    // the multispectral paths (the Mahalanobis distance through the covariance's inverse, the
    // clamp of 2000)
    let fq = flash_files(&fx);
    for opts in [
        &["-s", "1", "flash20.mgz", "atlas_param.gca", "out.lta"][..],
        &[
            "-s",
            "1",
            "flash20.mgz",
            "flash25.mgz",
            "atlas_param.gca",
            "out.lta",
        ][..],
        &["-s", "1", "-flash", "in.mgz", "atlas.gca", "out.lta"][..],
        &["-s", "1", "flash20.mgz", "atlas_param_nomrf.gca", "out.lta"][..],
        &["-s", "1", "flash20.mgz", "atlas_flash.gca", "out.lta"][..],
        &["-s", "1", "flash25.mgz", "atlas_flash.gca", "out.lta"][..],
        &[
            "-s",
            "1",
            "-nomap",
            "flash25.mgz",
            "atlas_flash.gca",
            "out.lta",
        ][..],
        &[
            "-s",
            "1",
            "flash20.mgz",
            "flash25.mgz",
            "atlas_flash2.gca",
            "out.lta",
        ][..],
        &[
            "-s",
            "1",
            "flash25.mgz",
            "flash20.mgz",
            "atlas_flash2.gca",
            "out.lta",
        ][..],
        &[
            "-s",
            "1",
            "-flash_parms",
            "tissue.txt",
            "flash20.mgz",
            "atlas.gca",
            "out.lta",
        ][..],
        &[
            "-s",
            "1",
            "-flash_parms",
            "tissue_bad.txt",
            "flash20.mgz",
            "atlas.gca",
            "out.lta",
        ][..],
        &[
            "-s",
            "1",
            "-flash_parms",
            "nothere.txt",
            "in.mgz",
            "atlas.gca",
            "out.lta",
        ][..],
        &[
            "-s",
            "1",
            "-debug_voxel",
            "3",
            "3",
            "3",
            "flash20.mgz",
            "atlas_param.gca",
            "out.lta",
        ][..],
        &[
            "-s",
            "1",
            "-novar",
            "flash25.mgz",
            "atlas_flash.gca",
            "out.lta",
        ][..],
    ] {
        out.push(line(&[], &fq, &[], &s(opts)));
    }
    // FS-1374: output names of 99, 100, 104, 105 and 110 characters (without the extension)
    for n in [99usize, 100, 104, 105, 110] {
        let name = format!("{}.lta", "o".repeat(n));
        out.push(line(
            &[],
            &fs,
            &[],
            &s(&["-s", "1", "in.mgz", "atlas.gca", &name]),
        ));
    }
    out
}

/// The cases of a run of the probe: the prelude, then `n` seeded combinations of options.
pub fn generate(seed: u64, n: usize) -> Vec<String> {
    let mut out = prelude();
    let mut g = Gen::new(seed);
    let fs = files(&mut g);
    let pool: &[&[&str]] = &[
        &["-var"],
        &["-robust"],
        &["-lh"],
        &["-rh"],
        &["-nocerebellum"],
        &["-baby"],
        &["-renorm", "renorm.txt"],
        &["-mask", "mask.mgz"],
        &["-uns", "3"],
        &["-skull"],
        &["-rigid"],
        &["-clamp", "3"],
        &["-d", "1", "0", "-1"],
        &["-r", "0", "3", "0"],
        &["-b", "0.75"],
        &["-t", "init.lta"],
        &["-t", "ident.lta"],
        &["-novar"],
        &["-noscale"],
        &["-noiscale"],
        &["-iscale", "1.2"],
        &["-max_angle", "10"],
        &["-max_scale", "0.05"],
        &["-trans", "10"],
        &["-prior", "0.6"],
        &["-spacing", "4"],
        &["-scales", "2"],
    ];
    for _ in 0..n {
        let mut a = s(&["-s", "1"]);
        for _ in 0..g.int(1, 3) {
            a.extend(s(g.pick(pool)));
        }
        let input = if g.chance(4) { "inf.mgz" } else { "in.mgz" };
        if g.chance(4) {
            a.extend(s(&["-norm", "norm.mgz"]));
        }
        if g.chance(6) {
            a.extend(s(&["-fsamples", "fs.mgz"]));
        }
        let output = if g.chance(5) { "out.xfm" } else { "out.lta" };
        a.extend(s(&[input, "atlas.gca", output]));
        out.push(line(&[], &fs, &[], &a));
    }
    out
}

/// The options without their values (FS-1375: a value read at once, a name only kept), then an
/// output that cannot be written (FS-1488: a folder that does not exist, by every kind of name the
/// transform's writer knows).
pub fn missing_cases() -> Vec<String> {
    let mut g = Gen::new(12);
    let fs = files(&mut g);
    let mut out = Vec::new();
    for name in [
        "-mask",
        "-fsamples",
        "-isamples",
        "-samples",
        "-nsamples",
        "-renorm",
        "-renormalize",
        "-flash_parms",
        "-write_mean",
        "-norm",
        "-rusage",
        "-f",
        "-diag",
        "-t2mask",
        "-amask",
        "-example",
        "-t",
        "-l",
        "-clamp",
        "-d",
        "-lscale",
        "-threads",
        "-uns",
        "-w",
    ] {
        out.push(line(&[], &fs, &[], &s(&["-s", "1", name])));
    }
    for a in [
        &["-t2mask", "t2.mgz"][..],
        &["-amask", "aseg.mgz"][..],
        &["-amask", "aseg.mgz", "t2.mgz"][..],
        &["-example", "in.mgz"][..],
        &["-lscale", "3"][..],
        &["-d", "1", "2"][..],
    ] {
        out.push(line(&[], &fs, &[], &s(a)));
    }
    for name in ["no/out.lta", "no/out.xfm", "no/out.dat", "no/out.fslmat"] {
        let a = [
            "-s",
            "1",
            "-fsamples",
            "fs.mgz",
            "in.mgz",
            "atlas.gca",
            name,
        ];
        out.push(line(&[], &fs, &[], &s(&a)));
    }
    out
}

/// FS-1759: a range of one value, then fewer than one step (FreeSurfer's program never ends on them).
pub fn range_cases() -> Vec<String> {
    let fs = files(&mut Gen::new(11));
    let end = ["in.mgz", "atlas.gca", "out.lta"];
    [
        &["-s", "1", "-trans", "0"][..],
        &["-s", "2", "-max_angle", "0"],
        &["-steps", "0"],
        &["-s", "-1"],
    ]
    .iter()
    .map(|a| line(&[], &fs, &[], &s(&[a, &end[..]].concat())))
    .collect()
}

/// The golden cases (`tests/mri_em_register_golden.rs`): the default path, `-mask -uns`, `-lh`,
/// `-renorm`, `-t` and an `.xfm` output.
pub fn golden_cases() -> Vec<String> {
    let mut g = Gen::new(11);
    let fs = files(&mut g);
    let cases: &[&[&str]] = &[
        &["-s", "1", "in.mgz", "atlas.gca", "out.lta"],
        &[
            "-s",
            "1",
            "-uns",
            "3",
            "-mask",
            "mask.mgz",
            "in.mgz",
            "atlas.gca",
            "out.lta",
        ],
        &["-s", "1", "-lh", "-var", "in.mgz", "atlas.gca", "out.lta"],
        &[
            "-s",
            "1",
            "-renorm",
            "renorm.txt",
            "-robust",
            "in.mgz",
            "atlas.gca",
            "out.lta",
        ],
        &[
            "-s",
            "1",
            "-t",
            "init.lta",
            "inf.mgz",
            "atlas.gca",
            "out.xfm",
        ],
    ];
    let mut out: Vec<String> = cases.iter().map(|a| line(&[], &fs, &[], &s(a))).collect();
    // relay 59: -exvivo's atlas update and writer, a two-sequence FLASH atlas mapped to swapped
    // sequences (the multispectral paths), -w's snapshots and views
    let fq = flash_files(&mrf_files(&fs));
    for (env, a) in [
        (
            &[][..],
            &[
                "-s",
                "1",
                "-exvivo",
                "-t",
                "ident.lta",
                "-scales",
                "0",
                "in.mgz",
                "atlas_mrf.gca",
                "out.lta",
            ][..],
        ),
        (
            &[][..],
            &[
                "-s",
                "1",
                "flash25.mgz",
                "flash20.mgz",
                "atlas_flash2.gca",
                "out.lta",
            ][..],
        ),
        (
            &["IMAGE_SIZE=48"][..],
            &[
                "-s",
                "1",
                "-w",
                "4",
                "-t",
                "init.lta",
                "in.mgz",
                "atlas.gca",
                "out.lta",
            ][..],
        ),
    ] {
        out.push(line(env, &fq, &[], &s(a)));
    }
    out
}

// ------------------------------------------------------------------ running a case

/// Text files listed with their bytes.
fn is_text(name: &str) -> bool {
    [".lta", ".xfm", ".dat", ".txt", ".log"]
        .iter()
        .any(|e| name.ends_with(e))
}

/// The volatile lines masked: the times (`took <m> minutes and <s> seconds`), the memory
/// (`#VMPC# ...`) and the run time (`FSRUNTIME@ ...`).
pub fn mask_volatile(s: &str) -> String {
    let mut out = Vec::new();
    for l in s.split("\\x0a") {
        if l.starts_with("#VMPC#") {
            out.push("#VMPC# <M>".to_owned());
        } else if l.starts_with("FSRUNTIME@") {
            out.push("FSRUNTIME@ <T>".to_owned());
        } else if let Some(at) = l.find(" took ") {
            if l.ends_with(" seconds.") {
                out.push(format!("{} took <T>", &l[..at]));
            } else {
                out.push(l.to_owned());
            }
        } else {
            out.push(l.to_owned());
        }
    }
    out.join("\\x0a")
}

/// Every file of a case's folder, sorted, each as `F <name> <fnv> <size>` (text files with their
/// bytes escaped), the folder's name in them as `<DIR>`; each folder as `D <name>`. The inputs
/// (named in `inputs`) are left out.
pub fn written(dir: &Path, inputs: &[String]) -> String {
    let d = dir.to_string_lossy().into_owned();
    let mut out = Vec::new();
    for (n, b) in collect_all(dir, "") {
        if inputs
            .iter()
            .any(|i| n == *i || i.starts_with(&format!("{n}/")))
        {
            continue;
        }
        match b {
            None => out.push(format!("D {n}")),
            Some(b) => {
                let b = mask_dir(&b, d.as_bytes());
                if is_text(&n) {
                    out.push(format!("F {n} {}", mask_volatile(&escape(&b))));
                } else {
                    out.push(format!("F {n} {:016x} {}", fnv(&b), b.len()));
                }
            }
        }
    }
    out.join(" ")
}

fn mask_dir(b: &[u8], d: &[u8]) -> Vec<u8> {
    if d.is_empty() {
        return b.to_vec();
    }
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i..].starts_with(d) {
            out.extend_from_slice(b"<DIR>");
            i += d.len();
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    out
}

fn collect_all(dir: &Path, prefix: &str) -> Vec<(String, Option<Vec<u8>>)> {
    let mut names: Vec<std::fs::DirEntry> = std::fs::read_dir(dir)
        .expect("the folder")
        .filter_map(|e| e.ok())
        .collect();
    names.sort_by_key(|e| e.file_name().to_string_lossy().into_owned().into_bytes());
    let mut out = Vec::new();
    for e in names {
        let n = format!("{prefix}{}", e.file_name().to_string_lossy());
        if e.path().is_dir() {
            out.push((n.clone(), None));
            out.extend(collect_all(&e.path(), &format!("{n}/")));
        } else {
            out.push((n, Some(std::fs::read(e.path()).expect("a file"))));
        }
    }
    out
}

/// Builds a case's folder (`dir`: empty) and returns its arguments (`@DIR@` replaced),
/// environment and input names.
fn setup(line: &str, dir: &Path) -> (Vec<String>, Vec<(String, String)>, Vec<String>) {
    let t: Vec<&str> = line.split_whitespace().collect();
    assert_eq!(t[0], "emreg");
    let d = dir.to_string_lossy().into_owned();
    let mut env = probe_env();
    if t[1] != "-" {
        let e = String::from_utf8(unhex(t[1])).expect("assignments");
        for a in e.split(';').filter(|a| !a.is_empty()) {
            let (k, v) = a.split_once('=').expect("NAME=value");
            env.push((k.to_owned(), v.replace("@DIR@", &d)));
        }
    }
    let nfiles: usize = t[2].parse().expect("a count");
    let mut i = 3;
    let mut inputs = Vec::new();
    for _ in 0..nfiles {
        let p = dir.join(t[i]);
        if let Some(parent) = p.parent() {
            std::fs::create_dir_all(parent).expect("a folder");
        }
        std::fs::write(&p, unhex(t[i + 1])).expect("a case file");
        inputs.push(t[i].to_owned());
        i += 2;
    }
    let ndirs: usize = t[i].parse().expect("a count");
    for k in 0..ndirs {
        let name = String::from_utf8(unhex(t[i + 1 + k])).expect("a folder name");
        std::fs::create_dir_all(dir.join(&name)).expect("a folder");
        inputs.push(name);
    }
    i += 1 + ndirs;
    let nargs: usize = t[i].parse().expect("a count");
    let args = (0..nargs)
        .map(|k| {
            String::from_utf8(unhex(t[i + 1 + k]))
                .expect("an argument")
                .replace("@DIR@", &d)
        })
        .collect();
    (args, env, inputs)
}

/// The base environment of every case (both sides): one thread, the LTA's creation line fixed.
pub fn probe_env() -> Vec<(String, String)> {
    let mut e = info::probe_env();
    for (k, v) in [
        ("USER", "larmorx"),
        ("TZ", "UTC0"),
        (
            "FREESURFER_REPLACEMENT_FOR_CREATION_TIME_STRING",
            "Thu Jan  1 00:00:00 1970",
        ),
    ] {
        e.push((k.to_owned(), v.to_owned()));
    }
    e
}

thread_local! {
    /// The thread count [`run_line_threads`] gives the port instead of the case's
    /// `OMP_NUM_THREADS` (the golden tests' runs on several threads: the same lines).
    static THREADS: std::cell::Cell<Option<usize>> = const { std::cell::Cell::new(None) };
}

/// The port's line for a case line and the defects it noted (`dir`: an empty folder).
pub fn run_line_in(line: &str, mode: UpstreamDefects, dir: &Path) -> (String, Vec<&'static str>) {
    let (args, env, inputs) = setup(line, dir);
    let environment = Environment::from_pairs(env);
    let mut g = Globals::new(mode);
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let threads = THREADS.with(|t| t.get()).unwrap_or_else(|| {
        environment
            .get("OMP_NUM_THREADS")
            .and_then(|v| v.to_str())
            .and_then(|v| v.parse().ok())
            .unwrap_or(0)
    });
    let status = run_with(
        &mut g,
        &args,
        &environment,
        Some(dir),
        threads,
        &mut out,
        &mut err,
    );
    let d = dir.to_string_lossy().into_owned();
    let mask = |b: &[u8]| mask_volatile(&escape(b).replace(&escape(d.as_bytes()), "<DIR>"));
    let files = written(dir, &inputs);
    let end = match status {
        134 => "CRASH 6".to_owned(),
        136 => "CRASH 8".to_owned(),
        139 => "CRASH 11".to_owned(),
        s => format!("EXIT {s}"),
    };
    let text = format!("{end} | {} | {} | {files}", mask(&out), mask(&err));
    let ids = g.notices.as_slice().iter().map(|n| n.defect.id).collect();
    (text, ids)
}

/// [`run_line`] with the port on `threads` threads.
pub fn run_line_threads(
    line: &str,
    mode: UpstreamDefects,
    threads: usize,
) -> (String, Vec<&'static str>) {
    THREADS.with(|t| t.set(Some(threads)));
    let r = run_line(line, mode);
    THREADS.with(|t| t.set(None));
    r
}

/// [`run_line_in`] in a fresh temporary folder.
pub fn run_line(line: &str, mode: UpstreamDefects) -> (String, Vec<&'static str>) {
    let dir = tempfile::tempdir().expect("a temporary folder");
    run_line_in(line, mode, dir.path())
}
