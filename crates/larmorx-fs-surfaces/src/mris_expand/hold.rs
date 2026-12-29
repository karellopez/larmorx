// SPDX-License-Identifier: Apache-2.0
//! `-intensity` (`specs/mris_expand.md` §5): a vertex stops where a volume falls to a value.

use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::Surface;
use larmorx_fs_surf::shape::{Four, Shape};
use larmorx_fs_surf::threads::filled;

use super::options::Intensity;
use super::watch;
use crate::mris_curvature::text;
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
            value: i.value,
            grid: Grid::new(p, &i.volume, |v| v)?,
            way: Way::new(p, &surface.geometry, &i.volume)?,
            held: vec![false; n],
            by: vec![1.0; n],
        }))
    }

    /// Holds the vertices that have come to the value where they are, and their targets with them.
    pub fn look(&mut self, p: &mut Process, s: &Shape, start: &[Four], target: &mut [Four]) {
        let there = |q: &Four| {
            let at = self.way.of([q[0], q[1], q[2]].map(f64::from));
            self.grid.spans(at).then(|| self.grid.at(at))
        };
        let seen = filled(s.threads, s.vertices(), |v| {
            (there(&start[v]), there(&s.at[v]))
        });
        for (v, (was, now)) in seen.into_iter().enumerate() {
            let is_watched = usize::try_from(p.gdiag_no) == Ok(v);
            if is_watched {
                self.tell(p, s, v, (&start[v], was));
            }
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
                if is_watched {
                    let one = |q: &Four| watch::triple("%2.1f", q);
                    let (from, to) = (one(&target[v]), one(&s.at[v]));
                    let t = format!("resetting target location from {from} to {to}\n");
                    p.put_out(t.as_bytes());
                }
                target[v] = s.at[v];
            }
            let off = now.map_or(0.0, |now| (f64::from(now as f32) - self.value).abs());
            // (a held vertex that is back above the value it started above is pulled as any other)
            self.by[v] = if reached && off > OFF {
                (off / OFF).min(OFF)
            } else {
                1.0
            };
        }
    }

    /// The voxels of the watched vertex where it began and where it is, and what the volume has there.
    fn tell(&self, p: &mut Process, s: &Shape, v: usize, (start, was): (&Four, Option<f64>)) {
        let one = |v: f64| text("%2.1f", v);
        let place = |q: &Four| {
            let at = self.way.of([q[0], q[1], q[2]].map(f64::from));
            let [x, y, z] = at.map(one);
            let value = self.grid.spans(at).then(|| self.grid.at(at));
            (format!("({x}, {y}, {z})"), value.unwrap_or(0.0))
        };
        let ((from, _), (here, now)) = (place(start), place(&s.at[v]));
        p.put_out(
            format!(
                "\nv {v}: orig {from} = {}, current {here} = {}, marked {}, ripped {}\n",
                one(was.unwrap_or(0.0)),
                one(now),
                i32::from(self.held[v]),
                i32::from(s.is_ripped(v))
            )
            .as_bytes(),
        );
    }

    /// Lets every vertex go.
    pub fn release(&mut self) {
        self.held.fill(false);
    }
}
