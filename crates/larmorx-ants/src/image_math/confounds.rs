// SPDX-License-Identifier: Apache-2.0
//! ImageMath's operations that turn a 4D series into tables (`ImageMath_Templates.hxx` and
//! `Utilities/antsMatrixUtilities.h/.hxx`, ANTs v2.6.5): the series as a matrix
//! ([`matrix_csv`], `TimeSeriesToMatrix`), the leverage of its volumes ([`leverage`],
//! `ComputeTimeSeriesLeverage`), the mean signals of tissues ([`three_tissues`],
//! `ThreeTissueConfounds`) and the principal components of its most variable voxels
//! ([`comp_corr`], `CompCorrAuto`).
//!
//! Every sum runs in ANTs' order whatever the thread count.

use larmorx_core::parallel;
use larmorx_core::vnl_svd::vnl_svd_full;
use larmorx_image::FilterError;
use rayon::prelude::*;

/// A 4D series' voxels: `volume` voxels per volume, one volume after the other.
#[derive(Clone, Copy)]
pub struct Series<'a> {
    pub data: &'a [f32],
    pub volume: usize,
}

impl Series<'_> {
    /// The number of volumes.
    pub fn times(&self) -> usize {
        self.data.len() / self.volume.max(1)
    }

    pub fn at(&self, voxel: usize, t: usize) -> f64 {
        f64::from(self.data[t * self.volume + voxel])
    }
}

/// `0/0` as the x86-64 processor gives it (libstdc++ prints `-nan`), on every platform.
pub fn invalid_nan() -> f64 {
    f64::from_bits(0xfff8_0000_0000_0000)
}

/// `a / b` with [`invalid_nan`] where both are 0.
fn divided(a: f64, b: f64) -> f64 {
    if a == 0.0 && b == 0.0 {
        invalid_nan()
    } else {
        a / b
    }
}

/// `CSVNumericObjectFileWriter<double>`: the headers and one line per row, 15 digits.
fn csv(headers: &[String], rows: impl IndexedParallelIterator<Item = String>) -> String {
    let mut out = headers.join(",");
    if !headers.is_empty() {
        out.push('\n');
    }
    for row in rows.collect::<Vec<_>>() {
        out.push_str(&row);
        out.push('\n');
    }
    out
}

fn number(v: f64) -> String {
    crate::cli::cstd::format_g_precision(v, 15)
}

/// `TimeSeriesToMatrix`: one row per volume, one column per voxel of `voxels` (`V0`, `V1`, ...).
pub fn matrix_csv(
    series: Series<'_>,
    voxels: &[usize],
    n_threads: usize,
) -> Result<String, FilterError> {
    let headers: Vec<String> = (0..voxels.len()).map(|v| format!("V{v}")).collect();
    Ok(parallel::with_threads(n_threads, || {
        csv(
            &headers,
            (0..series.times()).into_par_iter().map(|t| {
                let row: Vec<String> = voxels.iter().map(|&v| number(series.at(v, t))).collect();
                row.join(",")
            }),
        )
    })?)
}

/// `ComputeTimeSeriesLeverage`: for each volume, the mean distance of its voxels from their mean
/// over time, and how far that is from its neighbours' (their summed distances over how many they
/// are, over the volume's own leverage).
///
/// ANTs' neighbours are the volumes from `t − k/2` up to but not including `t + k/2`, and a volume
/// without neighbours (or a series that never changes) gives NaN (ANTS-196): `ants_window`. Otherwise
/// both ends count, and those are 0.
pub fn leverage(
    series: Series<'_>,
    k_neighbors: u32,
    ants_window: bool,
    n_threads: usize,
) -> Result<Vec<(f64, f64)>, FilterError> {
    let times = series.times();
    let n = times as f64;
    const BLOCK: usize = 1 << 14;
    let leverage: Vec<f64> = parallel::with_threads(n_threads, || {
        let mut mean = vec![0.0f64; series.volume];
        mean.par_chunks_mut(BLOCK).enumerate().for_each(|(b, m)| {
            for volume in series.data.chunks_exact(series.volume) {
                for (m, &v) in m.iter_mut().zip(&volume[b * BLOCK..]) {
                    *m += f64::from(v);
                }
            }
            m.iter_mut().for_each(|m| *m /= n);
        });
        series
            .data
            .par_chunks_exact(series.volume)
            .map(|volume| {
                let mut sum = 0.0f64;
                for (m, &v) in mean.iter().zip(volume) {
                    sum += (m - f64::from(v)).abs() / n;
                }
                sum
            })
            .collect()
    })?;
    let half = k_neighbors / 2;
    let last = times as i32 - 1;
    Ok((0..times)
        .map(|t| {
            let at = t as i32;
            let lo = ((at as u32).wrapping_sub(half) as i32).max(0);
            let mut hi = (at as u32).wrapping_add(half) as i32;
            if hi > last {
                hi = last;
            }
            if !ants_window {
                hi += 1;
            }
            let (mut distance, mut count) = (0.0f64, 0u32);
            for k in lo..hi {
                if k != at {
                    distance += (leverage[t] - leverage[k as usize]).abs();
                    count += 1;
                }
            }
            let normalized = if ants_window {
                let mean = divided(distance, f64::from(count));
                if mean.is_nan() {
                    mean
                } else {
                    divided(mean, leverage[t])
                }
            } else if count == 0 || leverage[t] == 0.0 {
                0.0
            } else {
                distance / f64::from(count) / leverage[t]
            };
            (leverage[t], normalized)
        })
        .collect())
}

/// [`leverage`]'s file.
pub fn leverage_csv(rows: &[(f64, f64)]) -> String {
    let mut out = String::from("Raw_Leverage,K_Neighbors_Distance\n");
    for (a, b) in rows {
        out.push_str(&crate::cli::cstd::format_g(*a));
        out.push(',');
        out.push_str(&crate::cli::cstd::format_g(*b));
        out.push('\n');
    }
    out
}

/// `antsMatrixUtilities::AverageColumns` of the series' voxels: their mean in each volume.
fn average(series: Series<'_>, voxels: &[usize]) -> Vec<f64> {
    (0..series.times())
        .into_par_iter()
        .map(|t| {
            let mut sum = 0.0f64;
            for &v in voxels {
                sum += series.at(v, t);
            }
            divided(sum, voxels.len() as f64)
        })
        .collect()
}

/// `ThreeTissueConfounds`: the mean signal of `all` the labelled voxels, of the CSF and of the
/// white matter, a column each.
pub fn three_tissues(
    series: Series<'_>,
    all: &[usize],
    csf: &[usize],
    white: &[usize],
    n_threads: usize,
) -> Result<Vec<Vec<f64>>, FilterError> {
    Ok(parallel::with_threads(n_threads, || {
        [all, csf, white].map(|v| average(series, v)).to_vec()
    })?)
}

/// The table of `columns` under `headers`.
pub fn table_csv(headers: &[&str], columns: &[Vec<f64>]) -> String {
    let headers: Vec<String> = headers.iter().map(|h| (*h).to_owned()).collect();
    csv(
        &headers,
        (0..columns.first().map_or(0, Vec::len))
            .into_par_iter()
            .map(|t| {
                let row: Vec<String> = columns.iter().map(|c| number(c[t])).collect();
                row.join(",")
            }),
    )
}

/// A dense matrix, row after row (`vnl_matrix<double>`).
#[derive(Clone, Debug)]
struct Mat {
    rows: usize,
    cols: usize,
    data: Vec<f64>,
}

impl Mat {
    fn from_columns(columns: &[Vec<f64>]) -> Self {
        let (rows, cols) = (columns[0].len(), columns.len());
        let data = (0..rows * cols)
            .map(|i| columns[i % cols][i / cols])
            .collect();
        Mat { rows, cols, data }
    }

    fn transposed(&self) -> Self {
        let data = (0..self.rows * self.cols)
            .map(|i| self.data[(i % self.rows) * self.cols + i / self.rows])
            .collect();
        Mat {
            rows: self.cols,
            cols: self.rows,
            data,
        }
    }

    /// `vnl_matrix::operator*`: each entry the sum over the inner index in order.
    fn times(&self, b: &Mat) -> Mat {
        assert_eq!(self.cols, b.rows);
        let mut data = vec![0.0f64; self.rows * b.cols];
        data.par_chunks_mut(b.cols.max(1))
            .zip(self.data.par_chunks(self.cols.max(1)))
            .for_each(|(out, row)| {
                for (&a, other) in row.iter().zip(b.data.chunks_exact(b.cols)) {
                    for (o, &v) in out.iter_mut().zip(other) {
                        *o += a * v;
                    }
                }
            });
        Mat {
            rows: self.rows,
            cols: b.cols,
            data,
        }
    }

    /// `I · regularization + self` (`set_identity`, then the product and the sum).
    fn regularized(mut self, regularization: f64) -> Mat {
        for (i, v) in self.data.iter_mut().enumerate() {
            let one = if i % (self.cols + 1) == 0 { 1.0 } else { 0.0 };
            *v += one * regularization;
        }
        self
    }
}

/// `antsMatrixUtilities::NormalizeMatrix` of one column: its mean taken away, over its standard
/// deviation. ANTs fills a column that never changes with random numbers seeded by the clock
/// (ANTS-204); here it is 0 and the answer is `false`.
fn normalize(column: &mut [f64]) -> bool {
    let n = column.len() as f64;
    let mean = column.iter().fold(0.0, |s, v| s + v) / n;
    column.iter_mut().for_each(|v| *v -= mean);
    let sd = (column.iter().fold(0.0, |s, v| s + v * v) / (n - 1.0)).sqrt();
    if sd <= 0.0 || sd.is_nan() {
        column.fill(0.0);
        return false;
    }
    column.iter_mut().for_each(|v| *v /= sd);
    true
}

/// `antsMatrixUtilities::ProjectionMatrix(b)`: `b`'s columns normalized and whitened, times their
/// transpose.
fn projection(columns: &[Vec<f64>], constant: &mut usize) -> Mat {
    const TOLERANCE: f64 = 1.0e-2;
    let mut columns = columns.to_vec();
    for c in &mut columns {
        *constant += usize::from(!normalize(c));
    }
    let b = Mat::from_columns(&columns);
    let wide = b.rows < b.cols;
    let covariance = if wide {
        b.times(&b.transposed())
    } else {
        b.transposed().times(&b)
    }
    .regularized(1.0e-2);
    // PseudoInverse(covariance, true): the inverse square root through the SVD, the singular
    // values up to the tolerance left out.
    let n = covariance.rows;
    let svd = vnl_svd_full(&covariance.data, n, n);
    let column_major = |v: Vec<f64>| Mat {
        rows: n,
        cols: n,
        data: v,
    };
    let (u, vt) = (column_major(svd.u).transposed(), column_major(svd.v));
    let mut w = Mat {
        rows: n,
        cols: n,
        data: vec![0.0; n * n],
    };
    let rank = svd.w.iter().filter(|s| s.abs() > TOLERANCE).count();
    for (k, &s) in svd.w.iter().enumerate().take(rank) {
        w.data[k * (n + 1)] = if s > TOLERANCE { 1.0 / s.sqrt() } else { 0.0 };
    }
    let inverse = u.times(&w).times(&vt).transposed();
    let white = if wide {
        inverse.times(&b)
    } else {
        b.times(&inverse)
    };
    white.times(&white.transposed())
}

/// What `CompCorrAuto` computes.
#[derive(Clone, Debug)]
pub struct CompCorr {
    /// The global signal, then the components.
    pub columns: Vec<Vec<f64>>,
    /// The standard deviation of each voxel over time.
    pub deviation: Vec<f32>,
    /// The voxels' normalized series without what the columns explain, volume after volume.
    pub corrected: Vec<f32>,
    /// How many series never change: ANTs gives them random values (ANTS-204).
    pub constant: usize,
}

/// `CompCorrAuto` on the series of `voxels` (the brain): the global signal, and the first
/// `components` principal components of the 5 % of voxels that vary most in time (their second
/// moments are not taken about the mean, as ANTs computes them); the brain's series normalized,
/// what these explain taken out. `Ok(None)` when no voxel varies.
pub fn comp_corr(
    series: Series<'_>,
    voxels: &[usize],
    components: usize,
    n_threads: usize,
) -> Result<Option<CompCorr>, FilterError> {
    Ok(parallel::with_threads(n_threads, || {
        comp_corr_here(series, voxels, components)
    })?)
}

/// The standard deviation of a voxel over time, in float.
fn deviation(series: Series<'_>, v: usize) -> f32 {
    let times = series.times();
    let at = |t: usize| series.data[t * series.volume + v];
    let total = (0..times).fold(0.0f32, |s, t| s + at(t));
    let mean = total / times as f32;
    let var = (0..times).fold(0.0f32, |s, t| s + (at(t) - mean) * (at(t) - mean));
    (var / times as f32).sqrt()
}

/// How many of the voxels' standard deviations are beyond single precision: ANTs' histogram of them
/// (`ThreeTissueConfounds`, `CompCorrAuto`) then has bins without end, and it dies (ANTS-237).
pub fn endless_deviations(
    series: Series<'_>,
    voxels: &[usize],
    n_threads: usize,
) -> Result<usize, FilterError> {
    Ok(parallel::with_threads(n_threads, || {
        (voxels.par_iter())
            .filter(|&&v| deviation(series, v) == f32::INFINITY)
            .count()
    })?)
}

fn comp_corr_here(series: Series<'_>, voxels: &[usize], components: usize) -> Option<CompCorr> {
    let times = series.times();
    let deviation: Vec<f32> = voxels.par_iter().map(|&v| deviation(series, v)).collect();
    let largest = deviation
        .iter()
        .fold(0.0f32, |m, &v| if v > m { v } else { m });
    // The histogram's bin that reaches 95 % of the voxels.
    const BINS: usize = 50;
    let width = largest / BINS as f32;
    let (mut histogram, mut count) = ([0.0f64; BINS], 0.0f32);
    for &d in deviation.iter().filter(|&&d| d > 0.0) {
        let bin = ((d / width) as i32 - 1).clamp(0, BINS as i32 - 1);
        histogram[bin as usize] += 1.0;
        count += 1.0;
    }
    let (mut reached, mut threshold) = (0.0f32, 0.0f32);
    for (j, h) in histogram.iter().enumerate() {
        reached += (h / f64::from(count)) as f32;
        if reached >= 0.95 && threshold <= 0.0 {
            threshold = j as f32 * width;
        }
    }
    let noisy: Vec<usize> = voxels
        .iter()
        .zip(&deviation)
        .filter(|&(_, &d)| d > threshold)
        .map(|(&v, _)| v)
        .collect();
    if noisy.is_empty() {
        return None;
    }
    // The noisy voxels' series times their transpose, voxel after voxel in every sum.
    let mut second = vec![0.0f64; times * times];
    second
        .par_chunks_mut(times)
        .enumerate()
        .for_each(|(i, row)| {
            for &v in &noisy {
                let a = series.at(v, i);
                for (k, r) in row.iter_mut().enumerate() {
                    *r += a * series.at(v, k);
                }
            }
        });
    let covariance = Mat {
        rows: times,
        cols: times,
        data: second,
    }
    .regularized(1.0e-3);
    let svd = vnl_svd_full(&covariance.data, times, times);
    let mut columns = vec![average(series, voxels)];
    for k in 0..components {
        columns.push(svd.v[k * times..(k + 1) * times].to_vec());
    }
    let mut constant = 0usize;
    let explained = projection(&columns, &mut constant);
    // One block of voxels at a time: normalized, then the projection's part taken away.
    const BLOCK: usize = 256;
    let blocks: Vec<(Vec<f64>, usize)> = voxels
        .par_chunks(BLOCK)
        .map(|block| {
            let n = block.len();
            let mut still = 0;
            let mut normal = vec![0.0f64; times * n];
            let mut one = vec![0.0f64; times];
            for (k, &v) in block.iter().enumerate() {
                for (t, o) in one.iter_mut().enumerate() {
                    *o = series.at(v, t);
                }
                still += usize::from(!normalize(&mut one));
                for (t, &o) in one.iter().enumerate() {
                    normal[t * n + k] = o;
                }
            }
            let mut out = normal.clone();
            let mut sum = vec![0.0f64; n];
            for t in 0..times {
                sum.fill(0.0);
                let weights = &explained.data[t * times..(t + 1) * times];
                for (&w, row) in weights.iter().zip(normal.chunks_exact(n)) {
                    for (s, &v) in sum.iter_mut().zip(row) {
                        *s += w * v;
                    }
                }
                for (o, s) in out[t * n..(t + 1) * n].iter_mut().zip(&sum) {
                    *o -= s;
                }
            }
            (out, still)
        })
        .collect();
    let mut corrected = vec![0.0f32; times * voxels.len()];
    for (b, (block, still)) in blocks.iter().enumerate() {
        constant += still;
        let n = block.len() / times;
        for (t, row) in block.chunks_exact(n).enumerate() {
            let at = t * voxels.len() + b * BLOCK;
            for (o, &v) in corrected[at..at + n].iter_mut().zip(row) {
                *o = v as f32;
            }
        }
    }
    Some(CompCorr {
        columns,
        deviation,
        corrected,
        constant,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two voxels, five volumes.
    const DATA: [f32; 10] = [1.0, 10.0, 2.0, 10.0, 4.0, 10.0, 1.0, 10.0, 7.0, 10.0];

    fn series() -> Series<'static> {
        Series {
            data: &DATA,
            volume: 2,
        }
    }

    #[test]
    fn a_matrix_and_the_means_of_tissues() {
        let text = matrix_csv(series(), &[0, 1], 2).unwrap();
        assert_eq!(text, "V0,V1\n1,10\n2,10\n4,10\n1,10\n7,10\n");
        let c = three_tissues(series(), &[0, 1], &[0], &[1], 1).unwrap();
        assert_eq!(c[0], [5.5, 6.0, 7.0, 5.5, 8.5]);
        assert_eq!((c[1][4], c[2][4]), (7.0, 10.0));
    }

    #[test]
    fn the_leverage_of_a_volume() {
        // The means are 3 and 10: |x - 3| / 5.
        let ants = leverage(series(), 2, true, 2).unwrap();
        let raw: Vec<f64> = ants.iter().map(|r| r.0).collect();
        assert_eq!(raw, [0.4, 0.2, 0.2, 0.4, 0.8]);
        assert!(ants[0].1.is_nan() && ants[0].1.is_sign_negative());
        assert_eq!(ants[1].1, (0.2f64 - 0.4).abs() / 0.2);
        let fix = leverage(series(), 2, false, 1).unwrap();
        assert_eq!(fix[0].1, (0.4f64 - 0.2).abs() / 0.4);
        assert_eq!(fix[1].1, ((0.2f64 - 0.4).abs() + 0.0) / 2.0 / 0.2);
        assert!(leverage_csv(&ants).starts_with("Raw_Leverage,K_Neighbors_Distance\n0.4,-nan\n"));
    }

    #[test]
    fn the_components_leave_nothing_of_what_they_explain() {
        // 40 voxels that share one course, with their own small noise.
        let (times, volume) = (12usize, 40usize);
        let course = |t: usize| ((t * 7) % 5) as f32 - 2.0;
        let data: Vec<f32> = (0..times * volume)
            .map(|i| {
                let (t, v) = (i / volume, i % volume);
                100.0 + course(t) * (1.0 + v as f32) + ((i * 37) % 11) as f32 * 0.01
            })
            .collect();
        let s = Series {
            data: &data,
            volume,
        };
        let voxels: Vec<usize> = (0..volume).collect();
        let a = comp_corr(s, &voxels, 2, 1).unwrap().unwrap();
        let b = comp_corr(s, &voxels, 2, 3).unwrap().unwrap();
        assert_eq!(a.corrected, b.corrected);
        assert_eq!((a.columns.len(), a.constant), (3, 0));
        let left = a.corrected[..volume]
            .iter()
            .fold(0.0f32, |m, v| m.max(v.abs()));
        assert!(left < 0.2, "{left}");
        // A series that never changes has no components.
        let flat = vec![3.0f32; times * volume];
        let s = Series {
            data: &flat,
            volume,
        };
        assert!(comp_corr(s, &voxels, 2, 1).unwrap().is_none());
    }
}
