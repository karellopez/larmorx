// SPDX-License-Identifier: Apache-2.0 AND BSD-3-Clause
//! Voxels turned from the file's order and form into the image's.

use crate::matrix::{self as mat, Mat33};
use crate::message::Messages;
use crate::nifti::{self, NiftiHeader};
use crate::{Prefs, orient};

/// How a frame's colours are stored.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Colours {
    /// Three planes; otherwise triplets.
    pub planar: bool,
    /// Luminance and chrominance, to be turned into red, green and blue.
    pub ybr: bool,
}

/// Red, green and blue of a luminance and two chrominances (DICOM PS3.3 C.7.6.3.1.2, the whole
/// range), rounded.
fn rgb(y: u8, cb: u8, cr: u8) -> [u8; 3] {
    let fixed = |x: f64| (x * 65536.0 + 0.5) as i32;
    let (y, cb, cr) = (
        (i32::from(y) << 16) + 32768,
        i32::from(cb) - 128,
        i32::from(cr) - 128,
    );
    [
        y + fixed(1.402) * cr,
        y - fixed(0.344136) * cb - fixed(0.714136) * cr,
        y + fixed(1.772) * cb,
    ]
    .map(|v| (v >> 16).clamp(0, 255) as u8)
}

/// The colours of one frame as three planes of red, green and blue.
pub(crate) fn colours(frame: &mut [u8], how: Colours) {
    let n = frame.len() / 3;
    if !how.planar {
        let triplets = frame.to_vec();
        let (r, rest) = frame.split_at_mut(n);
        let (g, b) = rest.split_at_mut(n);
        for (i, t) in triplets.as_chunks::<3>().0.iter().enumerate() {
            (r[i], g[i], b[i]) = (t[0], t[1], t[2]);
        }
    }
    if how.ybr {
        for i in 0..n {
            let c = rgb(frame[i], frame[n + i], frame[2 * n + i]);
            (frame[i], frame[n + i], frame[2 * n + i]) = (c[0], c[1], c[2]);
        }
    }
}

/// Pixels stored in pairs (`Y Y Cb Cr`) as triplets.
pub(crate) fn halved(pairs: &[u8], out: &mut [u8]) {
    for (from, to) in pairs
        .as_chunks::<4>()
        .0
        .iter()
        .zip(out.as_chunks_mut::<6>().0.iter_mut())
    {
        let [a, b, cb, cr] = [from[0], from[1], from[2], from[3]];
        to.copy_from_slice(&[a, cb, cr, b, cb, cr]);
    }
}

/// Voxels of one bit, the lowest bit of a byte first; `first` is the first voxel's place among all.
pub(crate) fn bits(all: &[u8], first: usize, out: &mut [u8]) {
    for (i, v) in (first..).zip(out) {
        *v = all.get(i / 8).map_or(0, |b| b >> (i % 8) & 1);
    }
}

/// Voxels of twelve bits, two in three bytes. The original takes the second voxel of each pair as 16
/// bits (DCM-35); corrected, the bytes hold them as DICOM says (PS3.5 8.1.1): the first
/// voxel's low eight bits, then its high four in the low half of the second byte.
pub(crate) fn twelve(all: &[u8], first: usize, out: &mut [u8], fix: bool) {
    let at = |i: usize| u16::from(all.get(i).copied().unwrap_or(0));
    for (i, v) in (first..).zip(out.as_chunks_mut::<2>().0.iter_mut()) {
        let b = i / 2 * 3 + i % 2;
        let value = match (fix, i % 2) {
            (true, 0) => at(b) | (at(b + 1) & 15) << 8,
            (true, _) => at(b) >> 4 | at(b + 1) << 4,
            (false, 0) => (at(b) << 8 | at(b + 1)) >> 4,
            (false, _) => at(b) | at(b + 1) << 8,
        };
        v.copy_from_slice(&value.to_le_bytes());
    }
}

/// The other byte order, for voxels of 2, 4 or 8 bytes.
pub(crate) fn swap(values: &mut [u8], size: usize) {
    if matches!(size, 2 | 4 | 8) {
        values.chunks_exact_mut(size).for_each(<[u8]>::reverse);
    }
}

/// Voxels as floats with a slope and an intercept.
pub(crate) fn scaled(values: &[u8], datatype: i16, [slope, inter]: [f32; 2], out: &mut [u8]) {
    let places = out.len() / 4;
    let mut put = |v: f32, i: usize| {
        if let Some(to) = out.get_mut(i * 4..i * 4 + 4) {
            to.copy_from_slice(&(v * slope + inter).to_le_bytes());
        }
    };
    match datatype {
        nifti::UINT8 => (0..).zip(values).for_each(|(i, &b)| put(f32::from(b), i)),
        nifti::UINT16 => (0..)
            .zip(values.as_chunks::<2>().0.iter())
            .for_each(|(i, b)| put(f32::from(u16::from_le_bytes(*b)), i)),
        nifti::INT16 => (0..)
            .zip(values.as_chunks::<2>().0.iter())
            .for_each(|(i, b)| put(f32::from(i16::from_le_bytes(*b)), i)),
        nifti::INT32 => (0..)
            .zip(values.as_chunks::<4>().0.iter())
            .for_each(|(i, b)| put(i32::from_le_bytes(*b) as f32, i)),
        // Colours: the original scales memory it never set (DCM-38), here 0.
        _ => (0..places).for_each(|i| put(0.0, i)),
    }
}

/// Swaps the first line of each block of `lines` lines of `line` bytes with the last, and so on.
fn turn(voxels: &mut [u8], line: usize, lines: usize) {
    if line == 0 || lines < 2 {
        return;
    }
    for block in voxels.chunks_exact_mut(line * lines) {
        let (first, second) = block.split_at_mut(line * lines.div_ceil(2));
        let backwards = second.chunks_exact_mut(line).rev();
        for (a, b) in first.chunks_exact_mut(line).zip(backwards) {
            a.swap_with_slice(b);
        }
    }
}

/// The matrix of an image whose axis `axis` is turned round.
fn turned(h: &mut NiftiHeader, axis: usize, prefs: &Prefs, log: &mut Messages) {
    let m = h.sform();
    let mut end = [0.0, 0.0, 0.0, 1.0];
    end[axis] = f32::from(h.dim[axis + 1]) - 1.0;
    let v = mat::times_point(end, &m);
    let mut flip: Mat33 = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    flip[axis][axis] = -1.0;
    let s = mat::mul33(&mat::rotation_part(&m), &flip);
    let m = mat::with_origin(&s, [v[0], v[1], v[2]]);
    orient::set_matrix(h, &m, true, prefs, log);
}

/// The rows' order of an image turned round, its place left as it is (`nii_flipImgY`).
pub fn flip_image_rows(h: &NiftiHeader, voxels: &mut [u8]) {
    let mut line = usize::try_from(h.dim[1]).unwrap_or(0);
    if !(h.datatype == nifti::RGB24 && h.bitpix == 24 && h.intent_code == 0) {
        line *= h.voxel_bytes();
    }
    turn(voxels, line, usize::try_from(h.dim[2]).unwrap_or(0));
}

/// Rows from the front to the back become rows from the back to the front, DICOM's order NIfTI's
/// (`nii_flipY`): the same place in the scanner.
pub fn flip_rows(h: &mut NiftiHeader, voxels: &mut [u8], prefs: &Prefs, log: &mut Messages) {
    turned(h, 1, prefs, log);
    flip_image_rows(h, voxels);
}

/// The slices' order turned round (`nii_flipZ`): the same place in the scanner.
pub fn flip_slices(h: &mut NiftiHeader, voxels: &mut [u8], prefs: &Prefs, log: &mut Messages) {
    if h.dim[3] < 2 {
        return;
    }
    turned(h, 2, prefs, log);
    let slice = [h.dim[1], h.dim[2], h.bitpix / 8].map(|n| usize::try_from(n).unwrap_or(0));
    turn(
        voxels,
        slice.iter().product(),
        usize::try_from(h.dim[3]).unwrap_or(0),
    );
}

/// Colours in three planes a slice, as [`crate::read_image`] gives them, as the triplets NIfTI wants
/// (`nii_planar2rgb`).
pub fn to_triplets(h: &NiftiHeader, voxels: &mut [u8]) {
    let slice = [h.dim[1], h.dim[2]].map(|n| usize::try_from(n).unwrap_or(0));
    let n = slice[0] * slice[1];
    if h.datatype != nifti::RGB24 || n == 0 {
        return;
    }
    let mut planes = Vec::new();
    for slice in voxels.chunks_exact_mut(3 * n) {
        planes.clear();
        planes.extend_from_slice(slice);
        for (i, t) in slice.as_chunks_mut::<3>().0.iter_mut().enumerate() {
            t.copy_from_slice(&[planes[i], planes[n + i], planes[2 * n + i]]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn small_voxels() {
        let mut out = [0; 6];
        bits(&[0b1010_0101, 1], 3, &mut out);
        assert_eq!(out, [0, 0, 1, 0, 1, 1]);
        let mut out = [0; 4];
        twelve(&[0x21, 0x43, 0x65], 0, &mut out, true);
        assert_eq!(out, [0x21, 0x03, 0x54, 0x06]);
        twelve(&[0x12, 0x34, 0x56], 0, &mut out, false);
        assert_eq!(out, [0x23, 0x01, 0x34, 0x56]);
        let mut frame = [1, 2, 3, 4, 5, 6];
        colours(
            &mut frame,
            Colours {
                planar: false,
                ybr: false,
            },
        );
        assert_eq!(frame, [1, 4, 2, 5, 3, 6]);
        assert_eq!(rgb(76, 85, 255), [254, 0, 0]);
        assert_eq!(rgb(200, 128, 128), [200; 3]);
    }

    #[test]
    fn turning() {
        let mut v = [1, 2, 3, 4, 5, 6];
        turn(&mut v, 2, 3);
        assert_eq!(v, [5, 6, 3, 4, 1, 2]);
        turn(&mut v, 1, 2);
        assert_eq!(v, [6, 5, 4, 3, 2, 1]);
    }
}
