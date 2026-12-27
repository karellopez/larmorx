// SPDX-License-Identifier: Apache-2.0
//! ImageMath's operations on label images (`ImageMath_Templates.hxx`, ANTs v2.6.5): tables of the
//! labels ([`label_stats`], `LabelStats`; [`roi_statistics`], `ROIStatistics`; [`overlaps`],
//! `DiceAndMinDistSum`), their interfaces ([`remove_interfaces`], [`enumerate_interfaces`]),
//! thickness ([`thickness`]) and surface ([`surface_area`]), clusters under a size
//! ([`cluster_threshold`]), several segmentations of one image ([`staple`],
//! `itkSTAPLEImageFilter`; [`correlation_vote`]), the order of three tissues ([`tissue_order`],
//! `Check3TissueLabeling`) and N4's weight mask of pure tissues ([`pure_tissue`]).

use larmorx_core::defects::{Notice, UpstreamDefects};
use larmorx_core::{IndexFloor, math, parallel};
use larmorx_image::FilterError;
use larmorx_image::VolumeRef;
use larmorx_image::components::{connected_components, relabel_components};
use larmorx_image::distance::danielsson_distance_map;
use larmorx_image::itk_math::almost_equal_f32;
use larmorx_io::nifti::itk::ItkGeometry;
use larmorx_registration::Space;
use larmorx_registration::interp::at_cindex_with;
use rayon::prelude::*;

use super::grids::{gathered, grid, offsets_at};
use super::morphology::{Morphology, morphological};

const CHUNK: usize = 1 << 12;

/// Where a count in single precision stops: 2²⁴ + 1 is 2²⁴.
pub const FLOAT_COUNT: u64 = 1 << 24;

/// A cube of voxels around each voxel, the nearest voxel of the image standing for one outside
/// (ITK's `NeighborhoodIterator`): x fastest.
struct Hood {
    size: Vec<usize>,
    strides: Vec<usize>,
    radius: usize,
    offsets: Vec<Vec<i64>>,
    linear: Vec<isize>,
}

impl Hood {
    fn new(size: &[usize], radius: usize) -> Self {
        let strides = larmorx_image::strides(size);
        let side = 2 * radius + 1;
        let count = side.pow(size.len() as u32);
        let offsets: Vec<Vec<i64>> = (0..count)
            .map(|mut k| {
                size.iter()
                    .map(|_| {
                        let o = (k % side) as i64 - radius as i64;
                        k /= side;
                        o
                    })
                    .collect()
            })
            .collect();
        let linear = offsets
            .iter()
            .map(|o| {
                o.iter()
                    .zip(&strides)
                    .map(|(&o, &s)| o as isize * s as isize)
                    .sum()
            })
            .collect();
        Hood {
            size: size.to_vec(),
            strides,
            radius,
            offsets,
            linear,
        }
    }

    /// The voxel's index, and whether its whole neighbourhood is in the image.
    fn index(&self, mut at: usize, index: &mut [usize]) -> bool {
        let mut inside = true;
        for (i, &n) in index.iter_mut().zip(&self.size) {
            *i = at % n;
            at /= n;
            inside &= *i >= self.radius && *i + self.radius < n;
        }
        inside
    }

    /// `each(k, offset)` for the neighbours of voxel `at` in order; with `clamp` those outside
    /// give the nearest voxel's offset, else they are left out.
    fn visit(&self, at: usize, clamp: bool, mut each: impl FnMut(usize, usize)) {
        let mut index = [0usize; 8];
        let index = &mut index[..self.size.len()];
        if self.index(at, index) {
            for (k, &l) in self.linear.iter().enumerate() {
                each(k, (at as isize + l) as usize);
            }
            return;
        }
        'next: for (k, offset) in self.offsets.iter().enumerate() {
            let mut to = 0;
            for (((&o, &i), &n), &s) in offset
                .iter()
                .zip(&*index)
                .zip(&self.size)
                .zip(&self.strides)
            {
                let mut v = i as i64 + o;
                if v < 0 || v >= n as i64 {
                    if !clamp {
                        continue 'next;
                    }
                    v = v.clamp(0, n as i64 - 1);
                }
                to += v as usize * s;
            }
            each(k, to);
        }
    }
}

/// The labels of `data` other than 0, in the order they appear.
fn labels_in_order(data: &[f32]) -> Vec<f32> {
    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::new();
    let mut last = 0.0f32;
    for &l in data {
        if l != 0.0 && !l.is_nan() && l.to_bits() != last.to_bits() {
            last = l;
            if seen.insert(l.to_bits()) {
                out.push(l);
            }
        }
    }
    out
}

/// `each(offset, position)` for the voxels `keep` keeps, in memory order: the position in the image's
/// physical space as `TransformIndexToPhysicalPoint` computes it (`ItkGrid::index_to_point`, term
/// for term, without an allocation).
fn for_each_point(
    geometry: &ItkGeometry,
    keep: impl Fn(usize) -> bool,
    mut each: impl FnMut(usize, &[f64]),
) {
    let d = geometry.ndim;
    let matrix = grid(geometry).index_to_point_matrix();
    let (mut index, mut point) = ([0usize; 8], [0.0f64; 8]);
    let n: usize = geometry.size.iter().product();
    for at in 0..n {
        if keep(at) {
            for (i, p) in point[..d].iter_mut().enumerate() {
                *p = geometry.origin[i];
                for (m, &k) in matrix[i * d..(i + 1) * d].iter().zip(&index[..d]) {
                    *p += m * k as f64;
                }
            }
            each(at, &point[..d]);
        }
        for (i, &s) in index.iter_mut().zip(&geometry.size) {
            *i += 1;
            if *i < s {
                break;
            }
            *i = 0;
        }
    }
}

/// The product of the spacings, in float.
fn voxel_volume(geometry: &ItkGeometry) -> f32 {
    geometry.spacing.iter().fold(1.0f32, |v, &s| v * s as f32)
}

/// One label of [`label_stats`].
#[derive(Clone, Debug, PartialEq)]
pub struct LabelRow {
    pub label: f32,
    /// The mean position, in ITK's space (LPS) and the series' time.
    pub center: Vec<f64>,
    /// The sum of the values.
    pub mass: f32,
    pub volume: f32,
    pub count: f32,
}

/// `LabelStats`: every label other than 0 in increasing order, with its mean position, the sum of
/// `values` over it, its volume and its number of voxels. ANTs sums the values and counts the
/// voxels in single precision (ANTS-206: a label's count stops at 2²⁴ and its mass loses digits):
/// the rows in double precision, and ANTs'.
pub fn label_stats(
    labels: &[f32],
    values: Option<&[f32]>,
    geometry: &ItkGeometry,
) -> [Vec<LabelRow>; 2] {
    let mut names = labels_in_order(labels);
    names.sort_by(f32::total_cmp);
    // A voxel counts for every label within ITK's tolerance of its own.
    let same: Vec<Vec<usize>> = names
        .iter()
        .map(|&a| {
            (0..names.len())
                .filter(|&k| almost_equal_f32(a, names[k]))
                .collect()
        })
        .collect();
    let of: std::collections::HashMap<u32, usize> = names
        .iter()
        .enumerate()
        .map(|(k, l)| (l.to_bits(), k))
        .collect();
    let d = geometry.ndim;
    #[derive(Clone)]
    struct Sum {
        center: Vec<f64>,
        mass: f64,
        float_mass: f32,
        count: u64,
        float_count: f32,
    }
    let zero = Sum {
        center: vec![0.0; d],
        mass: 0.0,
        float_mass: 0.0,
        count: 0,
        float_count: 0.0,
    };
    let mut sums = vec![zero; names.len()];
    let labelled = |at: usize| labels[at] != 0.0 && !labels[at].is_nan();
    let mut last = (0.0f32, 0usize);
    for_each_point(geometry, labelled, |at, point| {
        if labels[at].to_bits() != last.0.to_bits() {
            last = (labels[at], of[&labels[at].to_bits()]);
        }
        for &k in &same[last.1] {
            let s = &mut sums[k];
            s.count += 1;
            s.float_count += 1.0;
            if let Some(v) = values {
                s.mass += f64::from(v[at]);
                s.float_mass += v[at];
            }
            for (c, p) in s.center.iter_mut().zip(point) {
                *c += p;
            }
        }
    });
    let element = voxel_volume(geometry);
    [true, false].map(|double| {
        names
            .iter()
            .zip(&sums)
            .map(|(&label, s)| {
                let (count, mass) = if double {
                    (s.count as f32, s.mass as f32)
                } else {
                    (s.float_count, s.float_mass)
                };
                LabelRow {
                    label,
                    center: s.center.iter().map(|c| c / f64::from(count)).collect(),
                    mass,
                    volume: element * count,
                    count,
                }
            })
            .collect()
    })
}

/// One region of [`roi_statistics`].
#[derive(Clone, Debug, PartialEq)]
pub struct RoiRow {
    /// The voxels of the region whose value is not 0 (within 1e-9), and the sum of the values.
    pub size: f64,
    pub mass: f64,
    /// The mean position of all its voxels (0 for a region without a value).
    pub center: Vec<f64>,
}

/// `ROIStatistics`: the regions 1 to `count` (or to the largest label, when that is less), the
/// values interpolated at the voxels' positions. ANTs' positions are in single precision, so a voxel
/// takes a millionth of its neighbours' values and one of value 0 counts among those with a value
/// ([`UpstreamDefects::Reproduce`], ANTS-213).
pub fn roi_statistics(
    labels: &[f32],
    values: &[f32],
    geometry: &ItkGeometry,
    values_geometry: &ItkGeometry,
    count: usize,
    mode: UpstreamDefects,
) -> Result<Vec<RoiRow>, FilterError> {
    match geometry.ndim {
        2 => roi_rows::<2>(labels, values, geometry, values_geometry, count, mode),
        3 => roi_rows::<3>(labels, values, geometry, values_geometry, count, mode),
        4 => roi_rows::<4>(labels, values, geometry, values_geometry, count, mode),
        d => Err(FilterError::Invalid(format!("{d} dimensions"))),
    }
}

fn space<const D: usize>(g: &ItkGeometry) -> Result<Space<D>, FilterError> {
    Space::new(
        std::array::from_fn(|k| g.size[k]),
        [0; D],
        std::array::from_fn(|k| g.spacing[k]),
        std::array::from_fn(|k| g.origin[k]),
        std::array::from_fn(|i| std::array::from_fn(|j| g.direction[i][j])),
    )
    .map_err(|e| FilterError::Invalid(e.description))
}

fn roi_rows<const D: usize>(
    labels: &[f32],
    values: &[f32],
    geometry: &ItkGeometry,
    values_geometry: &ItkGeometry,
    count: usize,
    mode: UpstreamDefects,
) -> Result<Vec<RoiRow>, FilterError> {
    let largest = labels
        .iter()
        .fold(0.0f32, |m, &l| if l > m { l } else { m }) as usize;
    let (own, other) = (space::<D>(geometry)?, space::<D>(values_geometry)?);
    let floor = IndexFloor::new(UpstreamDefects::Fix);
    let n = largest.min(count);
    let mut size = vec![0.0f64; largest + 1];
    let mut mass = vec![0.0f64; largest + 1];
    let mut center = vec![[0.0f64; D]; n + 1];
    let mut voxels = vec![0u64; n + 1];
    for (at, &label) in labels.iter().enumerate() {
        if label.is_nan() || label <= 0.0 {
            continue;
        }
        let point = own.index_to_point(&own.index_of(at));
        let pixel = |k: usize| f64::from(values[k]);
        let v = if mode.fix() {
            let c: [f64; D] = other.point_to_cindex(&point);
            if other.is_inside_buffer(&c) {
                at_cindex_with(&other, &c, &floor, pixel) as f32
            } else {
                0.0
            }
        } else {
            // `LinearInterpolateImageFunction<ImageType, float>`: a point and an index of floats.
            let c: [f32; D] = other.point_to_cindex(&point.map(|v| f64::from(v as f32)));
            if other.is_inside_buffer(&c) {
                at_cindex_with(&other, &c, &floor, pixel) as f32
            } else {
                0.0
            }
        };
        if f64::from(v.abs()) > 1.0e-9 {
            size[label as usize] += 1.0;
            mass[label as usize] += f64::from(v);
        }
        let near = (label.round() as usize).clamp(1, n.max(1));
        if near <= n && almost_equal_f32(label, near as f32) {
            voxels[near] += 1;
            for (c, p) in center[near].iter_mut().zip(&point) {
                *c += p;
            }
        }
    }
    Ok((1..=n)
        .map(|k| {
            let of = if size[k] > 0.0 { voxels[k] } else { 0 };
            RoiRow {
                size: size[k],
                mass: mass[k],
                center: if of == 0 {
                    vec![0.0; D]
                } else {
                    center[k].iter().map(|c| c / of as f64).collect()
                },
            }
        })
        .collect())
}

/// `LabelThickness`: twice the volume of each label over the number of its voxels on the border
/// with the background, in millimetres, in every voxel of the label.
///
/// [`UpstreamDefects::Reproduce`] (ANTS-207): ANTs counts a border voxel for the label *minus* the
/// smallest value in ITK's ball around it (faces and edges), so where two labels touch at the border it counts for
/// another label; and it takes the voxel's size as its volume to the power 0.3333 whatever the
/// image's dimensions. The notices are the erosion's (ITK-95).
pub fn thickness(
    labels: VolumeRef<'_, f32>,
    n_threads: usize,
    mode: UpstreamDefects,
) -> Result<(Vec<f32>, Vec<Notice>), FilterError> {
    let (eroded, notices) =
        morphological(labels, Morphology::GrayscaleErode, 1, 1.0, n_threads, mode)?;
    let largest = labels
        .data
        .iter()
        .fold(0.0f32, |m, &l| if l > m { l } else { m }) as usize;
    let element = labels.spacing.iter().fold(1.0f32, |v, &s| v * s as f32);
    let exponent = if mode.fix() {
        1.0 / labels.size.len() as f64
    } else {
        0.3333
    };
    let voxel = math::pow(f64::from(element), exponent) as f32;
    let hood = Hood::new(labels.size, 1);
    // Whether the voxel touches the background, face, edge or corner.
    let at_border: Vec<bool> = parallel::with_threads(n_threads, || {
        labels
            .data
            .par_iter()
            .with_min_len(CHUNK)
            .enumerate()
            .map(|(at, &l)| {
                let mut touches = false;
                if l > 0.0 && l - eroded[at] > 0.0 {
                    hood.visit(at, true, |_, to| {
                        touches |= almost_equal_f32(labels.data[to], 0.0);
                    });
                }
                touches
            })
            .collect()
    })?;
    let mut surface = vec![0.0f64; largest + 1];
    let mut volume = vec![0.0f64; largest + 1];
    for (at, &l) in labels.data.iter().enumerate() {
        if l > 0.0 {
            volume[l as usize] += 1.0;
            if at_border[at] {
                let k = if mode.fix() { l } else { l - eroded[at] };
                surface[k as usize] += 1.0;
            }
        }
    }
    let data = labels
        .data
        .iter()
        .zip(&eroded)
        .map(|(&l, &e)| {
            if l.is_nan() || l <= 0.0 {
                return e;
            }
            let k = l as usize;
            if surface[k] > 0.0 {
                (volume[k] / surface[k]) as f32 * 2.0 * voxel
            } else {
                voxel
            }
        })
        .collect();
    Ok((data, notices))
}

/// `LabelSurfaceArea`: for each voxel above 0.1, the sum of its neighbours' values within `radius`
/// and closer than twice the mean voxel size (compared with the distance in voxels, as ANTs does),
/// times the square of that size over `radius^(d−1)`.
pub fn surface_area(
    labels: VolumeRef<'_, f32>,
    radius: usize,
    n_threads: usize,
) -> Result<Vec<f32>, FilterError> {
    let d = labels.size.len();
    let mut size = 0.0f64;
    for s in labels.spacing {
        size += s;
    }
    size /= d as f64;
    let square = size * size;
    let reference = math::pow(radius as f64, (d - 1) as f64);
    let hood = Hood::new(labels.size, radius);
    let near: Vec<bool> = hood
        .offsets
        .iter()
        .map(|o| (o.iter().map(|v| (v * v) as f64).sum::<f64>()).sqrt() < 2.0 * size)
        .collect();
    Ok(parallel::with_threads(n_threads, || {
        labels
            .data
            .par_iter()
            .with_min_len(CHUNK)
            .enumerate()
            .map(|(at, &l)| {
                let mut area = 0.0f64;
                if l > 0.1 {
                    hood.visit(at, true, |k, to| {
                        if near[k] {
                            area += f64::from(labels.data[to]) * square / reference;
                        }
                    });
                }
                area as f32
            })
            .collect()
    })?)
}

/// One label of [`overlaps`].
#[derive(Clone, Debug, PartialEq)]
pub struct Overlap {
    pub label: f32,
    /// The mean distance of each region's voxels from the other region, with the distances.
    pub distance: f64,
    pub dice: f64,
    /// The intersection over the union, over the first region and over the second.
    pub union: f64,
    pub of_first: f64,
    pub of_second: f64,
}

/// `DiceAndMinDistSum`: the labels both images have, in the order the second has them. With
/// `distances`, also the second region's distance at the voxels of the first one's surface
/// (the last label that reaches a voxel stands), and the regions' mean distances. ANTs counts in
/// single precision, up to 2²⁴ voxels ([`UpstreamDefects::Reproduce`], ANTS-206).
pub fn overlaps(
    first: VolumeRef<'_, f32>,
    second: &[f32],
    distances: bool,
    n_threads: usize,
    mode: UpstreamDefects,
) -> Result<(Vec<Overlap>, Option<Vec<f32>>), FilterError> {
    type Surface = Vec<(usize, f32)>;
    let present: std::collections::HashSet<u32> = labels_in_order(first.data)
        .iter()
        .map(|l| l.to_bits())
        .collect();
    let common: Vec<f32> = labels_in_order(second)
        .into_iter()
        .filter(|l| present.contains(&l.to_bits()))
        .collect();
    let hood = Hood::new(first.size, 1);
    // (`dist < 2`: in four dimensions the corners are too far.)
    let near: Vec<bool> = hood
        .offsets
        .iter()
        .map(|o| o.iter().map(|v| v * v).sum::<i64>() < 4)
        .collect();
    let one = |label: f32| -> Result<(Overlap, Option<Surface>), FilterError> {
        let map = |data: &[f32]| -> Result<(Vec<f32>, Vec<f32>), FilterError> {
            let mask: Vec<f32> = data
                .iter()
                .map(|&v| f32::from(u8::from(v == label)))
                .collect();
            let view = VolumeRef::new(&mask, first.size, first.spacing);
            let far = danielsson_distance_map(view, true, false)?;
            Ok((mask, far))
        };
        let maps = if distances {
            Some((map(first.data)?, map(second)?))
        } else {
            None
        };
        let (mut count1, mut count2, mut both, mut any) = (0u64, 0u64, 0u64, 0u64);
        let (mut dist1, mut dist2) = (0.0f32, 0.0f32);
        let mut surface = distances.then(Vec::new);
        for (at, (&a, &b)) in first.data.iter().zip(second).enumerate() {
            let (a, b) = (almost_equal_f32(a, label), almost_equal_f32(b, label));
            any += u64::from(a || b);
            both += u64::from(a && b);
            count1 += u64::from(a);
            count2 += u64::from(b);
            if let (Some(((mask, d1), (_, d2))), Some(surface)) = (&maps, &mut surface) {
                if b {
                    dist2 += d1[at];
                }
                if a {
                    dist1 += d2[at];
                }
                // LabelSurface: a voxel of the region with a neighbour outside it.
                if mask[at] >= 0.5 {
                    let mut edge = false;
                    hood.visit(at, true, |k, to| edge |= near[k] && mask[to] < 0.5);
                    if edge {
                        surface.push((at, d2[at]));
                    }
                }
            }
        }
        let f = |n: u64| {
            let n = n as f32;
            if mode.fix() {
                n
            } else {
                n.min(FLOAT_COUNT as f32)
            }
        };
        let (c1, c2, i, u) = (f(count1), f(count2), f(both), f(any));
        Ok((
            Overlap {
                label,
                distance: f64::from((dist2 + dist1) / (c2 + c1)),
                dice: f64::from(2.0 * i / (c2 + c1)),
                union: f64::from(i / u),
                of_first: f64::from(i / c1),
                of_second: f64::from(i / c2),
            },
            surface,
        ))
    };
    // Every label has its own two distance maps: few at a time, their memory is the image's.
    let results: Vec<_> = parallel::with_threads(n_threads.clamp(1, 4), || {
        common
            .par_iter()
            .map(|&l| one(l))
            .collect::<Result<Vec<_>, _>>()
    })??;
    let mut on_surface = distances.then(|| vec![0.0f32; first.data.len()]);
    let mut rows = Vec::with_capacity(results.len());
    for (row, surface) in results {
        if let (Some(out), Some(surface)) = (&mut on_surface, surface) {
            for (at, v) in surface {
                out[at] = v;
            }
        }
        rows.push(row);
    }
    Ok((rows, on_surface))
}

/// `RemoveLabelInterfaces`: 0 where a voxel above 0 touches (face, edge or corner) another label
/// above 0. ANTs changes the image while it walks it, so only the side of an interface it meets
/// first goes ([`UpstreamDefects::Reproduce`], ANTS-208). Returns the image and whether the two
/// differ.
pub fn remove_interfaces(
    labels: &[f32],
    size: &[usize],
    n_threads: usize,
    mode: UpstreamDefects,
) -> Result<(Vec<f32>, bool), FilterError> {
    let hood = Hood::new(size, 1);
    let touches = |data: &[f32], at: usize| {
        let p = data[at];
        let mut other = false;
        if p > 0.0 {
            hood.visit(at, true, |_, to| {
                other |= data[to] > 0.0 && !almost_equal_f32(data[to], p);
            });
        }
        other
    };
    let mut ants = labels.to_vec();
    for at in 0..ants.len() {
        if touches(&ants, at) {
            ants[at] = 0.0;
        }
    }
    let both: Vec<f32> = parallel::with_threads(n_threads, || {
        (0..labels.len())
            .into_par_iter()
            .with_min_len(CHUNK)
            .map(|at| if touches(labels, at) { 0.0 } else { labels[at] })
            .collect()
    })?;
    let differ = both != ants;
    Ok((if mode.fix() { both } else { ants }, differ))
}

/// What `EnumerateLabelInterfaces` computes.
#[derive(Clone, Debug)]
pub struct Interfaces {
    /// Each voxel at an interface: the number of its pair of labels, `larger·n + smaller` over the
    /// `n` labels (with 0).
    pub pairs: Vec<f32>,
    /// The share of each label's interface it has with each other one, an `n × n` image.
    pub shares: Vec<f32>,
    pub n: usize,
    /// The labels coloured with 1 to 6, neighbours that share more than the fraction differently.
    pub colors: Vec<f32>,
}

/// `EnumerateLabelInterfaces` of labels without a negative one.
pub fn enumerate_interfaces(labels: &[f32], size: &[usize], fraction: f32) -> Interfaces {
    let largest = labels.iter().fold(0u32, |m, &l| m.max(l as u32)) as usize;
    let n = largest + 1;
    let hood = Hood::new(size, 1);
    let mut shares = vec![0.0f32; n * n];
    let mut pairs = vec![0.0f32; labels.len()];
    for (at, &p) in labels.iter().enumerate() {
        if p <= 0.0 {
            continue;
        }
        let mut pair = None;
        hood.visit(at, true, |_, to| {
            let q = labels[to];
            if q > 0.0 && !almost_equal_f32(q, p) {
                let (a, b) = (p as usize, q as usize);
                shares[b * n + a] += 1.0;
                shares[a * n + b] += 1.0;
                pair = Some((b * n + a).min(a * n + b));
            }
        });
        if let Some(k) = pair {
            pairs[at] = k as f32;
        }
    }
    for j in 0..n {
        let total = (0..n).fold(0.0f32, |s, i| s + shares[i * n + j]);
        if total > 0.0 {
            for i in 0..n {
                shares[i * n + j] /= total;
            }
        }
    }
    let mut color = vec![0u32; n];
    for j in (1..n).rev() {
        let mut taken = [false; 7];
        for i in (1..n).rev().filter(|&i| i != j) {
            if shares[i * n + j] > fraction {
                taken[color[i] as usize] = true;
            }
        }
        color[j] = (1..6).find(|&c| !taken[c]).unwrap_or(6) as u32;
    }
    let colors = labels.iter().map(|&l| color[l as usize] as f32).collect();
    Interfaces {
        pairs,
        shares,
        n,
        colors,
    }
}

/// `ClusterThresholdVariate`: 0 in the voxels of `mask` above 0 whose cluster (voxels of `image`
/// other than 0 that touch by their faces) is smaller than `smallest`; if all clusters are, only
/// the largest stays. ANTs also removes the clusters of exactly that size
/// ([`UpstreamDefects::Reproduce`], ANTS-210).
pub fn cluster_threshold(
    image: &[f32],
    size: &[usize],
    (mask, mask_size): (&[f32], &[usize]),
    smallest: u32,
    n_threads: usize,
    mode: UpstreamDefects,
) -> Result<Vec<f32>, FilterError> {
    let foreground: Vec<bool> = image.iter().map(|&v| v != 0.0).collect();
    let cc = connected_components(&foreground, size, false, n_threads)?;
    let relabel = relabel_components(&cc.labels, cc.count, 1, n_threads)?;
    let largest = relabel.sizes.iter().copied().max().unwrap_or(0);
    let smallest = u64::from(smallest);
    let keeps = |cluster: u64| {
        if mode.fix() {
            cluster >= smallest.min(largest)
        } else if largest < smallest {
            // (`largest - 1`, which wraps without a cluster.)
            cluster > u64::from((largest as u32).wrapping_sub(1))
        } else {
            cluster > smallest
        }
    };
    let mut out = image.to_vec();
    if mode.reproduce() && !mask.first().is_some_and(|&m| m >= 0.0) {
        return Ok(out);
    }
    for (&m, at) in mask.iter().zip(offsets_at(size, mask_size)) {
        if m > 0.0
            && let Some(&l) = cc.labels.get(at)
        {
            let cluster = match relabel.map[l as usize] {
                0 => 0,
                k => relabel.sizes[k as usize - 1],
            };
            if !keeps(cluster) {
                out[at] = 0.0;
            }
        }
    }
    Ok(out)
}

/// `STAPLEImageFilter` for one `label` of the segmentations `inputs` (Warfield et al. 2004): the
/// probability of the label in each voxel, with the prior the label's mean share times
/// `confidence`.
///
/// A label nobody drew, or that everybody drew everywhere, makes 0/0 of a rater's sensitivity or
/// specificity, and NaN of the whole image, in ITK ([`UpstreamDefects::Reproduce`], ANTS-195);
/// it is 0, or 1, here.
pub fn staple(
    inputs: &[&[i32]],
    label: i32,
    confidence: f64,
    n_threads: usize,
    mode: UpstreamDefects,
) -> Result<Vec<f32>, FilterError> {
    let n = inputs.len();
    let voxels = inputs[0].len();
    Ok(parallel::with_threads(n_threads, || {
        let mut w: Vec<f32> = (0..voxels)
            .into_par_iter()
            .with_min_len(CHUNK)
            .map(|v| {
                let mut s = 0.0f32;
                for i in inputs {
                    if i[v] == label {
                        s = (f64::from(s) + 1.0) as f32;
                    }
                }
                (f64::from(s) / n as f64) as f32
            })
            .collect();
        let drawn = w.iter().any(|&v| v > 0.0);
        let everywhere = w.iter().all(|&v| v == 1.0);
        if mode.fix() && (!drawn || everywhere) {
            return w;
        }
        let mut total = 0.0f64;
        for &v in &w {
            total += f64::from(v);
        }
        let prior = total / voxels as f64 * confidence;
        let mut last: Option<Vec<(f64, f64)>> = None;
        loop {
            let rates: Vec<(f64, f64)> = inputs
                .par_iter()
                .map(|input| {
                    let (mut pn, mut pd, mut qn, mut qd) = (0.0f64, 0.0f64, 0.0f64, 0.0f64);
                    for (&d, &w) in input.iter().zip(&w) {
                        let w = f64::from(w);
                        if d == label {
                            pn += w;
                        } else {
                            qn += 1.0 - w;
                        }
                        pd += w;
                        qd += 1.0 - w;
                    }
                    (pn / pd, qn / qd)
                })
                .collect();
            w.par_iter_mut()
                .with_min_len(CHUNK)
                .enumerate()
                .for_each(|(v, w)| {
                    let (mut a, mut b) = (1.0f64, 1.0f64);
                    for (input, &(p, q)) in inputs.iter().zip(&rates) {
                        if input[v] == label {
                            a *= p;
                            b *= 1.0 - q;
                        } else {
                            a *= 1.0 - p;
                            b *= q;
                        }
                    }
                    *w = (prior * a / (prior * a + (1.0 - prior) * b)) as f32;
                });
            let still = |a: f64, b: f64| (a - b) * (a - b) > 1.0e-14;
            let done = last.as_ref().is_some_and(|l| {
                !l.iter()
                    .zip(&rates)
                    .any(|(l, r)| still(r.0, l.0) || still(r.1, l.1))
            });
            if done {
                return w;
            }
            last = Some(rates);
        }
    })?)
}

/// `CorrelationVoting`: in each voxel the label the segmentations agree on, or else the one with
/// the largest sum of the absolute correlations of their images with `target` in a cube of
/// `radius` around it.
///
/// ANTs' correlation leaves the product of the cube's first voxel out of its sum, and divides by 0
/// where an image is constant, so that its label wins ([`UpstreamDefects::Reproduce`], ANTS-209).
/// Here it is the correlation, in double precision; a constant image counts nothing, and where none
/// counts, the most frequent label stands.
///
/// Returns the labels and in how many voxels the two decide differently.
pub fn correlation_vote(
    target: &[f32],
    images: &[&[f32]],
    labels: &[&[i32]],
    size: &[usize],
    radius: usize,
    n_threads: usize,
    mode: UpstreamDefects,
) -> Result<(Vec<i32>, usize), FilterError> {
    let hood = Hood::new(size, radius);
    let largest = labels
        .iter()
        .flat_map(|l| l.iter().copied())
        .max()
        .unwrap_or(0)
        .max(0) as usize;
    let voted: Vec<(i32, bool)> = parallel::with_threads(n_threads, || {
        (0..target.len())
            .into_par_iter()
            .with_min_len(64)
            .map_init(
                || vec![0.0f32; largest + 1],
                |votes, at| {
                    let mut winner = (0.0f32, 0i32);
                    let vote = |votes: &mut [f32], l: i32, w: f32, best: &mut (f32, i32)| {
                        votes[l as usize] += w;
                        if votes[l as usize] > best.0 {
                            *best = (votes[l as usize], l);
                        }
                    };
                    for l in labels {
                        vote(votes, l[at], 1.0, &mut winner);
                    }
                    labels.iter().for_each(|l| votes[l[at] as usize] = 0.0);
                    if winner.0 as usize == labels.len() {
                        return (winner.1, false);
                    }
                    let mut decide = |weight: &dyn Fn(&[f32]) -> f32| {
                        let mut best = (0.0f32, 0i32);
                        for (image, l) in images.iter().zip(labels) {
                            vote(votes, l[at], weight(image), &mut best);
                        }
                        labels.iter().for_each(|l| votes[l[at] as usize] = 0.0);
                        best
                    };
                    let ants = decide(&|image| {
                        let mut pairs = Vec::new();
                        hood.visit(at, false, |_, to| pairs.push((target[to], image[to])));
                        ants_correlation(pairs.into_iter())
                    })
                    .1;
                    let mut own = decide(&|image| correlation(target, image, &hood, at) as f32);
                    if own.0 == 0.0 {
                        own = winner;
                    }
                    let differ = own.1 != ants;
                    (if mode.fix() { own.1 } else { ants }, differ)
                },
            )
            .collect()
    })?;
    let changed = voted.iter().filter(|v| v.1).count();
    Ok((voted.into_iter().map(|v| v.0).collect(), changed))
}

/// [`correlation_vote`] as ANTs does it with images of other sizes than the target's (ANTS-07): the
/// voxels voted on are the first image's, a neighbour counts when it is one of the target's, and
/// every image is read at the target's indices, 0 beyond its memory. `labels` are on the first
/// image's grid.
pub fn correlation_vote_apart(
    (target, target_size): (&[f32], &[usize]),
    images: &[(&[f32], &[usize])],
    labels: &[&[i32]],
    radius: usize,
    n_threads: usize,
) -> Result<Vec<i32>, FilterError> {
    let size = images[0].1;
    // The images as the target's voxels read them.
    let images: Vec<Vec<f32>> = images
        .iter()
        .map(|(data, own)| gathered(data, own, target_size).0)
        .collect();
    let largest = labels.iter().flat_map(|l| l.iter().copied()).max();
    let largest = largest.unwrap_or(0).max(0) as usize;
    let r = radius as i64;
    let strides = larmorx_image::strides(target_size);
    Ok(parallel::with_threads(n_threads, || {
        (0..labels[0].len())
            .into_par_iter()
            .with_min_len(16)
            .map(|at| {
                let elect = |weights: &[f32]| {
                    let mut votes = vec![0.0f32; largest + 1];
                    let mut best = (0.0f32, 0i32);
                    for (l, w) in labels.iter().zip(weights) {
                        let l = l[at];
                        votes[l as usize] += w;
                        if votes[l as usize] > best.0 {
                            best = (votes[l as usize], l);
                        }
                    }
                    best
                };
                let most = elect(&vec![1.0; labels.len()]);
                if most.0 as usize == labels.len() {
                    return most.1;
                }
                // The neighbours that are voxels of the target, the first axis fastest.
                let (mut rest, mut near) = (at, vec![0usize]);
                let mut lines = Vec::with_capacity(size.len());
                for (&n, &t) in size.iter().zip(target_size) {
                    let i = (rest % n) as i64;
                    rest /= n;
                    lines.push((i - r).max(0)..(i + r + 1).min(t as i64));
                }
                for (line, stride) in lines.into_iter().zip(&strides).rev() {
                    near = near
                        .iter()
                        .flat_map(|&o| line.clone().map(move |i| o + i as usize * stride))
                        .collect();
                }
                let weights: Vec<f32> = images
                    .iter()
                    .map(|image| ants_correlation(near.iter().map(|&o| (target[o], image[o]))))
                    .collect();
                elect(&weights).1
            })
            .collect()
    })?)
}

/// The absolute correlation of two images in the part of a voxel's cube inside the image; 0 where
/// one of them is constant.
fn correlation(a: &[f32], b: &[f32], hood: &Hood, at: usize) -> f64 {
    let (mut k, mut mean_a, mut mean_b) = (0.0f64, 0.0f64, 0.0f64);
    let (mut aa, mut bb, mut ab) = (0.0f64, 0.0f64, 0.0f64);
    hood.visit(at, false, |_, to| {
        let (x, y) = (f64::from(a[to]), f64::from(b[to]));
        k += 1.0;
        let (dx, dy) = (x - mean_a, y - mean_b);
        mean_a += dx / k;
        mean_b += dy / k;
        aa += dx * (x - mean_a);
        bb += dy * (y - mean_b);
        ab += dx * (y - mean_b);
    });
    if aa > 0.0 && bb > 0.0 {
        (ab / (aa.sqrt() * bb.sqrt())).abs()
    } else {
        0.0
    }
}

/// ANTs' own: in float, the means and variances updated voxel by voxel, the products summed from
/// the second voxel on.
fn ants_correlation(pairs: impl Iterator<Item = (f32, f32)>) -> f32 {
    let (mut k, mut product) = (0.0f32, 0.0f32);
    let (mut mean_a, mut var_a, mut mean_b, mut var_b) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
    for (x, y) in pairs {
        k += 1.0;
        if k == 1.0 {
            (mean_a, mean_b) = (x, y);
            continue;
        }
        let old = mean_a;
        mean_a += (x - mean_a) / k;
        var_a += (x - old) * (x - mean_a);
        let old = mean_b;
        mean_b += (y - mean_b) / k;
        var_b += (y - old) * (y - mean_b);
        product += x * y;
    }
    var_a /= k - 1.0;
    var_b /= k - 1.0;
    ((product - k * mean_a * mean_b) / ((k - 1.0) * var_a.sqrt() * var_b.sqrt())).abs()
}

/// The six orders of three labels as `Check3TissueLabeling` tries them.
const ORDERS: [[u32; 3]; 6] = [
    [1, 2, 3],
    [1, 3, 2],
    [2, 1, 3],
    [2, 3, 1],
    [3, 1, 2],
    [3, 2, 1],
];

/// `Check3TissueLabeling`: what each label 1, 2 and 3 of a segmentation should be called so that it
/// overlaps best (Dice's coefficient of all three) with the largest of the three `priors` in each
/// of its voxels. `None` when no order overlaps at all.
pub fn tissue_order(labels: &[u32], priors: [&[f64]; 3]) -> Option<[u32; 3]> {
    // How many voxels of each label have each prior as their largest.
    let mut table = [[0u64; 3]; 3];
    for (v, &l) in labels.iter().enumerate() {
        if l == 0 {
            continue;
        }
        let mut best = 0;
        for d in 1..3 {
            if priors[d][v] > priors[best][v] {
                best = d;
            }
        }
        table[l as usize - 1][best] += 1;
    }
    let total: u64 = table.iter().flatten().sum();
    let mut found = (0.0f64, None);
    for order in ORDERS {
        let shared: u64 = (0..3).map(|l| table[l][order[l] as usize - 1]).sum();
        // The union of each label: both regions' sizes less what they share.
        let union = 2 * total - shared;
        let overlap = if union == 0 {
            f64::MAX
        } else {
            shared as f64 / union as f64
        };
        let dice = 2.0 * overlap / (1.0 + overlap);
        if dice > found.0 {
            found = (dice, Some(order));
        }
    }
    found.1
}

/// `PureTissueN4WeightMask`: `Σᵢ Pᵢ·Πⱼ≠ᵢ (1 − Pⱼ)` in float.
pub fn pure_tissue(images: &[&[f32]], n_threads: usize) -> Result<Vec<f32>, FilterError> {
    Ok(parallel::with_threads(n_threads, || {
        (0..images[0].len())
            .into_par_iter()
            .with_min_len(CHUNK)
            .map(|v| {
                let mut probability = 0.0f32;
                for (i, image) in images.iter().enumerate() {
                    let mut others = 1.0f32;
                    for (j, other) in images.iter().enumerate() {
                        if i != j {
                            others *= 1.0 - other[v];
                        }
                    }
                    probability += others * image[v];
                }
                probability
            })
            .collect()
    })?)
}

#[cfg(test)]
mod tests {
    use super::super::grids::default_geometry;
    use super::*;
    use UpstreamDefects::{Fix, Reproduce};

    /// 6 × 4: a frame of 0 around label 1 (left) and label 2 (right), two voxels wide each.
    #[rustfmt::skip]
    const PAIR: [f32; 24] = [
        0.0, 0.0, 0.0, 0.0, 0.0, 0.0,
        0.0, 1.0, 1.0, 2.0, 2.0, 0.0,
        0.0, 1.0, 1.0, 2.0, 2.0, 0.0,
        0.0, 0.0, 0.0, 0.0, 0.0, 0.0,
    ];
    const SIZE: [usize; 2] = [6, 4];

    #[test]
    fn the_statistics_of_labels() {
        let g = default_geometry(&SIZE);
        let values: Vec<f32> = (0..24).map(|v| v as f32).collect();
        let [rows, ants] = label_stats(&PAIR, Some(&values), &g);
        assert_eq!(rows.len(), 2);
        assert_eq!(
            (rows[0].label, rows[0].mass, rows[0].count),
            (1.0, 42.0, 4.0)
        );
        assert_eq!(rows[1].center, [3.5, 1.5]);
        assert_eq!(rows, ants);
        let roi = roi_statistics(&PAIR, &values, &g, &g, 5, Fix).unwrap();
        assert_eq!((roi.len(), roi[0].size, roi[0].mass), (2, 4.0, 42.0));
        assert_eq!(roi[1].center, [3.5, 1.5]);
    }

    #[test]
    fn thickness_counts_each_border_for_its_own_label() {
        let view = VolumeRef::new(&PAIR, &SIZE, &[2.0, 2.0]);
        // Every voxel of both labels touches the background: 2 · 4/4 · 2 mm.
        let (t, _) = thickness(view, 1, Fix).unwrap();
        assert!(
            [7, 8, 9, 10].iter().all(|&v| (t[v] - 4.0).abs() < 1e-6),
            "{t:?}"
        );
        assert_eq!(t[0], 0.0);
        let area = surface_area(view, 1, 2).unwrap();
        assert_eq!((area[7], area[0]), (4.0 * 4.0, 0.0));
    }

    #[test]
    fn a_mask_whose_first_voxel_is_negative_removes_nothing_in_ants() {
        let image = [0.0f32, 1.0, 0.0, 1.0, 1.0, 1.0];
        let mask = [-1.0f32, 1.0, 1.0, 1.0, 1.0, 1.0];
        let run = |mode| cluster_threshold(&image, &[6, 1], (&mask, &[6, 1]), 2, 1, mode).unwrap();
        assert_eq!(run(Reproduce), image);
        assert_eq!(run(Fix), [0.0, 0.0, 0.0, 1.0, 1.0, 1.0]);
    }

    #[test]
    fn votes_with_a_target_of_another_size() {
        // The labels disagree everywhere; only the target's two voxels have a neighbour to compare.
        let target = [1.0f32, 5.0, 2.0];
        let images = [[1.0f32, 5.0, 2.0, 0.0], [3.0, 3.0, 4.0, 0.0]];
        let images: Vec<(&[f32], &[usize])> =
            images.iter().map(|i| (&i[..], &[4usize][..])).collect();
        let labels: [&[i32]; 2] = [&[1; 4], &[2; 4]];
        let voted = correlation_vote_apart((&target, &[3]), &images, &labels, 1, 1).unwrap();
        assert_eq!(voted.len(), 4);
        // Behind the target's end only one neighbour is left: no correlation, no vote.
        assert_eq!(voted[3], 0);
    }

    #[test]
    fn overlaps_and_distances() {
        let mut other = PAIR;
        other[8] = 0.0;
        let view = VolumeRef::new(&PAIR, &SIZE, &[1.0, 1.0]);
        let (rows, map) = overlaps(view, &other, true, 2, Fix).unwrap();
        assert_eq!(
            (rows[0].label, rows[0].dice),
            (1.0, f64::from(6.0f32 / 7.0))
        );
        assert_eq!((rows[1].dice, rows[1].distance), (1.0, 0.0));
        assert_eq!(rows[0].distance, f64::from(1.0f32 / 7.0));
        assert_eq!(map.unwrap()[8], 1.0);
        assert!(
            overlaps(view, &[0.0; 24], false, 1, Fix)
                .unwrap()
                .0
                .is_empty()
        );
    }

    #[test]
    fn interfaces_between_labels() {
        let (fix, differ) = remove_interfaces(&PAIR, &SIZE, 2, Fix).unwrap();
        assert!(differ);
        assert_eq!(fix[6..12], [0.0, 1.0, 0.0, 0.0, 2.0, 0.0]);
        let (ants, _) = remove_interfaces(&PAIR, &SIZE, 1, Reproduce).unwrap();
        // The last voxel ANTs meets has nothing left to touch.
        assert_eq!(ants[12..18], [0.0, 1.0, 0.0, 2.0, 2.0, 0.0]);
        assert_eq!(fix[12..18], fix[6..12]);
        let e = enumerate_interfaces(&PAIR, &SIZE, 0.1);
        assert_eq!((e.n, e.pairs[8], e.pairs[7]), (3, 5.0, 0.0));
        assert_eq!((e.shares[3 + 2], e.shares[2 * 3 + 1]), (1.0, 1.0));
        assert_eq!((e.colors[7], e.colors[10], e.colors[0]), (2.0, 1.0, 0.0));
    }

    #[test]
    fn clusters_of_the_smallest_size() {
        // Clusters of 3 and 1.
        let image = [1.0, 1.0, 1.0, 0.0, 5.0, 0.0];
        let all = [1.0f32; 6];
        let run = |smallest, mode| {
            cluster_threshold(&image, &[6, 1], (&all, &[6, 1]), smallest, 1, mode).unwrap()
        };
        assert_eq!(run(3, Fix), [1.0, 1.0, 1.0, 0.0, 0.0, 0.0]);
        assert_eq!(run(3, Reproduce), [0.0; 6]);
        // More than any cluster has: the largest stays in both.
        assert_eq!(run(9, Fix), run(9, Reproduce));
        assert_eq!(run(9, Fix), run(3, Fix));
    }

    #[test]
    fn several_segmentations() {
        let (a, b, c) = ([1, 1, 0, 0, 3], [1, 0, 0, 0, 3], [1, 1, 0, 1, 3]);
        let inputs: [&[i32]; 3] = [&a, &b, &c];
        let w = staple(&inputs, 1, 0.5, 2, Fix).unwrap();
        assert_eq!(w, staple(&inputs, 1, 0.5, 1, Reproduce).unwrap());
        assert!(
            w[0] > 0.99 && w[1] > 0.9 && w[2] < 0.01 && w[3] < 0.5,
            "{w:?}"
        );
        assert_eq!(staple(&inputs, 2, 0.5, 1, Fix).unwrap(), [0.0; 5]);
        assert!(staple(&inputs, 2, 0.5, 1, Reproduce).unwrap()[0].is_nan());
    }

    #[test]
    fn the_most_correlated_image_decides() {
        // The first image is the target itself, the second one noise.
        let target: Vec<f32> = (0..25).map(|v| ((v * 7) % 25) as f32).collect();
        let noise: Vec<f32> = (0..25).map(|v| ((v * v * 3) % 11) as f32).collect();
        let (one, two) = (vec![1i32; 25], vec![2i32; 25]);
        let run = |mode| {
            correlation_vote(
                &target,
                &[&target, &noise],
                &[&one, &two],
                &[5, 5],
                1,
                2,
                mode,
            )
            .unwrap()
        };
        assert_eq!(run(Fix).0, one);
        // Constant images say nothing: the first most frequent label.
        let flat = vec![3.0f32; 25];
        let (v, _) =
            correlation_vote(&target, &[&flat, &flat], &[&one, &two], &[5, 5], 1, 1, Fix).unwrap();
        assert_eq!(v, one);
        // One constant image: the other one's label; ANTs divides by 0 and takes the constant's.
        let run = |mode| {
            let images: [&[f32]; 2] = [&target, &flat];
            correlation_vote(&target, &images, &[&one, &two], &[5, 5], 1, 1, mode)
                .unwrap()
                .0
        };
        assert_eq!((run(Fix)[12], run(Reproduce)[12]), (1, 2));
    }

    #[test]
    fn the_names_of_three_tissues() {
        let regions = [1usize, 1, 2, 2, 3, 3, 3];
        let prior = |k| -> Vec<f64> {
            regions
                .iter()
                .map(|&r| if r == k { 0.8 } else { 0.1 })
                .collect()
        };
        let priors = [prior(1), prior(2), prior(3)];
        let priors = [0, 1, 2].map(|k| priors[k].as_slice());
        // Region k is called names[k − 1]; the order names it back.
        for names in ORDERS {
            let labels: Vec<u32> = regions.iter().map(|&r| names[r - 1]).collect();
            let order = tissue_order(&labels, priors).unwrap();
            assert!((0..3).all(|k| order[names[k] as usize - 1] as usize == k + 1));
        }
        assert_eq!(tissue_order(&[0; 7], priors), Some([1, 2, 3]));
        assert_eq!(
            pure_tissue(&[&[1.0, 0.5, 0.0], &[0.0, 0.5, 0.0]], 1).unwrap(),
            [1.0, 0.5, 0.0]
        );
    }
}
