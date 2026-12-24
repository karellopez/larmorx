// SPDX-License-Identifier: Apache-2.0
//! `-metric-dilate`: values for vertices that have none, from those near them along the surface
//! (`specs/wb-metric-dilate.md`).
//!
//! What serves a column is worked out once for all columns whose bad and good vertices are the same: the
//! nearest good vertex of every bad one comes from a single search that starts at the good ones, the
//! weights from a search around each bad vertex no farther than they reach.

use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};

use larmorx_core::defects;
use larmorx_core::math::pow;
use rayon::prelude::*;

use crate::geodesic::{Around, NONE, Steps, nearest};
use crate::mesh::{Neighbours, areas};
use crate::metric::Metric;
use crate::report::{Failure, Report};
use crate::surface::Surface;
use crate::weights::Weights;

/// How a bad vertex gets its value.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Method {
    /// The nearest good vertex's.
    Nearest,
    /// On the steepest slope between two good vertices.
    Linear,
    /// A mean of the good ones, weighted by area over distance to this power; `short`: the older rule of how
    /// far it reaches.
    Weighted { exponent: f32, short: bool },
}

/// How a metric is dilated.
#[derive(Clone, Copy)]
pub struct Dilation<'a> {
    /// In millimetres along the surface.
    pub distance: f32,
    pub method: Method,
    /// The bad vertices are those above 0 here, instead of those whose value is 0.
    pub bad: Option<&'a Metric>,
    /// Each map has its own region of bad vertices.
    pub match_maps: bool,
    /// Good vertices lie where this is above 0.
    pub data: Option<&'a Metric>,
    /// Areas of the vertices that are not the surface's own.
    pub areas: Option<&'a Metric>,
}

/// Dilates the columns of a metric, or one of them.
pub fn dilate(
    mut metric: Metric,
    surface: &Surface,
    column: Option<usize>,
    how: &Dilation,
    report: &mut Report,
) -> Result<Metric, Failure> {
    let maps = refused(&metric, surface, column, how, report)?;
    if maps.is_some() && column.is_none() {
        report.defect(
            &defects::WB_21,
            "each map has its own region of bad vertices",
        );
    }
    let numbers: Vec<usize> = match column {
        None => (0..metric.columns.len()).collect(),
        Some(c) => {
            metric.columns = vec![metric.columns.swap_remove(c)];
            vec![c]
        }
    };
    metric.structure = surface.structure();
    metric.provenance = None;
    // the bad vertices of each column, and the columns that have the same
    let kinds: Vec<Vec<u64>> = metric
        .columns
        .par_iter()
        .zip(&numbers)
        .map(|(c, &number)| match how.bad {
            Some(b) => {
                let map = if how.match_maps { number } else { 0 };
                bits(&b.columns[map].values, |v| v > 0.0)
            }
            None => bits(&c.values, |v| v == 0.0),
        })
        .collect();
    let mut groups: Vec<(&[u64], Vec<usize>)> = Vec::new();
    let mut known: HashMap<&[u64], usize> = HashMap::new();
    for (i, k) in kinds.iter().enumerate() {
        let g = *known.entry(k).or_insert_with(|| {
            groups.push((k, Vec::new()));
            groups.len() - 1
        });
        groups[g].1.push(i);
    }
    let fix = report.fix();
    let ground = Ground::new(surface, how, false);
    let as_found = (ground.steps.flat > 0).then(|| Ground::new(surface, how, true));
    let data = how.data.map(|d| d.first().unwrap_or_default());
    let mut columns: Vec<_> = metric.columns.iter_mut().map(Some).collect();
    let mut changed = 0;
    for (bits, members) in groups {
        let is_bad = |v: usize| bits[v / 64] >> (v % 64) & 1 == 1;
        let n = surface.points.len();
        let bad: Vec<u32> = (0..n as u32).filter(|&v| is_bad(v as usize)).collect();
        let good: Vec<bool> = (0..n)
            .map(|v| !is_bad(v) && data.is_none_or(|d| d[v] > 0.0))
            .collect();
        let ways = ground.ways(&bad, &good, how);
        let others = as_found.as_ref().map(|g| g.ways(&bad, &good, how));
        let mine: Vec<_> = members.iter().map(|&i| columns[i].take()).collect();
        changed += mine
            .into_par_iter()
            .flatten()
            .map(|c| {
                c.palette = Some(c.settings());
                let mut new = ways.values(&c.values);
                let mut changed = 0;
                if let Some(others) = &others {
                    let found = others.values(&c.values);
                    let limit = 1e-6 * new.iter().fold(0.0f32, |a, v| a.max(v.abs()));
                    let same = |a: f32, b: f32| {
                        a == b || (a - b).abs() <= limit || (a.is_nan() && b.is_nan())
                    };
                    changed = new
                        .iter()
                        .zip(&found)
                        .filter(|(a, b)| !same(**a, **b))
                        .count();
                    if !fix {
                        new = found;
                    }
                }
                for (&v, new) in bad.iter().zip(new) {
                    c.values[v as usize] = new;
                }
                changed
            })
            .sum::<usize>();
    }
    if changed > 0 {
        report.defect(
            &defects::WB_26,
            format!("{changed} values come from other vertices, or from other distances"),
        );
    }
    Ok(metric)
}

/// What cannot be done; else, with a region for each map, how many there are.
fn refused(
    metric: &Metric,
    surface: &Surface,
    column: Option<usize>,
    how: &Dilation,
    report: &mut Report,
) -> Result<Option<usize>, Failure> {
    let refused = |why: &str| Err(Failure::new(why));
    let other = |m: Option<&Metric>| m.is_some_and(|m| m.vertices != surface.points.len());
    if other(Some(metric)) {
        return refused("surface and metric number of vertices do not match");
    }
    if other(how.bad) {
        return refused("bad vertex roi number of vertices does not match");
    }
    let maps = how.bad.filter(|_| how.match_maps).map(|b| b.columns.len());
    if let Some(maps) = maps
        && maps != metric.columns.len()
    {
        report.defect(
            &defects::WB_22,
            format!(
                "the region has {maps} maps and the data have {}",
                metric.columns.len()
            ),
        );
        // (a map that is not there has no answer to give again)
        if report.fix() || column.is_none_or(|c| c >= maps) {
            return refused(
                "match bad vertex maps was specified, but the number of maps in the bad vertex roi file doesn't match the number of maps in the data",
            );
        }
    }
    if other(how.data) {
        return refused("data roi number of vertices does not match");
    }
    if other(how.areas) {
        return refused("corrected areas metric number of vertices does not match");
    }
    if how.distance < 0.0 {
        return refused("distance cannot be negative");
    }
    Ok(maps)
}

/// Which values are of a kind, a bit for each.
fn bits(values: &[f32], is: impl Fn(f32) -> bool) -> Vec<u64> {
    values
        .chunks(64)
        .map(|some| {
            some.iter()
                .enumerate()
                .fold(0, |bits, (i, &v)| bits | u64::from(is(v)) << i)
        })
        .collect()
}

/// The surface that ways go along.
struct Ground<'a> {
    points: &'a [[f32; 3]],
    steps: Steps,
    areas: Vec<f32>,
    /// The mean length of its edges, without and with the areas' correction.
    edge: f32,
    corrected_edge: f64,
    /// The least that the areas' correction multiplies a step by.
    least: f64,
    corrected: bool,
}

/// Where the bad vertices' values come from.
enum Ways {
    /// The nearest good vertex, or none.
    Nearest(Vec<u32>),
    /// The good vertices and their weights.
    Weighted(Weights),
    /// The nearest one, and the good vertices that none hides with their distances.
    Linear(Vec<u32>, Weights),
}

impl<'a> Ground<'a> {
    fn new(surface: &'a Surface, how: &Dilation, as_found: bool) -> Ground<'a> {
        let points = &surface.points;
        let own = areas(surface);
        let given = how.areas.map(|a| a.first().unwrap_or_default());
        let edges = Neighbours::new(points.len(), &surface.triangles).as_named(&surface.triangles);
        let steps = Steps::new(
            points,
            &surface.triangles,
            &edges,
            given.map(|g| (g, &own[..])),
            as_found,
        );
        let own_steps;
        let mut least = 1.0f64;
        let plain = if given.is_some() {
            own_steps = Steps::new(points, &surface.triangles, &edges, None, as_found);
            for v in 0..points.len() {
                for (a, b) in steps.edges(v).iter().zip(own_steps.edges(v)) {
                    let ratio = f64::from(a.1) / f64::from(b.1);
                    least = least.min(if ratio > 0.0 { ratio } else { 0.0 });
                }
            }
            &own_steps
        } else {
            &steps
        };
        let edge = plain.mean_edge();
        let corrected_edge = steps.mean_edge();
        Ground {
            points,
            steps,
            areas: given.map_or(own, <[f32]>::to_vec),
            edge,
            corrected_edge: f64::from(corrected_edge),
            least,
            corrected: given.is_some(),
        }
    }

    fn ways(&self, bad: &[u32], good: &[bool], how: &Dilation) -> Ways {
        let mut near = nearest(&self.steps, good, bad, how.distance);
        // (no matter how small the distance is, the vertices beside it count: the one that is nearest along
        // the surface, not always over its own edge where areas stretch the steps)
        near.par_iter_mut()
            .zip(bad)
            .filter(|(n, _)| n.0 == NONE)
            .for_each_init(
                || Around::new(&self.steps),
                |around, (n, &v)| {
                    let mut beside: Vec<(u32, f32)> = self.steps.edges(v as usize).to_vec();
                    beside.retain(|b| good[b.0 as usize]);
                    let farthest = beside.iter().fold(0.0f32, |a, b| a.max(b.1));
                    if beside.len() > 1 {
                        around.within(v, farthest, |to, far| {
                            if let Some(b) = beside.iter_mut().find(|b| b.0 == to) {
                                b.1 = far;
                            }
                        });
                    }
                    for b in beside {
                        if n.0 == NONE || b.1 < n.1 {
                            *n = b;
                        }
                    }
                },
            );
        let sources = || near.iter().map(|n| n.0).collect();
        match how.method {
            Method::Nearest => Ways::Nearest(sources()),
            Method::Weighted { exponent, short } => {
                let reach = Reach::new(exponent, short, how.distance, self.edge);
                Ways::Weighted(Weights::made_with(
                    bad.len(),
                    64,
                    || Around::new(&self.steps),
                    |around, i, row| {
                        let (source, d) = near[i];
                        if source == NONE {
                            return;
                        }
                        around.within(bad[i], reach.of(d), |to, far| {
                            if good[to as usize] {
                                let away = (f64::from(far) / f64::from(d)).max(0.9);
                                let weight = f64::from(self.areas[to as usize])
                                    / power(away, f64::from(exponent));
                                row.push((to, weight as f32));
                            }
                        });
                    },
                ))
            }
            Method::Linear => {
                let list = Weights::made_with(
                    bad.len(),
                    64,
                    || (Around::new(&self.steps), Straight::new(self.points.len())),
                    |(around, straight), i, row| {
                        around.within(bad[i], how.distance, |to, far| {
                            if good[to as usize] && straight.seen(self, bad[i], to, good) {
                                row.push((to, far));
                            }
                        });
                    },
                );
                Ways::Linear(sources(), list)
            }
        }
    }
}

/// How far the weights reach.
struct Reach {
    /// Times the nearest one's distance.
    times: f32,
    least: f32,
    most: f32,
}

impl Reach {
    fn new(exponent: f32, short: bool, distance: f32, edge: f32) -> Reach {
        if short {
            let times = pow(10.0, 1.0 / f64::from(exponent)) as f32;
            let times = if (1.0..=1.5).contains(&times) {
                times.max(1.1)
            } else {
                1.5
            };
            return Reach {
                times,
                least: 0.0,
                most: f32::INFINITY,
            };
        }
        // (a distance that is no number sets no limit here)
        let most = if distance.is_nan() {
            f32::INFINITY
        } else {
            (2.0 * distance).max(2.0 * edge)
        };
        let ratio = pow(49.0, 1.0 / (f64::from(exponent) - 2.0)) as f32;
        let times = if exponent > 2.0 && ratio < 100.0 {
            ratio.max(1.1)
        } else {
            f32::INFINITY
        };
        Reach {
            times,
            least: 1.5 * edge,
            most,
        }
    }

    /// For a vertex whose nearest good one is `d` away.
    fn of(&self, d: f32) -> f32 {
        let far = if self.times == f32::INFINITY {
            self.most
        } else {
            (self.times * d).min(self.most)
        };
        far.max(self.least)
    }
}

/// `x` to the power `e`.
fn power(x: f64, e: f64) -> f64 {
    if e == 6.0 {
        let c = x * x * x;
        c * c
    } else {
        pow(x, e)
    }
}

impl Ways {
    /// The bad vertices' values, from a column's.
    fn values(&self, from: &[f32]) -> Vec<f32> {
        let at = |v: u32| from.get(v as usize).copied().unwrap_or(0.0);
        match self {
            Ways::Nearest(sources) => sources.iter().map(|&s| at(s)).collect(),
            Ways::Weighted(weights) => (0..weights.rows())
                .into_par_iter()
                .with_min_len(1 << 10)
                .map(|i| {
                    let (mut sum, mut all) = (0.0f32, 0.0f32);
                    for &(v, w) in weights.of(i) {
                        sum += at(v) * w;
                        all += w;
                    }
                    if all == 0.0 { 0.0 } else { sum / all }
                })
                .collect(),
            Ways::Linear(sources, seen) => (0..seen.rows())
                .into_par_iter()
                .with_min_len(1 << 7)
                .map(|i| {
                    let list = seen.of(i);
                    let (mut steepest, mut value) = (-1.0, at(sources[i]));
                    for (k, &(b, db)) in list.iter().enumerate() {
                        for &(a, da) in &list[..k] {
                            let slope = (at(b) - at(a)).abs() / (da + db);
                            if slope > steepest {
                                steepest = slope;
                                value = at(a) + (at(b) - at(a)) * da / (da + db);
                            }
                        }
                    }
                    value
                })
                .collect(),
        }
    }
}

/// A search for the way over edges that keeps closest to a straight line in space.
struct Straight {
    /// The least cost of each vertex, whether the way there passes a good one, and the round it is of.
    known: Vec<(f64, bool, u32)>,
    now: u32,
    open: BinaryHeap<Reverse<(Cost, u32)>>,
}

/// A cost, in its order.
#[derive(Clone, Copy, PartialEq)]
struct Cost(f64);

impl Eq for Cost {}

impl PartialOrd for Cost {
    fn partial_cmp(&self, other: &Cost) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Cost {
    fn cmp(&self, other: &Cost) -> std::cmp::Ordering {
        self.0.total_cmp(&other.0)
    }
}

impl Straight {
    fn new(vertices: usize) -> Straight {
        Straight {
            known: vec![(0.0, false, 0); vertices],
            now: 0,
            open: BinaryHeap::new(),
        }
    }

    /// Whether the way from `from` to `to` passes no good vertex.
    fn seen(&mut self, ground: &Ground, from: u32, to: u32, good: &[bool]) -> bool {
        let steps = &ground.steps;
        // (its last vertex before `to` is one of those beside it)
        let beside = steps.edges(to as usize);
        if !ground.corrected && beside.iter().any(|&(v, _)| v == from) {
            return true;
        }
        if beside.iter().all(|&(v, _)| good[v as usize]) {
            return false;
        }
        let at = |v: u32| ground.points[v as usize].map(f64::from);
        let (a, b) = (at(from), at(to));
        let minus = |a: [f64; 3], b: [f64; 3]| -> [f64; 3] { std::array::from_fn(|k| a[k] - b[k]) };
        let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
        let line = minus(b, a);
        let square = dot(line, line);
        let beside = |v: u32| {
            let p = minus(at(v), a);
            // (to the straight line between the two, not beyond them)
            let x = if square > 0.0 {
                (dot(p, line) / square).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let off: [f64; 3] = std::array::from_fn(|k| p[k] - x * line[k]);
            dot(off, off).sqrt()
        };
        // (what is left costs no less than the straight way, by the most that areas make steps shorter)
        let least = ground.least * (1.0 - 1e-6);
        let left = |v: u32| {
            let d = minus(b, at(v));
            dot(d, d).sqrt() * least
        };
        self.now += 1;
        self.open.clear();
        self.known[from as usize] = (0.0, false, self.now);
        self.open.push(Reverse((Cost(left(from)), from)));
        while let Some(Reverse((Cost(total), v))) = self.open.pop() {
            let (cost, passed, _) = self.known[v as usize];
            if total > cost + left(v) {
                continue;
            }
            if v == to {
                return !passed;
            }
            let passes = passed || (v != from && good[v as usize]);
            let here = beside(v);
            for &(next, length) in steps.edges(v as usize) {
                let cost = cost
                    + f64::from(length)
                        * (1.0 + (here + beside(next)) / (2.0 * ground.corrected_edge));
                let known = &mut self.known[next as usize];
                if known.2 != self.now || cost < known.0 {
                    *known = (cost, passes, self.now);
                    self.open.push(Reverse((Cost(cost + left(next)), next)));
                }
            }
        }
        false
    }
}
