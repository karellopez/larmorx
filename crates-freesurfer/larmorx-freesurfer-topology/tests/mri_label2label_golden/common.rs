// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The inputs and cases of `mri_label2label`'s golden test (shared with the example
//! `fs_label2label_golden`, which `validation/probes/fs-label2label/prog.py --golden` runs for the
//! official program's value). A subjects folder `sd` of two subjects tessellated from 32^3
//! volumes (`src`: a ball of radius 10; `trg`: a ball of radius 9, off centre), each surface its
//! own registration surface; labels on `src`, Talairach transforms, a registration, an LTA and a
//! segmentation for `--label-cortex`. Plain arithmetic only.

#![allow(dead_code)]

use std::path::Path;

use larmorx_core::defects::UpstreamDefects;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::run::{Environment, Settings};
use larmorx_freesurfer_io::mriio::mri_write;
use larmorx_freesurfer_io::streams::Io;
use larmorx_freesurfer_mri::ctab::{ColorTable, ColorTableEntry};
use larmorx_freesurfer_mri::mri::{
    MRI_FLOAT, MRI_INT, MRI_UCHAR, Mri, mri_alloc, mri_alloc_sequence,
};
use larmorx_freesurfer_mri::voxel::mri_set_vox_val;
use larmorx_freesurfer_surf::aaa::SurfGlobals;
use larmorx_freesurfer_surf::annot::write_annotation;
use larmorx_freesurfer_surf::readwrite;
use sha2::{Digest, Sha256};

pub const N: i32 = 32;

/// The cases: each a command line (no blanks inside an argument) and the files it writes.
pub fn cases() -> Vec<(Vec<String>, Vec<String>)> {
    let map =
        "--srcsubject src --srclabel sd/src/label/lh.a.label --trgsubject trg --regmethod surface";
    let pmap = "--srcsubject src --trgsubject trg --srclabel";
    let c: Vec<(String, Vec<&str>)> = vec![
        // a label name without a folder goes to the target subject's label folder (LabelWrite)
        (format!("{map} --trglabel o1.label --hemi lh"), vec!["sd/trg/label/o1.label"]),
        (format!("{map} --trglabel o2.label --hemi lh --norevmap"), vec!["o2.label"]),
        (format!("{map} --trglabel o3.label --hemi lh --nohash"), vec!["o3.label"]),
        (format!("{map} --trglabel o4.label --hemi lh --projabs 0.5"), vec!["o4.label"]),
        (format!("{map} --trglabel o5.label --hemi lh --projfrac 0.5"), vec!["o5.label"]),
        (format!("{map} --trglabel o6.label --hemi lh --src-invert"), vec!["o6.label"]),
        (format!("{map} --trglabel o7.label --hemi lh --trg-invert"), vec!["o7.label"]),
        (format!("{map} --trglabel o8.label --hemi lh --dilate 1 --erode 2"), vec!["o8.label"]),
        (format!("{map} --trglabel o9.label --hemi lh --ring 1"), vec!["o9.label"]),
        (format!("{map} --trglabel o10.label --hemi lh --open 1 --close 1"), vec!["o10.label"]),
        (
            format!("{map} --trglabel o11.label --hemi lh --outmask m11.mgh"),
            vec!["o11.label", "m11.mgh"],
        ),
        (
            format!("{map} --trglabel o12.label --hemi lh --outstat m12.mgh --scanner"),
            vec!["o12.label", "m12.mgh"],
        ),
        (
            format!("{map} --trglabel o13.label --srchemi lh --trghemi rh"),
            vec!["o13.label"],
        ),
        (
            format!(
                "{map} --trglabel o14.label --hemi lh --srcsurfreg-file sd/src/surf/lh.sphere.reg --trgsurfreg-file sd/trg/surf/lh.sphere.reg --trgsurf sphere.reg --hashres 8"
            ),
            vec!["o14.label"],
        ),
        (
            "--srcsubject src --srclabel sd/src/label/lh.u.label --trgsubject trg --trglabel o15.label --hemi lh --regmethod surf".to_owned(),
            vec!["o15.label"],
        ),
        (
            "--s src --srclabel sd/src/label/vol.label --trglabel o16.label --hemi lh --paint 3 white --dminmin d16.mgh".to_owned(),
            vec!["o16.label", "d16.mgh"],
        ),
        (
            "--s src --srclabel sd/src/label/vol.label --trglabel o17.label --hemi lh --paint 30 white --debug".to_owned(),
            vec!["o17.label"],
        ),
        (
            "--srcsubject src --srclabel sd/src/label/vol.label --trgsubject trg --trglabel o18.label --regmethod volume".to_owned(),
            vec!["o18.label"],
        ),
        (
            "--srcsubject src --srclabel sd/src/label/vol.label --trgsubject trg --trglabel o19.label --reg reg.dat --xfm-invert".to_owned(),
            vec!["o19.label"],
        ),
        (
            "--srcsubject src --srclabel sd/src/label/vol.label --trgsubject trg --trglabel o20.label --regmethod vol --xfm x.lta".to_owned(),
            vec!["o20.label"],
        ),
        (
            "--label-cortex sd/src/surf/lh.white aseg.mgz 1 c21.label".to_owned(),
            vec!["c21.label"],
        ),
        (
            "--label-cortex sd/src/surf/lh.white aseg.mgz 0 c22.label".to_owned(),
            vec!["c22.label"],
        ),
        (
            "--surf-label2mask sd/src/label/lh.a.label sd/src/surf/lh.white m23.mgh".to_owned(),
            vec!["m23.mgh"],
        ),
        (
            format!("{map} --trglabel o24.label --hemi lh --sample sd/src/surf/lh.white"),
            vec!["o24.label"],
        ),
        (
            "--srcsubject src --srclabel sd/src/label/scan.label --trgsubject trg --trglabel o25.label --regmethod volume --to-tkr sd/src/mri/orig.mgz".to_owned(),
            vec!["o25.label"],
        ),
        (
            "--srcsubject src --srclabel sd/src/label/vol.label --trgsubject trg --trglabel o26.label --regmethod volume --to-scanner sd/src/mri/orig.mgz".to_owned(),
            vec!["o26.label"],
        ),
        (
            "--srcsubject src --srclabel sd/src/label/lh.far.label --trgsubject trg --trglabel o27.label --hemi lh --regmethod surface".to_owned(),
            vec!["o27.label"],
        ),
        (format!("{map} --trglabel o.label --hemi lh --sample nosuch.surf"), vec!["o.label"]),
        (String::new(), vec![]),
        ("--help".to_owned(), vec![]),
        ("--version".to_owned(), vec![]),
        ("--bogus".to_owned(), vec![]),
        ("-x".to_owned(), vec![]),
        (format!("{map} --trglabel o.label"), vec![]),
        ("--srcsubject src --srclabel a --trgsubject trg --trglabel b --regmethod bogus".to_owned(), vec![]),
        (format!("{map} --trglabel o.label --hemi lh --srcmasksign up"), vec![]),
        (format!("{map} --trglabel o.label --hemi lh --paint 3"), vec![]),
        ("--srcsubject src --srclabel missing.label --trgsubject trg --trglabel o.label --hemi lh --regmethod surface".to_owned(), vec![]),
        ("--srcsubject src --srclabel sd/src/label/lh.a.label --trgsubject nobody --trglabel o.label --hemi lh --regmethod surface".to_owned(), vec![]),
        ("--srcsubject src --srclabel sd/src/label/lh.a.label --trgsubject trg --trglabel o.label --hemi lh --regmethod volume".to_owned(), vec![]),
        ("--srcsubject ico --srclabel a --trgsubject trg --trglabel b --hemi lh --regmethod surface".to_owned(), vec![]),
        ("--srcsubject src --srclabel a --trgsubject talairach --trglabel b --hemi lh --regmethod surface".to_owned(), vec![]),
        (format!("{map} --trglabel o.label --hemi lh --projabs 1 --projfrac 1"), vec![]),
        (format!("{map} --trglabel o.label --hemi lh --xfm a --reg b"), vec![]),
        ("--surf-label2mask a b".to_owned(), vec![]),
        ("--label-cortex a b c".to_owned(), vec![]),
        ("--direct a".to_owned(), vec![]),
        ("--annot-fill-holes a b".to_owned(), vec![]),
        // relay 67: path files
        (format!("{pmap} sd/src/label/a2.path --trglabel o48.path --hemi lh --regmethod surface --usepathfiles"), vec!["o48.path"]),
        (format!("{pmap} sd/src/label/b1.path --trglabel o49.path --hemi lh --regmethod surface --usepathfiles"), vec!["o49.path"]),
        (format!("{pmap} sd/src/label/b1.path --trglabel o50.path --regmethod volume --usepathfiles"), vec!["o50.path"]),
        (format!("{pmap} sd/src/label/badpt.path --trglabel o.path --hemi lh --regmethod surface --usepathfiles"), vec![]),
        (format!("{pmap} sd/src/label/lh.a.label --trglabel o.path --hemi lh --regmethod surface --usepathfiles"), vec![]),
        (format!("{pmap} sd/src/label/v3.path --trglabel o.path --hemi lh --regmethod surface --usepathfiles"), vec![]),
        (format!("{pmap} sd/src/label/vx.path --trglabel o.path --hemi lh --regmethod surface --usepathfiles"), vec![]),
        (format!("{pmap} sd/src/label/none.path --trglabel o.path --hemi lh --regmethod surface --usepathfiles"), vec![]),
        (format!("{pmap} sd/src/label/blank.path --trglabel o.path --hemi lh --regmethod surface --usepathfiles"), vec![]),
        (format!("{pmap} sd/src/label/empty.path --trglabel o.path --hemi lh --regmethod surface --usepathfiles"), vec![]),
        (format!("{pmap} sd/src/label/nonum.path --trglabel o.path --hemi lh --regmethod surface --usepathfiles"), vec![]),
        (format!("{pmap} sd/src/label/noend.path --trglabel o.path --hemi lh --regmethod surface --usepathfiles"), vec![]),
        (format!("{pmap} sd/src/label/a2.path --trglabel nodir/o.path --hemi lh --regmethod surface --usepathfiles"), vec![]),
        // the source mask
        (format!("{map} --trglabel o62.label --hemi lh --srcmask mask.mgh 0.5 mgh"), vec!["o62.label"]),
        (format!("{map} --trglabel o63.label --hemi lh --srcmask mask.mgh 0.5 mgh --srcmasksign pos --srcmaskframe 1"), vec!["o63.label"]),
        (format!("{map} --trglabel o64.label --hemi lh --srcmask mask.mgh 0.5 mgh --srcmasksign neg"), vec!["o64.label"]),
        (format!("{map} --trglabel o65.label --hemi lh --srcmask mask.mgh 0.5"), vec!["o65.label"]),
        (format!("{map} --trglabel o66.label --hemi lh --srcmask thickness 0.6 curv"), vec!["o66.label"]),
        (format!("{map} --trglabel o67.label --hemi lh --srcmask mask.w 0.5 paint"), vec!["o67.label"]),
        (format!("{map} --trglabel o68.label --hemi lh --srcmask nosuch.w 0.5 w"), vec!["o68.label"]),
        (format!("{map} --trglabel o.label --hemi lh --srcmask mask.mgh 0.5 mgh --srcmaskframe 5"), vec![]),
        (format!("{map} --trglabel o.label --hemi lh --srcmask small.mgh 0.5 mgh"), vec![]),
        (format!("{map} --trglabel o.label --hemi lh --srcmask mask.mgh 99 mgh"), vec![]),
        (format!("{map} --trglabel o.label --hemi lh --srcmask mask.mgh 0.5 bogus"), vec![]),
        (format!("{map} --trglabel o73.label --hemi lh --srcmask mask2.mgh 0.5 mgh"), vec!["o73.label"]),
        (format!("{pmap} sd/src/label/zero.label --trglabel o.label --hemi lh --regmethod surface --srcmask mask.mgh 0.5 mgh"), vec![]),
        (format!("{pmap} sd/src/label/lh.far.label --trglabel o.label --hemi lh --regmethod surface --srcmask mask.mgh 0.5 mgh"), vec![]),
        ("--surf-label2mask sd/src/label/vol.label sd/src/surf/lh.white m76.mgh".to_owned(), vec!["m76.mgh"]),
        // the barycentric fill
        ("--baryfill sd/src/surf/lh.white sd/src/label/lh.a.label 0.1 b77.label".to_owned(), vec!["b77.label"]),
        ("--baryfill sd/src/surf/lh.white sd/src/label/lh.a.label 0.25 b78.label".to_owned(), vec!["b78.label"]),
        ("--baryfill sd/src/surf/lh.white sd/src/label/lh.a.label x b79.label".to_owned(), vec!["b79.label"]),
        ("--baryfill sd/src/surf/lh.white sd/src/label/lh.a.label 0 b80.label".to_owned(), vec!["b80.label"]),
        ("--baryfill sd/src/surf/lh.white sd/src/label/lh.far.label 0.1 b.label".to_owned(), vec![]),
        ("--baryfill sd/src/surf/lh.white sd/src/label/vol.label 0.1 b82.label".to_owned(), vec!["b82.label"]),
        ("--baryfill nosuch.surf sd/src/label/lh.a.label 0.1 b.label".to_owned(), vec![]),
        ("--baryfill sd/src/surf/lh.white missing.label 0.1 b.label".to_owned(), vec![]),
        // --direct annotations
        (format!("{map} --trglabel o.label --hemi lh --direct sd/src/label/lh.g.annot ./o85.annot"), vec!["o85.annot"]),
        (format!("{map} --trglabel o.label --hemi lh --direct sd/src/label/nosuch.annot ./o.annot"), vec![]),
        (format!("{map} --trglabel o.label --srchemi lh --trghemi rh --direct sd/src/label/lh.g.annot ./o87.annot"), vec!["o87.annot"]),
        // --annot-fill-holes
        ("--annot-fill-holes sd/src/surf/lh.white annot.mgz f88.mgz".to_owned(), vec!["f88.mgz"]),
        ("--annot-fill-holes nosuch.surf annot.mgz f.mgz".to_owned(), vec![]),
        // the icosahedron (FREESURFER_HOME=fshome: an octahedron as order 0)
        // (the octahedron's vertices are too far apart for the hash tables: --nohash maps, the
        // tables' message otherwise)
        ("--srcsubject ico --srcicoorder 0 --srclabel ico.label --trgsubject trg --trglabel o90.label --hemi lh --regmethod surface --nohash".to_owned(), vec!["o90.label"]),
        ("--srcsubject src --srclabel sd/src/label/lh.a.label --trgsubject ico --trgicoorder 0 --trglabel o91.label --hemi lh --regmethod surface --nohash".to_owned(), vec!["o91.label"]),
        ("--srcsubject src --srclabel sd/src/label/lh.a.label --trgsubject ico --trgicoorder 0 --trglabel o.label --hemi lh --regmethod surface".to_owned(), vec![]),
        ("--srcsubject src --srclabel sd/src/label/lh.a.label --trgsubject ico --trgicoorder 3 --trglabel o.label --hemi lh --regmethod surface".to_owned(), vec![]),
    ];
    // the other labels written are named `./<name>` (written where the program runs)
    c.into_iter()
        .map(|(a, o)| {
            let outs: Vec<String> = o
                .iter()
                .map(|n| {
                    if n.ends_with(".label") && !n.contains('/') {
                        format!("./{n}")
                    } else {
                        (*n).to_owned()
                    }
                })
                .collect();
            let args = a
                .split_whitespace()
                .map(|t| {
                    if outs.iter().any(|x| x.strip_prefix("./") == Some(t)) {
                        format!("./{t}")
                    } else {
                        t.to_owned()
                    }
                })
                .collect();
            (args, outs)
        })
        .collect()
}

pub fn io() -> (std::io::Sink, std::io::Sink) {
    (std::io::sink(), std::io::sink())
}

/// A 32^3 volume of the geometry of the other golden tests (a scanner centre off the origin), its
/// voxels from `f`.
pub fn volume(g: &mut Globals, mtype: i32, f: &dyn Fn(i32, i32, i32) -> i32) -> Mri {
    let (mut o, mut e) = io();
    let mut m = mri_alloc(g, &mut o, &mut e, N, N, N, mtype).expect("a volume");
    m.vg.xsize = 1.0;
    m.vg.ysize = 1.0;
    m.vg.zsize = 1.0;
    [m.vg.x_r, m.vg.x_a, m.vg.x_s] = [-1.0, 0.0, 0.0];
    [m.vg.y_r, m.vg.y_a, m.vg.y_s] = [0.0, 0.0, -1.0];
    [m.vg.z_r, m.vg.z_a, m.vg.z_s] = [0.0, 1.0, 0.0];
    [m.vg.c_r, m.vg.c_a, m.vg.c_s] = [3.0, -5.0, 7.0];
    let size = if mtype == MRI_INT { 4 } else { 1 };
    let c = m.chunk.as_mut().expect("voxels");
    for z in 0..N {
        for y in 0..N {
            for x in 0..N {
                let o = ((z * N + y) * N + x) as usize * size;
                let v = f(x, y, z);
                if size == 4 {
                    c[o..o + 4].copy_from_slice(&v.to_le_bytes());
                } else {
                    c[o] = v as u8;
                }
            }
        }
    }
    m
}

/// Twice the distance's square from the voxel's centre to `(cx, cy, cz)` in half voxels: `(2 dx +
/// 1)^2 + ...`.
pub fn d2(x: i32, y: i32, z: i32, c: (i32, i32, i32)) -> i32 {
    let (dx, dy, dz) = (2 * (x - c.0) + 1, 2 * (y - c.1) + 1, 2 * (z - c.2) + 1);
    dx * dx + dy * dy + dz * dz
}

pub fn write_mri(g: &mut Globals, m: &mut Mri, p: &Path) {
    let (mut o, mut e) = io();
    let env = Environment::default();
    let s = p.to_str().expect("a UTF-8 name");
    mri_write(g, &mut o, &mut e, &env, None, m, s, None, -1).expect("written");
}

pub fn tessellate(dir: &Path, args: &[&str]) {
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

/// A surface's vertex positions (the current ones, as read).
pub fn positions(g: &mut Globals, p: &Path) -> Vec<[f32; 3]> {
    let env = Environment::from_pairs([("OMP_NUM_THREADS", "1")]);
    let (mut o, mut e) = io();
    let mut sg = SurfGlobals::default();
    let mut io = Io {
        out: &mut o,
        err: &mut e,
        env: &env,
    };
    let s = readwrite::read(g, &mut sg, &mut io, None, p.to_str().expect("UTF-8"), true)
        .expect("no fatal error")
        .expect("a surface");
    (0..s.nvertices as usize)
        .map(|v| {
            let q = s.vertex(v);
            [q.x, q.y, q.z]
        })
        .collect()
}

/// A label file: `(vno, x, y, z, stat)` points (`%.3f`, `%.10f`), the coordinates' kind in its
/// header.
fn label(space: &str, pts: &[(i32, [f32; 3], f32)]) -> Vec<u8> {
    let mut s = format!(
        "#!ascii label  , from subject golden vox2ras={space}\n{}\n",
        pts.len()
    );
    for (v, p, st) in pts {
        s.push_str(&format!(
            "{v}  {:.3}  {:.3}  {:.3} {:.10}\n",
            p[0], p[1], p[2], st
        ));
    }
    s.into_bytes()
}

/// A curvature file of `n` values.
pub fn curv(n: usize, faces: i32, f: &dyn Fn(usize) -> f32) -> Vec<u8> {
    let mut b = vec![0xff, 0xff, 0xff];
    for v in [n as i32, faces, 1] {
        b.extend_from_slice(&v.to_be_bytes());
    }
    for k in 0..n {
        b.extend_from_slice(&f(k).to_bits().to_be_bytes());
    }
    b
}

const XFM_SRC: &str = "MNI Transform File\n% golden\n\nTransform_Type = Linear;\nLinear_Transform =\n 1.05 0.02 0 2\n -0.01 0.98 0.03 -3\n 0 0.01 1.1 1.5;\n";
const XFM_TRG: &str = "MNI Transform File\n% golden\n\nTransform_Type = Linear;\nLinear_Transform =\n 0.95 0 0.01 -1\n 0 1.02 0 2.5\n 0.02 0 0.97 0;\n";
const REG: &str = "trg\n1.000000\n1.000000\n0.150000\n0.99 0.01 0 1.5\n0 1 0.02 -2\n0 0 1.01 0.5\n0 0 0 1\nround\n";
const LTA: &str = "type      = 1 # LINEAR_RAS_TO_RAS\nnxforms   = 1\nmean      = 0.0000 0.0000 0.0000\nsigma     = 1.0000\n1 4 4\n1.0 0.0 0.0 1.25\n0.0 0.9 0.1 -2.0\n0.0 0.0 1.1 0.5\n0.0 0.0 0.0 1.0\n";

/// Writes the inputs into `dir`.
pub fn write_inputs(dir: &Path) {
    let mut g = Globals::new(UpstreamDefects::Reproduce);
    for s in ["src", "trg"] {
        for f in ["surf", "label", "mri/transforms"] {
            std::fs::create_dir_all(dir.join("sd").join(s).join(f)).expect("a folder");
        }
    }
    let src = |x, y, z| {
        if d2(x, y, z, (16, 16, 16)) < 400 {
            255
        } else {
            0
        }
    };
    let trg = |x, y, z| {
        if d2(x, y, z, (15, 17, 16)) < 324 {
            255
        } else {
            0
        }
    };
    let mut v = volume(&mut g, MRI_UCHAR, &src);
    write_mri(&mut g, &mut v, &dir.join("src.mgz"));
    let mut v = volume(&mut g, MRI_UCHAR, &trg);
    write_mri(&mut g, &mut v, &dir.join("trg.mgz"));
    tessellate(dir, &["src.mgz", "255", "sd/src/surf/lh.white"]);
    tessellate(dir, &["trg.mgz", "255", "sd/trg/surf/lh.white"]);
    let cp = |a: &str, b: &str| {
        std::fs::copy(dir.join(a), dir.join(b)).expect("a copy");
    };
    cp("sd/src/surf/lh.white", "sd/src/surf/lh.sphere.reg");
    cp("sd/trg/surf/lh.white", "sd/trg/surf/lh.sphere.reg");
    cp("sd/trg/surf/lh.white", "sd/trg/surf/rh.white");
    cp("sd/trg/surf/lh.white", "sd/src/surf/rh.lh.sphere.reg");
    for s in ["src", "trg"] {
        let mut o = volume(&mut g, MRI_UCHAR, &|_, _, _| 0);
        write_mri(&mut g, &mut o, &dir.join("sd").join(s).join("mri/orig.mgz"));
    }
    let w = |name: &str, b: &[u8]| std::fs::write(dir.join(name), b).expect("written");
    w("sd/src/mri/transforms/talairach.xfm", XFM_SRC.as_bytes());
    w("sd/trg/mri/transforms/talairach.xfm", XFM_TRG.as_bytes());
    w("reg.dat", REG.as_bytes());
    w("x.lta", LTA.as_bytes());

    let ps = positions(&mut g, &dir.join("sd/src/surf/lh.white"));
    let n = ps.len();
    w(
        "sd/src/surf/lh.thickness",
        &curv(n, 0, &|k| (k % 7) as f32 * 0.25),
    );
    let st = |k: usize| (k % 5) as f32 * 0.125;
    let a: Vec<_> = (0..n)
        .filter(|k| k % 4 == 0 && ps[*k][2] > 0.0)
        .map(|k| (k as i32, ps[k], st(k)))
        .collect();
    w("sd/src/label/lh.a.label", &label("TkReg", &a));
    // unassigned points (vertex -1) near vertices, one at the vertex count (FS-1453)
    let u: Vec<_> = (0..n)
        .filter(|k| k % 9 == 0 && ps[*k][1] > 0.0)
        .map(|k| {
            let p = ps[k];
            (-1, [p[0] + 0.25, p[1] - 0.125, p[2]], st(k))
        })
        .chain(std::iter::once((n as i32, ps[1], 0.5)))
        .collect();
    w("sd/src/label/lh.u.label", &label("TkReg", &u));
    // a volume label: points near and far from the surface
    let vol: Vec<_> = (0..12)
        .map(|k| {
            let p = ps[k * (n / 12)];
            let f = if k % 3 == 0 { 2.0 } else { 1.0 };
            (
                k as i32 - 1,
                [p[0] * f, p[1] * f + 0.5, p[2] * f],
                k as f32 * 0.25,
            )
        })
        .collect();
    w("sd/src/label/vol.label", &label("TkReg", &vol));
    w("sd/src/label/scan.label", &label("scanner", &vol));
    w(
        "sd/src/label/lh.far.label",
        &label("TkReg", &[(0, ps[0], 1.0), (n as i32 + 3, ps[0], 1.0)]),
    );
    // the segmentation for --label-cortex: white matter inside radius 8, cortex to 12, a lateral
    // ventricle at the centre, putamen and thalamus blobs, a lesion
    let aseg = |x, y, z| {
        let r = d2(x, y, z, (16, 16, 16));
        if r < 16 {
            4
        } else if d2(x, y, z, (22, 16, 22)) < 36 {
            12
        } else if d2(x, y, z, (10, 20, 16)) < 25 {
            10
        } else if d2(x, y, z, (16, 26, 12)) < 12 {
            25
        } else if r < 256 {
            2
        } else if r < 576 {
            3
        } else {
            0
        }
    };
    let mut m = volume(&mut g, MRI_INT, &aseg);
    write_mri(&mut g, &mut m, &dir.join("aseg.mgz"));
    relay67_inputs(&mut g, dir, &ps);
}

/// A path file: `#` lines, then the text.
fn path_text(points: &[(f32, f32, f32, i32)], version: i32, paths: usize) -> String {
    let mut s = format!("# Path file\nVERSION {version}\n");
    for k in 0..paths {
        s.push_str(&format!("BEGINPATH\nNUMPOINTS {}\n", points.len() - k));
        for p in &points[k..] {
            if version == 1 {
                s.push_str(&format!("{:.4} {:.4} {:.4}\n", p.0, p.1, p.2));
            } else {
                s.push_str(&format!("{:.4} {:.4} {:.4} {}\n", p.0, p.1, p.2, p.3));
            }
        }
        s.push_str("ENDPATH\n");
    }
    s
}

/// A float volume of one voxel per vertex (`width` x `height` = `n`), `frames` frames, each voxel
/// `f(vertex, frame)`.
fn per_vertex(
    g: &mut Globals,
    width: i32,
    height: i32,
    frames: i32,
    f: &dyn Fn(i32, i32) -> f32,
) -> Mri {
    let (mut o, mut e) = io();
    let mut m = mri_alloc_sequence(g, &mut o, &mut e, width, height, 1, MRI_FLOAT, frames)
        .expect("a volume");
    for fr in 0..frames {
        for r in 0..height {
            for c in 0..width {
                let v = f(r * width + c, fr);
                mri_set_vox_val(g, &mut e, &mut m, c, r, 0, fr, v, 0).expect("set");
            }
        }
    }
    m
}

/// The inputs of relay 67's cases: path files, masks (a volume, a w file, a curvature), a label of
/// vertex 0 only, an annotation and its volume, an octahedron as the icosahedron of order 0.
fn relay67_inputs(g: &mut Globals, dir: &Path, ps: &[[f32; 3]]) {
    let w = |name: &str, b: &[u8]| std::fs::write(dir.join(name), b).expect("written");
    let n = ps.len();
    let pts: Vec<(f32, f32, f32, i32)> = (0..n)
        .filter(|k| k % 4 == 0 && ps[*k][2] > 0.0)
        .map(|k| (ps[k][0], ps[k][1], ps[k][2], k as i32))
        .collect();
    let few: Vec<_> = pts.iter().take(6).copied().collect();
    w("sd/src/label/a2.path", path_text(&pts, 2, 1).as_bytes());
    w("sd/src/label/b1.path", path_text(&few, 1, 2).as_bytes());
    w(
        "sd/src/label/badpt.path",
        b"# Path file\nVERSION 2\nBEGINPATH\nNUMPOINTS 2\n1.0 2.0 3.0 4\n1.0 2.0\nENDPATH\n",
    );
    w("sd/src/label/v3.path", b"# Path file\nVERSION 3\n");
    w("sd/src/label/vx.path", b"# Path file\nVERSION x\n");
    w("sd/src/label/none.path", b"# Path file\nVERSION 2\n");
    w("sd/src/label/blank.path", b"# Path file\n\nVERSION 2\n");
    w("sd/src/label/empty.path", b"");
    w(
        "sd/src/label/nonum.path",
        b"# Path file\nVERSION 2\nBEGINPATH\nENDPATH\n",
    );
    w(
        "sd/src/label/noend.path",
        b"# Path file\nVERSION 2\nBEGINPATH\nNUMPOINTS 1\n1.0 2.0 3.0 4\n5.0 6.0 7.0 8\nENDPATH\n",
    );
    w(
        "sd/src/label/zero.label",
        &label("TkReg", &[(0, ps[0], 1.0), (0, ps[0], 2.0)]),
    );
    // masks: two frames (k % 3 / 2 - 0.25, and its negative); a w file; a volume of two rows
    let mv = |k: i32, f: i32| {
        let v = (k % 3) as f32 * 0.5 - 0.25;
        if f == 0 { v } else { -v + (k % 2) as f32 }
    };
    let mut m = per_vertex(g, n as i32, 1, 2, &mv);
    write_mri(g, &mut m, &dir.join("mask.mgh"));
    let mut m = per_vertex(g, n as i32 - 1, 1, 1, &|k, _| k as f32);
    write_mri(g, &mut m, &dir.join("small.mgh"));
    if n.is_multiple_of(2) {
        let mut m = per_vertex(g, n as i32 / 2, 2, 1, &|k, _| mv(k, 0));
        write_mri(g, &mut m, &dir.join("mask2.mgh"));
    } else {
        let mut m = per_vertex(g, n as i32, 1, 1, &|k, _| mv(k, 0));
        write_mri(g, &mut m, &dir.join("mask2.mgh"));
    }
    let mut wf = vec![0u8, 0];
    let entries: Vec<usize> = (0..n).filter(|k| k % 3 != 1).collect();
    wf.extend_from_slice(&(entries.len() as u32).to_be_bytes()[1..]);
    for k in &entries {
        wf.extend_from_slice(&(*k as u32).to_be_bytes()[1..]);
        wf.extend_from_slice(&mv(*k as i32, 0).to_bits().to_be_bytes());
    }
    w("mask.w", &wf);
    // an annotation: four colours by height, with holes
    let ct =
        |k: usize| -> (i32, i32, i32) { [(20, 30, 40), (100, 0, 0), (0, 100, 0), (0, 0, 100)][k] };
    let seg = |k: usize| -> usize {
        let z = ps[k][2];
        let base = if z > 3.0 {
            1
        } else if z < -3.0 {
            2
        } else {
            3
        };
        if k.is_multiple_of(23) {
            (base % 3) + 1
        } else {
            base
        }
    };
    let mut table = ColorTable {
        fname: b"golden".to_vec(),
        version: 2,
        ..ColorTable::default()
    };
    for k in 0..4 {
        let (r, gg, b) = ct(k);
        table.entries.push(Some(Box::new(ColorTableEntry {
            name: format!("part{k}").into_bytes(),
            ri: r,
            gi: gg,
            bi: b,
            ai: 255,
            rf: r as f32 / 255.0,
            gf: gg as f32 / 255.0,
            bf: b as f32 / 255.0,
            af: 1.0,
            ..ColorTableEntry::default()
        })));
    }
    {
        let env = Environment::from_pairs([("OMP_NUM_THREADS", "1")]);
        let (mut o, mut e) = io();
        let mut sg = SurfGlobals::default();
        let mut sio = Io {
            out: &mut o,
            err: &mut e,
            env: &env,
        };
        let p = dir.join("sd/src/surf/lh.white");
        let mut s = readwrite::read(g, &mut sg, &mut sio, None, p.to_str().expect("UTF-8"), true)
            .expect("no fatal error")
            .expect("a surface");
        for k in 0..n {
            let (r, gg, b) = ct(seg(k));
            s.vertex_mut(k).annotation = r + gg * 256 + b * 65536;
        }
        s.ct = Some(table.clone());
        let a = dir.join("sd/src/label/lh.g.annot");
        let st = write_annotation(
            g,
            &mut sg,
            &mut sio,
            None,
            &mut s,
            a.to_str().expect("UTF-8"),
            true,
        )
        .expect("no fatal error");
        assert_eq!(st, 0, "the annotation written");
    }
    let mut av = {
        let (mut o, mut e) = io();
        let mut m = mri_alloc(g, &mut o, &mut e, n as i32, 1, 1, MRI_INT).expect("a volume");
        for k in 0..n {
            mri_set_vox_val(g, &mut e, &mut m, k as i32, 0, 0, 0, seg(k) as f32, 0).expect("set");
        }
        m.ct = Some(table);
        m
    };
    write_mri(g, &mut av, &dir.join("annot.mgz"));
    // the octahedron as FreeSurfer's order-0 icosahedron file, and a label on it
    std::fs::create_dir_all(dir.join("fshome/lib/bem")).expect("a folder");
    w(
        "fshome/lib/bem/ic0.tri",
        b"6\n1 0.0 0.0 1.0\n2 1.0 0.0 0.0\n3 0.0 1.0 0.0\n4 -1.0 0.0 0.0\n5 0.0 -1.0 0.0\n6 0.0 0.0 -1.0\n8\n1 1 3 2\n2 1 4 3\n3 1 5 4\n4 1 2 5\n5 6 2 3\n6 6 3 4\n7 6 4 5\n8 6 5 2\n",
    );
    w(
        "ico.label",
        &label(
            "TkReg",
            &[
                (0, [0.0, 0.0, 100.0], 1.0),
                (1, [100.0, 0.0, 0.0], 2.0),
                (2, [0.0, 100.0, 0.0], 3.0),
            ],
        ),
    );
}

/// An output's digest (SHA-256 hex; `absent` for a file the run did not write).
pub fn digest(path: &Path) -> String {
    let Ok(b) = std::fs::read(path) else {
        return "absent".to_owned();
    };
    Sha256::digest(&b)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// The streams as the golden hash takes them: `FREESURFER_HOME`'s line masked, larmorx's notices
/// left out.
pub fn mask(out: &str, err: &str) -> String {
    let mut t = String::new();
    for l in out.split_inclusive('\n') {
        if l.starts_with("FREESURFER_HOME ") {
            t.push_str("FREESURFER_HOME <home>\n");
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

/// The port's run of a case in `dir` (the inputs written there): its status and masked streams.
pub fn run_args(
    dir: &Path,
    args: &[String],
    outs: &[String],
    mode: UpstreamDefects,
    threads: usize,
) -> (u8, String) {
    run_args_in(dir, args, outs, mode, threads, true)
}

/// [`run_args`], with `FREESURFER_HOME` set or not.
fn run_args_in(
    dir: &Path,
    args: &[String],
    outs: &[String],
    mode: UpstreamDefects,
    threads: usize,
    home: bool,
) -> (u8, String) {
    for name in outs {
        let _ = std::fs::remove_file(dir.join(name));
    }
    let mut env = Environment::from_pairs([
        ("OMP_NUM_THREADS", "1"),
        ("USER", "golden"),
        ("SUBJECTS_DIR", "sd"),
    ]);
    if home {
        env.set("FREESURFER_HOME", "fshome");
    }
    let settings = Settings {
        threads,
        mode,
        env,
        dir: Some(dir.to_path_buf()),
    };
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let status = larmorx_freesurfer_topology::mri_label2label::main::run(
        args, &settings, &mut out, &mut err,
    );
    let text = mask(
        &String::from_utf8_lossy(&out),
        &String::from_utf8_lossy(&err),
    );
    (status, text)
}

/// The default's runs without `FREESURFER_HOME` (FS-2023): each case that succeeds with it gives the same
/// without it, or ends with the line that names it (an icosahedron is read). How many of each.
pub fn without_installation(dir: &Path) -> (usize, usize) {
    let (mut same, mut needed) = (0, 0);
    for (args, outs) in cases() {
        let run = |home: bool| {
            let (status, text) = run_args_in(dir, &args, &outs, UpstreamDefects::Fix, 1, home);
            let files: Vec<String> = outs.iter().map(|n| digest(&dir.join(n))).collect();
            (status, text, files)
        };
        let with = run(true);
        if with.0 != 0 {
            continue;
        }
        let without = run(false);
        if without.0 != 0 && without.1.contains("FREESURFER_HOME must be defined") {
            needed += 1;
            continue;
        }
        assert_eq!(with, without, "{}", args.join(" "));
        same += 1;
    }
    (same, needed)
}

/// The digest of every case (as `prog.py --golden` hashes the official program's runs).
pub fn cases_digest(dir: &Path, mode: UpstreamDefects, threads: usize) -> String {
    let mut h = Sha256::new();
    for (k, (args, outs)) in cases().iter().enumerate() {
        let (status, text) = run_args(dir, args, outs, mode, threads);
        h.update(format!(
            "case {k} {status}\n{}\n",
            text.trim_end_matches('\n')
        ));
        for name in outs {
            h.update(format!("{name} {}\n", digest(&dir.join(name))));
        }
    }
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}
