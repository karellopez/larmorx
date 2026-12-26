// SPDX-License-Identifier: Apache-2.0
//! The morph (spec §3.5, §4.3): one node per prior point, its original and current positions in
//! the input's voxel coordinates, its label and class; and the files written: the `.m3z` (§3.5)
//! and the label intensities (§3.6).

use std::io::Write;

use crate::mgh::{Geometry, Place};
use crate::model::NO_CLASS;

/// The node grid and its fields (nodes x outermost, then y, then z).
#[derive(Clone, Debug)]
pub struct Morph {
    pub dims: [usize; 3],
    pub spacing: i32,
    pub exp_k: f32,
    /// Original positions (`x, y, z` per node).
    pub orig: Vec<[f64; 3]>,
    /// Current positions.
    pub pos: Vec<[f64; 3]>,
    pub label: Vec<u16>,
    /// The class index into the atlas's classes ([`NO_CLASS`] for none).
    pub class: Vec<u32>,
}

impl Morph {
    /// The node count.
    pub fn len(&self) -> usize {
        self.dims[0] * self.dims[1] * self.dims[2]
    }

    /// Whether the grid is empty.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The index of node `(x, y, z)`.
    pub fn index(&self, x: usize, y: usize, z: usize) -> usize {
        (x * self.dims[1] + y) * self.dims[2] + z
    }

    /// Whether node `n` has a class.
    pub fn has_class(&self, n: usize) -> bool {
        self.class[n] != NO_CLASS
    }
}

/// A 4 x 4 matrix's inverse (`f64`, Gauss-Jordan); the identity when it is singular.
pub fn invert4(m: &[[f64; 4]; 4]) -> [[f64; 4]; 4] {
    let flat: Vec<f64> = m.iter().flatten().copied().collect();
    let (_, inv) = crate::model::det_inverse(&flat, 4);
    let mut out = [[0.0; 4]; 4];
    match inv {
        Some(v) => {
            for r in 0..4 {
                for c in 0..4 {
                    out[r][c] = v[r * 4 + c];
                }
            }
        }
        None => {
            for (i, row) in out.iter_mut().enumerate() {
                row[i] = 1.0;
            }
        }
    }
    out
}

/// A geometry block of the morph file (§3.5 item 3): 588 bytes. The name's field held `before` until
/// the name and its NUL were written over it (`specs/freesurfer-io.md` §2, "Name buffers").
pub fn geometry_block(g: &Geometry, name: &[u8], before: &[u8], out: &mut Vec<u8>) {
    out.extend_from_slice(&1i32.to_be_bytes());
    for v in [g.width, g.height, g.depth] {
        out.extend_from_slice(&v.to_be_bytes());
    }
    for v in g.sizes {
        out.extend_from_slice(&v.to_be_bytes());
    }
    for col in g.cosines {
        for v in col {
            out.extend_from_slice(&v.to_be_bytes());
        }
    }
    for v in g.centre {
        out.extend_from_slice(&v.to_be_bytes());
    }
    let mut n = [0u8; 512];
    n[..before.len()].copy_from_slice(before);
    let k = name.len().min(511);
    n[..k].copy_from_slice(&name[..k]);
    n[k] = 0;
    out.extend_from_slice(&n);
}

/// The text of a 4 x 4 matrix tag (`specs/freesurfer-io.md` §12): `Matrix` and the sixteen
/// numbers, each one space and `%10lf`, padded with zero bytes to 1,600.
pub fn matrix_text(m: &[[f32; 4]; 4]) -> Vec<u8> {
    let mut t = b"Matrix".to_vec();
    for row in m {
        for &v in row {
            t.push(b' ');
            t.extend_from_slice(&larmorx_fs_core::clib::printf::sprintf_f64(
                b"%10lf", v as f64,
            ));
        }
    }
    t.resize(1600, 0);
    t
}

/// What a name's field holds before the name is written over it, in a new morph.
pub const UNNAMED: &[u8] = b"unknown";

/// The morph file's bytes (§3.5), uncompressed: the image's and the atlas's geometries with their names, the type
/// of the positions (2: voxels) and the affine the registration started from. `before`: what the names' fields
/// held.
pub fn m3z_bytes(
    morph: &Morph,
    (image, image_name): (&Geometry, &[u8]),
    (atlas, atlas_name): (&Geometry, &[u8]),
    (kind, affine): (i32, Option<&[[f32; 4]; 4]>),
    before: [&[u8]; 2],
) -> Vec<u8> {
    let n = morph.len();
    let mut out = Vec::with_capacity(24 + 36 * n + 4 * n + 4096);
    out.extend_from_slice(&1.0f32.to_be_bytes());
    for v in morph.dims {
        out.extend_from_slice(&(v as i32).to_be_bytes());
    }
    out.extend_from_slice(&morph.spacing.to_be_bytes());
    out.extend_from_slice(&morph.exp_k.to_be_bytes());
    let [_, ny, nz] = morph.dims;
    for i in 0..n {
        for v in morph.orig[i] {
            out.extend_from_slice(&(v as f32).to_be_bytes());
        }
        for v in morph.pos[i] {
            out.extend_from_slice(&(v as f32).to_be_bytes());
        }
        let (x, y, z) = (i / (ny * nz), (i / nz) % ny, i % nz);
        for v in [x, y, z] {
            out.extend_from_slice(&(v as i32).to_be_bytes());
        }
    }
    out.extend_from_slice(&10i32.to_be_bytes());
    geometry_block(image, image_name, before[0], &mut out);
    geometry_block(atlas, atlas_name, before[1], &mut out);
    out.extend_from_slice(&11i32.to_be_bytes());
    out.extend_from_slice(&kind.to_be_bytes());
    out.extend_from_slice(&12i32.to_be_bytes());
    for &l in &morph.label {
        out.extend_from_slice(&(l as i32).to_be_bytes());
    }
    if let Some(m) = affine {
        out.extend_from_slice(&31i32.to_be_bytes());
        out.extend_from_slice(&0i32.to_be_bytes());
        out.extend_from_slice(&1600i64.to_be_bytes());
        out.extend_from_slice(&matrix_text(m));
    }
    out
}

/// Writes the morph to `name`: gzip-compressed when the name holds `.m3z` anywhere, else plain.
pub fn write_m3z(name: &[u8], bytes: &[u8], place: &Place) -> std::io::Result<()> {
    let file = std::fs::File::create(place.path(name))?;
    let mut w = std::io::BufWriter::with_capacity(1 << 20, file);
    if name.windows(4).any(|x| x == b".m3z") {
        let mut gz = flate2::write::GzEncoder::new(w, flate2::Compression::fast());
        gz.write_all(bytes)?;
        gz.finish()?.flush()
    } else {
        w.write_all(bytes)?;
        w.flush()
    }
}
