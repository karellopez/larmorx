// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `MRIgaussianSmoothNI` on several threads (FreeSurfer runs its three line loops on OpenMP's
//! threads; track C relay 54, for `mri_coreg`): the voxels' bytes are those of the one-thread loop
//! that multiplies each line through `MatrixMultiply` (the path the diagnostic lines take) for any
//! count, on every axis alone and all three, with NaNs and infinities (made from their bits) among
//! the voxels, two frames, odd extents, more threads than lines, a `uchar` volume (the values
//! rounded as `MRIsetVoxVal` rounds them) and the second Gaussian's mixture.

use larmorx_core::defects::UpstreamDefects;
use larmorx_freesurfer_core::diag::DIAG_VERBOSE;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::ret::Ret;
use larmorx_freesurfer_filter::conv::{Smni, mri_gaussian_smooth_ni};
use larmorx_freesurfer_mri::copy::mri_copy;
use larmorx_freesurfer_mri::mri::{MRI_FLOAT, MRI_UCHAR, Mri, mri_alloc_sequence};
use larmorx_freesurfer_volume::arith::Pair;

/// A volume of seeded values (plain integer arithmetic); a `float` one with a few NaNs (quiet and
/// signalling, both signs) and infinities by their bits.
fn volume(g: &mut Globals, (w, h, d, nf): (i32, i32, i32, i32), mtype: i32, seed: u64) -> Mri {
    let (mut o, mut e) = (Vec::new(), Vec::new());
    let mut m = mri_alloc_sequence(g, &mut o, &mut e, w, h, d, mtype, nf).unwrap();
    let mut s = seed;
    let n = (w * h * d * nf) as usize;
    let c = m.chunk.as_mut().unwrap();
    for i in 0..n {
        s = s
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        let r = (s >> 33) as u32;
        if mtype == MRI_UCHAR {
            c[i] = (r % 256) as u8;
            continue;
        }
        let bits = match r % 211 {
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

/// The volume smoothed in place with `threads` (`one`: the one-thread loop through
/// `MatrixMultiply`, which the diagnostic lines select).
fn smoothed(src: &Mri, std: (f64, f64, f64), smni: &Smni, threads: usize, one: bool) -> Vec<u8> {
    let mut g = Globals::new(UpstreamDefects::Reproduce);
    g.threads = threads;
    if one {
        g.gdiag_no = 1;
        g.gdiag |= DIAG_VERBOSE;
    }
    let (mut o, mut e) = (Vec::new(), Vec::new());
    let mut m = mri_copy(&mut g, &mut o, &mut e, src, None)
        .unwrap()
        .unwrap_new();
    let r = mri_gaussian_smooth_ni(
        &mut g,
        &mut o,
        &mut e,
        Pair::Same(&mut m),
        std.0,
        std.1,
        std.2,
        smni,
    )
    .unwrap();
    assert!(matches!(r, Ret::Given));
    m.chunk.unwrap()
}

#[test]
fn the_smoothing_is_one_threads_on_any_count() {
    let mixture = Smni {
        cw1: 0.75,
        cstd2: 3.0,
        rw1: 0.5,
        rstd2: 2.5,
        sw1: 0.9,
        sstd2: 4.0,
    };
    for (ext, mtype, seed) in [
        ((13, 9, 11, 1), MRI_FLOAT, 3u64),
        ((7, 5, 4, 2), MRI_FLOAT, 5),
        ((3, 2, 2, 1), MRI_FLOAT, 9),
        ((9, 6, 5, 1), MRI_UCHAR, 11),
    ] {
        let mut g = Globals::new(UpstreamDefects::Reproduce);
        let src = volume(&mut g, ext, mtype, seed);
        for std in [
            (2.0, 0.0, 0.0),
            (0.0, 1.5, 0.0),
            (0.0, 0.0, 2.5),
            (1.2, 2.0, 1.7),
        ] {
            for smni in [Smni::default(), mixture] {
                let want = smoothed(&src, std, &smni, 1, true);
                for threads in [1, 2, 3, 7, 32] {
                    let got = smoothed(&src, std, &smni, threads, false);
                    assert!(
                        got == want,
                        "{ext:?} type {mtype} std {std:?} {threads} threads"
                    );
                }
            }
        }
        // a float volume of NaNs and infinities keeps some of them
        if mtype == MRI_FLOAT {
            let b = smoothed(&src, (1.0, 1.0, 1.0), &Smni::default(), 4, false);
            assert!(
                b.as_chunks::<4>()
                    .0
                    .iter()
                    .any(|x| !f32::from_le_bytes(*x).is_finite())
            );
        }
    }
}
