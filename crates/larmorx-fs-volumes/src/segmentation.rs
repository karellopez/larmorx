// SPDX-License-Identifier: Apache-2.0
//! A segmentation's labels as small codes, so that a volume is gone through once for all its labels.
//!
//! FreeSurfer's functions read a label as C's `(int)` of the voxel's `float` and go through the whole
//! volume again for each. Here a voxel holds the place of its label in a list ([`Segmentation::labels`]),
//! a byte for up to 256 of them: what is asked of a label's voxels is asked of all labels at once.

use std::collections::HashMap;

use larmorx_core::defects::FS_17;
use larmorx_fs_core::mri::{Mri, types};
use larmorx_fs_core::{Process, Stop};
use rayon::prelude::*;

use crate::voxels::{Values, frame};

/// The voxels of one piece of work.
const PIECE: usize = 1 << 16;
/// The labels below this one are looked up in a table.
const NEAR: usize = 1 << 16;
/// No code.
pub const NONE: u32 = u32::MAX;

/// A code as the volume holds it.
pub trait Code: Copy + Eq + Send + Sync + Default + 'static {
    const BYTES: usize;
    fn of(bytes: &[u8]) -> Self;
    fn new(k: u32) -> Self;
    fn index(self) -> usize;
}

macro_rules! code {
    ($($t:ty),*) => {$(
        impl Code for $t {
            const BYTES: usize = size_of::<$t>();
            #[inline(always)]
            fn of(bytes: &[u8]) -> Self {
                let mut b = [0; size_of::<$t>()];
                b.copy_from_slice(&bytes[..size_of::<$t>()]);
                <$t>::from_le_bytes(b)
            }
            #[inline(always)]
            fn new(k: u32) -> Self {
                k as $t
            }
            #[inline(always)]
            fn index(self) -> usize {
                self as usize
            }
        }
    )*};
}
code!(u8, u16, u32);

/// Work on a segmentation, for each kind of code.
pub trait Work {
    type Out;
    fn run<C: Code>(self, seg: &Segmentation) -> Self::Out;
}

/// The first frame of a segmentation.
pub struct Segmentation {
    pub size: [usize; 3],
    /// Each voxel's code in the memory's order, of [`Segmentation::width`] bytes.
    codes: Vec<u8>,
    width: usize,
    /// The label of each code, ascending.
    pub labels: Vec<i32>,
    /// How many voxels have each: 0 for some codes of a volume of bytes.
    pub counts: Vec<u64>,
}

/// The labels of some voxels.
#[derive(Default)]
struct Found {
    near: Vec<u64>,
    far: HashMap<i32, u64>,
    /// A value that no `int` holds.
    beyond: bool,
}

impl Found {
    fn add(&mut self, label: i32, count: u64) {
        match usize::try_from(label) {
            Ok(k) if k < NEAR => {
                if self.near.is_empty() {
                    self.near.resize(NEAR, 0);
                }
                self.near[k] += count;
            }
            _ => *self.far.entry(label).or_default() += count,
        }
    }

    fn join(mut self, other: Found) -> Found {
        if self.near.is_empty() {
            self.near = other.near;
        } else {
            for (a, b) in self.near.iter_mut().zip(other.near) {
                *a += b;
            }
        }
        for (label, count) in other.far {
            *self.far.entry(label).or_default() += count;
        }
        self.beyond |= other.beyond;
        self
    }
}

/// C's `(int)` of a voxel's value: a number that no `int` holds is the nearest one (0 for a NaN), the
/// least one with `reproduce` (FS-17).
#[inline(always)]
fn label_of(v: f32, reproduce: bool) -> (i32, bool) {
    if v.abs() < 2_147_483_648.0 {
        return (v as i32, false);
    }
    let label = if reproduce { i32::MIN } else { v as i32 };
    (label, v != -2_147_483_648.0)
}

/// The labels of `bytes`' voxels to `each`, a run of voxels of one value at a time.
fn runs(kind: i32, bytes: &[u8], reproduce: bool, mut each: impl FnMut(i32, bool, usize)) {
    let mut values = [0f32; 1024];
    let from = Values::from_bytes(kind, bytes);
    let count = from.count();
    for start in (0..count).step_by(values.len()) {
        let part = &mut values[..(count - start).min(1024)];
        from.read(start, part);
        for run in part.chunk_by(|a, b| a.to_bits() == b.to_bits()) {
            let (label, beyond) = label_of(run[0], reproduce);
            each(label, beyond, run.len());
        }
    }
}

impl Segmentation {
    /// The first frame of `m`, whose voxels are used up.
    pub fn of(p: &mut Process, mut m: Mri, threads: usize) -> Result<Segmentation, Stop> {
        let size = [m.geom.width, m.geom.height, m.geom.depth].map(|n| n.max(0) as usize);
        let count: usize = size.iter().product();
        if Values::of(&m).is_none() {
            // (types of voxels that are read one by one)
            let values = frame(p, &m, 0, threads)?;
            m.kind = types::FLOAT;
            m.voxels = Some(values.iter().flat_map(|v| v.to_le_bytes()).collect());
        }
        let mut bytes = m.voxels.take().unwrap_or_default();
        if m.kind == types::UCHAR {
            bytes.truncate(count);
            let counts = parallel(threads, || {
                let parts = bytes.par_chunks(PIECE).map(|part| {
                    let mut n = [0u64; 256];
                    part.iter().for_each(|&v| n[usize::from(v)] += 1);
                    n
                });
                parts.reduce(|| [0; 256], |a, b| std::array::from_fn(|k| a[k] + b[k]))
            });
            return Ok(Segmentation {
                size,
                codes: bytes,
                width: 1,
                labels: (0..256).collect(),
                counts: counts.to_vec(),
            });
        }
        let (kind, reproduce) = (m.kind, p.mode().reproduce());
        let voxel = if matches!(kind, types::SHORT | types::USHRT) {
            2
        } else {
            4
        };
        bytes.truncate(count * voxel);
        let found = parallel(threads, || {
            let parts = bytes.par_chunks(PIECE * voxel).map(|part| {
                let mut found = Found::default();
                runs(kind, part, reproduce, |label, beyond, n| {
                    found.add(label, n as u64);
                    found.beyond |= beyond;
                });
                found
            });
            parts.reduce(Found::default, Found::join)
        });
        if found.beyond {
            let what = if reproduce {
                "a label that is no 32-bit integer is -2147483648"
            } else {
                "a label that is no 32-bit integer is the nearest one (0 for a NaN)"
            };
            p.note(&FS_17, what);
        }
        let near = found.near.iter().enumerate();
        let near = near.filter(|(_, n)| **n > 0).map(|(k, &n)| (k as i32, n));
        let mut all: Vec<(i32, u64)> = near.chain(found.far).collect();
        all.sort_unstable();
        let width = match all.len() {
            0..=256 => 1,
            257..=65_536 => 2,
            _ => 4,
        };
        let mut table = vec![NONE; NEAR];
        let mut far = HashMap::new();
        for (code, &(label, _)) in all.iter().enumerate() {
            match usize::try_from(label) {
                Ok(k) if k < NEAR => table[k] = code as u32,
                _ => {
                    far.insert(label, code as u32);
                }
            }
        }
        let code = |label: i32| match usize::try_from(label) {
            Ok(k) if k < NEAR => table[k],
            _ => far.get(&label).copied().unwrap_or(NONE),
        };
        // each piece is written over its own first bytes, then the pieces are put together
        parallel(threads, || {
            bytes.par_chunks_mut(PIECE * voxel).for_each(|part| {
                let mut values = [0f32; 1024];
                let mut codes = [0u32; 1024];
                let n = part.len() / voxel;
                for start in (0..n).step_by(1024) {
                    let n = (n - start).min(1024);
                    Values::from_bytes(kind, part).read(start, &mut values[..n]);
                    let mut last = (values[0].to_bits(), code(label_of(values[0], reproduce).0));
                    for (to, v) in codes.iter_mut().zip(&values[..n]) {
                        if v.to_bits() != last.0 {
                            last = (v.to_bits(), code(label_of(*v, reproduce).0));
                        }
                        *to = last.1;
                    }
                    let to = &mut part[start * width..][..n * width];
                    for (to, code) in to.chunks_exact_mut(width).zip(codes) {
                        to.copy_from_slice(&code.to_le_bytes()[..width]);
                    }
                }
            });
        });
        for k in 1..count.div_ceil(PIECE) {
            let from = k * PIECE * voxel;
            let n = (count - k * PIECE).min(PIECE) * width;
            bytes.copy_within(from..from + n, k * PIECE * width);
        }
        bytes.truncate(count * width);
        bytes.shrink_to_fit();
        let (labels, counts) = all.into_iter().unzip();
        Ok(Segmentation {
            size,
            codes: bytes,
            width,
            labels,
            counts,
        })
    }

    /// Runs `work` for this volume's kind of code.
    pub fn with<W: Work>(&self, work: W) -> W::Out {
        match self.width {
            1 => work.run::<u8>(self),
            2 => work.run::<u16>(self),
            _ => work.run::<u32>(self),
        }
    }

    /// The code of a label that some voxel has.
    pub fn code(&self, label: i32) -> Option<usize> {
        let code = self.labels.binary_search(&label).ok()?;
        (self.counts[code] > 0).then_some(code)
    }

    /// The labels that some voxel has, ascending.
    pub fn present(&self) -> impl Iterator<Item = i32> + '_ {
        let all = self.labels.iter().zip(&self.counts);
        all.filter(|(_, n)| **n > 0).map(|(&label, _)| label)
    }

    /// The codes of the voxels from the `k`th on.
    #[inline(always)]
    pub fn read<C: Code>(&self, k: usize, to: &mut [C]) {
        let from = &self.codes[k * C::BYTES..][..to.len() * C::BYTES];
        for (to, from) in to.iter_mut().zip(from.chunks_exact(C::BYTES)) {
            *to = C::of(from);
        }
    }
}

/// The columns gone through together in FreeSurfer's order.
pub const COLUMNS: usize = 16;

/// A few columns' voxels in FreeSurfer's order (columns outermost, slices innermost), from rows of the
/// memory's order that `read` gives from a place on.
pub fn turned<T: Copy + Default>(
    [w, h, d]: [usize; 3],
    (x, n): (usize, usize),
    to: &mut [T],
    read: impl Fn(usize, &mut [T]),
) {
    // (slices by 64: their values in a column share few cache lines)
    const SLICES: usize = 64;
    let mut row = [T::default(); COLUMNS];
    for first in (0..d).step_by(SLICES) {
        for y in 0..h {
            for z in first..(first + SLICES).min(d) {
                read(x + w * (y + h * z), &mut row[..n]);
                for (c, &v) in row[..n].iter().enumerate() {
                    to[(c * h + y) * d + z] = v;
                }
            }
        }
    }
}

/// `work` on that many threads, or on the ones there are when so many are not to be had.
pub fn parallel<T: Send>(threads: usize, work: impl FnOnce() -> T + Send) -> T {
    let mut work = Some(work);
    let mut once = || work.take().map(|work| work());
    let done = larmorx_core::parallel::with_threads(threads.max(1), &mut once);
    match done.unwrap_or_else(|_| once()) {
        Some(out) => out,
        None => unreachable!("the work is done once"),
    }
}
