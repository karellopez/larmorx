// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `MRIbuildVoronoiDiagram` of a `float` volume grown layer by layer from its frontier, on one and on
//! several threads (relay 82 of track D), against FreeSurfer's own scans of the whole volume for every
//! layer, which an `int` control volume takes: the same voxels' bits, for scattered control
//! voxels, for one in a corner, for whole slices of them, for none and for every one.

use larmorx_core::defects::UpstreamDefects;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_filter::norm::mri_build_voronoi_diagram;
use larmorx_freesurfer_mri::mri::{MRI_FLOAT, MRI_INT, MRI_UCHAR, Mri, mri_alloc};

struct Seeded(u64);

impl Seeded {
    fn below(&mut self, n: u64) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) % n
    }
}

fn volume(g: &mut Globals, dims: [usize; 3], ty: i32, bytes: Vec<u8>) -> Mri {
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let [w, h, d] = dims.map(|x| x as i32);
    let mut m = mri_alloc(g, &mut out, &mut err, w, h, d, ty).expect("a volume");
    let to = m.chunk.as_mut().expect("voxels");
    assert_eq!(to.len(), bytes.len());
    to.copy_from_slice(&bytes);
    m
}

/// The diagram of the values `src` from the control voxels `on`; `ty`: the control volume's type.
fn diagram(dims: [usize; 3], src: &[f32], on: &[bool], ty: i32, threads: usize) -> Vec<u8> {
    let mut g = Globals::new(UpstreamDefects::Reproduce);
    g.threads = threads;
    let bytes = src.iter().flat_map(|x| x.to_le_bytes()).collect();
    let src = volume(&mut g, dims, MRI_FLOAT, bytes);
    let mark = |b: &bool| {
        if ty == MRI_UCHAR {
            vec![u8::from(*b)]
        } else {
            i32::from(*b).to_le_bytes().to_vec()
        }
    };
    let mut ctrl = volume(&mut g, dims, ty, on.iter().flat_map(mark).collect());
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let d = mri_build_voronoi_diagram(&mut g, &mut out, &mut err, &src, &mut ctrl, None)
        .expect("no exit")
        .unwrap_new();
    assert!(out.is_empty() && err.is_empty());
    d.chunk.expect("voxels")
}

#[test]
fn the_growth_is_the_scans() {
    let mut x = Seeded(11);
    // (a slice of 64 by 64 is whole words of the reached voxels' bits: several threads)
    for (dims, one_in) in [
        ([23, 17, 19], 90),
        ([9, 31, 5], 40),
        ([64, 64, 33], 9000),
        ([64, 64, 33], 300),
        ([32, 40, 3], 25),
        ([64, 1, 40], 50),
        ([1, 64, 40], 50),
    ] {
        let n = dims.iter().product::<usize>();
        let slice = dims[0] * dims[1];
        let src: Vec<f32> = (0..n)
            .map(|_| x.below(4001) as f32 / 16.0 - 120.0)
            .collect();
        let scattered: Vec<bool> = (0..n).map(|_| x.below(one_in) == 0).collect();
        let corner: Vec<bool> = (0..n).map(|p| p == 0).collect();
        let sheets: Vec<bool> = (0..n).map(|p| p / slice == dims[2] / 2).collect();
        for (what, on) in [
            ("scattered", scattered),
            ("a corner", corner),
            ("a slice", sheets),
            ("none", vec![false; n]),
            ("every one", vec![true; n]),
        ] {
            let scans = diagram(dims, &src, &on, MRI_INT, 1);
            for threads in [1, 2, 5] {
                let grown = diagram(dims, &src, &on, MRI_UCHAR, threads);
                assert!(grown == scans, "{dims:?}, {what}, {threads} threads");
            }
        }
    }
}
