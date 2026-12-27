// SPDX-License-Identifier: Apache-2.0
//! The morph (spec §3.5, §4.3): one node per prior point, its original and current positions in
//! the input's voxel coordinates, its label and class; and the files written: the `.m3z` (§3.5)
//! and the label intensities (§3.6).

use std::io::Write;

use larmorx_fs_core::io::format::ftype;
use larmorx_fs_core::io::fstags::{NameField, StoredGeom};
use larmorx_fs_core::io::morphs::GcaMorph;
use larmorx_fs_core::process::codes;
use larmorx_fs_core::{Process, Stop};

use crate::em::program::{file_name, named};

use crate::mgh::{Geometry, Place};
use crate::model::NO_CLASS;
use crate::reg::P3;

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

/// What a morph's file holds beside its nodes: the image's and the atlas's geometries with their names, the type of
/// the positions (2: voxels), the affine the registration started from, and what the names' fields held before.
pub struct Ends<'a> {
    pub image: (&'a Geometry, &'a [u8]),
    pub atlas: (&'a Geometry, &'a [u8]),
    pub kind: i32,
    pub affine: Option<&'a [[f32; 4]; 4]>,
    pub before: [&'a [u8]; 2],
    /// The nodes' integer coordinates: their places' whole parts, not the nodes' own.
    pub truncated: bool,
}

/// How a morph is written, by its name's ending.
#[derive(Clone, Copy, PartialEq)]
pub enum Written {
    /// The morph's own file.
    Morph,
    /// A volume of the nodes' places.
    Warp,
    /// The name is of another format.
    Nothing,
}

/// What a name of another format is told.
pub const NAMES: &[u8] = b": a morph is written as .m3z, .m3d, .mgz, .mgh, .nii or .nii.gz";

impl Written {
    pub fn of(p: &mut Process, name: &[u8]) -> Written {
        match p.mri_identify(name) {
            ftype::MORPH => Written::Morph,
            ftype::MGH | ftype::NII | ftype::NIFTI1 => Written::Warp,
            _ => Written::Nothing,
        }
    }
}

/// The nodes a morph's file holds, x outermost.
pub struct NodesOf<'a> {
    pub dims: [usize; 3],
    pub spacing: i32,
    pub exp_k: f32,
    /// Node `i`: where it starts, where it is.
    pub node: &'a dyn Fn(usize) -> [P3; 2],
    pub label: &'a dyn Fn(usize) -> i32,
}

/// `GCAMwrite`: the line, and the morph written as its name asks; the status.
pub fn write(
    p: &mut Process,
    name: &[u8],
    morph: &NodesOf<'_>,
    ends: &Ends<'_>,
    written: Written,
    place: &Place,
) -> Result<i32, Stop> {
    if written == Written::Warp {
        let mut warp = warp_of(p, morph, ends);
        return p.gcam_write(&mut warp, &file_name(name, place), 0);
    }
    named(p, "GCAMwrite(", name, ")");
    if written == Written::Nothing {
        return Ok(codes::BAD_PARM);
    }
    Ok(write_m3z(p, name, &m3z_bytes(morph, ends), place))
}

/// The morph as the volume files are written from it.
fn warp_of(p: &mut Process, morph: &NodesOf<'_>, ends: &Ends<'_>) -> GcaMorph {
    let stored = |(g, name): (&Geometry, &[u8]), before: &[u8]| {
        let mut own = NameField::from_bytes(before);
        own.strcpy(name);
        StoredGeom {
            valid: 1,
            width: g.width,
            height: g.height,
            depth: g.depth,
            xsize: g.sizes[0],
            ysize: g.sizes[1],
            zsize: g.sizes[2],
            x: g.cosines[0],
            y: g.cosines[1],
            z: g.cosines[2],
            c: g.centre,
            name: own,
            ..StoredGeom::default()
        }
    };
    let n = morph.dims.iter().product::<usize>();
    let of = (0..n).map(|i| (morph.node)(i)[0].map(|c| c as f32));
    let now = (0..n).map(|i| (morph.node)(i)[1]).collect();
    let labels = (0..n).map(morph.label).collect();
    let grid = morph.dims.map(|n| n as i32);
    let mut g = GcaMorph::of_nodes(grid, morph.spacing, of.collect(), now, labels);
    g.exp_k = f64::from(morph.exp_k);
    g.kind = ends.kind;
    g.image = stored(ends.image, ends.before[0]);
    g.atlas = stored(ends.atlas, ends.before[1]);
    if let Some(m) = ends.affine {
        let m = crate::ca::moved::matrix(m);
        g.det = f64::from(p.matrix_determinant(&m));
        g.affine = Some(m);
    }
    g
}

/// The morph file's bytes (§3.5), uncompressed.
fn m3z_bytes(morph: &NodesOf<'_>, ends: &Ends<'_>) -> Vec<u8> {
    let ((image, image_name), (atlas, atlas_name)) = (ends.image, ends.atlas);
    let (kind, affine, before) = (ends.kind, ends.affine, ends.before);
    let n = morph.dims.iter().product::<usize>();
    let mut out = Vec::with_capacity(24 + 36 * n + 4 * n + 4096);
    out.extend_from_slice(&1.0f32.to_be_bytes());
    for v in morph.dims {
        out.extend_from_slice(&(v as i32).to_be_bytes());
    }
    out.extend_from_slice(&morph.spacing.to_be_bytes());
    out.extend_from_slice(&morph.exp_k.to_be_bytes());
    let [_, ny, nz] = morph.dims;
    for i in 0..n {
        let both = (morph.node)(i);
        for v in both.as_flattened() {
            out.extend_from_slice(&(*v as f32).to_be_bytes());
        }
        let (x, y, z) = (i / (ny * nz), (i / nz) % ny, i % nz);
        let own = if ends.truncated {
            both[1].map(|v| v.trunc() as i32)
        } else {
            [x, y, z].map(|v| v as i32)
        };
        for v in own {
            out.extend_from_slice(&v.to_be_bytes());
        }
    }
    out.extend_from_slice(&10i32.to_be_bytes());
    geometry_block(image, image_name, before[0], &mut out);
    geometry_block(atlas, atlas_name, before[1], &mut out);
    out.extend_from_slice(&11i32.to_be_bytes());
    out.extend_from_slice(&kind.to_be_bytes());
    out.extend_from_slice(&12i32.to_be_bytes());
    for i in 0..n {
        out.extend_from_slice(&(morph.label)(i).to_be_bytes());
    }
    if let Some(m) = affine {
        out.extend_from_slice(&31i32.to_be_bytes());
        out.extend_from_slice(&0i32.to_be_bytes());
        out.extend_from_slice(&1600i64.to_be_bytes());
        out.extend_from_slice(&matrix_text(m));
    }
    out
}

/// Writes the morph to `name`: gzip-compressed when the name holds `.m3z` anywhere, else plain; its status.
fn write_m3z(p: &mut Process, name: &[u8], bytes: &[u8], place: &Place) -> i32 {
    if write_file(name, bytes, place).is_ok() {
        return 0;
    }
    p.errno = 0;
    let text = [b"GCAMwrite(", name, b"): could not open file"].concat();
    p.error_printf(codes::BAD_PARM, &text);
    codes::BAD_PARM
}

fn write_file(name: &[u8], bytes: &[u8], place: &Place) -> std::io::Result<()> {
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
