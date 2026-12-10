// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The samples' log probability (`GCAcomputeLogSampleProbability`, track C's relay 57) on several
//! threads gives one thread's bits (the user's rule of 2026-11-30), and the evaluation that leaves
//! the samples untouched (`mean_log_p_pure`, the searches' grid points) gives the same mean and the
//! same voxels: a small atlas written as `GCAwrite` writes one, a volume of integer arithmetic.

use std::io::Write;

use larmorx_core::defects::UpstreamDefects;
use larmorx_core::math::Libm;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::matrix::Matrix;
use larmorx_freesurfer_gca::read::gca_read;
use larmorx_freesurfer_gca::samples::{
    LogProbability, VoxelReader, gca_find_all_samples, mean_log_p_pure, prior_to_source_matrix,
    prior_to_template_matrix,
};
use larmorx_freesurfer_mri::mri::{MRI_UCHAR, mri_alloc};
use larmorx_freesurfer_mri::voxel::mri_set_vox_val;

const FILE_TAG: i32 = 0xab2c;

/// An atlas file of version 5 (no neighbour statistics): prior grid 8^3 (spacing 2), node grid
/// 4^3 (spacing 4) over a 16^3 volume of 1 mm, two classes per node, two labels per prior point.
fn atlas_bytes() -> Vec<u8> {
    let mut d = Vec::new();
    let i = |d: &mut Vec<u8>, v: i32| d.extend_from_slice(&v.to_be_bytes());
    let f = |d: &mut Vec<u8>, v: f32| d.extend_from_slice(&v.to_be_bytes());
    f(&mut d, 5.0);
    f(&mut d, 2.0);
    f(&mut d, 4.0);
    for v in [8, 8, 8, 4, 4, 4, 1, 1] {
        i(&mut d, v);
    }
    for x in 0..4 {
        for y in 0..4 {
            for z in 0..4 {
                i(&mut d, 2);
                i(&mut d, 20);
                for (k, label) in [2, 3].into_iter().enumerate() {
                    i(&mut d, label);
                    f(&mut d, (100 - 35 * k as i32 + 3 * x - 2 * y + z) as f32);
                    f(&mut d, (16 + 5 * k as i32 + x + y) as f32);
                }
            }
        }
    }
    for x in 0..8 {
        for y in 0..8 {
            for z in 0..8 {
                i(&mut d, 2);
                i(&mut d, 20);
                let p = ((x * 7 + y * 3 + z * 5) % 9 + 1) as f32 / 10.0;
                i(&mut d, 2);
                f(&mut d, p);
                i(&mut d, 3);
                f(&mut d, 1.0 - p);
            }
        }
    }
    i(&mut d, FILE_TAG);
    i(&mut d, 3);
    for v in [-1.0, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0] {
        f(&mut d, v);
    }
    for v in [16, 16, 16] {
        i(&mut d, v);
    }
    for _ in 0..3 {
        f(&mut d, 1.0);
    }
    d
}

#[test]
fn threads_give_one_threads_bits() {
    let dir = tempfile::tempdir().unwrap();
    let name = dir.path().join("small.gca");
    std::fs::File::create(&name)
        .unwrap()
        .write_all(&atlas_bytes())
        .unwrap();
    let mut g = Globals::new(UpstreamDefects::Reproduce);
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let gca = gca_read(&mut g, &mut out, &mut err, None, &name.to_string_lossy())
        .unwrap()
        .expect("the atlas");
    let libm = Libm::quiet(UpstreamDefects::Reproduce);
    let mut gcas = gca_find_all_samples(&mut g, &mut out, &mut err, &libm, &gca, None, 1).unwrap();
    assert!(gcas.len() > 300, "{} samples", gcas.len());
    let mut mri = mri_alloc(&mut g, &mut out, &mut err, 16, 16, 16, MRI_UCHAR).unwrap();
    for z in 0..16 {
        for y in 0..16 {
            for x in 0..16 {
                let v = ((x * 37 + y * 11 + z * 23) % 90 + 40) as f32;
                mri_set_vox_val(&mut g, &mut err, &mut mri, x, y, z, 0, v, 0).unwrap();
            }
        }
    }
    let p2t = prior_to_template_matrix(&mut g, &mut out, &mut err, &gca).unwrap();
    // a transform's inverse: a small rotation-like matrix with a shift (some samples fall outside)
    let inv = Matrix::from_rows(&[
        vec![0.98, 0.05, -0.02, 1.5],
        vec![-0.04, 1.02, 0.03, -2.25],
        vec![0.01, -0.03, 0.97, 0.75],
        vec![0.0, 0.0, 0.0, 1.0],
    ]);
    let run = |threads: usize, gcas: &mut Vec<_>, g: &mut Globals| {
        let lp = LogProbability {
            p2t: p2t.clone(),
            threads,
            libm: &libm,
        };
        let (mut o, mut e) = (Vec::new(), Vec::new());
        lp.compute(g, &mut o, &mut e, &gca, gcas, &mri, &inv, 6.0)
            .unwrap()
    };
    let mut one = gcas.clone();
    let v1 = run(1, &mut one, &mut g);
    for threads in [2, 3, 7] {
        let mut many = gcas.clone();
        let vn = run(threads, &mut many, &mut g);
        assert_eq!(v1.to_bits(), vn.to_bits(), "{threads} threads");
        for (a, b) in one.iter().zip(&many) {
            assert_eq!(
                (a.x, a.y, a.z, a.log_p.to_bits()),
                (b.x, b.y, b.z, b.log_p.to_bits())
            );
        }
    }
    // the untouched evaluation: the same mean, the same voxels
    let m = prior_to_source_matrix(&mut g, &mut out, &mut err, &inv, &p2t).unwrap();
    let rows = larmorx_freesurfer_core::matrix::rows4x4(&m).unwrap();
    let reader = VoxelReader::new(&mri).unwrap();
    let mut last = vec![None; gcas.len()];
    let vp = mean_log_p_pure(&gcas, &rows, &reader, &mri, 6.0, &libm, &mut last).unwrap();
    assert_eq!(v1.to_bits(), vp.to_bits());
    let mut outside = 0;
    for (s, l) in one.iter().zip(&last) {
        match l {
            Some([x, y, z]) => assert_eq!((s.x, s.y, s.z), (*x, *y, *z)),
            None => outside += 1,
        }
    }
    assert!(outside > 0, "some samples fall outside the volume");
    gcas.clear();
}
