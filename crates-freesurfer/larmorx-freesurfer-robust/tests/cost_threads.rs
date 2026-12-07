// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The Powell registration's costs on several threads (track C relay 55, the user's rule of
//! 2026-11-30): least squares, absolute differences, Tukey's biweight, the normalised correlation,
//! its local form, the SB cost and the mapped images give the one-thread answer bit for bit at 2,
//! 3 and 8 threads, on byte images made with integer arithmetic (sizes that are not multiples of
//! the thread counts, two frames, transforms that leave part of the grid outside an image, whole
//! coordinates, a subsampling of 2, a coordinate past the byte sampler's range, a float image
//! that has no byte sampler); and the one-thread answers' SHA-256 recorded on Linux x64.

use larmorx_core::defects::UpstreamDefects;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_mri::mri::{MRI_FLOAT, MRI_UCHAR, Mri, mri_alloc_sequence};
use larmorx_freesurfer_robust::costs::{
    abs_diff, least_squares, local_ncc, map_mri, ncc, sb_cost, tukey_biweight,
};
use larmorx_freesurfer_robust::debug::Cout;
use sha2::{Digest, Sha256};

type Mat4 = [[f64; 4]; 4];

/// A byte (or float) image of seeded values: a smooth ramp plus noise, so the correlations vary.
fn image((w, h, d, nf, seed, mtype): Img) -> Mri {
    let mut g = Globals::new(UpstreamDefects::Fix);
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let mut m = mri_alloc_sequence(&mut g, &mut out, &mut err, w, h, d, mtype, nf).expect("image");
    let mut x = seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1;
    let c = m.chunk.as_mut().expect("voxels");
    let per = if mtype == MRI_FLOAT { 4 } else { 1 };
    let n = c.len() / per;
    for i in 0..n {
        x = x
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        let ramp = ((i % w as usize) * 3 + (i / (w as usize * h as usize)) * 2) as u64;
        let v = ((x >> 59) + ramp) % 256;
        if mtype == MRI_FLOAT {
            c[4 * i..4 * i + 4].copy_from_slice(&(v as f32).to_le_bytes());
        } else {
            c[i] = v as u8;
        }
    }
    m
}

/// A rotation about z by a cosine of `c` (the sine from `s`), then a shift.
fn rot(c: f64, s: f64, t: [f64; 3]) -> Mat4 {
    [
        [c, -s, 0.0, t[0]],
        [s, c, 0.0, t[1]],
        [0.0, 0.0, 1.0, t[2]],
        [0.0, 0.0, 0.0, 1.0],
    ]
}

/// Every cost (and both mapped images) of one pair, as bits, on `threads` threads.
fn costs_on(threads: usize, pair: &Pair) -> Vec<u64> {
    let mut g = Globals::new(UpstreamDefects::Reproduce);
    g.threads = threads;
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let (mut s, mut t) = (image(pair.0), image(pair.1));
    let (msi, mti, d) = (&pair.2, &pair.3, pair.4);
    let mut v = vec![
        least_squares(&mut g, &mut err, &mut s, &mut t, msi, mti, d, 1.1, 0.9).to_bits(),
        abs_diff(&mut g, &mut err, &mut s, &mut t, msi, mti, d, 0.8, 1.2).to_bits(),
        tukey_biweight(&mut g, &mut err, &mut s, &mut t, msi, mti, d, 4.6851).to_bits(),
        ncc(&mut g, &mut out, &mut err, &mut s, &mut t, msi, mti, d)
            .expect("ncc")
            .to_bits(),
        local_ncc(
            &mut g,
            &mut out,
            &mut err,
            &mut s,
            &mut t,
            msi,
            mti,
            [5, 5, 5],
            Cout::default(),
        )
        .expect("local ncc")
        .to_bits(),
    ];
    if s.nframes == 1 && s.vg.width == t.vg.width && s.vg.height == t.vg.height {
        v.push(
            sb_cost(&mut g, &mut out, &mut err, &s, &t, msi, mti, d)
                .expect("sb")
                .to_bits(),
        );
    }
    for (m, mi) in [(&s, msi), (&t, mti)] {
        let mapped = map_mri(&mut g, &mut out, &mut err, m, mi, d).expect("map");
        let mut h = Sha256::new();
        h.update(mapped.chunk.as_deref().unwrap_or(&[]));
        v.extend(
            h.finalize()
                .chunks(8)
                .map(|b| u64::from_le_bytes(b.try_into().expect("8 bytes"))),
        );
    }
    v.push(g.notices.as_slice().len() as u64);
    v.push(out.len() as u64 + ((err.len() as u64) << 32));
    v
}

/// An image: width, height, depth, frames, seed, type.
type Img = (i32, i32, i32, i32, u64, i32);

/// A pair: source, target, msi, mti, subsampling.
type Pair = (Img, Img, Mat4, Mat4, [i32; 3]);

/// The pairs.
fn pairs() -> Vec<Pair> {
    let (c, s) = (0.996, 0.089_353_231_7);
    let id = rot(1.0, 0.0, [0.0, 0.0, 0.0]);
    vec![
        // a small rotation each way, the target's grid partly outside the source
        (
            (23, 19, 21, 1, 1, MRI_UCHAR),
            (23, 19, 21, 1, 2, MRI_UCHAR),
            rot(c, s, [1.3, -0.7, 0.25]),
            rot(c, -s, [-1.1, 0.6, -0.35]),
            [1, 1, 1],
        ),
        // two frames, other extents, a subsampling of 2
        (
            (31, 26, 29, 2, 3, MRI_UCHAR),
            (27, 26, 25, 2, 4, MRI_UCHAR),
            rot(c, s, [2.5, 0.5, -1.75]),
            id,
            [2, 2, 2],
        ),
        // whole coordinates (a shift by whole voxels)
        (
            (24, 24, 24, 1, 5, MRI_UCHAR),
            (24, 24, 24, 1, 6, MRI_UCHAR),
            rot(1.0, 0.0, [2.0, -1.0, 3.0]),
            id,
            [1, 1, 1],
        ),
        // a coordinate past the byte sampler's range: the general sampler (outside)
        (
            (20, 21, 22, 1, 7, MRI_UCHAR),
            (20, 21, 22, 1, 8, MRI_UCHAR),
            rot(c, s, [0.5, 0.5, 2.0e9]),
            id,
            [1, 1, 1],
        ),
        // a float source: no byte sampler
        (
            (22, 20, 21, 1, 9, MRI_FLOAT),
            (22, 20, 21, 1, 10, MRI_UCHAR),
            rot(c, s, [0.3, -0.2, 0.1]),
            id,
            [1, 1, 1],
        ),
    ]
}

/// Recorded 2026-12-07 (track C relay 55) on Linux x64 from the one-thread answers.
const ONE_THREAD_SHA256: &str = "cae8c888f71176d71d56d5a10a85fd48af4824ce1acdad7b77da5bbfabcb4329";

#[test]
fn every_cost_gives_the_one_thread_answer_on_more_threads() {
    let mut h = Sha256::new();
    for (k, pair) in pairs().iter().enumerate() {
        let one = costs_on(1, pair);
        for n in [2, 3, 8] {
            assert_eq!(costs_on(n, pair), one, "pair {k} on {n} threads");
        }
        for v in &one {
            h.update(v.to_le_bytes());
        }
    }
    let got: String = h.finalize().iter().map(|b| format!("{b:02x}")).collect();
    assert_eq!(got, ONE_THREAD_SHA256);
}
