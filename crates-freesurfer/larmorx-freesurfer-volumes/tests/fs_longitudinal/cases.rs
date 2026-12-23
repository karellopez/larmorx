// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The fs-longitudinal probe's cases (`validation/probes/fs-longitudinal/`): a seeded generator of
//! command lines of `mri_concatenate_lta`, `mri_map_cpdat`, `mri_fuse_segmentations`,
//! `mri_compile_edits` and `mri_diff` with the files they read, and the port's answer to each,
//! printed as `check.py` prints the official program's (`<status> | <stdout> | <stderr> | <files>`).
//!
//! A case line is `<program> <env> <nfiles> [<name> <hex>]... <ndirs> [<hex>]... <nargs> [<hex>]...`,
//! as the fs-ltaconv probe's (`@DIR@` in a setting of the environment or in an argument is the case's
//! folder). The answer adds the pseudo-notices `CRASH` (a status FreeSurfer's build reaches by a
//! signal) and `MEMORY` (FreeSurfer reads or writes memory it does not own), which `check.py` counts,
//! not compares.
#![allow(dead_code)]

#[path = "../fs_ltaconv/cases.rs"]
mod lta;

use std::path::Path;

use larmorx_core::defects::UpstreamDefects;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::matrix::Matrix;
use larmorx_freesurfer_core::run::{Environment, Settings};
use larmorx_freesurfer_gca::gcam::{Gcam, gcam_alloc};
use larmorx_freesurfer_gca::gcam_write::gcam_write;
use larmorx_freesurfer_mri::mri::{
    MRI_FLOAT, MRI_FLOAT_COMPLEX, MRI_INT, MRI_SHORT, MRI_UCHAR, Mri,
};
use larmorx_freesurfer_mri::voxel::{mri_get_vox_val, mri_set_vox_val};
use larmorx_freesurfer_volumes::PROGRAMS;

use lta::info::{Spec, build, fnv, mask_bytes};
use lta::{CORONAL, IDENT, ROT, collect_all, lta_text, spec, write_as};
pub use lta::{Gen, escape, hex, probe_env, unhex};

pub const CLA: &str = "mri_concatenate_lta";
pub const CPD: &str = "mri_map_cpdat";
pub const FUSE: &str = "mri_fuse_segmentations";
pub const EDITS: &str = "mri_compile_edits";
pub const DIFF: &str = "mri_diff";

type Files = Vec<(String, Vec<u8>)>;

/// `v` at every voxel `pick` says.
fn paint(m: &mut Mri, mut pick: impl FnMut(i32, i32, i32) -> Option<f32>) {
    let mut g = Globals::new(UpstreamDefects::Fix);
    let mut e = Vec::new();
    for z in 0..m.vg.depth {
        for y in 0..m.vg.height {
            for x in 0..m.vg.width {
                if let Some(v) = pick(x, y, z) {
                    mri_set_vox_val(&mut g, &mut e, m, x, y, z, 0, v, 0).expect("a voxel");
                }
            }
        }
    }
}

fn value(m: &Mri, x: i32, y: i32, z: i32) -> f32 {
    let mut g = Globals::new(UpstreamDefects::Fix);
    mri_get_vox_val(&mut g, &mut Vec::new(), m, x, y, z, 0, 0).expect("a voxel")
}

fn put(files: &mut Files, name: &str, m: &mut Mri) {
    let base = name.rsplit('/').next().expect("a name");
    for (n, b) in write_as(m, base) {
        files.push((name.replace(base, &n), b));
    }
}

/// The input space of the fusion and a time point's, a little apart.
fn base_spec(ty: i32) -> Spec {
    spec(ty, [7, 6, 5], [1.0; 3], CORONAL, [1.0, -2.0, 3.0])
}
fn tp_spec(ty: i32) -> Spec {
    spec(ty, [6, 7, 6], [1.0, 1.1, 1.0], IDENT, [-1.0, 0.5, 2.0])
}

/// An `.lta` between two geometries as `mri_robust_register` writes them.
fn lta_between(rows: &str, ty: i32, from: &Spec, to: &Spec) -> Vec<u8> {
    let vg = |name: &str, s: &Spec| {
        let m = s.mdc;
        format!(
            "valid = 1  # volume info valid\nfilename = {name}\nvolume = {} {} {}\nvoxelsize = {:e} {:e} {:e}\n\
             xras   = {:e} {:e} {:e}\nyras   = {:e} {:e} {:e}\nzras   = {:e} {:e} {:e}\ncras   = {:e} {:e} {:e}\n",
            s.dims[0],
            s.dims[1],
            s.dims[2],
            s.size[0],
            s.size[1],
            s.size[2],
            m[0],
            m[1],
            m[2],
            m[3],
            m[4],
            m[5],
            m[6],
            m[7],
            m[8],
            s.c[0],
            s.c[1],
            s.c[2],
        )
    };
    format!(
        "# transform file x.lta\n\ntype      = {ty}\nnxforms   = 1\nmean      = 0.0000 0.0000 0.0000\nsigma     = 10000.0000\n1 4 4\n{rows}src volume info\n{}dst volume info\n{}subject tp\nfscale 0.150000\n",
        vg("tp.mgz", from),
        vg("base.mgz", to),
    )
    .into_bytes()
}

/// A morph over the base's grid: each node a little off its place in the time point's volume.
fn morph(g: &mut Gen, shift: f64, change: impl Fn(&mut Gcam)) -> Vec<u8> {
    let mut fs = Globals::new(UpstreamDefects::Fix);
    let (mut o, mut e) = (Vec::new(), Vec::new());
    let (b, t) = (base_spec(MRI_UCHAR), tp_spec(MRI_UCHAR));
    let mut m = gcam_alloc(&mut fs, &mut e, b.dims[0], b.dims[1], b.dims[2]).expect("a morph");
    let (atlas, image) = (build(g, &b), build(g, &t));
    m.atlas = atlas.vg.clone();
    m.image = image.vg.clone();
    (m.atlas.valid, m.image.valid) = (1, 1);
    m.exp_k = 0.0;
    m.status = 1;
    for x in 0..b.dims[0] {
        for y in 0..b.dims[1] {
            for z in 0..b.dims[2] {
                let wave = g.int(-4, 4) as f64 * 0.125;
                let n = m.node_mut(x, y, z);
                (n.origx, n.origy, n.origz) = (f64::from(x), f64::from(y), f64::from(z));
                n.x = f64::from(x) * 0.8 + shift + wave * 0.5;
                n.y = f64::from(z) + 0.25 - wave * 0.25;
                n.z = f64::from(y) * 0.75 + 0.5;
                (n.xn, n.yn, n.zn) = (x / 2, y / 2, z / 2);
                n.label = [0, 2, 41][((x + y + z) % 3) as usize];
            }
        }
    }
    let mut affine = Matrix::real(4, 4);
    for k in 1..=4 {
        affine.set_relt(k, k, 1.0);
    }
    affine.set_relt(1, 4, 2.5);
    m.m_affine = Some(affine);
    m.det = 1.0;
    change(&mut m);
    let dir = tempfile::tempdir().expect("a temporary folder");
    let env = Environment::default();
    let st = gcam_write(
        &mut fs,
        &mut o,
        &mut e,
        &env,
        Some(dir.path()),
        &mut m,
        "m.m3z",
        0,
    );
    assert_eq!(
        st.expect("a morph written"),
        0,
        "{}",
        String::from_utf8_lossy(&e)
    );
    std::fs::read(dir.path().join("m.m3z")).expect("the morph")
}

/// Every file a case may name.
pub struct Inputs {
    files: Files,
    dirs: Vec<String>,
}

fn transforms(files: &mut Files) {
    let i = lta::base_inputs();
    files.extend(i.files);
    let text = |s: &str| s.as_bytes().to_vec();
    let id = "1 0 0 0\n0 1 0 0\n0 0 1 0\n0 0 0 1\n";
    // the way back between r.lta's two volumes, and what does not fit them
    let back = String::from_utf8(lta_text(1, ROT, 1)).expect("text");
    let (head, vols) = back.split_once("src volume info\n").expect("the source");
    let (src, rest) = vols
        .split_once("dst volume info\n")
        .expect("the destination");
    let (dst, tail) = rest.split_once("subject").expect("the subject");
    let swapped = |head: &str, tail: &str| {
        text(&format!(
            "{head}src volume info\n{dst}dst volume info\n{src}{tail}"
        ))
    };
    files.push(("back.lta".into(), swapped(head, &format!("subject{tail}"))));
    files.push((
        "vback.lta".into(),
        swapped(
            &head.replace("type      = 1", "type      = 0"),
            "fscale 0.200000\n",
        ),
    ));
    files.push(("unk.lta".into(), swapped(head, "subject subject-unknown\n")));
    files.push((
        "sing.lta".into(),
        lta_text(1, "1 2 3 4\n2 4 6 8\n0 0 0 1\n0 0 0 1\n", 1),
    ));
    files.push((
        "vsing.lta".into(),
        lta_text(0, "0 0 0 0\n0 0 0 0\n0 0 0 0\n0 0 0 1\n", 1),
    ));
    files.push(("none.lta".into(), text("type      = 1\nnxforms   = 0\n")));
    files.push(("ident.lta".into(), lta_text(1, id, 1)));
    files.push((
        "gen.xfm".into(),
        text("MNI Transform File\n%Generated by x src s.mgz dst t.mgz\n\nTransform_Type = Linear;\nLinear_Transform =\n 1.05 0.01 -0.02 -1.5\n -0.01 1.1 0.03 2.25\n 0.02 -0.03 0.95 -3.0;\n"),
    ));
    files.push((
        "two.xfm".into(),
        text("MNI Transform File\n% one\n% s.mnc\n\nTransform_Type = Linear;\nLinear_Transform =\n 1.05 0.01 -0.02 -1.5\n -0.01 1.1 0.03 2.25\n 0.02 -0.03 0.95 -3.0;\n"),
    ));
    files.push((
        "short.xfm".into(),
        text("MNI Transform File\n% avi2talxfm\n\nTransform_Type = Linear;\nLinear_Transform =\n 1.05 0.01 -0.02 -1.5\n"),
    ));
}

fn control_points(files: &mut Files) {
    let texts = [
        (
            "c.dat",
            "1.5 2.25 -3\n-10 20.125 30\n0 0 0\ninfo\nnumpoints 3\nuseRealRAS 0\n",
        ),
        (
            "c1.dat",
            "1.5 2.25 -3\n-10 20.125 30\n7 8 9\ninfo\nnumpoints 3\nuseRealRAS 1\nwritten by x on y\n",
        ),
        ("c2.dat", "1 2 3\ninfo\nnumpoints 1\nuseRealRAS 2\n"),
        ("c0.dat", "info\nnumpoints 0\nuseRealRAS 0\n"),
        ("old.dat", "# points\n 1 2 3\n\n4 5\n6 7 8 9\n 1e1 nan 2\n"),
        (
            "p.label",
            "#!ascii label  , from subject  vox2ras=TkReg\n2\n1  1.5  2.5  3.5 0.0\n7  -4  5  6 1\n",
        ),
        (
            "ps.label",
            "#!ascii label  , from subject  vox2ras=scanner\n1\n1  1.5  2.5  3.5 0.0\n",
        ),
        ("list.txt", "one two\nthree\n"),
        ("list1.txt", "one\n"),
        ("list3.txt", "three\n\n one\n"),
        ("listbad.txt", "nosuch\none\nbad\n"),
        ("listnone.txt", " \n\n"),
        (
            "subjects/one/tmp/control.dat",
            "1.5 2.25 -3\n-10 20.125 30\ninfo\nnumpoints 2\nuseRealRAS 0\n",
        ),
        (
            "subjects/three/tmp/control.dat",
            "5 4 3\ninfo\nnumpoints 1\nuseRealRAS 1\n",
        ),
        (
            "subjects/bad/tmp/control.dat",
            "5 4 3\ninfo\nnumpoints 1\nuseRealRAS 0\n",
        ),
    ];
    for (n, t) in texts {
        files.push((n.into(), t.as_bytes().to_vec()));
    }
    let mut g = Gen::new(0x5eed_0002);
    let xfm = lta::info::XFM.to_vec();
    for (s, name) in [
        (
            spec(MRI_UCHAR, [8, 8, 8], [32.0; 3], CORONAL, [0.0; 3]),
            "fsaverage",
        ),
        (
            spec(MRI_UCHAR, [8, 8, 8], [32.0; 3], CORONAL, [2.5, -3.0, 11.0]),
            "one",
        ),
        (
            spec(
                MRI_UCHAR,
                [6, 8, 7],
                [30.0, 31.0, 32.0],
                IDENT,
                [-2.5, 3.0, 1.0],
            ),
            "three",
        ),
        (
            spec(
                MRI_UCHAR,
                [6, 8, 7],
                [30.0, 31.0, 32.0],
                IDENT,
                [-2.5, 3.0, 1.0],
            ),
            "bad",
        ),
    ] {
        let mut m = build(&mut g, &s);
        put(files, &format!("subjects/{name}/mri/orig.mgz"), &mut m);
        if name == "one" || name == "three" {
            files.push((
                format!("subjects/{name}/mri/transforms/talairach.xfm"),
                xfm.clone(),
            ));
        }
    }
}

const LABELS: [f32; 12] = [
    0.0, 2.0, 2.0, 41.0, 41.0, 17.0, 251.0, 252.0, 253.0, 254.0, 255.0, 77.0,
];

fn fusion(files: &mut Files) {
    let mut g = Gen::new(0x5eed_0003);
    let mut add = |name: &str, s: &Spec, labels: Option<&[f32]>| {
        let mut m = build(&mut g, s);
        match labels {
            Some(l) => paint(&mut m, |_, _, _| Some(g.pick(l))),
            // intensities a few units around 100
            None => paint(&mut m, |_, _, _| Some(g.int(92, 108) as f32)),
        }
        put(files, name, &mut m);
    };
    let no_cc = [0.0, 2.0, 2.0, 41.0, 41.0, 17.0, 77.0, 251.0];
    for k in ["1", "2", "3"] {
        add(&format!("fa{k}.mgz"), &base_spec(MRI_UCHAR), Some(&LABELS));
        add(&format!("fc{k}.mgz"), &base_spec(MRI_UCHAR), Some(&no_cc));
        add(&format!("fn{k}.mgz"), &base_spec(MRI_UCHAR), None);
        add(&format!("ta{k}.mgz"), &tp_spec(MRI_UCHAR), Some(&LABELS));
        add(&format!("tc{k}.mgz"), &tp_spec(MRI_UCHAR), Some(&no_cc));
        add(&format!("tn{k}.mgz"), &tp_spec(MRI_UCHAR), None);
    }
    add("fin.mgz", &base_spec(MRI_UCHAR), None);
    add("ffl.mgz", &base_spec(MRI_FLOAT), None);
    // the corpus callosum alone: no white matter to take the side of
    add(
        "fcc.mgz",
        &base_spec(MRI_UCHAR),
        Some(&[251.0, 255.0, 0.0, 0.0, 0.0, 0.0]),
    );
    add(
        "fbig.mgz",
        &base_spec(MRI_INT),
        Some(&[2.0, 41.0, 1002.0, 2035.0, 251.0, 5307.0]),
    );
    add(
        "fhuge.mgz",
        &base_spec(MRI_INT),
        Some(&[2.0, 41.0, 11101.0]),
    );
    add("fneg.mgz", &base_spec(MRI_SHORT), Some(&[2.0, 41.0, -3.0]));
    let mut far = build(&mut Gen::new(3), &base_spec(MRI_UCHAR));
    paint(&mut far, |x, _, _| {
        Some(if x < 2 { 250.0 } else { 100.0 + x as f32 })
    });
    put(files, "ffar.mgz", &mut far);
    let rows = "0.98 -0.17 0.05 0.5\n0.17 0.98 0 -0.25\n-0.05 0.01 1 0.75\n0 0 0 1\n";
    let (b, t) = (base_spec(MRI_UCHAR), tp_spec(MRI_UCHAR));
    files.push(("to.lta".into(), lta_between(rows, 1, &t, &b)));
    files.push(("from.lta".into(), lta_between(rows, 1, &b, &t)));
    files.push((
        "tov.lta".into(),
        lta_between("1 0 0 0.5\n0 0 1 0\n0 1 0 0.25\n0 0 0 1\n", 0, &t, &b),
    ));
    files.push(("other.lta".into(), lta_between(rows, 1, &b, &b)));
    let mut g = Gen::new(0x5eed_0004);
    files.push(("to.m3z".into(), morph(&mut g, 0.5, |_| ())));
}

fn edits(files: &mut Files) {
    let mut g = Gen::new(0x5eed_0005);
    let s = base_spec(MRI_UCHAR);
    let mut subject = |name: &str, some: &[&str], change: bool, dims: Option<[i32; 3]>| {
        for file in some {
            let mut s = s.clone();
            if let (Some(d), true) = (dims, *file == "brainmask.auto") {
                s.dims = [d[0], d[1], d[2], 1];
            }
            let mut m = build(&mut g, &s);
            paint(&mut m, |x, y, z| {
                let k = x + 7 * y + 42 * z;
                let own = 3.0 + ((k * 5) % 40) as f32;
                let edited = change && k % 11 == 3;
                Some(match *file {
                    "brainmask" | "aseg" if edited => 200.0,
                    "brain" | "wm" | "brain.finalsurfs" if edited => {
                        if k % 2 == 0 {
                            1.0
                        } else {
                            255.0
                        }
                    }
                    _ => own,
                })
            });
            put(files, &format!("esubs/{name}/mri/{file}.mgz"), &mut m);
        }
    };
    let all = [
        "brain",
        "wm",
        "brainmask",
        "brainmask.auto",
        "brain.finalsurfs",
        "aseg",
        "aseg.auto",
    ];
    subject("full", &all, true, None);
    subject("clean", &all, false, None);
    subject("wm", &["wm"], true, None);
    subject("noauto", &["brain", "brainmask", "aseg"], true, None);
    subject(
        "masks",
        &["brainmask", "brainmask.auto", "aseg", "aseg.auto"],
        true,
        None,
    );
    subject("dims", &all, true, Some([7, 6, 4]));
}

fn pairs(files: &mut Files) {
    let mut g = Gen::new(0x5eed_0006);
    let d = |ty: i32| spec(ty, [5, 4, 3], [1.0, 1.25, 2.0], CORONAL, [1.0, -2.0, 3.0]);
    let of = |g: &mut Gen, s: &Spec| build(g, s);
    // da.mgz and its variants: the same voxels but where said
    let base = d(MRI_FLOAT);
    let same = |s: &Spec| build(&mut Gen::new(77), s);
    let mut a = same(&base);
    put(files, "da.mgz", &mut a);
    let mut m = same(&base);
    put(files, "da2.mgz", &mut m);
    paint(&mut m, |x, y, z| ((x, y, z) == (2, 1, 1)).then_some(777.5));
    put(files, "dv1.mgz", &mut m);
    let mut m = same(&base);
    paint(&mut m, |x, y, z| {
        ((x + y + z) % 2 == 0).then(|| value(&a, x, y, z) - 0.375 * (1 + x) as f32)
    });
    put(files, "dless.mgz", &mut m);
    let mut m = same(&base);
    paint(&mut m, |x, y, z| Some(-value(&a, x, y, z)));
    put(files, "dneg.mgz", &mut m);
    let mut m = same(&base);
    paint(&mut m, |x, y, _| (x == 1 && y == 2).then_some(0.0));
    put(files, "dzero.mgz", &mut m);
    let mut m = same(&base);
    // (a NaN from its bits: no conversion on the way)
    paint(&mut m, |x, y, z| {
        ((x, y, z) == (1, 3, 0)).then_some(f32::from_bits(0x7fc0_0000))
    });
    put(files, "dnan.mgz", &mut m);
    let mut s = base.clone();
    s.size = [1.0, 1.25, 2.5];
    put(files, "dres.mgz", &mut same(&s));
    let mut s = base.clone();
    (s.te, s.flip) = (3.5, 0.2);
    put(files, "dacq.mgz", &mut same(&s));
    let mut s = base.clone();
    s.c = [1.0, -2.25, 3.0];
    put(files, "dgeo.mgz", &mut same(&s));
    let mut s = base.clone();
    s.mdc = IDENT;
    put(files, "dori.mgz", &mut same(&s));
    put(files, "da.nii", &mut a);
    let mut s = base.clone();
    s.dims = [5, 4, 2, 1];
    put(files, "ddim.mgz", &mut of(&mut g, &s));
    let mut s = d(MRI_UCHAR);
    put(files, "du.mgz", &mut of(&mut g, &s));
    put(files, "du2.mgz", &mut of(&mut g, &s));
    s.seg = true;
    s.ctab = true;
    let mut seg = of(&mut g, &s);
    put(files, "dseg.mgz", &mut seg);
    if let Some(ct) = &mut seg.ct {
        let mut left = 2;
        for e in ct.entries.iter_mut().filter(|e| e.is_some()).take(3) {
            let e2 = e.as_mut().expect("an entry");
            match left {
                2 => e2.ri += 3,
                1 => e2.name.push(b'x'),
                _ => *e = None,
            }
            left -= 1;
        }
    }
    paint(&mut seg, |x, y, z| {
        ((x + 2 * y + z) % 5 == 0).then_some(17.0)
    });
    put(files, "dseg2.mgz", &mut seg);
    if let Some(ct) = &mut seg.ct {
        ct.entries.truncate(20);
    }
    put(files, "dseg3.mgz", &mut seg);
    for (n, ty) in [
        ("d4a.mgz", MRI_SHORT),
        ("d4b.mgz", MRI_SHORT),
        ("d4f.mgz", MRI_FLOAT),
    ] {
        let mut s = d(ty);
        s.dims[3] = 3;
        put(files, n, &mut of(&mut g, &s));
    }
    for (n, seed) in [("dca.mgz", 5u64), ("dcb.mgz", 6)] {
        let mut m = build(&mut Gen::new(seed), &d(MRI_FLOAT_COMPLEX));
        let mut fs = Globals::new(UpstreamDefects::Fix);
        for x in 0..5 {
            let v = (x * 3 + seed as i32 % 2) as f32;
            mri_set_vox_val(&mut fs, &mut Vec::new(), &mut m, x, 1, 1, 0, v, 1).expect("a voxel");
        }
        put(files, n, &mut m);
    }
    for (n, seed, shift) in [
        ("m1.m3z", 9u64, 0.0),
        ("m2.m3z", 9, 0.0),
        ("m3.m3z", 9, 0.125),
    ] {
        files.push((n.into(), morph(&mut Gen::new(seed), shift, |_| ())));
    }
    let nine = || Gen::new(9);
    files.push((
        "m4.m3z".into(),
        morph(&mut nine(), 0.0, |m| m.m_affine = None),
    ));
    files.push((
        "m5.m3z".into(),
        morph(&mut nine(), 0.0, |m| {
            m.spacing = 2;
            m.exp_k = 0.25;
            m.node_mut(1, 1, 1).label = 17;
            m.node_mut(0, 1, 1).xn = 9;
            m.node_mut(2, 1, 1).origy = 4.5;
            let c = &mut m.image;
            c.c_r += 1.0;
            m.m_affine.as_mut().expect("a matrix").set_relt(1, 4, 2.25);
        }),
    ));
    files.push(("mbad.m3z".into(), b"\x1f\x8b\x08\x00not a morph".to_vec()));
}

pub fn base_inputs() -> Inputs {
    let mut files = Vec::new();
    transforms(&mut files);
    control_points(&mut files);
    fusion(&mut files);
    edits(&mut files);
    pairs(&mut files);
    Inputs {
        files,
        dirs: vec!["outdir".into()],
    }
}

/// Whether the argument `a` names the file or folder `f` (itself, or a file in it).
fn names(a: &str, f: &str) -> bool {
    let a = a.trim_end_matches('/');
    !a.is_empty() && (f == a || f.strip_prefix(a).is_some_and(|r| r.starts_with('/')))
}

/// A case line; `with`: more files and folders than the arguments name.
fn line(program: &str, env: &[&str], i: &Inputs, with: &[&str], args: &[String]) -> String {
    let wanted = |f: &str| {
        args.iter()
            .map(String::as_str)
            .chain(with.iter().copied())
            .any(|a| names(a, f))
    };
    let mut t = vec![
        program.to_owned(),
        if env.is_empty() {
            "-".to_owned()
        } else {
            hex(env.join(";").as_bytes())
        },
    ];
    let files: Vec<_> = i.files.iter().filter(|(f, _)| wanted(f)).collect();
    t.push(files.len().to_string());
    for (f, c) in files {
        t.push(f.clone());
        t.push(hex(c));
    }
    let dirs: Vec<_> = i.dirs.iter().filter(|d| wanted(d)).collect();
    t.push(dirs.len().to_string());
    t.extend(dirs.iter().map(|d| hex(d.as_bytes())));
    t.push(args.len().to_string());
    t.extend(args.iter().map(|a| hex(a.as_bytes())));
    t.join(" ")
}

fn s(v: &[&str]) -> Vec<String> {
    v.iter().map(|x| (*x).to_owned()).collect()
}

/// The date the control points' files hold.
const DATE: &str = "FREESURFER_REPLACEMENT_FOR_CREATION_TIME_STRING=NOW";
const SD: &str = "SUBJECTS_DIR=@DIR@/subjects";
const ESD: &str = "SUBJECTS_DIR=@DIR@/esubs";

/// The fixed cases: every option, message and way to end.
fn fixed(i: &Inputs) -> Vec<String> {
    let mut out = Vec::new();
    let long = "n".repeat(1100);
    let mut cla = |args: &[&str]| out.push(line(CLA, &[], i, &["s.mgz", "t.mgz"], &s(args)));
    for a in [
        &[][..],
        &["-help"],
        &["--version"],
        &["-version"],
        &["r.lta"],
        &["r.lta", "back.lta"],
        &["-foo", "r.lta", "back.lta", "o.lta"],
        &["-out_type"],
        &["-tal"],
        &["-tal", "s.mgz"],
        &["-tal", "gone.mgz", "t.mgz", "r.lta", "t.xfm", "o.lta"],
        &["-tal", "s.mgz", "gone.mgz", "r.lta", "t.xfm", "o.lta"],
        &["-subject"],
        &["-rmsdiff"],
        &["-rmsdiff", "70"],
        &["-rmsdiff", "70", "o.dat"],
        &["r.lta", "back.lta", "o.lta"],
        &["r.lta", "back.lta", "o.lta", "more"],
        &["-invert1", "r.lta", "identity.nofile", "o.lta"],
        &[
            "-INVERT1",
            "-Out_Type",
            "1",
            "r.lta",
            "identity.nofile",
            "o.lta",
        ],
        &["-invert1", "nogeom.lta", "identity.nofile", "o.lta"],
        &[
            "-invert1",
            "-out_type",
            "1",
            "nogeom.lta",
            "identity.nofile",
            "o.lta",
        ],
        &["r.lta", "identity.nofile", "o.xfm"],
        &["v.lta", "identity.nofile", "o.xfm"],
        &["tk.lta", "identity.nofile", "o.xfm"],
        &["tk.lta", "identity.nofile", "o.lta"],
        &["tk.lta", "back.lta", "o.lta"],
        &["back.lta", "tk.lta", "o.lta"],
        &["r.dat", "back.lta", "o.lta"],
        &["fsl.mat", "back.lta", "o.lta"],
        &["identity.nofile", "r.lta", "o.lta"],
        &["identity.nofile", "identity.nofile", "o.lta"],
        &[
            "-out_type",
            "1",
            "identity.nofile",
            "identity.nofile",
            "o.lta",
        ],
        &["-out_type", "14", "r.lta", "back.lta", "o.lta"],
        &["-out_type", "9", "r.lta", "back.lta", "o.lta"],
        &["-out_type", "x", "r.lta", "back.lta", "o.lta"],
        &["r.lta", "back.lta", "o.xfm"],
        &["r.lta", "back.lta", "nodir/o.lta"],
        &["r.lta", "back.lta", "nodir/o.xfm"],
        &["r.lta", "identity.nofile", "nodir/o.lta"],
        &["r.lta", "identity.nofile", "nodir/o.xfm"],
        &["r.lta", "back.lta", "outdir"],
        &["gone.lta", "back.lta", "o.lta"],
        &["r.lta", "gone.lta", "o.lta"],
        &["bad.lta", "back.lta", "o.lta"],
        &["r.lta", "bad.lta", "o.lta"],
        &["none.lta", "back.lta", "o.lta"],
        &["r.lta", "none.lta", "o.lta"],
        &["to.m3z", "back.lta", "o.lta"],
        &["r.lta", "to.m3z", "o.lta"],
        &["s.mgz", "back.lta", "o.lta"],
        &["r.lta", "t.xfm", "o.lta"],
        &["r.lta", "gen.xfm", "o.lta"],
        &["r.lta", "two.xfm", "o.lta"],
        &["-tal", "s.mgz", "t.mgz", "r.lta", "t.xfm", "o.lta"],
        &["-tal", "t.mgz", "s.mgz", "r.lta", "t.xfm", "o.xfm"],
        &["-tal", "t.mgz", "obl.mgz", "r.lta", "gen.xfm", "o.lta"],
        &["-tal", "t.mgz", "obl.mgz", "r.lta", "inv.xfm", "o.lta"],
        &["-tal", "t.mgz", "obl.mgz", "r.lta", "bad.xfm", "o.lta"],
        &["-tal", "t.mgz", "obl.mgz", "r.lta", "short.xfm", "o.lta"],
        &["-tal", "t.mgz", "obl.mgz", "r.lta", "gone.xfm", "o.lta"],
        &["-invert2", "r.lta", "gen.xfm", "o.lta"],
        &["gen.xfm", "back.lta", "o.lta"],
        &["t.xfm", "back.lta", "o.lta"],
        &["-invert2", "r.lta", "r.lta", "o.lta"],
        &[
            "-invert1",
            "-invert2",
            "-invertout",
            "r.lta",
            "v.lta",
            "o.lta",
        ],
        &["-invert1", "sing.lta", "identity.nofile", "o.lta"],
        &["-invert2", "r.lta", "sing.lta", "o.lta"],
        &["-invertout", "r.lta", "sing.lta", "o.lta"],
        &["-invert1", "vsing.lta", "back.lta", "o.lta"],
        &["unk.lta", "vback.lta", "o.lta"],
        &["unk.lta", "r.lta", "o.lta"],
        &["vback.lta", "r.lta", "o.lta"],
        &["-subject", "bert", "r.lta", "back.lta", "o.lta"],
        &["-subject", "bert", "r.lta", "identity.nofile", "o.lta"],
        &["-subject", &long, "r.lta", "back.lta", "o.lta"],
        &["-rmsdiff", "70", "o.dat", "r.lta", "r.lta"],
        &["-rmsdiff", "70", "o.dat", "r.lta", "v.lta"],
        &["-rmsdiff", "50.5", "nofile", "r.lta", "ident.lta"],
        &["-rmsdiff", "x", "o.dat", "r.lta", "ident.lta"],
        &["-rmsdiff", "70", "o.dat", "-invert2", "r.lta", "back.lta"],
        &["-rmsdiff", "70", "nodir/o.dat", "r.lta", "v.lta"],
        &["-rmsdiff", "70", "o.dat", "r.lta", "identity.nofile"],
        &["-rmsdiff", "70", "o.dat", "r.lta", "v.lta", "o.lta"],
        &["-rmsdiff", "70", "o.dat", "tk.lta", "r.lta"],
        &["-rmsdiff", "70", "o.dat", "nogeom.lta", "r.lta"],
        &["", "back.lta", "o.lta"],
        &["r.lta", "back.lta", ""],
        &["r.lta", "back.lta", "o.lta", "-invertout"],
    ] {
        cla(a);
    }
    let sd: &[&str] = &[DATE, SD];
    let mut cpd = |env: &[&str], args: &[&str]| {
        let with: &[&str] = if env.contains(&SD) {
            &["subjects", "s.mgz", "t.mgz"]
        } else {
            &["s.mgz", "t.mgz"]
        };
        out.push(line(CPD, env, i, with, &s(args)));
    };
    for a in [
        &[][..],
        &["-in"],
        &["--version"],
        &["-in", "c.dat"],
        &["-out", "o.dat"],
        &["-in", "c.dat", "-out", "o.dat"],
        &["-in", "c.dat", "-out", "o.dat", "-lta", "r.lta"],
        &["--IN", "c.dat", "--Out", "o.dat", "--lta", "v.lta"],
        &["-in", "c1.dat", "-out", "o.dat", "-lta", "r.lta"],
        &["-in", "c1.dat", "-out", "o.dat", "-lta", "v.lta"],
        &["-in", "c2.dat", "-out", "o.dat", "-lta", "r.lta"],
        &["-in", "c0.dat", "-out", "o.dat", "-lta", "r.lta"],
        &["-in", "old.dat", "-out", "o.dat", "-lta", "r.lta"],
        &["-in", "p.label", "-out", "o.dat", "-lta", "r.lta"],
        &["-in", "ps.label", "-out", "o.dat", "-lta", "r.lta"],
        &["-in", "gone.label", "-out", "o.dat", "-lta", "r.lta"],
        &["-in", "gone.dat", "-out", "o.dat", "-lta", "r.lta"],
        &["-in", "c.dat", "-out", "nodir/o.dat", "-lta", "r.lta"],
        &["-in", "c.dat", "-out", "o.dat", "-lta", "gone.lta"],
        &["-in", "c.dat", "-out", "o.dat", "-lta", "bad.lta"],
        &["-in", "c.dat", "-out", "o.dat", "-lta", "nogeom.lta"],
        &["-in", "c.dat", "-out", "o.dat", "-lta", "none.lta"],
        &["-in", "c.dat", "-out", "o.dat", "-lta", "tk.lta"],
        &["-in", "c.dat", "-out", "o.dat", "-lta", "gen.xfm"],
        &["-in", "c.dat", "-out", "o.dat", "-lta", "t.xfm"],
        &["-in", "c.dat", "-out", "o.dat", "-lta", "sing.lta"],
        &["-in", "c.dat", "-out", "o.dat", "-lta", "r.dat"],
        &["-in", "c.dat", "-out", "o.dat", "-lta", "identity.nofile"],
        &["-in", "c.dat", "-out", "o.dat", "-lta"],
        &["-in", "c.dat", "-foo", "o.dat", "-lta", "r.lta"],
        &["--foo", "x"],
        &["-", "x"],
        &["--", "x"],
        &["-in", "c.dat", "more", "-out", "o.dat"],
        &["-in", "c.dat", "-out", "o.dat", "-lta", "r.lta", "more"],
    ] {
        cpd(&[DATE], a);
    }
    for a in [
        &["-in", "c.dat", "-out", "o.dat", "-tomni305", "one"][..],
        &["-in", "c1.dat", "-out", "o.dat", "-tomni305", "three"],
        &["-in", "c.dat", "-out", "o.dat", "-frommni305", "one"],
        &["-in", "c1.dat", "-out", "o.dat", "-frommni305", "three"],
        &[
            "-in",
            "c.dat",
            "-out",
            "o.dat",
            "-tomni305",
            "one",
            "-frommni305",
            "three",
        ],
        &["-in", "c.dat", "-out", "o.dat", "-tomni305", "bad"],
        &["-in", "c.dat", "-out", "o.dat", "-tomni305", "gone"],
        &[
            "-in",
            "c.dat",
            "-out",
            "o.dat",
            "-lta",
            "r.lta",
            "-tomni305",
            "one",
        ],
        &["-slf", "list1.txt", "-out", "o.dat"],
        &["-slf", "list.txt", "-out", "o.dat"],
        &["-slf", "list3.txt", "-out", "o.dat"],
        &["-slf", "listbad.txt", "-out", "o.dat"],
        &["-slf", "listnone.txt", "-out", "o.dat"],
        &["-slf", "gone.txt", "-out", "o.dat"],
        &["-slf", "list1.txt", "-out", "nodir/o.dat"],
        &["-slf", "list1.txt"],
    ] {
        cpd(sd, a);
    }
    cpd(
        &[DATE],
        &["-in", "c.dat", "-out", "o.dat", "-tomni305", "one"],
    );
    cpd(&[DATE], &["-slf", "list1.txt", "-out", "o.dat"]);

    let mut fuse = |args: &[&str]| out.push(line(FUSE, &[], i, &["outdir"], &s(args)));
    let two: &[&str] = &[
        "-a", "fa1.mgz", "fa2.mgz", "-c", "fc1.mgz", "fc2.mgz", "-n", "fn1.mgz", "fn2.mgz",
    ];
    let one: &[&str] = &["-a", "ta1.mgz", "-c", "tc1.mgz", "-n", "tn1.mgz"];
    let tail: &[&str] = &["fin.mgz", "o.mgz"];
    for a in [
        &[][..],
        &["--version"],
        &["-h"],
        &["x"],
        &["-a", "x"],
        &["x", "-a"],
        &["fin.mgz", "o.mgz"],
    ] {
        fuse(a);
    }
    for more in [
        &[][..],
        &["-s", "1.5"],
        &["--sigma", "0"],
        &["-s", "1e-9"],
        &["-s"],
        &["-s", "-3"],
        &["-s", "x"],
        &["-s", "30"],
        &["-d", "1", "2", "3"],
        &["--debug", "1", "2"],
        &["-d"],
        &["-t", "identity.nofile", "identity.nofile"],
        &["-t", "identity.nofile"],
        &["-t"],
        &["-foo"],
        &["foo"],
        &["--norm", "fn3.mgz"],
        &["--nocc", "fc3.mgz"],
        &["--aseg", "fa3.mgz"],
        &["-a", "fa3.mgz", "-c", "fc3.mgz", "-n", "fn3.mgz"],
    ] {
        fuse(&[two, more, tail].concat());
    }
    for t in [
        "to.lta",
        "from.lta",
        "tov.lta",
        "other.lta",
        "to.m3z",
        "gone.lta",
        "gone.m3z",
        "bad.lta",
        "identity.nofile",
        "r.lta",
        "none.lta",
    ] {
        fuse(&[one, &["--trx", t], tail].concat());
    }
    fuse(
        &[
            &[
                "-a", "ta1.mgz", "fa1.mgz", "ta2.mgz", "-c", "tc1.mgz", "fc1.mgz", "tc2.mgz", "-n",
                "tn1.mgz", "fn1.mgz", "tn2.mgz",
            ][..],
            &["-t", "to.lta", "identity.nofile", "to.m3z"],
            tail,
        ]
        .concat(),
    );
    for (a, c, n) in [
        ("fa1.mgz", "fa1.mgz", "fin.mgz"),
        ("fcc.mgz", "fcc.mgz", "fn1.mgz"),
        ("fcc.mgz", "fc1.mgz", "fn1.mgz"),
        ("fbig.mgz", "fbig.mgz", "fn1.mgz"),
        ("fhuge.mgz", "fhuge.mgz", "fn1.mgz"),
        ("fneg.mgz", "fneg.mgz", "fn1.mgz"),
        ("fa1.mgz", "fc1.mgz", "ffar.mgz"),
        ("ta1.mgz", "tc1.mgz", "tn1.mgz"),
        ("gone.mgz", "fc1.mgz", "fn1.mgz"),
        ("fa1.mgz", "gone.mgz", "fn1.mgz"),
        ("fa1.mgz", "fc1.mgz", "gone.mgz"),
    ] {
        fuse(&[&["-a", a, "-c", c, "-n", n][..], tail].concat());
    }
    for (x, o) in [
        ("ffl.mgz", "o.mgz"),
        ("gone.mgz", "o.mgz"),
        ("fin.mgz", "nodir/o.mgz"),
        ("fin.mgz", "o.nii.gz"),
        ("fin.mgz", "outdir/o.mgh"),
        ("fbig.mgz", "o.mgz"),
    ] {
        fuse(&[two, &[x, o][..]].concat());
    }

    let mut ed =
        |env: &[&str], with: &[&str], args: &[&str]| out.push(line(EDITS, env, i, with, &s(args)));
    for a in [
        &[][..],
        &["-u"],
        &["-U"],
        &["-?"],
        &["-foo"],
        &["-h"],
        &["--version"],
        &["full"],
        &["-sdir"],
        &["-sdir", "esubs"],
    ] {
        ed(&[], &[], a);
    }
    for sub in ["full", "clean", "wm", "noauto", "masks", "dims", "gone"] {
        ed(&[ESD], &["esubs"], &[sub]);
        ed(&[ESD], &["esubs"], &[sub, "o.mgz"]);
    }
    ed(&[], &[], &["-sdir", "esubs", "wm", "o.mgz", "more"]);
    ed(&[], &[], &["-SDIR", "esubs", "wm"]);
    ed(&[ESD], &["esubs"], &["full", "nodir/o.mgz"]);
    ed(&[ESD], &["esubs"], &["wm", "o.nii.gz"]);
    ed(&[ESD], &["esubs"], &["full", "-sdir", "x"]);

    let mut diff = |args: &[&str]| out.push(line(DIFF, &[], i, &[], &s(args)));
    for a in [
        &[][..],
        &["--help"],
        &["--version"],
        &["da.mgz", "--version"],
        &["da.mgz"],
        &["--v2", "da.mgz"],
        &["--checkopts", "a", "b"],
        &["a", "b", "--checkopts", "--nocheckopts"],
        &["a", "b", "c"],
        &["a", "b", "-c"],
        &["a", "b", "--c"],
        &["gone.mgz", "da.mgz"],
        &["da.mgz", "gone.mgz"],
        &["da.mgz", "da2.mgz", "--thresh"],
        &["da.mgz", "da2.mgz", "--v1"],
        &["da.mgz", "da2.mgz", "--segdiff", "2"],
        &["da.mgz", "da2.mgz", "--merge-edits", "a"],
        &["da.mgz", "da2.mgz", "--log"],
        &["da.mgz", "da2.mgz", "--count-thresh"],
        &["da.mgz", "da2.mgz", "--res-thresh"],
        &["da.mgz", "da2.mgz", "--geo-thresh"],
        &["da.mgz", "da2.mgz", "--rgb-thresh"],
        &["da.mgz", "da2.mgz", "--diff"],
        &["da.mgz", "da2.mgz", "--avg-diff"],
        &["da.mgz", "da2.mgz", "--diff_label_suspicious"],
        &["--V1", "da.mgz", "--V2", "da2.mgz"],
        &["--debug", "da.mgz", "da2.mgz"],
        &[
            "da.mgz",
            "da2.mgz",
            "--rgb-thresh",
            "1",
            "--notallow-type",
            "--count",
        ],
        &["--merge-edits", "du.mgz", "du2.mgz", "dseg.mgz", "o.mgz"],
        &["--merge-edits", "du.mgz", "du2.mgz", "ddim.mgz", "o.mgz"],
        &["--merge-edits", "gone.mgz", "du2.mgz", "dseg.mgz", "o.mgz"],
        &[
            "--merge-edits",
            "du.mgz",
            "du2.mgz",
            "dseg.mgz",
            "nodir/o.mgz",
        ],
        &["du.mgz", "du2.mgz", "--log", "outdir"],
        &["du.mgz", "du2.mgz", "--log", "nodir/o.txt"],
        &["da.mgz", "da2.mgz", "--log", "s.mgz"],
    ] {
        diff(a);
    }
    for b in [
        "da2.mgz",
        "dv1.mgz",
        "dless.mgz",
        "dneg.mgz",
        "dzero.mgz",
        "dnan.mgz",
        "dres.mgz",
        "dacq.mgz",
        "dgeo.mgz",
        "dori.mgz",
        "da.nii",
        "ddim.mgz",
        "du.mgz",
        "d4f.mgz",
        "m1.m3z",
    ] {
        diff(&["da.mgz", b]);
        diff(&[
            "da.mgz",
            b,
            "--no-exit-on-diff",
            "--log",
            "o.log",
            "--ssd",
            "--rms",
            "--verbose",
        ]);
        diff(&[
            b,
            "da.mgz",
            "--pix-only",
            "--log",
            "o.log",
            "--avg-diff",
            "o.avg",
            "--diff",
            "o.mgz",
        ]);
    }
    for o in [
        &["--no-absdiff"][..],
        &["--diffabs"],
        &["--diffpct"],
        &["--rss"],
        &["--thresh", "0.5"],
        &["--thresh", "1000"],
        &["--thresh", "x"],
        &["--count-thresh", "3"],
        &["--count-thresh", "500"],
        &["--no-absdiff", "--absdiff"],
        &["--diff_label_suspicious", "o2.mgz"],
        &["--rss", "--no-absdiff", "--avg-diff", "o.avg"],
        &["--diffpct", "--avg-diff", "o.avg"],
        &["--avg-diff", "nodir/o.avg"],
        &["--diff", "nodir/o.mgz"],
        &["--diff_label_suspicious", "nodir/o.mgz"],
        &["--notallow-pix"],
        &["--qa"],
        &["--debug", "--avg-diff", "o.avg"],
    ] {
        for (a, b) in [
            ("da.mgz", "dless.mgz"),
            ("dless.mgz", "da.mgz"),
            ("da.mgz", "dneg.mgz"),
            ("d4a.mgz", "d4b.mgz"),
            ("du.mgz", "du2.mgz"),
        ] {
            diff(
                &[
                    &[a, b, "--ssd", "--rms", "--diff", "o.mgz", "--log", "o.log"][..],
                    o,
                ]
                .concat(),
            );
        }
    }
    for o in [
        &["--segdiff", "17", "o.mgz"][..],
        &["--segdiff", "-1", "o.mgz"],
        &["--segdiff", "2", "o.mgz", "--count"],
        &["--segdiff", "x", "o.mgz"],
        &["--segdiff", "0", "nodir/o.mgz"],
        &["--diff-ctab", "--pix-only"],
        &["--diff-ctab", "--no-exit-on-diff", "--verbose"],
        &["--diff-ctab", "--qa"],
    ] {
        for (a, b) in [
            ("dseg.mgz", "dseg2.mgz"),
            ("dseg2.mgz", "dseg3.mgz"),
            ("dseg.mgz", "du.mgz"),
            ("dseg.mgz", "dseg.mgz"),
        ] {
            diff(&[&[a, b][..], o].concat());
        }
    }
    diff(&["dca.mgz", "dcb.mgz"]);
    diff(&["dca.mgz", "dcb.mgz", "--diff-imag", "--diff", "o.mgz"]);
    diff(&["da.mgz", "dcb.mgz", "--diff-imag", "--pix-only"]);
    diff(&["da.mgz", "dres.mgz", "--res-thresh", "0.6"]);
    diff(&["da.mgz", "dgeo.mgz", "--geo-thresh", "0.3"]);
    diff(&["da.mgz", "dgeo.mgz", "--notallow-geo"]);
    diff(&["da.mgz", "dres.mgz", "--notallow-res", "--notallow-geo"]);
    diff(&["da.mgz", "dacq.mgz", "--notallow-acq"]);
    diff(&["da.mgz", "dori.mgz", "--notallow-geo", "--log", "o.log"]);
    diff(&["da.mgz", "dori.mgz", "--notallow-geo", "--notallow-ori"]);
    diff(&["da.mgz", "du.mgz", "--notallow-prec", "--notallow-pix"]);
    for (a, b) in [
        ("m1.m3z", "m2.m3z"),
        ("m1.m3z", "m3.m3z"),
        ("m1.m3z", "m4.m3z"),
        ("m4.m3z", "m1.m3z"),
        ("m4.m3z", "m4.m3z"),
        ("m1.m3z", "m5.m3z"),
        ("m1.m3z", "da.mgz"),
        ("m1.m3z", "mbad.m3z"),
        ("gone.m3z", "m1.m3z"),
        ("m1.m3z", "gone.m3z"),
    ] {
        diff(&[a, b]);
        diff(&[a, b, "--verbose", "--no-exit-on-diff"]);
        diff(&[a, b, "--thresh", "0.2", "--geo-thresh", "0.5"]);
    }
    out
}

/// A random command line of one of the five programs.
fn seeded(g: &mut Gen, i: &Inputs) -> String {
    match g.below(4) {
        0 => {
            let names = [
                "r.lta",
                "v.lta",
                "back.lta",
                "vback.lta",
                "unk.lta",
                "ident.lta",
                "nogeom.lta",
                "gen.xfm",
                "to.lta",
                "from.lta",
                "tov.lta",
                "r.dat",
                "fsl.mat",
                "tk.lta",
            ];
            let mut a: Vec<String> = Vec::new();
            for o in ["-invert1", "-invert2", "-invertout"] {
                if g.chance(3) {
                    a.push(o.into());
                }
            }
            if g.chance(2) {
                a.extend([
                    "-out_type".to_owned(),
                    g.pick(&["0", "1", "1", "14"]).to_owned(),
                ]);
            }
            if g.chance(5) {
                a.extend(s(&["-subject", "someone"]));
            }
            if g.chance(4) {
                a.extend(s(&[
                    "-tal",
                    g.pick(&["s.mgz", "t.mgz"]),
                    g.pick(&["obl.mgz", "t.mgz"]),
                ]));
            }
            let rms = g.chance(5);
            if rms {
                a.extend(s(&[
                    "-rmsdiff",
                    g.pick(&["70", "50", "12.5"]),
                    g.pick(&["o.dat", "nofile"]),
                ]));
            }
            a.push(g.pick(&names).into());
            a.push(if g.chance(5) {
                "identity.nofile".into()
            } else {
                g.pick(&names).into()
            });
            if !rms {
                a.push(g.pick(&["o.lta", "o.lta", "o.xfm", "o.txt"]).into());
            }
            line(CLA, &[], i, &["s.mgz", "t.mgz"], &a)
        }
        1 => {
            let a = s(&[
                "-in",
                g.pick(&["c.dat", "c1.dat", "old.dat", "p.label", "ps.label"]),
                "-out",
                "o.dat",
                "-lta",
                g.pick(&[
                    "r.lta",
                    "v.lta",
                    "back.lta",
                    "vback.lta",
                    "ident.lta",
                    "to.lta",
                    "tov.lta",
                    "from.lta",
                    "gen.xfm",
                ]),
            ]);
            line(CPD, &[DATE], i, &["s.mgz", "t.mgz"], &a)
        }
        2 => {
            let n = g.int(1, 4);
            let (mut a, mut c, mut v, mut t) = (s(&["-a"]), s(&["-c"]), s(&["-n"]), s(&["-t"]));
            for _ in 0..n {
                let k = g.pick(&["1", "2", "3"]);
                let own = g.chance(2);
                let p = if own { "f" } else { "t" };
                a.push(format!("{p}a{k}.mgz"));
                c.push(format!("{p}c{k}.mgz"));
                v.push(format!("{p}n{k}.mgz"));
                t.push(if own {
                    "identity.nofile".into()
                } else {
                    g.pick(&["to.lta", "from.lta", "tov.lta", "to.m3z"]).into()
                });
            }
            let mut all = [a, c, v, t].concat();
            if g.chance(2) {
                all.extend(s(&["-s", g.pick(&["1", "2.5", "3", "10", "0"])]));
            }
            all.extend(s(&[g.pick(&["fin.mgz", "fin.mgz", "ffl.mgz"]), "o.mgz"]));
            line(FUSE, &[], i, &[], &all)
        }
        _ => {
            let groups: [&[&str]; 4] = [
                &[
                    "da.mgz",
                    "da2.mgz",
                    "dv1.mgz",
                    "dless.mgz",
                    "dneg.mgz",
                    "dzero.mgz",
                    "dnan.mgz",
                    "dres.mgz",
                    "dacq.mgz",
                    "dgeo.mgz",
                    "dori.mgz",
                    "da.nii",
                ],
                &["du.mgz", "du2.mgz", "dseg.mgz", "dseg2.mgz", "dseg3.mgz"],
                &["d4a.mgz", "d4b.mgz", "d4f.mgz"],
                &["m1.m3z", "m2.m3z", "m3.m3z", "m4.m3z", "m5.m3z"],
            ];
            let of = groups[g.pick(&[0usize, 0, 0, 1, 1, 2, 3])];
            let mut a = s(&[g.pick(of), g.pick(of)]);
            let options: [&[&str]; 22] = [
                &["--no-exit-on-diff"],
                &["--no-exit-on-diff"],
                &["--pix-only"],
                &["--qa"],
                &["--ssd"],
                &["--rms"],
                &["--rss"],
                &["--diffabs"],
                &["--diffpct"],
                &["--no-absdiff"],
                &["--thresh", "0.4"],
                &["--thresh", "30"],
                &["--count-thresh", "5"],
                &["--log", "o.log"],
                &["--diff", "o.mgz"],
                &["--avg-diff", "o.avg"],
                &["--diff_label_suspicious", "o2.mgz"],
                &["--segdiff", "17", "o3.mgz"],
                &["--diff-ctab"],
                &["--verbose"],
                &["--geo-thresh", "0.3"],
                &["--notallow-geo"],
            ];
            for _ in 0..g.int(1, 6) {
                a.extend(s(g.pick(&options)));
            }
            line(DIFF, &[], i, &[], &a)
        }
    }
}

/// The probe's cases: the fixed ones, then random ones up to `n`.
pub fn generate(seed: u64, n: usize) -> Vec<String> {
    let i = base_inputs();
    let mut out = fixed(&i);
    let mut g = Gen::new(seed);
    while out.len() < n {
        out.push(seeded(&mut g, &i));
    }
    out.truncate(n);
    out
}

/// Names longer than the programs' room for them (not on macOS: their paths pass its limit).
pub fn extra_cases() -> Vec<String> {
    let i = base_inputs();
    let deep = format!("wm{}", "/n".repeat(550));
    let near = format!("wm{}", "/n".repeat(498));
    [&deep, &near]
        .into_iter()
        .map(|sub| {
            line(
                EDITS,
                &[],
                &i,
                &["esubs"],
                &s(&["-sdir", "esubs", sub, "o.mgz"]),
            )
        })
        .collect()
}

/// One case per path that ends well, for the golden test.
pub fn golden_cases() -> Vec<String> {
    let i = base_inputs();
    let mut out = Vec::new();
    let vols: &[&str] = &["s.mgz", "t.mgz"];
    let mut add =
        |p: &str, env: &[&str], with: &[&str], a: &[&str]| out.push(line(p, env, &i, with, &s(a)));
    add(CLA, &[], vols, &["r.lta", "vback.lta", "o.lta"]);
    add(
        CLA,
        &[],
        vols,
        &["-invert1", "r.lta", "identity.nofile", "o.lta"],
    );
    add(
        CLA,
        &[],
        vols,
        &[
            "-invertout",
            "-tal",
            "t.mgz",
            "obl.mgz",
            "r.lta",
            "t.xfm",
            "o.xfm",
        ],
    );
    add(
        CLA,
        &[],
        vols,
        &["-rmsdiff", "70", "o.dat", "r.lta", "v.lta"],
    );
    add(
        CPD,
        &[DATE],
        vols,
        &["-in", "c.dat", "-out", "o.dat", "-lta", "r.lta"],
    );
    add(
        CPD,
        &[DATE],
        vols,
        &["-in", "c1.dat", "-out", "o.dat", "-lta", "v.lta"],
    );
    add(
        CPD,
        &[DATE, SD],
        &["subjects"],
        &["-slf", "list1.txt", "-out", "o.dat"],
    );
    add(
        CPD,
        &[DATE, SD],
        &["subjects"],
        &["-in", "c.dat", "-out", "o.dat", "-frommni305", "three"],
    );
    add(
        FUSE,
        &[],
        &[],
        &[
            "-a",
            "ta1.mgz",
            "fa1.mgz",
            "ta2.mgz",
            "-c",
            "tc1.mgz",
            "fc1.mgz",
            "tc2.mgz",
            "-n",
            "tn1.mgz",
            "fn1.mgz",
            "tn2.mgz",
            "-t",
            "to.lta",
            "identity.nofile",
            "to.m3z",
            "fin.mgz",
            "o.mgz",
        ],
    );
    add(EDITS, &[ESD], &["esubs"], &["full", "o.mgz"]);
    add(
        DIFF,
        &[],
        &[],
        &[
            "da.mgz",
            "dless.mgz",
            "--ssd",
            "--diff",
            "o.mgz",
            "--avg-diff",
            "o.avg",
        ],
    );
    add(
        DIFF,
        &[],
        &[],
        &[
            "dseg.mgz",
            "dseg2.mgz",
            "--segdiff",
            "17",
            "o.mgz",
            "--diff-ctab",
            "--no-exit-on-diff",
        ],
    );
    add(DIFF, &[], &[], &["m1.m3z", "m5.m3z"]);
    out
}

// ------------------------------------------------------------------ the port's answer

/// Text files listed with their bytes.
fn is_text(name: &str) -> bool {
    [".lta", ".xfm", ".dat", ".txt", ".log", ".avg", "_LUT"]
        .iter()
        .any(|e| name.ends_with(e))
}

/// What a text file or a stream says of the machine, the user and the moment, and a run's own
/// numbers, masked (`check.py`'s `mask_line`).
fn mask_line(l: &str) -> String {
    for (start, shown) in [
        ("timestamp ", "timestamp <T>"),
        ("sysname   ", "sysname   <S>"),
        ("hostname  ", "hostname  <H>"),
        ("machine   ", "machine   <M>"),
        ("user      ", "user      <U>"),
        ("Fusing took ", "Fusing took <T>"),
        ("#VMPC# ", "#VMPC# <M>"),
        ("FREESURFER_HOME ", "FREESURFER_HOME <F>"),
    ] {
        if l.starts_with(start) {
            return shown.to_owned();
        }
    }
    if let Some((_, date)) = l
        .strip_prefix("written by ")
        .and_then(|r| r.rsplit_once(" on "))
    {
        return format!("written by <U> on {date}");
    }
    l.to_owned()
}

fn mask_text(b: &[u8], dir: &str) -> String {
    let b = mask_bytes(b, dir.as_bytes());
    let mut out = Vec::new();
    for (k, l) in b.split(|&c| c == b'\n').enumerate() {
        if k > 0 {
            out.push(b'\n');
        }
        match std::str::from_utf8(l) {
            Ok(l) => out.extend_from_slice(mask_line(l).as_bytes()),
            Err(_) => out.extend_from_slice(l),
        }
    }
    escape(&out)
}

/// Every file of a case's folder, sorted: `F <name> <fnv> <size>`, a text file with its bytes
/// escaped; each folder `D <name>`.
fn written(dir: &Path) -> String {
    let d = dir.to_string_lossy().into_owned();
    let mut out = Vec::new();
    for (n, b) in collect_all(dir, "") {
        out.push(match b {
            None => format!("D {n}"),
            Some(b) if is_text(&n) => format!("F {n} {}", mask_text(&b, &d)),
            Some(b) => format!("F {n} {:016x} {}", fnv(&b), b.len()),
        });
    }
    out.join(" ")
}

/// The port's line for a case line and the defects it noted (`dir`: an empty folder), with the
/// pseudo-notices `CRASH` and `MEMORY`.
pub fn run_line_in(line: &str, mode: UpstreamDefects, dir: &Path) -> (String, Vec<String>) {
    // (a morph read as a volume: fs.gca's part of `mri_read`)
    larmorx_freesurfer_gca::register_io();
    let t: Vec<&str> = line.split_whitespace().collect();
    let d = dir.to_string_lossy().into_owned();
    let text = |h: &str| {
        String::from_utf8(unhex(h))
            .expect("text")
            .replace("@DIR@", &d)
    };
    let mut env = probe_env();
    if t[1] != "-" {
        for a in text(t[1]).split(';') {
            let (k, v) = a.split_once('=').expect("NAME=value");
            env.push((k.to_owned(), v.to_owned()));
        }
    }
    let n: usize = t[2].parse().expect("a count");
    let mut i = 3;
    for _ in 0..n {
        let p = dir.join(t[i]);
        std::fs::create_dir_all(p.parent().expect("a parent")).expect("a folder");
        std::fs::write(&p, unhex(t[i + 1])).expect("a case file");
        i += 2;
    }
    let n: usize = t[i].parse().expect("a count");
    for h in &t[i + 1..i + 1 + n] {
        std::fs::create_dir_all(dir.join(text(h))).expect("a folder");
    }
    i += 1 + n;
    let args: Vec<String> = t[i + 1..].iter().map(|h| text(h)).collect();
    let program = PROGRAMS.iter().find(|p| p.name == t[0]).expect("a program");
    let settings = Settings {
        threads: 1,
        mode,
        env: Environment::from_pairs(env),
        dir: Some(dir.to_path_buf()),
    };
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let status = (program.run)(&args, &settings, &mut out, &mut err);
    // the notices, off standard error
    let err = String::from_utf8_lossy(&err).into_owned();
    let mut ids = Vec::new();
    let mut own = String::new();
    for l in err.split_inclusive('\n') {
        match l.strip_prefix("larmorx: upstream defect ") {
            Some(r) => ids.push(r.split(' ').next().expect("an identifier").to_owned()),
            None => own.push_str(l),
        }
    }
    if matches!(status, 134 | 136 | 139) {
        ids.push("CRASH".to_owned());
    }
    let answer = format!(
        "EXIT {status} | {} | {} | {}",
        mask_text(&out, &d),
        mask_text(own.as_bytes(), &d),
        written(dir)
    );
    (answer, ids)
}

/// [`run_line_in`] in a fresh temporary folder.
pub fn run_line(line: &str, mode: UpstreamDefects) -> (String, Vec<String>) {
    let dir = tempfile::tempdir().expect("a temporary folder");
    run_line_in(line, mode, dir.path())
}
