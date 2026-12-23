// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2014 Washington University School of Medicine (Connectome Workbench 2.2.1,
// GPL-2.0-or-later). Translated to Rust for larmorx-gpl, 2026: Copyright 2026 Karel Lopez Vilaret.
//! New values for bad vertices from the good ones near them (`AlgorithmMetricDilate`).

use larmorx_core::math::Libm;
use rayon::prelude::*;

use crate::files::surface::SurfaceFile;
use crate::geodesic::{Walker, Ways};
use crate::maths::{Number, X86, least, most, not_below};
use crate::resampling::{mean_edge, vertex_areas};

/// How many vertices a thread takes at a time.
const AT_A_TIME: usize = 256;

/// How a value is found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Method {
    /// A mean of the good vertices, each weighted by its area over a power of its distance.
    Weighted,
    /// The nearest good vertex's value.
    Nearest,
    /// Between the two good vertices with the steepest slope through the bad one.
    Linear,
}

/// What a dilation is asked for.
pub(crate) struct Request<'a> {
    pub surface: &'a SurfaceFile,
    pub distance: f32,
    pub method: Method,
    pub exponent: f32,
    /// The vertices' areas on the surfaces of which this one is the mean.
    pub areas: Option<&'a [f32]>,
    pub old_cutoff: bool,
    /// Where there are data.
    pub data: Option<&'a [f32]>,
}

/// A dilation, ready for values.
pub(crate) struct Dilation<'a> {
    request: Request<'a>,
    ways: Ways,
    areas: Vec<f32>,
    /// The farthest a weighted mean ever looks, how far over the nearest vertex's distance, and the
    /// least it looks at.
    farthest: f32,
    ratio: f32,
    smallest: f32,
    old_ratio: f32,
    libm: Libm,
}

/// Where a bad vertex's value comes from.
#[derive(Clone, Debug)]
enum Source {
    Nothing,
    Vertex(u32),
    /// The vertices and their weights, and the weights' sum.
    Mean(Vec<(u32, f32)>, f32),
}

/// The sources of every bad vertex, for values with the same ones.
pub(crate) struct Sources(Vec<(u32, Source)>);

fn is_above(roi: Option<&[f32]>, v: usize) -> bool {
    roi.is_none_or(|roi| roi[v] > 0.0)
}

impl<'a> Dilation<'a> {
    pub fn new(request: Request<'a>, libm: Libm) -> Dilation<'a> {
        let Request {
            surface,
            distance,
            exponent,
            ..
        } = request;
        let spacing = mean_edge(surface);
        // where 98 % of all weight lies on a plane
        let ratio = most(1.1, libm.powf(49.0, 1.0 / (exponent - 2.0)));
        // the older rule: where a tenth of the weight is left, between 1.1 and 1.5
        let tenth = libm.powf(10.0, 1.0 / exponent);
        let old_ratio = if tenth > 1.0 && tenth < 1.5 {
            if tenth > 1.1 { tenth } else { 1.1 }
        } else {
            1.5
        };
        Dilation {
            ways: Ways::new(surface, request.areas),
            areas: request
                .areas
                .map_or_else(|| vertex_areas(surface), <[f32]>::to_vec),
            farthest: most(2.0 * distance, 2.0 * spacing),
            ratio,
            smallest: 1.5 * spacing,
            old_ratio,
            libm,
            request,
        }
    }

    fn vertices(&self) -> usize {
        self.areas.len()
    }

    /// The nearest good vertex within the distance, else among the neighbours.
    fn nearest(&self, v: usize, good: &[bool], walker: &mut Walker<'_>) -> Option<(usize, f32)> {
        // (a distance that is no number reaches the neighbours alone)
        if let Some(found) = walker.nearest(v, good, self.request.distance) {
            return Some(found);
        }
        let mut found: Option<(usize, f32)> = None;
        let distances = walker.neighbour_distances(v);
        for (&w, d) in self.ways.neighbours(v).iter().zip(distances) {
            if good[w as usize] && found.is_none_or(|(_, best)| d < best) {
                found = Some((w as usize, d));
            }
        }
        found
    }

    /// The good vertices that count for a mean, with their weights.
    fn weights(
        &self,
        v: usize,
        closest: f32,
        good: &[bool],
        walker: &mut Walker<'_>,
        near: &mut Vec<(usize, f32)>,
        mut each: impl FnMut(usize, f32),
    ) {
        let exponent = self.request.exponent;
        let reach = if self.request.old_cutoff {
            closest * self.old_ratio
        } else if exponent > 2.0 && self.ratio < 100.0 && self.ratio > 1.0 {
            most(least(self.ratio * closest, self.farthest), self.smallest)
        } else {
            self.farthest
        };
        walker.within(v, reach, near);
        for &(w, d) in near.iter().filter(|(w, _)| good[*w]) {
            const LEAST: f32 = 0.9;
            // (0 over 0 is not above it either: all vertices at the distance 0 count alike)
            let ratio = d / closest;
            let ratio = if ratio > LEAST { ratio } else { LEAST };
            each(w, self.areas[w] / self.libm.powf(ratio, exponent));
        }
    }

    /// Where the values come from when the bad vertices are the same for all values.
    pub fn sources(&self, bad: &[f32]) -> Sources {
        let good: Vec<bool> = (0..self.vertices())
            .map(|v| not_below(0.0, bad[v]) && is_above(self.request.data, v))
            .collect();
        let vertices: Vec<u32> = (0..self.vertices() as u32)
            .filter(|&v| bad[v as usize] > 0.0)
            .collect();
        let source = |v: usize, walker: &mut Walker<'_>, near: &mut Vec<(usize, f32)>| {
            let Some((closest, d)) = self.nearest(v, &good, walker) else {
                return Source::Nothing;
            };
            if self.request.method == Method::Nearest {
                return Source::Vertex(closest as u32);
            }
            let (mut list, mut sum) = (Vec::new(), 0.0f32);
            self.weights(v, d, &good, walker, near, |w, weight| {
                sum += weight;
                list.push((w as u32, weight));
            });
            if sum == 0.0 {
                Source::Nothing
            } else {
                Source::Mean(list, sum)
            }
        };
        Sources(
            vertices
                .par_iter()
                .with_min_len(16)
                .map_init(
                    || (Walker::new(&self.ways), Vec::new()),
                    |(walker, near), &v| (v, source(v as usize, walker, near)),
                )
                .collect(),
        )
    }

    /// The values of several columns with new ones for the bad vertices, which each column's own
    /// `bad` names, or its zeros.
    pub fn columns(&self, columns: &[(&[f32], Option<&[f32]>)]) -> Vec<Vec<f32>> {
        let n = self.vertices();
        let stretches = n.div_ceil(AT_A_TIME);
        let good: Vec<Vec<bool>> = columns
            .par_iter()
            .map(|(values, bad)| {
                (0..n)
                    .map(|v| {
                        is_above(self.request.data, v)
                            && match bad {
                                None => values[v] != 0.0,
                                Some(bad) => not_below(0.0, bad[v]),
                            }
                    })
                    .collect()
            })
            .collect();
        let parts: Vec<Vec<f32>> = (0..columns.len() * stretches)
            .into_par_iter()
            .map_init(
                || (Walker::new(&self.ways), Vec::new()),
                |(walker, near), k| {
                    let ((values, bad), good) = (columns[k / stretches], &good[k / stretches]);
                    let from = k % stretches * AT_A_TIME;
                    (from..(from + AT_A_TIME).min(n))
                        .map(|v| self.value(v, values, bad, good, walker, near))
                        .collect()
                },
            )
            .collect();
        parts.chunks(stretches).map(<[_]>::concat).collect()
    }

    fn value(
        &self,
        v: usize,
        values: &[f32],
        bad: Option<&[f32]>,
        good: &[bool],
        walker: &mut Walker<'_>,
        near: &mut Vec<(usize, f32)>,
    ) -> f32 {
        let is_bad = |v: usize| match bad {
            Some(bad) => bad[v] > 0.0,
            None => values[v] == 0.0,
        };
        if !is_bad(v) {
            return values[v];
        }
        let Some((closest, d)) = self.nearest(v, good, walker) else {
            return 0.0;
        };
        match self.request.method {
            Method::Nearest => values[closest],
            Method::Weighted => {
                let mut list = Vec::new();
                self.weights(v, d, good, walker, near, |w, weight| {
                    list.push((values[w], weight));
                });
                let value = mean_of::<f32>(&list);
                if value.is_nan() {
                    mean_of::<X86<f32>>(&list)
                } else {
                    value
                }
            }
            Method::Linear => {
                walker.within(v, self.request.distance, near);
                let mut path = Vec::new();
                // the vertices that no good one hides
                let seen: Vec<(f32, f32)> = near
                    .iter()
                    .filter(|&&(w, _)| {
                        if !is_above(self.request.data, w) || is_bad(w) {
                            return false;
                        }
                        walker.along_line(v, w, &mut path);
                        let between = path.get(1..path.len().max(2) - 1).unwrap_or(&[]);
                        between.iter().all(|&u| {
                            !is_above(self.request.data, u as usize) || is_bad(u as usize)
                        })
                    })
                    .map(|&(w, d)| (values[w], d))
                    .collect();
                let (mut steepest, mut best) = (-1.0f32, None);
                for (j, &(a, da)) in seen.iter().enumerate() {
                    for &(b, db) in &seen[j + 1..] {
                        let slope = (a - b).abs() / (da + db);
                        if slope > steepest {
                            steepest = slope;
                            best = Some([a, b, da, db]);
                        }
                    }
                }
                let Some(best) = best else {
                    return values[closest];
                };
                let value = between::<f32>(best);
                if value.is_nan() {
                    between::<X86<f32>>(best)
                } else {
                    value
                }
            }
        }
    }
}

/// The weighted mean of values, 0 without weight.
fn mean_of<N: Number>(list: &[(f32, f32)]) -> f32 {
    let (mut total, mut sum) = (N::of(0.0), N::of(0.0));
    for &(v, w) in list {
        total = total + N::of(w);
        sum = sum + N::of(v) * N::of(w);
    }
    if total.single() == 0.0 {
        0.0
    } else {
        (sum / total).single()
    }
}

/// The value between `a` and `b` at the distances `da` and `db` from them.
fn between<N: Number>(all: [f32; 4]) -> f32 {
    let [a, b, da, db] = all.map(N::of);
    (a + (b - a) * da / (da + db)).single()
}

impl Sources {
    /// Values with new ones for the bad vertices.
    pub fn applied(&self, values: &[f32]) -> Vec<f32> {
        let mut out = values.to_vec();
        for (v, source) in &self.0 {
            out[*v as usize] = match source {
                Source::Nothing => 0.0,
                Source::Vertex(w) => values[*w as usize],
                Source::Mean(list, sum) => {
                    let value = spread::<f32, f64>(values, list, *sum);
                    if value.is_nan() {
                        spread::<X86<f32>, X86<f64>>(values, list, *sum)
                    } else {
                        value
                    }
                }
            };
        }
        out
    }
}

/// The sum of the weighted values, in double precision, over the weights' own.
fn spread<N: Number, D: Number>(values: &[f32], list: &[(u32, f32)], sum: f32) -> f32 {
    let mut all = D::of(0.0);
    for &(w, weight) in list {
        all = all + D::of((N::of(values[w as usize]) * N::of(weight)).single());
    }
    (all / D::of(sum)).single()
}
