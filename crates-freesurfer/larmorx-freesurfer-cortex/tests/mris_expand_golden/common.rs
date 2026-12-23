// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The golden cases of `mris_expand`: a white surface of 146 vertices (a subdivided octahedron,
//! `shared/octahedron.rs`, a little uneven), its pial surface, the sphere they were unfolded on (of 15 mm, each
//! vertex a little off its place) and its thickness (none on a cap); the same white surface pressed flat, whose two
//! sheets meet; a map of shares, a label, a volume bright inside. Made with exact numbers and square roots.
//! Shared by the test `mris_expand_golden` and the example `fs_expand_golden`.
#![allow(dead_code)]

#[path = "../shared/cases.rs"]
pub mod cases;
#[path = "../shared/octahedron.rs"]
mod octahedron;

use std::fmt::Write as _;

use cases::Golden;
use larmorx_freesurfer_cortex::mris_expand::main as program;
use octahedron::octahedron;

pub fn golden() -> Golden {
    let words: Vec<&'static [&'static str]> = CASES
        .iter()
        .map(|c| &*Vec::leak(c.split_whitespace().collect()))
        .collect();
    Golden {
        run: program::run,
        cases: Vec::leak(words),
        inputs,
        mask,
    }
}

const CASES: [&str; 21] = [
    // sMRIPrep's call (with steps twice as long)
    "-thickness -t 0.5 lh.white 0.5 lh.midthickness",
    // several surfaces, their positions smoothed
    "-thickness -navgs 2 0 -n 2 -a 1 lh.white 0.8 lh.layer",
    "-n 2 -navgs 1 0 lh.white 0.5 lh.step.x",
    // a distance; two sheets that meet
    "lh.white 1.5 lh.out",
    "-navgs 2 0 lh.flat -2.5 lh.out",
    "-navgs 4 2 -s 0.3 -norm 0.5 lh.flat -2 lh.out",
    // every weight
    "-navgs 2 1 -s 0.3 -curv 0.5 -nspring 0.2 -tspring 0.2 -convex 0.1 -spring_norm 0.1 -angle 0.1 -max_spring 0.05 -norm 0.3 lh.white 0.6 lh.out",
    "-r 1 -surf_repulse 2 -nltspring 0.5 -pangle 0.2 -navgs 1 0 lh.white 0.3 lh.out",
    // a map of shares
    "-tmap map.mgh -navgs 2 0 lh.white 0.5 lh.out",
    // a label
    "-label part.label -navgs 1 0 lh.white 0.6 lh.out",
    "-label part.label -thickness -navgs 1 0 lh.white 0.5 lh.out",
    // an intensity to stop at
    "-intensity 60 t1.mgh -navgs 1 0 lh.white 3 lh.out",
    // no averages
    "-navgs 0 0 lh.white 0.5 lh.out",
    // the original surface's areas and angles; long steps
    "-o pial -s 0.2 -navgs 2 1 -nbrs 3 lh.white 0.4 lh.out",
    "-thickness -navgs 1 0 -t 1 lh.white 1 lh.out",
    // the failures
    "-thickness -pial nosuch lh.white 0.5 lh.out",
    "-n 0 lh.white 0.5 lh.out",
    "-navgs 1 0 lh.white 0.2 nodir/lh.out",
    "-navgs 3",
    "-zz",
    "",
];

/// The time taken, the peak memory, the address of a map.
fn mask(text: &str) -> String {
    let mut out = String::new();
    for l in text.split_inclusive('\n') {
        let l = if let Some(i) = l.find("VmPeak ") {
            &l[..i]
        } else if l.starts_with("surface expansion took") {
            "surface expansion took"
        } else if let Some(i) = l
            .find("mri_dtrans ")
            .filter(|_| !l.contains("mri_dtrans 0\n"))
        {
            &l[..i]
        } else {
            l
        };
        out.push_str(l.trim_end_matches('\n'));
        out.push('\n');
    }
    out
}

fn be(out: &mut Vec<u8>, v: &[i32]) {
    for x in v {
        out.extend_from_slice(&x.to_be_bytes());
    }
}

/// A binary surface with the geometry of the volume it was made in (3 mm voxels, 32 each way).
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
    be(&mut b, &[2, 0, 20]);
    b.extend_from_slice(
        b"valid = 1  # volume info valid\nfilename = made.mgz\nvolume = 32 32 32\n\
          voxelsize = 3.0000e+00 3.0000e+00 3.0000e+00\nxras   = -1.0000e+00 0.0000e+00 0.0000e+00\n\
          yras   = 0.0000e+00 0.0000e+00 -1.0000e+00\nzras   = 0.0000e+00 1.0000e+00 0.0000e+00\n\
          cras   = 0.0000e+00 0.0000e+00 0.0000e+00\n",
    );
    b
}

/// An MGH volume of `float` voxels.
fn volume(dims: [i32; 3], voxel: f32, v: &[f32]) -> Vec<u8> {
    let mut b = Vec::new();
    be(&mut b, &[1, dims[0], dims[1], dims[2], 1, 3, 0]);
    b.extend_from_slice(&1i16.to_be_bytes());
    for x in [voxel; 3]
        .into_iter()
        .chain([-1.0, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0])
    {
        b.extend_from_slice(&x.to_be_bytes());
    }
    b.resize(284, 0);
    for x in v {
        b.extend_from_slice(&x.to_be_bytes());
    }
    b
}

pub fn inputs() -> Vec<(String, Vec<u8>)> {
    let mut out = Vec::new();
    let mut put = |name: &str, b: Vec<u8>| out.push((name.to_owned(), b));
    let (points, faces) = octahedron(6);
    // a small whole number of its own for each vertex and axis
    let own = |p: &[i32; 3], k: usize| (p[k] * p[(k + 1) % 3] + 3 * p[(k + 2) % 3]).rem_euclid(5);
    let white: Vec<[f32; 3]> = points
        .iter()
        .map(|p| std::array::from_fn(|k| (12 * p[k] + own(p, k)) as f32 / 8.0))
        .collect();
    let sixteenths = |p: &[i32; 3]| {
        if p[0] > 4 {
            0
        } else {
            4 + (p[0] + 2 * p[1]).rem_euclid(3)
        }
    };
    let pial: Vec<[f32; 3]> = points
        .iter()
        .zip(&white)
        .map(|(p, w)| std::array::from_fn(|k| w[k] + (p[k] * sixteenths(p)) as f32 / 16.0))
        .collect();
    let sphere: Vec<[f32; 3]> = points
        .iter()
        .map(|p| {
            let q: [f64; 3] = std::array::from_fn(|k| f64::from(8 * p[k] + own(p, k)));
            let n = (q[0] * q[0] + q[1] * q[1] + q[2] * q[2]).sqrt();
            q.map(|x| (15.0 * x / n) as f32)
        })
        .collect();
    let flat: Vec<[f32; 3]> = white.iter().map(|w| [w[0], w[1], w[2] / 8.0]).collect();
    // (FreeSurfer reads its icosahedron and never uses it: a surface of six vertices will do)
    let (six, eight) = octahedron(1);
    let mut tri = format!("{}\n", six.len());
    for (i, p) in six.iter().enumerate() {
        let _ = writeln!(tri, "{} {} {} {}", i + 1, p[0], p[1], p[2]);
    }
    let _ = writeln!(tri, "{}", eight.len());
    for (i, f) in eight.iter().enumerate() {
        let _ = writeln!(tri, "{} {} {} {}", i + 1, f[0] + 1, f[1] + 1, f[2] + 1);
    }
    put("home/lib/bem/ic7.tri", tri.into_bytes());
    put("lh.white", surface(&white, &faces));
    put("lh.pial", surface(&pial, &faces));
    put("lh.sphere", surface(&sphere, &faces));
    put("lh.flat", surface(&flat, &faces));
    let mut thickness = vec![0xff, 0xff, 0xff];
    be(
        &mut thickness,
        &[points.len() as i32, faces.len() as i32, 1],
    );
    for (w, p) in white.iter().zip(&pial) {
        let d: [f32; 3] = std::array::from_fn(|k| p[k] - w[k]);
        let t = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
        thickness.extend_from_slice(&t.to_be_bytes());
    }
    put("lh.thickness", thickness);
    let shares: Vec<f32> = points
        .iter()
        .map(|p| (4 + p[1].rem_euclid(7)) as f32 / 16.0)
        .collect();
    put("map.mgh", volume([points.len() as i32, 1, 1], 1.0, &shares));
    let inside: Vec<usize> = (0..points.len()).filter(|&i| points[i][1] > -2).collect();
    let mut label = format!(
        "#!ascii label  , from subject a vox2ras=TkReg\n{}\n",
        inside.len()
    );
    for i in inside {
        let [x, y, z] = points[i];
        let _ = writeln!(label, "{i} {x} {y} {z} 0");
    }
    put("part.label", label.into_bytes());
    // 100 inside, 20 outside, a slope of a few voxels between them
    let mut v = Vec::new();
    for s in 0..32i32 {
        for r in 0..32i32 {
            for c in 0..32i32 {
                let d = (48 - 3 * c).abs() + (3 * s - 48).abs() + (48 - 3 * r).abs();
                v.push((100 - 5 * (d - 8).clamp(0, 16)) as f32 + ((c + 3 * r) % 4) as f32 / 4.0);
            }
        }
    }
    put("t1.mgh", volume([32, 32, 32], 3.0, &v));
    out
}
