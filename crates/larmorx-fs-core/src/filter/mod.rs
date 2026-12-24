// SPDX-License-Identifier: Apache-2.0
//! FreeSurfer 8.2.0's volume filters (`fs.filter`), a clean room of `specs/freesurfer-filter.md` (the functions `mri_segment`,
//! `mri_normalize`, `mri_fill`, `mri_binarize` and `mri_watershed` use: its plans §41 to §44):
//!
//! - the distance maps (§2 to §6, `distance`);
//! - the Gaussian kernel and the convolutions (§9, `convolve`), the matrix smoothing (§10, `smooth`), the window
//!   statistics and the Sobel derivatives (§11, §13, `window`);
//! - the white-matter border classification (§14, `border`) and the non-parametric one (§20, `nonpar`);
//! - the connected components (§15, `components`), the clusters, islands and holes (§19, `clusters`), the
//!   connected segments (§22, `segments`);
//! - the Voronoi diagram and the soap bubble (§24, `voronoi`);
//! - the intensity normalisation (§26, `normalize`; §28, `levels`; §30, `snr`);
//! - the planes of least variance (§39, `planes`) and the thin strands (`strands`).
//!
//! **How it is built.** Every filter has one path for the volumes programs work on (a source and a
//! destination that hold what the call names) and one that follows FreeSurfer's rules voxel by voxel for
//! every other call. The first walks memory in its own order, in tiles that stay in the cache, with
//! sums written so that a processor's vectors take many voxels at a time, on `threads` threads; its
//! results are the second's bit for bit, for any number of threads. A sum that ends in a NaN is made
//! again in FreeSurfer's operand order (`sse`), so the NaN's bits are FreeSurfer's too.
//!
//! `threads` is explicit in every call that uses several (1: no pool, no other thread; 0: every
//! processor).

// (a comparison written as FreeSurfer's rule states it: a NaN is on the other side)
#![allow(clippy::neg_cmp_op_on_partial_ord)]

pub mod border;
pub mod clusters;
pub mod components;
pub mod convolve;
pub mod distance;
pub mod levels;
pub mod nonpar;
pub mod normalize;
pub mod planes;
mod runs;
pub mod segments;
pub mod smooth;
pub mod snr;
pub mod strands;
pub mod voronoi;
pub mod window;

use std::sync::Mutex;

use larmorx_core::parallel::{resolve_threads, with_threads};
use rayon::prelude::*;

use crate::diag::double_to_int;
use crate::mri::{Mri, types};
use crate::process::{Process, Stop};

/// Runs `f` on every item, on `threads` threads, one item at a time (which thread takes an item is
/// never part of a result).
pub(crate) fn each<I: Send, F: Fn(I) + Sync + Send>(threads: usize, items: Vec<I>, f: F) {
    let n = resolve_threads(threads).min(items.len());
    if n <= 1 {
        items.into_iter().for_each(f);
        return;
    }
    // (taken inside the pool; left here when no pool of that size is to be had)
    let work = Mutex::new(items);
    let take = || std::mem::take(&mut *work.lock().unwrap_or_else(|e| e.into_inner()));
    let ran = with_threads(n, || take().into_par_iter().with_max_len(1).for_each(&f));
    if ran.is_err() {
        take().into_iter().for_each(f);
    }
}

/// [`each`] with an answer an item, in the items' order.
pub(crate) fn map<I: Send, O: Send, F: Fn(I) -> O + Sync + Send>(
    threads: usize,
    items: Vec<I>,
    f: F,
) -> Vec<O> {
    let mut out: Vec<Option<O>> = items.iter().map(|_| None).collect();
    each(
        threads,
        items.into_iter().zip(out.iter_mut()).collect(),
        |(i, o)| *o = Some(f(i)),
    );
    out.into_iter().flatten().collect()
}

/// A voxel type as it lies in a volume's buffer.
pub(crate) trait Elem {
    /// The voxel's bytes.
    type B: Copy + Send + Sync;
    fn all(v: &[u8]) -> &[Self::B];
    fn all_mut(v: &mut [u8]) -> &mut [Self::B];
    /// The voxel's value (`MRIgetVoxVal`'s).
    fn get(b: Self::B) -> f32;
    /// `nint(v)` in the type's low bits, or `v` itself for floats; true when `v` is outside the
    /// `int` range (FS-12).
    fn put(v: f32, reproduce: bool) -> (Self::B, bool);
}

macro_rules! elem {
    ($name:ident, $t:ty, $n:expr, $kind:ident) => {
        #[doc = concat!("`", stringify!($kind), "`'s voxels.")]
        pub(crate) struct $name;
        impl Elem for $name {
            type B = [u8; $n];
            #[inline(always)]
            fn all(v: &[u8]) -> &[Self::B] {
                v.as_chunks::<$n>().0
            }
            #[inline(always)]
            fn all_mut(v: &mut [u8]) -> &mut [Self::B] {
                v.as_chunks_mut::<$n>().0
            }
            #[inline(always)]
            fn get(b: Self::B) -> f32 {
                <$t>::from_le_bytes(b) as f32
            }
            #[inline(always)]
            fn put(v: f32, reproduce: bool) -> (Self::B, bool) {
                let x = f64::from(v);
                let y = if x < 0.0 { x - 0.5 } else { x + 0.5 };
                if y > -2147483649.0 && y < 2147483648.0 {
                    ((y as i32 as $t).to_le_bytes(), false)
                } else {
                    let (i, differs) = double_to_int(y, reproduce);
                    ((i as $t).to_le_bytes(), differs)
                }
            }
        }
    };
}
elem!(U8, u8, 1, UCHAR);
elem!(I16, i16, 2, SHORT);
elem!(I32, i32, 4, INT);

/// `MRI_FLOAT`'s voxels.
pub(crate) struct F32;
impl Elem for F32 {
    type B = [u8; 4];
    #[inline(always)]
    fn all(v: &[u8]) -> &[Self::B] {
        v.as_chunks::<4>().0
    }
    #[inline(always)]
    fn all_mut(v: &mut [u8]) -> &mut [Self::B] {
        v.as_chunks_mut::<4>().0
    }
    #[inline(always)]
    fn get(b: Self::B) -> f32 {
        f32::from_le_bytes(b)
    }
    #[inline(always)]
    fn put(v: f32, _: bool) -> (Self::B, bool) {
        (v.to_le_bytes(), false)
    }
}

impl F32 {
    /// The floats of a whole volume of floats, to write.
    pub(crate) fn all_mut_of(m: &mut Mri) -> &mut [[u8; 4]] {
        F32::all_mut(m.voxels.as_deref_mut().unwrap_or(&mut []))
    }
}

/// A volume's extents as sizes (0 for a negative one).
pub(crate) fn extents(m: &Mri) -> [usize; 3] {
    [m.geom.width, m.geom.height, m.geom.depth].map(|e| e.max(0) as usize)
}

/// Whether frame `f` of the volume lies whole in its buffer, rows after rows.
pub(crate) fn plain(m: &Mri, f: i32) -> bool {
    let [w, h, d] = extents(m);
    let whole = w
        .checked_mul(h)
        .and_then(|n| n.checked_mul(d))
        .and_then(|n| n.checked_mul(m.nframes.max(0) as usize))
        .and_then(|n| n.checked_mul(m.bytes_per_vox as usize));
    m.kind != types::TENSOR
        && (0..m.nframes).contains(&f)
        && m.voxels.as_ref().is_some_and(|v| Some(v.len()) == whole)
}

/// The bytes of frame `f` of a [`plain`] volume.
pub(crate) fn frame(m: &Mri, f: i32) -> &[u8] {
    let [w, h, d] = extents(m);
    let n = w * h * d * m.bytes_per_vox as usize;
    &m.voxels.as_deref().unwrap_or(&[])[n * f as usize..][..n]
}

/// [`frame`], to write.
pub(crate) fn frame_mut(m: &mut Mri, f: i32) -> &mut [u8] {
    let [w, h, d] = extents(m);
    let n = w * h * d * m.bytes_per_vox as usize;
    &mut m.voxels.as_deref_mut().unwrap_or(&mut [])[n * f as usize..][..n]
}

/// `MRIsetVoxVal(m, voxel i of frame 0, v)` for a finite value and a [`plain`] volume of bytes or floats; false (nothing done) for others.
#[inline]
pub(crate) fn set_plain(m: &mut Mri, i: usize, v: f32) -> bool {
    let kind = m.kind;
    let Some(b) = m.voxels.as_deref_mut() else {
        return false;
    };
    if !v.is_finite() {
        return false;
    }
    match kind {
        types::FLOAT => F32::all_mut(b)[i] = v.to_le_bytes(),
        types::UCHAR => b[i] = (f64::from(v.clamp(0.0, 255.0)) + 0.5) as u8,
        _ => return false,
    }
    true
}

/// Row `(y, z)` of frame `f` of a [`plain`] volume as floats (`MRIgetVoxVal`'s values), written into
/// `out` (the volume's width); false for a type without values.
pub(crate) fn row_values(m: &Mri, f: i32, y: usize, z: usize, out: &mut [f32]) -> bool {
    fn copy<E: Elem>(v: &[u8], from: usize, out: &mut [f32]) {
        for (o, &b) in out.iter_mut().zip(&E::all(v)[from..]) {
            *o = E::get(b);
        }
    }
    let [w, h, _] = extents(m);
    let (v, from) = (frame(m, f), (z * h + y) * w);
    match m.kind {
        types::UCHAR => copy::<U8>(v, from, out),
        types::SHORT => copy::<I16>(v, from, out),
        types::INT | types::RGB => copy::<I32>(v, from, out),
        types::FLOAT => copy::<F32>(v, from, out),
        types::USHRT => {
            for (o, &b) in out.iter_mut().zip(&v.as_chunks::<2>().0[from..]) {
                *o = f32::from(u16::from_le_bytes(b));
            }
        }
        types::LONG => {
            for (o, &b) in out.iter_mut().zip(&v.as_chunks::<8>().0[from..]) {
                *o = i64::from_le_bytes(b) as f32;
            }
        }
        _ => return false,
    }
    true
}

/// `MRIgetVoxVal` of row `(y, z)` of frame `f` of any volume, into `out` (the volume's width).
pub(crate) fn get_row(
    p: &mut Process,
    m: &Mri,
    f: i32,
    y: usize,
    z: usize,
    out: &mut [f32],
) -> Result<(), Stop> {
    if plain(m, f) && row_values(m, f, y, z, out) {
        return Ok(());
    }
    for (x, o) in out.iter_mut().enumerate() {
        *o = p.mri_get_vox_val(m, x as i32, y as i32, z as i32, f, 0)?;
    }
    Ok(())
}

/// `MRIsetVoxVal` of row `(y, z)` of frame `f`: the whole row where every value is one the type rounds without a
/// question (a number, for an `int` within its range), one by one elsewhere.
pub(crate) fn put_row(
    p: &mut Process,
    m: &mut Mri,
    f: i32,
    y: usize,
    z: usize,
    values: &[f32],
) -> Result<(), Stop> {
    fn put<const N: usize>(b: &mut [u8], from: usize, v: &[f32], one: impl Fn(f32) -> [u8; N]) {
        for (o, &v) in b.as_chunks_mut::<N>().0[from..].iter_mut().zip(v) {
            *o = one(v);
        }
    }
    // (halves away from 0, in double precision)
    let near = |v: f32, lo: f32, hi: f32| {
        let x = f64::from(v.clamp(lo, hi));
        if x < 0.0 { x - 0.5 } else { x + 0.5 }
    };
    let numbers = || values.iter().fold(true, |ok, v| ok & !v.is_nan());
    let [w, h, _] = extents(m);
    let from = (z * h + y) * w;
    let kind = m.kind;
    let whole = plain(m, f)
        && match kind {
            types::FLOAT => true,
            types::UCHAR | types::SHORT | types::USHRT => numbers(),
            types::INT => values
                .iter()
                .fold(true, |ok, v| ok & (v.abs() < 2_147_483_520.0)),
            _ => false,
        };
    if whole {
        let b = frame_mut(m, f);
        match kind {
            types::FLOAT => put(b, from, values, f32::to_le_bytes),
            types::UCHAR => put(b, from, values, |v| [near(v, 0.0, 255.0) as u8]),
            types::SHORT => put(b, from, values, |v| {
                (near(v, -32768.0, 32767.0) as i16).to_le_bytes()
            }),
            types::USHRT => put(b, from, values, |v| {
                (near(v, 0.0, 65535.0) as u16).to_le_bytes()
            }),
            _ => put(b, from, values, |v| {
                (near(v, -2_147_483_648.0, 2_147_483_648.0) as i32).to_le_bytes()
            }),
        }
        return Ok(());
    }
    for (x, &v) in values.iter().enumerate() {
        p.mri_set_vox_val(m, x as i32, y as i32, z as i32, f, v, 0)?;
    }
    Ok(())
}

/// Frame `f` of a [`plain`] volume as floats, columns fastest ([`row_values`]); `None` for a volume that is
/// not plain or whose type has no values.
pub(crate) fn values(m: &Mri, f: i32) -> Option<Vec<f32>> {
    if !plain(m, f) {
        return None;
    }
    let [w, h, d] = extents(m);
    let mut out = larmorx_core::pages::zeros::<f32>(w * h * d);
    for z in 0..d {
        for y in 0..h {
            if !row_values(m, f, y, z, &mut out[(z * h + y) * w..][..w]) {
                return None;
            }
        }
    }
    Some(out)
}

/// A frame's values (`MRIgetVoxVal`) in memory order: the volume's own voxels where they can be read as they lie.
pub(crate) enum Values<'a> {
    Bytes(&'a [u8]),
    Floats(&'a [[u8; 4]]),
    Own(Vec<f32>),
}

impl Values<'_> {
    pub(crate) fn of<'a>(p: &mut Process, m: &'a Mri, f: i32) -> Result<Values<'a>, Stop> {
        if plain(m, f) {
            match m.kind {
                types::UCHAR => return Ok(Values::Bytes(frame(m, f))),
                types::FLOAT => return Ok(Values::Floats(F32::all(frame(m, f)))),
                _ => {}
            }
        }
        Ok(Values::Own(match values(m, f) {
            Some(v) => v,
            None => p.values_slowly(m, f)?,
        }))
    }

    #[inline]
    pub(crate) fn get(&self, i: usize) -> f32 {
        match self {
            Values::Bytes(v) => v[i].into(),
            Values::Floats(v) => f32::from_le_bytes(v[i]),
            Values::Own(v) => v[i],
        }
    }

    /// The values from place `from` on.
    pub(crate) fn copy(&self, from: usize, out: &mut [f32]) {
        let n = out.len();
        match self {
            Values::Bytes(v) => {
                for (o, &v) in out.iter_mut().zip(&v[from..from + n]) {
                    *o = v.into();
                }
            }
            Values::Floats(v) => {
                for (o, &v) in out.iter_mut().zip(&v[from..from + n]) {
                    *o = f32::from_le_bytes(v);
                }
            }
            Values::Own(v) => out.copy_from_slice(&v[from..from + n]),
        }
    }
}

/// The largest (or smallest) value of each voxel's 3 x 3 x 3 neighbourhood inside the volume.
pub(crate) fn box_extreme_into(
    v: &[u8],
    [w, h, d]: [usize; 3],
    largest: bool,
    out: &mut [u8],
    threads: usize,
) {
    let n = w * h;
    let join = move |a: &mut [u8], b: &[u8]| {
        for (a, &b) in a.iter_mut().zip(b) {
            *a = if largest { (*a).max(b) } else { (*a).min(b) };
        }
    };
    each(
        threads,
        out.chunks_mut(n).enumerate().collect(),
        |(z, out): (usize, &mut [u8])| {
            let mut a = v[z * n..][..n].to_vec();
            if z > 0 {
                join(&mut a, &v[(z - 1) * n..][..n]);
            }
            if z + 1 < d {
                join(&mut a, &v[(z + 1) * n..][..n]);
            }
            let mut r = vec![0u8; w];
            for y in 0..h {
                r.copy_from_slice(&a[y * w..][..w]);
                if y > 0 {
                    join(&mut r, &a[(y - 1) * w..][..w]);
                }
                if y + 1 < h {
                    join(&mut r, &a[(y + 1) * w..][..w]);
                }
                let o = &mut out[y * w..][..w];
                o.copy_from_slice(&r);
                join(&mut o[1..], &r[..w - 1]);
                join(&mut o[..w - 1], &r[1..]);
            }
        },
    );
}

/// [`box_extreme_into`] a new volume.
pub(crate) fn box_extreme(v: &[u8], n: [usize; 3], largest: bool, threads: usize) -> Vec<u8> {
    let mut out = larmorx_core::pages::zeros::<u8>(v.len());
    box_extreme_into(v, n, largest, &mut out, threads);
    out
}
