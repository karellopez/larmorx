// SPDX-License-Identifier: Apache-2.0
//! The registration of a small synthetic head (golden-style): an atlas and a head of 32³ voxels
//! of 8 mm made by plain arithmetic, a known affine transform between them; the transform found,
//! the SHA-256 of its text and of the stages' log recorded on Linux x64 and checked on every
//! platform, the same at 1, 2, 3 and 8 threads (rule 5); the voxel order (FS-1730).

use larmorx_core::defects::UpstreamDefects;
use sha2::{Digest, Sha256};

use super::atlas::{self, Atlas, SIDE, STANDARD, atlas_frame};
use super::mat::{self, Affine};
use super::program::{MNI305, xfm_text};
use super::similarity::Lattice;
use super::{Outcome, register};
use crate::mgh::Volume;

/// The synthetic atlas at a point of its frame (mm): an ellipsoid with two brighter balls and a
/// dark one, smooth and not symmetric.
fn brightness(p: [f64; 3]) -> f64 {
    let bump = |c: [f64; 3], r: f64| {
        let d: f64 = (0..3).map(|a| (p[a] - c[a]) * (p[a] - c[a])).sum::<f64>() / (r * r);
        if d < 1.0 { (1.0 - d) * (1.0 - d) } else { 0.0 }
    };
    let shell = p[0] * p[0] / 4900.0 + p[1] * p[1] / 8100.0 + p[2] * p[2] / 6400.0;
    let base = if shell < 1.0 {
        1000.0 * (1.0 - shell * shell)
    } else {
        0.0
    };
    base + 900.0 * bump([25.0, 30.0, 10.0], 40.0) + 700.0 * bump([-20.0, -35.0, 25.0], 35.0)
        - 600.0 * bump([10.0, 5.0, -30.0], 30.0)
}

fn atlas() -> Atlas {
    let f = atlas_frame();
    let lattice = |h: usize, masked: bool| {
        let axes = atlas::lattice(&STANDARD, h);
        let (mut values, mut mask) = (Vec::new(), Vec::new());
        for &z in &axes[2] {
            for &y in &axes[1] {
                for &x in &axes[0] {
                    let p = apply(&f, [x, y, z]);
                    values.push(brightness(p) as f32);
                    let r: f64 = p.iter().map(|v| v * v).sum();
                    mask.push(if r < 75.0 * 75.0 { 15.0 } else { 0.0 });
                }
            }
        }
        Lattice::new(&axes, &values, masked.then_some(&mask[..]))
    };
    assert_eq!(SIDE, 256);
    Atlas {
        at: STANDARD,
        grid: lattice(9, false),
        grid_masked: lattice(9, true),
        rigid: lattice(12, true),
        local: lattice(5, true),
    }
}

fn apply(m: &Affine, p: [f64; 3]) -> [f64; 3] {
    [0, 1, 2].map(|i| m[i][0] * p[0] + m[i][1] * p[1] + m[i][2] * p[2] + m[i][3])
}

/// The transform between the frames that the head is made with (atlas mm to head mm).
const TRUE: Affine = [
    [1.05, 0.02, -0.01, 3.0],
    [-0.03, 0.96, 0.10, -6.0],
    [0.02, -0.12, 1.04, 9.0],
    [0.0, 0.0, 0.0, 1.0],
];

/// The head: the atlas seen through [`TRUE`], in a conformed grid of 32³ voxels of 8 mm.
fn head() -> Volume {
    let back = mat::inverse(&TRUE).unwrap();
    let f = mat::frame([32; 3], [8.0; 3]);
    let to_atlas = mat::mul(&back, &f);
    let mut data = Vec::new();
    for z in 0..32 {
        for y in 0..32 {
            for x in 0..32 {
                let v = brightness(apply(&to_atlas, [x as f64, y as f64, z as f64]));
                data.push((v / 10.0).max(0.0).round() as f32);
            }
        }
    }
    Volume {
        kind: 0,
        dims: [32; 3],
        sizes: [8.0; 3],
        cosines: [[-1.0, 0.0, 0.0], [0.0, 0.0, -1.0], [0.0, 1.0, 0.0]],
        centre: [4.0, -3.0, 2.5],
        data,
    }
}

fn digest(text: &str) -> String {
    let d = Sha256::digest(text.as_bytes());
    d.iter().map(|b| format!("{b:02x}")).collect()
}

fn found(v: Volume, a: &Atlas, mode: UpstreamDefects) -> Outcome {
    register(v, a, mode).unwrap_or_else(|_| panic!("not in register"))
}

#[test]
fn a_synthetic_head_is_found_with_the_same_bits_everywhere() {
    let a = atlas();
    let mut first: Option<(String, String)> = None;
    for threads in [1, 2, 3, 8] {
        let o = larmorx_core::parallel::with_threads(threads, || {
            found(head(), &a, UpstreamDefects::Fix)
        })
        .unwrap();
        assert!(!o.reordered && o.stages.len() == 6);
        let got = (xfm_text(&o.xfm), o.stages.concat());
        match &first {
            None => first = Some(got),
            Some(f) => assert_eq!(*f, got, "{threads} threads"),
        }
        // the known transform, as an .xfm, moves the atlas's points to the same places
        let v = head();
        let map = mat::mul(
            &mat::inverse(&mat::frame(v.dims, [8.0; 3])).unwrap(),
            &mat::mul(&TRUE, &atlas_frame()),
        );
        let scanner = super::program::vox2ras(&v);
        let want = mat::mul(&MNI305, &mat::inverse(&mat::mul(&scanner, &map)).unwrap());
        for p in [[0.0, 0.0, 0.0], [40.0, 50.0, -20.0], [-50.0, -30.0, 45.0]] {
            let (g, w) = (apply(&o.xfm, p), apply(&want, p));
            for i in 0..3 {
                assert!((g[i] - w[i]).abs() < 1.5, "{p:?}: {g:?} instead of {w:?}");
            }
        }
    }
    let (xfm, log) = first.unwrap();
    assert_eq!(
        (digest(&xfm).as_str(), digest(&log).as_str()),
        (XFM_SHA256, LOG_SHA256),
        "{xfm}"
    );
}

const XFM_SHA256: &str = "ac8785aeee0c425b01ea3b0b5f6043a8d635e64991e4bf89d74e4222731feaec";
const LOG_SHA256: &str = "af152da1c85834db7ae6648c7720944f17e950e22e6e4f7a75abc908b7d42a66";

#[test]
fn another_voxel_order_gives_the_same_transform_unless_reproduced() {
    let a = atlas();
    let h = head();
    let want = found(h.clone(), &a, UpstreamDefects::Fix).xfm;
    // the same head in RAS order: i = 31 - x, j = z, k = 31 - y
    let mut data = Vec::new();
    for k in 0..32 {
        for j in 0..32 {
            for i in 0..32 {
                data.push(h.data[(j * 32 + 31 - k) * 32 + 31 - i]);
            }
        }
    }
    // the centre moves by one voxel along the reversed axes (it is the corner of a voxel)
    let turned = Volume {
        cosines: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
        centre: [h.centre[0] + 8.0, h.centre[1], h.centre[2] + 8.0],
        data,
        ..h.clone()
    };
    let o = found(turned.clone(), &a, UpstreamDefects::Fix);
    assert!(o.reordered);
    for i in 0..3 {
        for j in 0..4 {
            assert!(
                (o.xfm[i][j] - want[i][j]).abs() < 1e-9,
                "{:?} {want:?}",
                o.xfm
            );
        }
    }
    let r = found(turned, &a, UpstreamDefects::Reproduce);
    assert!(r.reordered && (r.xfm[1][1] - want[1][1]).abs() > 0.3);
}

#[test]
fn zeros_are_not_in_register() {
    let mut v = head();
    v.data.fill(0.0);
    let stages = register(v, &atlas(), UpstreamDefects::Fix).err().unwrap();
    assert_eq!(stages.len(), 3);
    assert!(stages[2].ends_with("imgrege: no voxels in register\n"));
}

/// The synthetic atlas and its mask as 4dfp files on a grid of 32³ voxels of 8 mm.
fn small_atlas(folder: &std::path::Path, mask_side: usize) {
    let write = |name: &str, side: usize, value: &dyn Fn([f64; 3]) -> f64| {
        let mm = 256.0 / side as f64;
        let f = mat::frame([side; 3], [mm; 3]);
        let mut bytes = Vec::new();
        for z in 0..side {
            for y in 0..side {
                for x in 0..side {
                    let v = value(apply(&f, [x as f64, y as f64, z as f64]));
                    bytes.extend_from_slice(&(v as f32).to_le_bytes());
                }
            }
        }
        std::fs::write(atlas::image_path(folder, name), bytes).unwrap();
        let mut h = String::from("INTERFILE\t:=\nnumber format\t\t:= float\n");
        for a in 1..=3 {
            h.push_str(&format!("matrix size [{a}]\t:= {side}\n"));
            h.push_str(&format!("scaling factor (mm/pixel) [{a}]\t:= {mm:.6}\n"));
        }
        h.push_str("imagedata byte order\t:= littleendian\n");
        std::fs::write(folder.join(format!("{name}.4dfp.ifh")), h).unwrap();
    };
    write("small", 32, &brightness);
    write(atlas::MASK, mask_side, &|p| {
        let r: f64 = p.iter().map(|v| v * v).sum();
        if r < 75.0 * 75.0 { 15.0 } else { 0.0 }
    });
}

#[test]
fn an_atlas_on_another_grid() {
    let dir = tempfile::tempdir().unwrap();
    small_atlas(dir.path(), 32);
    let small = atlas::load(dir.path(), "small").unwrap();
    assert_eq!(small.at.dims, [32; 3]);
    // the same head: the same place, but for the coarser atlas (FS-1736 corrected)
    let want = found(head(), &atlas(), UpstreamDefects::Fix).xfm;
    let o = found(head(), &small, UpstreamDefects::Fix);
    for p in [[0.0, 0.0, 0.0], [40.0, 50.0, -20.0], [-50.0, -30.0, 45.0]] {
        let (g, w) = (apply(&o.xfm, p), apply(&want, p));
        for i in 0..3 {
            assert!((g[i] - w[i]).abs() < 9.0, "{p:?}: {g:?} instead of {w:?}");
        }
    }
    // reproduced: the atlas's 8 mm voxels taken as MNI305's of 1 mm
    let r = found(head(), &small, UpstreamDefects::Reproduce);
    assert!((mat::det(&o.xfm) / mat::det(&r.xfm) - 512.0).abs() < 1e-6);
    // the mask on another grid than the atlas
    let dir = tempfile::tempdir().unwrap();
    small_atlas(dir.path(), 16);
    let e = atlas::load(dir.path(), "small").unwrap_err();
    assert!(e.ends_with("_mask mismatch"), "{e}");
}
