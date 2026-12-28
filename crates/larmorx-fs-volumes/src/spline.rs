// SPDX-License-Identifier: Apache-2.0
//! The cubic B-spline of a volume (`specs/freesurfer-bspline.md`): its coefficients, its values on another
//! grid, and the volume halved by the centred spline's filter: the library's `MRItoBSpline`,
//! `MRIsampleBSpline` and `MRIdownsample2BSpline` bit for bit, many voxels side by side.
//!
//! Every line of a volume is filtered by itself, so lines are taken side by side: rows of a slice, or the
//! columns of a whole row at once. A sampled value's sum of 64 terms has one order; the sixteen
//! rows of four coefficients that it starts with are summed together.

use larmorx_core::wide::{self, Kernel};
use larmorx_fs_core::bspline::BSpline;
use larmorx_fs_core::maths::Returned;
use larmorx_fs_core::maths::matrix::Matrix;
use larmorx_fs_core::mri::{Mri, types};
use larmorx_fs_core::process::codes;
use larmorx_fs_core::sse::narrow;
use larmorx_fs_core::volume::{Dst, VolOut};
use larmorx_fs_core::{Process, Stop};
use rayon::prelude::*;

use crate::segmentation::parallel;
use crate::voxels::{Values, encode_all};

const DEGREE: i32 = 3;
/// The filter's pole.
fn pole() -> f64 {
    3f64.sqrt() - 2.0
}
/// How many samples the filter's start looks at.
const HORIZON: usize = 28;
/// Rows filtered side by side along themselves.
const SIDE: usize = 8;

/// Lines side by side, one array a sample, filtered in place: what the spline needs in the place of each
/// sample so that it passes through them all.
struct Filter<'a> {
    /// The samples of one place of every line after those of the place before.
    lines: &'a mut [f64],
    /// How many lines there are.
    side: usize,
}

impl Kernel for Filter<'_> {
    type Out = ();
    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        let z = pole();
        let gain = 1.0 * (1.0 - z) * (1.0 - 1.0 / z);
        let side = self.side;
        let n = self.lines.len() / side;
        self.lines.iter_mut().for_each(|v| *v *= gain);
        // the start: a sum over the first samples
        let (first, rest) = self.lines.split_at_mut(side);
        let mut power = z;
        for line in rest.chunks_exact(side).take(HORIZON - 1) {
            for (sum, v) in first.iter_mut().zip(line) {
                *sum += v * power;
            }
            power *= z;
        }
        for i in 1..n {
            let (before, now) = self.lines[(i - 1) * side..(i + 1) * side].split_at_mut(side);
            for (now, before) in now.iter_mut().zip(before) {
                *now += *before * z;
            }
        }
        let end = z / (z * z - 1.0);
        let (before, last) = self.lines[(n - 2) * side..].split_at_mut(side);
        for (last, before) in last.iter_mut().zip(before) {
            *last = end * (*before * z + *last);
        }
        for i in (0..n - 1).rev() {
            let (now, after) = self.lines[i * side..(i + 2) * side].split_at_mut(side);
            for (now, after) in now.iter_mut().zip(after) {
                *now = (*after - *now) * z;
            }
        }
    }
}

/// The floats of a volume of floats.
fn floats(m: &mut Mri) -> Option<&mut [[u8; 4]]> {
    Some(m.voxels.as_deref_mut()?.as_chunks_mut::<4>().0)
}

/// `MRItoBSpline(m, NULL, 3)`: the coefficients of a volume's cubic B-spline.
pub fn coefficients(p: &mut Process, m: &Mri, threads: usize) -> Result<BSpline, Stop> {
    let g = &m.geom;
    let extent = [g.width, g.height, g.depth];
    let known = Values::of(m).filter(|_| m.nframes >= 1);
    // (the start of a short line looks at all of it, another way)
    let long = extent[..2].iter().all(|&n| n > HORIZON as i32)
        && (extent[2] == 1 || extent[2] > HORIZON as i32);
    let Some(from) = known.filter(|_| long) else {
        return p.mri_to_bspline(m, None, DEGREE);
    };
    let [w, h, d] = extent.map(|n| n as usize);
    let volume = w * h * d;
    let finite = parallel(threads, || {
        let pieces = from.count().div_ceil(1 << 16);
        (0..pieces).into_par_iter().all(|k| {
            let end = ((k + 1) << 16).min(from.count());
            let mut finite = true;
            from.pieces(k << 16..end, |v| {
                finite &= v.iter().fold(true, |a, v| a & v.is_finite())
            });
            finite
        })
    });
    if !finite {
        return p.mri_to_bspline(m, None, DEGREE);
    }
    p.put_out(format!("MRItoBSpline degree {DEGREE}\n").as_bytes());
    let mut c = p.mri_alloc_sequence(g.width, g.height, g.depth, types::FLOAT, m.nframes)?;
    p.mri_copy_header(m, Some(&mut c))?;
    c.outside_val = m.outside_val;
    let below = std::sync::atomic::AtomicBool::new(false);
    let slices = floats(&mut c).ok_or(Stop::Exit(1))?;
    parallel(threads, || {
        // along the columns, then the rows, of each slice
        let new = || (vec![0f32; w], vec![0f64; w * SIDE], vec![0f64; w * h]);
        slices
            .par_chunks_mut(w * h)
            .enumerate()
            .for_each_init(new, |(row, few, all), (k, to)| {
                let start = k * w * h;
                let mut negative = false;
                for (y, rows) in to.chunks_mut(w * SIDE).enumerate() {
                    let side = rows.len() / w;
                    let few = &mut few[..w * side];
                    for i in 0..side {
                        from.read(start + (y * SIDE + i) * w, row);
                        for (few, v) in few.chunks_exact_mut(side).zip(&*row) {
                            few[i] = f64::from(*v);
                            negative |= *v < 0.0;
                        }
                    }
                    wide::run(Filter { lines: few, side });
                    for (i, row) in rows.chunks_exact_mut(w).enumerate() {
                        for (to, few) in row.iter_mut().zip(few.chunks_exact(side)) {
                            *to = narrow(few[i]).to_le_bytes();
                        }
                    }
                }
                if negative {
                    below.store(true, std::sync::atomic::Ordering::Relaxed);
                }
                along(to, all, w);
            });
    });
    if d > 1 {
        parallel(threads, || {
            for frame in slices.chunks_mut(volume) {
                // (a row of every slice: so many lines from slice to slice)
                let mut rows: Vec<Vec<&mut [[u8; 4]]>> =
                    (0..h).map(|_| Vec::with_capacity(d)).collect();
                for slice in frame.chunks_mut(w * h) {
                    slice
                        .chunks_mut(w)
                        .zip(&mut rows)
                        .for_each(|(row, rows)| rows.push(row));
                }
                rows.into_par_iter().for_each_init(
                    || vec![0f64; w * d],
                    |all, mut rows| {
                        for (row, all) in rows.iter().zip(all.chunks_exact_mut(w)) {
                            wide::run(Widen { from: row, to: all });
                        }
                        wide::run(Filter {
                            lines: all,
                            side: w,
                        });
                        for (row, all) in rows.iter_mut().zip(all.chunks_exact(w)) {
                            wide::run(Narrow { from: all, to: row });
                        }
                    },
                );
            }
        });
    }
    let mut b = p.mri_alloc_bspline(1, 1, 1, 1)?;
    b.degree = DEGREE;
    b.srctype = m.kind;
    b.srcneg = i32::from(below.into_inner());
    b.coeff = Some(c);
    Ok(b)
}

/// The rows of a slice as lines from row to row.
fn along(slice: &mut [[u8; 4]], all: &mut [f64], w: usize) {
    wide::run(Widen {
        from: slice,
        to: all,
    });
    wide::run(Filter {
        lines: all,
        side: w,
    });
    wide::run(Narrow {
        from: all,
        to: slice,
    });
}

struct Widen<'a> {
    from: &'a [[u8; 4]],
    to: &'a mut [f64],
}

impl Kernel for Widen<'_> {
    type Out = ();
    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        for (to, from) in self.to.iter_mut().zip(self.from) {
            *to = f64::from(f32::from_le_bytes(*from));
        }
    }
}

struct Narrow<'a> {
    from: &'a [f64],
    to: &'a mut [[u8; 4]],
}

impl Kernel for Narrow<'_> {
    type Out = ();
    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        for (to, from) in self.to.iter_mut().zip(self.from) {
            *to = (*from as f32).to_le_bytes();
        }
    }
}

/// The values of a spline at the points of a row.
struct Row<'a> {
    c: &'a [[u8; 4]],
    size: [i32; 3],
    by: &'a [[f32; 4]; 3],
    at: [f32; 2],
    /// What lies outside; whether a value may be below 0.
    outside: f32,
    signed: bool,
    to: &'a mut [f32],
}

const LANES: usize = 8;

impl Kernel for Row<'_> {
    type Out = ();
    // (lane by lane: the compiler makes vectors of these loops)
    #[allow(clippy::needless_range_loop)]
    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        let [y, z] = self.at;
        let [w, h, _] = self.size.map(|n| n as usize);
        let get = |i: usize| f64::from(f32::from_le_bytes(self.c[i]));
        for (k, to) in self.to.chunks_mut(LANES).enumerate() {
            let mut inside = [true; LANES];
            let mut whole = [true; LANES];
            // the first of the four places of each axis, and their weights
            let mut first = [[0i32; LANES]; 3];
            let mut weights = [[[0f64; LANES]; 4]; 3];
            for axis in 0..3 {
                let [a, b, c, d] = self.by[axis];
                let n = self.size[axis];
                for i in 0..LANES {
                    let x = (k * LANES + i) as f32;
                    let t = f64::from(((0.0 + x * a) + y * b) + z * c + d);
                    let near = t.round_ties_even();
                    inside[i] &= (near >= 0.0) & (near < f64::from(n));
                    let t = if inside[i] { t } else { 0.0 };
                    let low = t.floor() as i32;
                    first[axis][i] = low - 1;
                    whole[i] &= (low >= 1) & (low + 2 < n);
                    let s = t - f64::from(low);
                    let last = 1.0 / 6.0 * s * s * s;
                    let start = 1.0 / 6.0 + 1.0 / 2.0 * s * (s - 1.0) - last;
                    let third = s + start - 2.0 * last;
                    weights[axis][0][i] = start;
                    weights[axis][1][i] = 1.0 - start - third - last;
                    weights[axis][2][i] = third;
                    weights[axis][3][i] = last;
                }
                if n == 1 {
                    // (an axis of one voxel has one weight)
                    weights[axis] = [[1.0; LANES], [0.0; LANES], [0.0; LANES], [0.0; LANES]];
                    first[axis] = [0; LANES];
                    whole = [false; LANES];
                }
            }
            for (i, to) in to.iter_mut().enumerate() {
                if !inside[i] {
                    *to = self.outside;
                    continue;
                }
                let of = |axis: usize| -> [f64; 4] { std::array::from_fn(|j| weights[axis][j][i]) };
                let [wx, wy, wz] = [of(0), of(1), of(2)];
                let mut sum = 0f64;
                if whole[i] {
                    let [x, y, z] = [0, 1, 2].map(|axis| first[axis][i] as usize);
                    let mut rows = [[0f64; 16]; 4];
                    for k in 0..4 {
                        let slice = ((z + k) * h + y) * w + x;
                        for j in 0..4 {
                            let four = &self.c[slice + j * w..][..4];
                            for l in 0..4 {
                                rows[l][k * 4 + j] = f64::from(f32::from_le_bytes(four[l]));
                            }
                        }
                    }
                    let mut inner = [0f64; 16];
                    for l in 0..4 {
                        for r in 0..16 {
                            inner[r] += rows[l][r] * wx[l];
                        }
                    }
                    let mut slices = [0f64; 4];
                    for j in 0..4 {
                        for k in 0..4 {
                            slices[k] += inner[k * 4 + j] * wy[j];
                        }
                    }
                    for k in 0..4 {
                        sum += slices[k] * wz[k];
                    }
                } else {
                    // the volume goes on past its border as in a mirror
                    let mirrored = |axis: usize, j: usize| {
                        let n = self.size[axis];
                        if n == 1 {
                            return 0;
                        }
                        let (i, n2) = (first[axis][i] + j as i32, 2 * n - 2);
                        let i = if i < 0 {
                            -i - n2 * (-i / n2)
                        } else {
                            i - n2 * (i / n2)
                        };
                        (if i >= n { n2 - i } else { i }) as usize
                    };
                    let count = self.size.map(|n| if n == 1 { 1 } else { 4 });
                    for k in 0..count[2] {
                        let mut slice = 0f64;
                        for j in 0..count[1] {
                            let start = (mirrored(2, k) * h + mirrored(1, j)) * w;
                            let mut row = 0f64;
                            for l in 0..count[0] {
                                row += get(start + mirrored(0, l)) * wx[l];
                            }
                            slice += row * wy[j];
                        }
                        sum += slice * wz[k];
                    }
                }
                if !self.signed && sum < 0.0 {
                    sum = 0.0;
                }
                *to = sum as f32;
            }
        }
    }
}

/// The spline's value for every voxel of `to`, `by` the matrix from its voxels to the spline's: false
/// where the library has to do it.
pub fn sampled(b: &BSpline, to: &mut Mri, by: &Matrix, threads: usize) -> bool {
    Sampled::of(b, to, by, threads).is_some_and(|sampled| sampled.fill(to, threads))
}

/// A spline's values on another grid, before they are made.
pub struct Sampled<'a> {
    c: &'a [[u8; 4]],
    volume: usize,
    size: [i32; 3],
    rows: [[f32; 4]; 3],
    outside: f32,
    signed: bool,
    /// No sum of the coefficients is too large for a `float`: [`Sampled::fill`] gives every volume but one of `int` all its values.
    pub small: bool,
}

impl<'a> Sampled<'a> {
    /// None where the library has to do it.
    pub fn of(b: &'a BSpline, to: &Mri, by: &Matrix, threads: usize) -> Option<Self> {
        let c = b.coeff.as_ref().filter(|_| b.degree == DEGREE)?;
        let known = c.kind == types::FLOAT && Values::of(c).is_some() && Values::of(to).is_some();
        if !known || by.is_complex() || (by.rows, by.cols) != (4, 4) || c.nframes < to.nframes {
            return None;
        }
        let rows = [1, 2, 3].map(|r| [1, 2, 3, 4].map(|c| by.at(r, c)));
        let small = rows.iter().flatten().all(|v| v.abs() < 1e4);
        let g = &c.geom;
        let size = [g.width, g.height, g.depth];
        let outside = narrow(c.outside_val);
        if !small || size.iter().any(|n| !(1..=1 << 14).contains(n)) || !outside.is_finite() {
            return None;
        }
        let all = c.voxels.as_deref().unwrap_or_default().as_chunks::<4>().0;
        // (the weights of a value are 1 together, none below 0)
        let (finite, small) = parallel(threads, || {
            let pieces = all.par_chunks(1 << 16).map(|v| {
                v.iter().fold((true, true), |(finite, small), v| {
                    let v = f32::from_le_bytes(*v).abs();
                    (finite & v.is_finite(), small & (v < 1e30))
                })
            });
            pieces.reduce(|| (true, true), |a, b| (a.0 & b.0, a.1 & b.1))
        });
        let t = &to.geom;
        let some = [t.width, t.height, t.depth].iter().all(|&n| n >= 1);
        (finite && some && to.voxels.is_some()).then_some(Sampled {
            c: all,
            volume: c.vox_per_vol as usize,
            size,
            rows,
            outside,
            signed: b.srcneg != 0,
            small,
        })
    }

    /// The values into `to`, the volume that [`Sampled::of`] was given: false where one is no number of its type.
    pub fn fill(&self, to: &mut Mri, threads: usize) -> bool {
        let t = &to.geom;
        let (w, h, slices) = (t.width as usize, t.height as usize, t.depth as usize);
        let (kind, bytes) = (to.kind, to.bytes_per_vox as usize);
        let voxels = to.voxels.as_deref_mut().unwrap_or_default();
        let odd = std::sync::atomic::AtomicBool::new(false);
        parallel(threads, || {
            let rows_of = voxels.par_chunks_mut(w * bytes).enumerate();
            rows_of.for_each_init(
                || vec![0f32; w],
                |row, (k, to)| {
                    let (y, z, f) = (k % h, k / h % slices, k / h / slices);
                    wide::run(Row {
                        c: &self.c[f * self.volume..][..self.volume],
                        size: self.size,
                        by: &self.rows,
                        at: [y as f32, z as f32],
                        outside: self.outside,
                        signed: self.signed,
                        to: row,
                    });
                    if !encode_all(kind, row, to).is_empty() {
                        odd.store(true, std::sync::atomic::Ordering::Relaxed);
                    }
                },
            );
        });
        !odd.into_inner()
    }
}

/// `MRIlinearTransformBSpline(b, to, by)` into a volume that is given.
pub fn moved(
    p: &mut Process,
    b: &BSpline,
    to: &mut Mri,
    by: Option<&Matrix>,
    threads: usize,
) -> Result<VolOut, Stop> {
    let Returned::New(back) = p.matrix_inverse(by, None)? else {
        p.error_printf(
            codes::BAD_PARM,
            b"MRIlinearTransformSpline: xform is singular",
        );
        return Ok(VolOut::Nothing);
    };
    if !sampled(b, to, &back, threads) {
        return p.mri_linear_transform_bspline(b, Some(to), by);
    }
    to.geom.ras_good_flag = 1;
    Ok(VolOut::Given)
}

/// The halving filter's weights.
const HALF: [f64; 21] = [
    0.708792,
    0.328616,
    -0.165157,
    -0.114448,
    0.0944036,
    0.0543881,
    -0.05193,
    -0.0284868,
    0.0281854,
    0.0152877,
    -0.0152508,
    -0.00825077,
    0.00824629,
    0.00445865,
    -0.0044582,
    -0.00241009,
    0.00241022,
    0.00130278,
    -0.00130313,
    -0.000704109,
    0.000704784,
];

/// Lines side by side halved: `lines` holds the samples of one place of every line after those of the place
/// before.
struct Halve<'a> {
    lines: &'a [f64],
    side: usize,
    /// How many places the lines have, and `sum` room for one place.
    n: usize,
    sum: &'a mut [[f64; 2]],
    to: &'a mut [f64],
}

impl Kernel for Halve<'_> {
    type Out = ();
    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        let side = self.side;
        let m = 2 * (self.n / 2);
        // (a line goes on past its ends as in a mirror that repeats the end)
        let place = |i: isize| {
            let (m, n2) = (m as isize, 2 * m as isize);
            let i = if i < 0 { 2 * m - 1 - i } else { i } % n2;
            (if i >= m { n2 - i - 1 } else { i }) as usize
        };
        let line = |i: isize| &self.lines[place(i) * side..][..side];
        let (even, odd) = self.sum.as_flattened_mut().split_at_mut(side);
        for (q, to) in self.to.chunks_exact_mut(side).enumerate() {
            for (sum, k) in [(&mut *even, 2 * q), (&mut *odd, 2 * q + 1)] {
                let k = k as isize;
                for (sum, v) in sum.iter_mut().zip(line(k)) {
                    *sum = v * HALF[0];
                }
                for (i, weight) in (1..).zip(&HALF[1..]) {
                    let (before, after) = (line(k - i), line(k + i));
                    for ((sum, a), b) in sum.iter_mut().zip(before).zip(after) {
                        *sum += (a + b) * weight;
                    }
                }
            }
            for ((to, odd), even) in to.iter_mut().zip(&*odd).zip(&*even) {
                *to = (odd + even) * 0.5;
            }
        }
    }
}

/// `MRIdownsample2BSpline(m, NULL)`: a volume of half the extent.
pub fn halved(p: &mut Process, m: &mut Mri, threads: usize) -> Result<Mri, Stop> {
    let g = &m.geom;
    let extent = [g.width, g.height, g.depth];
    let known = m.nframes == 1 && Values::of(m).is_some();
    let deep = extent[2] > 1;
    if !known || extent[..2].iter().any(|&n| n < 2) {
        return library_halved(p, m);
    }
    let [w, h, d] = extent.map(|n| n as usize);
    let (hw, hh, hd) = (w / 2, h / 2, if deep { d / 2 } else { 1 });
    // each slice halved along its columns and rows, as floats
    let mut flat = vec![0f32; hw * hh * d];
    let Some(from) = Values::of(m) else {
        return library_halved(p, m);
    };
    parallel(threads, || {
        flat.par_chunks_mut(hw * hh).enumerate().for_each_init(
            || {
                let sum = vec![[0f64; 2]; SIDE.max(hw)];
                (
                    vec![0f32; w],
                    vec![0f64; w * SIDE],
                    vec![0f64; hw * SIDE],
                    vec![0f64; hw * h],
                    sum,
                )
            },
            |(row, few, half, all, sum), (z, to)| {
                for y in (0..h).step_by(SIDE) {
                    let side = SIDE.min(h - y);
                    for i in 0..side {
                        from.read((z * h + y + i) * w, row);
                        for (few, v) in few.chunks_exact_mut(side).zip(&*row) {
                            few[i] = f64::from(*v);
                        }
                    }
                    wide::run(Halve {
                        lines: &few[..w * side],
                        side,
                        n: w,
                        sum: &mut sum[..side],
                        to: &mut half[..hw * side],
                    });
                    for i in 0..side {
                        let row = &mut all[(y + i) * hw..][..hw];
                        for (to, half) in row.iter_mut().zip(half.chunks_exact(side)) {
                            // (kept as a float between the axes)
                            *to = f64::from(half[i] as f32);
                        }
                    }
                }
                let mut rows = vec![0f64; hw * hh];
                wide::run(Halve {
                    lines: all,
                    side: hw,
                    n: h,
                    sum: &mut sum[..hw],
                    to: &mut rows,
                });
                for (to, v) in to.iter_mut().zip(rows) {
                    *to = v as f32;
                }
            },
        );
    });
    let mut out = p.mri_alloc_sequence(hw as i32, hh as i32, hd as i32, m.kind, 1)?;
    p.mri_copy_header(m, Some(&mut out))?;
    let (kind, size) = (out.kind, out.bytes_per_vox as usize);
    let mut odd = false;
    if let Some(voxels) = out.voxels.as_deref_mut() {
        // then from slice to slice, a row of the volume at a time
        let mut rows: Vec<Vec<&mut [u8]>> = (0..hh).map(|_| Vec::with_capacity(hd)).collect();
        for slice in voxels.chunks_mut(hw * hh * size) {
            slice
                .chunks_mut(hw * size)
                .zip(&mut rows)
                .for_each(|(row, rows)| rows.push(row));
        }
        odd = parallel(threads, || {
            let one = |(y, mut rows): (usize, Vec<&mut [u8]>)| {
                let mut all = vec![0f64; hw * d];
                for (z, all) in all.chunks_exact_mut(hw).enumerate() {
                    let from = &flat[(z * hh + y) * hw..][..hw];
                    all.iter_mut()
                        .zip(from)
                        .for_each(|(to, v)| *to = f64::from(*v));
                }
                let mut to = vec![0f64; hw * hd];
                if deep {
                    wide::run(Halve {
                        lines: &all,
                        side: hw,
                        n: d,
                        sum: &mut vec![[0f64; 2]; hw],
                        to: &mut to,
                    });
                } else {
                    to.copy_from_slice(&all);
                }
                let mut whole = true;
                for (row, values) in rows.iter_mut().zip(to.chunks_exact(hw)) {
                    let values: Vec<f32> = values
                        .iter()
                        .map(|&v| {
                            if kind == types::UCHAR {
                                (v.clamp(0.0, 255.0) + 0.5).floor().min(255.0) as f32
                            } else {
                                v as f32
                            }
                        })
                        .collect();
                    whole &= encode_all(kind, &values, row).is_empty();
                }
                !whole
            };
            rows.into_par_iter()
                .enumerate()
                .map(one)
                .reduce(|| false, |a, b| a | b)
        });
    }
    if odd {
        return library_halved(p, m);
    }
    // the header of a volume of voxels twice as large
    let twice = |v: f32| v * 2.0;
    out.imnr0 = m.imnr0;
    out.imnr1 = m.imnr0 + hd as i32 - 1;
    let g = &m.geom;
    [out.geom.xsize, out.geom.ysize, out.geom.zsize] = [g.xsize, g.ysize, g.zsize].map(twice);
    (out.thick, out.ps) = (twice(m.thick), twice(m.ps));
    let middle = [w, h, d].map(|n| (n / 2) as f32 + 0.5);
    let to_ras = p.extract_i_to_r(&m.geom)?;
    out.geom.c = [1, 2, 3].map(|r| {
        let row = [1, 2, 3, 4].map(|c| to_ras.at(r, c));
        let sum = 0.0 + middle[0] * row[0];
        sum + middle[1] * row[1] + middle[2] * row[2] + 1.0 * row[3]
    });
    p.reinit_cache(&mut out.geom)?;
    if !deep {
        p.note(
            &larmorx_core::defects::FS_963,
            "MRIdownsample2BSpline: an axis of one voxel, not resampled, takes the new voxel size (FreeSurfer's geometry)",
        );
    }
    Ok(out)
}

fn library_halved(p: &mut Process, m: &mut Mri) -> Result<Mri, Stop> {
    match p.mri_downsample2_bspline(m, Dst::New)? {
        VolOut::New(half) => Ok(half),
        _ => Err(Stop::Exit(1)),
    }
}

/// The filter's horizon is the same with every library's logarithm.
#[cfg(test)]
mod tests {
    use super::*;
    use larmorx_core::defects::UpstreamDefects;
    use larmorx_core::math;
    use larmorx_fs_core::Environment;
    use larmorx_fs_core::maths::matrix::MATRIX_REAL;

    fn process() -> Process {
        let out = Box::new(Vec::new());
        Process::new(
            Environment::default(),
            UpstreamDefects::Reproduce,
            out,
            Box::new(Vec::new()),
        )
    }

    fn volume(p: &mut Process, [w, h, d]: [i32; 3], kind: i32, low: f32) -> Mri {
        let mut m = p.mri_alloc_sequence(w, h, d, kind, 1).expect("a volume");
        let mut z = 7u64;
        for k in 0..d {
            for j in 0..h {
                for i in 0..w {
                    z = z.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(99);
                    let v = ((z >> 45) as f32 / 4096.0).rem_euclid(200.0) + low;
                    p.mri_set_vox_val(&mut m, i, j, k, 0, v, 0)
                        .expect("a voxel");
                }
            }
        }
        m
    }

    #[test]
    fn horizon() {
        for log in [math::log, math::log_glibc] {
            assert_eq!(
                (log(f64::EPSILON) / log(pole().abs())).ceil() as usize,
                HORIZON
            );
        }
    }

    #[test]
    fn as_the_library() {
        let p = &mut process();
        let cases = [
            ([40, 33, 30], types::FLOAT, -50.0),
            ([31, 50, 29], types::SHORT, 0.0),
            ([29, 30, 31], types::UCHAR, 0.0),
            ([33, 34, 1], types::FLOAT, 0.0),
        ];
        for (n, kind, low) in cases {
            let mut m = volume(p, n, kind, low);
            let ours = coefficients(p, &m, 2).expect("coefficients");
            let theirs = p.mri_to_bspline(&m, None, 3).expect("coefficients");
            assert_eq!(ours.srcneg, theirs.srcneg);
            let of = |b: &BSpline| b.coeff.as_ref().and_then(|c| c.voxels.clone());
            assert!(of(&ours) == of(&theirs), "{n:?}");
            let mut by = Matrix::zeros(4, 4, MATRIX_REAL);
            let rows = [
                [0.97, 0.21, -0.02, -1.3],
                [-0.2, 0.98, 0.05, 2.4],
                [0.03, -0.04, 1.01, 0.2],
            ];
            for (r, row) in (1..).zip(rows) {
                (1..).zip(row).for_each(|(c, v)| by.set(r, c, v));
            }
            by.set(4, 4, 1.0);
            let mut a = p
                .mri_alloc_sequence(37, 28, n[2], kind, 1)
                .expect("a volume");
            let mut b = a.clone();
            moved(p, &ours, &mut a, Some(&by), 2).expect("moved");
            p.mri_linear_transform_bspline(&theirs, Some(&mut b), Some(&by))
                .expect("moved");
            assert!(a.voxels == b.voxels, "{n:?}");
            let ours = halved(p, &mut m, 2).expect("halved");
            let theirs = library_halved(p, &mut m).expect("halved");
            assert!(ours.voxels == theirs.voxels, "{n:?}");
            assert_eq!(ours.geom, theirs.geom);
            assert_eq!(
                (ours.imnr0, ours.imnr1, ours.ps),
                (theirs.imnr0, theirs.imnr1, theirs.ps)
            );
        }
    }
}
