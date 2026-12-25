// SPDX-License-Identifier: Apache-2.0
//! The descent (`specs/freesurfer-mris-sphere.md` §4.5, §4.8): from smooth movements to detailed ones, each step along the averaged pull
//! as far as the energy falls.
//!
//! **Looks are what a step costs**: one pass over every pair of neighbours each. FreeSurfer takes ten a step: the powers of ten of a
//! millimetre up to 12 mm, half and one and a half times the best of them, the lowest point of a parabola, and the energy twice more.
//! Here a look at the new place gives the energy and the next pull at once, a pull goes about as far as the one before it, and two more
//! looks give the parabola: three a step. Only the first step of an integration, or one whose energy is no parabola, asks for the
//! powers of ten, beginning with the last one that was right.
//!
//! **FreeSurfer's own search** ([`Search::Tens`]) serves where the folds are taken out at last, and for `mris_register`. It fits its
//! parabola in single precision, where three steps of a tenth of a millimetre and their energies are too much for a float: the lowest
//! point it finds is off by chance, long and short steps follow each other, and that spreads folds faster than the exact lowest point
//! does. With the exact one the faces' areas end further from the original ones than FreeSurfer's do
//! (`validation/investigations/freesurfer-cleanroom-surfaces/README.md`).

use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::average::BLOCK;
use larmorx_fs_surf::globe::{Globe, Weights, along, unit};
use larmorx_fs_surf::shape::Four;
use larmorx_fs_surf::threads::{each, pieces};

use crate::mris_inflate::line::lowest_of;

/// The shortest and the longest way looked at, mm on average over the vertices.
const NEAREST: f64 = 0.0001;
const FARTHEST: f64 = 12.2;
/// The shortest power of ten FreeSurfer looks at.
const SHORTEST: f64 = 0.001;

/// The averages a sweep begins with, a quarter of them each time, then none.
pub(crate) fn levels(from: i32) -> impl Iterator<Item = i32> {
    std::iter::successors(Some(from.max(0)), |&c| (c > 0).then_some(c / 4))
}

/// How an integration moves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum By {
    /// As far along the pull as the energy falls.
    Line,
    /// By the pull and what is left of the last step.
    Momentum,
}

/// How the length of a step along a line is found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Search {
    /// From the last step's length.
    Near,
    /// From a power of ten, by a parabola in single precision.
    Tens,
}

/// The positions on their way.
pub(crate) struct Descent<'a> {
    pub globe: &'a mut Globe,
    pub at: Vec<Four>,
    /// The positions before the last step, and the pull averaged that led on from there.
    before: Vec<Four>,
    way: Vec<Four>,
    /// The pull at `at`, and the weights and the energy it was made with; none when nobody looked there.
    pull: Vec<Four>,
    here: Option<(Weights, f64)>,
    /// The last step of the integrations by momentum.
    moving: Vec<Four>,
    /// The power of ten the last search ended at, mm.
    ten: f64,
    /// The steps made.
    pub steps: usize,
    pub search: Search,
}

/// A place along the way, and the energy there.
type Point = (f64, f64);

/// Where the parabola through three points, from left to right, is lowest; `None` for one that is open downwards.
fn lowest(a: Point, b: Point, c: Point) -> Option<f64> {
    let (l, r) = ((b.1 - a.1) / (b.0 - a.0), (c.1 - b.1) / (c.0 - b.0));
    let bend = (r - l) / (c.0 - a.0);
    let t = 0.5 * (a.0 + b.0) - l / (2.0 * bend);
    (bend > 0.0 && t.is_finite()).then_some(t)
}

impl<'a> Descent<'a> {
    pub fn new(globe: &'a mut Globe, at: Vec<Four>) -> Descent<'a> {
        let still = vec![[0.0; 4]; at.len()];
        Descent {
            globe,
            before: at.clone(),
            at,
            way: still.clone(),
            pull: still.clone(),
            here: None,
            moving: still,
            ten: 1.0,
            steps: 0,
            search: Search::Near,
        }
    }

    /// The energy where the vertices are; their pull is kept.
    pub fn energy(&mut self, w: &Weights) -> f64 {
        if let Some((with, e)) = self.here
            && with == *w
        {
            return e;
        }
        let e = self.globe.look(&self.at, w, Some(&mut self.pull)).total(w);
        self.here = Some((*w, e));
        e
    }

    /// Whatever was known of the energy is not true any more: other neighbours are kept.
    pub fn forget(&mut self) {
        self.here = None;
    }

    /// Steps at `averages` averages until one lowers the energy by less than `tolerance` (for 1,023 averages) percent, `most` at the most.
    pub fn integrate(
        &mut self,
        p: &mut Process,
        w: &Weights,
        averages: i32,
        most: i32,
        tolerance: f64,
        by: By,
    ) -> Result<usize, Stop> {
        let least = tolerance * (f64::from(averages + 1) / 1024.0).sqrt();
        let mut e = self.energy(w);
        let mut done = 0;
        let mut last = None;
        for _ in 0..most {
            self.way.clone_from(&self.pull);
            self.globe.average(&mut self.way, averages as usize);
            if w.spring != 0.0 {
                self.globe.spring_back(&self.at, w.spring, &mut self.way);
            }
            let next = match by {
                By::Line if self.search == Search::Tens => self.by_tens(p, w, e)?,
                By::Line => self.line(w, e, &mut last),
                By::Momentum => {
                    self.momentum(0.05 * f64::from(averages + 1).sqrt());
                    Some(self.energy(w))
                }
            };
            done += 1;
            let Some(next) = next else { break };
            let falls = 100.0 * (e - next) / next;
            if next == 0.0 || falls.is_nan() || falls < least {
                break;
            }
            e = next;
        }
        self.steps += done;
        Ok(done)
    }

    /// Forgets the last step of the momentum.
    pub fn stand_still(&mut self) {
        self.moving.fill([0.0; 4]);
    }

    fn momentum(&mut self, dt: f64) {
        let radius = self.globe.scale.radius as f32;
        let dt = dt as f32;
        let way = &self.way;
        let moving = self.moving.chunks_mut(BLOCK);
        let jobs: Vec<_> = moving.zip(self.at.chunks_mut(BLOCK)).enumerate().collect();
        type Job<'a> = (usize, (&'a mut [Four], &'a mut [Four]));
        each(self.globe.threads, jobs, |(k, (moving, at)): Job| {
            for ((o, p), g) in moving.iter_mut().zip(at).zip(&way[k * BLOCK..]) {
                let s: Four = std::array::from_fn(|k| dt * g[k] + 0.9 * o[k]);
                let l = (s[0] * s[0] + s[1] * s[1] + s[2] * s[2]).sqrt() * radius;
                let by = if l > 1.0 { 1.0 / l } else { 1.0 };
                *o = s.map(|c| c * by);
                *p = unit(std::array::from_fn(|k| p[k] + o[k]));
            }
        });
        self.here = None;
    }

    /// The mean length of the averaged pull, mm.
    fn mean_length(&self) -> f64 {
        let mut sums = vec![0f64; self.way.len().div_ceil(BLOCK)];
        each(self.globe.threads, pieces(&mut sums, 1), |(k, to)| {
            for g in &self.way[k * BLOCK..((k + 1) * BLOCK).min(self.way.len())] {
                to[0] += f64::from((g[0] * g[0] + g[1] * g[1] + g[2] * g[2]).sqrt());
            }
        });
        self.globe.scale.radius * sums.iter().sum::<f64>() / self.way.len() as f64
    }

    fn look(&mut self, w: &Weights, t: f64) -> Point {
        (t, self.globe.look_along(&self.at, &self.way, t, w).total(w))
    }

    /// A step along the way to where the energy is lowest, `e` as it is: the energy there; `None` when no step lowers it, and the
    /// vertices stay. `last` is how far the step before it went, mm on average.
    fn line(&mut self, w: &Weights, e: f64, last: &mut Option<f64>) -> Option<f64> {
        let mean = self.mean_length();
        if mean.is_nan() || mean <= 0.0 {
            return None;
        }
        let one = match *last {
            Some(far) => self.look(w, far / mean),
            None => self.power_of_ten(w, e, mean)?,
        };
        let two = self.look(w, if one.1 < e { 2.0 } else { 0.5 } * one.0);
        let (near, far) = if one.0 < two.0 {
            (one, two)
        } else {
            (two, one)
        };
        let better = if near.1 < far.1 { near } else { far };
        // the parabola's lowest point, unless one of the two is lower than what a parabola promises
        let tried = lowest((0.0, e), near, far).filter(|t| (0.2 * near.0..2.0 * far.0).contains(t));
        if let Some(t) = tried {
            let there = self.step(w, t);
            if there <= better.1.min(e) {
                *last = Some(t * mean);
                return Some(there);
            }
            self.step_back(w, e);
        }
        if better.1 < e {
            *last = Some(better.0 * mean);
            return Some(self.step(w, better.0));
        }
        if last.take().is_some() {
            // (this pull goes another way than the last)
            return self.line(w, e, last);
        }
        None
    }

    /// A step as FreeSurfer finds its length (`specs/mris_inflate.md` §4b): of the powers of ten of a millimetre the one with the lowest
    /// energy, half and one and a half times it, and the lowest point of the parabola through those three, worked out in floats; the best
    /// of these and of standing still. The power is looked for from the last one's.
    fn by_tens(&mut self, p: &mut Process, w: &Weights, e: f64) -> Result<Option<f64>, Stop> {
        let mean = self.mean_length();
        if mean.is_nan() || mean <= 0.0 {
            return Ok(None);
        }
        let first = self.ten;
        let mut best = self.look(w, self.ten / mean);
        while self.ten * 10.0 < FARTHEST {
            let q = self.look(w, 10.0 * self.ten / mean);
            if q.1 > best.1 {
                break;
            }
            (best, self.ten) = (q, self.ten * 10.0);
        }
        while self.ten <= first && self.ten > 1.5 * SHORTEST {
            let q = self.look(w, 0.1 * self.ten / mean);
            if q.1 >= best.1 {
                break;
            }
            (best, self.ten) = (q, self.ten * 0.1);
        }
        if best.1.is_nan() || best.1 > e {
            best = self.look(w, 0.1 * SHORTEST / mean);
        }
        let around = [0.5, 1.5].map(|by| self.look(w, by * best.0));
        let three = [around[0], best, around[1]];
        let mut tried = vec![three[0], three[1], three[2]];
        if let Some((a, b)) = lowest_of(p, &three)? {
            tried.push((0.0, e));
            let t = f64::from(-b / a);
            if a.abs() >= f32::EPSILON && t < 10.0 * best.0 && t > best.0 / 10.0 {
                tried.push(self.look(w, t));
            }
        }
        let mut chosen = tried[0];
        for &q in &tried[1..] {
            if q.1 < chosen.1 {
                chosen = q;
            }
        }
        Ok((chosen.0 != 0.0).then(|| self.step(w, chosen.0)))
    }

    /// The step `t` made: the energy, and the pull, at the new positions.
    fn step(&mut self, w: &Weights, t: f64) -> f64 {
        std::mem::swap(&mut self.at, &mut self.before);
        along(
            &self.before,
            &self.way,
            t as f32,
            &mut self.at,
            self.globe.threads,
        );
        self.here = None;
        self.energy(w)
    }

    /// The last step undone; `e` is the energy where the vertices were. The pull there is not known any more: only its average.
    fn step_back(&mut self, _w: &Weights, _e: f64) {
        std::mem::swap(&mut self.at, &mut self.before);
        self.here = None;
    }

    /// The largest power of ten of a millimetre the vertices can go without the energy rising above every smaller one's, `e` as it is.
    fn power_of_ten(&mut self, w: &Weights, e: f64, mean: f64) -> Option<Point> {
        let mut p = self.look(w, self.ten / mean);
        if p.1 <= e {
            while self.ten * 10.0 < FARTHEST {
                let q = self.look(w, 10.0 * self.ten / mean);
                if q.1 > p.1 {
                    break;
                }
                (p, self.ten) = (q, self.ten * 10.0);
            }
            return Some(p);
        }
        while self.ten > 1.5 * NEAREST {
            self.ten /= 10.0;
            p = self.look(w, self.ten / mean);
            if p.1 <= e {
                return Some(p);
            }
        }
        None
    }

    /// One sweep from `from` averages to none.
    pub fn sweep(
        &mut self,
        p: &mut Process,
        w: &Weights,
        from: i32,
        most: i32,
        tolerance: f64,
    ) -> Result<(), Stop> {
        for c in levels(from) {
            self.integrate(p, w, c, most, tolerance, By::Line)?;
        }
        Ok(())
    }
}
