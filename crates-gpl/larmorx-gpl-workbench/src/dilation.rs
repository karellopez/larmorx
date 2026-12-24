// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2014 Washington University School of Medicine (Connectome Workbench 2.2.1,
// GPL-2.0-or-later). Translated to Rust for larmorx-gpl, 2026: Copyright 2026 Karel Lopez Vilaret.
//! New values for bad vertices from the good ones near them (`AlgorithmMetricDilate`).

use std::collections::HashMap;

use larmorx_core::defects::{Defect, UpstreamDefects, WB_27};
use larmorx_core::math::Libm;
use rayon::prelude::*;

use crate::files::surface::SurfaceFile;
use crate::geodesic::{Walker, Ways};
use crate::maths::{Number, X86, least, most};
use crate::quick::other_mode;
use crate::resampling::{mean_edge, vertex_areas};

/// How many vertices a thread takes at a time.
const AT_A_TIME: usize = 128;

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
#[derive(Clone, Copy)]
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
struct Dilation<'a> {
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

/// Which vertices are bad.
#[derive(Clone, Debug)]
pub(crate) enum Bad<'a> {
    /// Those where a region is above 0, the same for every column.
    Region(&'a [f32]),
    /// The same with a region for each column.
    Regions(Vec<&'a [f32]>),
    /// Those where a column is 0.
    Zeros,
}

/// Where a bad vertex's value comes from.
#[derive(Clone, Debug)]
enum Source {
    Nothing,
    Vertex(u32),
    /// The vertices and their weights, and the weights' sum.
    Mean(Vec<(u32, f32)>, f32),
    /// The vertices that no good one hides with their distances, and the nearest one.
    Slope(Vec<(u32, f32)>, u32),
}

/// What was met on the way, with the number of vertices whose value it changes.
pub(crate) type Changed = Vec<(&'static Defect, usize)>;

/// Columns with new values for their bad vertices, and at how many vertices WB-26 or WB-27 changes them.
pub(crate) fn dilated(
    request: Request<'_>,
    mode: UpstreamDefects,
    columns: &[&[f32]],
    bad: &Bad<'_>,
) -> (Vec<Vec<f32>>, Changed) {
    let dilation = Dilation::new(request, Libm::quiet(mode), mode);
    let found = dilation.columns(columns, bad);
    let met = dilation.ways.defects().iter().copied();
    let met: Vec<&'static Defect> = met
        .filter(|d| d.id != WB_27.id || request.method == Method::Linear)
        .collect();
    if met.is_empty() {
        return (found, Vec::new());
    }
    let other = Dilation::new(request, Libm::quiet(mode), other_mode(mode)).columns(columns, bad);
    let vertices = found.first().map_or(0, Vec::len);
    let differs = |v: &usize| {
        let mut pairs = found.iter().zip(&other);
        pairs.any(|(a, b)| a[*v].to_bits() != b[*v].to_bits())
    };
    let changed = (0..vertices).filter(differs).count();
    let changed = met
        .into_iter()
        .filter(|_| changed > 0)
        .map(|d| (d, changed));
    (found, changed.collect())
}

fn is_above(roi: Option<&[f32]>, v: usize) -> bool {
    roi.is_none_or(|roi| roi[v] > 0.0)
}

impl<'a> Dilation<'a> {
    /// `mode` decides the ways along the surface, `libm` the powers.
    fn new(request: Request<'a>, libm: Libm, mode: UpstreamDefects) -> Dilation<'a> {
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
            ways: Ways::new(surface, request.areas, mode),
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

    fn source(
        &self,
        v: usize,
        good: &[bool],
        bad: &[bool],
        walker: &mut Walker<'_>,
        near: &mut Vec<(usize, f32)>,
    ) -> Source {
        let Some((closest, d)) = self.nearest(v, good, walker) else {
            return Source::Nothing;
        };
        match self.request.method {
            Method::Nearest => Source::Vertex(closest as u32),
            Method::Weighted => {
                let (mut list, mut sum) = (Vec::new(), 0.0f32);
                self.weights(v, d, good, walker, near, |w, weight| {
                    sum += weight;
                    list.push((w as u32, weight));
                });
                if sum == 0.0 {
                    Source::Nothing
                } else {
                    Source::Mean(list, sum)
                }
            }
            Method::Linear => {
                walker.within(v, self.request.distance, near);
                let mut path = Vec::new();
                let mut seen = Vec::new();
                for &(w, d) in near.iter().filter(|(w, _)| good[*w]) {
                    walker.along_line(v, w, &mut path);
                    let between = path.get(1..path.len().max(2) - 1).unwrap_or(&[]);
                    let is_open = |u: usize| bad[u] || !is_above(self.request.data, u);
                    if between.iter().all(|&u| is_open(u as usize)) {
                        seen.push((w as u32, d));
                    }
                }
                Source::Slope(seen, closest as u32)
            }
        }
    }

    /// Columns with new values for their bad vertices. Columns with the same ones share the
    /// search.
    fn columns(&self, columns: &[&[f32]], bad: &Bad<'_>) -> Vec<Vec<f32>> {
        let above = |region: &[f32]| region.iter().map(|&v| v > 0.0).collect::<Vec<bool>>();
        let mut groups: Vec<(Vec<bool>, Vec<usize>)> = Vec::new();
        match bad {
            Bad::Region(region) => groups.push((above(region), (0..columns.len()).collect())),
            _ => {
                let each: Vec<Vec<bool>> = (0..columns.len())
                    .into_par_iter()
                    .map(|k| match bad {
                        Bad::Regions(regions) => above(regions[k]),
                        _ => columns[k].iter().map(|&v| v == 0.0).collect(),
                    })
                    .collect();
                let mut known: HashMap<Vec<bool>, usize> = HashMap::new();
                for (k, bad) in each.into_iter().enumerate() {
                    match known.get(&bad) {
                        Some(&group) => groups[group].1.push(k),
                        None => {
                            known.insert(bad.clone(), groups.len());
                            groups.push((bad, vec![k]));
                        }
                    }
                }
            }
        }
        // (with one region for all, the original adds up a mean in double precision)
        let double = matches!(bad, Bad::Region(_));
        let mut out: Vec<Vec<f32>> = columns.par_iter().map(|c| c.to_vec()).collect();
        for (bad, members) in &groups {
            let good: Vec<bool> = bad
                .iter()
                .enumerate()
                .map(|(v, bad)| !bad && is_above(self.request.data, v))
                .collect();
            let vertices: Vec<u32> = (0..bad.len() as u32).filter(|&v| bad[v as usize]).collect();
            let parts: Vec<Vec<f32>> = vertices
                .par_chunks(AT_A_TIME)
                .map_init(
                    || (Walker::new(&self.ways), Vec::new()),
                    |(walker, near), vertices| {
                        let mut new = Vec::with_capacity(vertices.len() * members.len());
                        for &v in vertices {
                            let source = self.source(v as usize, &good, bad, walker, near);
                            new.extend(members.iter().map(|&k| source.value(columns[k], double)));
                        }
                        new
                    },
                )
                .collect();
            for (vertices, new) in vertices.chunks(AT_A_TIME).zip(parts) {
                for (&v, new) in vertices.iter().zip(new.chunks(members.len())) {
                    for (&k, &new) in members.iter().zip(new) {
                        out[k][v as usize] = new;
                    }
                }
            }
        }
        out
    }
}

/// A formula's result in the processor's own numbers, or in [`X86`] when that is none.
macro_rules! as_x86 {
    ($formula:ident::<$($n:ty),+>($($argument:expr),*)) => {{
        let value = $formula::<$($n),+>($($argument),*);
        if value.is_nan() {
            $formula::<$(X86<$n>),+>($($argument),*)
        } else {
            value
        }
    }};
}

impl Source {
    /// The new value of a column.
    fn value(&self, values: &[f32], double: bool) -> f32 {
        match self {
            Source::Nothing => 0.0,
            Source::Vertex(w) => values[*w as usize],
            Source::Mean(list, sum) if double => as_x86!(mean::<f32, f64>(values, list, *sum)),
            Source::Mean(list, sum) => as_x86!(mean::<f32, f32>(values, list, *sum)),
            Source::Slope(seen, closest) => {
                let (mut steepest, mut best) = (-1.0f32, None);
                for (j, &(a, da)) in seen.iter().enumerate() {
                    for &(b, db) in &seen[j + 1..] {
                        let [a, b] = [a, b].map(|v| values[v as usize]);
                        let slope = (a - b).abs() / (da + db);
                        if slope > steepest {
                            steepest = slope;
                            best = Some([a, b, da, db]);
                        }
                    }
                }
                match best {
                    None => values[*closest as usize],
                    Some(best) => as_x86!(between::<f32>(best)),
                }
            }
        }
    }
}

/// The weighted mean of values: each product in single precision, their sum in `D`.
fn mean<N: Number, D: Number>(values: &[f32], list: &[(u32, f32)], sum: f32) -> f32 {
    let mut all = D::of(0.0);
    for &(w, weight) in list {
        all = all + D::of((N::of(values[w as usize]) * N::of(weight)).single());
    }
    (all / D::of(sum)).single()
}

/// The value between `a` and `b` at the distances `da` and `db` from them.
fn between<N: Number>(all: [f32; 4]) -> f32 {
    let [a, b, da, db] = all.map(N::of);
    (a + (b - a) * da / (da + db)).single()
}
