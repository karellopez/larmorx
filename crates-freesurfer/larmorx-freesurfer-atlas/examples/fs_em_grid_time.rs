// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The time of one sample of `mri_em_register`'s searches (relay 83 of track C): one by one
//! (`mean_log_p_pure`), then in columns (`mri_em_register::grid`) in each vector the machine has, on
//! 3,000 seeded samples at 2,000 transforms near the identity in a volume of 256^3 bytes.
//!
//! `cargo run --release -p larmorx-freesurfer-atlas --example fs_em_grid_time`

use std::time::Instant;

use larmorx_core::defects::UpstreamDefects;
use larmorx_core::math::Libm;
use larmorx_core::wide;
use larmorx_freesurfer_atlas::mri_em_register::grid::{Points, Volume, scan_at};
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_gca::samples::{GcaSample, VoxelReader, mean_log_p_pure};
use larmorx_freesurfer_mri::mri::{MRI_UCHAR, mri_alloc};

fn main() {
    let mut z = 7u64;
    let mut below = |n: u64| {
        z = z
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (z >> 33) % n
    };
    let mut g = Globals::new(UpstreamDefects::Fix);
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let libm = Libm::quiet(UpstreamDefects::Fix);
    let mut mri =
        mri_alloc(&mut g, &mut out, &mut err, 256, 256, 256, MRI_UCHAR).expect("a volume");
    for b in mri.chunk.as_deref_mut().expect("its voxels") {
        *b = below(256) as u8;
    }
    let mut gcas: Vec<GcaSample> = (0..3000)
        .map(|k| GcaSample {
            xp: k / 8,
            yp: 30 + below(196) as i32,
            zp: 30 + below(196) as i32,
            label: 2,
            prior: 1.0,
            prior_log: -(below(300) as f64) / 128.0,
            covars: vec![(below(900) + 8) as f32 / 8.0].into(),
            means: vec![below(1000) as f32 / 8.0].into(),
            log_p: 0.0,
            x: 0,
            y: 0,
            z: 0,
            tissue_class: 0,
            nlsd: None,
        })
        .collect();
    gcas.iter_mut().for_each(|s| s.prepare(&libm));
    let spread: f32 = std::env::args()
        .nth(1)
        .map_or(1.0, |a| a.parse().expect("a number"));
    let rows: Vec<[[f32; 4]; 4]> = (0..2000)
        .map(|_| {
            let mut e = |s: f32| (below(65) as f32 - 32.0) / 4096.0 * s * spread;
            let mut m = [[0f32; 4]; 4];
            for (r, row) in m.iter_mut().enumerate().take(3) {
                for (c, v) in row.iter_mut().enumerate() {
                    *v = match c {
                        3 => 12.0 + e(400.0),
                        c if c == r => 0.6 + e(1.0),
                        _ => e(1.0),
                    };
                }
            }
            m[3][3] = 1.0;
            m
        })
        .collect();
    let each = (rows.len() * gcas.len()) as f64;
    let reader = VoxelReader::new(&mri).expect("bytes");
    let mut last = vec![None; gcas.len()];
    let t = Instant::now();
    let one: Vec<f32> = rows
        .iter()
        .map(|r| mean_log_p_pure(&gcas, r, &reader, &mri, 4.0, &libm, &mut last).expect("whole"))
        .collect();
    println!(
        "one by one      {:6.2} ns",
        t.elapsed().as_nanos() as f64 / each
    );
    let points = Points::new(&gcas, &libm);
    let volume = Volume::new(&mri).expect("bytes");
    for w in wide::widths() {
        // (the least of some: other work runs on the machine)
        let mut least = f64::INFINITY;
        for _ in 0..15 {
            let t = Instant::now();
            let (many, _) = scan_at(w, &points, volume, 4.0, &rows).expect("whole");
            least = least.min(t.elapsed().as_nanos() as f64 / each);
            assert!(
                one.iter()
                    .zip(&many)
                    .all(|(a, b)| a.to_bits() == b.to_bits())
            );
        }
        println!("{w:<15?} {least:6.2} ns");
    }
}
