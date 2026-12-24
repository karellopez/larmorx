// SPDX-License-Identifier: Apache-2.0
//! ImageMath's operations that make matrices of images (ANTs v2.6.5,
//! `Examples/ImageMath_Templates.hxx`; `Utilities/antsMatrixUtilities.h/.hxx`):
//! `ConvertImageSetToMatrix`, `RandomlySampleImageSetToCSV`, `ConvertImageSetToEigenvectors` and
//! `TimeSeriesRegionCorr`.

use larmorx_core::vnl_svd::vnl_svd_full;
use larmorx_registration::rng::RandomIterator;

use crate::cli::cstd::format_g_precision;

/// `CSVNumericObjectFileWriter<double>`: the column headers, then each row after its header, 15
/// digits.
pub fn matrix_text(
    columns: Option<&[String]>,
    rows: Option<&[String]>,
    count: (usize, usize),
    value: impl Fn(usize, usize) -> f64,
) -> String {
    let mut out = String::new();
    if let Some(columns) = columns {
        out.push_str(&columns.join(","));
        out.push('\n');
    }
    for r in 0..count.0 {
        if let Some(name) = rows.and_then(|names| names.get(r)) {
            out.push_str(name);
            out.push(',');
        }
        for c in 0..count.1 {
            if c > 0 {
                out.push(',');
            }
            out.push_str(&format_g_precision(value(r, c), 15));
        }
        out.push('\n');
    }
    out
}

/// `V0`, `V1`, ...: the names of a matrix's voxels.
pub fn voxel_names(count: usize) -> Vec<String> {
    (0..count).map(|v| format!("V{v}")).collect()
}

/// The voxels `ImageRandomConstIteratorWithIndex` visits in an image of `size`: `count` of them,
/// drawn with replacement by the Mersenne Twister seeded with `seed`.
pub fn random_voxels(size: &[usize], count: usize, seed: i32) -> Vec<usize> {
    fn run<const D: usize>(size: &[usize], count: usize, seed: i32) -> Vec<usize> {
        let size: [usize; D] = std::array::from_fn(|k| size[k]);
        RandomIterator::<D>::new(size, [0; D], seed)
            .samples(count)
            .into_iter()
            .map(|index| {
                let (mut at, mut stride) = (0, 1);
                for k in 0..D {
                    at += index[k] as usize * stride;
                    stride *= size[k];
                }
                at
            })
            .collect()
    }
    match size.len() {
        2 => run::<2>(size, count, seed),
        3 => run::<3>(size, count, seed),
        _ => run::<4>(size, count, seed),
    }
}

/// One label's part of [`eigenvectors`].
#[derive(Clone, Debug, PartialEq)]
pub struct LabelVectors {
    /// Each image's mean over the label's voxels.
    pub mean: Vec<f64>,
    /// The eigenvectors, the one of the largest eigenvalue first, one value per image.
    pub vectors: Vec<Vec<f64>>,
    /// How much of the trace the first 1, 2, ... eigenvalues hold (percent).
    pub explained: Vec<f64>,
}

/// `ConvertImageSetToEigenvectors` for one label: `images` holds each image's values in the
/// label's voxels. The eigenvectors of `X·Xᵀ + 0.001·I` (`GetCovMatEigenvectors`, which calls it
/// a covariance but takes no mean away), by its singular value decomposition.
pub fn label_vectors(images: &[Vec<f64>], count: usize) -> LabelVectors {
    let n = images.len();
    let voxels = images.first().map_or(0, Vec::len);
    let mean = images
        .iter()
        .map(|i| i.iter().fold(0.0, |s, v| s + v) / voxels as f64)
        .collect();
    let mut covariance = vec![0.0f64; n * n];
    for i in 0..n {
        for j in 0..n {
            let mut s = 0.0;
            for (a, b) in images[i].iter().zip(&images[j]) {
                s += a * b;
            }
            covariance[i * n + j] = if i == j { 1.0e-3 + s } else { s };
        }
    }
    let trace: f64 = (0..n).fold(0.0, |s, i| s + covariance[i * (n + 1)]);
    let svd = vnl_svd_full(&covariance, n, n);
    let mut sum = 0.0;
    let explained = svd
        .w
        .iter()
        .map(|&w| {
            // `vnl_svd(matrix, 0.01)`: smaller singular values are 0.
            sum += if w.abs() <= 1.0e-2 { 0.0 } else { w };
            sum / trace * 100.0
        })
        .collect();
    let vectors = (0..count.min(n))
        .map(|k| svd.v[k * n..(k + 1) * n].to_vec())
        .collect();
    LabelVectors {
        mean,
        vectors,
        explained,
    }
}

/// `TimeSeriesRegionCorr`: the correlations of the regions' mean time courses. `series` holds
/// `times` values for each voxel, one voxel after the other; `labels` each voxel's region (from
/// 1). A pair of which one region has `smallest` voxels or fewer is -1, as is the diagonal.
pub fn region_correlations(
    series: &[f32],
    times: usize,
    labels: &[u32],
    smallest: u32,
) -> (usize, Vec<f32>) {
    let regions = labels.iter().copied().max().unwrap_or(0) as usize;
    let mut signal = vec![0.0f64; regions * times];
    let mut count = vec![0.0f64; regions];
    for (v, &l) in labels.iter().enumerate() {
        if l == 0 {
            continue;
        }
        let region = l as usize - 1;
        count[region] += 1.0;
        for t in 0..times {
            signal[region * times + t] += f64::from(series[v * times + t]);
        }
    }
    for (row, &n) in signal.chunks_mut(times.max(1)).zip(&count) {
        for v in row {
            *v /= n;
        }
    }
    let mut out = vec![-1.0f32; regions * regions];
    let large = |r: usize| count[r] > f64::from(smallest);
    for i in 0..regions {
        for j in i + 1..regions {
            if !large(i) || !large(j) {
                continue;
            }
            let (p, q) = (&signal[i * times..][..times], &signal[j * times..][..times]);
            let sum = |f: &dyn Fn(usize) -> f64| (0..times).fold(0.0, |s, t| s + f(t));
            let products = sum(&|t| p[t] * q[t]);
            let part = 1.0 / times as f64;
            let (x, y) = (sum(&|t| p[t]), sum(&|t| q[t]));
            let (xx, yy) = (sum(&|t| p[t] * p[t]), sum(&|t| q[t] * q[t]));
            let above = products - part * x * y;
            let below = ((xx - part * x * x) * (yy - part * y * y)).sqrt();
            let mut r = 0.0;
            if below > 0.0 {
                r = above / below;
            }
            if !r.is_finite() {
                r = 0.0;
            }
            out[i * regions + j] = r as f32;
            out[j * regions + i] = r as f32;
        }
    }
    (regions, out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_eigenvector_of_images_that_differ_by_a_factor() {
        let base = [1.0, 2.0, -1.0, 4.0, 0.5];
        let images: Vec<Vec<f64>> = [1.0, 2.0, 3.0]
            .iter()
            .map(|f| base.iter().map(|v| v * f).collect())
            .collect();
        let l = label_vectors(&images, 2);
        let norm = 14.0f64.sqrt();
        let sign = l.vectors[0][0].signum();
        for (k, v) in l.vectors[0].iter().enumerate() {
            assert!((sign * v - (k + 1) as f64 / norm).abs() < 1e-9);
        }
        assert!((l.explained[0] - 100.0).abs() < 0.01 && l.vectors.len() == 2);
        assert!((l.mean[1] - 2.6).abs() < 1e-12);
    }

    #[test]
    fn regions_that_go_together() {
        // Voxels 0 to 3 up, 4 to 7 down, 8 too few to count.
        let labels = [1, 1, 1, 1, 2, 2, 2, 2, 3];
        let series: Vec<f32> = (0..9 * 5)
            .map(|k| {
                let (v, t) = (k / 5, (k % 5) as f32);
                (if v < 4 { t } else { -t }) + v as f32
            })
            .collect();
        let (n, r) = region_correlations(&series, 5, &labels, 3);
        assert_eq!((n, r[1], r[3], r[0], r[2]), (3, -1.0, -1.0, -1.0, -1.0));
        let (_, r) = region_correlations(&series, 5, &labels, 0);
        assert!((r[5] - 1.0).abs() < 1e-6);
    }

    #[test]
    fn a_table_with_names() {
        let names = voxel_names(2);
        let value = |r: usize, c: usize| (r * 2 + c) as f64 / 3.0;
        assert_eq!(
            matrix_text(None, Some(&names), (2, 2), value),
            "V0,0,0.333333333333333\nV1,0.666666666666667,1\n"
        );
    }
}
