// SPDX-License-Identifier: Apache-2.0
//! `-volume-to-surface-mapping`: a volume's values at a surface's vertices
//! (`specs/wb-volume-to-surface-mapping.md`).
//!
//! What a vertex takes from which voxel is worked out once, for all maps; the maps then go through these
//! weights several at a time.

use larmorx_core::defects;
use larmorx_core::math::exp;
use rayon::prelude::*;

use crate::matrix::inverse;
use crate::mesh::same_mesh;
use crate::metric::{Column, Metric};
use crate::nearest::{Flat, Nearest};
use crate::ops::dilate::{self, Dilation, dilate};
use crate::ops::distance::{Limits, signed_distances};
use crate::palette::Palette;
use crate::report::{Failure, Report};
use crate::ribbon::{Inside, LANES, Ribbon};
use crate::sample::{Method, Places, moved, sampled};
use crate::surface::Surface;
use crate::volume::{Grid, Volume};
use crate::weights::Weights;

/// How a vertex gets its value from the ribbon between two surfaces.
pub struct Between<'a> {
    pub inner: &'a Surface,
    pub outer: &'a Surface,
    /// The voxels that count; with their values as weights.
    pub region: Option<(&'a Volume, bool)>,
    /// Vertices without data get them from those this far away, by the nearest one or a weighted mean.
    pub dilate: Option<(f32, bool)>,
    /// Points along each side of a voxel.
    pub parts: i32,
    pub thin: bool,
    /// Voxels count less the farther they are from the surface, by this share of the thickness.
    pub gaussian: Option<f32>,
    /// The values at the points instead of the voxels'.
    pub at_points: Option<Method>,
    /// A vertex whose weights are asked for: it must be there.
    pub show: Option<i64>,
}

/// How a volume is mapped.
pub enum How<'a> {
    /// The value at each vertex.
    At(Method),
    Ribbon(Between<'a>),
    /// A cylinder around each vertex, bell-shaped weights of this width; `loose`: without the condition across
    /// the normal, as an older version had it.
    Myelin {
        region: &'a Volume,
        thickness: &'a Metric,
        sigma: f32,
        loose: bool,
    },
}

/// What the mapping gives.
pub struct Mapped {
    pub metric: Metric,
    /// Which vertices have no data of their own.
    pub bad: Vec<bool>,
    /// The voxels and their weights, where they were asked for.
    pub weights: Weights,
}

/// Maps a volume, or one of its maps.
pub fn map(
    volume: &Volume,
    surface: &Surface,
    how: &How,
    only: Option<usize>,
    report: &mut Report,
) -> Result<Mapped, Failure> {
    let maps: Vec<usize> = only.map_or_else(|| (0..volume.maps.len()).collect(), |m| vec![m]);
    let frames: Vec<usize> = maps
        .iter()
        .flat_map(|m| (0..volume.components).map(move |c| m * volume.components + c))
        .collect();
    let n = surface.points.len();
    let mut bad = vec![false; n];
    let mut weights = Weights::none(n);
    let (values, suffix) = match how {
        How::At(method) => (
            sampled(volume, &frames, &surface.points, *method, report),
            match method {
                Method::Trilinear => " trilinear",
                Method::Enclosing => " enclosing voxel",
                Method::Cubic => " cubic",
            },
        ),
        How::Ribbon(between) => {
            let all = |s: &Surface| same_mesh(surface, s);
            if between.parts < 1 {
                return Err(Failure::new("invalid number of subdivisions specified"));
            }
            if !all(between.outer) || !all(between.inner) {
                return Err(Failure::new("all surfaces must have vertex correspondence"));
            }
            same_grid(volume, between.region.map(|r| r.0))?;
            if between.show.is_some_and(|v| v < 0 || v >= n as i64) {
                return Err(Failure::new("invalid vertex for voxel weights output"));
            }
            let found = ribbon(volume, surface, between, &frames, report)?;
            bad = found.bad;
            weights = found.weights;
            let suffix = if between.at_points.is_some() {
                ""
            } else {
                " ribbon constrained"
            };
            (found.values, suffix)
        }
        &How::Myelin {
            region,
            thickness,
            sigma,
            loose,
        } => {
            same_grid(volume, Some(region))?;
            if thickness.vertices != n {
                report.defect(
                    &defects::WB_24,
                    format!(
                        "the thickness has {} vertices and the surface {n}",
                        thickness.vertices
                    ),
                );
                if report.fix() {
                    return Err(Failure::new(
                        "thickness metric has a different number of vertices than the surface",
                    ));
                }
            }
            let weights = cylinders(surface, region, thickness, sigma, loose, report);
            (means(volume, &frames, &weights, true), " myelin style")
        }
    };
    let names = maps.iter().flat_map(|&m| {
        (0..volume.components).map(move |c| {
            let part = if volume.components > 1 {
                format!(" component {c}")
            } else {
                String::new()
            };
            format!("{}{part}{suffix}", volume.maps[m])
        })
    });
    let mut metric = Metric::new(surface.structure(), n);
    metric.columns = names
        .zip(values)
        .map(|(name, values)| Column {
            name,
            // (what is found at points has the map's name as it is)
            blank: suffix.is_empty(),
            palette: None,
            values,
        })
        .collect();
    if let How::Ribbon(Between {
        dilate: Some((distance, nearest)),
        ..
    }) = how
    {
        let mut region = Metric::new(surface.structure(), n);
        region.columns.push(Column {
            values: bad.iter().map(|&b| f32::from(u8::from(b))).collect(),
            ..Column::default()
        });
        let method = if *nearest {
            dilate::Method::Nearest
        } else {
            dilate::Method::Weighted {
                exponent: 6.0,
                short: false,
            }
        };
        let how = Dilation {
            distance: *distance,
            method,
            bad: Some(&region),
            match_maps: false,
            data: None,
            areas: None,
        };
        metric = dilate(metric, surface, None, &how, report)?;
        for c in &mut metric.columns {
            c.palette = Some(Palette::default());
        }
    }
    Ok(Mapped {
        metric,
        bad,
        weights,
    })
}

fn same_grid(volume: &Volume, region: Option<&Volume>) -> Result<(), Failure> {
    if region.is_some_and(|r| !r.grid.same(&volume.grid)) {
        return Err(Failure::new(
            "roi volume is not in the same volume space as input volume",
        ));
    }
    Ok(())
}

/// Frames that go through the weights together.
const TOGETHER: usize = 16;

/// Each vertex's weighted mean in each frame; 0 where the weights add up to 0. `sums`: the weights add up to
/// 1 already.
fn means(volume: &Volume, frames: &[usize], weights: &Weights, sums: bool) -> Vec<Vec<f32>> {
    let n = weights.rows();
    let mut out: Vec<Vec<f32>> = Vec::with_capacity(frames.len());
    let voxels = volume.grid.voxels();
    let mut side: Vec<[f32; TOGETHER]> = Vec::new();
    for some in frames.chunks(TOGETHER) {
        // (a few frames are taken as they stand, more side by side)
        if some.len() < 4 {
            for &f in some {
                let frame = volume.frame(f);
                let one = (0..n).into_par_iter().with_min_len(1 << 10).map(|v| {
                    let (mut sum, mut all) = (0.0f32, 0.0f32);
                    for &(i, w) in weights.of(v) {
                        sum += frame[i as usize] * w;
                        all += w;
                    }
                    if all == 0.0 {
                        0.0
                    } else if sums {
                        sum
                    } else {
                        sum / all
                    }
                });
                out.push(one.collect());
            }
            continue;
        }
        side.resize(voxels, [0.0; TOGETHER]);
        side.par_chunks_mut(1 << 10)
            .enumerate()
            .for_each(|(k, part)| {
                let from = k << 10;
                for (j, &f) in some.iter().enumerate() {
                    let frame = &volume.frame(f)[from..from + part.len()];
                    part.iter_mut().zip(frame).for_each(|(p, &v)| p[j] = v);
                }
            });
        let mut rows = vec![[0.0f32; TOGETHER]; n];
        rows.par_iter_mut()
            .with_min_len(1 << 9)
            .enumerate()
            .for_each(|(v, row)| {
                let mut all = 0.0f32;
                for &(i, w) in weights.of(v) {
                    all += w;
                    let from = &side[i as usize];
                    for (r, f) in row.iter_mut().zip(from) {
                        *r += f * w;
                    }
                }
                if all == 0.0 {
                    *row = [0.0; TOGETHER];
                } else if !sums {
                    row.iter_mut().for_each(|r| *r /= all);
                }
            });
        let columns: Vec<Vec<f32>> = (0..some.len())
            .into_par_iter()
            .map(|j| rows.iter().map(|r| r[j]).collect())
            .collect();
        out.extend(columns);
    }
    out
}

/// What the ribbon gives.
struct Found {
    values: Vec<Vec<f32>>,
    bad: Vec<bool>,
    weights: Weights,
}

/// The voxels that a vertex's solid may touch: from and to along each axis.
fn reach(ribbon: &Ribbon, v: usize, back: &[[f32; 4]; 4], dims: [usize; 3]) -> [[i64; 2]; 3] {
    // (from its own place on the inner surface: where that is none, the box is empty)
    let own = moved(back, ribbon.inner[v]);
    let (mut low, mut high) = (own, own);
    for p in ribbon.places(v) {
        let p = moved(back, p);
        for k in 0..3 {
            if p[k] < low[k] {
                low[k] = p[k];
            }
            if p[k] > high[k] {
                high[k] = p[k];
            }
        }
    }
    std::array::from_fn(|k| {
        if low[k].is_nan() || high[k].is_nan() {
            return [0, -1];
        }
        // (numbers beyond every volume end where it does: WB-23)
        let from = (low[k] - 0.5).ceil().max(0.0);
        let to = (high[k] + 0.5).floor().min((dims[k] - 1) as f32);
        [from as i64, if to.is_nan() { -1 } else { to as i64 }]
    })
}

fn ribbon(
    volume: &Volume,
    surface: &Surface,
    how: &Between,
    frames: &[usize],
    report: &mut Report,
) -> Result<Found, Failure> {
    let grid = &volume.grid;
    let n = surface.points.len();
    let solids = Ribbon::new(
        &how.inner.points,
        &how.outer.points,
        &surface.triangles,
        how.thin,
    );
    let region = how.region.map(|(r, weighted)| (r.frame(0), weighted));
    let bell = match how.gaussian {
        None => None,
        Some(scale) => Some(Bell::new(surface, how, scale, grid, report)?),
    };
    let back = inverse(&grid.matrix);
    if let Some(v) = (0..n)
        .into_par_iter()
        .find_first(|&v| solids.places(v).any(|p| beyond(moved(&back, p))))
    {
        report.defect(
            &defects::WB_23,
            format!("vertex {v} or one beside it is beyond 2147483647 voxels"),
        );
    }
    let fix = report.fix();
    let empty = |v: usize| !fix && solids.places(v).any(|p| beyond(moved(&back, p)));
    let [nx, ny, _] = grid.dims;
    let parts = how.parts as usize;
    let each = parts * parts * parts;
    // Where a voxel's points are: from its corner half of its three divided sides, then as many of each side
    // as the point's number (`validation/investigations/workbench-cleanroom/points.py`: Workbench's bits).
    let side: [[f32; 3]; 3] =
        std::array::from_fn(|c| std::array::from_fn(|r| grid.matrix[r][c] / parts as f32));
    let half: [f32; 3] =
        std::array::from_fn(|r| side[0][r] / 2.0 + side[1][r] / 2.0 + side[2][r] / 2.0);
    let numbers: Vec<[f32; 3]> = (0..each)
        .map(|i| [i % parts, i / parts % parts, i / (parts * parts)].map(|k| k as f32))
        .collect();
    // the voxels asked about for a vertex, by their first, then second, then third index, and how often
    // each of their points is inside
    let look = |inside: &mut Inside, voxels: &mut Vec<[usize; 3]>, v: usize| {
        voxels.clear();
        inside.points.iter_mut().for_each(Vec::clear);
        if !empty(v) {
            let [i, j, k] = reach(&solids, v, &back, grid.dims);
            for x in i[0]..=i[1] {
                for y in j[0]..=j[1] {
                    for z in k[0]..=k[1] {
                        let voxel = [x as usize, y as usize, z as usize];
                        let at = (voxel[2] * ny + voxel[1]) * nx + voxel[0];
                        if region.is_none_or(|r| r.0[at] > 0.0) {
                            voxels.push(voxel);
                        }
                    }
                }
            }
        }
        for voxel in voxels.iter() {
            let corner = moved(&grid.matrix, voxel.map(|v| v as f32 - 0.5));
            for n in &numbers {
                for k in 0..3 {
                    let p = corner[k]
                        + half[k]
                        + side[0][k] * n[0]
                        + side[1][k] * n[1]
                        + side[2][k] * n[2];
                    inside.points[k].push(p);
                }
            }
        }
        let full = inside.points[0].len().next_multiple_of(LANES);
        inside
            .points
            .iter_mut()
            .for_each(|p| p.resize(full, f32::NAN));
        solids.count(v, inside);
    };
    if how.at_points.is_some() {
        return at_points(
            volume,
            surface,
            how,
            frames,
            &look,
            region,
            bell.as_ref(),
            report,
        );
    }
    let weights = Weights::made_with(
        n,
        128,
        || (Inside::default(), Vec::new()),
        |(inside, voxels), v, row| {
            look(inside, voxels, v);
            for (voxel, counts) in voxels.iter().zip(inside.counts.chunks_exact(each)) {
                let count: u32 = counts.iter().map(|&c| u32::from(c)).sum();
                if count == 0 {
                    continue;
                }
                let at = (voxel[2] * ny + voxel[1]) * nx + voxel[0];
                let mut w = count as f32 / 2.0 / each as f32;
                if let Some((values, true)) = region {
                    w *= values[at];
                }
                if let Some(bell) = &bell {
                    w *= bell.weight(v, bell.distances[at]);
                }
                // (a voxel that counts 0 is one of them all the same: one that is no number spoils the mean)
                row.push((at as u32, w));
            }
        },
    );
    let bad = (0..n)
        .into_par_iter()
        .map(|v| weights.of(v).iter().map(|e| e.1).sum::<f32>() == 0.0)
        .collect();
    Ok(Found {
        values: means(volume, frames, &weights, false),
        bad,
        weights,
    })
}

/// Whether a voxel's number is one that no 32-bit integer holds.
fn beyond(p: [f32; 3]) -> bool {
    p.iter().any(|v| v.abs() > MOST)
}

/// The greatest number of a voxel that Workbench holds, less some.
const MOST: f32 = 2_147_483_000.0;

/// How much less a voxel counts away from the surface.
struct Bell {
    /// Each vertex's width.
    widths: Vec<f32>,
    /// Of the voxels' middles from the surface.
    distances: Vec<f32>,
}

impl Bell {
    fn new(
        surface: &Surface,
        how: &Between,
        scale: f32,
        grid: &Grid,
        report: &mut Report,
    ) -> Result<Bell, Failure> {
        let widths: Vec<f32> = how
            .inner
            .points
            .par_iter()
            .zip(&how.outer.points)
            .map(|(a, b)| {
                let d: [f32; 3] = std::array::from_fn(|k| b[k] - a[k]);
                (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt() * scale
            })
            .collect();
        let largest = widths
            .iter()
            .fold(0.0f32, |a, &b| if b > a { b } else { a });
        let far = 3.0 * largest;
        let limits = Limits {
            exact: far,
            ..Limits::default()
        };
        let distances = signed_distances(surface, grid, &limits, far, report)?;
        Ok(Bell {
            widths,
            distances: distances.values,
        })
    }

    fn weight(&self, v: usize, distance: f32) -> f32 {
        let x = f64::from(distance / self.widths[v]);
        exp(-(x * x) / 2.0) as f32
    }
}

type Look<'a> = dyn Fn(&mut Inside, &mut Vec<[usize; 3]>, usize) + Sync + 'a;

/// The mean over the points inside, of the volume's values there.
#[allow(clippy::too_many_arguments)]
fn at_points(
    volume: &Volume,
    surface: &Surface,
    how: &Between,
    frames: &[usize],
    look: &Look,
    region: Option<(&[f32], bool)>,
    bell: Option<&Bell>,
    report: &mut Report,
) -> Result<Found, Failure> {
    let method = how.at_points.unwrap_or(Method::Trilinear);
    let n = surface.points.len();
    type Part = (Vec<u32>, Vec<[f32; 3]>, Vec<f32>);
    let parts: Vec<Part> = (0..n.div_ceil(128))
        .into_par_iter()
        .map_init(
            || (Inside::default(), Vec::new()),
            |(inside, voxels), k| {
                let mut part: Part = (Vec::new(), Vec::new(), Vec::new());
                for v in k * 128..((k + 1) * 128).min(n) {
                    look(inside, voxels, v);
                    for (i, &c) in inside.counts.iter().enumerate().filter(|c| *c.1 > 0) {
                        part.1.push(std::array::from_fn(|k| inside.points[k][i]));
                        part.2.push(f32::from(c));
                    }
                    part.0.push(part.1.len() as u32);
                }
                part
            },
        )
        .collect();
    let mut start = vec![0u32];
    let (mut points, mut weights) = (Vec::new(), Vec::new());
    for (ends, p, w) in parts {
        let base = points.len() as u32;
        start.extend(ends.into_iter().map(|e| base + e));
        points.extend(p);
        weights.extend(w);
    }
    if let (Some((values, true)), Some((r, _))) = (region, how.region) {
        let how = if method == Method::Enclosing {
            Method::Enclosing
        } else {
            Method::Trilinear
        };
        let there = Places::new(&r.grid, &points, how).values(values, 0.0);
        weights.iter_mut().zip(there).for_each(|(w, r)| *w *= r);
    }
    if let Some(bell) = bell {
        let flat = if report.fix() {
            Flat::Edges
        } else {
            Flat::AsFound
        };
        let tree = Nearest::new(&surface.points, &surface.triangles, flat);
        let spots = tree.all(&points);
        for v in 0..n {
            for i in start[v] as usize..start[v + 1] as usize {
                weights[i] *= bell.weight(v, spots[i].distance);
            }
        }
    }
    let range = |v: usize| start[v] as usize..start[v + 1] as usize;
    let sums: Vec<f32> = (0..n)
        .into_par_iter()
        .map(|v| weights[range(v)].iter().sum())
        .collect();
    // (some frames at a time: the values at the points are held for each)
    let mut values = Vec::with_capacity(frames.len());
    for some in frames.chunks(rayon::current_num_threads().max(1)) {
        for at in sampled(volume, some, &points, method, report) {
            let one = (0..n).into_par_iter().with_min_len(1 << 10).map(|v| {
                let sum: f32 = range(v).map(|i| at[i] * weights[i]).sum();
                if sums[v] > 0.0 { sum / sums[v] } else { 0.0 }
            });
            values.push(one.collect());
        }
    }
    Ok(Found {
        values,
        bad: sums.iter().map(|&s| !(s > 0.0)).collect(),
        weights: Weights::none(n),
    })
}

/// Each vertex's voxels in a cylinder around its normal and their weights, which add up to 1.
///
/// The voxels are where the region's own header has them (it may differ by a thousandth from the volume's).
fn cylinders(
    surface: &Surface,
    region: &Volume,
    thickness: &Metric,
    sigma: f32,
    loose: bool,
    report: &mut Report,
) -> Weights {
    let grid = &region.grid;
    let normals = vertex_normals(surface);
    let thickness = thickness.first().unwrap_or_default();
    let inside = region.frame(0);
    let back = inverse(&grid.matrix);
    // how far a millimetre goes along each axis at most
    let per: [f32; 3] =
        std::array::from_fn(|r| (0..3).map(|c| back[r][c] * back[r][c]).sum::<f32>().sqrt());
    let [nx, ny, _] = grid.dims;
    // how far a vertex's voxels may be, in voxels along each axis
    let reach = |v: usize| {
        // (a missing thickness is what stands behind the memory in Workbench: here 0)
        let thick = thickness.get(v).copied().unwrap_or(0.0);
        // (a cylinder's corners are farther away than its radius)
        let radius = if loose { thick } else { thick * 1.25f32.sqrt() };
        (thick, per.map(|p| p * radius))
    };
    let mut empty = vec![false; surface.points.len()];
    empty.par_iter_mut().enumerate().for_each(|(v, e)| {
        let (_, far) = reach(v);
        let middle = moved(&back, surface.points[v]);
        *e = (0..3).any(|k| middle[k].abs() + far[k].abs() > MOST);
    });
    let count = empty.iter().filter(|&&e| e).count();
    if count > 0 {
        report.defect(
            &defects::WB_23,
            format!("{count} vertices look for voxels beyond 2147483647"),
        );
    }
    let fix = report.fix();
    let falls = 1.0 / (2.0 * f64::from(sigma) * f64::from(sigma));
    Weights::made(surface.points.len(), |v, row| {
        let (p, (thick, far)) = (surface.points[v], reach(v));
        if empty[v] && !fix {
            return;
        }
        let begin = row.len();
        let middle = moved(&back, p);
        let span: [[i64; 2]; 3] = std::array::from_fn(|k| {
            let last = (grid.dims[k] - 1) as f32;
            let from = (middle[k] - far[k]).ceil().max(0.0);
            let to = (middle[k] + far[k]).floor().min(last);
            [from as i64, if to.is_nan() { -1 } else { to as i64 }]
        });
        if !(thick > 0.0) {
            return;
        }
        for z in span[2][0]..=span[2][1] {
            for y in span[1][0]..=span[1][1] {
                for x in span[0][0]..=span[0][1] {
                    let at = (z as usize * ny + y as usize) * nx + x as usize;
                    if !(inside[at] > 0.0) {
                        continue;
                    }
                    let c = moved(&grid.matrix, [x as f32, y as f32, z as f32]);
                    let d: [f32; 3] = std::array::from_fn(|k| c[k] - p[k]);
                    let along = d[0] * normals[v][0] + d[1] * normals[v][1] + d[2] * normals[v][2];
                    let square = d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
                    // (no number is not less than the limit; without a triangle the normal is 0, and nothing
                    // is too far along it or across)
                    if !(along.abs() < thick / 2.0) {
                        continue;
                    }
                    if !loose {
                        let off = cross(d, normals[v]);
                        let across = (off[0] * off[0] + off[1] * off[1] + off[2] * off[2]).sqrt();
                        if !(across < thick) {
                            continue;
                        }
                    }
                    row.push((at as u32, exp(-f64::from(square) * falls) as f32));
                }
            }
        }
        let all: f32 = row[begin..].iter().map(|e| e.1).sum();
        row[begin..].iter_mut().for_each(|e| e.1 /= all);
    })
}

fn cross(u: [f32; 3], v: [f32; 3]) -> [f32; 3] {
    [
        u[1] * v[2] - u[2] * v[1],
        u[2] * v[0] - u[0] * v[2],
        u[0] * v[1] - u[1] * v[0],
    ]
}

/// Each vertex's normal: the sum of its triangles' normals of length 1, brought to length 1.
fn vertex_normals(surface: &Surface) -> Vec<[f32; 3]> {
    let mut out = vec![[0.0f32; 3]; surface.points.len()];
    // (a vector of length 0 is its own direction: a triangle without an area says nothing)
    let unit = |n: [f32; 3]| {
        let l = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
        if l == 0.0 { n } else { n.map(|v| v / l) }
    };
    for t in &surface.triangles {
        let [a, b, c] = t.map(|v| surface.points[v as usize]);
        let u: [f32; 3] = std::array::from_fn(|k| b[k] - a[k]);
        let v: [f32; 3] = std::array::from_fn(|k| c[k] - a[k]);
        let n = unit(cross(u, v));
        for &v in t {
            (0..3).for_each(|k| out[v as usize][k] += n[k]);
        }
    }
    out.into_iter().map(unit).collect()
}
