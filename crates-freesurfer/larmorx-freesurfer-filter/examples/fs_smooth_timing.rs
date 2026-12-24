// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! How long the two Gaussian smoothers take on a made-up volume, with the SHA-256 of what they
//! give, to compare two builds (track F relay 6): `fs_smooth_timing [n] [threads] [rounds]`,
//! a volume of `n`^3 voxels (256), `float`, `uchar` and `short`, smoothed in place by
//! `MRIgaussianSmooth` (standard deviations 1.7 and 4 voxels) and by `MRIconvolveGaussian` with
//! `MRIgaussian1d`'s kernel (sigma 1 and 8: 9 and 65 weights); the fastest of the rounds.

use std::time::Instant;

use larmorx_core::defects::UpstreamDefects;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_filter::conv::{mri_convolve_gaussian, mri_gaussian_smooth, mri_gaussian1d};
use larmorx_freesurfer_mri::mri::{MRI_FLOAT, MRI_SHORT, MRI_UCHAR, Mri, mri_alloc_sequence};
use larmorx_freesurfer_volume::arith::Pair;
use sha2::{Digest, Sha256};

fn volume(g: &mut Globals, n: i32, mtype: i32) -> Mri {
    let mut m = mri_alloc_sequence(g, &mut Vec::new(), &mut Vec::new(), n, n, n, mtype, 1)
        .expect("a volume");
    let mut s = 20261223u64;
    let mut next = || {
        s = s
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (s >> 33) as u32
    };
    let c = m.chunk.as_mut().expect("voxels");
    match mtype {
        MRI_UCHAR => c.fill_with(|| next() as u8),
        MRI_SHORT => {
            for b in c.as_chunks_mut::<2>().0 {
                *b = ((next() % 4096) as i16 - 96).to_le_bytes();
            }
        }
        _ => {
            for b in c.as_chunks_mut::<4>().0 {
                *b = ((next() % 20_000) as f32 / 16.0 - 300.0).to_le_bytes();
            }
        }
    }
    m
}

fn main() {
    let a: Vec<usize> = std::env::args()
        .skip(1)
        .map(|x| x.parse().expect("a number"))
        .collect();
    let at = |k: usize, or: usize| a.get(k).copied().unwrap_or(or);
    let (n, threads, rounds) = (at(0, 256), at(1, 1), at(2, 3));
    for (name, mtype) in [
        ("float", MRI_FLOAT),
        ("uchar", MRI_UCHAR),
        ("short", MRI_SHORT),
    ] {
        for (what, sigma) in [
            ("smooth", 1.7f32),
            ("smooth", 4.0),
            ("convolve", 1.0),
            ("convolve", 8.0),
        ] {
            let (mut best, mut hash) = (f64::MAX, String::new());
            for _ in 0..rounds {
                let mut g = Globals::new(UpstreamDefects::Fix);
                g.threads = threads;
                let (mut o, mut e) = (Vec::new(), Vec::new());
                let mut m = volume(&mut g, n as i32, mtype);
                let k = mri_gaussian1d(&mut g, &mut o, &mut e, sigma, 100).expect("a kernel");
                let t = Instant::now();
                if what == "smooth" {
                    mri_gaussian_smooth(
                        &mut g,
                        &mut o,
                        &mut e,
                        Pair::Same(&mut m),
                        sigma.into(),
                        1,
                    )
                    .expect("smoothed");
                } else {
                    mri_convolve_gaussian(&mut g, &mut o, &mut e, Pair::Same(&mut m), &k)
                        .expect("smoothed");
                }
                best = best.min(t.elapsed().as_secs_f64());
                hash = Sha256::digest(m.chunk.as_ref().expect("voxels"))[..8]
                    .iter()
                    .map(|b| format!("{b:02x}"))
                    .collect();
            }
            println!("{name} {what} {sigma} t{threads}: {best:.3} s {hash}");
        }
    }
}
