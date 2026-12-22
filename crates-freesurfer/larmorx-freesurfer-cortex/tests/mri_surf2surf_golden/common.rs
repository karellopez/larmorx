// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The golden cases of `mri_surf2surf`: subject `a` (402 vertices) and subject `b` (258), subdivided
//! octahedra with whole or exact coordinates (`shared/octahedron.rs`): a registration surface, a
//! white surface, a thickness, a cortex label, an annotation; values, registrations and a volume.
//! Shared by the test `mri_surf2surf_golden` and the example `fs_surf2surf_golden`.

#[path = "../shared/golden.rs"]
pub mod golden;
#[path = "../shared/octahedron.rs"]
mod octahedron;

use std::fmt::Write as _;

use golden::Golden;
use larmorx_freesurfer_cortex::mri_surf2surf::main as program;
use octahedron::octahedron;

/// The program's cases.
pub const GOLDEN: Golden = Golden {
    run: program::run,
    cases: CASES,
    inputs,
    mask,
};

const CASES: &[&[&str]] = &[
    // bbregister's call
    &[
        "--reg",
        "reg.dat",
        "--reg-diff",
        "reg2.dat",
        "--sval-xyz",
        "white",
        "--rms",
        "rms.dat",
        "--s",
        "a",
        "--hemi",
        "lh",
    ],
    // the mappings
    &[
        "--srcsubject",
        "a",
        "--trgsubject",
        "b",
        "--hemi",
        "lh",
        "--sval",
        "va.mgh",
        "--tval",
        "out.mgh",
        "--srchits",
        "./h.w",
        "--trgdist",
        "d.mgh",
        "--vtxmap",
        "map.txt",
    ],
    &[
        "--srcsubject",
        "b",
        "--trgsubject",
        "a",
        "--hemi",
        "lh",
        "--sval",
        "vb.mgh",
        "--jac",
        "--tval",
        "out.mgh",
    ],
    &[
        "--srcsubject",
        "a",
        "--trgsubject",
        "b",
        "--hemi",
        "lh",
        "--sval",
        "va.mgh",
        "--new",
        "--jac",
        "--tval",
        "out.mgh",
    ],
    &[
        "--srcsubject",
        "a",
        "--trgsubject",
        "b",
        "--hemi",
        "lh",
        "--sval",
        "va.mgh",
        "--nohash",
        "--mapmethod",
        "nnf",
        "--tfmt",
        "w",
        "--frame",
        "1",
        "--tval",
        "./out.w",
    ],
    &[
        "--srcsubject",
        "a",
        "--trgsubject",
        "b",
        "--hemi",
        "lh",
        "--sval-annot",
        "part.annot",
        "--tval",
        "./out.annot",
    ],
    // smoothing
    &[
        "--s",
        "a",
        "--hemi",
        "lh",
        "--sval",
        "va.mgh",
        "--cortex",
        "--nsmooth-in",
        "3",
        "--mul",
        "1.5",
        "--tval",
        "out.mgh",
    ],
    &[
        "--srcsubject",
        "a",
        "--trgsubject",
        "b",
        "--hemi",
        "lh",
        "--sval",
        "thickness",
        "--sfmt",
        "curv",
        "--fwhm",
        "9",
        "--tfmt",
        "curv",
        "--tval",
        "./lh.out",
    ],
    &[
        "--s",
        "a",
        "--hemi",
        "lh",
        "--sval",
        "va.mgh",
        "--conv",
        "--fwhm-src",
        "14",
        "--tval",
        "out.mgh",
    ],
    // positions
    &[
        "--s",
        "a",
        "--hemi",
        "lh",
        "--sval-xyz",
        "white",
        "--reg",
        "mirror.dat",
        "func.mgh",
        "--tval-xyz",
        "func.mgh",
        "--tval",
        "./lh.func",
    ],
    &[
        "--s",
        "a",
        "--hemi",
        "lh",
        "--projfrac",
        "white",
        "0.5",
        "--tval",
        "./lh.mid",
    ],
    &[
        "--s",
        "a",
        "--hemi",
        "lh",
        "--sval-area",
        "white",
        "--tval",
        "out.mgh",
    ],
    // noise
    &[
        "--s",
        "a",
        "--hemi",
        "lh",
        "--sval",
        "va.mgh",
        "--synth",
        "--seed",
        "5",
        "--norm-var",
        "--tval",
        "out.mgh",
    ],
    // the defects of a volume that is not there (FS-1912), of an LTA (FS-1911), of a hemisphere (FS-1913)
    &[
        "--s",
        "a",
        "--hemi",
        "lh",
        "--sval",
        "nosuch.mgh",
        "--tval",
        "out.mgh",
    ],
    &[
        "--s",
        "a",
        "--hemi",
        "lh",
        "--sval-xyz",
        "white",
        "--tval",
        "out.mgh",
        "--reg",
        "nosuch.lta",
    ],
    &[
        "--s",
        "a",
        "--srchemi",
        "lh",
        "--sval",
        "va.mgh",
        "--tval",
        "out.mgh",
    ],
    &[
        "--prune",
        "--prune_thr",
        "1",
        "--nsmooth",
        "2",
        "--srcsubject",
        "a",
        "--trgsubject",
        "b",
        "--hemi",
        "lh",
        "--sval",
        "va.mgh",
        "--tval",
        "out.mgh",
    ],
    &["--zz"],
    &[],
]; // fmt: skip

/// The lines that name the machine, the user and the folder.
fn mask(text: &str) -> String {
    let own = ["cd ", "sysname ", "hostname ", "machine ", "user "];
    text.split_inclusive('\n')
        .map(|l| match own.iter().find(|w| l.starts_with(*w)) {
            Some(w) => format!("{w}...\n"),
            None => l.to_owned(),
        })
        .collect()
}

fn be(out: &mut Vec<u8>, v: &[i32]) {
    for x in v {
        out.extend_from_slice(&x.to_be_bytes());
    }
}

fn surface(points: &[[f32; 3]], faces: &[[i32; 3]]) -> Vec<u8> {
    let mut b = vec![0xff, 0xff, 0xfe];
    b.extend_from_slice(b"created by golden\n\n");
    be(&mut b, &[points.len() as i32, faces.len() as i32]);
    for x in points.iter().flatten() {
        b.extend_from_slice(&x.to_be_bytes());
    }
    for f in faces {
        be(&mut b, f);
    }
    b
}

/// An MGH volume of floats.
fn volume(dims: [i32; 4], voxel: [f32; 3], v: &[f32]) -> Vec<u8> {
    let mut b = Vec::new();
    be(&mut b, &[1, dims[0], dims[1], dims[2], dims[3], 3, 0]);
    b.extend_from_slice(&1i16.to_be_bytes());
    for x in voxel.into_iter().chain([
        -1.0, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 1.0, 0.0, 2.0, -3.0, 0.5,
    ]) {
        b.extend_from_slice(&x.to_be_bytes());
    }
    b.resize(284, 0);
    b.extend(v.iter().flat_map(|x| x.to_be_bytes()));
    b
}

/// Values of `n` vertices in two frames: eighths, some 0.
fn values(n: i32) -> Vec<u8> {
    let v: Vec<f32> = (0..2 * n)
        .map(|k| {
            let x = (k * 37 + k / 7 * 11) % 101 - 50;
            if x % 9 == 0 { 0.0 } else { x as f32 / 8.0 }
        })
        .collect();
    volume([n, 1, 1, 2], [1.0; 3], &v)
}

fn annotation(points: &[[i32; 3]]) -> Vec<u8> {
    const COLOURS: [[i32; 3]; 4] = [[25, 5, 25], [200, 20, 20], [20, 200, 20], [20, 20, 200]];
    let mut b = Vec::new();
    be(&mut b, &[points.len() as i32]);
    for (i, p) in points.iter().enumerate() {
        let [r, g, x] = COLOURS[(usize::from(p[2] > 1) + 2 * usize::from(p[1] > 0)) % 4];
        be(&mut b, &[i as i32, r + (g << 8) + (x << 16)]);
    }
    let text = |b: &mut Vec<u8>, s: &str| {
        be(b, &[s.len() as i32 + 1]);
        b.extend_from_slice(s.as_bytes());
        b.push(0);
    };
    be(&mut b, &[1, -2, 4]);
    text(&mut b, "golden.ctab");
    be(&mut b, &[4]);
    for (k, name) in ["unknown", "red", "green", "blue"].iter().enumerate() {
        be(&mut b, &[k as i32]);
        text(&mut b, name);
        be(&mut b, &COLOURS[k]);
        be(&mut b, &[0]);
    }
    b
}

fn inputs() -> Vec<(String, Vec<u8>)> {
    let mut out = Vec::new();
    let mut put = |name: &str, b: Vec<u8>| out.push((name.to_owned(), b));
    for (subject, n, turned) in [("a", 10, false), ("b", 8, true)] {
        let (points, faces) = octahedron(n);
        let reg: Vec<[f32; 3]> = points
            .iter()
            .map(|p| {
                // (`b` turned by a 7-24-25 angle)
                let [x, y, z] = p.map(|x| x as f32 * if turned { 0.25 } else { 0.5 });
                if turned {
                    [48.0 * x - 14.0 * y, 14.0 * x + 48.0 * y, 50.0 * z]
                } else {
                    [20.0 * x, 20.0 * y, 20.0 * z]
                }
            })
            .collect();
        put(
            &format!("{subject}/surf/lh.sphere.reg"),
            surface(&reg, &faces),
        );
        let white: Vec<[f32; 3]> = points
            .iter()
            .map(|p| {
                let s = 24 + (p[0] * p[1] + 2 * p[2]).rem_euclid(7);
                p.map(|x| (x * s) as f32 / 8.0)
            })
            .collect();
        put(&format!("{subject}/surf/lh.white"), surface(&white, &faces));
        put(&format!("{subject}/surf/lh.orig"), surface(&white, &faces));
        let mut thickness = vec![0xff, 0xff, 0xff];
        be(
            &mut thickness,
            &[points.len() as i32, faces.len() as i32, 1],
        );
        for p in &points {
            let v = (p[0] * p[2] + 3 * p[1]).rem_euclid(17) + 8;
            thickness.extend_from_slice(&(v as f32 / 8.0).to_be_bytes());
        }
        put(&format!("{subject}/surf/lh.thickness"), thickness);
        let inside: Vec<usize> = (0..points.len()).filter(|&i| points[i][0] > -5).collect();
        let mut label = format!(
            "#!ascii label  , from subject {subject} vox2ras=TkReg\n{}\n",
            inside.len()
        );
        for i in inside {
            let [x, y, z] = points[i];
            let _ = writeln!(label, "{i} {x} {y} {z} 0");
        }
        put(
            &format!("{subject}/label/lh.cortex.label"),
            label.into_bytes(),
        );
        put(
            &format!("{subject}/label/lh.part.annot"),
            annotation(&points),
        );
        put(&format!("v{subject}.mgh"), values(points.len() as i32));
    }
    let register = |m: [[f32; 4]; 3]| {
        let mut t = "a\n2.0\n3.0\n0.15\n".to_owned();
        for r in m.iter().chain(&[[0.0, 0.0, 0.0, 1.0]]) {
            let _ = writeln!(t, "{} {} {} {}", r[0], r[1], r[2], r[3]);
        }
        t.push_str("round\n");
        t.into_bytes()
    };
    let a = [
        [0.96, -0.28, 0.0, 2.5],
        [0.28, 0.96, 0.0, -1.25],
        [0.0, 0.0, 1.0, 0.5],
    ];
    let b = [
        [1.0, 0.0, 0.0, 2.0],
        [0.0, 0.8, 0.6, -1.0],
        [0.0, -0.6, 0.8, 0.0],
    ];
    let mirror = [
        [-0.96, -0.28, 0.0, 2.5],
        [-0.28, 0.96, 0.0, -1.25],
        [0.0, 0.0, 1.0, 0.5],
    ];
    put("reg.dat", register(a));
    put("reg2.dat", register(b));
    put("mirror.dat", register(mirror));
    put(
        "func.mgh",
        volume([12, 10, 8, 1], [4.0, 4.0, 5.0], &[1.0; 960]),
    );
    put(
        "home/FreeSurferColorLUT.txt",
        b"0 Unknown 0 0 0 0\n".to_vec(),
    );
    out
}
