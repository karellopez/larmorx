// SPDX-License-Identifier: Apache-2.0 AND BSD-2-Clause
//! The wavelets of JPEG 2000 (ISO/IEC 15444-1, annex F): the reversible 5-3 and the irreversible 9-7 filters, by lifting, as
//! OpenJPEG's `dwt.c` rounds them.

/// The columns transformed together.
const LANES: usize = 16;

/// A coefficient's arithmetic.
pub(super) trait Coefficient: Copy + Default + Send + Sync {
    /// One line in its natural order, `LANES` of them side by side; `odd` when its first element is a high one.
    fn synthesis(line: &mut [[Self; LANES]], odd: bool);
}

/// Applies `f(element, before, after)` to every second element from `first`, the line mirrored at its ends.
#[inline]
fn lift<T: Copy>(line: &mut [[T; LANES]], first: usize, f: impl Fn(T, T, T) -> T) {
    let n = line.len();
    for i in (first..n).step_by(2) {
        let before = if i > 0 { line[i - 1] } else { line[i + 1] };
        let after = if i + 1 < n { line[i + 1] } else { line[i - 1] };
        for k in 0..LANES {
            line[i][k] = f(line[i][k], before[k], after[k]);
        }
    }
}

impl Coefficient for i32 {
    fn synthesis(line: &mut [[i32; LANES]], odd: bool) {
        if line.len() < 2 {
            if odd {
                line.iter_mut().flatten().for_each(|v| *v /= 2);
            }
            return;
        }
        let low = usize::from(odd);
        lift(line, low, |v, a, b| {
            v.wrapping_sub(a.wrapping_add(b).wrapping_add(2) >> 2)
        });
        lift(line, 1 - low, |v, a, b| {
            v.wrapping_add(a.wrapping_add(b) >> 1)
        });
    }
}

#[allow(clippy::excessive_precision)] // OpenJPEG's own digits
mod steps {
    /// `opj_K`, `opj_c13318` and the four steps of the 9-7 filter.
    pub const LOW: f32 = 1.230_174_105;
    pub const HIGH: f32 = 1.625_732_422;
    pub const STEPS: [f32; 4] = [-0.443_506_852, -0.882_911_075, 0.052_980_118, 1.586_134_342];
}
use steps::{HIGH, LOW, STEPS};

impl Coefficient for f32 {
    fn synthesis(line: &mut [[f32; LANES]], odd: bool) {
        if line.len() < 2 {
            return;
        }
        let low = usize::from(odd);
        for (i, v) in line.iter_mut().enumerate() {
            let k = if i % 2 == low { LOW } else { HIGH };
            v.iter_mut().for_each(|v| *v *= k);
        }
        for (n, c) in STEPS.into_iter().enumerate() {
            let first = if n % 2 == 0 { low } else { 1 - low };
            lift(line, first, |v, a, b| v + (a + b) * c);
        }
    }
}

/// The inverse transform in place: `plane`, `width` wide, holds the lowest band first and, beside and below it, those of
/// each level; `sizes` are the resolutions' bounds along x and y from the lowest.
pub(super) fn inverse<T: Coefficient>(
    plane: &mut [T],
    width: usize,
    sizes: &[([i64; 2], [i64; 2])],
) {
    for pair in sizes.windows(2) {
        let ((lx, ly), (x, y)) = (pair[0], pair[1]);
        let n = |v: [i64; 2]| (v[1] - v[0]).max(0) as usize;
        let (w, h) = (n(x), n(y));
        if w == 0 || h == 0 {
            continue;
        }
        let mut line = vec![[T::default(); LANES]; w.max(h)];
        // Where the element `i` of a line in its natural order stands: the low ones first.
        let place = |i: usize, odd: bool, low: usize| {
            if (i % 2 == 1) == odd {
                i / 2
            } else {
                low + i / 2
            }
        };
        let (odd, low) = (x[0] & 1 == 1, n(lx));
        for top in (0..h).step_by(LANES) {
            let rows = LANES.min(h - top);
            for (i, v) in line[..w].iter_mut().enumerate() {
                let from = place(i, odd, low);
                for (k, v) in v.iter_mut().enumerate().take(rows) {
                    *v = plane[(top + k) * width + from];
                }
            }
            T::synthesis(&mut line[..w], odd);
            for k in 0..rows {
                let row = &mut plane[(top + k) * width..][..w];
                row.iter_mut().zip(&line).for_each(|(to, v)| *to = v[k]);
            }
        }
        let (odd, low) = (y[0] & 1 == 1, n(ly));
        for left in (0..w).step_by(LANES) {
            let columns = LANES.min(w - left);
            for (i, v) in line[..h].iter_mut().enumerate() {
                let from = place(i, odd, low) * width + left;
                v[..columns].copy_from_slice(&plane[from..from + columns]);
            }
            T::synthesis(&mut line[..h], odd);
            for (i, v) in line[..h].iter().enumerate() {
                plane[i * width + left..][..columns].copy_from_slice(&v[..columns]);
            }
        }
    }
}

/// The reversible transform of a picture that starts at the origin, in place: down each column, then along each row; `sizes`
/// are the resolutions' widths and heights from the lowest.
pub(super) fn forward(plane: &mut [i32], width: usize, sizes: &[(usize, usize)]) {
    let analysis = |line: &mut [[i32; LANES]]| {
        if line.len() > 1 {
            lift(line, 1, |v, a, b| v.wrapping_sub(a.wrapping_add(b) >> 1));
            lift(line, 0, |v, a, b| {
                v.wrapping_add(a.wrapping_add(b).wrapping_add(2) >> 2)
            });
        }
    };
    let place = |i: usize, low: usize| {
        if i.is_multiple_of(2) {
            i / 2
        } else {
            low + i / 2
        }
    };
    for &(w, h) in sizes[1..].iter().rev() {
        let mut line = vec![[0; LANES]; w.max(h)];
        for left in (0..w).step_by(LANES) {
            let columns = LANES.min(w - left);
            for (i, v) in line[..h].iter_mut().enumerate() {
                v[..columns].copy_from_slice(&plane[i * width + left..][..columns]);
            }
            analysis(&mut line[..h]);
            for (i, v) in line[..h].iter().enumerate() {
                let to = place(i, h.div_ceil(2)) * width + left;
                plane[to..to + columns].copy_from_slice(&v[..columns]);
            }
        }
        for top in (0..h).step_by(LANES) {
            let rows = LANES.min(h - top);
            for (i, v) in line[..w].iter_mut().enumerate() {
                for (k, v) in v.iter_mut().enumerate().take(rows) {
                    *v = plane[(top + k) * width + i];
                }
            }
            analysis(&mut line[..w]);
            for (i, v) in line[..w].iter().enumerate() {
                let to = place(i, w.div_ceil(2));
                for (k, v) in v.iter().enumerate().take(rows) {
                    plane[(top + k) * width + to] = *v;
                }
            }
        }
    }
}
