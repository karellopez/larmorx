// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! Maps on the sphere for the golden cases of the programs that sample them (`mrisp_paint`,
//! `mris_curvature -param`), written by hand: a TIFF of `float` pages, one of 8-bit pixels, an MGH
//! volume (columns, rows, frames as slices), a new-format curvature file. The values are small
//! whole and quarter numbers: the same bytes on every platform.
#![allow(dead_code)]

/// The map's columns (the angle from the pole) and rows (the angle around it).
pub const COLS: usize = 8;
pub const ROWS: usize = 16;

/// Pixel `(u, v)` of frame `f`: even frames signed eighths, odd ones (the variances) at least 1,
/// but for the last two columns of frame 5, which are 0.
pub fn value(f: usize, v: usize, u: usize) -> f32 {
    let k = (7 * u + 5 * v + 3 * u * v + 11 * f) % 41;
    if f.is_multiple_of(2) {
        (k as f32 - 20.0) / 8.0
    } else if f == 5 && u + 2 >= COLS {
        0.0
    } else {
        1.0 + k as f32 / 16.0
    }
}

/// A little-endian TIFF file of `pages` (each `bits` a pixel, one strip, uncompressed).
fn tiff(pages: &[Vec<u8>], bits: u32) -> Vec<u8> {
    let mut f = b"II*\0\0\0\0\0".to_vec();
    let mut link = 4usize;
    for data in pages {
        let at = f.len() as u32;
        f.extend_from_slice(data);
        let ifd = f.len() as u32;
        f[link..link + 4].copy_from_slice(&ifd.to_le_bytes());
        // (tag, type: 3 a short, 4 a long; the value)
        let tags: [(u16, u16, u32); 11] = [
            (256, 4, COLS as u32),
            (257, 4, ROWS as u32),
            (258, 3, bits),
            (259, 3, 1),
            (262, 3, 1),
            (273, 4, at),
            (274, 3, 1),
            (277, 3, 1),
            (278, 4, ROWS as u32),
            (279, 4, data.len() as u32),
            (284, 3, 1),
        ];
        f.extend_from_slice(&(tags.len() as u16).to_le_bytes());
        for (tag, ty, v) in tags {
            f.extend_from_slice(&tag.to_le_bytes());
            f.extend_from_slice(&ty.to_le_bytes());
            f.extend_from_slice(&1u32.to_le_bytes());
            f.extend_from_slice(&v.to_le_bytes());
        }
        link = f.len();
        f.extend_from_slice(&[0; 4]);
    }
    f
}

/// Every pixel of frame `f`, row after row.
fn frame(f: usize) -> impl Iterator<Item = f32> {
    (0..ROWS).flat_map(move |v| (0..COLS).map(move |u| value(f, v, u)))
}

/// The map as a TIFF of `n` pages of 32-bit floats.
pub fn float_tiff(n: usize) -> Vec<u8> {
    let pages: Vec<Vec<u8>> = (0..n)
        .map(|f| frame(f).flat_map(f32::to_le_bytes).collect())
        .collect();
    tiff(&pages, 32)
}

/// One page of 8-bit pixels.
pub fn byte_tiff() -> Vec<u8> {
    tiff(&[(0..COLS * ROWS).map(|k| (k % 251) as u8).collect()], 8)
}

/// The map as an MGH volume of `COLS` x `ROWS` x `n` floats; `bad` puts that value in one voxel.
pub fn mgh(n: usize, bad: Option<f32>) -> Vec<u8> {
    let mut b = Vec::new();
    for v in [1, COLS as i32, ROWS as i32, n as i32, 1, 3, 0] {
        b.extend_from_slice(&v.to_be_bytes());
    }
    b.extend_from_slice(&1i16.to_be_bytes());
    for v in [
        1.0f32, 1.0, 1.0, -1.0, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0,
    ] {
        b.extend_from_slice(&v.to_be_bytes());
    }
    b.resize(284, 0);
    let mut values: Vec<f32> = (0..n).flat_map(frame).collect();
    if let Some(x) = bad {
        values[9] = x;
    }
    b.extend(values.into_iter().flat_map(f32::to_be_bytes));
    b
}

/// A curvature file (the new binary format) of `n` values, `k` steps of an eighth from `first`,
/// wrapped every 23.
pub fn curvature(n: usize, faces: usize, first: f32) -> Vec<u8> {
    let mut b = vec![0xff, 0xff, 0xff];
    for v in [n as i32, faces as i32, 1] {
        b.extend_from_slice(&v.to_be_bytes());
    }
    for k in 0..n {
        b.extend_from_slice(&(first + (k * 7 % 23) as f32 / 8.0).to_be_bytes());
    }
    b
}
