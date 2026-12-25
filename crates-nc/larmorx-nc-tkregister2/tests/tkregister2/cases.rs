// SPDX-License-Identifier: LicenseRef-FreeSurfer-CorTechs
// Part of larmorx-nc-tkregister2 (FreeSurfer/CorTechs Software License Agreement; see LICENSE), a
// modified version of FreeSurfer's tkregister2. Copyright 2026 Karel Lopez Vilaret.
//! `tkregister2_cmdl`'s cases (`validation/probes/fs-tkregister2/`, `tests/golden.rs`): command lines
//! with the files they read (small headers written here with plain arithmetic), and the port's
//! answer to each, printed as `check.py` prints the official program's: `<status> | <stdout> |
//! <stderr> | <files>`, C-escaped, the case's folder as `<DIR>`, the names of temporary files masked.
//!
//! A case line is `tkreg <env> <nfiles> [<hex of the name> <hex>]... <ndirs> [<hex>]... <nargs> [<hex>]...`
//! (`<env>`: the hex of `NAME=value` assignments joined by `;`; `@DIR@` in it and in the arguments
//! is the case's folder).
#![allow(dead_code)]

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::OnceLock;

use larmorx_core::defects::UpstreamDefects;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::run::Environment;
use larmorx_nc_tkregister2::register::run_with;

type Files = Vec<(String, Vec<u8>)>;

/// A grid: its size, voxel sizes, direction cosines (x, y, z) and centre.
#[derive(Clone, Copy)]
pub struct Grid {
    pub n: [i32; 3],
    pub d: [f32; 3],
    pub dc: [f32; 9],
    pub c: [f32; 3],
}

/// The coronal orientation of a conformed volume.
const COR: [f32; 9] = [-1.0, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 1.0, 0.0];
/// Axial, turned a little (the rows of a rotation by the angles of cosine 0.96 and 0.8).
const AX: [f32; 9] = [-0.96, 0.28, 0.0, -0.224, -0.768, 0.6, 0.168, 0.576, 0.8];
/// Axial without a turn, columns to the right (a positive determinant).
const RAS: [f32; 9] = [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0];

pub const ORIG: Grid = Grid {
    n: [256, 256, 256],
    d: [1.0, 1.0, 1.0],
    dc: COR,
    c: [1.5, -12.25, 8.0],
};
/// A coronal target of another size (a high-resolution `orig`).
const HIRES: Grid = Grid {
    n: [320, 320, 320],
    d: [0.8, 0.8, 0.8],
    dc: COR,
    c: [1.5, -12.25, 8.0],
};
const AXT: Grid = Grid {
    n: [192, 224, 160],
    d: [1.0, 0.9375, 1.2],
    dc: AX,
    c: [-3.5, 10.0, 22.0],
};
const BOLD: Grid = Grid {
    n: [64, 64, 33],
    d: [3.0, 3.0, 3.6],
    dc: AX,
    c: [2.0, -20.5, 14.0],
};
const POS: Grid = Grid {
    n: [70, 80, 40],
    d: [2.5, 2.4, 3.0],
    dc: RAS,
    c: [0.5, -18.0, 11.0],
};
const INT: Grid = Grid {
    n: [96, 96, 60],
    d: [2.0, 2.0, 2.5],
    dc: AX,
    c: [1.0, -19.0, 12.0],
};
const MNI: Grid = Grid {
    n: [256, 256, 256],
    d: [1.0, 1.0, 1.0],
    dc: COR,
    c: [0.0, 0.0, 0.0],
};

/// An MGH header (version 1, one frame of unsigned bytes) and nothing after it: the program reads
/// headers only.
pub fn mgh(g: &Grid) -> Vec<u8> {
    let mut b = Vec::new();
    for v in [1, g.n[0], g.n[1], g.n[2], 1, 0, 0] {
        b.extend_from_slice(&v.to_be_bytes());
    }
    b.extend_from_slice(&1i16.to_be_bytes());
    for v in g.d.iter().chain(&g.dc).chain(&g.c) {
        b.extend_from_slice(&v.to_be_bytes());
    }
    b.resize(284, 0);
    b
}

/// The same with its voxels (0), for a volume that is read whole.
fn mgh_whole(g: &Grid) -> Vec<u8> {
    let mut b = mgh(g);
    b.resize(284 + (g.n[0] * g.n[1] * g.n[2]) as usize, 0);
    b
}

fn gz(b: &[u8]) -> Vec<u8> {
    let mut e = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::new(6));
    e.write_all(b).expect("in memory");
    e.finish().expect("in memory")
}

/// A NIfTI-1 header (`.nii`, unsigned bytes, the matrix in its sform), without voxels.
fn nii(g: &Grid) -> Vec<u8> {
    let mut b = vec![0u8; 352];
    b[0..4].copy_from_slice(&348i32.to_le_bytes());
    for (k, v) in [3, g.n[0], g.n[1], g.n[2], 1, 1, 1, 1].iter().enumerate() {
        b[40 + 2 * k..42 + 2 * k].copy_from_slice(&(*v as i16).to_le_bytes());
    }
    b[70..72].copy_from_slice(&2i16.to_le_bytes());
    b[72..74].copy_from_slice(&8i16.to_le_bytes());
    for (k, v) in [1.0, g.d[0], g.d[1], g.d[2], 2.0].iter().enumerate() {
        b[76 + 4 * k..80 + 4 * k].copy_from_slice(&v.to_le_bytes());
    }
    b[108..112].copy_from_slice(&352f32.to_le_bytes());
    b[123] = 10; // mm, seconds
    b[254..256].copy_from_slice(&1i16.to_le_bytes());
    for r in 0..3 {
        let m: Vec<f32> = (0..3).map(|k| g.dc[3 * k + r] * g.d[k]).collect();
        let half: f32 = (0..3).map(|k| m[k] * (g.n[k] / 2) as f32).sum();
        for (k, v) in [m[0], m[1], m[2], g.c[r] - half].iter().enumerate() {
            let at = 280 + 16 * r + 4 * k;
            b[at..at + 4].copy_from_slice(&v.to_le_bytes());
        }
    }
    b[344..348].copy_from_slice(b"n+1\0");
    b
}

const M: [f64; 16] = [
    0.9968, 0.0523, -0.0601, 2.25, -0.0469, 0.9949, 0.0892, -7.5, 0.0645, -0.0861, 0.9942, 11.125,
    0.0, 0.0, 0.0, 1.0,
];
/// A matrix without an inverse.
const FLAT: [f64; 16] = [
    1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0,
];

fn rows(m: &[f64; 16], n: usize) -> String {
    (0..n)
        .map(|r| {
            let c: Vec<String> = (0..4).map(|c| format!("{:.8}", m[4 * r + c])).collect();
            c.join(" ") + "\n"
        })
        .collect()
}

/// A tkregister `register.dat`: the subject, the voxel sizes, the brightness, the matrix, the method.
fn reg(subject: &str, m: &[f64; 16], fscale: &str, method: &str) -> Vec<u8> {
    format!("{subject}\n3.0\n3.6\n{fscale}\n{}{method}", rows(m, 4)).into_bytes()
}

fn xfm(m: &[f64; 16]) -> Vec<u8> {
    let t = rows(m, 3);
    format!(
        "MNI Transform File\n%Wed Jan 1 00:00:00 2020>>> made by a test\n\nTransform_Type = Linear;\nLinear_Transform = \n{};\n",
        t.trim_end()
    )
    .into_bytes()
}

fn geometry(g: &Grid, name: &str) -> String {
    let v = |a: &[f32]| {
        let t: Vec<String> = a.iter().map(|x| format!("{x:.15e}")).collect();
        t.join(" ")
    };
    format!(
        "valid = 1  # volume info valid\nfilename = {name}\nvolume = {} {} {}\nvoxelsize = {}\nxras   = {}\nyras   = {}\nzras   = {}\ncras   = {}\n",
        g.n[0],
        g.n[1],
        g.n[2],
        v(&g.d),
        v(&g.dc[..3]),
        v(&g.dc[3..6]),
        v(&g.dc[6..]),
        v(&g.c)
    )
}

/// A linear transform array of one transform.
fn lta(
    ltype: i32,
    m: &[f64; 16],
    src: (&Grid, &str),
    dst: (&Grid, &str),
    subject: &str,
) -> Vec<u8> {
    format!(
        "# transform file x.lta\n# created by a test\n\ntype      = {ltype} # t\nnxforms   = 1\nmean      = 0.0000 0.0000 0.0000\nsigma     = 1.0000\n1 4 4\n{}src volume info\n{}dst volume info\n{}subject {subject}\nfscale 0.250000\n",
        rows(m, 4),
        geometry(src.0, src.1),
        geometry(dst.0, dst.1)
    )
    .into_bytes()
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn unhex(s: &str) -> Vec<u8> {
    (0..s.len() / 2)
        .map(|i| u8::from_str_radix(&s[2 * i..2 * i + 2], 16).expect("hex"))
        .collect()
}

/// Every file the cases read.
pub fn files() -> Files {
    let mut v: Files = Vec::new();
    let mut add = |n: &str, b: Vec<u8>| v.push((n.to_owned(), b));
    let lut = b"0 Unknown 0 0 0 0\n2 Left-Cerebral-White-Matter 245 245 245 0\n".to_vec();
    add("fsh/FreeSurferColorLUT.txt", lut);
    add("fsh/average/mni305.cor.mgz", gz(&mgh(&MNI)));
    add("fsh/average/ax.mgh", mgh(&AXT));
    let small = Grid {
        n: [8, 9, 10],
        ..ORIG
    };
    add("s1/mri/orig.mgz", gz(&mgh(&ORIG)));
    add("s1/mri/T1.mgz", gz(&mgh(&ORIG)));
    add("s1/mri/nu.mgz", gz(&mgh(&ORIG)));
    add("s1/mri/hires.mgz", gz(&mgh(&HIRES)));
    add("s1/mri/plain", mgh(&ORIG));
    add("s1/mri/aseg.mgz", gz(&mgh_whole(&small)));
    add("s1/mri/transforms/talairach.xfm", xfm(&M));
    add("s1/mri/transforms/other.xfm", xfm(&M));
    let nu = (&ORIG, "nu.mgz");
    let atlas = (&POS, "atlas.mgh");
    add(
        "s1/mri/transforms/talairach_with_skull.lta",
        lta(0, &M, nu, atlas, "s1"),
    );
    // an atlas that is not there (FS-1778)
    let gone = (&POS, "gone.gca");
    let l = lta(0, &M, nu, gone, "s2");
    add("s2/mri/transforms/talairach_with_skull.lta", l);
    add("s2/mri/nu.mgz", gz(&mgh(&ORIG)));
    add("s1/mri/transforms/talairach.lta", lta(1, &M, nu, atlas, ""));
    add("atlas.mgh", mgh(&POS));
    add("mov.mgh", mgh(&BOLD));
    add("pos.nii", nii(&POS));
    add("ax.mgh", mgh(&AXT));
    add("hires.mgh", mgh(&HIRES));
    add("cor.mgh", mgh(&ORIG));
    add("int.mgh", mgh(&INT));
    add("reg.dat", reg("s1", &M, "0.15", "round\n"));
    add("reg0.dat", reg("s1", &M, "0", "round\n"));
    add("regtk.dat", reg("s1", &M, "0.2", "tkregister\n"));
    add("regold.dat", reg("s1", &M, "0.2", ""));
    add("regfloor.dat", reg("s1", &M, "0.2", "floor\n"));
    add("regflat.dat", reg("s1", &FLAT, "0.2", "round\n"));
    add("regbad.dat", b"s1\n3.0\n3.6\n0.15\n1 0 0\n".to_vec());
    let (mv, og) = ((&BOLD, "mov.mgh"), (&ORIG, "orig.mgz"));
    add("ras.lta", lta(1, &M, mv, og, "s1"));
    add("v2v.lta", lta(0, &M, mv, og, "fsaverage"));
    add("nosub.lta", lta(1, &M, mv, og, ""));
    add("reg.lta", lta(14, &M, mv, og, "s1"));
    add("flat.lta", lta(1, &FLAT, mv, og, "s1"));
    add("fsl.mat", rows(&M, 4).into_bytes());
    add("fslshort.mat", rows(&M, 3).into_bytes());
    add("fslflat.mat", rows(&FLAT, 4).into_bytes());
    add("m.xfm", xfm(&M));
    add("flat.xfm", xfm(&FLAT));
    add("bad.xfm", b"not a transform\n".to_vec());
    let v2v = format!(
        "# target to mov\n\n#two\n{}",
        rows(&M, 4).replace(' ', "  ")
    );
    add("v2v.txt", v2v.into_bytes());
    add("v2vshort.txt", b"1 0 0 0\n# x\n0 1 0 0\n0 0 1".to_vec());
    add("v2vbad.txt", b"1 0 0 0\n0 1 x 0\n".to_vec());
    add("fsl/data/standard/avg152T1.nii.gz", gz(&nii(&POS)));
    add(
        "fsl/data/standard/avg152T1_LR-marked.nii.gz",
        gz(&nii(&POS)),
    );
    add("feat/example_func.nii", nii(&POS));
    add(
        "feat/reg/example_func2standard.mat",
        rows(&M, 4).into_bytes(),
    );
    add(
        "feat/reg/freesurfer/register.dat",
        reg("s1", &M, "0.15", "round\n"),
    );
    v
}

/// A case line; only the files its arguments, its environment or the program itself may read.
fn line(env: &[&str], files: &Files, dirs: &[&str], args: &[&str]) -> String {
    let mut e = vec!["SUBJECTS_DIR=@DIR@".to_owned()];
    e.push("FREESURFER_HOME=@DIR@/fsh".to_owned());
    e.push("FSLOUTPUTTYPE=NIFTI_GZ".to_owned());
    e.push("FSLDIR=@DIR@/fsl".to_owned());
    e.push("FS_TMPDIR=@DIR@/tmp".to_owned());
    for a in env {
        let name = a.split('=').next().unwrap_or("");
        e.retain(|x| !x.starts_with(&format!("{name}=")));
        if !a.ends_with("=!") {
            e.push((*a).to_owned());
        }
    }
    let wanted: Vec<&(String, Vec<u8>)> = files
        .iter()
        .filter(|(n, _)| {
            let own = !n.contains('/') || n.starts_with("fsh/") || n.starts_with("s1/");
            let named = |x: &str| args.iter().any(|a| a.contains(x));
            if n.contains('/') {
                own && (args.len() > 1)
                    || (n.starts_with("s2/") && named("s2"))
                    || named("feat")
                    || (n.starts_with("fsl/") && named("fsl"))
            } else {
                named(n.as_str()) || (n == "atlas.mgh" && named("--gca"))
            }
        })
        .collect();
    let mut t = vec!["tkreg".to_owned(), hex(e.join(";").as_bytes())];
    t.push(wanted.len().to_string());
    for (n, b) in wanted {
        t.push(hex(n.as_bytes()));
        t.push(hex(b));
    }
    let mut dirs: Vec<&str> = dirs.to_vec();
    dirs.push("tmp");
    t.push(dirs.len().to_string());
    t.extend(dirs.iter().map(|d| hex(d.as_bytes())));
    t.push(args.len().to_string());
    t.extend(args.iter().map(|a| hex(a.as_bytes())));
    t.join(" ")
}

/// The calls of `bbregister` (fMRIPrep's among them) and of FreeSurfer's other scripts.
fn script_calls(f: &Files, out: &mut Vec<String>) {
    for a in [
        // bbregister --init-header, its intermediate volume, --init-rr, --fslmat, --lta
        "--s s1 --mov mov.mgh --regheader --reg out.dat --noedit",
        "--s s1 --mov mov.mgh --int int.mgh reg.dat --noedit --reg out.dat",
        "--mov mov.mgh --s s1 --lta ras.lta --reg out.dat",
        "--mov mov.mgh --reg reg.dat --noedit --fslregout out.mat",
        "--mov mov.mgh --reg reg.dat --noedit --ltaout out.lta",
        "--mov mov.mgh --reg reg.dat --noedit --ltaout out.lta --targ cor.mgh",
        "--mov pos.nii --reg reg.dat --noedit --fslregout out.mat",
        // fslregister, conf2hires, reg-mni305.2mm, vol2subfield, reg-feat2anat
        "--mov mov.mgh --reg out.dat --targ orig --fstarg --regheader --fslregout out.mat --s s1 --noedit",
        "--s s1 --mov mov.mgh --targ orig --fstarg --fsl fsl.mat --reg out.dat --noedit",
        "--noedit --mov cor.mgh --targ ax.mgh --regheader --reg out.dat --ltaout out.lta",
        "--noedit --mov ax.mgh --targ cor.mgh --regheader --reg out.dat --ltaout out.lta",
        "--fstal --reg out.dat --s s1 --xfmout out.xfm --noedit",
        "--mov int.mgh --targ s1/mri/orig.mgz --regheader --ltaout out.lta --reg out.dat",
        // the version
        "--version",
        "--VERSION",
        "--help",
    ] {
        push(f, out, &[], a);
    }
}

fn push(f: &Files, out: &mut Vec<String>, env: &[&str], a: &str) {
    let args: Vec<&str> = a.split(' ').filter(|x| !x.is_empty()).collect();
    out.push(line(env, f, &[], &args));
}

/// One call, with variables of the environment given or (`NAME=!`) taken out.
pub fn one(env: &[&str], a: &str) -> String {
    let mut out = Vec::new();
    push(&files(), &mut out, env, a);
    out.remove(0)
}

/// The golden cases: the scripts' calls, one case per way a registration is given and per output,
/// one per defect.
pub fn golden_cases() -> Vec<String> {
    let f = files();
    let mut out = Vec::new();
    script_calls(&f, &mut out);
    for a in [
        "--targ ax.mgh --mov mov.mgh --reg reg.dat --fslregout o.mat --freeview o.fv --ltaout o.lta --xfmout o.xfm --det o.det",
        "--targ hires.mgh --mov mov.mgh --lta v2v.lta --reg o.lta --ltaout o2.lta --ltaout-inv --freeview o.fv",
        "--targ ax.mgh --mov pos.nii --xfm m.xfm --reg o.dat --xfmout o.xfm --s x",
        "--targ ax.mgh --mov mov.mgh --int int.mgh reg.dat --reg o.dat --freeview o.fv",
        "--targ ax.mgh --mov mov.mgh --vox2vox v2v.txt --reg o.dat --ltaout o.lta",
        "--targ ax.mgh --mov mov.mgh --regheader-center --reg o.dat --targ-orientation LPS --ltaout o.lta --xfmout o.xfm",
        "--targ cor.mgh --mov mov.mgh --reg regtk.dat --rot 10 -5 2.5 --trans 1 2 -3.5 --ltaout o.lta",
        "--targ cor.mgh --mov mov.mgh --regheader --rot 10 -5 2.5 --reg o.dat",
        "--fstal --s s1 --ltaout o.lta --reg o.lta",
        "--fstal --s s1",
        "--gca-skull s1 --reg o.dat",
        "--mov mov.mgh --regheader --reg o.dat --targ ax.mgh --conf-targ --ltaout o.lta",
        "--mov mov.mgh --lta-inv flat.lta --reg o.dat --s s1",
        "--mov mov.mgh --reg nodir/o.dat --regheader --s s1 --fslregout o.mat",
        "--mov mov.mgh --regheader --reg o.dat --s s1 --size",
        "--sd @DIR@/nowhere --mov mov.mgh --regheader --reg o.dat --s s1",
        "--mov",
        "-reg o.dat",
    ] {
        push(&f, &mut out, &[], a);
    }
    out
}

/// Every option, message and failure; then each kind of registration with each output, on every
/// pair of a target and a movable.
pub fn all_cases() -> Vec<String> {
    let f = files();
    let mut out = golden_cases();
    let ok = "--mov mov.mgh --regheader --reg o.dat --s s1";
    for a in [
        "",
        "--nothing",
        "-x",
        "x",
        "--mov mov.mgh",
        "--reg reg.dat",
        "--regheader --reg o.dat",
        "--mov mov.mgh --reg nothere.dat",
        "--mov mov.mgh --reg regbad.dat",
        "--mov mov.mgh --reg reg0.dat",
        "--mov mov.mgh --reg reg0.dat --freeview o.fv --ltaout o.lta",
        "--mov mov.mgh --reg regold.dat",
        "--mov mov.mgh --reg regold.dat --nofix",
        "--mov mov.mgh --reg regtk.dat",
        "--mov mov.mgh --reg regtk.dat --nofix --targ ax.mgh",
        "--mov mov.mgh --reg regtk.dat --targ ax.mgh",
        "--mov mov.mgh --reg regfloor.dat",
        "--mov mov.mgh --reg reg.lta",
        "--mov mov.mgh --reg v2v.lta --s s1",
        "--mov mov.mgh --reg ras.lta --ltaout o.lta",
        "--mov mov.mgh --reg reg.dat --s other",
        "--mov mov.mgh --reg reg.dat --subject s1",
        "--mov mov.mgh --reg reg.dat --targ hires --fstarg",
        "--mov mov.mgh --reg reg.dat --targ plain --fstarg",
        "--mov mov.mgh --reg reg.dat --targ nothere --fstarg",
        "--mov mov.mgh --reg reg.dat --targ nothere.mgh",
        "--mov mov.mgh --reg reg.dat --targ s1/mri/plain",
        "--mov mov.mgh --reg reg.dat --targ s1/mri/plain mgh",
        "--mov mov.mgh mgh --reg reg.dat --targ cor.mgh mgh",
        "--mov mov.mgh nifti1 --reg reg.dat",
        "--mov mov.mgh zzz --reg reg.dat",
        "--targ cor.mgh zzz --mov mov.mgh --reg reg.dat",
        "--mov nothere.mgh --reg reg.dat",
        "--mov reg.dat --reg reg.dat",
        "--mov mov.mgh --reg reg.dat --fstarg --nofstarg --targ cor.mgh",
        "--mov mov.mgh --reg o.dat --identity --s s1 --ltaout o.lta",
        "--mov mov.mgh --reg o.dat --identity --s s1 --targ ax.mgh --rot 3 4 5 --ltaout o.lta",
        "--mov mov.mgh --reg o.dat --identity --regheader --s s1",
        "--mov mov.mgh --reg o.dat --identity --regheader --s s1 --rot 3 4 5",
        "--mov mov.mgh --reg o.dat --IDENTITY --S s1",
        "--mov mov.mgh --reg o.dat --ReghEADER --s s1 --DEBUG --noedit --mgz",
        "--mov mov.mgh --debug --regheader --reg o.dat --s s1 --title a --tcl b --contrast 3 --midpoint 1 --fov 200",
        "--mov mov.mgh --regheader --reg o.dat --s s1 --2 --size 1.5 --plane cor --plane sag --plane ax --plane hor --slice 3 --volview mov --volview targ",
        "--plane x",
        "--volview x",
        "--mov mov.mgh --regheader --reg o.dat --s s1 --surf --lh-only --rh-only --surfs pial --surf white --surf-rgb 1 2 3 --tag --notag",
        "--mov mov.mgh --regheader --reg o.dat --s s1 --inorm --no-inorm --fixonly --fmov-targ --movscale 2 --movframe 1 --zero-cras --no-zero-cras --fixxfm --nofixxfm",
        "--mov mov.mgh --regheader --reg o.dat --s s1 --float2int tkregister",
        "--mov mov.mgh --regheader --reg o.dat --s s1 --float2int round --fmov 0.4 --ltaout o.lta",
        "--float2int x",
        "--mov mov.mgh --regheader --reg o.dat --s s1 --movbright 0.7 --freeview o.fv",
        "--mov mov.mgh --regheader --reg o.dat --s s1 --fmov x",
        "--mov mov.mgh --reg reg.dat --fmov 0.7",
        "--mov mov.mgh --regheader --reg o.dat --s s1 --gdiagno 0",
        "--mov mov.mgh --regheader --reg o.dat --s s1 --mov-orientation LPS --targ-orientation RAS --targ cor.mgh --ltaout o.lta --xfmout o.xfm",
        "--mov-orientation LLS",
        "--targ-orientation XYZ",
        "--targ-orientation LP",
        "--mov mov.mgh --regheader --reg o.dat --s s1 --seg s1/mri/aseg.mgz",
        "--mov mov.mgh --regheader --reg o.dat --s s1 --aseg",
        "--mov mov.mgh --regheader --reg o.dat --s s1 --aparc+aseg",
        "--mov mov.mgh --regheader --reg o.dat --s s1 --wmparc",
        "--mov mov.mgh --regheader --reg o.dat --s s1 --seg nothere.mgz",
        "--mov mov.mgh --regheader --reg o.dat --s s1 --det nodir/o.det",
        "--mov mov.mgh --regheader --reg o.dat --s s1 --ltaout nodir/o.lta --freeview nodir/o.fv --xfmout nodir/o.xfm --fslregout nodir/o.mat --det o.det",
        "--mov mov.mgh --regheader --reg o.xfm --ltaout o.dat --s s1",
        "--mov mov.mgh --regheader --reg o.fslmat --ltaout o2.reg --s s1",
        "--mov mov.mgh --regheader --reg o.txt --ltaout o2.xfm --s s1",
        "--mov mov.mgh --regheader --reg reg.dat --s s1",
        "--mov mov.mgh --lta nosub.lta --reg o.dat",
        "--mov mov.mgh --lta nosub.lta --reg o.dat --targ cor.mgh",
        "--mov mov.mgh --lta-inv ras.lta --reg o.dat --ltaout o.lta",
        "--mov mov.mgh --lta reg.lta --reg o.dat --ltaout o.lta",
        "--mov mov.mgh --lta nothere.lta --reg o.dat",
        "--mov mov.mgh --lta flat.lta --reg o.dat",
        "--mov mov.mgh --lta ras.lta --fsl fsl.mat --reg o.dat",
        "--mov mov.mgh --ixfm m.xfm --reg o.dat --s s1 --xfmout o.xfm",
        "--mov mov.mgh --ixfm flat.xfm --reg o.dat --s s1",
        "--mov mov.mgh --xfm flat.xfm --reg o.dat --s s1",
        "--mov mov.mgh --xfm bad.xfm --reg o.dat --s s1",
        "--mov mov.mgh --xfm nothere.xfm --reg o.dat --s s1",
        "--mov mov.mgh --xfm m.xfm --fsl fsl.mat --reg o.dat --s s1",
        "--mov mov.mgh --fsl fslshort.mat --reg o.dat --s s1",
        "--mov mov.mgh --fsl nothere.mat --reg o.dat --s s1",
        "--mov mov.mgh --fsl fslflat.mat --reg o.dat --s s1",
        "--mov mov.mgh --fslreg fsl.mat --reg o.dat --s s1 --fslregout o.mat --targ ax.mgh",
        "--mov mov.mgh --fsl fsl.mat --reg o.dat --s s1 --int int.mgh reg.dat",
        "--mov mov.mgh --fsl fsl.mat --reg o.dat --s s1 --identity",
        "--mov mov.mgh --regheader --int int.mgh reg.dat --reg o.dat --s s1",
        "--mov mov.mgh --int nothere.mgh reg.dat --reg o.dat --s s1",
        "--mov mov.mgh --int int.mgh nothere.dat --reg o.dat --s s1",
        "--mov mov.mgh --int int.mgh reg0.dat --reg o.dat --s s1 --freeview o.fv",
        "--mov mov.mgh --int int.mgh regtk.dat --reg o.dat --s s1 --ltaout o.lta",
        "--mov mov.mgh --int int.mgh",
        "--mov mov.mgh --vox2vox v2vshort.txt --reg o.dat --s s1",
        "--mov mov.mgh --vox2vox v2vbad.txt --reg o.dat --s s1",
        "--mov mov.mgh --vox2vox nothere.txt --reg o.dat --s s1",
        "--mov mov.mgh --vox2vox v2v.txt --reg o.dat --s s1 --regheader-center",
        "--mov mov.mgh --reg regflat.dat --ltaout o.lta --ltaout-inv",
        "--mov mov.mgh --reg regflat.dat --ltaout o.lta",
        "--mov mov.mgh --reg regflat.dat --fslregout o.mat",
        "--mov mov.mgh --reg regflat.dat --xfmout o.xfm",
        "--mov mov.mgh --lta ras.lta --rot 1 2 3 --trans 4 5 6 --reg o.dat",
        "--mov mov.mgh --reg reg.dat --trans 4 x 6",
        "--mov mov.mgh --reg reg.dat --rot 4 6",
        "--mov mov.mgh --reg reg.dat --trans 4",
        "--fstal",
        "--fstal --s s1 --regheader",
        "--fstal --s s1 --no-zero-cras --reg o.dat --ltaout o.lta",
        "--fstal --s s1 --nofixxfm",
        "--fstal --s s1 --targ hires.mgh --reg o.dat --ltaout o.lta --fslregout o.mat --freeview o.fv",
        "--fstal --s s1 --targ ax.mgh --reg o.dat --ltaout o.lta --xfmout o.xfm",
        "--fstal-targ ax.mgh --s s1 --reg o.dat --ltaout o.lta --xfmout o.xfm --freeview o.fv",
        "--fstal-targ nothere.mgh --s s1",
        "--fstal-avi --s s1",
        "--talxfmname other.xfm --s s1",
        "--talxfmname nothere.xfm --s s1",
        "--talxfmname other.xfm --s s1 --zero-cras --trans 1 2 3",
        "--fstal --s nobody",
        "--gca s1 --reg o.dat --ltaout o.lta",
        "--gca nobody --reg o.dat",
        "--gca s1",
        "--gca-skull s1",
        "--gca-skull s1 --reg o.dat --ltaout-inv",
        "--gca-skull s2 --reg o.dat",
        "--gca-skull s1 --reg o.dat --ltaout o.lta",
        "--fsl-targ --mov mov.mgh --regheader --reg o.dat",
        "--fsl-targ-lr --mov mov.mgh --regheader --reg o.dat --fslregout o.mat",
        "--feat feat",
        "--fsfeat feat",
        "--fsfeat nothere",
        "--feat nothere",
        "--check-reg --mov mov.mgh --regheader --s s1",
        "--check --mov mov.mgh",
        "--junk --mov mov.mgh --regheader --s s1 --ltaout o.lta",
        "-all-info",
        "--mov mov.mgh --all-info",
        "--version --mov mov.mgh --regheader --reg o.dat --s s1",
        "--mov mov.mgh --regheader --version --reg o.dat --s s1",
        "--mov mov.mgh --regheader --reg o.dat --s s1 --version",
    ] {
        push(&f, &mut out, &[], a);
    }
    // the options of one value at the end of the command line
    for o in "--seg --targ-orientation --mov-orientation --movbright --fmov --movscale --movframe --slice --plane --volview --talxfmname --xfm --ixfm --reg --lta --lta-inv --det --fsfeat --feat --fslreg --fsl --gca-skull --gca --vox2vox --ltaout --fslregout --freeview --xfmout --float2int --subject --s --sd --title --tcl --gdiagno --contrast --midpoint --fov --fstal-targ --targ --surf-rgb"
        .split(' ')
    {
        push(&f, &mut out, &[], o);
    }
    // the environment
    for (e, a) in [
        ("SUBJECTS_DIR=!", ok),
        ("SUBJECTS_DIR=!", "--help"),
        (
            "SUBJECTS_DIR=!",
            "--sd @DIR@ --mov mov.mgh --regheader --reg o.dat --s s1",
        ),
        (
            "SUBJECTS_DIR=@DIR@/nowhere",
            "--sd @DIR@ --mov mov.mgh --regheader --reg o.dat --s s1",
        ),
        ("FREESURFER_HOME=!", ok),
        ("FREESURFER_HOME=@DIR@/nowhere", "--fstal --s s1"),
        (
            "FSLOUTPUTTYPE=!",
            "--mov mov.mgh --reg reg.dat --fslregout o.mat",
        ),
        (
            "FSLOUTPUTTYPE=!",
            "--mov mov.mgh --fsl fsl.mat --reg o.dat --s s1",
        ),
        (
            "FSLOUTPUTTYPE=ANALYZE",
            "--mov pos.nii --reg reg.dat --fslregout o.mat",
        ),
        (
            "FSLOUTPUTTYPE=ANALYZE",
            "--mov pos.nii --fsl fsl.mat --reg o.dat --s s1",
        ),
        (
            "FSLOUTPUTTYPE=NIFTI",
            "--mov pos.nii --fsl fsl.mat --reg o.dat --s s1 --targ ax.mgh",
        ),
        (
            "FSLDIR=!",
            "--fsl-targ --mov mov.mgh --regheader --reg o.dat",
        ),
        (
            "FSLDIR=@DIR@/nowhere",
            "--fsl-targ-lr --mov mov.mgh --regheader --reg o.dat",
        ),
        ("FSLDIR=@DIR@/nowhere", "--feat feat"),
        ("FSLDIR=@DIR@/nowhere", "--feat feat --s s1"),
        (
            "FS_TMPDIR=@DIR@/nowhere",
            "--check-reg --mov mov.mgh --regheader --s s1",
        ),
        ("USER=me", "--mov mov.mgh --reg reg.dat --ltaout o.lta"),
    ] {
        if e.starts_with("FS_TMPDIR") {
            continue; // the machine's own temporary folder: another place on every machine
        }
        push(&f, &mut out, &[e], a);
    }
    // long names (FreeSurfer's fixed buffers)
    for n in [999, 1000, 1001, 1100, 2100] {
        let s = "s".repeat(n);
        push(
            &f,
            &mut out,
            &[],
            &format!("--mov mov.mgh --regheader --reg o.dat --targ cor.mgh --s {s}"),
        );
        push(
            &f,
            &mut out,
            &[],
            &format!("--mov mov.mgh --regheader --reg o.dat --s {s}"),
        );
        push(
            &f,
            &mut out,
            &[],
            &format!("--fstal --s s1 --talxfmname {s}"),
        );
        push(&f, &mut out, &[], &format!("--fstal-targ {s} --s s1"));
        push(&f, &mut out, &[], &format!("--gca {s}"));
        push(&f, &mut out, &[], &format!("--fsfeat {s}"));
        if n == 1000 {
            continue; // the buffer full without its end: the memory behind it is read
        }
        let deep = format!(
            "{}cor.mgh",
            "./".repeat((n - 7) / 2) + if n % 2 == 0 { "/" } else { "" }
        );
        push(
            &f,
            &mut out,
            &[],
            &format!("--mov mov.mgh --regheader --reg o.dat --targ {deep}"),
        );
    }
    // names the shell reads (the backup), given as one argument each
    for name in [
        "my reg.dat",
        "a;b.dat",
        "a$b.dat",
        "a'b.dat",
        "a&b.dat",
        "a(b).dat",
        "~x.dat",
        "a=b.dat",
    ] {
        let mut g = f.clone();
        g.push((name.to_owned(), reg("s1", &M, "0.15", "round\n")));
        out.push(line(&[], &g, &[], &["--mov", "mov.mgh", "--reg", name]));
    }
    // a registration's name that is a folder, a backup that exists
    let mut g = f.clone();
    g.push((
        "reg.dat~".to_owned(),
        b"an older one, longer than the new one\n".repeat(20),
    ));
    out.push(line(
        &[],
        &g,
        &[],
        &["--mov", "mov.mgh", "--reg", "reg.dat", "--s", "reg.dat~"],
    ));
    out.push(line(
        &[],
        &f,
        &["dir.dat"],
        &[
            "--mov",
            "mov.mgh",
            "--regheader",
            "--s",
            "s1",
            "--reg",
            "dir.dat",
        ],
    ));
    // every way a registration is given with every output, on every pair of volumes
    for how in [
        "--reg reg.dat",
        "--reg regtk.dat",
        "--reg o.dat --regheader",
        "--reg o.dat --regheader-center",
        "--reg o.dat --identity",
        "--reg o.dat --lta ras.lta",
        "--reg o.dat --lta-inv v2v.lta",
        "--reg o.dat --fsl fsl.mat",
        "--reg o.dat --xfm m.xfm",
        "--reg o.dat --ixfm m.xfm",
        "--reg o.dat --int int.mgh reg.dat",
        "--reg o.dat --vox2vox v2v.txt",
        "--reg o.dat --regheader --mov-orientation LPI --targ-orientation SRA",
    ] {
        for targ in ["cor.mgh", "hires.mgh", "ax.mgh", "pos.nii"] {
            for mov in ["mov.mgh", "pos.nii", "ax.mgh"] {
                for lta in ["--ltaout o.lta", "--ltaout o.lta --ltaout-inv"] {
                    push(
                        &f,
                        &mut out,
                        &[],
                        &format!(
                            "--targ {targ} --mov {mov} {how} --s s1 --fslregout o.mat --freeview o.fv --xfmout o.xfm --det o.det {lta}"
                        ),
                    );
                }
            }
        }
    }
    out
}

// ------------------------------------------------------------------ running a case

pub fn escape(b: &[u8]) -> String {
    b.iter()
        .map(|&c| {
            if (0x20..=0x7e).contains(&c) && c != b'\\' {
                (c as char).to_string()
            } else {
                format!("\\x{c:02x}")
            }
        })
        .collect()
}

/// The names `mkstemp` makes (`tmp.XXXXXX`) masked.
fn mask_temporary(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(i) = rest.find("/tmp.") {
        let end = i + 5;
        let name = rest.as_bytes().get(end..end + 6);
        out.push_str(&rest[..end]);
        if name.is_some_and(|n| n.iter().all(u8::is_ascii_alphanumeric)) {
            out.push_str("<T>");
            rest = &rest[end + 6..];
        } else {
            rest = &rest[end..];
        }
    }
    out + rest
}

fn collect(dir: &Path, prefix: &str, out: &mut Vec<(String, Option<Vec<u8>>)>) {
    let mut names: Vec<_> = std::fs::read_dir(dir)
        .expect("a folder")
        .map(|e| {
            e.expect("an entry")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    names.sort();
    for n in names {
        let p = dir.join(&n);
        let full = format!("{prefix}{n}");
        if p.is_dir() {
            out.push((full.clone(), None));
            collect(&p, &format!("{full}/"), out);
        } else {
            out.push((full, std::fs::read(&p).ok()));
        }
    }
}

/// The program `LARMORX_GOLDEN_PROGRAM` names (a path), e.g. the one the wheel installs: the cases
/// then run it instead of this build's code. Its `--version` must be this crate's.
fn installed() -> Option<&'static Path> {
    static PROGRAM: OnceLock<Option<PathBuf>> = OnceLock::new();
    PROGRAM
        .get_or_init(|| {
            let given = std::env::var_os("LARMORX_GOLDEN_PROGRAM").filter(|v| !v.is_empty())?;
            let path = std::path::absolute(Path::new(&given)).expect("a path");
            let out = Command::new(&path)
                .arg("--version")
                .output()
                .unwrap_or_else(|e| panic!("LARMORX_GOLDEN_PROGRAM={}: {e}", path.display()));
            let said = String::from_utf8_lossy(&out.stdout).trim_end().to_owned();
            let own = format!(
                "larmorx-nc-tkregister2 {}",
                env!("LARMORX_NC_TKREGISTER2_PEP440_VERSION")
            );
            assert_eq!(said, own, "LARMORX_GOLDEN_PROGRAM={}", path.display());
            eprintln!(
                "golden: running {} ({said}), not cargo's build",
                path.display()
            );
            Some(path)
        })
        .as_deref()
}

/// One run of an installed program: the case's environment alone (with what Windows needs to start
/// a process), its streams (larmorx's notices left out, as [`run_with`] leaves them to its caller)
/// and its exit status.
fn run_program(
    program: &Path,
    args: &[String],
    mode: UpstreamDefects,
    environment: &Environment,
    dir: &Path,
    out: &mut Vec<u8>,
    err: &mut Vec<u8>,
) -> u8 {
    let mut command = Command::new(program);
    command
        .args([
            "--upstream-defects",
            mode.name(),
            "freesurfer",
            "tkregister2_cmdl",
        ])
        .args(args)
        .current_dir(dir)
        .env_clear()
        .envs(environment.iter())
        .stdin(Stdio::null());
    for name in ["SystemRoot", "SystemDrive"] {
        if let Some(v) = std::env::var_os(name) {
            command.env(name, v);
        }
    }
    let r = command.output().expect("the installed program runs");
    out.extend(r.stdout);
    for line in r.stderr.split_inclusive(|&b| b == b'\n') {
        if !line.starts_with(b"larmorx: ") {
            err.extend(line);
        }
    }
    u8::try_from(r.status.code().expect("an exit status")).unwrap_or(1)
}

/// The port's line for a case line and the defects it noted (`dir`: an empty folder).
pub fn run_line_in(line: &str, mode: UpstreamDefects, dir: &Path) -> (String, Vec<&'static str>) {
    let t: Vec<&str> = line.split(' ').collect();
    assert_eq!(t[0], "tkreg");
    let d = dir.to_string_lossy().into_owned();
    let text = |h: &str| {
        String::from_utf8(unhex(h))
            .expect("text")
            .replace("@DIR@", &d)
    };
    let env = text(t[1]);
    let pairs = env.split(';').filter_map(|a| a.split_once('='));
    let mut environment = Environment::from_pairs(pairs.map(|(k, v)| (k.to_owned(), v.to_owned())));
    for (k, v) in [
        ("TZ", "UTC0"),
        (
            "FREESURFER_REPLACEMENT_FOR_CREATION_TIME_STRING",
            "Thu Jan  1 00:00:00 1970",
        ),
    ] {
        environment.set(k, v);
    }
    if environment.get("USER").is_none() {
        environment.set("USER", "larmorx");
    }
    let n: usize = t[2].parse().expect("a count");
    let mut i = 3;
    let mut inputs = Vec::new();
    for _ in 0..n {
        let name = text(t[i]);
        let p = dir.join(&name);
        std::fs::create_dir_all(p.parent().expect("a folder")).expect("a folder");
        let b = unhex(t[i + 1]);
        std::fs::write(&p, &b).expect("a case file");
        inputs.push((name, b));
        i += 2;
    }
    let ndirs: usize = t[i].parse().expect("a count");
    for h in &t[i + 1..i + 1 + ndirs] {
        std::fs::create_dir_all(dir.join(text(h))).expect("a folder");
    }
    i += 1 + ndirs;
    let nargs: usize = t[i].parse().expect("a count");
    let args: Vec<String> = t[i + 1..i + 1 + nargs].iter().map(|h| text(h)).collect();
    let mut g = Globals::new(mode);
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let status = match installed() {
        Some(program) => run_program(program, &args, mode, &environment, dir, &mut out, &mut err),
        None => run_with(
            &mut g,
            "tkregister2_cmdl",
            &args,
            &environment,
            Some(dir),
            false,
            &mut out,
            &mut err,
        ),
    };
    let mask = |b: &[u8]| mask_temporary(&escape(b).replace(&escape(d.as_bytes()), "<DIR>"));
    let mut files = Vec::new();
    collect(dir, "", &mut files);
    let files: Vec<String> = files
        .iter()
        .filter_map(|(n, b)| {
            let b = b.as_ref()?;
            let same = inputs.iter().any(|(m, c)| m == n && c == b);
            (!same).then(|| format!("F {} {}", mask_temporary(&format!("/{n}")), mask(b)))
        })
        .collect();
    let end = match status {
        134 => "CRASH 6".to_owned(),
        139 => "CRASH 11".to_owned(),
        s => format!("EXIT {s}"),
    };
    let text = format!(
        "{end} | {} | {} | {}",
        mask(&out),
        mask(&err),
        files.join(" ")
    );
    let ids = g.notices.as_slice().iter().map(|n| n.defect.id).collect();
    (text, ids)
}

/// [`run_line_in`] in a fresh temporary folder.
pub fn run_line(line: &str, mode: UpstreamDefects) -> (String, Vec<&'static str>) {
    let dir = tempfile::tempdir().expect("a temporary folder");
    run_line_in(line, mode, dir.path())
}
