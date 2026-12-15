// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! FreeSurfer's direct voxel access through an `MRI`'s row pointers (`slices[z + f depth][y]` plus
//! `x` elements: `MRIvox`, `MRIFseq_vox`, `MRISseq_vox`, ...), which many `mri.cpp` functions use
//! instead of `MRIgetVoxVal`/`MRIsetVoxVal`, with their element type taken from the code (not from
//! the volume's type), and the volumes they walk given by the first one's extent and frames.
//!
//! An access is `In` the volume, `Wrapped` (inside its buffer but at another voxel: a row walked
//! past its end, or an element type wider than the volume's), or `Outside` (a row pointer the
//! volume does not have, or a place past its buffer: memory the program does not own). FS-289:
//! `Wrapped` reads give FreeSurfer's other voxel with `reproduce` and 0 by default, writes go there
//! with `reproduce` and nowhere by default; FS-290: `Outside` reads give 0 and writes go nowhere in
//! both modes. Both say so.
//!
//! A tensor volume's row pointers all hold its first voxel (FreeSurfer's allocation steps the rows
//! of every other type, not this one's): FS-960. `reproduce` walks a tensor volume's every row
//! there, from the start of its buffer; the default steps its rows as for the other types (each
//! row at its own place). Noted where a walk reaches a row but slice 0's row 0.

use std::io::Write;

use larmorx_core::defects::{FS_58, FS_289, FS_290, FS_960};
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::{self, ERROR_BADPARM, Fatal};
use larmorx_freesurfer_mri::mri::{
    MRI_FLOAT, MRI_INT, MRI_LONG, MRI_SHORT, MRI_TENSOR, MRI_UCHAR, MRI_USHRT, Mri,
};
use larmorx_freesurfer_mri::voxel::{
    int_voxel_value, short_voxel_value, uchar_voxel_value, ushort_voxel_value,
};

/// Where a direct access lands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum At {
    In(usize),
    Wrapped(usize),
    Outside,
}

/// The element of `size` bytes at `x` of row `y` of slice `sl` (`z + f depth`), with a tensor
/// volume's rows where the mode puts them (FS-960, noted).
pub(crate) fn at(g: &mut Globals, what: &str, m: &Mri, sl: i64, y: i64, x: i64, size: usize) -> At {
    let first = tensor_first(g, what, m, sl, y);
    at_rows(m, sl, y, x, size, first)
}

/// Whether row `y` of slice `sl` of `m` is found at the volume's first voxel: a tensor volume's
/// row but slice 0's row 0, with `reproduce` (FS-960, noted in both modes).
fn tensor_first(g: &mut Globals, what: &str, m: &Mri, sl: i64, y: i64) -> bool {
    let nsl = i64::from(m.vg.depth) * i64::from(m.nframes);
    if m.mtype != MRI_TENSOR
        || m.chunk.is_none()
        || (sl == 0 && y == 0)
        || !(0..nsl).contains(&sl)
        || !(0..i64::from(m.vg.height)).contains(&y)
    {
        return false;
    }
    g.notices.add(
        &FS_960,
        format!(
            "{what} walks a tensor volume's rows, which FreeSurfer finds all at its first voxel"
        ),
    );
    g.notices.reproduce()
}

/// [`at`] with the rows stepped (`first` false) or all at the first voxel (`first` true).
fn at_rows(m: &Mri, sl: i64, y: i64, x: i64, size: usize, first: bool) -> At {
    let nsl = i64::from(m.vg.depth) * i64::from(m.nframes);
    if m.chunk.is_none() || !(0..nsl).contains(&sl) || !(0..i64::from(m.vg.height)).contains(&y) {
        return At::Outside;
    }
    let row_bytes = i128::from(m.vox_per_row) * m.bytes_per_vox as i128;
    let base = if first {
        0
    } else {
        (i128::from(sl) * i128::from(m.vg.height) + i128::from(y)) * row_bytes
    };
    let b = base + i128::from(x) * size as i128;
    if b < 0 || b + size as i128 > i128::from(m.bytes_total) {
        return At::Outside;
    }
    let inrow = x >= 0 && i128::from(x) * (size as i128) + size as i128 <= row_bytes;
    if inrow && x < i64::from(m.vg.width) {
        At::In(b as usize)
    } else {
        At::Wrapped(b as usize)
    }
}

/// The byte offset of element `x0` of row `y` of slice `sl` when every element `x0..x1` of `size`
/// bytes there is [`At::In`] (a volume that is not a tensor: no notice either), so a caller can
/// [`decode`] the run straight from the buffer, element `x` at the offset plus `(x - x0) size`;
/// `None` otherwise (the caller then reads each through [`read`]). Relay 56 of track C: the
/// region walks' rows, the same values as [`read`]'s.
pub(crate) fn row_run(m: &Mri, sl: i64, y: i64, x0: i64, x1: i64, size: usize) -> Option<usize> {
    let nsl = i64::from(m.vg.depth) * i64::from(m.nframes);
    if m.mtype == MRI_TENSOR
        || m.chunk.is_none()
        || size == 0
        || x0 < 0
        || x0 >= x1
        || x1 > i64::from(m.vg.width)
        || !(0..nsl).contains(&sl)
        || !(0..i64::from(m.vg.height)).contains(&y)
    {
        return None;
    }
    let row_bytes = i128::from(m.vox_per_row) * m.bytes_per_vox as i128;
    if i128::from(x1) * size as i128 > row_bytes {
        return None;
    }
    let base = (i128::from(sl) * i128::from(m.vg.height) + i128::from(y)) * row_bytes;
    (base + i128::from(x1) * size as i128 <= i128::from(m.bytes_total))
        .then_some((base + i128::from(x0) * size as i128) as usize)
}

/// Whether the volume has the row pointer `slices[sl][y]` (FreeSurfer reads it even when it then
/// moves no voxel); FS-290 noted when it does not (FreeSurfer reads past its arrays: a crash or a
/// wild pointer).
pub(crate) fn touch(g: &mut Globals, what: &str, m: &Mri, sl: i64, y: i64) -> bool {
    let nsl = i64::from(m.vg.depth) * i64::from(m.nframes);
    let ok =
        m.chunk.is_some() && (0..nsl).contains(&sl) && (0..i64::from(m.vg.height)).contains(&y);
    if !ok {
        g.notices.add(
            &FS_290,
            format!("{what} reads a row pointer a volume does not have (its extent or frames are smaller)"),
        );
    }
    ok
}

/// The byte offset of `slices[sl][y]` plus `off` bytes, when `n` bytes from there lie in the buffer
/// (the rows stepped: its callers refuse a tensor volume first).
pub(crate) fn row_bytes_at(m: &Mri, sl: i64, y: i64, off: i64, n: usize) -> Option<usize> {
    let nsl = i64::from(m.vg.depth) * i64::from(m.nframes);
    if m.chunk.is_none() || !(0..nsl).contains(&sl) || !(0..i64::from(m.vg.height)).contains(&y) {
        return None;
    }
    let row_bytes = i128::from(m.vox_per_row) * m.bytes_per_vox as i128;
    let b =
        (i128::from(sl) * i128::from(m.vg.height) + i128::from(y)) * row_bytes + i128::from(off);
    (b >= 0 && b + n as i128 <= i128::from(m.bytes_total)).then_some(b as usize)
}

/// `memset(slices[sl][y], 0, n)`: the first `n` bytes of a row (always inside the row here; its
/// caller refuses a tensor volume first).
pub(crate) fn zero_row(m: &mut Mri, sl: i64, y: i64, n: usize) {
    if let At::In(o) | At::Wrapped(o) = at_rows(m, sl, y, 0, 1, false) {
        let chunk = m.chunk.as_mut().expect("voxels");
        let end = (o + n).min(chunk.len());
        chunk[o..end].fill(0);
    }
}

/// The bytes of one element of FreeSurfer's type `ty` (`MRIsizeof` for the direct types).
pub(crate) fn elem_size(ty: i32) -> usize {
    match ty {
        MRI_UCHAR => 1,
        MRI_SHORT | MRI_USHRT => 2,
        MRI_INT | MRI_FLOAT => 4,
        MRI_LONG => 8,
        _ => 0,
    }
}

/// A value read directly: an integer type's value or a float.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Num {
    I(i64),
    F(f32),
}

impl Num {
    /// `(float)` of the value (C's conversion: an integer rounded to nearest).
    pub(crate) fn f(self) -> f32 {
        match self {
            Num::I(v) => v as f32,
            Num::F(v) => v,
        }
    }

    /// `(double)` of the value (an integer rounded to nearest, a float exactly).
    pub(crate) fn f64(self) -> f64 {
        match self {
            Num::I(v) => v as f64,
            Num::F(v) => f64::from(v),
        }
    }
}

pub(crate) fn decode(chunk: &[u8], o: usize, ty: i32) -> Num {
    let b = |n: usize| &chunk[o..o + n];
    match ty {
        MRI_UCHAR => Num::I(i64::from(chunk[o])),
        MRI_SHORT => Num::I(i64::from(i16::from_le_bytes(b(2).try_into().expect("2")))),
        MRI_USHRT => Num::I(i64::from(u16::from_le_bytes(b(2).try_into().expect("2")))),
        MRI_INT => Num::I(i64::from(i32::from_le_bytes(b(4).try_into().expect("4")))),
        MRI_LONG => Num::I(i64::from_le_bytes(b(8).try_into().expect("8"))),
        _ => Num::F(f32::from_le_bytes(b(4).try_into().expect("4"))),
    }
}

/// The bytes of a value stored as type `ty` (C's conversions: an integer kept in the type's low
/// bits, a float as it is): the first `n` of the array (no allocation per voxel: relay 60 of
/// track A, speed only).
pub(crate) fn encode(v: Num, ty: i32) -> ([u8; 8], usize) {
    fn put<const N: usize>(b: [u8; N]) -> ([u8; 8], usize) {
        let mut a = [0u8; 8];
        a[..N].copy_from_slice(&b);
        (a, N)
    }
    match (ty, v) {
        (MRI_FLOAT, Num::F(f)) => put(f.to_le_bytes()),
        (MRI_FLOAT, Num::I(i)) => put((i as f32).to_le_bytes()),
        (_, Num::F(_)) => unreachable!("an integer type stores integers"),
        (MRI_UCHAR, Num::I(i)) => put([i as u8]),
        (MRI_SHORT | MRI_USHRT, Num::I(i)) => put((i as u16).to_le_bytes()),
        (MRI_INT, Num::I(i)) => put((i as i32).to_le_bytes()),
        (_, Num::I(i)) => put(i.to_le_bytes()),
    }
}

/// Notes FS-289 or FS-290 for an access that is not `In`; whether FreeSurfer's access is made.
fn note(g: &mut Globals, what: &str, a: At, write: bool) -> bool {
    let rw = if write { "writes" } else { "reads" };
    match a {
        At::In(_) => true,
        At::Wrapped(_) => {
            g.notices.add(
                &FS_289,
                format!("{what} {rw} another voxel of a volume (its extent or frames are smaller)"),
            );
            g.notices.reproduce()
        }
        At::Outside => {
            g.notices.add(
                &FS_290,
                format!("{what} {rw} memory outside a volume (its extent or frames are smaller)"),
            );
            false
        }
    }
}

/// A direct read of type `ty` at `(sl, y, x)`: 0 where FreeSurfer's access is not made.
pub(crate) fn read(g: &mut Globals, what: &str, m: &Mri, sl: i64, y: i64, x: i64, ty: i32) -> Num {
    let a = at(g, what, m, sl, y, x, elem_size(ty));
    let zero = if ty == MRI_FLOAT {
        Num::F(0.0)
    } else {
        Num::I(0)
    };
    match a {
        At::In(o) => decode(m.chunk.as_ref().expect("voxels"), o, ty),
        At::Wrapped(o) => {
            if note(g, what, a, false) {
                decode(m.chunk.as_ref().expect("voxels"), o, ty)
            } else {
                zero
            }
        }
        At::Outside => {
            note(g, what, a, false);
            zero
        }
    }
}

/// A direct write of `v` as type `ty` at `(sl, y, x)`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn write(
    g: &mut Globals,
    what: &str,
    m: &mut Mri,
    sl: i64,
    y: i64,
    x: i64,
    ty: i32,
    v: Num,
) {
    let a = at(g, what, m, sl, y, x, elem_size(ty));
    let o = match a {
        At::In(o) => o,
        At::Wrapped(o) => {
            if !note(g, what, a, true) {
                return;
            }
            o
        }
        At::Outside => {
            note(g, what, a, true);
            return;
        }
    };
    let (b, n) = encode(v, ty);
    m.chunk.as_mut().expect("voxels")[o..o + n].copy_from_slice(&b[..n]);
}

/// A volume without voxels walked through its row pointers: FreeSurfer crashes (FS-58); an error
/// here in both modes.
pub(crate) fn need_voxels(
    g: &mut Globals,
    err: &mut dyn Write,
    what: &str,
    m: &Mri,
) -> Result<(), Fatal> {
    if m.chunk.is_some() {
        return Ok(());
    }
    g.notices
        .add(&FS_58, format!("{what} on a volume without voxels"));
    log::error_exit(
        g,
        err,
        ERROR_BADPARM,
        &format!("{what}(): the volume has no voxels (FreeSurfer crashes here)\n"),
    )
}

/// The voxels of a volume of bytes, shorts, unsigned shorts, ints or `float`s laid out as
/// `MRIalloc` makes them (rows, slices and frames following each other, so the row pointers and
/// the buffer name the same bytes: every voxel of the extent `In` its row), with the element size;
/// `None` for any other volume (relay 60 of track C: the voxel loops read straight from it).
pub(crate) fn plain_elems(m: &Mri) -> Option<(&[u8], usize)> {
    let size = match (m.mtype, m.bytes_per_vox) {
        (MRI_UCHAR, 1) => 1usize,
        (MRI_SHORT | MRI_USHRT, 2) => 2,
        (MRI_INT | MRI_FLOAT, 4) => 4,
        _ => return None,
    };
    let (w, h, d, nf) = (m.vg.width, m.vg.height, m.vg.depth, m.nframes);
    if w < 1 || h < 1 || d < 1 || nf < 1 {
        return None;
    }
    let (w64, h64, d64) = (w as u64, h as u64, d as u64);
    let total = w64
        .checked_mul(h64)?
        .checked_mul(d64)?
        .checked_mul(nf as u64)?
        .checked_mul(size as u64)?;
    let sh = &m.shape;
    let c = m.chunk.as_deref()?;
    let plain = m.vox_per_row == w64
        && m.vox_per_slice == w64 * h64
        && m.vox_per_vol == w64 * h64 * d64
        && (sh.height, sh.depth, sh.nframes) == (i64::from(h), i64::from(d), i64::from(nf))
        && total <= m.bytes_total
        && total <= c.len() as u64;
    plain.then_some((&c[..total as usize], size))
}

/// Element `i` of a [`plain_elems`] buffer of type `ty` as a `float` (`MRIgetVoxVal`'s value:
/// an integer rounded to nearest, a `float` as it is).
#[inline(always)]
pub(crate) fn elem_f32(c: &[u8], i: usize, ty: i32) -> f32 {
    match ty {
        MRI_UCHAR => f32::from(c[i]),
        MRI_SHORT => f32::from(i16::from_le_bytes([c[2 * i], c[2 * i + 1]])),
        MRI_USHRT => f32::from(u16::from_le_bytes([c[2 * i], c[2 * i + 1]])),
        MRI_INT => {
            let b: [u8; 4] = c[4 * i..4 * i + 4].try_into().expect("four bytes");
            i32::from_le_bytes(b) as f32
        }
        _ => {
            let b: [u8; 4] = c[4 * i..4 * i + 4].try_into().expect("four bytes");
            f32::from_le_bytes(b)
        }
    }
}

/// The bytes `MRIsetVoxVal` stores for `v` in a voxel of type `ty` within the extent of a
/// [`rows::plain_elems`] volume (the value clipped to the type's range and rounded by `nint` for
/// the integer types, with their notices; a `float` as it is), into `p`.
pub(crate) fn store_as(g: &mut Globals, ty: i32, v: f32, p: &mut [u8]) {
    match ty {
        MRI_UCHAR => p[0] = uchar_voxel_value(g, v),
        MRI_SHORT => p.copy_from_slice(&short_voxel_value(g, v).to_le_bytes()),
        MRI_USHRT => p.copy_from_slice(&ushort_voxel_value(g, v).to_le_bytes()),
        MRI_INT => p.copy_from_slice(&int_voxel_value(g, v).to_le_bytes()),
        _ => p.copy_from_slice(&v.to_le_bytes()),
    }
}
