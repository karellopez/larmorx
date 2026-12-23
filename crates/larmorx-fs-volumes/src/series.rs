// SPDX-License-Identifier: Apache-2.0
//! Work on each voxel's frames.
//!
//! In the memory a voxel's frames lie a whole volume apart. Here a block of voxels is taken from every
//! frame at once and worked on frame by frame, a row of voxels at a time: vectors in place of jumps. The
//! blocks go to threads; which one takes a block is never part of a result.

use std::marker::PhantomData;
use std::sync::Mutex;

use larmorx_core::wide::{self, Kernel};
use larmorx_fs_core::mri::Mri;
use larmorx_fs_core::sse;
use larmorx_fs_core::{Process, Stop};
use rayon::prelude::*;

use crate::segmentation::parallel;
use crate::voxels::{Reading, encode_all};

/// The arithmetic of a reduction: [`Plain`], or [`Exact`] where a NaN takes part.
pub trait Arithmetic {
    fn add(a: f64, b: f64) -> f64;
    fn sub(a: f64, b: f64) -> f64;
    fn mul(a: f64, b: f64) -> f64;
    fn div(a: f64, b: f64) -> f64;
    fn sqrt(a: f64) -> f64;
    fn wide(a: f32) -> f64;
    fn narrow(a: f64) -> f32;
    fn add32(a: f32, b: f32) -> f32;
    fn mul32(a: f32, b: f32) -> f32;
    fn sqrt32(a: f32) -> f32;
}

/// The processor's operations as they are.
pub struct Plain;
/// x86-64's rules for which NaN an operation gives, on every processor.
pub struct Exact;

macro_rules! arithmetic {
    ($($name:ident($($a:ident: $t:ty),*) -> $o:ty: $plain:expr, $exact:path;)*) => {
        impl Arithmetic for Plain {
            $(#[inline(always)] fn $name($($a: $t),*) -> $o { $plain })*
        }
        impl Arithmetic for Exact {
            $(#[inline(always)] fn $name($($a: $t),*) -> $o { $exact($($a),*) })*
        }
    };
}
arithmetic! {
    add(a: f64, b: f64) -> f64: a + b, sse::add64;
    sub(a: f64, b: f64) -> f64: a - b, sse::sub64;
    mul(a: f64, b: f64) -> f64: a * b, sse::mul64;
    div(a: f64, b: f64) -> f64: a / b, sse::div64;
    sqrt(a: f64) -> f64: a.sqrt(), sse::sqrt64;
    wide(a: f32) -> f64: f64::from(a), sse::widen;
    narrow(a: f64) -> f32: a as f32, sse::narrow;
    add32(a: f32, b: f32) -> f32: a + b, sse::add32;
    mul32(a: f32, b: f32) -> f32: a * b, sse::mul32;
    sqrt32(a: f32) -> f32: a.sqrt(), sse::sqrt32;
}

/// Some voxels of every frame.
pub struct Block<'a> {
    /// Frame after frame, `n` voxels of each.
    pub values: &'a [f32],
    pub n: usize,
    /// The place of the first voxel in a frame.
    pub first: usize,
}

impl<'a> Block<'a> {
    pub fn frames(&self) -> impl ExactSizeIterator<Item = &'a [f32]> + Clone + use<'a> {
        self.values.chunks_exact(self.n)
    }
}

/// What a thread works in: numbers for every voxel of a block.
#[derive(Default)]
pub struct Room {
    pub sums: [Vec<f64>; 3],
    pub floats: Vec<f32>,
    /// A process of its own for the library's functions of a list.
    pub process: Option<Process>,
}

impl Room {
    /// `N` lists of `n` zeros.
    #[inline(always)]
    pub fn zeros<const N: usize>(sums: &mut [Vec<f64>; 3], n: usize) -> [&mut [f64]; N] {
        let mut lists = sums.iter_mut();
        std::array::from_fn(|_| match lists.next() {
            Some(list) => {
                list.clear();
                list.resize(n, 0.0);
                &mut list[..]
            }
            None => &mut [],
        })
    }
}

/// What is made of each voxel's frames. `out` holds the results frame after frame.
pub trait Reduction: Sync {
    /// (`#[inline(always)]`: it is compiled for the processor's widest vectors.)
    fn run<A: Arithmetic>(&self, room: &mut Room, block: &Block<'_>, out: &mut [f32]);
}

struct Step<'a, R, A> {
    reduction: &'a R,
    room: &'a mut Room,
    block: &'a Block<'a>,
    out: &'a mut [f32],
    arithmetic: PhantomData<A>,
}

impl<R: Reduction, A: Arithmetic> Kernel for Step<'_, R, A> {
    type Out = ();

    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        self.reduction.run::<A>(self.room, self.block, self.out);
    }
}

/// One block: again by the rules for NaNs where one is met.
fn one<R: Reduction>(reduction: &R, room: &mut Room, block: &Block<'_>, out: &mut [f32]) {
    let finite = |v: &[f32]| v.iter().fold(true, |all, v| all & v.is_finite());
    if finite(block.values) {
        let arithmetic = PhantomData::<Plain>;
        wide::run(Step {
            reduction,
            room: &mut *room,
            block,
            out: &mut *out,
            arithmetic,
        });
        if !out.iter().fold(false, |any, v| any | v.is_nan()) {
            return;
        }
    }
    let arithmetic = PhantomData::<Exact>;
    wide::run(Step {
        reduction,
        room,
        block,
        out,
        arithmetic,
    });
}

/// The voxels of a block, by the numbers held for each.
fn block_size(frames: usize) -> usize {
    ((1 << 17) / frames.max(1)).clamp(64, 4096) / 64 * 64
}

/// A volume's frames cut into blocks: the parts of every frame that a block holds.
fn blocks_of(m: &mut Mri, block: usize) -> Vec<Vec<&mut [u8]>> {
    let size = m.bytes_per_vox as usize;
    let count = m.vox_per_vol as usize;
    let frames = m.nframes.max(0) as usize;
    let mut parts: Vec<Vec<&mut [u8]>> = Vec::new();
    parts.resize_with(count.div_ceil(block), || Vec::with_capacity(frames));
    let bytes = m.voxels.as_deref_mut().unwrap_or_default();
    for frame in bytes.chunks_mut((count * size).max(1)).take(frames) {
        for (part, piece) in parts.iter_mut().zip(frame.chunks_mut(block * size)) {
            part.push(piece);
        }
    }
    parts
}

/// The values that the library stores: those that are not finite or too large for the type, with their
/// frame and place.
type Left = Mutex<Vec<(usize, usize, f32)>>;

fn store_left(p: &mut Process, m: &mut Mri, left: Left) -> Result<(), Stop> {
    let mut left = left.into_inner().unwrap_or_default();
    left.sort_unstable_by_key(|&(f, k, _)| (f, k));
    let (w, h) = (m.geom.width as usize, m.geom.height as usize);
    for (f, k, v) in left {
        let [x, y, z, f] = [k % w, k / w % h, k / w / h, f].map(|n| n as i32);
        p.mri_set_vox_val(m, x, y, z, f, v, 0)?;
    }
    Ok(())
}

fn write(kind: i32, k: usize, n: usize, values: &[f32], parts: Vec<&mut [u8]>, left: &Left) {
    for ((f, part), values) in parts.into_iter().enumerate().zip(values.chunks_exact(n)) {
        let odd = encode_all(kind, values, part);
        if let (false, Ok(mut left)) = (odd.is_empty(), left.lock()) {
            left.extend(odd.into_iter().map(|(i, v)| (f, k + i, v)));
        }
    }
}

/// `to`'s frames from `from`'s, on `threads` threads.
pub fn reduce<R: Reduction>(
    p: &mut Process,
    from: &Mri,
    to: &mut Mri,
    threads: usize,
    reduction: &R,
) -> Result<(), Stop> {
    let frames: Vec<Reading<'_>> = (0..from.nframes)
        .map(|f| Reading::of(p, from, f))
        .collect::<Result<_, _>>()?;
    let (kind, left) = (to.kind, Left::default());
    let (block, results) = (block_size(frames.len()), to.nframes.max(0) as usize);
    let count = to.vox_per_vol as usize;
    let parts = blocks_of(to, block);
    let new = || (Room::default(), Vec::new(), Vec::new());
    parallel(threads, || {
        let parts = parts.into_par_iter().enumerate();
        parts.for_each_init(new, |(room, values, out), (b, parts)| {
            let first = b * block;
            let n = block.min(count - first);
            values.resize(n * frames.len(), 0.0);
            out.resize(n * results, 0.0);
            for (frame, values) in frames.iter().zip(values.chunks_exact_mut(n)) {
                frame.read(first, values);
            }
            one(reduction, room, &Block { values, n, first }, out);
            write(kind, first, n, out, parts, &left);
        });
    });
    store_left(p, to, left)
}

/// `m`'s frames in place of themselves, on `threads` threads.
pub fn change_frames<R: Reduction>(
    p: &mut Process,
    m: &mut Mri,
    threads: usize,
    reduction: &R,
) -> Result<(), Stop> {
    let (kind, left) = (m.kind, Left::default());
    let frames = m.nframes.max(0) as usize;
    let size = m.bytes_per_vox as usize;
    let block = block_size(frames);
    let parts = blocks_of(m, block);
    let new = || (Room::default(), Vec::new(), Vec::new());
    parallel(threads, || {
        let parts = parts.into_par_iter().enumerate();
        parts.for_each_init(new, |(room, values, out), (b, parts)| {
            let first = b * block;
            let n = parts.first().map_or(0, |part| part.len() / size);
            values.resize(n * frames, 0.0);
            out.resize(n * frames, 0.0);
            for (part, values) in parts.iter().zip(values.chunks_exact_mut(n.max(1))) {
                crate::voxels::Values::from_bytes(kind, part).read(0, values);
            }
            one(reduction, room, &Block { values, n, first }, out);
            write(kind, first, n, out, parts, &left);
        });
    });
    store_left(p, m, left)
}
