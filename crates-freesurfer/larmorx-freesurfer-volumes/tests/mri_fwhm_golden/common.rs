// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The golden cases of `mri_fwhm`: series of 12 x 11 x 10 voxels (2 x 2.5 x 3 mm) and 10 frames made with
//! whole numbers and quarters, a mask, a matrix of regressors. Shared by the test `mri_fwhm_golden` and
//! the example `fs_fwhm_golden`.
#![allow(dead_code)]

#[path = "../../../larmorx-freesurfer-cortex/tests/shared/cases.rs"]
pub mod cases;

use cases::Golden;
use larmorx_freesurfer_volumes::mri_fwhm::main as program;

const W: i32 = 12;
const H: i32 = 11;
const D: i32 = 10;
const N: i32 = 10;

/// The program's cases.
pub fn golden() -> Golden {
    Golden {
        run: program::run,
        cases: split(&CASES),
        inputs,
        mask,
    }
}

const CASES: [&str; 22] = [
    // measured: every output, in a mask, smoothed first
    "--i f.mgh --mask mask.mgh --fwhm 5 --o o.mgh --ar1 a.mgh --ar1red r.mgh --fwhmvol v.mgh --fwhmvolmn v.dat --fwhmdat m.dat --sum s.sum --dat d.dat",
    // the mask from the mean, two trends out, farther neighbours
    "--i f.mgh --auto-mask .3 --out-mask m.mgh --detrend 2 --ar2 --arN 3 n.mgh --sum s.sum",
    // to a width: a search, in the mask and without
    "--i f.mgh --mask mask.mgh --to-fwhm 9 --to-fwhm-tol .02 --to-fwhm-file t.dat --o o.mgh --save-unmasked --sum s.sum",
    "--i short.mgh --to-fwhm 1",
    // each axis, the mixture of two Gaussians, the frames
    "--i f.mgh --fwhmc 4 --fwhms 7 --o o.mgh --save-detrended",
    "--i f.mgh --mask mask.mgh --fwhm 4 --g2 .7 12 --o o.mgh",
    "--i f.mgh --mask mask.mgh --fwhmf 3 --tr 2 --X x.mat --o o.mgh",
    // the squares, the mask turned round and eroded
    "--i short.mgh --sqr --mask mask.mgh --mask-inv --nerode 1 --out-mask m.mgh --nframesmin 3",
    // only smoothed
    "--so --fwhm 5 --inorm --i f.mgh --mask mask.mgh --o o.mgh",
    "--so --median 3 --i f.mgh --o o.mgh",
    "--so --mb-rad 2 20 --mb-tan 3 15 --i f.mgh --o o.mgh",
    // the blur without --smooth-only (FS-2075), --smooth-only without --o (FS-2077)
    "--mb-rad 2 20 --i f.mgh --o o.mgh",
    "--so --fwhm 4 --i f.mgh",
    // noise (FS-2074)
    "--synth-frames 11 --seed 53 --i f.mgh --o o.mgh --dat d.dat",
    // the sum of squares, the soap bubble
    "--i f.mgh --sum2 s.dat",
    "--soap short.mgh mask.mgh 3 o.mgh",
    // what the program refuses, or cannot write
    "",
    "--zzz",
    "--i few.mgh",
    "--i f.mgh --mask few.mgh --detrend 3",
    "--i f.mgh --ar1 no/a.mgh",
    "--i f.mgh --fwhmdat no/m.dat",
];

fn split(cases: &'static [&'static str]) -> &'static [&'static [&'static str]] {
    let v: Vec<&'static [&'static str]> = cases
        .iter()
        .map(|c| &*Box::leak(c.split_whitespace().collect::<Vec<_>>().into_boxed_slice()))
        .collect();
    Box::leak(v.into_boxed_slice())
}

/// What the report says of the run, the machine and the time.
fn mask(t: &str) -> String {
    const OWN: [&str; 8] = [
        "FREESURFER_HOME ",
        "cwd  ",
        "timestamp ",
        "sysname ",
        "hostname ",
        "machine ",
        "user  ",
        "seed  ",
    ];
    t.split_inclusive('\n')
        .filter(|l| !OWN.iter().any(|o| l.starts_with(o)))
        .collect()
}

/// A small pseudo-random integer of a voxel, 0 to `n - 1`.
fn jitter(x: i32, y: i32, z: i32, f: i32, n: i32) -> i32 {
    let k = x * 73 + y * 151 + z * 283 + f * 97 + x * y * 7 + y * z * f * 13 + x * f * f * 3;
    k % n
}

/// Whether a voxel lies in the head (a block with cut edges).
fn head(x: i32, y: i32, z: i32) -> bool {
    let (a, b, c) = ((2 * x - 11).abs(), (2 * y - 10).abs(), (2 * z - 9).abs());
    a < 11 && b < 10 && c < 9 && a + b + c < 20
}

/// The series: a level and noise that a voxel shares with its neighbours (jitters summed over a cube).
fn series(x: i32, y: i32, z: i32, f: i32) -> i32 {
    let mut s = 0;
    for k in 0..8 {
        s += jitter(x + k % 2, y + k / 2 % 2, z + k / 4, f + 1, 61);
    }
    s + if head(x, y, z) { 900 } else { 40 }
}

/// An MGH volume of coronal voxels of 2 x 2.5 x 3 mm: `float`s (type 3), 16-bit integers (4) or bytes (0).
fn mgh(n: i32, ty: i32, f: impl Fn(i32, i32, i32, i32) -> f32) -> Vec<u8> {
    let mut b = Vec::new();
    for v in [1, W, H, D, n, ty, 1] {
        b.extend_from_slice(&i32::to_be_bytes(v));
    }
    b.extend_from_slice(&1i16.to_be_bytes());
    let geometry: [f32; 15] = [
        2.0, 2.5, 3.0, -1.0, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 1.0, 0.0, 1.0, -2.0, 3.0,
    ];
    for v in geometry {
        b.extend_from_slice(&v.to_be_bytes());
    }
    b.resize(284, 0);
    for t in 0..n {
        for z in 0..D {
            for y in 0..H {
                for x in 0..W {
                    let v = f(x, y, z, t);
                    match ty {
                        3 => b.extend_from_slice(&v.to_be_bytes()),
                        4 => b.extend_from_slice(&(v as i16).to_be_bytes()),
                        _ => b.push(v as u8),
                    }
                }
            }
        }
    }
    // the repetition time (ms), the flip angle, the echo and inversion times
    for v in [2000.0f32, 0.0, 0.0, 0.0] {
        b.extend_from_slice(&v.to_be_bytes());
    }
    b
}

/// A MATLAB 4 matrix `X` of `float64`s: a constant, a line and a sawtooth.
fn regressors() -> Vec<u8> {
    let mut b = Vec::new();
    for v in [0, N, 3, 0, 2] {
        b.extend_from_slice(&i32::to_le_bytes(v));
    }
    b.extend_from_slice(b"X\0");
    for c in 0..3 {
        for t in 0..N {
            let v = [1, t, t % 4 - 1][c];
            b.extend_from_slice(&f64::from(v).to_le_bytes());
        }
    }
    b
}

fn inputs() -> Vec<(String, Vec<u8>)> {
    let level = |x: i32, y: i32, z: i32, f: i32| series(x, y, z, f) as f32;
    let volumes = [
        (
            "f.mgh",
            mgh(N, 3, move |x, y, z, f| level(x, y, z, f) * 0.25),
        ),
        ("short.mgh", mgh(N, 4, level)),
        ("few.mgh", mgh(3, 4, level)),
        (
            "mask.mgh",
            mgh(1, 0, |x, y, z, _| f32::from(u8::from(head(x, y, z)))),
        ),
        ("x.mat", regressors()),
        // (the home the harness names)
        ("home/none", Vec::new()),
    ];
    volumes
        .into_iter()
        .map(|(n, b)| (n.to_owned(), b))
        .collect()
}
