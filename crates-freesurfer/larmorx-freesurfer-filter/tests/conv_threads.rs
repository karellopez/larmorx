// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `MRIconvolve1d` of a `float` source into a `float` destination on several threads (FreeSurfer
//! runs that loop on OpenMP's threads; relay 60 of track D): the destination's bytes are one
//! thread's for any count, on every axis, with NaNs and infinities (made from their bits) among the
//! voxels, a destination larger than the source, and more threads than slices. Also
//! `MRIconvolveGaussian`'s three passes; and (track F relay 6) every type of voxels and result, with
//! few and many weights, against the sums written out one by one, in every width of vectors.

use larmorx_core::defects::UpstreamDefects;
use larmorx_core::wide;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::ret::Ret;
use larmorx_freesurfer_filter::conv::{
    MRI_DEPTH, MRI_HEIGHT, MRI_WIDTH, mri_convolve_gaussian, mri_convolve1d, mri_gaussian1d,
};
use larmorx_freesurfer_mri::mri::{MRI_FLOAT, MRI_INT, MRI_SHORT, MRI_UCHAR, Mri, mri_alloc};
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

/// A volume of whole numbers of the type, or `float`s, and its voxels as `float`s.
fn numbers(g: &mut Globals, (w, h, d): (i32, i32, i32), mtype: i32) -> (Mri, Vec<f32>) {
    let mut m = mri_alloc(g, &mut Vec::new(), &mut Vec::new(), w, h, d, mtype).unwrap();
    let mut s = 11u64;
    let c = m.chunk.as_mut().unwrap();
    let size = c.len() / (w * h * d) as usize;
    let values = c
        .chunks_exact_mut(size)
        .map(|b| {
            s = s
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            let r = (s >> 33) as u32;
            match mtype {
                MRI_UCHAR => b[0] = r as u8,
                MRI_SHORT => b.copy_from_slice(&(r as i16).to_le_bytes()),
                MRI_INT => b.copy_from_slice(&((r % 2_000_000) as i32 - 999_999).to_le_bytes()),
                _ => b.copy_from_slice(&((r % 20_000) as f32 / 7.0 - 1e3).to_le_bytes()),
            }
            match *b {
                [v] => f32::from(v),
                [a, b] => f32::from(i16::from_le_bytes([a, b])),
                [a, b, c, d] if mtype == MRI_INT => i32::from_le_bytes([a, b, c, d]) as f32,
                [a, b, c, d] => f32::from_le_bytes([a, b, c, d]),
                _ => unreachable!("a voxel of {size} bytes"),
            }
        })
        .collect();
    (m, values)
}

#[test]
fn every_types_sums_are_those_written_out_one_by_one() {
    let axes = [MRI_WIDTH, MRI_HEIGHT, MRI_DEPTH];
    let pairs = [
        (MRI_FLOAT, MRI_FLOAT),
        (MRI_UCHAR, MRI_FLOAT),
        (MRI_SHORT, MRI_FLOAT),
        (MRI_INT, MRI_FLOAT),
        (MRI_UCHAR, MRI_UCHAR),
        (MRI_SHORT, MRI_SHORT),
        (MRI_INT, MRI_INT),
    ];
    for (w, h, d) in [(19, 21, 18), (5, 3, 2)] {
        for (from, to) in pairs {
            // (by default: an integer source repeats its edge voxel, as the others)
            let mut g = Globals::new(UpstreamDefects::Fix);
            let (src, v) = numbers(&mut g, (w, h, d), from);
            for n in [1, 4, 9, 18, 33] {
                let k: Vec<f32> = (0..n).map(|i| (3 + i * 5 % 7) as f32 / 211.0).collect();
                for axis in axes {
                    let voxel = |x: i32, y: i32, z: i32| {
                        let sum = k.iter().zip(-(n / 2)..).fold(0.0f32, |sum, (&k, j)| {
                            let (mut x, mut y, mut z) = (x, y, z);
                            match axis {
                                MRI_WIDTH => x = (x + j).clamp(0, w - 1),
                                MRI_HEIGHT => y = (y + j).clamp(0, h - 1),
                                _ => z = (z + j).clamp(0, d - 1),
                            }
                            sum + v[((z * h + y) * w + x) as usize] * k
                        });
                        let whole = (f64::from(sum) + if sum < 0.0 { -0.5 } else { 0.5 }) as i32;
                        match to {
                            MRI_FLOAT => sum.to_le_bytes().to_vec(),
                            MRI_UCHAR => vec![whole as u8],
                            MRI_SHORT => (whole as i16).to_le_bytes().to_vec(),
                            _ => whole.to_le_bytes().to_vec(),
                        }
                    };
                    let want: Vec<u8> = (0..d)
                        .flat_map(|z| (0..h).flat_map(move |y| (0..w).map(move |x| (x, y, z))))
                        .flat_map(|(x, y, z)| voxel(x, y, z))
                        .collect();
                    for (threads, width) in [1, 4]
                        .into_iter()
                        .flat_map(|t| wide::widths().map(move |b| (t, b)))
                    {
                        wide::limit(width);
                        g.threads = threads;
                        let (mut o, mut e) = (Vec::new(), Vec::new());
                        let mut dst = mri_alloc(&mut g, &mut o, &mut e, w, h, d, to).unwrap();
                        mri_convolve1d(
                            &mut g,
                            &mut o,
                            &mut e,
                            &src,
                            Some(&mut dst),
                            &k,
                            axis,
                            0,
                            0,
                        )
                        .unwrap();
                        assert!(
                            bytes(&dst) == want,
                            "{w}x{h}x{d} {from} into {to}, {n} weights, axis {axis}, {threads} threads, {width:?}"
                        );
                    }
                }
            }
        }
    }
    wide::limit(wide::Width::Avx512);
}
