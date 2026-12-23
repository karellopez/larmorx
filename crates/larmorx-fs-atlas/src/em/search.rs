// SPDX-License-Identifier: Apache-2.0
//! The search (`specs/freesurfer-mri-em-register.md` §4.6): FreeSurfer's candidates, since the path
//! they make decides which of several nearly equal maxima the registration ends in; how the best of
//! them is found is this program's own ([`super::criterion`]).

use std::sync::Mutex;
use std::sync::atomic::{AtomicI64, AtomicUsize, Ordering};

use super::affine::{self, Mat};
use super::cli::Rows;
use super::criterion::{Best, Columns, Grid, Room, Shift, better};

/// A search's samples and image.
pub struct Search<'a, V> {
    pub columns: Columns,
    pub grid: Grid<'a, V>,
    /// The point the scales and rotations leave where it is (§4.6: the centre of the atlas).
    pub origin: [f64; 3],
}

/// The grids of one scan of the nine-parameter search, each from its smallest to its largest value.
#[derive(Clone, Copy, Debug)]
pub struct Ranges {
    pub scale: (f64, f64),
    pub angle: (f64, f64),
    pub shift: (f64, f64),
    pub scale_steps: i32,
    pub angle_steps: i32,
    pub shift_steps: i32,
}

/// The values of a grid of `steps` from `lo` to `hi`.
fn values(lo: f64, hi: f64, steps: i32) -> Vec<f64> {
    let step = if steps > 1 {
        (hi - lo) / f64::from(steps - 1)
    } else {
        0.0
    };
    if step.abs() < f64::from(f32::EPSILON) {
        return vec![hi];
    }
    (0..steps).map(|i| lo + f64::from(i) * step).collect()
}

/// A range halved around its middle.
fn halved((lo, hi): (f64, f64)) -> (f64, f64) {
    let (middle, quarter) = ((hi + lo) / 2.0, (hi - lo) / 4.0);
    (middle - quarter, middle + quarter)
}

/// The scan's number of transforms looked at to order the samples.
const PROBES: usize = 48;

impl<V: Copy + Into<f32> + Sync> Search<'_, V> {
    /// The sum of the transform `l` (input voxels to atlas voxels).
    pub fn sum(&self, l: &Rows) -> i64 {
        affine::inverse(&affine::wide(l)).map_or(i64::MIN / 2, |m| self.columns.sum(self.grid, &m))
    }

    /// The criterion of the transform `l`.
    pub fn value(&self, l: &Rows) -> f64 {
        self.columns.value(self.sum(l))
    }

    /// One round of the translation search: the translations of `steps` steps over `lo` to `hi` on
    /// each axis before `l`; the best, if better than `l`.
    pub fn translate(&self, l: &Rows, (lo, hi): (f64, f64), steps: i32) -> Option<([f64; 3], i64)> {
        let grid = values(lo, hi, steps + 1);
        let m = affine::inverse(&affine::wide(l))?;
        let n = grid.len();
        // the planes of the search's outermost axis, each one piece of work
        let plane = |i: usize| -> Vec<Shift> {
            let mut out = Vec::with_capacity(n * n);
            for j in 0..n {
                for k in 0..n {
                    out.push(Shift {
                        offset: moved(&m, [grid[i], grid[j], grid[k]]),
                        order: ((i * n + j) * n + k) as u32,
                    });
                }
            }
            out
        };
        let start = self.sum(l);
        let found = self.race(
            n,
            start,
            |i, columns, best, room| columns.scan(self.grid, &m, &plane(i), best, room),
            &[],
        );
        found.map(|(sum, order)| {
            let o = order as usize;
            ([grid[o / n / n], grid[o / n % n], grid[o % n]], sum)
        })
    }

    /// One scan of the nine-parameter search around `l`: the best candidate, if better than `l`.
    pub fn scan(&self, l: &Rows, r: &Ranges) -> Option<(Rows, i64)> {
        let scale = values(r.scale.0, r.scale.1, r.scale_steps);
        let angle = values(r.angle.0, r.angle.1, r.angle_steps);
        let shift = values(r.shift.0, r.shift.1, r.shift_steps);
        let (ns, na, nt) = (scale.len(), angle.len(), shift.len());
        let wide = affine::wide(l);
        let o = self.origin;
        let scales: Vec<Mat> = triples(ns)
            .map(|t| affine::about(o, &affine::scales(t.map(|i| scale[i]))))
            .collect();
        let turned: Vec<Mat> = triples(na)
            .map(|t| {
                let turn = affine::rotation(t.map(|i| angle[i]));
                affine::mul(&affine::about(o, &turn), &wide)
            })
            .collect();
        let moves: Vec<[f64; 3]> = triples(nt).map(|t| t.map(|i| shift[i])).collect();
        // the pairs of scales and angles, those near the middle of the grids first
        let away = |i: usize, n: usize| {
            [i / n / n, i / n % n, i % n]
                .map(|v| (2 * v as i64 + 1 - n as i64).pow(2))
                .iter()
                .sum::<i64>()
        };
        let mut pairs: Vec<(u32, u32)> = (0..scales.len() as u32)
            .flat_map(|s| (0..turned.len() as u32).map(move |t| (s, t)))
            .collect();
        pairs.sort_by_key(|&(s, t)| away(s as usize, ns) + away(t as usize, na));
        let transform = |(s, t): (u32, u32)| affine::mul(&scales[s as usize], &turned[t as usize]);
        // the samples in the order of what they lose, seen from some of the candidates
        let step = (pairs.len() / PROBES).max(1);
        let probes: Vec<Mat> = pairs
            .iter()
            .step_by(step)
            .filter_map(|&p| affine::inverse(&transform(p)))
            .collect();
        let start = self.sum(l);
        let found = self.race(
            pairs.len(),
            start,
            |i, columns, best, room| {
                let (s, t) = pairs[i];
                let m = affine::inverse(&transform((s, t)))?;
                let first = (s as usize * turned.len() + t as usize) * moves.len();
                let mut shifts = [Shift {
                    offset: [0.0; 3],
                    order: 0,
                }; 27];
                let mut best_here: Option<Best> = None;
                for (k, part) in moves.chunks(27).enumerate() {
                    for (j, (s, t)) in shifts.iter_mut().zip(part).enumerate() {
                        *s = Shift {
                            offset: moved(&m, *t),
                            order: (first + 27 * k + j) as u32,
                        };
                    }
                    let b = columns.scan(self.grid, &m, &shifts[..part.len()], best, room);
                    best_here = [best_here, b].into_iter().flatten().reduce(better);
                }
                best_here
            },
            &probes,
        );
        found.map(|(sum, order)| {
            let (pair, k) = (order as usize / moves.len(), order as usize % moves.len());
            let (s, t) = (pair / turned.len(), pair % turned.len());
            let m = affine::mul(
                &affine::translation(moves[k]),
                &transform((s as u32, t as u32)),
            );
            (affine::narrow(&m), sum)
        })
    }

    /// The best of `n` pieces of work over the threads, better than `start`: the largest sum, the
    /// earliest candidate among equal ones, whichever thread found it.
    fn race<F>(&self, n: usize, start: i64, work: F, probes: &[Mat]) -> Option<Best>
    where
        F: Fn(usize, &Columns, &AtomicI64, &mut Room) -> Option<Best> + Sync,
    {
        let sorted;
        let columns = if probes.is_empty() {
            &self.columns
        } else {
            sorted = self.columns.sorted(self.grid, probes);
            &sorted
        };
        // (only a strictly better candidate replaces the start)
        let best = AtomicI64::new(start.saturating_add(1));
        let next = AtomicUsize::new(0);
        let all: Mutex<Option<Best>> = Mutex::new(None);
        rayon::scope(|s| {
            for _ in 0..rayon::current_num_threads().min(n) {
                s.spawn(|_| {
                    let mut room = Room::default();
                    let mut mine: Option<Best> = None;
                    loop {
                        let i = next.fetch_add(1, Ordering::Relaxed);
                        if i >= n {
                            break;
                        }
                        let b = work(i, columns, &best, &mut room);
                        mine = [mine, b].into_iter().flatten().reduce(better);
                    }
                    let mut all = all.lock().unwrap_or_else(|e| e.into_inner());
                    *all = [*all, mine].into_iter().flatten().reduce(better);
                });
            }
        });
        all.into_inner().unwrap_or_else(|e| e.into_inner())
    }
}

/// The triples of 0 to `n - 1`, the last one innermost.
fn triples(n: usize) -> impl Iterator<Item = [usize; 3]> {
    (0..n * n * n).map(move |i| [i / n / n, i / n % n, i % n])
}

/// What the inverse transform `m` makes of a translation by `t` before it: `-m t`.
fn moved(m: &Mat, t: [f64; 3]) -> [f64; 3] {
    [0, 1, 2].map(|a| -(m[a][0] * t[0] + m[a][1] * t[1] + m[a][2] * t[2]))
}

/// The halving of every range between two scans.
impl Ranges {
    pub fn halved(&self) -> Ranges {
        Ranges {
            scale: halved(self.scale),
            angle: halved(self.angle),
            shift: halved(self.shift),
            ..*self
        }
    }
}

/// The halving of the translation search's range.
pub fn halve(range: (f64, f64)) -> (f64, f64) {
    halved(range)
}
