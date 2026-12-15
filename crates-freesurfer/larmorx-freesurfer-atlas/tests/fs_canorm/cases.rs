// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The fs-canorm probe's cases (`validation/probes/fs-canorm/`): `mri_ca_normalize` command lines
//! with the files they read (the fs-emreg probe's small atlas, head, masks, transforms and tables,
//! `fs_emreg/cases.rs`, with a control-point file and a precomputed control-point volume), and
//! the port's answer to each, printed as `check.py` prints the official program's (`<status> |
//! <stdout> | <stderr> | <files>`, C-escaped; the times masked).
//!
//! A case line is `canorm <env> <nfiles> [<name> <hex>]... <ndirs> [<hex>]... <nargs> [<hex>]...`
//! as the fs-emreg lines. Track D's relay 62.
#![allow(dead_code)]

#[path = "../fs_emreg/cases.rs"]
mod emreg;

use std::path::Path;

use larmorx_core::defects::UpstreamDefects;
use larmorx_freesurfer_atlas::mri_ca_normalize::main::run_with;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::run::Environment;
use larmorx_freesurfer_gca::gcam::gcam_alloc;
use larmorx_freesurfer_gca::gcam_write::{gcam_init_vol_geom, m3z_write};
use larmorx_freesurfer_mri::mri::{MRI_FLOAT, MRI_UCHAR, mri_alloc_sequence, mri_copy_header};
use larmorx_freesurfer_mri::voxel::mri_set_vox_val;

pub use emreg::{Gen, N, escape, hex, mask_volatile, s, tissue, unhex};
use emreg::{files, flash_files, head, mrf_files, probe_env, write_as};

/// The colour table `FSENVgetenv` reads (`$FREESURFER_HOME/FreeSurferColorLUT.txt`).
const LUT: &[u8] = b"0 Unknown 0 0 0 0\n2 Left-Cerebral-White-Matter 245 245 245 0\n3 Left-Cerebral-Cortex 205 62 78 0\n41 Right-Cerebral-White-Matter 0 225 0 0\n42 Right-Cerebral-Cortex 205 62 78 0\n";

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
    let mut t = vec!["canorm".to_owned(), hex(all.join(";").as_bytes())];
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

/// The fs-emreg files and those of `mri_ca_normalize`'s options: a control-point file
/// (`control.dat`: points in the white matter, surface coordinates) and a precomputed
/// control-point volume (`ctrl_in.mgz`: 6 float frames, labels in 0-2, means in 3-5).
pub fn canorm_files(g: &mut Gen) -> Vec<(String, Vec<u8>)> {
    let mut v = files(g);
    v.push((
        "control.dat".to_owned(),
        b"5 2 3\n-6 1 2\n4 -3 -2\n-5 -2 4\n3 4 -1\ninfo\nnumpoints 5\nuseRealRAS 0\n".to_vec(),
    ));
    let tmpl = head(g, [2, -1, 1], MRI_UCHAR, 0, 16);
    let mut fs = Globals::new(UpstreamDefects::Fix);
    let (mut o, mut e) = (Vec::new(), Vec::new());
    let mut c =
        mri_alloc_sequence(&mut fs, &mut o, &mut e, N, N, N, MRI_FLOAT, 6).expect("a volume");
    mri_copy_header(&mut fs, &mut o, &mut e, &tmpl, Some(&mut c)).expect("a header");
    for z in 0..N {
        for y in 0..N {
            for x in 0..N {
                let (l, _) = tissue(x - 2, y + 1, z - 1, N);
                // every third white matter voxel of the left and right hemispheres
                if (l == 2 || l == 41) && (x + 2 * y + 3 * z) % 3 == 0 {
                    for f in 0..3 {
                        if (x + y + z + f) % 2 == 0 {
                            mri_set_vox_val(&mut fs, &mut e, &mut c, x, y, z, f, l as f32, 0)
                                .expect("a voxel");
                            let m = 105 + ((x * 7 + y * 3 + z) % 9);
                            mri_set_vox_val(&mut fs, &mut e, &mut c, x, y, z, f + 3, m as f32, 0)
                                .expect("a voxel");
                        }
                    }
                }
            }
        }
    }
    v.push(("ctrl_in.mgz".to_owned(), write_as(&mut c, "ctrl_in.mgz")));
    v
}

/// [`canorm_files`] and a nonlinear morph (`morph.m3z`, relay 64 of track D): the atlas's 8^3
/// nodes (spacing 4) of the head's grid, each at its atlas voxel moved as `init.lta`'s inverse
/// moves it (2, -1, 1 voxels) and by -2 to 2 eighths of a voxel per axis (integer arithmetic),
/// the image and atlas geometries the head's, written as FreeSurfer's morph file.
pub fn morph_files(fs: &[(String, Vec<u8>)]) -> Vec<(String, Vec<u8>)> {
    let mut g = Gen::new(29);
    let geom = head(&mut g, [2, -1, 1], MRI_UCHAR, 0, 16);
    let mut fg = Globals::new(UpstreamDefects::Fix);
    let mut e: Vec<u8> = Vec::new();
    let mut m = gcam_alloc(&mut fg, &mut e, 8, 8, 8).expect("a morph");
    m.spacing = 4;
    gcam_init_vol_geom(&mut m, &geom, &geom);
    let d = |a: i32| f64::from(a % 5 - 2) * 0.125;
    for i in 0..8 {
        for j in 0..8 {
            for k in 0..8 {
                let n = m.node_mut(i, j, k);
                (n.origx, n.origy, n.origz) =
                    (f64::from(4 * i), f64::from(4 * j), f64::from(4 * k));
                n.x = f64::from(4 * i + 2) + d(i * 7 + j * 3 + k * 5);
                n.y = f64::from(4 * j - 1) + d(i * 3 + j * 5 + k * 7);
                n.z = f64::from(4 * k + 1) + d(i * 5 + j * 7 + k * 3);
            }
        }
    }
    let t = tempfile::tempdir().expect("a temporary folder");
    m3z_write(&mut fg, &mut e, Some(t.path()), &m, "morph.m3z");
    let mut fx = fs.to_vec();
    fx.push((
        "morph.m3z".to_owned(),
        std::fs::read(t.path().join("morph.m3z")).expect("the morph written"),
    ));
    fx
}

/// The cases every run makes, in order: the command line, then every option on the head.
pub fn prelude() -> Vec<String> {
    let mut g = Gen::new(7);
    let fs = canorm_files(&mut g);
    let mut out = Vec::new();
    // the command line
    for a in [
        &[][..],
        &["-u"][..],
        &["--help"][..],
        &["-h"][..],
        &["-zzz", "in.mgz", "atlas.gca", "init.lta", "out.mgz"][..],
        &["in.mgz", "atlas.gca", "init.lta"][..],
        &["-mask"][..],
        &["-sigma"][..],
        &["-example", "in.mgz"][..],
        &["-t2mask"][..],
        &["nothere.mgz", "atlas.gca", "init.lta", "out.mgz"][..],
        &["in.mgz", "nothere.gca", "init.lta", "out.mgz"][..],
        &["in.mgz", "atlas.gca", "nothere.lta", "out.mgz"][..],
        &["in.mgz", "atlas.gca", "ras.lta", "out.mgz"][..],
        &[
            "in.mgz",
            "in.mgz",
            "atlas.gca",
            "init.lta",
            "o1.mgz",
            "o2.mgz",
        ][..],
        &["in.mgz", "in.mgz", "atlas.gca", "init.lta", "o1.mgz"][..],
    ] {
        out.push(line(&[], &fs, &[], &s(a)));
    }
    let base = ["in.mgz", "atlas.gca", "init.lta", "out.mgz"];
    // the options on the masked head (recon-all's -mask: its background 0), and alone
    let mut add = |opts: &[&str]| {
        let mut a = s(opts);
        if !opts.iter().any(|o| o.ends_with("mask")) {
            a.extend(s(&["-mask", "mask.mgz"]));
        }
        a.extend(s(&base));
        out.push(line(&[], &fs, &[], &a));
    };
    add(&[]);
    add(&["-c", "ctrl.mgz", "-mask", "mask.mgz"]);
    add(&["-mask", "mask.mgz", "-noedit", "1"]);
    add(&["-mask", "mask.mgz", "-dilate", "2"]);
    add(&["-mask", "nothere.mgz"]);
    add(&["-fsamples", "fs.mgz"]);
    add(&["-nsamples", "ns.mgz", "-n", "1"]);
    add(&["-n", "2"]);
    add(&["-n", "0"]);
    add(&["-prior", "0.3"]);
    add(&["-p", "0.5"]);
    add(&["-sigma", "2", "-f", "control.dat"]);
    add(&["-fonly", "control.dat"]);
    add(&["-f", "nothere.dat"]);
    add(&["-extra_norm", "0.2"]);
    add(&["-novar"]);
    add(&["-lh"]);
    add(&["-rh"]);
    add(&["-nocerebellum"]);
    add(&["-renorm", "renorm.txt"]);
    add(&["-renorm", "renorm_bad.txt"]);
    add(&["-renorm", "renorm_first.txt"]);
    add(&["-renorm", "nothere.txt"]);
    add(&["-t2mask", "t2.mgz", "150"]);
    add(&["-amask", "aseg.mgz", "t2.mgz", "150"]);
    add(&["-t2mask", "nothere.mgz", "150"]);
    add(&["-mask", "mask.mgz", "-t2mask", "nothere.mgz", "150"]);
    add(&["-aseg", "aseg.mgz", "0.5"]);
    add(&["-aseg", "nothere.mgz", "0.5"]);
    add(&["-seg", "aseg.mgz"]);
    add(&["-seg", "nothere.mgz"]);
    add(&["-long", "aseg.mgz"]);
    add(&["-long", "aseg.mgz", "-seg", "aseg.mgz"]);
    add(&["-long", "nothere.mgz"]);
    add(&["-r", "ctrl_in.mgz"]);
    add(&["-r", "ctrl_in.mgz", "-c", "ctrl.mgz"]);
    add(&["-r", "nothere.mgz"]);
    add(&["-W"]);
    add(&["-debug_voxel", "16", "16", "16"]);
    add(&["-debug_voxel", "16", "16", "16", "-c", "ctrl.mgz"]);
    add(&["-debug_node", "4", "4", "4"]);
    add(&["-tr", "20", "-te", "3", "-alpha", "30"]);
    add(&["-example", "in.mgz", "aseg.mgz"]);
    add(&["-example", "in.mgz", "nothere.mgz"]);
    add(&["-example", "nothere.mgz", "aseg.mgz"]);
    // the head without a mask (its background above 0: FS-1462), and a float input
    out.push(line(&[], &fs, &[], &s(&base)));
    out.push(line(
        &[],
        &fs,
        &[],
        &s(&[
            "-c",
            "ctrl.mgz",
            "inf.mgz",
            "atlas.gca",
            "init.lta",
            "out.mgz",
        ]),
    ));
    // FLASH and parameter atlases (fs-emreg's): one and two sequences
    let fq = flash_files(&mrf_files(&fs));
    for a in [
        &["flash20.mgz", "atlas_flash.gca", "init.lta", "out.mgz"][..],
        &["flash25.mgz", "atlas_flash.gca", "init.lta", "out.mgz"][..],
        &[
            "flash20.mgz",
            "flash25.mgz",
            "atlas_flash2.gca",
            "init.lta",
            "o1.mgz",
            "o2.mgz",
        ][..],
        &[
            "flash20.mgz",
            "flash25.mgz",
            "atlas_param.gca",
            "init.lta",
            "o1.mgz",
            "o2.mgz",
        ][..],
        &[
            "-flash",
            "tissue.txt",
            "in.mgz",
            "atlas.gca",
            "init.lta",
            "out.mgz",
        ][..],
    ] {
        out.push(line(&[], &fq, &[], &s(a)));
    }
    // a nonlinear morph in place of the linear transform (relay 64 of track D)
    let fm = morph_files(&fs);
    for a in [
        &[
            "-c",
            "ctrl.mgz",
            "-mask",
            "mask.mgz",
            "in.mgz",
            "atlas.gca",
            "morph.m3z",
            "out.mgz",
        ][..],
        &[
            "-fsamples",
            "fs.mgz",
            "-nsamples",
            "ns.mgz",
            "-n",
            "1",
            "in.mgz",
            "atlas.gca",
            "morph.m3z",
            "out.mgz",
        ][..],
        &["-n", "2", "inf.mgz", "atlas.gca", "morph.m3z", "out.mgz"][..],
        &[
            "-debug_voxel",
            "10",
            "12",
            "14",
            "-n",
            "1",
            "in.mgz",
            "atlas.gca",
            "morph.m3z",
            "out.mgz",
        ][..],
        &[
            "-f",
            "control.dat",
            "in.mgz",
            "atlas.gca",
            "morph.m3z",
            "out.mgz",
        ][..],
    ] {
        out.push(line(&[], &fm, &[], &s(a)));
    }
    out
}

/// The prelude and `n` seeded combinations of options.
pub fn generate(seed: u64, n: usize) -> Vec<String> {
    let mut out = prelude();
    let mut g = Gen::new(seed);
    let fs = canorm_files(&mut g);
    let pool: &[&[&str]] = &[
        &["-mask", "mask.mgz"],
        &["-c", "ctrl.mgz"],
        &["-n", "1"],
        &["-n", "2"],
        &["-prior", "0.5"],
        &["-prior", "0.7"],
        &["-sigma", "3"],
        &["-f", "control.dat"],
        &["-extra_norm", "0.1"],
        &["-novar"],
        &["-lh"],
        &["-rh"],
        &["-nocerebellum"],
        &["-renorm", "renorm.txt"],
        &["-dilate", "1"],
        &["-noedit", "1"],
        &["-aseg", "aseg.mgz", "0.5"],
        &["-fsamples", "fs.mgz"],
        &["-nsamples", "ns.mgz"],
        &["-p", "0.3"],
    ];
    for _ in 0..n {
        let mut a = Vec::new();
        for _ in 0..g.int(1, 3) {
            a.extend(s(g.pick(pool)));
        }
        if !g.chance(4) && !a.iter().any(|o| o == "-mask") {
            a.extend(s(&["-mask", "mask.mgz"]));
        }
        let input = if g.chance(4) { "inf.mgz" } else { "in.mgz" };
        let xform = if g.chance(3) { "ident.lta" } else { "init.lta" };
        a.extend(s(&[input, "atlas.gca", xform, "out.mgz"]));
        out.push(line(&[], &fs, &[], &a));
    }
    out
}

/// The golden cases (`tests/mri_ca_normalize_golden.rs`): recon-all's call, the float input, and
/// the file, segmentation and precomputed control points; then two with a nonlinear morph.
pub fn golden_cases() -> Vec<String> {
    let mut g = Gen::new(11);
    let fs = canorm_files(&mut g);
    let cases: &[&[&str]] = &[
        &[
            "-c",
            "ctrl.mgz",
            "in.mgz",
            "atlas.gca",
            "init.lta",
            "out.mgz",
        ],
        &["-n", "2", "inf.mgz", "atlas.gca", "ident.lta", "out.mgz"],
        &[
            "-f",
            "control.dat",
            "-fsamples",
            "fs.mgz",
            "in.mgz",
            "atlas.gca",
            "init.lta",
            "out.mgz",
        ],
        &[
            "-aseg",
            "aseg.mgz",
            "0.5",
            "in.mgz",
            "atlas.gca",
            "init.lta",
            "out.mgz",
        ],
        &[
            "-r",
            "ctrl_in.mgz",
            "in.mgz",
            "atlas.gca",
            "init.lta",
            "out.mgz",
        ],
    ];
    // every case on the masked head (recon-all's -mask: its background 0, FS-1462 not reached)
    let mut out: Vec<String> = cases
        .iter()
        .map(|a| {
            let mut v = s(&["-mask", "mask.mgz"]);
            v.extend(s(a));
            line(&[], &fs, &[], &v)
        })
        .collect();
    // relay 64 of track D: a nonlinear morph (recon-all's call; the float input with the samples)
    let fm = morph_files(&fs);
    for a in [
        &[
            "-c",
            "ctrl.mgz",
            "in.mgz",
            "atlas.gca",
            "morph.m3z",
            "out.mgz",
        ][..],
        &[
            "-fsamples",
            "fs.mgz",
            "-n",
            "1",
            "inf.mgz",
            "atlas.gca",
            "morph.m3z",
            "out.mgz",
        ][..],
    ] {
        let mut v = s(&["-mask", "mask.mgz"]);
        v.extend(s(a));
        out.push(line(&[], &fm, &[], &v));
    }
    out
}

// ------------------------------------------------------------------ running a case

/// FNV-1a of `b` (64 bits), as `check.py`'s.
fn fnv(b: &[u8]) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for &c in b {
        h = (h ^ u64::from(c)).wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

/// A volume's bytes decompressed (gzip) with each command line it records (the 8-byte length
/// before `ProgramName: ` to the NUL after it: the time, the user, the machine) as `<CMD>`, as
/// `check.py`'s `mgz_without_command_lines`.
pub fn mgz_without_command_lines(b: &[u8]) -> Vec<u8> {
    use std::io::Read;
    let mut raw = Vec::new();
    let b: &[u8] = if b.starts_with(&[0x1f, 0x8b]) {
        let mut d = flate2::read::MultiGzDecoder::new(b);
        if d.read_to_end(&mut raw).is_err() {
            return b.to_vec();
        }
        &raw
    } else {
        b
    };
    let mut out: Vec<u8> = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i..].starts_with(b"ProgramName: ") && out.len() >= 8 {
            out.truncate(out.len() - 8);
            out.extend_from_slice(b"<CMD>");
            i = b[i..]
                .iter()
                .position(|&c| c == 0)
                .map_or(b.len(), |k| i + k);
            continue;
        }
        out.push(b[i]);
        i += 1;
    }
    out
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

fn is_text(name: &str) -> bool {
    [".lta", ".xfm", ".dat", ".txt", ".log"]
        .iter()
        .any(|e| name.ends_with(e))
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

/// Every file of a case's folder, sorted, each as `F <name> <fnv> <size>` (text files with their
/// bytes escaped; `.mgz` volumes decompressed without their command lines), the folder's name in
/// them as `<DIR>`; each folder as `D <name>`. The inputs (named in `inputs`) are left out.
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
                let b = if n.ends_with(".mgz") {
                    mgz_without_command_lines(&b)
                } else {
                    b
                };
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

/// Builds a case's folder (`dir`: empty) and returns its arguments (`@DIR@` replaced),
/// environment and input names.
fn setup(line: &str, dir: &Path) -> (Vec<String>, Vec<(String, String)>, Vec<String>) {
    let t: Vec<&str> = line.split_whitespace().collect();
    assert_eq!(t[0], "canorm");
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
