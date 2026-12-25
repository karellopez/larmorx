// SPDX-License-Identifier: Apache-2.0
//! `-metric-dilate`: values for vertices that have none, from those near them along the surface
//! (`specs/wb-metric-dilate.md`).
//!
//! What serves a column is worked out once for all columns whose bad and good vertices are the same: the
//! nearest good vertex of every bad one comes from a single search that starts at the good ones, the
//! weights from a search around each bad vertex no farther than they reach.

use std::collections::HashMap;

use larmorx_core::defects;
use larmorx_core::math::{Libm, pow};
use rayon::prelude::*;

use crate::geodesic::{Around, Edges, NONE, Steps, nearest};
use crate::mesh::areas;
use crate::metric::Metric;
use crate::queue::Queue;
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
    let libm = Libm::quiet(report.notices.mode());
    let ground = Ground::new(surface, how, &libm);
    // as Workbench has them: steps over edges that lie on a line (WB-26), then edges without a length too
    // (WB-27, which only the straight ways of `-linear` ask about)
    let (flat, broken) = (
        ground.steps.others(),
        how.method == Method::Linear && ground.steps.broken(),
    );
    let mut as_found = Vec::new();
    if flat {
        let kept = Kept {
            flat,
            broken: false,
        };
        as_found.push((&defects::WB_26, ground.as_found(kept)));
    }
    if broken {
        as_found.push((&defects::WB_27, ground.as_found(Kept { flat, broken })));
    }
    // (one region of bad vertices for all columns: their products are added in double precision)
    let one = how.bad.is_some() && !how.match_maps;
    let data = how.data.map(|d| d.first().unwrap_or_default());
    let mut columns: Vec<_> = metric.columns.iter_mut().map(Some).collect();
    let mut changed = vec![0; as_found.len()];
    for (bits, members) in groups {
        let is_bad = |v: usize| bits[v / 64] >> (v % 64) & 1 == 1;
        let n = surface.points.len();
        let bad: Vec<u32> = (0..n as u32).filter(|&v| is_bad(v as usize)).collect();
        let good: Vec<bool> = (0..n)
            .map(|v| !is_bad(v) && data.is_none_or(|d| d[v] > 0.0))
            .collect();
        let mine: Vec<_> = members.iter().filter_map(|&i| columns[i].take()).collect();
        let from: Vec<&[f32]> = mine.iter().map(|c| &c.values[..]).collect();
        let mut new = ground.values(&bad, &good, how, &from, one);
        // what each defect changes, one after the other
        let mut before: Option<Vec<Vec<f32>>> = None;
        for ((_, other), changed) in as_found.iter().zip(&mut changed) {
            let found = other.values(&bad, &good, how, &from, one);
            *changed += found
                .par_iter()
                .zip(before.as_ref().unwrap_or(&new))
                .map(|(a, b)| differ(a, b))
                .sum::<usize>();
            before = Some(found);
        }
        if let Some(before) = before.filter(|_| !fix) {
            new = before;
        }
        drop(from);
        mine.into_par_iter().zip(new).for_each(|(c, new)| {
            c.palette = Some(c.settings());
            for (&v, new) in bad.iter().zip(new) {
                c.values[v as usize] = new;
            }
        });
    }
    for ((defect, _), changed) in as_found.iter().zip(changed) {
        if changed > 0 {
            report.defect(defect, format!("{changed} vertices"));
        }
    }
    Ok(metric)
}

/// How many of a column's new values are others.
fn differ(a: &[f32], b: &[f32]) -> usize {
    let limit = 1e-6 * a.iter().fold(0.0f32, |a, v| a.max(v.abs()));
    let same = |a: f32, b: f32| a == b || (a - b).abs() <= limit || (a.is_nan() && b.is_nan());
    a.iter().zip(b).filter(|(a, b)| !same(**a, **b)).count()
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

/// Which of Workbench's own ways are kept.
#[derive(Clone, Copy)]
struct Kept {
    /// The lengths of steps over an edge from a vertex on its line (WB-26).
    flat: bool,
    /// Edges without a length, which leave straight ways to the order of a list (WB-27).
    broken: bool,
}

/// The surface that ways go along.
#[derive(Clone)]
struct Ground<'a> {
    points: &'a [[f32; 3]],
    steps: Steps,
    areas: Vec<f32>,
    /// The mean length of its edges, without and with the areas' correction.
    edge: f32,
    corrected_edge: f32,
    /// The least that the areas' correction multiplies an edge by: no way is shorter than the straight one times
    /// that.
    least: f32,
    corrected: bool,
    /// Straight ways are what the order of a list leaves (WB-27).
    listed: bool,
    libm: &'a Libm,
}

impl<'a> Ground<'a> {
    fn new(surface: &'a Surface, how: &Dilation, libm: &'a Libm) -> Ground<'a> {
        let points = &surface.points;
        let own = areas(surface);
        let given = how.areas.map(|a| a.first().unwrap_or_default());
        let edges = Edges::new(points.len(), &surface.triangles);
        let steps = Steps::new(points, &edges, given.map(|g| (g, &own[..])));
        let mut out = Ground {
            points,
            edge: steps.mean_edge(f32::is_finite),
            corrected_edge: 0.0,
            least: 1.0,
            areas: own,
            steps,
            corrected: given.is_some(),
            listed: false,
            libm,
        };
        out.corrected_edge = out.steps.mean_edge(|length| !length.is_nan());
        if let Some(given) = given {
            let plain = Steps::new(points, &edges, None);
            out.edge = plain.mean_edge(f32::is_finite);
            let mut least = f32::INFINITY;
            for v in 0..points.len() {
                for (a, b) in out.steps.edges(v).iter().zip(plain.edges(v)) {
                    let ratio = a.1 / b.1;
                    if ratio < least {
                        least = ratio;
                    }
                }
            }
            out.least = if least.is_finite() { least } else { 0.0 };
            out.areas = given.to_vec();
        }
        out
    }

    /// The same with what is kept of Workbench's own ways.
    fn as_found(&self, kept: Kept) -> Ground<'a> {
        let mut out = self.clone();
        if kept.flat {
            out.steps = self.steps.as_found();
        }
        out.listed = kept.broken;
        out
    }

    /// The nearest good vertex of each bad one, and its distance.
    fn near(&self, bad: &[u32], good: &[bool], distance: f32) -> Vec<(u32, f32)> {
        let mut near = nearest(&self.steps, good, bad, distance);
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
                    if !beside.is_empty() {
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
        near
    }

    /// The bad vertices' new values in each of some columns that have the same ones. `double`: products are
    /// added in double precision.
    fn values(
        &self,
        bad: &[u32],
        good: &[bool],
        how: &Dilation,
        columns: &[&[f32]],
        double: bool,
    ) -> Vec<Vec<f32>> {
        let near = self.near(bad, good, how.distance);
        let at = |from: &[f32], v: u32| from.get(v as usize).copied().unwrap_or(0.0);
        match how.method {
            Method::Nearest => columns
                .par_iter()
                .map(|from| near.iter().map(|n| at(from, n.0)).collect())
                .collect(),
            Method::Weighted { exponent, short } => {
                let reach = Reach::new(exponent, short, how.distance, self.edge);
                let weights = Weights::made_with(
                    bad.len(),
                    64,
                    || Around::new(&self.steps),
                    |around, i, row| {
                        let (source, d) = near[i];
                        if source == NONE {
                            return;
                        }
                        let mut own = None;
                        around.within(bad[i], reach.of(d), |to, far| {
                            if good[to as usize] {
                                // (the nearest one's distance as this search adds it up)
                                let d = *own.get_or_insert(if (far - d).abs() <= 1e-5 * d {
                                    far
                                } else {
                                    d
                                });
                                let away = (far / d).max(0.9);
                                let weight =
                                    self.areas[to as usize] / self.libm.powf(away, exponent);
                                row.push((to, weight));
                            }
                        });
                    },
                );
                columns
                    .par_iter()
                    .map(|from| means(&weights, from, double))
                    .collect()
            }
            Method::Linear => {
                const SOME: usize = 64;
                // (a vertex at a time, all columns: what it sees is the same in each)
                let parts: Vec<Vec<f32>> = bad
                    .par_chunks(SOME)
                    .zip(near.par_chunks(SOME))
                    .map_init(
                        || (Around::new(&self.steps), Straight::new(self.points.len())),
                        |(around, straight), (bad, near)| {
                            let mut out = Vec::with_capacity(bad.len() * columns.len());
                            for (&v, n) in bad.iter().zip(near) {
                                let mut view = self.view(around, v, good, how.distance);
                                if self.listed {
                                    straight.listed(self, v, good, &mut view);
                                }
                                out.extend(columns.iter().map(|from| {
                                    view.steepest(from, |to| straight.seen(self, v, to, good))
                                        .unwrap_or_else(|| at(from, n.0))
                                }));
                            }
                            out
                        },
                    )
                    .collect();
                let all = parts.concat();
                (0..columns.len())
                    .map(|c| all.iter().skip(c).step_by(columns.len()).copied().collect())
                    .collect()
            }
        }
    }

    /// The good vertices at most `distance` away from `v` that it may see, the nearest first.
    fn view(&self, around: &mut Around, v: u32, good: &[bool], distance: f32) -> View {
        let mut view = View::default();
        around.within(v, distance, |to, far| {
            // (the last vertex of a way that passes no good one is itself none, or `v`)
            let open = |e: &(u32, f32)| e.0 == v || !good[e.0 as usize];
            if good[to as usize] && self.steps.edges(to as usize).iter().any(open) {
                view.vertices.push(to);
                view.distances.push(far);
            }
        });
        view.known = vec![None; view.vertices.len()];
        view
    }
}

/// Each place's weighted mean of a column's values.
fn means(weights: &Weights, from: &[f32], double: bool) -> Vec<f32> {
    (0..weights.rows())
        .into_par_iter()
        .with_min_len(1 << 10)
        .map(|i| {
            let (mut sum, mut exact, mut all) = (0.0f32, 0.0f64, 0.0f32);
            for &(v, w) in weights.of(i) {
                let product = from[v as usize] * w;
                sum += product;
                exact += f64::from(product);
                all += w;
            }
            if all == 0.0 {
                0.0
            } else if double {
                (exact / f64::from(all)) as f32
            } else {
                sum / all
            }
        })
        .collect()
}

/// The good vertices around a bad one, in the order of their distances.
#[derive(Default)]
struct View {
    vertices: Vec<u32>,
    distances: Vec<f32>,
    /// Whether it sees each one: no good one stands in the way. None: not looked at yet.
    known: Vec<Option<bool>>,
    values: Vec<f32>,
}

impl View {
    /// The value on the straight line between the two that it sees with the steepest slope between them; None
    /// where there are no two.
    ///
    /// Whether one is seen takes a search: only the steepest pair's are looked at, then those of the next one.
    fn steepest(&mut self, from: &[f32], mut seen: impl FnMut(u32) -> bool) -> Option<f32> {
        self.values.clear();
        self.values
            .extend(self.vertices.iter().map(|&v| from[v as usize]));
        loop {
            // (from the nearer one to the farther; of equally steep ones the first)
            let mut best: Option<(f32, usize, usize)> = None;
            for a in (0..self.values.len()).filter(|&a| self.known[a] != Some(false)) {
                let (value, far) = (self.values[a], self.distances[a]);
                let others = self.values[a + 1..].iter().zip(&self.distances[a + 1..]);
                let mut least = best.map_or(-1.0, |b| b.0);
                for (i, (&other, &d)) in others.enumerate() {
                    let slope = (other - value).abs() / (far + d);
                    if slope > least && self.known[a + 1 + i] != Some(false) {
                        least = slope;
                        best = Some((slope, a, a + 1 + i));
                    }
                }
            }
            let (_, a, b) = best?;
            let mut both = true;
            for i in [a, b] {
                both &= *self.known[i].get_or_insert_with(|| seen(self.vertices[i]));
            }
            if both {
                let (x, y) = (self.values[a], self.values[b]);
                let (dx, dy) = (self.distances[a], self.distances[b]);
                return Some(x + (y - x) * dx / (dx + dy));
            }
        }
    }
}

/// How far the weights reach.
struct Reach {
    /// Times the nearest one's distance; None: as far as it can.
    times: Option<f32>,
    least: f32,
    /// No number: without an end, or, where it would be the reach itself, nowhere.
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
                times: Some(times),
                least: 0.0,
                most: f32::NAN,
            };
        }
        let most = if distance.is_nan() {
            f32::NAN
        } else {
            (2.0 * distance).max(2.0 * edge)
        };
        let ratio = pow(49.0, 1.0 / (f64::from(exponent) - 2.0)) as f32;
        Reach {
            times: (exponent > 2.0 && ratio < 100.0).then_some(ratio.max(1.1)),
            least: 1.5 * edge,
            most,
        }
    }

    /// For a vertex whose nearest good one is `d` away; no number: nothing is within it.
    fn of(&self, d: f32) -> f32 {
        let far = self.times.map_or(self.most, |t| t * d);
        let far = if far > self.most { self.most } else { far };
        if far < self.least { self.least } else { far }
    }
}

/// A search for the way over edges that keeps closest to a straight line in space.
///
/// The least cost with the straight way that is left decides which vertex comes next; the order in which the
/// parts of a cost are added, and the queue's own moves, decide between ways that cost the same, as on a mesh
/// with equal edges. Both were worked out from the official program's answers
/// (`validation/investigations/workbench-cleanroom/hidden.py`).
struct Straight {
    known: Vec<Reached>,
    now: u32,
    waiting: Queue,
}

/// How a vertex was reached.
#[derive(Clone, Copy, Default)]
struct Reached {
    cost: f32,
    /// From the straight line, and from its end.
    beside: f32,
    left: f32,
    /// The way there passes a good one.
    passes: bool,
    /// It was taken: its way stays.
    done: bool,
    /// The search it is of.
    round: u32,
}

impl Straight {
    fn new(vertices: usize) -> Straight {
        Straight {
            known: vec![Reached::default(); vertices],
            now: 0,
            waiting: Queue::new(vertices),
        }
    }

    /// Finds which of a view's vertices no good one hides where costs are no numbers (WB-27): the way is then
    /// what a list leaves. It begins with `from`; its head is taken, its last one takes the head's place, and
    /// neighbours that were not reached go to its end, each reached from the one taken.
    fn listed(&mut self, ground: &Ground, from: u32, good: &[bool], view: &mut View) {
        self.now += 1;
        let reached = |passes: bool, round: u32| Reached {
            passes,
            round,
            ..Reached::default()
        };
        self.known[from as usize] = reached(false, self.now);
        let mut list = vec![from];
        while !list.is_empty() {
            let v = list.swap_remove(0);
            let passes = self.known[v as usize].passes || (v != from && good[v as usize]);
            for &(next, _) in ground.steps.edges(v as usize) {
                if self.known[next as usize].round != self.now {
                    self.known[next as usize] = reached(passes, self.now);
                    list.push(next);
                }
            }
        }
        for (known, &v) in view.known.iter_mut().zip(&view.vertices) {
            let there = self.known[v as usize];
            *known = Some(there.round == self.now && !there.passes);
        }
    }

    /// Whether the way from `from` to `to` passes no good vertex.
    fn seen(&mut self, ground: &Ground, from: u32, to: u32, good: &[bool]) -> bool {
        let steps = &ground.steps;
        let last = steps.edges(to as usize);
        // (nothing is shorter than the edge between them, or as near to it)
        if !ground.corrected && last.iter().any(|&(v, _)| v == from) {
            return true;
        }
        let minus = |a: [f32; 3], b: [f32; 3]| -> [f32; 3] { std::array::from_fn(|k| a[k] - b[k]) };
        let dot = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
        let size = |a: [f32; 3]| dot(a, a).sqrt();
        let (a, b) = (ground.points[from as usize], ground.points[to as usize]);
        let line = minus(b, a);
        let length = size(line);
        let along = if length > 0.0 {
            line.map(|v| v / length)
        } else {
            line
        };
        let round = self.now + 1;
        self.now = round;
        let reach = |v: u32| {
            let p = ground.points[v as usize];
            let x = dot(minus(p, a), along).max(0.0).min(length);
            let place: [f32; 3] = std::array::from_fn(|k| a[k] + along[k] * x);
            Reached {
                beside: size(minus(p, place)),
                left: size(minus(b, p)) * ground.least,
                round,
                ..Reached::default()
            }
        };
        let each = 1.0 / ground.corrected_edge;
        self.waiting.clear();
        self.known[from as usize] = reach(from);
        self.waiting
            .put(self.known[from as usize].left, from as usize);
        while let Some((_, v)) = self.waiting.take() {
            self.known[v].done = true;
            let here = self.known[v];
            if v == to as usize {
                return !here.passes;
            }
            let passes = here.passes || (v != from as usize && good[v]);
            for &(next, length) in steps.edges(v) {
                if length.is_nan() {
                    continue;
                }
                let known = &mut self.known[next as usize];
                let first = known.round != round;
                if first {
                    *known = reach(next);
                } else if known.done {
                    continue;
                }
                let cost =
                    (here.cost + length) + length * (here.beside + known.beside) * 0.5 * each;
                if first || cost < known.cost {
                    known.cost = cost;
                    known.passes = passes;
                    self.waiting.put(cost + known.left, next as usize);
                }
            }
        }
        false
    }
}
