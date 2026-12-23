// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `gauss::mri_gaussian_smooth_in_place` gives the bytes of `conv::mri_gaussian_smooth` (the port of
//! `MRIgaussianSmoothNI` line by line): odd extents, one voxel along an axis, two frames, voxels of
//! other sizes, narrow and wide kernels (one so narrow that its weights are no numbers), zeros of both signs and very small values, values it hands
//! over (not a number, infinite, very large), a volume of bytes, at one and more threads and in every
//! width of vectors of this machine.

use larmorx_core::defects::UpstreamDefects;
use larmorx_core::wide;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_filter::conv::mri_gaussian_smooth;
use larmorx_freesurfer_filter::gauss::mri_gaussian_smooth_in_place;
use larmorx_freesurfer_mri::copy::mri_copy;
use larmorx_freesurfer_mri::mri::{MRI_FLOAT, MRI_UCHAR, Mri, mri_alloc_sequence};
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
        (64, 50, 34, 1),
    ];
    let mut compared = 0;
    for (k, &size) in sizes.iter().enumerate() {
        for (mtype, odd) in [
            (MRI_FLOAT, 0),
            (MRI_FLOAT, nan),
            (MRI_FLOAT, f32::NEG_INFINITY.to_bits()),
            (MRI_FLOAT, 3e30f32.to_bits()),
            (MRI_UCHAR, 0),
        ] {
            if k > 0 && odd != 0 {
                continue;
            }
            for std in [1e-25, 0.3, 1.7, 12.0] {
                let mut g = Globals::new(UpstreamDefects::Reproduce);
                let (mut o, mut e) = (Vec::new(), Vec::new());
                let mut src = volume(&mut g, size, mtype, odd);
                (src.vg.xsize, src.vg.ysize, src.vg.zsize) = (1.0, 0.75, 2.5);
                let copy = |g: &mut Globals| {
                    mri_copy(g, &mut Vec::new(), &mut Vec::new(), &src, None)
                        .expect("a copy")
                        .into_new()
                        .expect("a copy")
                };
                let mut want = copy(&mut g);
                mri_gaussian_smooth(&mut g, &mut o, &mut e, Pair::Same(&mut want), std, 1)
                    .expect("smoothed");
                for threads in [1, 3] {
                    for width in wide::widths() {
                        wide::limit(width);
                        g.threads = threads;
                        let mut got = copy(&mut g);
                        let done =
                            mri_gaussian_smooth_in_place(&mut g, &mut o, &mut e, &mut got, std, 1);
                        assert!(done.expect("smoothed"));
                        assert!(
                            got.chunk == want.chunk,
                            "{size:?} {mtype} {odd:x} {std} {threads} {width:?}"
                        );
                        compared += 1;
                    }
                }
            }
        }
    }
    wide::limit(wide::Width::Avx512);
    assert!(compared >= 88);
    // `norm` 0 is refused, as there
    let mut g = Globals::new(UpstreamDefects::Reproduce);
    let mut m = volume(&mut g, (4, 4, 4, 1), MRI_FLOAT, 0);
    let mut o = Vec::new();
    let done = mri_gaussian_smooth_in_place(&mut g, &mut o, &mut Vec::new(), &mut m, 1.0, 0);
    assert!(!done.expect("no failure"));
    assert!(!o.is_empty());
}
