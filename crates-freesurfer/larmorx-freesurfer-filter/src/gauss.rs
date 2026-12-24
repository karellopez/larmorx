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
//! An integer volume keeps whole numbers between the axes, as FreeSurfer writes every axis back into
//! the volume. [`smooth`] refuses voxels that are no number, infinite or beyond 1e25 (a zero weight
//! times one is not 0).

use larmorx_core::wide::{self, Kernel};
use larmorx_core::x87::F80;
use larmorx_freesurfer_core::matrix::Matrix;
use larmorx_freesurfer_core::team;
use larmorx_freesurfer_mri::mri::{MRI_FLOAT, MRI_SHORT, MRI_UCHAR, MRI_USHRT, Mri};

/// An axis' weights: `n` rows of `n` (`rows`), the same by column (`columns`), and for each row and
/// each column where its weights begin and end being other than 0.
struct Weights {
    n: usize,
    rows: Vec<f32>,
    columns: Vec<f32>,
    row: Vec<(usize, usize)>,
    column: Vec<(usize, usize)>,
}

impl Weights {
    /// `None`: a weight is no number (a deviation far below a voxel).
    fn new(m: &Matrix) -> Option<Weights> {
        let n = m.rows as usize;
        let rows: Vec<f32> = (1..=m.rows)
            .flat_map(|r| (1..=m.cols).map(move |c| (r, c)))
            .map(|(r, c)| m.relt(r, c))
            .collect();
        if rows.iter().any(|x| !x.is_finite()) {
            return None;
        }
        let columns: Vec<f32> = (0..n * n).map(|k| rows[(k % n) * n + k / n]).collect();
        let spans = |m: &[f32]| {
            m.chunks_exact(n)
                .map(|r| {
                    let first = r.iter().position(|&x| x != 0.0).unwrap_or(0);
                    let end = r.iter().rposition(|&x| x != 0.0).map_or(0, |k| k + 1);
                    (first, end.max(first))
                })
                .collect()
        };
        Some(Weights {
            n,
            row: spans(&rows),
            column: spans(&columns),
            rows,
            columns,
        })
    }

    /// The row FreeSurfer takes for the kernel's own weights (its number `n / 2`, counted from 1).
    fn middle(&self) -> Vec<f64> {
        if self.n < 2 {
            return vec![1.0];
        }
        let r = self.n / 2 - 1;
        self.rows[r * self.n..(r + 1) * self.n]
            .iter()
            .map(|&x| f64::from(x))
            .collect()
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
            for ((&x, by), &(a, b)) in line.iter().zip(w.columns.chunks_exact(w.n)).zip(&w.column) {
                for (s, &k) in sums[a..b].iter_mut().zip(&by[a..b]) {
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
        let rows = w.rows.chunks_exact(w.n).zip(&w.row);
        for (sums, (k, &(a, b))) in self.out.chunks_exact_mut(width).zip(rows) {
            sums.fill(0.0);
            let mut i = a;
            // (four products at a time, added in the same order)
            while i + 4 <= b {
                let (k0, k1, k2, k3) = (k[i], k[i + 1], k[i + 2], k[i + 3]);
                let (v0, v1, v2, v3) = (row(i), row(i + 1), row(i + 2), row(i + 3));
                for (j, s) in sums.iter_mut().enumerate() {
                    *s = (((*s + k0 * v0[j]) + k1 * v1[j]) + k2 * v2[j]) + k3 * v3[j];
                }
                i += 4;
            }
            for (&k, i) in k[i..b].iter().zip(i..) {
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

/// `MRIgaussianSmoothNI`'s smoothing of `vol` in place, `weights` its matrices for the columns,
/// rows and slices (`None`: an axis it leaves as it is), then the division by the kernel's sum.
/// `false`, the volume untouched: a case for the lines one by one (another type of voxels, a
/// volume without voxels or whose rows do not follow each other, a voxel or a weight that is not
/// ordinary).
pub(crate) fn smooth(threads: usize, vol: &mut Mri, weights: &[Option<Matrix>; 3]) -> bool {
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
    if !plain || (matches!(voxel, Voxel::Float) && !ordinary(threads, chunk)) {
        return false;
    }
    let mut axes = [None, None, None];
    for (to, m) in axes.iter_mut().zip(weights) {
        if let Some(m) = m {
            let Some(of_axis) = Weights::new(m) else {
                return false;
            };
            *to = Some(of_axis);
        }
    }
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
    for volume in chunk.chunks_exact_mut(slice * d) {
        // the columns and rows, slice by slice
        team::run(threads, volume.chunks_exact_mut(slice).collect(), |s| {
            let mut v = vec![0.0f32; w * h];
            let mut to = vec![0.0f32; w * h];
            voxel.load(s, &mut v);
            if let Some(weights) = columns {
                wide::run(Along {
                    weights,
                    v: &v,
                    out: &mut to,
                });
                voxel.keep(&mut to);
                std::mem::swap(&mut v, &mut to);
            }
            if let Some(weights) = rows {
                wide::run(Across {
                    weights,
                    width: w,
                    v: &v,
                    out: &mut to,
                });
                voxel.keep(&mut to);
                std::mem::swap(&mut v, &mut to);
            }
            if slices.is_none() {
                divide(&mut v);
            }
            voxel.save(&v, s);
        });
        let Some(weights) = slices else {
            continue;
        };
        // the slices, some rows at a time (a few MiB), then the division
        let batch = (4 * threads).max(16);
        for y0 in (0..h).step_by(batch) {
            let some: Vec<usize> = (y0..h.min(y0 + batch)).collect();
            let shared: &[u8] = volume;
            let done = team::map(threads, some, |y| {
                let mut v = vec![0.0f32; w * d];
                let mut to = vec![0.0f32; w * d];
                for (z, v) in v.chunks_exact_mut(w).enumerate() {
                    voxel.load(&shared[slice * z + row * y..][..row], v);
                }
                wide::run(Across {
                    weights,
                    width: w,
                    v: &v,
                    out: &mut to,
                });
                voxel.keep(&mut to);
                divide(&mut to);
                to
            });
            let parts: Vec<(usize, &mut [u8])> =
                volume.chunks_exact_mut(slice).enumerate().collect();
            team::run(threads, parts, |(z, s)| {
                for (y, rows) in (y0..).zip(&done) {
                    voxel.save(&rows[z * w..][..w], &mut s[row * y..][..row]);
                }
            });
        }
    }
    true
}
