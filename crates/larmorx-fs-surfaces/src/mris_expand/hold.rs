// SPDX-License-Identifier: Apache-2.0
//! `-intensity` (`specs/mris_expand.md` §5): a vertex stops where a volume falls to a value.

use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::Surface;
use larmorx_fs_surf::shape::{Four, Shape};
use larmorx_fs_surf::threads::filled;

use super::options::Intensity;
use crate::mris_place_surface::grid::{Grid, Way};

/// A difference from the value that makes a held vertex's pull stronger, and the most it does.
const OFF: f64 = 10.0;

/// The volume, and who is held.
pub(super) struct Holds {
    value: f64,
    grid: Grid<f32>,
    way: Way,
    held: Vec<bool>,
    /// How much stronger each vertex's pull is.
    pub by: Vec<f64>,
}

impl Holds {
    pub fn new(p: &mut Process, i: &Intensity, surface: &Surface) -> Result<Option<Holds>, Stop> {
        if i.value < 0.0 {
            return Ok(None);
        }
        let n = surface.mesh.vertices();
        Ok(Some(Holds {
            value: i.value.into(),
            grid: Grid::new(p, &i.volume, |v| v)?,
            way: Way::new(p, &surface.geometry, &i.volume)?,
            held: vec![false; n],
            by: vec![1.0; n],
        }))
    }

    /// Holds the vertices that have come to the value where they are, and their targets with them.
    pub fn look(&mut self, s: &Shape, start: &[Four], target: &mut [Four]) {
        let there = |q: &Four| {
            let at = self.way.of([q[0], q[1], q[2]].map(f64::from));
            self.grid.spans(at).then(|| self.grid.at(at))
        };
        let seen = filled(s.threads, s.vertices(), |v| {
            (there(&start[v]), there(&s.at[v]))
        });
        for (v, (was, now)) in seen.into_iter().enumerate() {
            if s.is_ripped(v) {
                continue;
            }
            let reached = match (was, now) {
                (Some(was), Some(now)) => {
                    (was - self.value) * (now - self.value) < 0.0 || now < self.value
                }
                _ => true,
            };
            if reached && !self.held[v] {
                self.held[v] = true;
                target[v] = s.at[v];
            }
            let off = now.map_or(0.0, |now| f64::from((now as f32 - self.value as f32).abs()));
            // (a held vertex that is back above the value it started above is pulled as any other)
            self.by[v] = if reached && off > OFF {
                (off / OFF).min(OFF)
            } else {
                1.0
            };
        }
    }

    /// Lets every vertex go.
    pub fn release(&mut self) {
        self.held.fill(false);
    }
}
