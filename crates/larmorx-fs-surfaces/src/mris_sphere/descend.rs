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

impl<'a> Descent<'a> {
    pub fn new(globe: &'a mut Globe, at: Vec<Four>) -> Descent<'a> {
        let n = at.len();
        Descent {
            globe,
            at,
            moving: vec![[0.0; 4]; n],
            way: vec![[0.0; 4]; n],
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
        for _ in 0..most {
            self.globe.average(&mut self.way, averages as usize);
            let moved = match by {
                By::Line => {
                    let t = self.line(w, e);
                    if t > 0.0 {
                        let mut to = std::mem::take(&mut self.moving);
                        along(&self.at, &self.way, t as f32, &mut to, self.globe.threads);
                        self.moving = std::mem::replace(&mut self.at, to);
                    }
                    t > 0.0
                }
                By::Momentum => {
                    self.momentum(0.05 * f64::from(averages + 1).sqrt());
                    true
                }
            };
            done += 1;
            if !moved {
                break;
            }
            let next = self.globe.look(&self.at, w, Some(&mut self.way)).total(w);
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

    /// How far along the pull the energy is lowest, tried as FreeSurfer tries it (§4.5, item 2); `e` is the energy as it is.
    fn line(&mut self, w: &Weights, e: f64) -> f64 {
        let mean = self.mean_length();
        if mean.is_nan() || mean <= 0.0 {
            return 0.0;
        }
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
        // the parabola through the three
        let (l, r) = ((low - sa) / (best - a), (sb - low) / (b - best));
        let bend = (r - l) / (b - a);
        if bend != 0.0 && bend.is_finite() {
            let lowest = 0.5 * (a + best) - l / (2.0 * bend);
            if lowest < 10.0 * best && lowest > best / 10.0 {
                points.push((lowest, look(self, lowest)));
            }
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
