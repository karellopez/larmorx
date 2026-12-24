// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The searches' evaluation in columns and wide vectors (`mri_em_register::grid`, relay 83 of track
//! C) against the samples one by one (`mean_log_p_pure`): the same means to the bit and the same
//! last voxels, in every vector the machine has, for counts around the blocks' and the sum's
//! ranges, bytes and floats, transforms that leave some or every sample outside, a variance of 0, a
//! mean that is not a number, and a coordinate past an `int`.

use larmorx_core::defects::UpstreamDefects;
use larmorx_core::math::Libm;
use larmorx_core::wide;
use larmorx_freesurfer_atlas::mri_em_register::grid::{Points, Volume, scan, scan_at};
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_gca::samples::{GcaSample, VoxelReader, mean_log_p_pure};
use larmorx_freesurfer_mri::mri::{MRI_FLOAT, MRI_UCHAR, mri_alloc};
use larmorx_freesurfer_mri::voxel::mri_set_vox_val;

/// A seeded generator of whole numbers below `n`.
struct Seeded(u64);

impl Seeded {
    fn below(&mut self, n: u64) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (self.0 >> 33) % n
    }
}

fn samples(n: usize, x: &mut Seeded, libm: &Libm) -> Vec<GcaSample> {
    (0..n)
        .map(|k| {
            let mut s = GcaSample {
                xp: x.below(20) as i32,
                yp: x.below(20) as i32,
                zp: x.below(20) as i32,
                label: 2,
                prior: 1.0,
                prior_log: -(x.below(300) as f64) / 128.0,
                covars: vec![if k % 97 == 5 {
                    0.0
                } else {
                    (x.below(900) + 1) as f32 / 8.0
                }]
                .into(),
                means: vec![if k % 101 == 7 {
                    f32::from_bits(0x7fc0_0000)
                } else {
                    x.below(1000) as f32 / 8.0
                }]
                .into(),
                log_p: 0.0,
                x: 0,
                y: 0,
                z: 0,
                tissue_class: 0,
                nlsd: None,
            };
            if k % 2 == 0 {
                s.prepare(libm);
            }
            s
        })
        .collect()
}

#[test]
fn the_columns_give_the_same_bits() {
    let mut x = Seeded(5);
    let mut g = Globals::new(UpstreamDefects::Fix);
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let libm = Libm::quiet(UpstreamDefects::Fix);
    let mut compared = 0;
    for kind in [MRI_UCHAR, MRI_FLOAT] {
        let mut mri = mri_alloc(&mut g, &mut out, &mut err, 19, 17, 21, kind).unwrap();
        for z in 0..21 {
            for y in 0..17 {
                for i in 0..19 {
                    let v = x.below(256) as f32;
                    mri_set_vox_val(&mut g, &mut err, &mut mri, i, y, z, 0, v, 0).unwrap();
                }
            }
        }
        let reader = VoxelReader::new(&mri).unwrap();
        for n in [1usize, 7, 63, 64, 65, 127, 128, 129, 300, 1001] {
            let mut gcas = samples(n, &mut x, &libm);
            if n == 300 {
                // (without the odd samples, whose means are no numbers)
                for s in &mut gcas {
                    if !s.means[0].is_finite() || s.covars[0] == 0.0 {
                        (s.means[0], s.covars[0], s.nlsd) = (40.0, 2.0, None);
                    }
                }
            }
            let mut rows: Vec<[[f32; 4]; 4]> = (0..12)
                .map(|k| {
                    let mut e = |s: f32| (x.below(65) as f32 - 32.0) / 256.0 * s;
                    let far = if k % 4 == 3 { 40.0 } else { 6.0 };
                    let mut m = [[0f32; 4]; 4];
                    for (r, row) in m.iter_mut().enumerate().take(3) {
                        for (c, v) in row.iter_mut().enumerate() {
                            *v = match c {
                                3 => e(far * 8.0),
                                c if c == r => 0.8 + e(1.0),
                                _ => e(1.0),
                            };
                        }
                    }
                    m[3][3] = 1.0;
                    m
                })
                .collect();
            for whole in [true, false] {
                if !whole {
                    // the last but one's coordinates pass an int
                    rows[10][1][3] = 3e9;
                }
                let mut last = vec![None; n];
                let one: Option<Vec<f32>> = rows
                    .iter()
                    .map(|r| mean_log_p_pure(&gcas, r, &reader, &mri, 4.0, &libm, &mut last))
                    .collect();
                assert_eq!(one.is_some(), whole);
                let points = Points::new(&gcas, &libm);
                let volume = Volume::new(&mri).unwrap();
                for w in wide::widths() {
                    let many = scan_at(w, &points, volume, 4.0, &rows);
                    let Some(one) = &one else {
                        assert!(many.is_none(), "{w:?}");
                        continue;
                    };
                    let (means, voxels) = many.expect("whole coordinates");
                    let same =
                        |a: f32, b: f32| a.to_bits() == b.to_bits() || (a.is_nan() && b.is_nan());
                    assert!(
                        one.iter().zip(&means).all(|(a, b)| same(*a, *b)),
                        "{w:?} {n}"
                    );
                    assert_eq!(last, voxels, "{w:?} {n}");
                    compared += means.iter().filter(|m| m.is_finite()).count();
                }
                assert_eq!(scan(&points, volume, 4.0, &rows).is_some(), whole);
            }
        }
    }
    // (of the 240 means at whole coordinates, in every vector the machine has: ARM's has one)
    assert_eq!(compared, 110 * wide::widths().count());
}
