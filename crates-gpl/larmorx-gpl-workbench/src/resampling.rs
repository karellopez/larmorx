// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2014 Washington University School of Medicine (Connectome Workbench 2.2.1,
// GPL-2.0-or-later). Translated to Rust for larmorx-gpl, 2026: Copyright 2026 Karel Lopez Vilaret.
//! From one mesh to another over two spheres in register (`SurfaceResamplingHelper`): each new
//! vertex's weights of the current mesh's vertices.

use larmorx_core::defects::{WB_11, WB_18, WB_19};
use rayon::prelude::*;

use crate::Error;
use crate::closest::Barycentric;
use crate::files::surface::SurfaceFile;
use crate::log::Events;
use crate::maths::{Vec3, as_x86, distance_squared, length, scale};
use crate::quick::{Needs, Quick, QuickScratch, other_mode};
use crate::topology::edges;

/// The methods, by the names the commands take, and in their help's order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Method {
    /// The weights of the nearest triangle, or of every vertex that lies nearest to a triangle of
    /// the new vertex where there are more of these, each vertex's area shared out whole.
    AdapBaryArea,
    /// The weights of the nearest triangle.
    Barycentric,
}

impl Method {
    /// The method of a name.
    pub fn from_name(name: &str) -> Option<Method> {
        match name {
            "ADAP_BARY_AREA" => Some(Method::AdapBaryArea),
            "BARYCENTRIC" => Some(Method::Barycentric),
            _ => None,
        }
    }
}

/// How many vertices a thread takes at a time.
const AT_A_TIME: usize = 1024;
/// The radius the spheres are brought to.
const RADIUS: f32 = 100.0;

/// A vertex and its weight.
type Weight = (u32, f32);

/// The weights of each new vertex: of different vertices, in their order, none where no data go.
#[derive(Debug)]
pub(crate) struct Resampling {
    first: Vec<u32>,
    list: Vec<Weight>,
}

/// At most three weights, in the order of their vertices.
#[derive(Clone, Copy, Debug, Default)]
struct Three {
    count: usize,
    weights: [Weight; 3],
}

impl Three {
    fn all(&self) -> &[Weight] {
        &self.weights[..self.count]
    }

    fn add(&mut self, new: Weight) {
        let mut at = self.count;
        self.count += 1;
        self.weights[at] = new;
        while at > 0 && self.weights[at - 1].0 > new.0 {
            self.weights.swap(at - 1, at);
            at -= 1;
        }
    }
}

/// The areas of the current and of the new vertices.
pub(crate) type Areas<'a> = (&'a [f32], &'a [f32]);

/// Everything a resampling needs.
pub(crate) struct Request<'a> {
    pub method: Method,
    pub current: &'a SurfaceFile,
    pub new: &'a SurfaceFile,
    /// The areas of the current and of the new vertices, for [`Method::AdapBaryArea`].
    pub areas: Option<Areas<'a>>,
    /// Where the current mesh has data.
    pub roi: Option<&'a [f32]>,
    /// Whether the two may be any surfaces.
    pub any_shape: bool,
}

/// Whether the vertices are at one distance from the origin, to a thousandth (`checkSphere`).
pub(crate) fn is_sphere(surface: &SurfaceFile) -> Result<bool, Error> {
    let (mut least, mut most) = (f32::MAX, 0.0f32);
    for p in surface.coordinates().as_chunks().0 {
        let r = length(*p);
        if r.is_nan() {
            return Err(Error::new("found NaN coordinate in an input sphere"));
        }
        least = least.min(r);
        most = most.max(r);
    }
    Ok(least * 1.001 > most)
}

/// The vertices' own share of the triangles around them (`computeNodeAreas`).
pub(crate) fn vertex_areas(surface: &SurfaceFile) -> Vec<f32> {
    let points = surface.coordinates().as_chunks::<3>().0;
    let mut areas = vec![0.0f32; points.len()];
    for t in surface.triangles() {
        let [p, q, r] = t.map(|v| points[v as usize]);
        let [a, b, c] = [(p, q), (q, r), (r, p)].map(|(v, w)| f64::from(distance_squared(v, w)));
        let area = (0.25 * (4.0 * a * c - (a - b + c) * (a - b + c)).abs().sqrt()) as f32;
        let third = area / 3.0;
        for &v in t {
            areas[v as usize] += third;
        }
    }
    areas
}

/// The mean length of the edges (`getNodesSpacingStatistics`), added up in the order in which the
/// original meets them; NaN and infinite ones do not count.
pub(crate) fn mean_edge(surface: &SurfaceFile) -> f32 {
    let points = surface.coordinates().as_chunks::<3>().0;
    let (mut sum, mut count) = (0.0f64, 0i64);
    for e in edges(points.len(), surface.triangles()) {
        let [a, b] = e.ends.map(|v| points[v as usize]);
        let d = distance_squared(a, b).sqrt();
        if d.is_finite() {
            sum += f64::from(d);
            count += 1;
        }
    }
    (sum / count as f64) as f32
}

impl Resampling {
    /// Works out the weights.
    pub fn new(request: &Request<'_>, events: &mut Events) -> Result<Resampling, Error> {
        let Request {
            current,
            new,
            any_shape,
            ..
        } = request;
        let spheres;
        let (from, to) = if *any_shape {
            (*current, *new)
        } else {
            if !(is_sphere(current)? && is_sphere(new)?) {
                return Err(Error::new(
                    "input surfaces to SurfaceResamplingHelper must be spheres",
                ));
            }
            spheres = [current, new].map(|s| {
                let mut s = (*s).clone();
                s.coordinates_mut()
                    .par_chunks_mut(3 * AT_A_TIME)
                    .flat_map_iter(|c| c.as_chunks_mut::<3>().0)
                    .for_each(|p: &mut Vec3| *p = scale(*p, RADIUS / length(*p)));
                s
            });
            (&spheres[0], &spheres[1])
        };
        // farther apart than this, the two surfaces are hardly the same
        let (a, b) = (mean_edge(from), mean_edge(to));
        let far = 3.0 * if a < b { b } else { a };
        match (request.method, request.areas) {
            (Method::AdapBaryArea, Some(areas)) => {
                // (the areas are shared out before the region counts)
                let forward = nearest(from, to, None, far, *any_shape, events);
                let back = nearest(to, from, None, far, *any_shape, events);
                Ok(adaptive(&forward, &back, areas, request.roi, events))
            }
            _ => {
                let forward = nearest(from, to, request.roi, far, *any_shape, events);
                Ok(Resampling::packed(
                    forward.iter().map(|w| w.all().iter().copied()),
                ))
            }
        }
    }

    fn packed(rows: impl Iterator<Item = impl Iterator<Item = Weight>>) -> Resampling {
        let (mut first, mut list) = (vec![0], Vec::new());
        for row in rows {
            list.extend(row);
            first.push(list.len() as u32);
        }
        Resampling { first, list }
    }

    /// The number of new vertices.
    pub fn vertices(&self) -> usize {
        self.first.len() - 1
    }

    fn of(&self, v: usize) -> &[Weight] {
        &self.list[self.first[v] as usize..self.first[v + 1] as usize]
    }

    fn each<T: Copy + Send + Sync>(&self, each: impl Fn(&[Weight]) -> T + Sync) -> Vec<T> {
        (0..self.vertices())
            .into_par_iter()
            .with_min_len(AT_A_TIME)
            .map(|v| each(self.of(v)))
            .collect()
    }

    /// The weighted means of values, 0 where there are none (`resampleNormal`).
    pub fn means(&self, values: &[f32]) -> Vec<f32> {
        self.each(|weights| {
            weights.iter().fold(0.0f64, |sum, &(v, w)| {
                sum + f64::from(values[v as usize] * w)
            }) as f32
        })
    }

    /// The value of the vertex with the largest weight, 0 where there is none (`resampleLargest`).
    pub fn largest(&self, values: &[f32]) -> Vec<f32> {
        self.each(|weights| {
            let mut best = (-1.0f32, None);
            for &(v, w) in weights {
                if w > best.0 {
                    best = (w, Some(v));
                }
            }
            best.1.map_or(0.0, |v| values[v as usize])
        })
    }

    /// The weighted means of coordinates (`resample3DCoord`).
    pub fn points(&self, points: &[Vec3]) -> Vec<Vec3> {
        self.each(|weights| std::array::from_fn(|i| mean(weights, |v| points[v][i])))
    }

    /// 1 where data go, 0 elsewhere (`getResampleValidROI`).
    pub fn covered(&self) -> Vec<f32> {
        self.each(|weights| f32::from(u8::from(!weights.is_empty())))
    }
}

/// The weighted sum of values, each product a `float`, their sum a `double`.
#[inline]
fn mean(weights: &[Weight], value: impl Fn(usize) -> f32) -> f32 {
    let sum = weights.iter().fold(0.0f64, |sum, &(v, w)| {
        sum + f64::from(value(v as usize) * w)
    });
    if !sum.is_nan() {
        return sum as f32;
    }
    // which NaN it is: the first one met, on every processor
    let mut sum = 0.0f32;
    for &(v, w) in weights {
        let part = as_x86(value(v as usize) * w, [value(v as usize), w]);
        if !sum.is_nan() {
            sum = as_x86(sum + part, [sum, part]);
        }
    }
    if sum.is_nan() {
        sum
    } else {
        as_x86(f32::NAN, [0.0; 2])
    }
}

/// For each vertex of `to`, the weights of the nearest triangle of `from`
/// (`makeBarycentricWeights`); with a region, those of its vertices alone.
fn nearest(
    from: &SurfaceFile,
    to: &SurfaceFile,
    roi: Option<&[f32]>,
    far: f32,
    any_shape: bool,
    events: &mut Events,
) -> Vec<Three> {
    let mode = events.mode();
    let quick = Quick::new(from.coordinates(), from.triangle_list(), mode);
    let other = quick
        .closest()
        .has_first_edge_without_length()
        .then(|| Quick::new(from.coordinates(), from.triangle_list(), other_mode(mode)));
    if quick.closest().is_endless() {
        events.defect(&WB_19, "");
    }
    let kept = |found: &Barycentric| {
        let mut out = Three::default();
        for (&v, &w) in found.vertices.iter().zip(&found.weights) {
            if w != 0.0 && roi.is_none_or(|roi| roi[v as usize] > 0.0) {
                out.add((v as u32, w));
            }
        }
        if roi.is_some() {
            // (added up in the triangle's order)
            let sum = found
                .vertices
                .iter()
                .zip(&found.weights)
                .filter(|(v, w)| **w != 0.0 && roi.is_none_or(|roi| roi[**v as usize] > 0.0))
                .fold(0.0f32, |s, (_, w)| s + w);
            if sum != 0.0 {
                out.weights[..out.count].iter_mut().for_each(|w| w.1 /= sum);
            }
        }
        out
    };
    let (mut is_far, mut changed) = (false, 0);
    let parts: Vec<(Vec<Three>, bool, usize)> = to
        .coordinates()
        .par_chunks(3 * AT_A_TIME)
        .map_init(
            || (QuickScratch::default(), QuickScratch::default()),
            |(scratch, second), points| {
                let (mut is_far, mut changed) = (false, 0);
                let out = points
                    .as_chunks::<3>()
                    .0
                    .iter()
                    .map(|&p| {
                        let (d, found) = quick.barycentric(p, Needs::Weights, scratch);
                        let three = kept(&found);
                        is_far |= d > far && (roi.is_none() || three.count > 0);
                        if let Some(other) = &other
                            && quick.depends_on_collapsed(p, d)
                        {
                            let theirs = kept(&other.barycentric(p, Needs::Weights, second).1);
                            let bits =
                                |t: &Three| (t.count, t.weights.map(|(v, w)| (v, w.to_bits())));
                            changed += usize::from(bits(&three) != bits(&theirs));
                        }
                        three
                    })
                    .collect();
                (out, is_far, changed)
            },
        )
        .collect();
    let mut all = Vec::with_capacity(to.vertices());
    for (part, far, n) in parts {
        all.extend(part);
        is_far |= far;
        changed += n;
    }
    if changed > 0 {
        let what = if changed == 1 { "vertex" } else { "vertices" };
        events.defect(&WB_11, format!("{changed} {what}"));
    }
    if is_far {
        events.warning(if any_shape {
            "current and new resampling surfaces do not follow the same contour very closely \
             everywhere (or have extreme distortion somewhere), resampling output may have \
             artifacts.  please check whether you used the appropriate current and new surfaces"
        } else {
            "current or new resampling spheres seem to have extremely large distortions, please \
             check them manually"
        });
    }
    all
}

/// `computeWeightsAdapBaryArea`: `forward` holds each new vertex's weights of the current ones,
/// `back` each current vertex's of the new ones.
fn adaptive(
    forward: &[Three],
    back: &[Three],
    (current_areas, new_areas): Areas<'_>,
    roi: Option<&[f32]>,
    events: &mut Events,
) -> Resampling {
    // what each new vertex gets when the current ones share themselves out
    let mut first = vec![0u32; forward.len() + 1];
    for (to, _) in back.iter().flat_map(Three::all) {
        first[*to as usize + 1] += 1;
    }
    for v in 0..forward.len() {
        first[v + 1] += first[v];
    }
    let mut next = first.clone();
    let mut gathered: Vec<Weight> = vec![(0, 0.0); first[forward.len()] as usize];
    for (from, three) in back.iter().enumerate() {
        for &(to, w) in three.all() {
            let at = &mut next[to as usize];
            gathered[*at as usize] = (from as u32, w);
            *at += 1;
        }
    }
    let gathered = Resampling {
        first,
        list: gathered,
    };
    // that, or the nearest triangle's vertices where these are all of them already
    let mut chosen = Resampling::packed(forward.iter().enumerate().map(|(v, three)| {
        let shared = gathered.of(v);
        let known = shared
            .iter()
            .all(|(from, _)| three.all().iter().any(|(v, _)| v == from));
        let (weights, area) = (if known { three.all() } else { shared }, new_areas[v]);
        weights.iter().map(move |&(from, w)| (from, w * area))
    }));
    // each current vertex's area goes out whole
    let mut sums = vec![0.0f32; back.len()];
    for &(from, w) in &chosen.list {
        sums[from as usize] += w;
    }
    let fix = events.fix();
    let mut empty = 0;
    let factors: Vec<f32> = current_areas
        .iter()
        .zip(&sums)
        .map(|(area, sum)| {
            // WB-18: a vertex that only goes to new ones without area
            if *sum == 0.0 && fix {
                0.0
            } else {
                as_x86(area / sum, [*area, *sum])
            }
        })
        .collect();
    for (from, w) in &mut chosen.list {
        let from = *from as usize;
        if roi.is_none_or(|roi| roi[from] > 0.0) {
            empty += usize::from(sums[from] == 0.0);
            *w = as_x86(*w * factors[from], [*w, factors[from]]);
        }
    }
    if empty > 0 {
        let s = if empty == 1 { "" } else { "s" };
        events.defect(&WB_18, format!("{empty} weight{s}"));
    }
    Resampling::packed((0..forward.len()).map(|v| {
        let kept = |w: &Weight| roi.is_none_or(|roi| roi[w.0 as usize] > 0.0);
        let weights = chosen.of(v);
        let sum = weights
            .iter()
            .filter(|w| kept(w))
            .fold(0.0f64, |s, (_, w)| s + f64::from(*w));
        weights
            .iter()
            .filter(move |w| kept(w))
            .map(move |&(from, w)| {
                let w = if sum == 0.0 {
                    w
                } else {
                    as_x86((f64::from(w) / sum) as f32, [w, sum as f32])
                };
                (from, w)
            })
    }))
}
