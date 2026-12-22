// SPDX-License-Identifier: Apache-2.0
//! One small MGH / MGZ reader behind one function, [`read_first_frame`], written from FreeSurfer's
//! public description of the format ("FsTutorial/MghFormat"): a big-endian header (version,
//! width, height, depth, frames, type, dof, a flag, voxel sizes, direction cosines, centre), the
//! voxels from byte 284, first index fastest, frame after frame; `.mgz` the same bytes compressed
//! with gzip.
//!
//! To be replaced by `larmorx-fs-core`'s general volume reader (`specs/freesurfer-io.md` §40 to
//! §47) once that is published: the registration needs the first frame's voxels and the header's
//! geometry, nothing else.

use std::io::{BufReader, Read};
use std::path::Path;

/// A volume's first frame and geometry.
#[derive(Clone, Debug)]
pub struct Volume {
    /// Width, height, depth.
    pub dims: [usize; 3],
    /// The voxel sizes (mm).
    pub sizes: [f32; 3],
    /// The direction cosines of the three axes, each `(r, a, s)`.
    pub cosines: [[f32; 3]; 3],
    /// The scanner coordinates of the grid's centre.
    pub centre: [f32; 3],
    /// The format's number of the voxels' type.
    pub kind: i32,
    /// The first frame, first index fastest.
    pub data: Vec<f32>,
}

/// 32-bit and unsigned 16-bit integers.
pub const INT32: i32 = 1;
pub const UINT16: i32 = 10;

/// The voxels' first byte.
const DATA_START: usize = 284;

fn i32_at(b: &[u8], o: usize) -> i32 {
    i32::from_be_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]])
}

fn f32_at(b: &[u8], o: usize) -> f32 {
    f32::from_be_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]])
}

/// The first frame of the MGH or MGZ file `path` (`.mgz` and `.mgh.gz` are compressed), or why it
/// does not read.
pub fn read_first_frame(path: &Path) -> Result<Volume, String> {
    let name = path.to_string_lossy().to_ascii_lowercase();
    let file = std::fs::File::open(path).map_err(|e| format!("could not open file: {e}"))?;
    let file = BufReader::with_capacity(1 << 18, file);
    if name.ends_with(".mgz") || name.ends_with(".mgh.gz") {
        parse(flate2::bufread::MultiGzDecoder::new(file))
    } else if name.ends_with(".mgh") {
        parse(file)
    } else {
        Err("only .mgh, .mgh.gz and .mgz volumes are read".to_string())
    }
}

fn parse(mut r: impl Read) -> Result<Volume, String> {
    let mut head = [0u8; DATA_START];
    r.read_exact(&mut head)
        .map_err(|e| format!("could not read the header: {e}"))?;
    let (version, frames, kind) = (i32_at(&head, 0), i32_at(&head, 16), i32_at(&head, 20));
    if version != 1 {
        return Err(format!("unknown MGH version {version}"));
    }
    let mut dims = [0usize; 3];
    for (a, d) in dims.iter_mut().enumerate() {
        let n = i32_at(&head, 4 + 4 * a);
        if !(1..=1 << 15).contains(&n) {
            return Err(format!("an axis of {n} voxels"));
        }
        *d = n as usize;
    }
    if frames < 1 {
        return Err(format!("{frames} frames"));
    }
    let mut v = Volume {
        dims,
        sizes: [1.0; 3],
        cosines: [[-1.0, 0.0, 0.0], [0.0, 0.0, -1.0], [0.0, 1.0, 0.0]],
        centre: [0.0; 3],
        kind,
        data: Vec::new(),
    };
    if i16::from_be_bytes([head[28], head[29]]) > 0 {
        for a in 0..3 {
            v.sizes[a] = f32_at(&head, 30 + 4 * a);
            v.centre[a] = f32_at(&head, 78 + 4 * a);
            for i in 0..3 {
                v.cosines[a][i] = f32_at(&head, 42 + 12 * a + 4 * i);
            }
        }
    }
    if v.sizes.iter().any(|s| !(s.is_finite() && *s > 0.0)) {
        return Err(format!("voxel sizes {:?}", v.sizes));
    }
    let (size, convert): (usize, fn(&[u8]) -> f32) = match kind {
        0 => (1, |b| f32::from(b[0])),
        INT32 => (4, |b| i32_at(b, 0) as f32),
        3 => (4, |b| f32_at(b, 0)),
        4 => (2, |b| f32::from(i16::from_be_bytes([b[0], b[1]]))),
        UINT16 => (2, |b| f32::from(u16::from_be_bytes([b[0], b[1]]))),
        _ => return Err(format!("unknown voxel type {kind}")),
    };
    let slice = dims[0] * dims[1];
    let mut raw = vec![0u8; slice * size];
    v.data.reserve_exact(slice * dims[2]);
    for z in 0..dims[2] {
        r.read_exact(&mut raw)
            .map_err(|e| format!("could not read slice {z}: {e}"))?;
        if kind == 0 {
            v.data.extend(raw.iter().map(|&b| f32::from(b)));
        } else {
            v.data.extend(raw.chunks_exact(size).map(convert));
        }
    }
    Ok(v)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(kind: i32, bytes: &[u8]) -> Vec<u8> {
        let mut b = Vec::new();
        for v in [1, 2, 2, 1, 2, kind, 0] {
            b.extend_from_slice(&i32::to_be_bytes(v));
        }
        b.extend_from_slice(&1i16.to_be_bytes());
        for v in [
            1.0f32, 2.0, 3.0, -1.0, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 1.0, 0.0, 4.0, 5.0, 6.0,
        ] {
            b.extend_from_slice(&v.to_be_bytes());
        }
        b.resize(DATA_START, 0);
        b.extend_from_slice(bytes);
        b
    }

    #[test]
    fn the_first_frame_and_the_geometry() {
        let v = parse(&file(0, &[1, 2, 3, 4, 9, 9, 9, 9])[..]).unwrap();
        assert_eq!(v.dims, [2, 2, 1]);
        assert_eq!(v.sizes, [1.0, 2.0, 3.0]);
        assert_eq!(v.cosines[1], [0.0, 0.0, -1.0]);
        assert_eq!(v.centre, [4.0, 5.0, 6.0]);
        assert_eq!(v.data, [1.0, 2.0, 3.0, 4.0]);
        let v = parse(&file(4, &[0, 1, 255, 255, 0, 3, 1, 0])[..]).unwrap();
        assert_eq!(v.data, [1.0, -1.0, 3.0, 256.0]);
    }

    #[test]
    fn what_does_not_read() {
        assert!(parse(&b"not an image\n"[..]).is_err());
        assert!(parse(&file(0, &[1, 2])[..]).is_err());
        assert!(parse(&file(7, &[0; 64])[..]).is_err());
    }
}
