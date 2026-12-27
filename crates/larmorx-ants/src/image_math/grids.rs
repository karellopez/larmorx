// SPDX-License-Identifier: Apache-2.0
//! ImageMath's operations on image grids and headers (`ImageMath_Templates.hxx`, ANTs v2.6.5),
//! with the ITK 5.4.5 filters behind them: a slice of an image ([`extract`],
//! `ExtractImageFilter`), projections ([`project`], `SumProjectionImageFilter` and its
//! siblings), stacks ([`stack`] and [`tile_along_last`], `TileImageFilter`), a mosaic
//! ([`tile`]), three orthogonal slices ([`tri_planar`]), replication along a new axis
//! ([`replicate`]), a cyclic shift ([`cyclic_shift`], `CyclicShiftImageFilter`), an image
//! centred on another's grid ([`center_on`]) and the coordinates of the voxels
//! ([`coordinates`]).

use larmorx_core::defects::{self, Notice, Notices, UpstreamDefects};
use larmorx_core::parallel;
use larmorx_image::intensity::{rescale_intensity, rescale_intensity_u8};
use larmorx_image::{FilterError, ItkGrid, strides};
use larmorx_io::nifti::itk::{GeometrySource, ItkGeometry};
use rayon::prelude::*;

use crate::image::{AntsImage, vnl_determinant};

const CHUNK: usize = 1 << 16;

fn invalid(message: impl Into<String>) -> FilterError {
    FilterError::Invalid(message.into())
}

/// The geometry of a new ITK image of `size`: spacing 1, origin 0, the identity direction.
pub fn default_geometry(size: &[usize]) -> ItkGeometry {
    let d = size.len();
    ItkGeometry {
        ndim: d,
        size: size.to_vec(),
        spacing: vec![1.0; d],
        origin: vec![0.0; d],
        direction: (0..d)
            .map(|i| (0..d).map(|j| f64::from(u8::from(i == j))).collect())
            .collect(),
        source: GeometrySource::Default,
        flipped: vec![false; d],
    }
}

/// The grid of `g` for index ↔ point conversions.
pub fn grid(g: &ItkGeometry) -> ItkGrid {
    ItkGrid::new(&g.size, &g.spacing, &g.origin, &g.direction)
}

/// The geometry of an image without its last axis, as `ExtractImageFilter` makes it with
/// `SetDirectionCollapseToSubmatrix`: the remaining axes' spacing, origin and block of the
/// direction; ITK refuses a block whose determinant is 0.
pub fn without_last_axis(g: &ItkGeometry) -> Result<ItkGeometry, FilterError> {
    let d = g.ndim - 1;
    let out = ItkGeometry {
        ndim: d,
        size: g.size[..d].to_vec(),
        spacing: g.spacing[..d].to_vec(),
        origin: g.origin[..d].to_vec(),
        direction: g.direction[..d].iter().map(|r| r[..d].to_vec()).collect(),
        source: g.source,
        flipped: g.flipped[..d].to_vec(),
    };
    if vnl_determinant(&out.direction) == 0.0 {
        return Err(invalid(
            "Invalid submatrix extracted for collapsed direction.",
        ));
    }
    Ok(out.stored_in_new_image())
}

/// Volume `k` along the last axis (`ExtractSlice`, the time-series operations).
pub fn extract(image: &AntsImage<f32>, k: usize) -> Result<AntsImage<f32>, FilterError> {
    let geometry = without_last_axis(&image.geometry)?;
    let n: usize = geometry.size.iter().product();
    Ok(AntsImage {
        data: image.data[k * n..(k + 1) * n].to_vec(),
        geometry,
        meta: Default::default(),
    })
}

/// The axis-aligned direction nearest to `direction`: the signed permutation matrix whose
/// elements' products with it sum highest (of equal ones, the first in lexical order).
pub fn nearest_axes(direction: &[Vec<f64>]) -> Vec<Vec<f64>> {
    let d = direction.len();
    let mut best: (f64, Vec<usize>) = (f64::NEG_INFINITY, Vec::new());
    let mut rows: Vec<usize> = Vec::with_capacity(d);
    // Every assignment of a row to each column, in lexical order.
    fn search(m: &[Vec<f64>], rows: &mut Vec<usize>, sum: f64, best: &mut (f64, Vec<usize>)) {
        let d = m.len();
        let j = rows.len();
        if j == d {
            if sum > best.0 {
                *best = (sum, rows.clone());
            }
            return;
        }
        for i in 0..d {
            if !rows.contains(&i) {
                rows.push(i);
                search(m, rows, sum + m[i][j].abs(), best);
                rows.pop();
            }
        }
    }
    search(direction, &mut rows, 0.0, &mut best);
    let mut out = vec![vec![0.0; d]; d];
    for (j, &i) in best.1.iter().enumerate() {
        out[i][j] = if direction[i][j] < 0.0 { -1.0 } else { 1.0 };
    }
    out
}

/// What [`project`] keeps of the values along an axis.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Projection {
    /// Their sum, in float in the axis' order.
    Sum,
    Maximum,
    Minimum,
}

/// `Project`: `image` with `axis` reduced to one voxel by `which`, whose spacing is the whole
/// axis' length. The origin moves to the middle of the projected range; ITK moves it by
/// `(axis − 1) · spacing / 2` along that coordinate, with `axis − 1` an unsigned 32-bit number
/// (ITK-118, [`UpstreamDefects::Reproduce`]).
pub fn project(
    image: &AntsImage<f32>,
    axis: usize,
    which: Projection,
    n_threads: usize,
    mode: UpstreamDefects,
) -> Result<(AntsImage<f32>, Vec<Notice>), FilterError> {
    let g = &image.geometry;
    let d = g.ndim;
    if axis >= d {
        return Err(invalid(format!(
            "Invalid ProjectionDimension. ProjectionDimension is {axis} but input ImageDimension is {d}"
        )));
    }
    let n = g.size[axis];
    let mut geometry = g.clone();
    geometry.size[axis] = 1;
    geometry.spacing[axis] = g.spacing[axis] * n as f64;
    let mut ants = g.origin.clone();
    ants[axis] = g.origin[axis] + f64::from((axis as u32).wrapping_sub(1)) * g.spacing[axis] / 2.0;
    let half = (n as f64 - 1.0) * g.spacing[axis] / 2.0;
    let own: Vec<f64> = (0..d)
        .map(|i| g.origin[i] + g.direction[i][axis] * half)
        .collect();
    let mut notices = Notices::new(mode);
    // Compared as NIfTI's header holds them.
    if ants.iter().zip(&own).any(|(a, b)| *a as f32 != *b as f32) {
        notices.add(
            &defects::ITK_118,
            if mode.fix() {
                format!("the origin is {own:?}, the middle of the projected axis; ITK gives {ants:?}")
            } else {
                format!("the origin is {ants:?}, as ITK gives it (the middle of the projected axis is {own:?})")
            },
        );
    }
    geometry.origin = if mode.fix() { own } else { ants };
    let step: usize = g.size[..axis].iter().product();
    let slab = step * n;
    let mut data = vec![0.0f32; image.data.len() / n.max(1)];
    parallel::with_threads(n_threads, || {
        data.par_chunks_mut(step)
            .zip(image.data.par_chunks(slab))
            .for_each(|(out, block)| {
                out.fill(match which {
                    Projection::Sum => 0.0,
                    Projection::Maximum => -f32::MAX,
                    Projection::Minimum => f32::MAX,
                });
                for plane in block.chunks_exact(step) {
                    for (o, &v) in out.iter_mut().zip(plane) {
                        match which {
                            Projection::Sum => *o += v,
                            Projection::Maximum if *o < v => *o = v,
                            Projection::Minimum if v < *o => *o = v,
                            _ => {}
                        }
                    }
                }
            });
    })?;
    let out = AntsImage {
        data,
        geometry: geometry.stored_in_new_image(),
        meta: Default::default(),
    };
    Ok((out, notices.into_vec()))
}

/// Why `stack` refuses an image: what differs from the first image by more than `1e-4`
/// (compared in float), or its size on another axis than the last.
pub fn stack_mismatch(first: &ItkGeometry, other: &ItkGeometry) -> Option<&'static str> {
    const EPS: f32 = 1e-4;
    let far = |a: f64, b: f64| (a - b).abs() as f32 > EPS;
    let d = first.ndim;
    for i in 0..d {
        if far(other.spacing[i], first.spacing[i]) {
            return Some("Inconsistent image spacing not allowed");
        }
        for j in 0..d {
            if far(other.direction[i][j], first.direction[i][j]) {
                return Some("Inconsistent image direction not allowed");
            }
        }
        if i < d - 1 {
            if far(other.origin[i], first.origin[i]) {
                return Some("Inconsistent image origins not allowed");
            }
            if other.size[i] != first.size[i] {
                return Some("Size variation in stacking dimension only");
            }
        }
    }
    None
}

/// `stack`, one image after the other: `next`'s voxels after those of `stack` along the last
/// axis (`stack` starts as the first image; the others match it: [`stack_mismatch`]).
pub fn stack_on(stack: &mut AntsImage<f32>, next: &AntsImage<f32>) {
    let last = stack.geometry.ndim - 1;
    stack.geometry.size[last] += next.size()[last];
    stack.data.reserve_exact(next.data.len());
    stack.data.extend_from_slice(&next.data);
}

/// `stack2` (`TileImageFilter` with one tile per axis and the images along the last): each
/// image at the start of the other axes, which are as long as the longest; 0 where an image
/// has no voxel; the first image's spacing and origin. ITK leaves the identity direction
/// (ITK-119, [`UpstreamDefects::Reproduce`]); the first image's is kept otherwise.
pub fn tile_along_last(
    images: &[AntsImage<f32>],
    mode: UpstreamDefects,
) -> (AntsImage<f32>, Vec<Notice>) {
    let g = &images[0].geometry;
    let last = g.ndim - 1;
    let mut geometry = g.clone();
    for k in 0..last {
        geometry.size[k] = images.iter().map(|i| i.size()[k]).max().unwrap_or(1);
    }
    geometry.size[last] = images.iter().map(|i| i.size()[last]).sum();
    let identity = default_geometry(&geometry.size).direction;
    let mut notices = Notices::new(mode);
    if g.direction != identity {
        notices.add(
            &defects::ITK_119,
            if mode.fix() {
                "the output keeps the first image's direction; ITK writes the identity"
            } else {
                "the output has the identity direction, as in ITK, not the first image's"
            },
        );
        if mode.reproduce() {
            geometry.direction = identity;
        }
    }
    let out_strides = strides(&geometry.size);
    let mut data = vec![0.0f32; geometry.size.iter().product()];
    let mut start = 0;
    for image in images {
        paste(&mut data, &out_strides, start * out_strides[last], image);
        start += image.size()[last];
    }
    let out = AntsImage {
        data,
        geometry: geometry.stored_in_new_image(),
        meta: Default::default(),
    };
    (out, notices.into_vec())
}

/// Copies `image` into `data` (of strides `out`) with its first voxel at `offset`, row by row.
fn paste(data: &mut [f32], out: &[usize], offset: usize, image: &AntsImage<f32>) {
    let size = image.size();
    let nx = size[0];
    if nx == 0 {
        return;
    }
    for (row, values) in image.data.chunks_exact(nx).enumerate() {
        let (mut rest, mut at) = (row, offset);
        for (&n, &step) in size.iter().zip(out).skip(1) {
            at += (rest % n) * step;
            rest /= n;
        }
        data[at..at + nx].copy_from_slice(values);
    }
}

/// `TileImages`: 2D images in a mosaic of `columns` columns, in rows from the first, each tile
/// as large as the largest image, on the spacing, origin and direction of `geometry` (the
/// image that set the largest size last). ANTs places the tiles by the size of the last image
/// (ANTS-178, [`UpstreamDefects::Reproduce`]).
pub fn tile(
    images: &[AntsImage<f32>],
    columns: usize,
    geometry: &ItkGeometry,
    mode: UpstreamDefects,
) -> (AntsImage<f32>, Vec<Notice>) {
    let largest: [usize; 2] =
        std::array::from_fn(|k| images.iter().map(|i| i.size()[k]).max().unwrap_or(0));
    let last: [usize; 2] = std::array::from_fn(|k| images[images.len() - 1].size()[k]);
    // `(unsigned int)(float(n) / float(nx) + 0.5f)`, one more when that is too few.
    let mut rows = (images.len() as f32 / columns as f32 + 0.5) as usize;
    if columns * rows < images.len() {
        rows += 1;
    }
    let mut notices = Notices::new(mode);
    let moved = |k: usize| {
        (k % columns) * largest[0] != (k % columns) * last[0]
            || (k / columns) * largest[1] != (k / columns) * last[1]
    };
    if (0..images.len()).any(moved) {
        notices.add(
            &defects::ANTS_178,
            if mode.fix() {
                format!("the tiles are {largest:?} voxels apart; ANTs places them {last:?} apart, the last image's size")
            } else {
                format!("the tiles are {last:?} voxels apart, the last image's size, as in ANTs")
            },
        );
    }
    let step = if mode.fix() { largest } else { last };
    let mut g = geometry.clone();
    g.size = vec![largest[0] * columns, largest[1] * rows];
    let out = strides(&g.size);
    let mut data = vec![0.0f32; g.size.iter().product()];
    for (k, image) in images.iter().enumerate() {
        let at = step[0] * (k % columns) + step[1] * (k / columns) * out[1];
        paste(&mut data, &out, at, image);
    }
    let image = AntsImage {
        data,
        geometry: g.stored_in_new_image(),
        meta: Default::default(),
    };
    (image, notices.into_vec())
}

/// The options of [`tri_planar`]: the share of the 256 grey levels cut at each end, and the
/// slices (`None`: the middle).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TriPlanarOptions {
    pub clamp: [f32; 2],
    pub slices: [Option<u32>; 3],
}

/// `TriPlanarView`: the slices x, y and z of a volume side by side as an 8-bit image, the
/// grey levels between the two clamps stretched to 0 to 255, on a background of the lower
/// clamp; in 4D the last volume's.
pub fn tri_planar(
    image: &AntsImage<f32>,
    options: &TriPlanarOptions,
    n_threads: usize,
) -> Result<AntsImage<u8>, FilterError> {
    let size = image.size();
    let [nx, ny, nz] = [size[0], size[1], size[2]];
    let slices: [usize; 3] =
        std::array::from_fn(|k| options.slices[k].map_or(size[k] / 2, |s| s as usize));
    // `(unsigned int)` of a float: x86-64's 64-bit truncation, its low 32 bits.
    let level = |v: f32| crate::image::x86_to_i64(f64::from(v)) as u32;
    let low = level(options.clamp[0] * 256.0);
    let high = level(256.0 - options.clamp[1] * 256.0);
    let scaled = rescale_intensity(&image.data, 0.0, 255.0, n_threads)?;
    let clamped = |x: usize, y: usize, z: usize| {
        // The last volume of a series is the one that stays.
        let volume = scaled.len() / (nx * ny * nz) - 1;
        let v = scaled[x + nx * (y + ny * (z + nz * volume))];
        if f64::from(v) < f64::from(low) {
            low as f32
        } else if f64::from(v) > f64::from(high) {
            high as f32
        } else {
            v
        }
    };
    let width = ny + nx + nx;
    let height = nz.max(ny);
    let mut out = vec![low as f32; width * height];
    let mut set = |x: usize, y: usize, v: f32| out[x + width * (height - y - 1)] = v;
    if slices[0] < nx {
        for z in 0..nz {
            for y in 0..ny {
                set(y, z, clamped(slices[0], y, z));
            }
        }
    }
    if slices[1] < ny {
        for z in 0..nz {
            for x in 0..nx {
                set(x + ny, z, clamped(x, slices[1], z));
            }
        }
    }
    if slices[2] < nz {
        for y in 0..ny {
            for x in 0..nx {
                set(x + ny + nx, y, clamped(x, y, slices[2]));
            }
        }
    }
    Ok(AntsImage {
        data: rescale_intensity_u8(&out, 0, 255, n_threads)?,
        geometry: default_geometry(&[width, height]),
        meta: Default::default(),
    })
}

/// `ReplicateImage`: `count` copies of `image` along a new last axis with `spacing` and
/// `origin`.
pub fn replicate(
    image: &AntsImage<f32>,
    count: usize,
    spacing: f64,
    origin: f64,
) -> AntsImage<f32> {
    AntsImage {
        data: image.data.repeat(count),
        geometry: image
            .geometry
            .clone()
            .with_axis(count, spacing, origin)
            .stored_in_new_image(),
        meta: Default::default(),
    }
}

/// `ShiftImageSlicesInTime` (`CyclicShiftImageFilter`): the voxels moved by `shift` along
/// `axis`, those that leave coming back at the other end.
pub fn cyclic_shift(
    image: &AntsImage<f32>,
    axis: usize,
    shift: i64,
    n_threads: usize,
) -> Result<AntsImage<f32>, FilterError> {
    let size = image.size();
    let step: usize = size[..axis].iter().product();
    let n = size[axis];
    let slab = step * n;
    let mut data = vec![0.0f32; image.data.len()];
    parallel::with_threads(n_threads, || {
        data.par_chunks_mut(slab)
            .zip(image.data.par_chunks(slab))
            .for_each(|(out, block)| {
                for (i, plane) in out.chunks_exact_mut(step).enumerate() {
                    let from = (i as i64 - shift).rem_euclid(n as i64) as usize;
                    plane.copy_from_slice(&block[from * step..(from + 1) * step]);
                }
            });
    })?;
    Ok(image.derived(data))
}

/// `CoordinateComponentImages`: for each axis of space, the physical coordinate (LPS) of every
/// voxel.
pub fn coordinates(
    image: &AntsImage<f32>,
    n_threads: usize,
) -> Result<Vec<AntsImage<f32>>, FilterError> {
    let g = &image.geometry;
    let d = g.ndim;
    let m = grid(g).index_to_point_matrix();
    let nx = g.size[0];
    (0..d)
        .map(|axis| {
            let row = &m[axis * d..(axis + 1) * d];
            let mut data = vec![0.0f32; image.data.len()];
            parallel::with_threads(n_threads, || {
                data.par_chunks_mut(nx.max(1))
                    .with_min_len(CHUNK / nx.max(1) + 1)
                    .enumerate()
                    .for_each(|(line, out)| {
                        for (x, o) in out.iter_mut().enumerate() {
                            // `TransformIndexToPhysicalPoint`: from the origin, axis by axis.
                            let mut p = g.origin[axis];
                            p += row[0] * x as f64;
                            let mut rest = line;
                            for (&r, &n) in row.iter().zip(&g.size).skip(1) {
                                p += r * (rest % n) as f64;
                                rest /= n;
                            }
                            *o = p as f32;
                        }
                    });
            })?;
            Ok(image.derived(data))
        })
        .collect()
}

/// `CenterImage2inImage1`: the voxels of `image` moved so that its centre of mass falls on the
/// middle voxel of `target`'s grid, each written to the voxel it falls in (a later one over an
/// earlier one), 0 elsewhere; the values of the output.
pub fn center_on(target: &ItkGeometry, image: &AntsImage<f32>) -> Result<Vec<f32>, FilterError> {
    let d = target.ndim;
    let (to, from) = (grid(target), grid(&image.geometry));
    let size = image.size();
    let mut index = vec![0i64; d];
    let advance = |index: &mut [i64]| {
        for (k, &n) in index.iter_mut().zip(size) {
            *k += 1;
            if *k < n as i64 {
                break;
            }
            *k = 0;
        }
    };
    let (mut mass, mut weight) = (vec![0.0f64; d], 0.0f64);
    for &v in &image.data {
        let p = from.index_to_point(&index);
        for (m, p) in mass.iter_mut().zip(&p) {
            *m += p * f64::from(v);
        }
        weight += f64::from(v);
        advance(&mut index);
    }
    let middle: Vec<i64> = target.size.iter().map(|&n| (n / 2) as i64).collect();
    let centre = to.index_to_point(&middle);
    let shift: Vec<f64> = centre
        .iter()
        .zip(&mass)
        .map(|(c, m)| c - m / weight)
        .collect();
    let out_strides = strides(&target.size);
    let mut out = vec![0.0f32; target.size.iter().product()];
    index.fill(0);
    for &v in &image.data {
        let mut p = from.index_to_point(&index);
        for (p, s) in p.iter_mut().zip(&shift) {
            *p += s;
        }
        let at = to.point_to_index(&p)?;
        if at
            .iter()
            .zip(&target.size)
            .all(|(&i, &n)| i >= 0 && i < n as i64)
        {
            let o: usize = at
                .iter()
                .zip(&out_strides)
                .map(|(&i, &s)| i as usize * s)
                .sum();
            out[o] = v;
        }
        advance(&mut index);
    }
    Ok(out)
}

/// Where `GetPixel(index)` reads in the buffer of an image of size `own`, for every voxel index of an
/// image of size `first` in memory order: on another voxel where the image is shorter than the first
/// along an axis but the last, and beyond the buffer where it is shorter altogether (ANTS-07).
pub fn offsets_at(own: &[usize], first: &[usize]) -> impl Iterator<Item = usize> {
    let n: usize = first.iter().product();
    (0..n).map(move |linear| {
        let (mut rest, mut offset, mut stride) = (linear, 0, 1);
        for (&extent, &own) in first.iter().zip(own) {
            offset += (rest % extent) * stride;
            rest /= extent;
            stride *= own;
        }
        offset
    })
}

/// The values [`offsets_at`] reads, `T::default()` beyond the buffer (memory in ANTs), and how many
/// lie there.
pub fn gathered<T: Copy + Default>(data: &[T], own: &[usize], first: &[usize]) -> (Vec<T>, usize) {
    let mut beyond = 0;
    let read = |at| {
        data.get(at).copied().unwrap_or_else(|| {
            beyond += 1;
            T::default()
        })
    };
    (offsets_at(own, first).map(read).collect(), beyond)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn image(size: &[usize], data: Vec<f32>) -> AntsImage<f32> {
        AntsImage {
            data,
            geometry: default_geometry(size),
            meta: Default::default(),
        }
    }

    #[test]
    fn projections() {
        let i = image(&[2, 3], vec![1.0, 2.0, 3.0, 4.0, 5.0, 6.0]);
        let fix = UpstreamDefects::Fix;
        let p = |axis, w, mode| project(&i, axis, w, 2, mode).unwrap();
        assert_eq!(p(0, Projection::Sum, fix).0.data, [3.0, 7.0, 11.0]);
        assert_eq!(p(1, Projection::Sum, fix).0.data, [9.0, 12.0]);
        assert_eq!(p(1, Projection::Maximum, fix).0.data, [5.0, 6.0]);
        assert_eq!(p(1, Projection::Minimum, fix).0.data, [1.0, 2.0]);
        let (own, notices) = p(1, Projection::Sum, fix);
        assert_eq!((own.geometry.origin, notices.len()), (vec![0.0, 1.0], 1));
        assert_eq!(own.geometry.spacing, [1.0, 3.0]);
        // ITK's: (0 − 1) as an unsigned integer, half a voxel each.
        let (ants, _) = p(0, Projection::Sum, UpstreamDefects::Reproduce);
        assert_eq!(ants.geometry.origin, [f64::from(u32::MAX) / 2.0, 0.0]);
        assert!(project(&i, 2, Projection::Sum, 1, fix).is_err());
    }

    #[test]
    fn axes_nearest_to_a_direction() {
        let turned = |a: f64| {
            let (s, c) = (a.to_radians().sin(), a.to_radians().cos());
            vec![vec![c, -s, 0.0], vec![s, c, 0.0], vec![0.0, 0.0, 1.0]]
        };
        let identity = default_geometry(&[1, 1, 1]).direction;
        assert_eq!(nearest_axes(&turned(40.0)), identity);
        let quarter = vec![
            vec![0.0, -1.0, 0.0],
            vec![1.0, 0.0, 0.0],
            vec![0.0, 0.0, 1.0],
        ];
        assert_eq!(nearest_axes(&turned(50.0)), quarter);
    }

    #[test]
    fn shifts_wrap_around() {
        let i = image(&[2, 3], vec![1.0, 2.0, 3.0, 4.0, 5.0, 6.0]);
        let s = |axis, by| cyclic_shift(&i, axis, by, 1).unwrap().data;
        assert_eq!(s(1, 1), [5.0, 6.0, 1.0, 2.0, 3.0, 4.0]);
        assert_eq!(s(1, -1), [3.0, 4.0, 5.0, 6.0, 1.0, 2.0]);
        assert_eq!(s(0, 1), [2.0, 1.0, 4.0, 3.0, 6.0, 5.0]);
        assert_eq!(s(1, 7), s(1, 1));
    }

    #[test]
    fn tiles_of_different_sizes() {
        let images = [
            image(&[2, 1], vec![1.0, 2.0]),
            image(&[3, 2], vec![3.0; 6]),
            image(&[1, 1], vec![4.0]),
        ];
        let g = default_geometry(&[3, 2]);
        let (own, _) = tile(&images, 2, &g, UpstreamDefects::Fix);
        assert_eq!(own.size(), [6, 4]);
        assert_eq!(&own.data[..6], [1.0, 2.0, 0.0, 3.0, 3.0, 3.0]);
        assert_eq!(own.data[12], 4.0);
        // ANTs: the tiles one voxel apart, the last image's size.
        let (ants, notices) = tile(&images, 2, &g, UpstreamDefects::Reproduce);
        assert_eq!(&ants.data[..6], [1.0, 3.0, 3.0, 3.0, 0.0, 0.0]);
        assert_eq!(ants.data[6], 4.0);
        assert_eq!(notices.len(), 1);
    }

    #[test]
    fn a_series_of_copies_and_its_volumes() {
        let i = image(&[2, 2], vec![1.0, 2.0, 3.0, 4.0]);
        let r = replicate(&i, 3, 2.5, -1.0);
        assert_eq!(r.size(), [2, 2, 3]);
        assert_eq!((r.geometry.spacing[2], r.geometry.origin[2]), (2.5, -1.0));
        assert_eq!(extract(&r, 2).unwrap(), i);
    }
}
