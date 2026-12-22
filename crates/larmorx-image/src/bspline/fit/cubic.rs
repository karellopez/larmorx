// SPDX-License-Identifier: Apache-2.0
//! The fit of a cubic lattice in three dimensions, N4's case, arranged for the processor: the same
//! float operations in the same order for every control point as the parent module's general
//! loops, so the same bits.
//!
//! A task owns the control points of one index along the second axis and one along the third. It
//! goes through the rows of the grid that reach them: a point's four contributions along the
//! first axis are computed for the whole row, many points at a time, then added to the control
//! points in the points' order. The weights of the first two axes are multiplied once for all
//! the rows that share them. What a point's value is multiplied by is kept between fits, where the
//! caller's memory allows it (256 bytes a point), in the order in which each task reads it;
//! computing it again takes about half as long again as reading it.
//!
//! The grid's voxels that are no points take part with the value 0: they add +0, which leaves
//! every sum as it is, because a sum that starts at +0 is never -0.

use std::borrow::Cow;
use std::ops::Range;

use rayon::prelude::*;

use super::{AxisTable, GridFitPlan};

/// What the loops keep of the points between two fits.
pub(super) struct Dense {
    /// The part of each row of the grid from its first point to its last.
    rows: Vec<Range<u32>>,
    /// The points' weights on the grid (0 where there is no point); none when all are 1.
    weights: Option<Vec<f32>>,
    /// `Σ B²` on the grid (1 where there is no point).
    squares: Vec<f32>,
    /// The first axis: where each run of voxels that reach the same control points starts, and the
    /// first of those.
    runs: Vec<(usize, usize)>,
    /// The first axis's weights, neighbour by neighbour.
    along: [Vec<f64>; 4],
    /// Each task's factors `B³·w / Σ B²`, row after row, the four of a voxel together; none when
    /// they need more memory than allowed.
    factors: Option<Vec<Vec<[f32; 4]>>>,
}

/// What a row of points adds to the control points it reaches: `t` the products of the weights
/// there, replaced by the contributions.
trait Term: Sync {
    fn row(&self, voxels: Range<usize>, t: &mut [f32]);
}

/// `ω`: `w·B²`.
struct Omega<'a> {
    weights: Option<&'a [f32]>,
}

impl Term for Omega<'_> {
    #[inline]
    fn row(&self, voxels: Range<usize>, t: &mut [f32]) {
        match self.weights {
            None => t.iter_mut().for_each(|t| *t = *t * *t),
            Some(w) => {
                for (t, &w) in t.iter_mut().zip(&w[voxels]) {
                    *t = w * *t * *t;
                }
            }
        }
    }
}

/// `δ`: `v · B³·w / Σ B²`.
struct Delta<'a> {
    values: &'a [f32],
    weights: Option<&'a [f32]>,
    squares: &'a [f32],
}

impl Term for Delta<'_> {
    #[inline]
    fn row(&self, voxels: Range<usize>, t: &mut [f32]) {
        let (v, s) = (&self.values[voxels.clone()], &self.squares[voxels.clone()]);
        let points = t.iter_mut().zip(v).zip(s);
        match self.weights {
            None => {
                for ((t, &v), &s) in points {
                    *t = v * (*t * *t * *t / s);
                }
            }
            Some(w) => {
                for (((t, &v), &s), &w) in points.zip(&w[voxels]) {
                    *t = v * (*t * *t * *t * w / s);
                }
            }
        }
    }
}

impl Dense {
    /// Prepares the loops, or none for a fit that is not theirs (another dimension or order).
    /// The factors are kept when they need `budget` bytes at most.
    pub(super) fn new(plan: &GridFitPlan<'_>, budget: usize) -> Option<Dense> {
        if plan.d != 3 || plan.n != 4 {
            return None;
        }
        let nx = plan.grid_size[0];
        let count: usize = plan.grid_size.iter().product();
        let rows = plan
            .slab_start
            .windows(2)
            .enumerate()
            .map(|(r, ends)| {
                let points = &plan.voxels[ends[0]..ends[1]];
                match (points.first(), points.last()) {
                    (Some(a), Some(b)) => (a - r * nx) as u32..(b - r * nx + 1) as u32,
                    _ => 0..0,
                }
            })
            .collect();
        let uniform = plan.weights.iter().all(|&w| w == 1.0);
        let table = &plan.tables[0];
        let along = std::array::from_fn(|k| {
            let weights = table.weights.iter().skip(k).step_by(4);
            weights.map(|&w| f64::from(w as f32)).collect()
        });
        let mut runs: Vec<(usize, usize)> = Vec::new();
        for (x, &first) in table.first.iter().enumerate() {
            if runs.last().is_none_or(|r| r.1 != first as usize) {
                runs.push((x, first as usize));
            }
        }
        let mut dense = Dense {
            rows,
            weights: (!uniform).then(|| on_grid(plan.voxels, &plan.weights, count).into_owned()),
            squares: Vec::new(),
            runs,
            along,
            factors: None,
        };
        dense.squares = dense.squares(plan);
        let voxels: usize = dense.rows.iter().map(ExactSizeIterator::len).sum();
        if voxels.saturating_mul(plan.nn * size_of::<f32>()) <= budget {
            dense.factors = Some(dense.all_factors(plan, count));
        }
        Some(dense)
    }

    #[cfg(test)]
    pub(super) fn keeps_factors(&self) -> bool {
        self.factors.is_some()
    }

    /// `Σ B²` of every point: a row's points side by side, neighbour after neighbour.
    fn squares(&self, plan: &GridFitPlan<'_>) -> Vec<f32> {
        let [nx, ny] = [plan.grid_size[0], plan.grid_size[1]];
        let mut out = vec![1f32; nx * self.rows.len()];
        let used: Vec<bool> = if plan.voxels.len() == out.len() {
            Vec::new()
        } else {
            let mut used = vec![false; out.len()];
            plan.voxels.iter().for_each(|&v| used[v] = true);
            used
        };
        out.par_chunks_mut(nx)
            .enumerate()
            .with_min_len(16)
            .for_each(|(r, sums)| {
                if self.rows[r].is_empty() {
                    return;
                }
                sums.fill(0.0);
                let [second, third] = [(1, r % ny), (2, r / ny)]
                    .map(|(axis, at)| &plan.tables[axis].weights[4 * at..4 * at + 4]);
                for &wz in third {
                    for &wy in second {
                        for first in &self.along {
                            for (s, &b) in sums.iter_mut().zip(first) {
                                let b = f64::from((b * wy) as f32);
                                let b = (b * wz) as f32;
                                *s += b * b;
                            }
                        }
                    }
                }
                if let Some(used) = used.get(r * nx..(r + 1) * nx) {
                    let unused = sums.iter_mut().zip(used).filter(|(_, used)| !**used);
                    unused.for_each(|(s, _)| *s = 1.0);
                }
            });
        out
    }

    /// `ω` of every control point.
    pub(super) fn omega(&self, plan: &GridFitPlan<'_>) -> Vec<f32> {
        if self.weights.is_none() && plan.voxels.len() != self.squares.len() {
            // the voxels that are no points have the weight 0
            let ones = vec![1f32; plan.voxels.len()];
            let weights = on_grid(plan.voxels, &ones, self.squares.len());
            return self.sums(
                plan,
                &Omega {
                    weights: Some(&weights),
                },
            );
        }
        let weights = self.weights.as_deref();
        self.sums(plan, &Omega { weights })
    }

    /// The factors of a point's value, for every task.
    fn all_factors(&self, plan: &GridFitPlan<'_>, count: usize) -> Vec<Vec<[f32; 4]>> {
        // (the contribution of the value 1)
        let ones = vec![1f32; count];
        let term = Delta {
            values: &ones,
            weights: self.weights.as_deref(),
            squares: &self.squares,
        };
        let [_, n1, n2] = [0, 1, 2].map(|a| plan.control_points[a]);
        let tasks = (0..n1 * n2).into_par_iter();
        tasks
            .map(|task| {
                let mut factors = Vec::new();
                self.compute(plan, &term, [task % n1, task / n1], |terms, _| {
                    let [a, b, c, d] = neighbours(terms);
                    factors.extend((0..a.len()).map(|x| [a[x], b[x], c[x], d[x]]));
                });
                factors
            })
            .collect()
    }

    /// `δ` of every control point for these values of the points.
    pub(super) fn delta(&self, plan: &GridFitPlan<'_>, values: &[f32]) -> Vec<f32> {
        let values = on_grid(plan.voxels, values, self.squares.len());
        let Some(factors) = &self.factors else {
            let term = Delta {
                values: &values,
                weights: self.weights.as_deref(),
                squares: &self.squares,
            };
            return self.sums(plan, &term);
        };
        let nx = plan.grid_size[0];
        for_each_task(plan, |task, c, sums| {
            let mut left = &factors[task][..];
            for (row, _, _) in self.rows_of(plan, c) {
                let points = self.points(row);
                let (factors, after) = left.split_at(points.len());
                left = after;
                let values = &values[row * nx..(row + 1) * nx];
                for (run, first) in self.runs_in(points.clone()) {
                    let sums = &mut sums[first..first + 4];
                    let mut sum = [sums[0], sums[1], sums[2], sums[3]];
                    let factors = &factors[run.start - points.start..run.end - points.start];
                    for (&v, f) in values[run].iter().zip(factors) {
                        for (s, f) in sum.iter_mut().zip(f) {
                            *s += v * f;
                        }
                    }
                    sums.copy_from_slice(&sum);
                }
            }
        })
    }

    /// The sum of a term over the points that reach each control point, in the points' order.
    fn sums<T: Term>(&self, plan: &GridFitPlan<'_>, term: &T) -> Vec<f32> {
        for_each_task(plan, |_, c, sums| {
            self.compute(plan, term, c, |terms, points| {
                let [a, b, c, d] = neighbours(terms);
                for (run, first) in self.runs_in(points.clone()) {
                    let sums = &mut sums[first..first + 4];
                    let run = run.start - points.start..run.end - points.start;
                    let [a, b, c, d] = [a, b, c, d].map(|v| &v[run.clone()]);
                    let mut sum = [sums[0], sums[1], sums[2], sums[3]];
                    for (((a, b), c), d) in a.iter().zip(b).zip(c).zip(d) {
                        sum[0] += a;
                        sum[1] += b;
                        sum[2] += c;
                        sum[3] += d;
                    }
                    sums.copy_from_slice(&sum);
                }
            });
        })
    }

    /// The points of a row of the grid: the voxels from its first one to its last.
    fn points(&self, row: usize) -> Range<usize> {
        self.rows[row].start as usize..self.rows[row].end as usize
    }

    /// The rows with points that reach the control points of the indices `c` of the last two axes,
    /// in the grid's order: each one's number, its place among the rows of its slice, and the third
    /// axis's weight there.
    fn rows_of<'p>(
        &'p self,
        plan: &'p GridFitPlan<'_>,
        c: [usize; 2],
    ) -> impl Iterator<Item = (usize, usize, f64)> + 'p {
        let ny = plan.grid_size[1];
        let ys = reach(&plan.tables[1], c[0]);
        reach(&plan.tables[2], c[1]).flat_map(move |z| {
            let wz = weight(&plan.tables[2], z, c[1]);
            let rows = ys
                .clone()
                .enumerate()
                .map(move |(k, y)| (y + ny * z, k, wz));
            rows.filter(|&(row, ..)| !self.rows[row].is_empty())
        })
    }

    /// The parts of a row that reach the same control points, with the first of those.
    fn runs_in(&self, points: Range<usize>) -> impl Iterator<Item = (Range<usize>, usize)> + '_ {
        let ends = self.runs.iter().skip(1).map(|r| r.0).chain([usize::MAX]);
        self.runs
            .iter()
            .zip(ends)
            .map(move |(&(from, first), to)| (from.max(points.start)..to.min(points.end), first))
            .filter(|(run, _)| !run.is_empty())
    }

    /// Computes a term for each row of a task: `each` gets the four neighbours' values for the row's
    /// points, one neighbour after the other, and the points.
    fn compute<T: Term>(
        &self,
        plan: &GridFitPlan<'_>,
        term: &T,
        c: [usize; 2],
        mut each: impl FnMut(&[f32], Range<usize>),
    ) {
        let nx = plan.grid_size[0];
        // the products of the first two axes' weights: for each row, neighbour by neighbour
        let ys = reach(&plan.tables[1], c[0]);
        let mut products = Vec::with_capacity(ys.len() * 4 * nx);
        for y in ys {
            let wy = weight(&plan.tables[1], y, c[0]);
            for along in &self.along {
                products.extend(along.iter().map(|w| f64::from((w * wy) as f32)));
            }
        }
        let mut terms = vec![0f32; 4 * nx];
        for (row, k, wz) in self.rows_of(plan, c) {
            let points = self.points(row);
            let terms = &mut terms[..4 * points.len()];
            let products = products[4 * nx * k..][..4 * nx].chunks_exact(nx);
            for (terms, products) in terms.chunks_exact_mut(points.len()).zip(products) {
                for (t, b) in terms.iter_mut().zip(&products[points.clone()]) {
                    *t = (b * wz) as f32;
                }
                term.row(row * nx + points.start..row * nx + points.end, terms);
            }
            each(terms, points);
        }
    }
}

/// Runs a task for every pair of control-point indices of the last two axes, given its number, the
/// pair and the control points of the first axis there: every control point's sum.
fn for_each_task(
    plan: &GridFitPlan<'_>,
    task: impl Fn(usize, [usize; 2], &mut [f32]) + Sync,
) -> Vec<f32> {
    let [n0, n1] = [plan.control_points[0], plan.control_points[1]];
    let mut out = vec![0f32; plan.control_points.iter().product()];
    out.par_chunks_mut(n0)
        .enumerate()
        .for_each(|(k, sums)| task(k, [k % n1, k / n1], sums));
    out
}

/// A row's values split by neighbour.
fn neighbours(terms: &[f32]) -> [&[f32]; 4] {
    let (a, rest) = terms.split_at(terms.len() / 4);
    let (b, rest) = rest.split_at(a.len());
    let (c, d) = rest.split_at(a.len());
    [a, b, c, d]
}

/// The weight of the control point of index `c` at a coordinate that reaches it.
fn weight(table: &AxisTable, at: usize, c: usize) -> f64 {
    table.weights[4 * at + c - table.first[at] as usize]
}

/// The grid coordinates whose points reach the control points of index `c` of an axis.
fn reach(table: &AxisTable, c: usize) -> Range<usize> {
    let from = table.first.partition_point(|&b| b as usize + 3 < c);
    from..table.first.partition_point(|&b| b as usize <= c)
}

/// The points' values on the whole grid, 0 where there is no point.
fn on_grid<'a>(voxels: &[usize], values: &'a [f32], count: usize) -> Cow<'a, [f32]> {
    if values.len() == count {
        return Cow::Borrowed(values);
    }
    let mut out = vec![0f32; count];
    for (&v, &value) in voxels.iter().zip(values) {
        out[v] = value;
    }
    Cow::Owned(out)
}
