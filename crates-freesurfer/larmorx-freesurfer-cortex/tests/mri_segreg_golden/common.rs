// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The golden cases of `mri_segreg`: subject `a`, two subdivided octahedra of 402 vertices, and subject `b`, one of
//! 4,358 (`shared/octahedron.rs`), with whole coordinates; functional volumes of 32 x 18 x 18 voxels, darker
//! inside the surfaces than outside, made with exact numbers.
//! Shared by the test `mri_segreg_golden` and the example `fs_segreg_golden`.
#![allow(dead_code)]

#[path = "../shared/cases.rs"]
pub mod cases;
#[path = "../shared/octahedron.rs"]
mod octahedron;

use std::fmt::Write as _;

use cases::Golden;
use larmorx_freesurfer_cortex::mri_segreg::main as program;
use octahedron::octahedron;

/// The program's cases.
pub fn golden() -> Golden {
    Golden {
        run: program::run,
        cases: split(&CASES),
        inputs,
        mask,
    }
}

/// Calls with random numbers: FreeSurfer's come from the clock's seed, so only the default has a value.
pub fn seeded() -> Golden {
    Golden {
        cases: split(&SEEDED),
        ..golden()
    }
}

const SEEDED: [&str; 2] = [
    "--mov func.mgh --init-reg reg.dat --out-reg out.dat --seed 53 --rot-rand 3 --trans-rand 2 --nsub 5 --nmax 1 --tol1d 1e-2",
    "--mov func.mgh --init-reg reg.dat --out-reg out.dat --noise 2.5 --seed 9 --nsub 5 --nmax 1 --tol1d 1e-2",
];

const CASES: [&str; 20] = [
    // bbregister's two calls
    "--mov func.mgh --init-reg reg.dat --out-reg p1.dat --subsamp-brute 40 --subsamp 4 --tol 1e-4 --tol1d 1e-3 --brute -4 4 4 --surf white --s a --gm-proj-frac 0.5 --gm-gt-wm 0.5",
    "--mov func.mgh --init-reg reg.dat --out-reg out.lta --interp trilinear --wm-proj-abs 2 --tol 1e-8 --tol1d 1e-3 --c0 0 --mincost m.txt --dof 6 --nmax 3 --param p.txt --surf white --brute -0.1 0.1 0.1 --cur-reg cur.dat --gm-proj-frac 0.5 --nsub 1 --gm-gt-wm 0.5 --initcost i.txt --rms r.txt --o moved.mgh",
    // 4,358 vertices (a pass on threads), nine parameters, the values per vertex
    "--mov func.mgh --init-reg reg.dat --out-reg out.dat --s b --lh-only --dof 9 --nmax 1 --tol1d 1e-2 --surf-cost cost --surf-con con --gm-proj-abs 1.5 --cost-eval e.txt",
    // the masks, twelve parameters
    "--mov func.mgh --init-reg reg.dat --out-reg out.dat --mask --dof 12 --nmax 1 --tol1d 1e-2 --param p.txt",
    "--mov func.mgh --init-reg reg.dat --out-reg out.dat --lh-mask lh.mask.mgh --rh-mask rh.mask.mgh --targ-con lh.mask.mgh rh.mask.mgh --nmax 1 --tol1d 1e-2",
    "--mov func.mgh --init-reg reg.dat --out-reg out.dat --rh-only --mask --nmax 1 --tol1d 1e-2",
    // the other contrast, a search along one parameter
    "--mov t1.mgh --init-reg reg.dat --out-reg out.dat --T1 --1dpreopt -3 3 1.5 --preopt-dim 1 --preopt-file pre.txt --nmax 1 --tol1d 1e-2 --no-cortex-label",
    // the interpolations
    "--mov func.mgh --init-reg reg.dat --out-reg out.dat --interp nearest --brute -1 1 1 --nmax 1 --tol1d 1e-2",
    "--mov three.mgh --init-reg reg.dat --out-reg out.dat --interp cubic --frame 1 --fwhm 4 --nsub 20 --nmax 1 --tol1d 1e-2",
    // a voxel-shift map, 16-bit integers with a sign
    "--mov int.mgh --abs --init-reg reg.dat --out-reg out.dat --vsm vsm.mgh 1 --vsm-scale -0.5 --nmax 1 --tol1d 1e-2 --include-zero-voxels",
    // a label, the differences of the costs
    "--mov func.mgh --init-reg reg.dat --out-reg out.dat --label part.label --init-surf-cost cost0 --surf-cost cost --surf-cost-diff diff --nsub 3 --nmax 1 --tol1d 1e-2",
    // the start moved
    "--mov func.mgh --regheader a --out-reg out.dat --rot 1 2 3 --trans 1 -2 0.5 --scale 1.01 0.99 1 --shear 0.01 0 -0.01 --nmax 1 --tol1d 1e-2",
    // the cost function; the failures
    "--ignore-neg x --slope 0.2 --c0 3 --cf cost.txt",
    "--mov func.mgh --init-reg reg.dat --out-reg out.dat --penalty-abs --nsub 20 --nmax 1 --tol1d 1e-1",
    "--mov func.mgh --init-reg reg.dat --out-reg out.dat --sum nodir/x.sum",
    "--mov three.mgh --init-reg reg.dat --out-reg out.dat --frame 3",
    "--mov zero.mgh --init-reg reg.dat --out-reg out.dat --nmax 1",
    "--mov func.mgh --init-reg nosuch.dat --out-reg out.dat",
    "--zz",
    "",
];

/// Each call's words, kept for the whole run.
pub fn split(calls: &[&'static str]) -> &'static [&'static [&'static str]] {
    let words: Vec<&'static [&'static str]> = calls
        .iter()
        .map(|c| &*Vec::leak(c.split_whitespace().collect()))
        .collect();
    Vec::leak(words)
}

/// The lines that name the machine, the user, the folder, the seed from the clock and the time a step took.
pub fn mask(text: &str) -> String {
    let own = [
        "cd ",
        "sysname ",
        "hostname ",
        "machine ",
        "user ",
        "OptimizationTime ",
        "Search time ",
        "SynthSeed ",
        "# created by ",
    ];
    text.split_inclusive('\n')
        .map(|l| {
            if let Some(w) = own.iter().find(|w| l.starts_with(*w)) {
                return format!("{w}...\n");
            }
            // a line of the grid's search ends with its minutes
            let w: Vec<&str> = l.split_whitespace().collect();
            let numbers = w.iter().all(|w| w.parse::<f64>().is_ok());
            if w.len() == 10 && numbers && w[0].parse::<i32>().is_ok() {
                return w[..9].join(" ") + "\n";
            }
            l.to_owned()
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

/// An MGH volume: `float` voxels, or 16-bit integers.
fn volume(dims: [i32; 4], voxel: [f32; 3], v: &[f32], short: bool) -> Vec<u8> {
    let mut b = Vec::new();
    let kind = if short { 4 } else { 3 };
    be(&mut b, &[1, dims[0], dims[1], dims[2], dims[3], kind, 0]);
    b.extend_from_slice(&1i16.to_be_bytes());
    for x in voxel.into_iter().chain([
        -1.0, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 1.0, 0.0, 1.0, 2.0, -1.5,
    ]) {
        b.extend_from_slice(&x.to_be_bytes());
    }
    b.resize(284, 0);
    for x in v {
        if short {
            b.extend_from_slice(&(*x as i16).to_be_bytes());
        } else {
            b.extend_from_slice(&x.to_be_bytes());
        }
    }
    b
}

const SIZE: [i32; 3] = [32, 18, 18];
const VOXEL: [f32; 3] = [3.0, 3.0, 3.0];
/// The hemispheres' centres along x (millimetres).
const CENTRES: [i32; 2] = [-23, 23];

/// The functional volume: `inside` the surfaces (|x| + |y| + |z| < 20 around a centre), `outside` beyond 8 mm of
/// them, between the two in between, with eighths added.
fn functional(inside: i32, outside: i32) -> Vec<f32> {
    let mut v = Vec::new();
    for s in 0..SIZE[2] {
        for r in 0..SIZE[1] {
            for c in 0..SIZE[0] {
                // tkregister's coordinates, moved by the registration the runs look for
                let (x, y, z) = (48 - 3 * c - 1, 3 * s - 27 + 2, 27 - 3 * r + 1);
                let d = CENTRES
                    .iter()
                    .map(|m| (x - m).abs() + y.abs() + z.abs())
                    .min()
                    .unwrap_or(0);
                let part = (d - 20).clamp(0, 8);
                let more = (c * 7 + r * 13 + s * 5).rem_euclid(11);
                v.push((8 * inside + part * (outside - inside) + more) as f32 / 8.0);
            }
        }
    }
    v
}

fn annotation(points: &[[i32; 3]]) -> Vec<u8> {
    const COLOURS: [[i32; 3]; 4] = [[25, 5, 25], [160, 100, 50], [180, 220, 140], [60, 20, 220]];
    const NAMES: [&str; 4] = ["unknown", "middletemporal", "fusiform", "precentral"];
    let mut b = Vec::new();
    be(&mut b, &[points.len() as i32]);
    for (i, p) in points.iter().enumerate() {
        let [r, g, x] = COLOURS[usize::from(p[2] > 1) + 2 * usize::from(p[1] > 0)];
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
    for (k, name) in NAMES.iter().enumerate() {
        be(&mut b, &[k as i32]);
        text(&mut b, name);
        be(&mut b, &COLOURS[k]);
        be(&mut b, &[0]);
    }
    b
}

fn label(points: &[[i32; 3]], take: impl Fn(&[i32; 3]) -> bool) -> Vec<u8> {
    let inside: Vec<usize> = (0..points.len()).filter(|&i| take(&points[i])).collect();
    let mut t = format!(
        "#!ascii label  , from subject a vox2ras=TkReg\n{}\n",
        inside.len()
    );
    for i in inside {
        let [x, y, z] = points[i];
        let _ = writeln!(t, "{i} {x} {y} {z} 0");
    }
    t.into_bytes()
}

pub fn inputs() -> Vec<(String, Vec<u8>)> {
    let mut out = Vec::new();
    let mut put = |name: &str, b: Vec<u8>| out.push((name.to_owned(), b));
    for (subject, n, scale) in [("a", 10, 2.0f32), ("b", 33, 0.625)] {
        let (points, faces) = octahedron(n);
        for (h, centre) in ["lh", "rh"].iter().zip(CENTRES) {
            if subject == "b" && *h == "rh" {
                continue;
            }
            let white: Vec<[f32; 3]> = points
                .iter()
                .map(|p| {
                    let [x, y, z] = p.map(|x| x as f32 * scale);
                    [x + centre as f32, y, z]
                })
                .collect();
            put(
                &format!("{subject}/surf/{h}.white"),
                surface(&white, &faces),
            );
            let mut thickness = vec![0xff, 0xff, 0xff];
            be(
                &mut thickness,
                &[points.len() as i32, faces.len() as i32, 1],
            );
            for p in &points {
                let v = (p[0] * p[2] + 3 * p[1]).rem_euclid(9) + 16;
                thickness.extend_from_slice(&(v as f32 / 8.0).to_be_bytes());
            }
            put(&format!("{subject}/surf/{h}.thickness"), thickness);
            put(
                &format!("{subject}/label/{h}.cortex.label"),
                label(&points, |p| p[0] * centre > -5 * centre.abs()),
            );
            put(
                &format!("{subject}/label/{h}.aparc.annot"),
                annotation(&points),
            );
            if subject == "a" {
                let v: Vec<f32> = points
                    .iter()
                    .map(|p| {
                        if p[2] > -4 {
                            1.0 + (p[1] & 3) as f32
                        } else {
                            0.0
                        }
                    })
                    .collect();
                let m = volume([points.len() as i32, 1, 1, 1], [1.0; 3], &v, false);
                put(&format!("{h}.mask.mgh"), m);
            }
        }
        if subject == "a" {
            put("part.label", label(&points, |p| p[1] > -3));
        }
        put(
            &format!("{subject}/mri/orig.mgz"),
            cases::gz(&volume(
                [14, 12, 10, 1],
                [8.0, 6.0, 7.0],
                &[1.0; 1680],
                false,
            )),
        );
    }
    let [w, h, d] = SIZE;
    let func = functional(100, 124);
    put("func.mgh", volume([w, h, d, 1], VOXEL, &func, false));
    put(
        "t1.mgh",
        volume([w, h, d, 1], VOXEL, &functional(120, 96), false),
    );
    put(
        "zero.mgh",
        volume([w, h, d, 1], VOXEL, &vec![0.0; func.len()], false),
    );
    let three: Vec<f32> = (0..3)
        .flat_map(|f| {
            func.iter()
                .enumerate()
                .map(move |(k, v)| v + ((k * (f + 2)) % 5) as f32 / 4.0)
        })
        .collect();
    put("three.mgh", volume([w, h, d, 3], VOXEL, &three, false));
    let signed: Vec<f32> = func
        .iter()
        .enumerate()
        .map(|(k, v)| if k % 5 == 0 { -8.0 * v } else { 8.0 * v })
        .collect();
    put("int.mgh", volume([w, h, d, 1], VOXEL, &signed, true));
    let shift: Vec<f32> = (0..func.len() as i32)
        .map(|k| {
            if k % w < 3 {
                0.0
            } else {
                ((k % w) - 15) as f32 / 16.0 + 0.03125
            }
        })
        .collect();
    put("vsm.mgh", volume([w, h, d, 1], VOXEL, &shift, false));
    let mut reg = "a\n3.0\n3.0\n0.15\n".to_owned();
    for r in [
        [0.99951172, -0.03125, 0.0, 1.5],
        [0.03125, 0.99951172, 0.0, -1.0],
        [0.0, 0.0, 1.0, 0.75],
        [0.0, 0.0, 0.0, 1.0],
    ] {
        let _ = writeln!(reg, "{} {} {} {}", r[0], r[1], r[2], r[3]);
    }
    put("reg.dat", (reg + "round\n").into_bytes());
    put(
        "home/FreeSurferColorLUT.txt",
        b"0 Unknown 0 0 0 0\n".to_vec(),
    );
    out
}
