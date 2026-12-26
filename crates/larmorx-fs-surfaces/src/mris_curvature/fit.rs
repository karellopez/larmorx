// SPDX-License-Identifier: Apache-2.0
//! How the surface bends at each vertex (`specs/freesurfer-surfio.md` §103): the quadratic surface over the tangent plane that fits the
//! heights of the vertex's neighbours best, and its two principal curvatures.
//!
//! The sums over a list are FreeSurfer's floats in the list's order; the decompositions of the 3 x 3 matrix are its library's. One
//! decomposition gives both the condition and the inverse, and the eigenvalues of the 2 x 2 matrix are written down in double precision
//! wherever that cannot give another float than the library's iteration.

use larmorx_core::defects::FS_377;
use larmorx_core::{vnl_eigen, vnl_svd_f32};
use larmorx_fs_core::maths::{Output, histo::Histogram};
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::shape::{Four, Shape};
use larmorx_fs_surf::terms::Planes;
use larmorx_fs_surf::threads::{each, filled, pieces, ranges};

use super::lists::Lists;
use super::text;

/// A fit whose matrix is worse conditioned than this is not taken.
const ILL: f32 = 500_000.0;
/// FreeSurfer looks at a list this many times at most, until four of its vertices are far enough.
const PASSES: usize = 102;
/// The bins of the histograms the extremes are cut by.
const BINS: i32 = 1000;

/// The two principal curvatures of every vertex, the greater by size first, their product and their mean.
#[derive(Clone, Debug, Default)]
pub(crate) struct Curvatures {
    pub first: Vec<f32>,
    pub second: Vec<f32>,
    pub gauss: Vec<f32>,
    pub mean: Vec<f32>,
    /// The integral of the product over the surface.
    pub total: f64,
}

/// What a vertex's fit gives: the two curvatures, and whether they count in the integral.
type Bend = (f32, f32, bool);

/// `(k1 + k2) / 2`.
fn halfway(a: f32, b: f32) -> f32 {
    (f64::from(a + b) * 0.5) as f32
}

/// Everything a fit looks at.
struct Fits<'a> {
    s: &'a Shape,
    lists: &'a Lists,
    planes: &'a Planes,
    /// The square of the least distance in the plane a neighbour counts from.
    least: f64,
}

/// A row of the fit: the plane's coordinates' products and the height.
type Row = [f32; 4];

/// The rows' sums: `U'U`'s six numbers, `U'z`'s three.
#[derive(Default)]
struct Sums([f32; 9]);

impl Sums {
    #[inline(always)]
    fn add(&mut self, [a, b, c, z]: &Row) {
        let more = [
            a * a,
            a * b,
            a * c,
            b * b,
            b * c,
            c * c,
            a * z,
            b * z,
            c * z,
        ];
        for (to, x) in self.0.iter_mut().zip(more) {
            *to += x;
        }
    }
}

impl Fits<'_> {
    #[inline(always)]
    fn row(&self, p: &Four, n: &Four, [e1, e2]: &[[f32; 3]; 2], w: u32) -> (Row, f32) {
        let q = &self.s.at[w as usize];
        let y = [q[0] - p[0], q[1] - p[1], q[2] - p[2]];
        let u = f64::from((e1[0] * y[0] + e1[1] * y[1]) + e1[2] * y[2]);
        let v = f64::from((y[1] * e2[1] + y[0] * e2[0]) + y[2] * e2[2]);
        let z = (n[0] * y[0] + n[1] * y[1]) + n[2] * y[2];
        let row = [(u * u) as f32, ((u + u) * v) as f32, (v * v) as f32, z];
        (row, (v * v + u * u) as f32)
    }

    fn bend(&self, v: usize) -> Option<Bend> {
        let list = self.lists.of(v);
        if self.s.is_ripped(v) || list.is_empty() {
            return None;
        }
        let (p, n, e) = (&self.s.at[v], &self.s.normal[v], &self.planes[v]);
        let mut sums = Sums::default();
        let (mut most, mut least) = (-10_000f32, 10_000f32);
        let mut taken = 0;
        // (a neighbour too near leaves its numbers in the next row, where the next one that counts writes over them)
        let mut left: Option<Row> = None;
        for &w in list {
            if self.s.is_ripped(w as usize) {
                continue;
            }
            let (row, square) = self.row(p, n, e, w);
            if square >= f32::EPSILON && f64::from(square) > self.least {
                sums.add(&row);
                let k = row[3] / square;
                most = if k > most { k } else { most };
                least = if k < least { k } else { least };
                taken += 1;
                left = None;
            } else {
                left = Some(row);
            }
        }
        if taken < 4 && self.least > 0.0 {
            (sums, [most, least]) = self.nearer(v);
        } else if let Some(row) = &left {
            sums.add(row);
        }
        Some(solve(&sums, [most, least]))
    }

    /// The same for a vertex with fewer than four neighbours that far: again and again with those half as far, each time over what the
    /// time before left in the rows.
    fn nearer(&self, v: usize) -> (Sums, [f32; 2]) {
        let list = self.lists.of(v);
        let (p, n, e) = (&self.s.at[v], &self.s.normal[v], &self.planes[v]);
        let mut rows = vec![[0f32; 4]; list.len()];
        let mut least = self.least;
        let mut range = [0f32; 2];
        for _ in 0..PASSES {
            range = [-10_000f32, 10_000f32];
            let mut r = 0;
            for &w in list.iter().filter(|&&w| !self.s.is_ripped(w as usize)) {
                let (row, square) = self.row(p, n, e, w);
                rows[r] = row;
                if square >= f32::EPSILON && f64::from(square) > least {
                    let k = row[3] / square;
                    range[0] = if k > range[0] { k } else { range[0] };
                    range[1] = if k < range[1] { k } else { range[1] };
                    r += 1;
                }
            }
            least *= 0.25;
            if r >= 4 {
                break;
            }
        }
        let mut sums = Sums::default();
        rows.iter().for_each(|r| sums.add(r));
        (sums, range)
    }
}

/// The principal curvatures from the rows' sums; `rough`: the largest and the smallest of the heights over the squared distances, for a fit
/// that cannot be trusted.
fn solve(sums: &Sums, rough: [f32; 2]) -> Bend {
    let [a, b, c, d, e, f, x, y, z] = sums.0;
    let square = [a, b, c, b, d, e, c, e, f];
    if square.iter().all(|v| f64::from(v.abs()) <= 1e-11) {
        // (no inverse: flat)
        return (0.0, 0.0, true);
    }
    let svd = vnl_svd_f32::vnl_svd_f32_full(&square, 3, 3);
    if svd.info != 0 {
        return (0.0, 0.0, true);
    }
    // the largest of the singular values and the smallest
    let w = [svd.w[0], svd.w[1], svd.w[2]];
    let most = w.iter().fold(0f32, |m, &v| if v > m { v } else { m });
    let low = w.iter().fold(most, |m, &v| if v < m { v } else { m });
    let condition = if low < f32::EPSILON { 1e8 } else { most / low };
    if condition >= ILL {
        return (rough[0], rough[1], false);
    }
    // V (W^-1 U'), then its product with U'z
    let least = (1e-4 * f64::from(most)) as f32;
    let one_over = w.map(|v| if v < least { 0.0 } else { 1.0 / v });
    let scaled = |k: usize, j: usize| one_over[k] * svd.u[k * 3 + j];
    let inverse = |i: usize, j: usize| {
        let v = |k: usize| svd.v[k * 3 + i];
        (v(0) * scaled(0, j) + v(1) * scaled(1, j)) + v(2) * scaled(2, j)
    };
    let by = |i: usize| (inverse(i, 0) * x + inverse(i, 1) * y) + inverse(i, 2) * z;
    let [p, q, r] = [by(0), by(1), by(2)].map(|c| c + c);
    let (k1, k2) = principal(p, q, r);
    (k1, k2, true)
}

/// The eigenvalues of a symmetric matrix of two rows, the greater by size first, as VNL gives them in floats.
fn principal(a: f32, b: f32, d: f32) -> (f32, f32) {
    let order = |low: f32, high: f32| {
        if low.abs() < high.abs() {
            (high, low)
        } else {
            (low, high)
        }
    };
    let [x, y, z] = [a, b, d].map(f64::from);
    let (middle, half) = ((x + z) * 0.5, (x - z) * 0.5);
    let r = (half * half + y * y).sqrt();
    // (both ways are right to some units of the last place of a double beside the matrix's size)
    let unsure = 1e-13 * (middle.abs() + r);
    let sure = |v: f64| {
        let f = (v - unsure) as f32;
        (f == (v + unsure) as f32).then_some(f)
    };
    if let (Some(low), Some(high)) = (sure(middle - r), sure(middle + r)) {
        return order(low, high);
    }
    let e = vnl_eigen::symmetric_eigensystem_f32_full(&[a, b, b, d], 2);
    order(e.values[0] as f32, e.values[1] as f32)
}

/// The mean distance to the neighbours over all lists, repeats and all.
fn mean_distance(s: &Shape, lists: &Lists, threads: usize) -> f64 {
    let far = |v: usize, w: u32| {
        let (p, q) = (&s.at[v], &s.at[w as usize]);
        let d = [q[0] - p[0], q[1] - p[1], q[2] - p[2]];
        f64::from((d[2] * d[2] + (d[0] * d[0] + d[1] * d[1])).sqrt())
    };
    let of = |v: usize| lists.of(v).iter().map(move |&w| far(v, w));
    let there = |v: &usize| !s.is_ripped(*v);
    let parts: Vec<_> = ranges(s.vertices()).collect();
    let sums = filled(threads, parts.len(), |i| {
        parts[i].clone().filter(there).flat_map(of).sum::<f64>()
    });
    let count = (0..s.vertices()).filter(there).map(|v| lists.of(v).len());
    let count = count.sum::<usize>() as f64;
    let mean = sums.iter().sum::<f64>() / count;
    // (above 4 mm nobody asks how far; below, the sum in FreeSurfer's order)
    if mean > 4.001 {
        return mean;
    }
    (0..s.vertices()).filter(there).flat_map(of).sum::<f64>() / count
}

/// The curvatures of every vertex over its list; `share`: with a number of 0 or more, only neighbours farther than a quarter of the mean
/// distance count, and beyond what this share of all leaves out the curvatures are cut.
pub(crate) fn curvatures(
    p: &mut Process,
    s: &Shape,
    lists: &Lists,
    share: f64,
    threads: usize,
) -> Result<Curvatures, Stop> {
    let n = s.vertices();
    let mut least = 0.0;
    if share >= 0.0 {
        let m = mean_distance(s, lists, threads) * 0.25;
        let m = if m < 1.0 { m } else { 1.0 };
        least = m * m;
    }
    // C:mean
    let planes = s.tangent_planes();
    let fits = Fits {
        s,
        lists,
        planes: &planes,
        least,
    };
    let mut bends: Vec<Option<Bend>> = vec![None; n];
    each(threads, pieces(&mut bends, 512), |(first, to)| {
        for (i, to) in to.iter_mut().enumerate() {
            *to = fits.bend(first + i);
        }
    });
    // C:bends
    let mut c = Curvatures {
        first: vec![0.0; n],
        second: vec![0.0; n],
        gauss: vec![0.0; n],
        mean: vec![0.0; n],
        total: 0.0,
    };
    for (v, bend) in bends.iter().enumerate() {
        let Some((k1, k2, counts)) = *bend else {
            continue;
        };
        c.set(v, k1, k2);
        if counts {
            c.total += f64::from(k1) * f64::from(k2) * f64::from(s.area[v]);
        }
    }
    if share >= 0.0 {
        c.cut(p, s, share)?;
    }
    Ok(c)
}

/// The values between which a histogram's bins hold all but a share of what lies on each side of its peak.
fn limits(p: &mut Process, h: &mut Histogram, share: f64) -> Result<Option<[f32; 2]>, Stop> {
    p.histo_make_pdf(h, Output::First)?;
    let peak = p.histo_find_highest_peak_in_region(h, 0, BINS);
    if peak < 0 {
        return Ok(None);
    }
    let count = |b: i32| f64::from(h.count(b));
    let end = |bins: &mut dyn Iterator<Item = i32>, total: f64, last: i32| {
        let mut sum = 0.0;
        for b in bins {
            sum += count(b);
            if sum > total * share {
                return h.bin(b);
            }
        }
        h.bin(last)
    };
    let above: f64 = (peak..BINS).map(count).sum();
    let below: f64 = (1..=peak).rev().map(count).sum();
    // (where even the last bin but one leaves too many: the last one; observed)
    let high = end(&mut (peak..BINS - 1), above, BINS - 1);
    let low = end(&mut (1..=peak).rev(), below, 0);
    Ok(Some([low, high]))
}

/// The histogram of some numbers over their own range; none of its bins for one that has no place there, which FreeSurfer writes far
/// outside.
fn histogram(
    p: &mut Process,
    values: impl Iterator<Item = f32> + Clone,
    crash: &'static larmorx_core::defects::Defect,
) -> Result<Histogram, Stop> {
    let (mut low, mut high) = (1000f64, -1000f64);
    for v in values.clone().map(f64::from) {
        low = if v < low { v } else { low };
        high = if v > high { v } else { high };
    }
    let scale = f64::from(BINS - 1) / (high - low);
    let mut h = Histogram::new(BINS);
    h.bin_size = (1.0 / scale) as f32;
    let mut lost = false;
    for v in values.map(f64::from) {
        let b = (v - low) * scale;
        let b = if b < 0.0 { b - 0.5 } else { b + 0.5 };
        if b > -1.0 && b < f64::from(BINS) {
            h.counts[b as usize] += 1.0;
        } else {
            lost = true;
        }
    }
    if lost {
        if p.mode().reproduce() {
            p.note(crash, "FreeSurfer's crash");
            return Err(Stop::Exit(139));
        }
        p.note(crash, "such values left out of the histogram");
    }
    for (b, to) in h.bins.iter_mut().enumerate() {
        *to = (b as f64 / scale + low) as f32;
    }
    Ok(h)
}

impl Curvatures {
    fn set(&mut self, v: usize, k1: f32, k2: f32) {
        (self.first[v], self.second[v]) = (k1, k2);
        (self.gauss[v], self.mean[v]) = (k1 * k2, halfway(k1, k2));
    }

    /// The extremes of the two principal curvatures cut (§103.6).
    fn cut(&mut self, p: &mut Process, s: &Shape, share: f64) -> Result<(), Stop> {
        let there: Vec<usize> = (0..s.vertices()).filter(|&v| !s.is_ripped(v)).collect();
        if there.is_empty() {
            return Ok(());
        }
        let mut ends = [[0f32; 2]; 2];
        for (values, to) in [&self.first, &self.second].into_iter().zip(&mut ends) {
            let mut h = histogram(p, there.iter().map(|&v| values[v]), &FS_377)?;
            let Some(l) = limits(p, &mut h, share)? else {
                return Ok(());
            };
            *to = l;
        }
        let [[low1, high1], [low2, high2]] = ends;
        let mut cut = 0;
        for &v in &there {
            let (mut k1, mut k2) = (self.first[v], self.second[v]);
            for (k, low, high) in [(&mut k1, low1, high1), (&mut k2, low2, high2)] {
                if *k > high {
                    *k = high;
                    cut += 1;
                }
                if *k < low {
                    *k = low;
                    cut += 1;
                }
            }
            self.set(v, k1, k2);
        }
        if cut > 0 {
            let [a, b, c, d] = [low1, high1, low2, high2].map(|v| text("%2.2f", v.into()));
            p.put_err(
                format!("{cut} vertices thresholded to be in k1 ~ [{a} {b}], k2 ~ [{c} {d}]\n")
                    .as_bytes(),
            );
        }
        Ok(())
    }
}

/// A number a vertex without its extremes (`MRIShistoThresholdCurvature`, §94).
pub(crate) fn cut(p: &mut Process, s: &Shape, v: &mut [f32], share: f64) -> Result<(), Stop> {
    let there: Vec<usize> = (0..v.len()).filter(|&i| !s.is_ripped(i)).collect();
    let mut h = histogram(
        p,
        there.iter().map(|&i| v[i]),
        &larmorx_core::defects::FS_364,
    )?;
    // (the share in single precision here, unlike the principal curvatures': observed where a sum meets it exactly)
    let share = f64::from(share as f32);
    let Some([low, high]) = limits(p, &mut h, share)? else {
        p.note(&larmorx_core::defects::FS_365, "nothing cut");
        return Ok(());
    };
    let mut cut = 0;
    for i in there {
        if v[i] > high {
            v[i] = high;
            cut += 1;
        }
        if v[i] < low {
            v[i] = low;
            cut += 1;
        }
    }
    if cut > 0 {
        let [a, b] = [low, high].map(|v| text("%2.2f", v.into()));
        p.put_err(format!("{cut} vertices thresholded to be in [{a} {b}]\n").as_bytes());
    }
    Ok(())
}
