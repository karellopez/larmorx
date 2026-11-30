// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mriSoapBubbleFloat`'s passes on several threads (FreeSurfer runs them on OpenMP's threads;
//! relay 60 of track D): the volume and the number of passes (the stop at the largest change)
//! are one thread's for any count, on volumes of one and two frames, with a NaN among the
//! voxels (from its bits), a minimum change that stops the passes early, and more threads than
//! slices.

use larmorx_core::defects::UpstreamDefects;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_filter::norm::{CONTROL_MARKED, mri_soap_bubble};
use larmorx_freesurfer_mri::mri::{MRI_FLOAT, MRI_UCHAR, Mri, mri_alloc, mri_alloc_sequence};
use larmorx_freesurfer_volume::arith::Pair;

fn inputs(g: &mut Globals, w: i32, h: i32, d: i32, nf: i32, seed: u64) -> (Mri, Mri) {
    let (mut o, mut e) = (Vec::new(), Vec::new());
    let mut v = mri_alloc_sequence(g, &mut o, &mut e, w, h, d, MRI_FLOAT, nf).unwrap();
    let mut c = mri_alloc(g, &mut o, &mut e, w, h, d, MRI_UCHAR).unwrap();
    let mut s = seed;
    let n = (w * h * d) as usize;
    for i in 0..n * nf as usize {
        s = s
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        let r = (s >> 33) as u32;
        let bits = if i == 3 * n / 4 {
            0x7fc0_0123
        } else {
            ((r % 4096) as f32 / 8.0).to_bits()
        };
        v.chunk.as_mut().unwrap()[4 * i..4 * i + 4].copy_from_slice(&bits.to_le_bytes());
        if i < n && r.is_multiple_of(11) {
            c.chunk.as_mut().unwrap()[i] = CONTROL_MARKED as u8;
        }
    }
    (v, c)
}

#[test]
fn the_float_soap_bubble_is_one_threads_on_any_count() {
    for (w, h, d, nf, niter, min_change) in [
        (14, 11, 12, 1, 12, 0.0f32),
        (9, 8, 7, 2, 30, 0.5),
        (6, 5, 3, 1, 8, 1.0),
    ] {
        let mut want = None;
        for threads in [1, 2, 3, 5, 16] {
            let mut g = Globals::new(UpstreamDefects::Reproduce);
            g.threads = threads;
            let (mut v, c) = inputs(&mut g, w, h, d, nf, 11);
            let (mut o, mut e) = (Vec::new(), Vec::new());
            mri_soap_bubble(
                &mut g,
                &mut o,
                &mut e,
                Pair::Same(&mut v),
                &c,
                niter,
                min_change,
            )
            .unwrap();
            let got = (v.chunk.clone().unwrap(), o, e);
            match &want {
                None => want = Some(got),
                Some(x) => assert!(*x == got, "{w}x{h}x{d}x{nf}, {threads} threads"),
            }
        }
    }
}
