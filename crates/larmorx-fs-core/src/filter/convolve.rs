// SPDX-License-Identifier: Apache-2.0
//! The Gaussian kernel and the convolutions along an axis (`specs/freesurfer-filter.md` §9):
//! `MRIgaussian1d`, `MRIconvolve1d` and its byte, short and int forms, `MRIconvolveGaussian`.
//!
//! A convolution keeps one running sum a voxel, the weights in order. The sums of a tile of a row run side by
//! side, one weight at a time over the tile: each voxel's additions stay in FreeSurfer's order, and a
//! vector holds as many voxels as the processor's registers do. Along the rows and the slices a tile's
//! terms come from whole rows of the volume, so no walk through it takes one voxel a row.
//!
//! [`Process::mri_convolve_gaussian`] runs its three convolutions in two passes: columns and rows of a slice
//! together (the slice's first result never leaves the cache), then the slices for a few rows at a time, written
//! in place. FreeSurfer's volume between the passes is not needed.

use std::sync::atomic::{AtomicBool, Ordering};

use larmorx_core::wide::{self, Kernel};

use larmorx_core::defects::{FS_545, FS_546, FS_547, FS_548, FS_549, FS_550};

use super::{Elem, F32, I16, I32, U8, each, extents, frame, frame_mut, plain};
use crate::mri::{Mri, types};
use crate::process::{Process, Stop};
use crate::sse;
use crate::volume::{Dst, VolOut, Vols};

/// The axis along the rows (from row to row): FreeSurfer's `MRI_HEIGHT`.
pub const HEIGHT: i32 = 0;
/// The axis along the columns (from voxel to voxel in a row): `MRI_WIDTH`.
pub const WIDTH: i32 = 1;
/// The axis from slice to slice: `MRI_DEPTH`.
pub const DEPTH: i32 = 2;

/// The weights FreeSurfer's index tables reach past a volume's edge (FS-549).
const TAPS: usize = 1001;
/// The rows of a slice that the pass from slice to slice takes together.
const ROWS: usize = 8;

/// The voxel type a convolution stores (and, but for floats, reads its source as).
#[derive(Clone, Copy, PartialEq)]
enum Form {
    Byte,
    Short,
    Int,
    Float,
}

impl Form {
    fn kind(self) -> i32 {
        match self {
            Form::Byte => types::UCHAR,
            Form::Short => types::SHORT,
            Form::Int => types::INT,
            Form::Float => types::FLOAT,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Form::Byte => "MRIconvolve1dByte",
            Form::Short => "MRIconvolve1dShort",
            Form::Int => "MRIconvolve1dInt",
            Form::Float => "MRIconvolve1d",
        }
    }
}

/// Voxel `x` of the sums, in FreeSurfer's operand order (the voxel times the weight, added to the total).
fn ordered(terms: impl Iterator<Item = f32>, k: &[f32]) -> f32 {
    terms
        .zip(k)
        .fold(0.0, |t, (v, &w)| sse::add32(t, sse::mul32(v, w)))
}

/// `out[x] = Σ_i rows[i][x] k[i]`, each sum from +0 in the weights' order.
#[inline(always)]
pub(crate) fn sums<E: Elem, const BYTES: usize>(rows: &[&[E::B]], k: &[f32], out: &mut [f32]) {
    // (as many sums at once as stay in the processor's registers)
    let nan = if BYTES >= 32 {
        tiled::<E, 64>(rows, k, out)
    } else {
        tiled::<E, 32>(rows, k, out)
    };
    if nan {
        for (x, o) in out.iter_mut().enumerate() {
            if o.is_nan() {
                *o = ordered(rows.iter().map(|r| E::get(r[x])), k);
            }
        }
    }
}

/// [`sums`] in tiles of `T` voxels; whether one is a NaN.
#[inline(always)]
fn tiled<E: Elem, const T: usize>(rows: &[&[E::B]], k: &[f32], out: &mut [f32]) -> bool {
    let mut nan = false;
    for (c, o) in out.chunks_mut(T).enumerate() {
        let (from, n) = (c * T, o.len());
        let mut t = [0f32; T];
        if n == T {
            for (r, &w) in rows.iter().zip(k) {
                let r: &[E::B; T] = r[from..from + T].try_into().expect("a tile");
                for x in 0..T {
                    t[x] += E::get(r[x]) * w;
                }
            }
        } else {
            for (r, &w) in rows.iter().zip(k) {
                for (t, &v) in t.iter_mut().zip(&r[from..from + n]) {
                    *t += E::get(v) * w;
                }
            }
        }
        nan |= t[..n].iter().fold(false, |a, v| a | v.is_nan());
        o.copy_from_slice(&t[..n]);
    }
    nan
}

/// A row's sums, then stored; in the widest vectors the processor has.
struct Line<'a, 'b, S: Elem, D: Elem> {
    rows: &'a [&'b [S::B]],
    k: &'a [f32],
    t: &'a mut [f32],
    out: &'a mut [D::B],
    reproduce: bool,
}

impl<S: Elem, D: Elem> Kernel for Line<'_, '_, S, D> {
    type Out = bool;
    #[inline(always)]
    fn run<const BYTES: usize>(self) -> bool {
        sums::<S, BYTES>(self.rows, self.k, self.t);
        store::<D>(self.t, self.out, self.reproduce)
    }
}

/// Stores sums as the volume's type holds them; true when one is outside the `int` range.
#[inline(always)]
fn store<E: Elem>(sums: &[f32], out: &mut [E::B], reproduce: bool) -> bool {
    let mut odd = false;
    for (o, &v) in out.iter_mut().zip(sums) {
        let (b, differs) = E::put(v, reproduce);
        *o = b;
        odd |= differs;
    }
    odd
}

/// The place `i` of an axis of `n` voxels, the nearest one past its ends.
fn near(i: isize, n: usize) -> usize {
    i.clamp(0, n as isize - 1) as usize
}

/// A row with its ends repeated `half` voxels before it and `len - 1 - half` after it.
fn padded<B: Copy>(row: &[B], half: usize, len: usize, to: &mut Vec<B>) {
    to.clear();
    to.extend(std::iter::repeat_n(row[0], half));
    to.extend_from_slice(row);
    to.extend(std::iter::repeat_n(row[row.len() - 1], len - 1 - half));
}

/// One convolution of a source frame into a destination's slices.
struct Pass<'a, S: Elem> {
    src: &'a [S::B],
    /// Columns, rows and slices of the source.
    n: [usize; 3],
    k: &'a [f32],
    axis: i32,
}

impl<S: Elem> Pass<'_, S> {
    fn row(&self, y: usize, z: usize) -> &[S::B] {
        let [w, h, _] = self.n;
        &self.src[(z * h + y) * w..][..w]
    }

    /// Row `(y, z)` of the result into `out` (`pad` and `t` scratch); true when a sum was outside the `int` range.
    fn line<'s, D: Elem>(
        &'s self,
        [y, z]: [usize; 2],
        pad: &'s mut Vec<S::B>,
        t: &mut [f32],
        out: &mut [D::B],
        reproduce: bool,
    ) -> bool {
        let ([w, h, d], len) = (self.n, self.k.len());
        let half = len / 2;
        let mut few: [&[S::B]; 32] = [&[]; 32];
        let mut many = Vec::new();
        let rows: &mut [&[S::B]] = if len <= few.len() {
            &mut few[..len]
        } else {
            many.resize(len, &[][..]);
            &mut many
        };
        if self.axis == WIDTH {
            padded(self.row(y, z), half, len, pad);
            for (i, r) in rows.iter_mut().enumerate() {
                *r = &pad[i..i + w];
            }
        } else {
            for (i, r) in rows.iter_mut().enumerate() {
                let off = i as isize - half as isize;
                *r = if self.axis == HEIGHT {
                    self.row(near(y as isize + off, h), z)
                } else {
                    self.row(y, near(z as isize + off, d))
                };
            }
        }
        wide::run(Line::<S, D> {
            rows,
            k: self.k,
            t,
            out,
            reproduce,
        })
    }

    /// The whole convolution into a frame of `dw` columns and `dh` rows; true when a sum was outside
    /// the `int` range.
    fn run<D: Elem>(
        &self,
        dst: &mut [u8],
        [dw, dh]: [usize; 2],
        reproduce: bool,
        threads: usize,
    ) -> bool {
        let [w, h, d] = self.n;
        let odd = AtomicBool::new(false);
        let slices: Vec<_> = D::all_mut(dst)
            .chunks_mut(dw * dh)
            .take(d)
            .enumerate()
            .collect();
        each(threads, slices, |(z, s)| {
            let (mut pad, mut t) = (Vec::new(), vec![0f32; w]);
            for (y, o) in s.chunks_mut(dw).take(h).enumerate() {
                if self.line::<D>([y, z], &mut pad, &mut t, &mut o[..w], reproduce) {
                    odd.store(true, Ordering::Relaxed);
                }
            }
        });
        odd.into_inner()
    }
}

/// The three convolutions of [`Process::mri_convolve_gaussian`] of one frame (an axis of one voxel is
/// copied); true when a sum was outside the `int` range.
fn separable<E: Elem>(
    src: &[u8],
    dst: &mut [u8],
    n: [usize; 3],
    k: &[f32],
    reproduce: bool,
    threads: usize,
) -> bool {
    let [w, h, d] = n;
    let (half, len) = (k.len() / 2, k.len());
    let odd = AtomicBool::new(false);
    let src = E::all(src);
    // columns, then rows, a slice at a time
    each(
        threads,
        E::all_mut(dst)
            .chunks_mut(w * h)
            .zip(src.chunks(w * h))
            .collect(),
        |(o, s): (&mut [E::B], &[E::B])| {
            let mut t = vec![0f32; w];
            let mut bad = false;
            let mut first = Vec::with_capacity(if h > 1 { w * h } else { 0 });
            let to: &mut [E::B] = if h > 1 {
                first.extend_from_slice(s);
                &mut first
            } else {
                &mut *o
            };
            if w > 1 {
                let p = Pass::<E> {
                    src: s,
                    n: [w, h, 1],
                    k,
                    axis: WIDTH,
                };
                let mut pad = Vec::with_capacity(w + len);
                for (y, r) in to.chunks_mut(w).enumerate() {
                    bad |= p.line::<E>([y, 0], &mut pad, &mut t, r, reproduce);
                }
            } else if h <= 1 {
                to.copy_from_slice(s);
            }
            if h > 1 {
                let p = Pass::<E> {
                    src: &first,
                    n: [w, h, 1],
                    k,
                    axis: HEIGHT,
                };
                for (y, r) in o.chunks_mut(w).enumerate() {
                    bad |= p.line::<E>([y, 0], &mut Vec::new(), &mut t, r, reproduce);
                }
            }
            if bad {
                odd.store(true, Ordering::Relaxed);
            }
        },
    );
    if d > 1 {
        // from slice to slice, a few rows at a time, in place
        let tile = ROWS.min(h);
        let mut tiles: Vec<Vec<&mut [E::B]>> = (0..h.div_ceil(tile))
            .map(|_| Vec::with_capacity(d))
            .collect();
        for slice in E::all_mut(dst).chunks_mut(w * h) {
            for (t, rows) in tiles.iter_mut().zip(slice.chunks_mut(tile * w)) {
                t.push(rows);
            }
        }
        each(threads, tiles, |mut rows| {
            let m = rows[0].len();
            let mut old = Vec::with_capacity(m * d);
            for r in &rows {
                old.extend_from_slice(r);
            }
            let mut t = vec![0f32; m];
            let mut from: Vec<&[E::B]> = Vec::with_capacity(len);
            let mut bad = false;
            for (z, o) in rows.iter_mut().enumerate() {
                from.clear();
                from.extend(
                    (0..len)
                        .map(|i| &old[near(z as isize + i as isize - half as isize, d) * m..][..m]),
                );
                bad |= wide::run(Line::<E, E> {
                    rows: &from,
                    k,
                    t: &mut t,
                    out: o,
                    reproduce,
                });
            }
            if bad {
                odd.store(true, Ordering::Relaxed);
            }
        });
    }
    odd.into_inner()
}

impl Process {
    /// `MRIgaussian1d(sigma, max_len)` (§9): the weights as a float volume of one row.
    pub fn mri_gaussian_1d(&mut self, sigma: f32, max_len: i32) -> Result<Mri, Stop> {
        let mut len = self.nint(f64::from(sse::mul32(8.0, sigma))).wrapping_add(1);
        if len % 2 == 0 {
            len = len.wrapping_add(1);
        }
        if max_len > 0 && max_len < len {
            len = max_len;
        }
        let half = len / 2;
        let len = len.max(1);
        let mut m = self.mri_alloc_sequence(len, 1, 1, types::FLOAT, 1)?;
        let mut k = vec![0f32; len as usize];
        if len == 1 {
            k[0] = 1.0;
        } else {
            let two = sse::mul32(2.0, sigma);
            let e2 = sse::narrow(std::f64::consts::E * std::f64::consts::E);
            let c = 1.0 / (16.0 * e2);
            let mut norm = 0f32;
            for (x, k) in k.iter_mut().enumerate() {
                let f = (x as i32 - half) as f32;
                let a = f.abs();
                *k = if a <= two {
                    let q = sse::div32(-f * f, sse::mul32(sigma, two));
                    sse::narrow(self.libm(
                        "exp",
                        sse::widen(q),
                        larmorx_core::math::exp,
                        larmorx_core::math::exp_glibc,
                    ))
                } else if two < a && a <= sse::mul32(4.0, sigma) {
                    let r = sse::sub64(4.0, sse::div64(f64::from(a), f64::from(sigma)));
                    sse::mul32(c, sse::narrow(self.libm_pow(r, 4.0)))
                } else {
                    0.0
                };
                norm = sse::add32(norm, *k);
            }
            for k in &mut k {
                *k = sse::div32(*k, norm);
            }
        }
        for (b, k) in F32::all_mut(frame_mut(&mut m, 0)).iter_mut().zip(k) {
            *b = k.to_le_bytes();
        }
        Ok(m)
    }

    /// `MRIconvolve1d(src, dst, k, len, axis, src_frame, dst_frame)` (§9), `k` the weights.
    #[allow(clippy::too_many_arguments)]
    pub fn mri_convolve_1d(
        &mut self,
        src: &mut Mri,
        dst: Dst,
        k: &[f32],
        axis: i32,
        src_frame: i32,
        dst_frame: i32,
        threads: usize,
    ) -> Result<VolOut, Stop> {
        let mut v = Vols::new(src, None, dst);
        if one_voxel(v.a(), axis) {
            if v.d_is_a() {
                let c = v.a().clone();
                self.mri_copy(&c, Some(v.d_mut()))?;
            } else if v.has_dst() {
                let (a, d) = v.a_and_d();
                self.mri_copy(a, Some(d))?;
            } else {
                let c = self.mri_copy(v.a(), None)?.new_object();
                let Some(c) = c else {
                    return Ok(VolOut::Nothing);
                };
                v.set_dst(c);
            }
            return Ok(v.out());
        }
        if !v.has_dst() {
            let [w, h, d] = [v.a().geom.width, v.a().geom.height, v.a().geom.depth];
            let m = self.mri_alloc_sequence(w, h, d, types::FLOAT, 1)?;
            v.set_dst(m);
        }
        let form = match v.d().kind {
            types::UCHAR => Form::Byte,
            types::SHORT => Form::Short,
            types::INT => Form::Int,
            types::FLOAT => Form::Float,
            other => {
                self.refused(&format!(
                    "MRIconvolve1d: unsupported dst pixel format {other}"
                ));
                return Ok(VolOut::Nothing);
            }
        };
        self.convolve_axis(v, form, k, axis, [src_frame, dst_frame], threads)
    }

    /// `MRIconvolve1dByte`, `MRIconvolve1dShort` or `MRIconvolve1dInt` (§9), by the type they store
    /// (`UCHAR`, `SHORT` or `INT`; another is an error of the caller, answered with nothing).
    #[allow(clippy::too_many_arguments)]
    pub fn mri_convolve_1d_whole(
        &mut self,
        kind: i32,
        src: &mut Mri,
        dst: Dst,
        k: &[f32],
        axis: i32,
        src_frame: i32,
        dst_frame: i32,
        threads: usize,
    ) -> Result<VolOut, Stop> {
        let form = match kind {
            types::UCHAR => Form::Byte,
            types::SHORT => Form::Short,
            types::INT => Form::Int,
            _ => return Ok(VolOut::Nothing),
        };
        let mut v = Vols::new(src, None, dst);
        if !v.has_dst() {
            let [w, h, d] = [v.a().geom.width, v.a().geom.height, v.a().geom.depth];
            let m = self.mri_alloc_sequence(w, h, d, form.kind(), 1)?;
            v.set_dst(m);
        }
        if v.d().kind != kind {
            let msg = format!(
                "{}: unsupported dst pixel format {}",
                form.name(),
                v.d().kind
            );
            self.refused(&msg);
            return Ok(VolOut::Nothing);
        }
        self.convolve_axis(v, form, k, axis, [src_frame, dst_frame], threads)
    }

    fn refused(&mut self, message: &str) {
        self.error_printf(crate::process::codes::UNSUPPORTED, message.as_bytes());
    }

    fn convolve_axis(
        &mut self,
        mut v: Vols,
        form: Form,
        k: &[f32],
        axis: i32,
        [sf, df]: [i32; 2],
        threads: usize,
    ) -> Result<VolOut, Stop> {
        let kind = v.a().kind;
        if form == Form::Byte && kind != types::UCHAR && kind != types::FLOAT {
            self.refused(&format!("MRIconvolve1d: unsupported pixel format {kind}"));
            return Ok(VolOut::Nothing);
        }
        if ![HEIGHT, WIDTH, DEPTH].contains(&axis) {
            return Ok(v.out());
        }
        if k.len() > TAPS {
            self.note(
                &FS_549,
                "a convolution by more than 1,001 weights: the edge voxel past FreeSurfer's index tables",
            );
        }
        let (s, d) = (extents(v.a()), extents(v.d()));
        let holds = s.iter().zip(&d).all(|(s, d)| s <= d)
            && (0..v.a().nframes).contains(&sf)
            && (0..v.d().nframes).contains(&df);
        if !holds {
            if !self.mode().reproduce() {
                self.note(
                    &FS_546,
                    "a convolution into a smaller volume, or of a frame a volume does not have: refused",
                );
                return Ok(VolOut::Nothing);
            }
            self.note(
                &FS_546,
                "a convolution into a smaller volume, or of a frame a volume does not have: other voxels",
            );
        }
        let same = kind == form.kind() || (form == Form::Float && kind == types::UCHAR);
        if holds
            && same
            && !v.d_is_a()
            && !k.is_empty()
            && s.iter().all(|&e| e > 0)
            && plain(v.a(), sf)
            && plain(v.d(), df)
        {
            let reproduce = self.mode().reproduce();
            let (a, dst) = v.a_and_d();
            let (from, to) = (frame(a, sf), frame_mut(dst, df));
            let e = [d[0], d[1]];
            macro_rules! run {
                ($s:ident, $d:ident) => {
                    Pass::<$s> {
                        src: $s::all(from),
                        n: s,
                        k,
                        axis,
                    }
                    .run::<$d>(to, e, reproduce, threads)
                };
            }
            let odd = match (form, kind) {
                (Form::Byte, _) => run!(U8, U8),
                (Form::Short, _) => run!(I16, I16),
                (Form::Int, _) => run!(I32, I32),
                (Form::Float, types::UCHAR) => run!(U8, F32),
                (Form::Float, _) => run!(F32, F32),
            };
            if odd {
                self.odd_sum();
            }
            return Ok(v.out());
        }
        self.convolve_slowly(&mut v, form, k, axis, [sf, df])?;
        Ok(v.out())
    }

    /// The notice of a sum outside the `int` range (FS-12).
    fn odd_sum(&mut self) {
        self.nint(f64::NAN);
    }

    /// Every voxel by FreeSurfer's rules: volumes of other types, smaller or incomplete ones.
    fn convolve_slowly(
        &mut self,
        v: &mut Vols,
        form: Form,
        k: &[f32],
        axis: i32,
        [sf, df]: [i32; 2],
    ) -> Result<(), Stop> {
        let name = form.name();
        let (w, h, d) = (v.a().geom.width, v.a().geom.height, v.a().geom.depth);
        if w <= 0 || h <= 0 || d <= 0 {
            return Ok(());
        }
        let kind = v.a().kind;
        let direct = form != Form::Float || kind == types::UCHAR || kind == types::FLOAT;
        if direct {
            self.direct_needs_voxels(v.a(), name)?;
        }
        self.direct_needs_voxels(v.d(), name)?;
        let reproduce = self.mode().reproduce();
        // the bytes one voxel is read as
        let read = if form == Form::Float {
            kind
        } else {
            form.kind()
        };
        let as_other = form != Form::Float && read != kind;
        if as_other {
            let how = if reproduce {
                "its bytes read as the destination's type"
            } else {
                "its values read"
            };
            self.note(
                &FS_547,
                format!("a convolution of a volume of another type: {how}"),
            );
        }
        let half = (k.len() / 2) as i32;
        let ends = [h, w, d][axis as usize];
        for z in 0..d {
            for y in 0..h {
                for x in 0..w {
                    let mut t = 0f32;
                    for (i, &weight) in k.iter().enumerate() {
                        let at = [y, x, z][axis as usize] + i as i32 - half;
                        let edge = at.clamp(0, ends - 1);
                        let mut c = [x, y, z];
                        let axis = [1, 0, 2][axis as usize];
                        c[axis] = edge;
                        let value = if !direct {
                            if at != edge {
                                let how = if reproduce {
                                    "FreeSurfer's voxel there"
                                } else {
                                    "the edge voxel"
                                };
                                self.note(&FS_545, format!("a convolution past the end of a row, column or slice of this type: {how}"));
                                if reproduce {
                                    c[axis] = at;
                                }
                            }
                            self.mri_get_vox_val(v.a(), c[0], c[1], c[2], sf, 0)?
                        } else if as_other && !reproduce {
                            self.mri_get_vox_val(v.a(), c[0], c[1], c[2], sf, 0)?
                        } else {
                            let n = if read == types::UCHAR {
                                1
                            } else if read == types::SHORT {
                                2
                            } else {
                                4
                            };
                            let place = self.place_of(
                                v.a(),
                                c[0].into(),
                                c[1].into(),
                                c[2].into(),
                                sf.into(),
                                n,
                            );
                            let b = self.direct_read8(v.a(), place, n as usize, name);
                            let b4 = [b[0], b[1], b[2], b[3]];
                            match read {
                                types::UCHAR => f32::from(b[0]),
                                types::SHORT => f32::from(i16::from_le_bytes([b[0], b[1]])),
                                types::INT => i32::from_le_bytes(b4) as f32,
                                _ => f32::from_le_bytes(b4),
                            }
                        };
                        t = sse::add32(t, sse::mul32(value, weight));
                    }
                    let b = if form == Form::Float {
                        t.to_le_bytes()
                    } else {
                        self.nint(f64::from(t)).to_le_bytes()
                    };
                    let n = match form {
                        Form::Byte => 1,
                        Form::Short => 2,
                        _ => 4,
                    };
                    let place = self.place_of(v.d(), x.into(), y.into(), z.into(), df.into(), n);
                    self.direct_write(v.d_mut(), place, &b[..n as usize], name);
                }
            }
        }
        Ok(())
    }

    /// `MRIconvolveGaussian(src, dst, kernel)` (§9): every frame convolved along the columns, the rows and
    /// the slices with the `width` weights of `kernel`; the source may be its own destination.
    pub fn mri_convolve_gaussian(
        &mut self,
        src: &mut Mri,
        dst: Dst,
        kernel: &Mri,
        threads: usize,
    ) -> Result<VolOut, Stop> {
        let mut v = Vols::new(src, None, dst);
        let in_place = v.d_is_a();
        if !v.has_dst() || in_place {
            let c = self.mri_clone_new(v.a())?;
            v.set_dst(c);
        }
        if v.d().kind != v.a().kind {
            self.put_err(b"MRIconvolveGaussian: Source and destination types differ!\n");
            self.flush();
            return Err(Stop::Exit(1));
        }
        if v.a().nframes < 1 {
            self.note(&FS_550, "the separable convolution of a volume without frames: refused (FreeSurfer crashes)");
            return Ok(VolOut::Nothing);
        }
        if kernel.kind != types::FLOAT {
            self.note(&FS_548, "a convolution's kernel volume that is not float: refused (FreeSurfer reads its memory as floats)");
            return Ok(VolOut::Nothing);
        }
        self.direct_needs_voxels(kernel, "MRIconvolveGaussian")?;
        let n = kernel.geom.width.max(0) as usize;
        let k: Vec<f32> = F32::all(kernel.voxels.as_deref().unwrap_or(&[]))
            .iter()
            .take(n)
            .map(|&b| f32::from_le_bytes(b))
            .collect();
        for f in 0..v.a().nframes {
            if !self.convolve_frame(&mut v, &k, f, threads)? {
                self.convolve_frame_slowly(&mut v, &k, f, threads)?;
            }
        }
        {
            let (a, d) = v.a_and_d();
            self.copy_header_into(a, d)?;
        }
        if in_place {
            let VolOut::New(d) = v.out() else {
                return Ok(VolOut::Nothing);
            };
            self.mri_copy(&d, Some(src))?;
            return Ok(VolOut::Src);
        }
        Ok(v.out())
    }

    /// One frame in two passes; false (nothing done) for a call the plain volumes' path does not cover.
    fn convolve_frame(
        &mut self,
        v: &mut Vols,
        k: &[f32],
        f: i32,
        threads: usize,
    ) -> Result<bool, Stop> {
        let (s, d) = (extents(v.a()), extents(v.d()));
        let kind = v.a().kind;
        let one = s.contains(&1);
        if s != d
            || s.contains(&0)
            || k.is_empty()
            || k.len() > TAPS
            || (one && (v.a().nframes != 1 || v.d().nframes != 1))
            || ![types::UCHAR, types::SHORT, types::INT, types::FLOAT].contains(&kind)
            || !plain(v.a(), f)
            || !plain(v.d(), f)
        {
            return Ok(false);
        }
        let reproduce = self.mode().reproduce();
        let (a, dst) = v.a_and_d();
        let (from, to) = (frame(a, f), frame_mut(dst, f));
        let odd = match kind {
            types::UCHAR => separable::<U8>(from, to, s, k, reproduce, threads),
            types::SHORT => separable::<I16>(from, to, s, k, reproduce, threads),
            types::INT => separable::<I32>(from, to, s, k, reproduce, threads),
            _ => separable::<F32>(from, to, s, k, reproduce, threads),
        };
        if odd {
            self.odd_sum();
        }
        Ok(true)
    }

    /// One frame through FreeSurfer's volume between the convolutions, step by step.
    fn convolve_frame_slowly(
        &mut self,
        v: &mut Vols,
        k: &[f32],
        f: i32,
        threads: usize,
    ) -> Result<(), Stop> {
        let (a, d) = v.a_and_d();
        let mut t = match self.mri_copy_frame(a, Dst::New, f, 0)? {
            VolOut::New(t) => t,
            _ => return Ok(()),
        };
        self.mri_convolve_1d(a, Dst::Given(&mut t), k, WIDTH, f, 0, threads)?;
        self.mri_convolve_1d(&mut t, Dst::Given(d), k, HEIGHT, 0, f, threads)?;
        self.mri_convolve_1d(d, Dst::Given(&mut t), k, DEPTH, f, 0, threads)?;
        self.mri_copy_frame(&mut t, Dst::Given(d), 0, f)?;
        Ok(())
    }
}

/// Whether the volume has one voxel along the axis.
fn one_voxel(m: &Mri, axis: i32) -> bool {
    let g = &m.geom;
    match axis {
        HEIGHT => g.height == 1,
        WIDTH => g.width == 1,
        DEPTH => g.depth == 1,
        _ => false,
    }
}
