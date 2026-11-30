// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `MRIconvolve1d` of a `float` source into a `float` destination on several threads (FreeSurfer
//! runs that loop on OpenMP's threads; relay 60 of track D): the destination's bytes are one
//! thread's for any count, on every axis, with NaNs and infinities (made from their bits) among the
//! voxels, a destination larger than the source, and more threads than slices. Also
//! `MRIconvolveGaussian`'s three passes.

use larmorx_core::defects::UpstreamDefects;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::ret::Ret;
use larmorx_freesurfer_filter::conv::{
    MRI_DEPTH, MRI_HEIGHT, MRI_WIDTH, mri_convolve_gaussian, mri_convolve1d, mri_gaussian1d,
};
use larmorx_freesurfer_mri::mri::{MRI_FLOAT, Mri, mri_alloc};
use larmorx_freesurfer_volume::arith::Pair;

/// A float volume of seeded values (plain integer arithmetic), with `special` a few of them NaNs
/// (quiet and signalling, both signs) and infinities by their bits.
fn volume(g: &mut Globals, w: i32, h: i32, d: i32, seed: u64, special: bool) -> Mri {
    let (mut o, mut e) = (Vec::new(), Vec::new());
    let mut m = mri_alloc(g, &mut o, &mut e, w, h, d, MRI_FLOAT).unwrap();
    let mut s = seed;
    let n = (w * h * d) as usize;
    let c = m.chunk.as_mut().unwrap();
    for i in 0..n {
        s = s
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        let r = (s >> 33) as u32;
        let bits = match if special { r % 97 } else { 99 } {
            0 => 0x7fc0_1234,
            1 => 0xff80_0001,
            2 => 0x7f80_0000,
            3 => 0xff80_0000,
            4 => 0x7fa0_0042,
            _ => ((r % 20_000) as f32 / 16.0 - 300.0).to_bits(),
        };
        c[4 * i..4 * i + 4].copy_from_slice(&bits.to_le_bytes());
    }
    m
}

fn floats_finite(b: &[u8]) -> bool {
    b.as_chunks::<4>()
        .0
        .iter()
        .all(|x| f32::from_le_bytes(*x).is_finite())
}

fn bytes(m: &Mri) -> Vec<u8> {
    m.chunk.as_ref().unwrap().clone()
}

#[test]
fn a_float_convolution_is_one_threads_on_any_count() {
    let k = [0.0625f32, 0.25, 0.375, 0.25, 0.0625];
    for (w, h, d, dw, dh, dd) in [
        (13, 9, 11, 13, 9, 11),
        (7, 5, 4, 9, 6, 5),
        (3, 2, 2, 3, 2, 2),
    ] {
        for axis in [MRI_WIDTH, MRI_HEIGHT, MRI_DEPTH] {
            let mut want = None;
            for threads in [1, 2, 3, 5, 16] {
                let mut g = Globals::new(UpstreamDefects::Reproduce);
                g.threads = threads;
                let src = volume(&mut g, w, h, d, 7 + axis as u64, true);
                let (mut o, mut e) = (Vec::new(), Vec::new());
                let mut dst = mri_alloc(&mut g, &mut o, &mut e, dw, dh, dd, MRI_FLOAT).unwrap();
                let r =
                    mri_convolve1d(&mut g, &mut o, &mut e, &src, Some(&mut dst), &k, axis, 0, 0)
                        .unwrap();
                assert!(matches!(r, Ret::Given));
                let got = (bytes(&dst), o, e);
                match &want {
                    None => want = Some(got),
                    Some(x) => assert!(
                        *x == got,
                        "{w}x{h}x{d} into {dw}x{dh}x{dd}, axis {axis}, {threads} threads"
                    ),
                }
            }
        }
    }
}

#[test]
fn a_gaussian_smoothing_is_one_threads_on_any_count() {
    let mut want = None;
    for threads in [1, 4, 7] {
        let mut g = Globals::new(UpstreamDefects::Fix);
        g.threads = threads;
        // no NaN: the kernel's 13 taps on each axis would carry one into most voxels
        let src = volume(&mut g, 12, 10, 9, 3, false);
        let kernel = mri_gaussian1d(&mut g, &mut Vec::new(), &mut Vec::new(), 1.5, 0).unwrap();
        let (mut o, mut e) = (Vec::new(), Vec::new());
        let m = mri_convolve_gaussian(&mut g, &mut o, &mut e, Pair::New(&src), &kernel)
            .unwrap()
            .unwrap_new();
        let got = bytes(&m);
        assert!(floats_finite(&got));
        match &want {
            None => want = Some(got),
            Some(x) => assert!(*x == got, "{threads} threads"),
        }
    }
}
