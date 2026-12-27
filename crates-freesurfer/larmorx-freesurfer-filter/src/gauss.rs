// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `MRIgaussianSmoothNI`'s smoothing (`utils/mrifilter.cpp` 6517) several times faster than line by
//! line, the same bits, for `float`, `uchar`, `short` and `ushort` volumes (track F relays 5 and 6);
//! [`crate::conv`] calls it wherever it holds and keeps the lines one by one for every other case.
//!
//! FreeSurfer multiplies every line of `n` voxels by an `n` x `n` matrix of weights, one weight and
//! one sum at a time. Here:
//! - the weights that are exactly 0 (a Gaussian's tails, most of a 256 x 256 matrix) are left out: a
//!   sum that began at +0 is not changed by adding a zero;
//! - many sums run side by side, each adding its products in FreeSurfer's order: the voxels of a row
//!   of the image at once for the rows and slices, the line's new voxels at once for the columns;
//! - the columns and rows of one slice are smoothed together, so a slice is read once.
//!
//! The threads work in the volume itself, each with room for a few voxels' lines ([`ROOM`] for all of
//! them together): FreeSurfer holds two lines a thread beside the volume, and the peak must stay near
//! its own on any number of threads (relay 88 of track A).
//!
//! An integer volume keeps whole numbers between the axes, as FreeSurfer writes every axis back into
//! the volume. [`smooth`] refuses voxels that are no number, infinite or beyond 1e25 (a zero weight
//! times one is not 0).

use larmorx_core::wide::{self, Kernel};
use larmorx_core::x87::F80;
use larmorx_freesurfer_core::matrix::Matrix;
use larmorx_freesurfer_core::team;
use larmorx_freesurfer_mri::mri::{MRI_FLOAT, MRI_SHORT, MRI_UCHAR, MRI_USHRT, Mri};

/// The most bytes the threads hold together for the lines they are smoothing, where a strip of
/// [`NARROW`] voxels a thread fits in it.
const ROOM: usize = 1 << 20;

/// The fewest voxels side by side in a strip of lines.
const NARROW: usize = 16;

/// How many lines of `n` voxels a thread takes side by side out of rows of `w` voxels.
fn strip(threads: usize, w: usize, n: usize) -> usize {
    let a_voxel = 2 * size_of::<f32>();
    let fit = ROOM / (threads * n * a_voxel).max(1);
    (fit / NARROW * NARROW).max(NARROW).min(w)
}

/// The rows of a matrix, each from its first to its last weight that is not 0.
struct Spans {
    /// Each row's first column, and where its weights begin in `weights`.
    row: Vec<(usize, usize)>,
    weights: Vec<f32>,
}

impl Spans {
    /// `n` rows of `n` weights, `at(row, column)`.
    fn new(n: usize, at: impl Fn(usize, usize) -> f32) -> Spans {
        let mut to = Spans {
            row: Vec::with_capacity(n),
            weights: Vec::new(),
        };
        for r in 0..n {
            let first = (0..n).find(|&c| at(r, c) != 0.0).unwrap_or(0);
            let end = (first..n)
                .rev()
                .find(|&c| at(r, c) != 0.0)
                .map_or(first, |c| c + 1);
            to.row.push((first, to.weights.len()));
            to.weights.extend((first..end).map(|c| at(r, c)));
        }
        to
    }

    /// Row `r`: its first column and its weights from there.
    #[inline(always)]
    fn get(&self, r: usize) -> (usize, &[f32]) {
        let (first, from) = self.row[r];
        let to = self.row.get(r + 1).map_or(self.weights.len(), |x| x.1);
        (first, &self.weights[from..to])
    }
}

/// An axis' weights: `n` rows of `n`, and the same by column.
struct Weights {
    n: usize,
    rows: Spans,
    columns: Spans,
}

impl Weights {
    fn new(m: &Matrix) -> Weights {
        let n = m.rows as usize;
        let at = |r: usize, c: usize| m.relt(r as i32 + 1, c as i32 + 1);
        Weights {
            n,
            rows: Spans::new(n, at),
            columns: Spans::new(n, |r, c| at(c, r)),
        }
    }

    /// The row FreeSurfer takes for the kernel's own weights (its number `n / 2`, counted from 1),
    /// without the zeros around it.
    fn middle(&self) -> Vec<f64> {
        if self.n < 2 {
            return vec![1.0];
        }
        let (_, w) = self.rows.get(self.n / 2 - 1);
        w.iter().map(|&x| f64::from(x)).collect()
    }
}

/// The lines along the rows of `v` (each `weights.n` voxels), smoothed into `out`.
struct Along<'a> {
    weights: &'a Weights,
    v: &'a [f32],
    out: &'a mut [f32],
}

impl Kernel for Along<'_> {
    type Out = ();
    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        let w = self.weights;
        let lines = self.v.chunks_exact(w.n).zip(self.out.chunks_exact_mut(w.n));
        for (line, sums) in lines {
            sums.fill(0.0);
            for (i, &x) in line.iter().enumerate() {
                let (a, by) = w.columns.get(i);
                for (s, &k) in sums[a..a + by.len()].iter_mut().zip(by) {
                    *s += k * x;
                }
            }
        }
    }
}

/// The lines across the rows of `v` (`weights.n` rows of `width`), smoothed into `out`.
struct Across<'a> {
    weights: &'a Weights,
    width: usize,
    v: &'a [f32],
    out: &'a mut [f32],
}

impl Kernel for Across<'_> {
    type Out = ();
    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        let (w, width) = (self.weights, self.width);
        let row = |i: usize| &self.v[i * width..(i + 1) * width];
        for (r, sums) in self.out.chunks_exact_mut(width).enumerate() {
            sums.fill(0.0);
            let (a, k) = w.rows.get(r);
            // (four products at a time, added in the same order)
            let (fours, rest) = k.as_chunks::<4>();
            for (&[k0, k1, k2, k3], i) in fours.iter().zip((a..).step_by(4)) {
                let (v0, v1, v2, v3) = (row(i), row(i + 1), row(i + 2), row(i + 3));
                for (j, s) in sums.iter_mut().enumerate() {
                    *s = (((*s + k0 * v0[j]) + k1 * v1[j]) + k2 * v2[j]) + k3 * v3[j];
                }
            }
            for (&k, i) in rest.iter().zip(a + 4 * fours.len()..) {
                for (s, &x) in sums.iter_mut().zip(row(i)) {
                    *s += k * x;
                }
            }
        }
    }
}

/// The voxels' types smoothed here.
#[derive(Clone, Copy)]
enum Voxel {
    Float,
    Uchar,
    Short,
    Ushort,
}

impl Voxel {
    fn of(mtype: i32) -> Option<Voxel> {
        match mtype {
            MRI_FLOAT => Some(Voxel::Float),
            MRI_UCHAR => Some(Voxel::Uchar),
            MRI_SHORT => Some(Voxel::Short),
            MRI_USHRT => Some(Voxel::Ushort),
            _ => None,
        }
    }

    fn size(self) -> usize {
        match self {
            Voxel::Float => 4,
            Voxel::Uchar => 1,
            Voxel::Short | Voxel::Ushort => 2,
        }
    }

    /// The voxels `b` as `float`s.
    fn load(self, b: &[u8], to: &mut [f32]) {
        let pairs = b.as_chunks::<2>().0;
        match self {
            Voxel::Float => {
                for (x, b) in to.iter_mut().zip(b.as_chunks::<4>().0) {
                    *x = f32::from_le_bytes(*b);
                }
            }
            Voxel::Uchar => {
                for (x, &b) in to.iter_mut().zip(b) {
                    *x = f32::from(b);
                }
            }
            Voxel::Short => {
                for (x, b) in to.iter_mut().zip(pairs) {
                    *x = f32::from(i16::from_le_bytes(*b));
                }
            }
            Voxel::Ushort => {
                for (x, b) in to.iter_mut().zip(pairs) {
                    *x = f32::from(u16::from_le_bytes(*b));
                }
            }
        }
    }

    /// What a volume of the type gives back of the values written into it: `MRIsetVoxVal`'s
    /// clipping to the type's range and `nint`.
    fn keep(self, v: &mut [f32]) {
        let (low, high) = match self {
            Voxel::Float => return,
            Voxel::Uchar => (0.0, 255.0),
            Voxel::Short => (-32768.0, 32767.0),
            Voxel::Ushort => (0.0, 65535.0),
        };
        wide::run(Whole { v, low, high });
    }

    /// The values `v`, already as [`Voxel::keep`] leaves them, into the voxels `to`.
    fn save(self, v: &[f32], to: &mut [u8]) {
        match self {
            Voxel::Float => {
                for (b, x) in to.as_chunks_mut::<4>().0.iter_mut().zip(v) {
                    *b = x.to_le_bytes();
                }
            }
            Voxel::Uchar => {
                for (b, &x) in to.iter_mut().zip(v) {
                    *b = x as u8;
                }
            }
            Voxel::Short | Voxel::Ushort => {
                for (b, &x) in to.as_chunks_mut::<2>().0.iter_mut().zip(v) {
                    *b = (x as i32 as u16).to_le_bytes();
                }
            }
        }
    }
}

/// Values clipped to a range and rounded as `nint` rounds them (halves away from 0).
struct Whole<'a> {
    v: &'a mut [f32],
    low: f32,
    high: f32,
}

impl Kernel for Whole<'_> {
    type Out = ();
    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        for x in self.v {
            let d = f64::from(x.clamp(self.low, self.high));
            *x = (if d < 0.0 { d - 0.5 } else { d + 0.5 }) as i32 as f32;
        }
    }
}

/// `(float) ((long double) val / scale)`: the `double` quotient decides unless it is within a few
/// units of a `float`'s rounding boundary, or the result is no ordinary `float`.
#[inline(always)]
fn over(val: f32, scale: F80, near: f64) -> f32 {
    let q = f64::from(val) / near;
    let from_middle = (q.to_bits() & 0x1fff_ffff).abs_diff(0x1000_0000);
    if from_middle > 16 && (1e-37..1e38).contains(&q.abs()) {
        q as f32
    } else {
        (F80::from_f64(f64::from(val)) / scale).to_f32()
    }
}

/// Whether every voxel is a number that weights cannot take out of a `float`'s range.
fn ordinary(threads: usize, b: &[u8]) -> bool {
    let parts: Vec<&[u8]> = b.chunks(1 << 20).collect();
    team::map(threads, parts, |p| {
        p.as_chunks::<4>()
            .0
            .iter()
            .fold(true, |ok, b| ok & (f32::from_le_bytes(*b).abs() <= 1e25))
    })
    .iter()
    .all(|&x| x)
}

/// Whether every weight is a number (not with a deviation far below a voxel).
fn finite(m: &Matrix) -> bool {
    (1..=m.rows).all(|r| (1..=m.cols).all(|c| m.relt(r, c).is_finite()))
}

/// `MRIgaussianSmoothNI`'s smoothing of `vol` in place, `weights` its matrices for the columns,
/// rows and slices (`None`: an axis it leaves as it is), which are freed first, then the division by
/// the kernel's sum. `false`, the volume and the matrices untouched: a case for the lines one by one (another type of voxels, a
/// volume without voxels or whose rows do not follow each other, a voxel or a weight that is not
/// ordinary).
pub(crate) fn smooth(threads: usize, vol: &mut Mri, weights: &mut [Option<Matrix>; 3]) -> bool {
    let [w, h, d] = [vol.vg.width, vol.vg.height, vol.vg.depth].map(|n| n.max(0) as usize);
    let whole = w * h * d * vol.nframes.max(0) as usize;
    let threads = threads.max(1);
    let Some(voxel) = Voxel::of(vol.mtype) else {
        return false;
    };
    let plain = whole > 0
        && (vol.vox_per_row, vol.vox_per_slice) == (w as u64, (w * h) as u64)
        && vol.vox_per_vol == (w * h * d) as u64;
    let Some(chunk) = vol
        .chunk
        .as_mut()
        .filter(|c| c.len() == voxel.size() * whole)
    else {
        return false;
    };
    if !plain
        || !weights.iter().flatten().all(finite)
        || (matches!(voxel, Voxel::Float) && !ordinary(threads, chunk))
    {
        return false;
    }
    let axes = weights
        .each_mut()
        .map(|m| m.take().map(|m| Weights::new(&m)));
    // the kernel's sum, in long double: every product of the three middle rows
    let mut scale = F80::from(0.0f64);
    let middle = axes
        .each_ref()
        .map(|a| a.as_ref().map_or_else(|| vec![1.0], Weights::middle));
    for &a in middle[0].iter().filter(|&&x| x != 0.0) {
        for &b in middle[1].iter().filter(|&&x| x != 0.0) {
            for &c in middle[2].iter().filter(|&&x| x != 0.0) {
                scale += F80::from_f64(a * b * c);
            }
        }
    }
    let near = scale.to_f64();
    let divide = |v: &mut [f32]| {
        for x in &mut *v {
            *x = over(*x, scale, near);
        }
        voxel.keep(v);
    };
    let row = voxel.size() * w;
    let slice = row * h;
    let [columns, rows, slices] = &axes;
    // one axis' last values, as the volume keeps them; `last`: the division as well
    let settle = |v: &mut [f32], last: bool| {
        voxel.keep(v);
        if last {
            divide(v);
        }
    };
    for volume in chunk.chunks_exact_mut(slice * d) {
        // the columns and rows, slice by slice
        team::run(threads, volume.chunks_exact_mut(slice).collect(), |s| {
            if let Some(weights) = columns {
                let last = rows.is_none() && slices.is_none();
                let mut v = vec![0.0f32; w];
                let mut to = vec![0.0f32; w];
                for line in s.chunks_exact_mut(row) {
                    voxel.load(line, &mut v);
                    wide::run(Along {
                        weights,
                        v: &v,
                        out: &mut to,
                    });
                    settle(&mut to, last);
                    voxel.save(&to, line);
                }
            }
            if let Some(weights) = rows {
                let mut lines: Vec<&mut [u8]> = s.chunks_exact_mut(row).collect();
                across(voxel, strip(threads, w, h), w, weights, &mut lines, |v| {
                    settle(v, slices.is_none())
                });
            }
            if columns.is_none() && rows.is_none() && slices.is_none() {
                let mut v = vec![0.0f32; w];
                for line in s.chunks_exact_mut(row) {
                    voxel.load(line, &mut v);
                    divide(&mut v);
                    voxel.save(&v, line);
                }
            }
        });
        let Some(weights) = slices else {
            continue;
        };
        // the slices: each task some rows of every slice
        let tasks = h.min(2 * threads);
        let mut parts: Vec<Vec<&mut [u8]>> = (0..tasks).map(|_| Vec::with_capacity(d)).collect();
        for mut s in volume.chunks_exact_mut(slice) {
            for (k, part) in parts.iter_mut().enumerate() {
                let mine = (k + 1) * h / tasks - k * h / tasks;
                let (some, rest) = s.split_at_mut(mine * row);
                part.push(some);
                s = rest;
            }
        }
        team::run(threads, parts, |mut part| {
            for y in 0..part[0].len() / row {
                let mut lines: Vec<&mut [u8]> = part
                    .iter_mut()
                    .map(|s| &mut s[y * row..(y + 1) * row])
                    .collect();
                across(voxel, strip(threads, w, d), w, weights, &mut lines, |v| {
                    settle(v, true)
                });
            }
        });
    }
    true
}

/// The lines across `lines` (rows of `w` voxels, as many as `weights` has), smoothed in place,
/// `side` of them at a time, each strip's values through `settle` before they are written.
fn across(
    voxel: Voxel,
    side: usize,
    w: usize,
    weights: &Weights,
    lines: &mut [&mut [u8]],
    settle: impl Fn(&mut [f32]),
) {
    let size = voxel.size();
    let mut v = vec![0.0f32; side * lines.len()];
    let mut to = vec![0.0f32; side * lines.len()];
    for x in (0..w).step_by(side) {
        let width = side.min(w - x);
        let bytes = x * size..(x + width) * size;
        let v = &mut v[..width * lines.len()];
        let to = &mut to[..width * lines.len()];
        for (v, line) in v.chunks_exact_mut(width).zip(lines.iter()) {
            voxel.load(&line[bytes.clone()], v);
        }
        wide::run(Across {
            weights,
            width,
            v,
            out: to,
        });
        settle(to);
        for (to, line) in to.chunks_exact(width).zip(lines.iter_mut()) {
            voxel.save(to, &mut line[bytes.clone()]);
        }
    }
}
