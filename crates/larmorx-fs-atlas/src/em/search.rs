// SPDX-License-Identifier: Apache-2.0
//! The search (`specs/freesurfer-mri-em-register.md` §4.6): FreeSurfer's candidates, since the path
//! they make decides which of several nearly equal maxima the registration ends in; how the best of
//! them is found is this program's own.
//!
//! A scan is decided in two looks. The first scores every candidate in whole numbers from places in
//! double precision ([`super::criterion`]) and keeps the few whose sums are within a margin of the
//! best; the second scores those as FreeSurfer does, in single precision ([`Single`]), and takes the
//! largest, the earliest among equal ones. So two candidates that differ by the last digits are told
//! apart as FreeSurfer tells them.

use std::sync::Mutex;
use std::sync::atomic::{AtomicI64, AtomicUsize, Ordering};

use rayon::prelude::*;

use super::affine::{self, Mat, single};
use super::cli::Rows;
use super::criterion::{Best, Bricks, Columns, Grid, Group, Room, Single, Voxel};
use super::samples::Samples;

/// A search's samples and image.
pub struct Search<'a, V> {
    columns: Columns,
    exact: Single,
    grid: Grid<'a, V>,
    bricks: Bricks<V>,
    /// The point the scales and rotations leave where it is (§4.6: the centre of the atlas).
    origin: [f64; 3],
}

/// The grids of one scan of the nine-parameter search, each from its smallest to its largest value.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ranges {
    pub scale: (f64, f64),
    pub angle: (f64, f64),
    pub shift: (f64, f64),
    pub scale_steps: i32,
    pub angle_steps: i32,
    pub shift_steps: i32,
}

impl Ranges {
    /// Every range halved around its middle, for the next scan.
    pub fn halved(&self) -> Ranges {
        Ranges {
            scale: halved(self.scale),
            angle: halved(self.angle),
            shift: halved(self.shift),
            ..*self
        }
    }
}

/// A range halved around its middle.
pub fn halved((lo, hi): (f64, f64)) -> (f64, f64) {
    let (middle, quarter) = ((hi + lo) / 2.0, (hi - lo) / 4.0);
    (middle - quarter, middle + quarter)
}

/// The values of a grid of `steps` from `lo` to `hi`: `lo`, and the step added while the sum is not
/// above `hi` (so a rounding may leave the last one out); a range of nothing is its end alone. The
/// ends and the step are in single precision, the sums in double (observed in the last digits of
/// FreeSurfer's transforms, with steps that are no binary fractions of the range).
fn values(lo: f64, hi: f64, steps: i32) -> Vec<f64> {
    let (lo, hi) = (f64::from(lo as f32), f64::from(hi as f32));
    let step = f64::from(((hi - lo) / f64::from(steps - 1)) as f32);
    if step.abs() < f64::from(f32::EPSILON) {
        return vec![hi];
    }
    let (mut out, mut v) = (Vec::new(), lo);
    while v <= hi && out.len() < steps.max(1) as usize {
        out.push(v);
        v += step;
    }
    out
}

/// The transforms of a scan looked at to order the samples.
const PROBES: usize = 48;
/// The pairs of scales and angles scored together.
const TOGETHER: usize = 32;

impl<'a, V: Voxel> Search<'a, V> {
    /// A search over `samples` of an atlas with a prior point every `spacing` voxels, their scores
    /// clamped at `-clamp`; `whole` tells whether the volume holds whole numbers only.
    pub fn new(
        samples: &Samples,
        spacing: f64,
        clamp: f64,
        whole: bool,
        grid: Grid<'a, V>,
        origin: [f64; 3],
    ) -> Search<'a, V> {
        Search {
            columns: Columns::new(samples, spacing, clamp, whole),
            exact: Single::new(samples, spacing, clamp),
            grid,
            bricks: Bricks::new(grid),
            origin,
        }
    }

    /// The criterion of the transform `l` (input voxels to atlas voxels).
    pub fn value(&self, l: &Rows) -> f32 {
        single::inverse(l).map_or(f32::NEG_INFINITY, |m| self.exact.value(self.grid, &m))
    }

    /// One round of the translation search: the translations of `steps` steps over `range` on each
    /// axis before `l`; the best, if better than `l` (whose criterion is `now`), with the transform it
    /// gives and its criterion.
    pub fn translate(
        &self,
        l: &Rows,
        range: (f64, f64),
        steps: i32,
        now: f32,
    ) -> Option<([f64; 3], Rows, f32)> {
        // (the step in single precision: observed in the last digits of FreeSurfer's translations)
        let step = f64::from(((range.1 - range.0) / f64::from(steps)) as f32);
        let grid: Vec<f64> = (0..=steps).map(|i| range.0 + f64::from(i) * step).collect();
        let m = affine::inverse(&affine::wide(l))?;
        let n = grid.len();
        let shift = |o: usize| [o / n / n, o / n % n, o % n].map(|i| grid[i]);
        let near = self.race(n, l, &self.columns, |i, best, margin, room, found| {
            // a plane of the search's outermost axis
            let first = i * n * n;
            let moves: Vec<[f64; 3]> = (first..first + n * n).map(shift).collect();
            let group = Group {
                inverse: m,
                first: first as u32,
            };
            let volume = (self.grid, &self.bricks);
            self.columns
                .scan(volume, &[group], &moves, best, margin, room, found);
        });
        let make = |o: usize| single::mul(&single::translation(shift(o)), l);
        self.decide(near, now, make)
            .map(|(o, l, v)| (shift(o), l, v))
    }

    /// One scan of the nine-parameter search around `l` (whose criterion is `now`): the best
    /// candidate, if better than `l`, with its criterion.
    pub fn scan(&self, l: &Rows, r: &Ranges, now: f32) -> Option<(Rows, f32)> {
        let scale = values(r.scale.0, r.scale.1, r.scale_steps);
        // (one step of angles is no turn)
        let angle = if r.angle_steps > 1 {
            values(r.angle.0, r.angle.1, r.angle_steps)
        } else {
            vec![0.0]
        };
        let shift = values(r.shift.0, r.shift.1, r.shift_steps);
        let (ns, na) = (scale.len(), angle.len());
        let o = self.origin;
        let scales: Vec<Rows> = triples(ns)
            .map(|t| single::about(o, &single::scales(t.map(|i| scale[i]))))
            .collect();
        let turns: Vec<Rows> = triples(na)
            .map(|t| single::about(o, &single::rotation(t.map(|i| angle[i]))))
            .collect();
        let moves: Vec<[f64; 3]> = triples(shift.len()).map(|t| t.map(|i| shift[i])).collect();
        let place = |o: usize| {
            let (pair, k) = (o / moves.len(), o % moves.len());
            (pair / turns.len(), pair % turns.len(), k)
        };
        // the pairs of scales and angles, those near the middle of the grids first: the best sum rises
        // early, and the others end sooner
        let away = |i: usize, n: usize| -> i64 {
            let one = |v: usize| (2 * v as i64 + 1 - n as i64).pow(2);
            one(i / n / n) + one(i / n % n) + one(i % n)
        };
        let mut pairs: Vec<(usize, usize)> = (0..scales.len())
            .flat_map(|s| (0..turns.len()).map(move |t| (s, t)))
            .collect();
        pairs.sort_by_key(|&(s, t)| away(s, ns) + away(t, na));
        let before = affine::wide(l);
        let inverse = |(s, t): (usize, usize)| -> Option<Mat> {
            let turned = affine::mul(&affine::wide(&turns[t]), &before);
            affine::inverse(&affine::mul(&affine::wide(&scales[s]), &turned))
        };
        // the samples in the order of what they lose, seen from some of the candidates
        let step = (pairs.len() / PROBES).max(1);
        let probes: Vec<Mat> = pairs
            .iter()
            .step_by(step)
            .filter_map(|&p| inverse(p))
            .collect();
        let columns = self.columns.sorted(self.grid, &probes);
        let parts: Vec<&[(usize, usize)]> = pairs.chunks(TOGETHER).collect();
        let near = self.race(parts.len(), l, &columns, |i, best, margin, room, found| {
            let groups: Vec<Group> = parts[i]
                .iter()
                .filter_map(|&(s, t)| {
                    let first = (s * turns.len() + t) * moves.len();
                    inverse((s, t)).map(|inverse| Group {
                        inverse,
                        first: first as u32,
                    })
                })
                .collect();
            let volume = (self.grid, &self.bricks);
            columns.scan(volume, &groups, &moves, best, margin, room, found);
        });
        let make = |o: usize| {
            let (s, t, k) = place(o);
            let turned = single::mul(&single::mul(&scales[s], &turns[t]), l);
            single::mul(&single::translation(moves[k]), &turned)
        };
        self.decide(near, now, make).map(|(_, l, v)| (l, v))
    }

    /// The candidates of `n` pieces of work whose sums are within the margin of the best one (or of
    /// `l`'s), over the threads: the same for any count of them.
    fn race<F>(&self, n: usize, l: &Rows, columns: &Columns, work: F) -> Vec<Best>
    where
        F: Fn(usize, &AtomicI64, i64, &mut Room, &mut Vec<Best>) + Sync,
    {
        let margin = columns.margin();
        let start = affine::inverse(&affine::wide(l))
            .map_or(i64::MIN / 2, |m| self.columns.sum(self.grid, &m));
        let best = AtomicI64::new(start);
        let next = AtomicUsize::new(0);
        let all: Mutex<Vec<Best>> = Mutex::new(Vec::new());
        rayon::scope(|s| {
            for _ in 0..rayon::current_num_threads().min(n) {
                s.spawn(|_| {
                    let mut room = Room::default();
                    let mut found = Vec::new();
                    loop {
                        let i = next.fetch_add(1, Ordering::Relaxed);
                        if i >= n {
                            break;
                        }
                        work(i, &best, margin, &mut room, &mut found);
                    }
                    let mut all = all.lock().unwrap_or_else(|e| e.into_inner());
                    all.append(&mut found);
                });
            }
        });
        let mut all = all.into_inner().unwrap_or_else(|e| e.into_inner());
        let least = best.into_inner() - margin;
        all.retain(|b| b.0 >= least);
        all.sort_unstable_by_key(|b| b.1);
        all
    }

    /// The best of the candidates `near` in single precision: the largest criterion above `now`, the
    /// earliest among equal ones, with its transform.
    fn decide<F>(&self, near: Vec<Best>, now: f32, make: F) -> Option<(usize, Rows, f32)>
    where
        F: Fn(usize) -> Rows + Sync,
    {
        let values: Vec<f32> = near
            .par_iter()
            .map(|b| self.value(&make(b.1 as usize)))
            .collect();
        let mut best: Option<(usize, f32)> = None;
        for (b, v) in near.iter().zip(values) {
            if v > best.map_or(now, |b| b.1) {
                best = Some((b.1 as usize, v));
            }
        }
        if crate::diag::switch("LARMORX_EMREG_WINNERS").is_some() {
            eprintln!("NEAR {} BEST {best:?} FROM {now}", near.len());
        }
        best.map(|(o, v)| (o, make(o), v))
    }
}

/// The triples of 0 to `n - 1`, the last one innermost.
fn triples(n: usize) -> impl Iterator<Item = [usize; 3]> {
    (0..n * n * n).map(move |i| [i / n / n, i / n % n, i % n])
}
