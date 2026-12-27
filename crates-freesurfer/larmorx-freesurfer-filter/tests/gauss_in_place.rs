// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `MRIgaussianSmoothNI`'s fast way (the crate's `gauss.rs`) gives the bytes of its lines one by one
//! (the way the diagnostic lines take, `MatrixMultiply` for each line): odd extents, one voxel along
//! an axis, two frames, voxels of other sizes, narrow and wide kernels (one so narrow that its
//! weights are no numbers), one axis or two alone, the mixture of two Gaussians, zeros of both signs
//! and very small values, values the fast way refuses (not a number, infinite, very large), volumes
//! of bytes, short and unsigned short numbers up to their ends, at one and more threads and in every
//! width of vectors of this machine.

use larmorx_core::defects::UpstreamDefects;
use larmorx_core::wide;
use larmorx_freesurfer_core::diag::DIAG_VERBOSE;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_filter::conv::{Smni, mri_gaussian_smooth, mri_gaussian_smooth_ni};
use larmorx_freesurfer_mri::copy::mri_copy;
use larmorx_freesurfer_mri::mri::{
    MRI_FLOAT, MRI_SHORT, MRI_UCHAR, MRI_USHRT, Mri, mri_alloc_sequence,
};
use larmorx_freesurfer_volume::arith::Pair;

fn volume(g: &mut Globals, (w, h, d, nf): (i32, i32, i32, i32), mtype: i32, odd: u32) -> Mri {
    let (mut o, mut e) = (Vec::new(), Vec::new());
    let mut m = mri_alloc_sequence(g, &mut o, &mut e, w, h, d, mtype, nf).expect("a volume");
    let mut s = 20261223u64;
    let c = m.chunk.as_mut().expect("voxels");
    let mut next = || {
        s = s
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (s >> 33) as u32
    };
    if mtype == MRI_UCHAR {
        c.fill_with(|| next() as u8);
        return m;
    }
    if mtype != MRI_FLOAT {
        // blocks at both ends of the type's range (the clipping) among the others
        for (i, b) in c.as_chunks_mut::<2>().0.iter_mut().enumerate() {
            *b = match i / 23 % 5 {
                0 => i16::MIN.to_le_bytes(),
                1 => i16::MAX.to_le_bytes(),
                2 => [255, 255],
                _ => (next() as u16).to_le_bytes(),
            };
        }
        return m;
    }
    for (i, b) in c.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let r = next();
        let x = match r % 97 {
            0 => 0.0,
            1 => -0.0,
            2 => f32::from_bits(r % 4096),
            3 => -1e-38,
            4 => 9e24,
            _ => (r % 20_000) as f32 / 16.0 - 300.0,
        };
        *b = x.to_le_bytes();
        if odd != 0 && i == 40 {
            *b = odd.to_le_bytes();
        }
    }
    m
}

#[test]
fn the_bytes_are_those_of_the_lines_one_by_one() {
    let nan = 0x7fc0_1234;
    let sizes = [
        (17, 13, 11, 2),
        (40, 1, 9, 1),
        (1, 6, 33, 1),
        (33, 20, 14, 1),
    ];
    let mut compared = 0;
    for (k, &size) in sizes.iter().enumerate() {
        for (mtype, odd) in [
            (MRI_FLOAT, 0),
            (MRI_FLOAT, nan),
            (MRI_FLOAT, f32::NEG_INFINITY.to_bits()),
            (MRI_FLOAT, 3e30f32.to_bits()),
            (MRI_UCHAR, 0),
            (MRI_SHORT, 0),
            (MRI_USHRT, 0),
        ] {
            if k > 0 && (odd != 0 || mtype == MRI_USHRT) {
                continue;
            }
            let mixture = Smni {
                cw1: 0.75,
                cstd2: 3.0,
                rw1: 0.5,
                rstd2: 2.5,
                sw1: 0.9,
                sstd2: 4.0,
            };
            for (std, smni) in [
                ([1e-25; 3], Smni::default()),
                ([0.3; 3], Smni::default()),
                ([1.7; 3], Smni::default()),
                ([12.0; 3], Smni::default()),
                ([1.7, 0.0, 0.0], Smni::default()),
                ([0.0, 0.9, 2.0], Smni::default()),
                ([0.0, 0.0, 1.2], Smni::default()),
                ([1.2, 2.0, 0.0], mixture),
                ([1.2, 2.0, 1.7], mixture),
            ] {
                let mut g = Globals::new(UpstreamDefects::Reproduce);
                let (mut o, mut e) = (Vec::new(), Vec::new());
                let mut src = volume(&mut g, size, mtype, odd);
                (src.vg.xsize, src.vg.ysize, src.vg.zsize) = (1.0, 0.75, 2.5);
                let mut smoothed = |g: &mut Globals| {
                    let mut m = mri_copy(g, &mut o, &mut e, &src, None)
                        .expect("a copy")
                        .unwrap_new();
                    let p = Pair::Same(&mut m);
                    mri_gaussian_smooth_ni(g, &mut o, &mut e, p, std[0], std[1], std[2], &smni)
                        .expect("smoothed");
                    m.chunk
                };
                g.gdiag_no = 1;
                let diag = g.gdiag;
                g.gdiag |= DIAG_VERBOSE;
                let want = smoothed(&mut g);
                (g.gdiag_no, g.gdiag) = (0, diag);
                for threads in [1, 3] {
                    for width in wide::widths() {
                        wide::limit(width);
                        g.threads = threads;
                        assert!(
                            smoothed(&mut g) == want,
                            "{size:?} {mtype} {odd:x} {std:?} {threads} {width:?}"
                        );
                        compared += 1;
                    }
                }
            }
        }
    }
    wide::limit(wide::Width::Avx512);
    // (16 volumes, nine kernels, two numbers of threads, in each width the processor has: one on ARM)
    assert_eq!(compared, 16 * 9 * 2 * wide::widths().count());
    // `norm` 0 is refused, as there
    let mut g = Globals::new(UpstreamDefects::Reproduce);
    let mut m = volume(&mut g, (4, 4, 4, 1), MRI_FLOAT, 0);
    let mut o = Vec::new();
    let done = mri_gaussian_smooth(&mut g, &mut o, &mut Vec::new(), Pair::Same(&mut m), 1.0, 0);
    assert!(done.expect("no failure").is_null());
    assert!(!o.is_empty());
}

/// On many threads each takes fewer voxels side by side, so that the memory beside the volume stays
/// the same (`mri_convert --fwhm` on 32 threads needed three times FreeSurfer's): the same bytes.
#[test]
fn the_bytes_are_the_same_in_narrow_strips() {
    for size in [(40, 150, 9, 1), (41, 9, 150, 2)] {
        for mtype in [MRI_FLOAT, MRI_UCHAR] {
            let mut g = Globals::new(UpstreamDefects::Reproduce);
            let (mut o, mut e) = (Vec::new(), Vec::new());
            let src = volume(&mut g, size, mtype, 0);
            let mut smoothed = |diag: i32, threads: usize| {
                let mut m = mri_copy(&mut g, &mut o, &mut e, &src, None)
                    .expect("a copy")
                    .unwrap_new();
                (g.gdiag_no, g.threads) = (diag, threads);
                let p = Pair::Same(&mut m);
                mri_gaussian_smooth(&mut g, &mut o, &mut e, p, 1.7, 1).expect("smoothed");
                m.chunk
            };
            let want = smoothed(1, 1);
            for threads in [1, 64] {
                assert!(smoothed(0, threads) == want, "{size:?} {mtype} {threads}");
            }
        }
    }
}
