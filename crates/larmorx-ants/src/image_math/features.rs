// SPDX-License-Identifier: Apache-2.0
//! ImageMath's blobs (ANTs v2.6.5, `Examples/ImageMath_Templates.hxx`, `BlobDetector`,
//! `MatchBlobs`, `getBlobCorrespondenceMatrix`): two images' features paired by the correlation of
//! the patches around them, and the pairs kept that agree on the distances between the features.
//! The detector and the patches are `antsAI`'s ([`crate::ai_blobs`]).

use larmorx_core::defects::Notices;
use larmorx_image::FilterError;
pub use larmorx_image::blobs::Blob;
use larmorx_registration::Image;

use super::fields::space;
use super::matrices::random_voxels;
use crate::ai_blobs::{self, BlobFailure, Correspondence, PatchOptions};
use crate::image::AntsImage;

/// Below this value no feature is used (`smallval`).
const DARK: f32 = 1.0e-2;
const LARGEST_RADIUS_DIFFERENCE: f32 = 0.25;

/// Runs `$f::<D>` with the image's dimension.
macro_rules! by_dimension {
    ($d:expr, $f:ident($($a:expr),*)) => {
        match $d {
            2 => $f::<2>($($a),*),
            3 => $f::<3>($($a),*),
            4 => $f::<4>($($a),*),
            d => Err(FilterError::Invalid(format!("{d} dimensions"))),
        }
    };
}

fn image<const D: usize>(i: &AntsImage<f32>) -> Result<Image<f32, D>, FilterError> {
    Ok(Image::new(space::<D>(&i.geometry)?, i.data.clone()))
}

/// The blobs of `image`: at most `count`, from σ² = 1 to 1024 mm² in 10 steps an octave.
pub fn detect_blobs(
    image: &AntsImage<f32>,
    count: u32,
    which: &str,
    notices: &mut Notices,
    n_threads: usize,
) -> Result<Vec<Blob>, FilterError> {
    by_dimension!(
        image.dim(),
        detect_in(image, count, which, notices, n_threads)
    )
}

fn detect_in<const D: usize>(
    i: &AntsImage<f32>,
    count: u32,
    which: &str,
    notices: &mut Notices,
    n_threads: usize,
) -> Result<Vec<Blob>, FilterError> {
    ai_blobs::detect::<D>(&image(i)?, count, which, notices, n_threads).map_err(|e| {
        FilterError::Invalid(match e {
            BlobFailure::Uncaught(e) => e.description,
            other => format!("{other:?}"),
        })
    })
}

/// The voxel of a blob's centre.
pub fn voxel_of(blob: &Blob, size: &[usize]) -> usize {
    let (mut at, mut stride) = (0, 1);
    for (&c, &n) in blob.center.iter().zip(size) {
        at += c as usize * stride;
        stride *= n;
    }
    at
}

/// `getBlobCorrespondenceMatrix`: the correlation of the patches of radius `radius` around each
/// blob of `a` and each of `b` (0 where it is negative, where a patch leaves its image, or where
/// a centre is dark), as ANTs compares them and in the best orientation (ANTS-116).
pub fn correspondence(
    a: &AntsImage<f32>,
    b: &AntsImage<f32>,
    blobs: (&[Blob], &[Blob]),
    radius: i64,
    n_threads: usize,
) -> Result<Correspondence, FilterError> {
    by_dimension!(a.dim(), correspondence_in(a, b, blobs, radius, n_threads))
}

fn correspondence_in<const D: usize>(
    a: &AntsImage<f32>,
    b: &AntsImage<f32>,
    blobs: (&[Blob], &[Blob]),
    radius: i64,
    n_threads: usize,
) -> Result<Correspondence, FilterError> {
    let options = PatchOptions {
        radius,
        single: true,
    };
    ai_blobs::correspondence::<D>(&image(a)?, &image(b)?, blobs.0, blobs.1, options, n_threads)
        .map_err(|e| FilterError::Invalid(e.description))
}

/// Two images' blobs to be paired.
#[derive(Clone, Copy)]
pub struct Candidates<'a> {
    pub images: [&'a AntsImage<f32>; 2],
    pub blobs: [&'a [Blob]; 2],
}

impl Candidates<'_> {
    /// Whether two blobs may be a pair: the radius of the second above 1 and near the first's,
    /// neither centre dark.
    fn fit(&self, i: usize, j: usize) -> bool {
        let (a, b) = (&self.blobs[0][i], &self.blobs[1][j]);
        let bright = |k: usize, blob: &Blob| {
            self.images[k].data[voxel_of(blob, self.images[k].size())] > DARK
        };
        b.object_radius() > 1.0
            && ((b.object_radius() - a.object_radius()).abs() as f32) < LARGEST_RADIUS_DIFFERENCE
            && bright(0, a)
            && bright(1, b)
    }
}

/// The first largest element of `m` (`vnl_matrix::arg_max`).
fn largest(m: &[f32]) -> (usize, f32) {
    let mut best = (0, m[0]);
    for (k, &v) in m.iter().enumerate().skip(1) {
        if v > best.1 {
            best = (k, v);
        }
    }
    best
}

fn clear_cross(m: &mut [f32], columns: usize, at: usize) {
    let (row, column) = (at / columns, at % columns);
    m[row * columns..(row + 1) * columns].fill(0.0);
    for v in m[column..].iter_mut().step_by(columns) {
        *v = 0.0;
    }
}

/// A pair of blobs, and the correlation it was chosen for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pair {
    pub first: usize,
    pub second: usize,
    pub correlation: f32,
}

/// `BlobDetector`'s pairs: up to `wanted` pairs of the largest correlations, each blob once.
/// `exhausted`: ANTS-111, ANTs goes on when no correlation is left (with the first two blobs).
pub fn best_pairs(
    candidates: Candidates<'_>,
    correlations: &[f32],
    wanted: f32,
    exhausted: bool,
) -> Vec<Pair> {
    let columns = candidates.blobs[1].len();
    let mut m = correlations.to_vec();
    let mut pairs: Vec<Pair> = Vec::new();
    for _ in 0..candidates.blobs[0].len() {
        if (pairs.len() + 1) as f32 >= wanted + 1.0 {
            break;
        }
        let (at, value) = largest(&m);
        if !exhausted && value <= 0.0 {
            break;
        }
        let (first, second) = (at / columns, at % columns);
        if candidates.fit(first, second) {
            pairs.push(Pair {
                first,
                second,
                correlation: value,
            });
        }
        clear_cross(&mut m, columns, at);
    }
    pairs
}

/// `MatchBlobs`' pairs: rounds of [`best_pairs`]' choice, until there are `wanted`; a pair chosen in
/// one round is not chosen in the next ones. `None` where ANTs never ends (`exhausted`, ANTS-111:
/// no correlation left, and the first two blobs are no pair).
pub fn many_pairs(
    candidates: Candidates<'_>,
    correlations: &[f32],
    wanted: u32,
    exhausted: bool,
) -> Option<Vec<Pair>> {
    let columns = candidates.blobs[1].len();
    let (mut hard, mut soft) = (correlations.to_vec(), correlations.to_vec());
    let mut pairs: Vec<Pair> = Vec::new();
    let mut spent = false;
    while (pairs.len() as u32).wrapping_add(1) < wanted.wrapping_add(1) {
        let mut at = largest(&hard).0;
        if at == 0 {
            hard.copy_from_slice(&soft);
            at = largest(&hard).0;
        }
        let value = hard[at];
        if value <= 0.0 {
            if !exhausted {
                break;
            }
            if spent && !candidates.fit(0, 0) {
                return None;
            }
            spent = true;
        }
        let (first, second) = (at / columns, at % columns);
        if candidates.fit(first, second) {
            pairs.push(Pair {
                first,
                second,
                correlation: correlations[at],
            });
        }
        clear_cross(&mut hard, columns, at);
        soft[at] = 0.0;
    }
    Some(pairs)
}

/// The ratios of the squared distances (in voxels) between the pairs' second blobs and their
/// first ones, a row per pair; 0 where the first ones are the same.
pub fn distance_ratios(candidates: Candidates<'_>, pairs: &[Pair]) -> Vec<f32> {
    let apart = |k: usize, i: usize, j: usize| {
        let (a, b) = (
            &candidates.blobs[k][i].center,
            &candidates.blobs[k][j].center,
        );
        a.iter().zip(b).fold(0.0f32, |s, (x, y)| {
            let d = (x - y) as f32;
            s + d * d
        })
    };
    let mut out = Vec::with_capacity(pairs.len() * pairs.len());
    for p in pairs {
        for q in pairs {
            let before = apart(0, p.first, q.first);
            out.push(if before > 0.0 {
                apart(1, p.second, q.second) / before
            } else {
                0.0
            });
        }
    }
    out
}

/// Whether each pair has at least `neighbours` others whose distance changed by less than
/// `tolerance` (of the squared distance).
pub fn consistent(ratios: &[f32], count: usize, tolerance: f32, neighbours: f32) -> Vec<bool> {
    (0..count)
        .map(|p| {
            let near = (0..count)
                .filter(|&q| q != p && (ratios[q * count + p] - 1.0).abs() < tolerance)
                .count();
            near as f32 >= neighbours
        })
        .collect()
}

/// The voxels above 0 of a landmark image as blobs of σ 1, with their values.
pub fn landmark_blobs(landmarks: &AntsImage<f32>) -> Vec<Blob> {
    let size = landmarks.size();
    (0..landmarks.len())
        .filter(|&v| landmarks.data[v] > 0.0)
        .map(|v| blob_at(v, size, landmarks.data[v]))
        .collect()
}

/// A tenth of an image's voxels, drawn at random with `seed`, as blobs of σ 1.
pub fn random_blobs(image: &AntsImage<f32>, seed: i32) -> Vec<Blob> {
    let count = (f64::from(image.len() as f32 as u32) * 0.1) as u32;
    random_voxels(image.size(), count as usize, seed)
        .into_iter()
        .map(|v| blob_at(v, image.size(), image.data[v]))
        .collect()
}

fn blob_at(voxel: usize, size: &[usize], value: f32) -> Blob {
    let mut rest = voxel;
    Blob {
        center: size
            .iter()
            .map(|&n| {
                let c = (rest % n) as i64;
                rest /= n;
                c
            })
            .collect(),
        // `SetSigmaInObjectSpace(1)`; `Blob::object_radius` multiplies by √(D/2).
        sigma: 1.0 / (size.len() as f64 / 2.0).sqrt(),
        value,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::image_math::grids::default_geometry;

    #[test]
    fn pairs_that_keep_their_distances() {
        let size = [20, 20];
        let image = AntsImage {
            data: vec![1.0f32; 400],
            geometry: default_geometry(&size),
            meta: Default::default(),
        };
        let at = |x: usize, y: usize| blob_at(y * 20 + x, &size, 1.0);
        let first = [at(3, 3), at(10, 3), at(3, 12), at(9, 9), at(15, 15)];
        // The same places two voxels on, but the last.
        let second = [at(5, 5), at(12, 5), at(5, 14), at(11, 11), at(2, 18)];
        let c = Candidates {
            images: [&image, &image],
            blobs: [&first, &second],
        };
        let mut m = vec![0.0f32; 25];
        for k in 0..5 {
            m[k * 6] = 0.9 - 0.1 * k as f32;
        }
        let pairs = best_pairs(c, &m, 10.0, false);
        assert_eq!(pairs.len(), 5);
        assert!(
            pairs
                .iter()
                .enumerate()
                .all(|(k, p)| (p.first, p.second) == (k, k))
        );
        let kept = consistent(&distance_ratios(c, &pairs), 5, 0.02, 3.0);
        assert_eq!(kept, [true, true, true, true, false]);
        // ANTS-111: with no correlation left, the first two blobs again and again.
        let again = many_pairs(c, &[0.0; 25], 3, true).unwrap();
        assert!(again.len() == 3 && again.iter().all(|p| (p.first, p.second) == (0, 0)));
        assert!(many_pairs(c, &[0.0; 25], 3, false).unwrap().is_empty());
    }
}
