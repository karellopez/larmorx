// SPDX-License-Identifier: Apache-2.0
//! The descent (`specs/freesurfer-mris-sphere.md` §4.5, §4.8): from smooth movements to detailed ones, each step along the averaged pull
//! as far as the energy falls.

use larmorx_fs_surf::average::BLOCK;
use larmorx_fs_surf::globe::{Globe, Weights, along};
use larmorx_fs_surf::shape::Four;
use larmorx_fs_surf::threads::{each, pieces};

/// The averages a sweep begins with, a quarter of them each time, then none.
pub(super) fn levels(from: i32) -> impl Iterator<Item = i32> {
    std::iter::successors(Some(from.max(0)), |&c| (c > 0).then_some(c / 4))
}

/// The positions on their way.
pub(super) struct Descent<'a> {
    pub globe: &'a mut Globe,
    pub at: Vec<Four>,
    /// The last step of the integrations by momentum.
    moving: Vec<Four>,
    way: Vec<Four>,
    /// The averaged pull of the last step along one.
    averaged: Vec<Four>,
    /// The steps made.
    pub steps: usize,
}

/// How an integration moves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum By {
    /// As far along the pull as the energy falls.
    Line,
    /// By the pull and what is left of the last step.
    Momentum,
}

/// Where the parabola through three points, from left to right, is lowest; `None` for one that is open downwards.
fn lowest(a: (f64, f64), b: (f64, f64), c: (f64, f64)) -> Option<f64> {
    let (l, r) = ((b.1 - a.1) / (b.0 - a.0), (c.1 - b.1) / (c.0 - b.0));
    let bend = (r - l) / (c.0 - a.0);
    let t = 0.5 * (a.0 + b.0) - l / (2.0 * bend);
    (bend > 0.0 && t.is_finite()).then_some(t)
}

impl<'a> Descent<'a> {
    pub fn new(globe: &'a mut Globe, at: Vec<Four>) -> Descent<'a> {
        let n = at.len();
        Descent {
            globe,
            at,
            moving: vec![[0.0; 4]; n],
            way: vec![[0.0; 4]; n],
            averaged: vec![[0.0; 4]; n],
            steps: 0,
        }
    }

    pub fn energy(&mut self, w: &Weights) -> f64 {
        self.globe.look(&self.at, w, None).total(w)
    }

    /// Steps at `averages` averages until one lowers the energy by less than `tolerance` (for 1,023 averages) percent, `most` at the most.
    pub fn integrate(
        &mut self,
        w: &Weights,
        averages: i32,
        most: i32,
        tolerance: f64,
        by: By,
    ) -> usize {
        let least = tolerance * (f64::from(averages + 1) / 1024.0).sqrt();
        let mut e = self.globe.look(&self.at, w, Some(&mut self.way)).total(w);
        let mut done = 0;
        let mut last = None;
        for _ in 0..most {
            self.globe.average(&mut self.way, averages as usize);
            let next = match by {
                By::Line => self.line(w, e, &mut last),
                By::Momentum => {
                    self.momentum(0.05 * f64::from(averages + 1).sqrt());
                    Some(self.globe.look(&self.at, w, Some(&mut self.way)).total(w))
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
        done
    }

    /// Forgets the last step of the momentum.
    pub fn stand_still(&mut self) {
        self.moving.fill([0.0; 4]);
    }

    fn momentum(&mut self, dt: f64) {
        let radius = self.globe.scale.radius as f32;
        let dt = dt as f32;
        let way = &self.way;
        let jobs: Vec<_> = self
            .moving
            .chunks_mut(BLOCK)
            .zip(self.at.chunks_mut(BLOCK))
            .enumerate()
            .collect();
        each(
            self.globe.threads,
            jobs,
            |(k, (moving, at)): (usize, (&mut [Four], &mut [Four]))| {
                for ((o, p), g) in moving.iter_mut().zip(at).zip(&way[k * BLOCK..]) {
                    let s: Four = std::array::from_fn(|k| dt * g[k] + 0.9 * o[k]);
                    let l = (s[0] * s[0] + s[1] * s[1] + s[2] * s[2]).sqrt() * radius;
                    let by = if l > 1.0 { 1.0 / l } else { 1.0 };
                    *o = s.map(|c| c * by);
                    *p = larmorx_fs_surf::globe::unit(std::array::from_fn(|k| p[k] + o[k]));
                }
            },
        );
    }

    /// The mean length of the pull, mm.
    fn mean_length(&self) -> f64 {
        let mut sums = vec![0f64; self.way.len().div_ceil(BLOCK)];
        each(self.globe.threads, pieces(&mut sums, 1), |(k, to)| {
            for g in &self.way[k * BLOCK..((k + 1) * BLOCK).min(self.way.len())] {
                to[0] += f64::from((g[0] * g[0] + g[1] * g[1] + g[2] * g[2]).sqrt());
            }
        });
        self.globe.scale.radius * sums.iter().sum::<f64>() / self.way.len() as f64
    }

    /// A step along the pull to where the energy is lowest, `e` as it is: the energy there, the pull there in place of this one; `None`
    /// when no step lowers it, and the positions stay.
    ///
    /// Every pull of an integration goes about as far as the one before it (`last`, mm on average). So the energy there and at half or at
    /// twice as far give a parabola with the one as it is, and its lowest point is looked at with the pull at once: three looks a step
    /// where trying FreeSurfer's powers of ten ([`Descent::far`]) takes nine. Those are left for the first step, and for one whose
    /// energy is no parabola.
    fn line(&mut self, w: &Weights, e: f64, last: &mut Option<f64>) -> Option<f64> {
        let mean = self.mean_length();
        if mean.is_nan() || mean <= 0.0 {
            return None;
        }
        let look = |d: &mut Self, t: f64| (t, d.globe.look_along(&d.at, &d.way, t, w).total(w));
        let mut found = (0.0, e);
        if let Some(far) = *last {
            let one = look(self, far / mean);
            let two = look(self, if one.1 < e { 2.0 } else { 0.5 } * one.0);
            let (near, far) = if one.0 < two.0 {
                (one, two)
            } else {
                (two, one)
            };
            for p in [near, far] {
                if p.1 < found.1 {
                    found = p;
                }
            }
            if let Some(t) = lowest((0.0, e), near, far)
                && t > 0.2 * near.0
                && t < 2.0 * far.0
            {
                found.0 = t;
            } else {
                found.0 = 0.0;
            }
        }
        if found.0 == 0.0 {
            found.0 = self.far(w, e, mean);
        }
        if found.0 == 0.0 {
            return None;
        }
        let there = self.step(w, found.0);
        if there <= e {
            *last = Some(found.0 * mean);
            return Some(there);
        }
        // (no parabola after all)
        *last = None;
        std::mem::swap(&mut self.at, &mut self.moving);
        self.way.clone_from(&self.averaged);
        let t = self.far(w, e, mean);
        (t > 0.0).then(|| self.step(w, t))
    }

    /// The step `t` made: the energy, and the pull, at the new positions. The old ones and the pull that led there are kept.
    fn step(&mut self, w: &Weights, t: f64) -> f64 {
        let mut to = std::mem::take(&mut self.moving);
        along(&self.at, &self.way, t as f32, &mut to, self.globe.threads);
        self.moving = std::mem::replace(&mut self.at, to);
        std::mem::swap(&mut self.way, &mut self.averaged);
        self.globe.look(&self.at, w, Some(&mut self.way)).total(w)
    }

    /// How far along the pull the energy is lowest, tried as FreeSurfer tries it (§4.5, item 2); `e` is the energy as it is, `mean` the
    /// pull's mean length.
    fn far(&mut self, w: &Weights, e: f64, mean: f64) -> f64 {
        let (first, last) = (0.001 / mean, 12.2 / mean);
        let look = |d: &mut Self, t: f64| d.globe.look_along(&d.at, &d.way, t, w).total(w);
        let (mut best, mut low) = (0.0, e);
        let mut t = first;
        while t < last {
            let s = look(self, t);
            if s <= low {
                (best, low) = (t, s);
            }
            t *= 10.0;
        }
        if best == 0.0 {
            best = first / 10.0;
            low = look(self, best);
        }
        let (a, b) = (best * 0.5, best * 1.5);
        let (sa, sb) = (look(self, a), look(self, b));
        let mut points = vec![(a, sa), (best, low), (b, sb), (0.0, e)];
        if let Some(t) = lowest((a, sa), (best, low), (b, sb))
            && t < 10.0 * best
            && t > best / 10.0
        {
            points.push((t, look(self, t)));
        }
        let mut found = points[0];
        for &p in &points[1..] {
            if p.1 < found.1 {
                found = p;
            }
        }
        found.0
    }

    /// One sweep from `from` averages to none.
    pub fn sweep(&mut self, w: &Weights, from: i32, most: i32, tolerance: f64) {
        for c in levels(from) {
            self.integrate(w, c, most, tolerance, By::Line);
        }
    }
}
