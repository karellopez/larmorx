// SPDX-License-Identifier: Apache-2.0
//! The point of the outer surface that belongs to each vertex (`specs/mris_expand.md` §6): the vertices are moved over the sphere the surface
//! was unfolded on until the lines from the inner surface to the outer one run side by side.

use larmorx_core::defects::FS_2067;
use larmorx_fs_core::{Process, Stop, sse};
use larmorx_fs_surf::areas::AreaWeights;
use larmorx_fs_surf::face_table::{FaceTable, Place};
use larmorx_fs_surf::shape::{Four, Shape};
use larmorx_fs_surf::threads::{each, filled, pieces};

use super::options::{Options, refused};
use crate::mris_curvature::text;
use crate::mris_inflate::line::lowest_of;

/// How sharp the penalty of folded faces is.
const SHARPNESS: f64 = 10.0;
/// How far along its pull a vertex looks whether the energy falls there, mm.
const AHEAD: f64 = 0.2;
/// A step that lowers the energy by a smaller share, %, is the last.
const GAIN: f64 = 0.1;

/// The line from a vertex to its point of the outer surface: its direction, and the fourth number 1; all 0 for a line of no length.
type Line = Four;

/// The vertices on the sphere, each with its point.
struct Aim<'a> {
    g: Shape,
    table: &'a FaceTable,
    white: &'a [Four],
    pial: &'a [Four],
    lines: Vec<Line>,
    /// Two directions a vertex's slope is taken along.
    axes: Vec<[[f32; 3]; 2]>,
    radius: f64,
}

/// The sum of a face's corners' positions, weighted.
fn weighted(at: &[Four], face: &[u32; 3], l: &[f64; 3]) -> [f32; 3] {
    std::array::from_fn(|k| {
        let mut sum = 0f32;
        for (v, l) in face.iter().zip(l) {
            sum = (f64::from(at[*v as usize][k]) * l + f64::from(sum)) as f32;
        }
        sum
    })
}

/// The direction from one place to another.
fn line(from: &Four, to: [f32; 3]) -> Line {
    let d = [to[0] - from[0], to[1] - from[1], to[2] - from[2]];
    let long = ((d[0] * d[0] + d[1] * d[1]) + d[2] * d[2]).sqrt();
    if long.abs() < f32::EPSILON {
        return [0.0; 4];
    }
    [d[0] / long, d[1] / long, d[2] / long, 1.0]
}

/// How far two lines are from running side by side.
#[inline(always)]
fn apart(own: &Line, near: &Line) -> f64 {
    let e = 1.0 - ((near[0] * own[0] + near[1] * own[1]) + near[2] * own[2]);
    f64::from((e * e).sqrt())
}

/// A place moved along its ray onto the sphere.
fn onto(p: [f32; 3], radius: f64) -> [f32; 3] {
    let r = radius as f32;
    let far = ((p[0] * p[0] + p[1] * p[1]) + p[2] * p[2]).sqrt();
    let d = if far.abs() < f32::EPSILON {
        0.0
    } else {
        1.0 - r / far
    };
    p.map(|c| c - d * c)
}

impl Aim<'_> {
    /// The face a place lies in.
    fn face(&self, q: [f32; 3], reach: i32) -> Option<Place> {
        self.table
            .find(q, reach.into(), Some(reach), true)
            // (no such face: the nearest one, its middle when the place lies beside it)
            .or_else(|| self.table.find(q, 1000.0, None, false))
    }

    /// The point of the outer surface at a place.
    fn point(&self, q: [f32; 3]) -> Option<[f32; 3]> {
        let Place { face, weights } = self.face(q, 4)?;
        Some(weighted(
            self.pial,
            &self.g.mesh.faces()[face as usize],
            &weights,
        ))
    }

    /// A vertex's own share of the energy: the mean of what its line is off its neighbours'; `own`: its line.
    fn off(&self, v: usize, own: &Line, line: impl Fn(u32) -> Line) -> f32 {
        if own[3] == 0.0 {
            return 0.0;
        }
        let (mut sum, mut n) = (0.0, 0);
        for &w in self.g.rings.within(v, 1) {
            let l = line(w);
            if l[3] != 0.0 {
                sum += apart(own, &l);
                n += 1;
            }
        }
        (if n > 0 { sum / f64::from(n) } else { sum }) as f32
    }

    /// The energy around a vertex: the mean of its own and its neighbours', with its line `own` in place of the one it has.
    fn around(&self, v: usize, own: &Line) -> f32 {
        let line = |w: u32| {
            if w as usize == v {
                *own
            } else {
                self.lines[w as usize]
            }
        };
        let near = self.g.rings.within(v, 1);
        let mut sum = f64::from(self.off(v, own, line));
        for &w in near {
            sum += f64::from(self.off(w as usize, &line(w), line));
        }
        (sum / (near.len() + 1) as f64) as f32
    }

    /// Every vertex along its ray onto the sphere, its line to the outer surface where it lies then.
    fn settle(&mut self) -> Result<(), i32> {
        let at = filled(self.g.threads, self.g.vertices(), |v| {
            let q = &self.g.at[v];
            let [x, y, z] = onto([q[0], q[1], q[2]], self.radius);
            [x, y, z, 0.0]
        });
        self.g.place(at);
        let lines = filled(self.g.threads, self.g.vertices(), |v| {
            let q = &self.g.at[v];
            let q = [q[0], q[1], q[2]];
            let own = self.face(q, 8)?;
            let face = &self.g.mesh.faces()[own.face as usize];
            let l = self.table.weights(own.face, q);
            Some(line(&self.white[v], weighted(self.pial, face, &l)))
        });
        self.lines = lines.into_iter().collect::<Option<Vec<_>>>().ok_or(0)?;
        Ok(())
    }

    /// The energy around a vertex with the vertex at another place.
    fn around_at(&self, v: usize, q: [f32; 3]) -> f32 {
        let to = self.point(onto(q, self.radius)).unwrap_or_default();
        self.around(v, &line(&self.white[v], to))
    }

    /// The energy where the vertices are, and FreeSurfer's line about it: the faces' areas as they were last measured, then the lines with
    /// every vertex back on the sphere.
    fn energy(&mut self, p: &mut Process) -> Result<f64, Stop> {
        let area = self.g.sharp_area_error(p, SHARPNESS);
        if self.settle().is_err() {
            return Err(refused(
                p,
                "a vertex of the sphere has no face within a metre",
            ));
        }
        let n = self.g.vertices();
        let off = filled(self.g.threads, n, |v| {
            let q = &self.g.at[v];
            self.around_at(v, [q[0], q[1], q[2]])
        });
        let sum = off.iter().fold(0.0, |s, e| s + f64::from(*e));
        let parallel = 0.5 * sum;
        p.put_out(format!("min=0.000, parallel={}, normal=0.0000, spring=0.0000, ashburner=0.000, tsmooth=0.000\n", text("%2.4f", parallel / n as f64)).as_bytes());
        Ok(parallel + area)
    }

    /// The pull that makes the lines more alike, and keeps the faces' areas.
    fn pull(&mut self, p: &mut Process) -> Result<Vec<Four>, Stop> {
        let mut d = vec![[0f32; 4]; self.g.vertices()];
        let w = AreaWeights {
            area: 0.0,
            parallel: 0.0,
            angle: 0.0,
            nonlinear: 1.0,
            sharpness: SHARPNESS,
        };
        self.g.pull_to_areas_sharply(p, &mut d, &w);
        let _ = self.settle();
        let s = &self.g;
        let step = 0.1 * s.totals.distance;
        each(s.threads, pieces(&mut d, 256), |(first, d)| {
            for (i, d) in d.iter_mut().enumerate() {
                let v = first + i;
                let q = &s.at[v];
                let there = |e: &[f32; 3], by: f64| {
                    let c = |k: usize| (f64::from(q[k]) + f64::from(e[k]) * by) as f32;
                    self.around_at(v, [c(0), c(1), c(2)])
                };
                let [e1, e2] = &self.axes[v];
                let slope = |e: &[f32; 3]| {
                    (f64::from(there(e, step) - there(e, -step)) / (2.0 * step)) as f32
                };
                let (mut a, mut b) = (slope(e1), slope(e2));
                let long = (a * a + b * b).sqrt();
                if long > 1.0 {
                    (a, b) = (a / long, b / long);
                }
                let mut m: [f32; 3] = std::array::from_fn(|k| -(a * e1[k] + b * e2[k]));
                // (never uphill: turned round, or left out, where the energy rises that way)
                let now = there(&m, 0.0);
                if there(&m, AHEAD) > now {
                    let back = there(&m, -AHEAD) < now;
                    m = m.map(|c| if back { -c } else { 0.0 });
                }
                for k in 0..3 {
                    d[k] += m[k];
                }
            }
        });
        Ok(d)
    }
}

/// `|v| < FLT_EPSILON`.
fn none(v: f64) -> bool {
    v.abs() < f64::from(f32::EPSILON)
}

impl Aim<'_> {
    /// The vertices a step along `d` further, and the measures there.
    fn go(&mut self, p: &mut Process, d: &[Four], t: f64) -> Result<(), Stop> {
        let at = filled(self.g.threads, d.len(), |v| {
            let (q, d) = (&self.g.at[v], &d[v]);
            let c = |k: usize| (f64::from(q[k]) + t * f64::from(d[k])) as f32;
            [c(0), c(1), c(2), 0.0]
        });
        self.g.place(at);
        self.g.measure(p)
    }

    /// The energy a step along `d` further; the vertices stay.
    fn energy_at(&mut self, p: &mut Process, d: &[Four], t: f64) -> Result<f64, Stop> {
        let at = self.g.at.clone();
        self.go(p, d, t)?;
        let e = self.energy(p)?;
        self.g.place(at);
        Ok(e)
    }

    /// One step along `d` of the length that gives the lowest energy of the few tried (`specs/mris_inflate.md` §4b): powers of ten, half as
    /// far and half again as far as the best of them, and where the parabola through these three is lowest.
    fn minimize(&mut self, p: &mut Process, d: &[Four]) -> Result<f64, Stop> {
        let (mut most, mut sum) = (0f64, 0f64);
        for d in d {
            let q = f64::from((d[0] * d[0] + d[1] * d[1]) + d[2] * d[2]).sqrt();
            sum += q;
            most = if q > most { q } else { most };
        }
        if none(most) {
            return Ok(0.0);
        }
        let mean = sum / d.len() as f64;
        let longest = f64::from(122f32 / 10.0) / mean;
        let shortest = 0.001 / mean;
        let here = self.energy(p)?;
        let (mut best, mut lowest) = (0.0, here);
        let mut t = shortest;
        while t < longest {
            let e = self.energy_at(p, d, t)?;
            if e <= lowest {
                (best, lowest) = (t, e);
            }
            t *= 10.0;
        }
        if none(best) {
            best = shortest / 10.0;
            lowest = self.energy_at(p, d, best)?;
        }
        let half = best / 2.0;
        let mut tried = vec![(best - half, 0.0), (best, lowest), (best + half, 0.0)];
        for k in [0, 2] {
            tried[k].1 = self.energy_at(p, d, tried[k].0)?;
        }
        if let Some((a, b)) = lowest_of(p, &tried)? {
            tried.push((0.0, here));
            if a.is_finite() && a.abs() >= f32::EPSILON {
                let t = f64::from(sse::div32(-b, a));
                if t < 10.0 * best && t > best / 10.0 {
                    let e = self.energy_at(p, d, t)?;
                    tried.push((t, e));
                }
            }
        }
        let first = tried[0];
        let (t, _) = tried[1..]
            .iter()
            .fold(first, |a, &b| if b.1 < a.1 { b } else { a });
        self.go(p, d, t)?;
        Ok(t)
    }

    /// The corners of folded faces moved to the middle of their neighbours until none is folded (`specs/mris_sphere.md` §10).
    fn unfold(&mut self, p: &mut Process) -> Result<(), Stop> {
        const STEPS: i32 = 1000;
        let mut folded = self.g.faces_inside_out();
        let peak = p.vm_peak();
        p.put_out(
            format!("-01: dt=0.0000, {folded:3} negative triangles  VmPeak {peak}\n").as_bytes(),
        );
        let (mut dt, mut t, mut fewest, mut found) = (0.99f64, 0, folded, 0);
        while folded > 0 && t <= STEPS {
            p.put_out(
                format!(
                    "{t:03}: dt={}, {folded:3} negative triangles\n",
                    text("%2.4f", dt)
                )
                .as_bytes(),
            );
            self.smooth(dt);
            let _ = self.settle();
            self.g.measure(p)?;
            folded = self.g.faces_inside_out();
            t += 1;
            if folded < fewest {
                (fewest, found) = (folded, t);
            } else if (t - found) % 10 == 0 && dt > 0.01 {
                dt *= 0.95;
            }
        }
        if folded > 0 {
            p.put_out(format!("{t:03}: {folded} negative triangles\n").as_bytes());
        }
        Ok(())
    }

    /// Every corner of a folded face towards the middle of its neighbours.
    fn smooth(&mut self, dt: f64) {
        let s = &self.g;
        let mut marked = vec![false; s.vertices()];
        for (f, q) in s.mesh.faces().iter().enumerate() {
            if s.face[f][3] < 0.0 {
                q.iter().for_each(|&v| marked[v as usize] = true);
            }
        }
        let mut at = s.at.clone();
        for (v, to) in at.iter_mut().enumerate().filter(|(v, _)| marked[*v]) {
            let near = s.rings.within(v, 1);
            let q = s.at[v].map(f64::from);
            for k in 0..3 {
                let sum = near
                    .iter()
                    .fold(0.0, |m, &w| m + (f64::from(s.at[w as usize][k]) - q[k]));
                let d = (sum / near.len().max(1) as f64) as f32;
                to[k] = (q[k] + f64::from(d) * dt) as f32;
            }
        }
        self.g.place(at);
    }
}

/// The outer surface's positions replaced, vertex by vertex, by the points that belong to the inner one's vertices.
pub(super) fn aim(
    p: &mut Process,
    _o: &Options,
    s: &Shape,
    canonical: Vec<Four>,
    pial: &mut [Four],
    wide: f32,
) -> Result<(), Stop> {
    let table = FaceTable::new(
        &s.mesh,
        &canonical,
        wide,
        |f| !s.is_face_ripped(f),
        s.threads,
    );
    // the axes: how the sphere bends at a vertex, looked at in the inner surface's tangent plane there
    let mut g = s.clone();
    g.place(canonical.clone());
    let axes = g.curvatures(p)?.map(|c| c.planes).unwrap_or_default();
    g.release_all();
    g.release_faces();
    // (it keeps the kind it was read with: chords for distances, no scale for the pull to the areas)
    g.radius = 100.0;
    g.place(canonical);
    let mut a = Aim {
        g,
        table: &table,
        white: &s.at,
        pial,
        lines: Vec::new(),
        axes,
        radius: 100.0,
    };
    a.g.measure(p)?;
    let mut last = a.energy(p)?;
    loop {
        let d = a.pull(p)?;
        let step = a.minimize(p, &d)?;
        let now = a.energy(p)?;
        let gain = 100.0 * (last - now) / now;
        last = now;
        if step == 0.0 || gain.is_nan() || gain < GAIN {
            break;
        }
    }
    a.energy(p)?;
    a.unfold(p)?;
    let end = a.energy(p)?;
    p.put_out(format!("ending sse = {}\n", text("%f", end)).as_bytes());
    let (places, radius) = (std::mem::take(&mut a.g.at), a.radius);
    // (one after the other: a later vertex's point is read from positions that are points already)
    for (v, q) in places.iter().enumerate() {
        let q = [q[0], q[1], q[2]];
        let far = ((q[0] * q[0] + q[1] * q[1]) + q[2] * q[2]).sqrt();
        // (projected once more unless its distance from the middle is the radius to the last digit)
        let q = if none(f64::from(far) - radius) {
            q
        } else {
            onto(q, radius)
        };
        let found = table
            .find(q, 8.0, Some(8), true)
            .or_else(|| table.find(q, 1000.0, None, false));
        if let Some(Place { face, weights }) = found {
            let [x, y, z] = weighted(pial, &s.mesh.faces()[face as usize], &weights);
            pial[v] = [x, y, z, 0.0];
        }
    }
    p.note(
        &FS_2067,
        "kept: a few vertices' points are read from points already found [as the original]",
    );
    Ok(())
}
