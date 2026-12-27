// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `MRIreclassify` of volumes of bytes, on one and on several threads (relay 84 of track D), against FreeSurfer's own
//! walk voxel by voxel, which an image of 16-bit integers with the same values takes: the same labels and lines, for
//! windows of 1 to 19 voxels, at the volume's border too, with borders of the labels few and many.

use larmorx_core::defects::UpstreamDefects;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_filter::classify::{MRI_NOT_WHITE, MRI_WHITE, mri_reclassify};
use larmorx_freesurfer_mri::mri::{MRI_SHORT, MRI_UCHAR, Mri, mri_alloc};
use larmorx_freesurfer_volume::arith::Pair;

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

const DIMS: [usize; 3] = [23, 14, 11];

fn volume(g: &mut Globals, ty: i32, bytes: &[u8]) -> Mri {
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let [w, h, d] = DIMS.map(|x| x as i32);
    let mut m = mri_alloc(g, &mut out, &mut err, w, h, d, ty).expect("a volume");
    m.chunk.as_mut().expect("voxels").copy_from_slice(bytes);
    m
}

/// The labels after the relabelling, what it printed and the notices it made.
fn relabelled(src: &[u8], lab: &[u8], ty: i32, threads: usize, wsize: i32) -> (Vec<u8>, String) {
    let mut g = Globals::new(UpstreamDefects::Reproduce);
    g.threads = threads;
    let bytes: Vec<u8> = if ty == MRI_UCHAR {
        src.to_vec()
    } else {
        src.iter()
            .flat_map(|&v| i16::from(v).to_le_bytes())
            .collect()
    };
    let src = volume(&mut g, ty, &bytes);
    let mut lab = volume(&mut g, MRI_UCHAR, lab);
    let (mut out, mut err) = (Vec::new(), Vec::new());
    mri_reclassify(
        &mut g,
        &mut out,
        &mut err,
        &src,
        Pair::Same(&mut lab),
        80.5,
        99.0,
        wsize,
    )
    .expect("no exit");
    assert!(err.is_empty());
    (
        lab.chunk.expect("voxels"),
        String::from_utf8(out).expect("text"),
    )
}

#[test]
fn bytes_on_threads_are_the_walk() {
    let mut x = Seeded(5);
    let n: usize = DIMS.iter().product();
    let mut changed = 0;
    for round in 0..12 {
        let src: Vec<u8> = (0..n)
            .map(|i| {
                let slope = (i % DIMS[0]) as u64 * 3;
                (55 + slope + x.below(30)).min(255) as u8
            })
            .collect();
        // labels in blocks (a border here and there), or scattered (every voxel a border)
        let lab: Vec<u8> = (0..n)
            .map(|i| {
                let white = if round % 3 == 2 {
                    x.below(2) == 0
                } else {
                    i % DIMS[0] > 8 + round && x.below(40) > 0
                };
                (if white { MRI_WHITE } else { MRI_NOT_WHITE }) as u8
            })
            .collect();
        let wsize = [1, 2, 5, 9, 13, 19][round % 6];
        let walk = relabelled(&src, &lab, MRI_SHORT, 1, wsize);
        for threads in [1, 3, 5, 20] {
            assert_eq!(
                relabelled(&src, &lab, MRI_UCHAR, threads, wsize),
                walk,
                "round {round}, {threads} threads"
            );
        }
        changed += walk.0.iter().zip(&lab).filter(|(a, b)| a != b).count();
        assert!(walk.1.contains("voxels tested") && walk.1.contains("multi-scale searches"));
    }
    assert!(changed > 100, "{changed}");
}
