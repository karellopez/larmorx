// SPDX-License-Identifier: Apache-2.0
//! The point of the outer surface that belongs to each vertex (`specs/mris_expand.md` §6): the vertices are moved over the sphere the surface
//! was unfolded on until the lines from the inner surface to the outer one run side by side.

use larmorx_core::defects::{FS_2066, FS_2067};
use larmorx_fs_core::{Process, Stop, sse};
use larmorx_fs_surf::areas::AreaWeights;
use larmorx_fs_surf::average::Arrangement;
use larmorx_fs_surf::face_table::{FaceTable, Place};
use larmorx_fs_surf::follow::Follow;
use larmorx_fs_surf::mesh::{Mesh, Order};
use larmorx_fs_surf::shape::{Four, Shape};
use larmorx_fs_surf::threads::{each, filled};

use super::options::{CRASH, refused};
use super::watch;
use crate::mris_curvature::text;
use crate::mris_inflate::line::lowest_of;

/// How sharp the penalty of folded faces is.
const SHARPNESS: f64 = 10.0;
/// How far along its pull a vertex looks whether the energy falls there, mm.
const AHEAD: f64 = 0.2;
/// A step that lowers the energy by a smaller share, %, is the last.
const GAIN: f64 = 0.1;

/// The neighbours of a vertex looked at together at most.
const MANY: usize = 32;

/// The line from a vertex to its point of the outer surface: its direction, and the fourth number 1; all 0 for a line of no length.
type Line = Four;

/// The neighbours of every vertex, one list after the other.
struct Near {
    start: Vec<u32>,
    items: Vec<u32>,
}

impl Near {
    fn new(s: &Shape, order: &Order) -> Near {
        let (mut start, mut items) = (vec![0], Vec::new());
        for &v in order.old_of() {
            let near = s.rings.within(v as usize, 1).iter();
            items.extend(near.map(|&w| order.new_of()[w as usize]));
            start.push(items.len() as u32);
        }
        Near { start, items }
    }

    #[inline(always)]
    fn places(&self, v: usize) -> std::ops::Range<usize> {
        self.start[v] as usize..self.start[v + 1] as usize
    }

    #[inline(always)]
    fn of(&self, v: usize) -> &[u32] {
        &self.items[self.places(v)]
    }
}

/// The vertices on the sphere, each with its point. All but the shape goes by numbers of its own, near vertices and faces near each other in
/// memory: most of a search's time is spent on fetching what lies around a place.
struct Aim<'a> {
    g: Shape,
    order: &'a Order,
    faces: &'a [[u32; 3]],
    /// Which face a place lies in.
    follow: Follow<'a>,
    /// The one each vertex was last in.
    last: Vec<u32>,
    at: Vec<Four>,
    white: Vec<Four>,
    pial: Vec<Four>,
    lines: Vec<Line>,
    near: Near,
    /// How far each vertex's line is off that of each of its neighbours.
    aparts: Vec<f32>,
    /// The vertices whose neighbours, and theirs, all have a line.
    whole: Vec<bool>,
    /// The vertices whose face lies near enough to be found again with half the reach.
    near_face: Vec<bool>,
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
fn apart(own: &Line, near: &Line) -> f32 {
    // (FreeSurfer's root of the square, which is this)
    (1.0 - ((near[0] * own[0] + near[1] * own[1]) + near[2] * own[2])).abs()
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
    /// The point of the outer surface at a place in the voxels around it, else in the nearest face; `last`: a face near it.
    fn point(&self, last: u32, q: [f32; 3], reach: i32) -> Option<(u32, [f32; 3], bool)> {
        let (Place { face, weights }, within) = self.follow.place(last, q, reach)?;
        let to = weighted(&self.pial, &self.faces[face as usize], &weights);
        Some((face, to, within))
    }

    /// A vertex's own share of the energy: the mean of what its line is off its neighbours'; `own`: its line.
    fn off(&self, v: usize, own: &Line, line: impl Fn(u32) -> Line) -> f32 {
        if own[3] == 0.0 {
            return 0.0;
        }
        let (mut sum, mut n) = (0.0, 0);
        for &w in self.near.of(v) {
            let l = line(w);
            if l[3] != 0.0 {
                sum += f64::from(apart(own, &l));
                n += 1;
            }
        }
        (if n > 0 { sum / f64::from(n) } else { sum }) as f32
    }

    /// The energy around a vertex: the mean of its own and its neighbours', with its line `own` in place of the one it has.
    fn around(&self, v: usize, own: &Line) -> f32 {
        let near = self.near.of(v);
        // (nearly every vertex: every line there is)
        if own[3] != 0.0 && self.whole[v] && near.len() <= MANY {
            let mut new = [0f32; MANY];
            let mut sum = 0.0;
            for (new, &w) in new.iter_mut().zip(near) {
                *new = apart(own, &self.lines[w as usize]);
                sum += f64::from(*new);
            }
            let mut all = f64::from((sum / near.len() as f64) as f32);
            for (new, &w) in new.iter().zip(near) {
                let places = self.near.places(w as usize);
                let (theirs, aparts) = (&self.near.items[places.clone()], &self.aparts[places]);
                let mut sum = 0.0;
                for (&u, old) in theirs.iter().zip(aparts) {
                    sum += f64::from(if u as usize == v { *new } else { *old });
                }
                all += f64::from((sum / theirs.len() as f64) as f32);
            }
            return (all / (near.len() + 1) as f64) as f32;
        }
        let line = |w: u32| {
            if w as usize == v {
                *own
            } else {
                self.lines[w as usize]
            }
        };
        let mut sum = f64::from(self.off(v, own, line));
        for &w in near {
            sum += f64::from(self.off(w as usize, &line(w), line));
        }
        (sum / (near.len() + 1) as f64) as f32
    }

    /// How far each vertex's line is off its neighbours', and which vertices have lines all around them.
    fn compare_lines(&mut self) {
        let (near, lines, threads) = (&self.near, &self.lines, self.g.threads);
        let n = lines.len();
        let mut left = &mut self.aparts[..];
        let mut jobs = Vec::new();
        for first in (0..n).step_by(4096) {
            let last = n.min(first + 4096);
            let long = near.start[last] - near.start[first];
            let (own, rest) = left.split_at_mut(long as usize);
            left = rest;
            jobs.push((first..last, own));
        }
        each(threads, jobs, |(range, to): (_, &mut [f32])| {
            let mut to = to.iter_mut();
            for v in range {
                for (&w, to) in near.of(v).iter().zip(&mut to) {
                    *to = apart(&lines[v], &lines[w as usize]);
                }
            }
        });
        let all_of = |there: &(dyn Fn(usize) -> bool + Sync)| {
            filled(threads, n, |v| {
                there(v) && near.of(v).iter().all(|&w| there(w as usize))
            })
        };
        let own = all_of(&|v| lines[v][3] != 0.0);
        self.whole = all_of(&|v| own[v]);
    }

    /// Every vertex along its ray onto the sphere, its line to the outer surface where it lies then.
    fn settle(&mut self) -> Result<(), i32> {
        let (threads, n) = (self.g.threads, self.g.vertices());
        let radius = self.radius;
        self.at = filled(threads, n, |v| {
            let q = &self.g.at[self.order.old_of()[v] as usize];
            let [x, y, z] = onto([q[0], q[1], q[2]], radius);
            [x, y, z, 0.0]
        });
        self.g.place(filled(threads, n, |v| {
            self.at[self.order.new_of()[v] as usize]
        }));
        let lines = filled(threads, n, |v| {
            let q = &self.at[v];
            let q = [q[0], q[1], q[2]];
            let (face, to, within) = self.point(self.last[v], q, 8)?;
            let near = within && self.follow.is_within(face, q, 4);
            Some((face, line(&self.white[v], to), near))
        });
        if lines.contains(&None) {
            return Err(0);
        }
        for (v, found) in lines.into_iter().flatten().enumerate() {
            (self.last[v], self.lines[v], self.near_face[v]) = found;
        }
        self.compare_lines();
        Ok(())
    }

    /// The energy around a vertex with the vertex at another place.
    fn around_at(&self, v: usize, q: [f32; 3]) -> f32 {
        let there = self.point(self.last[v], onto(q, self.radius), 4);
        self.around(v, &line(&self.white[v], there.unwrap_or_default().1))
    }

    /// The energy where the vertices are, and FreeSurfer's line about it: the faces' areas as they were last measured, then the lines with
    /// every vertex back on the sphere.
    fn energy(&mut self, p: &mut Process) -> Result<f64, Stop> {
        let area = self.g.sharp_area_error(p, SHARPNESS);
        if self.settle().is_err() {
            if p.mode().reproduce() {
                p.note(&FS_2066, "FreeSurfer's crash");
                return Err(Stop::Exit(CRASH));
            }
            p.note(&FS_2066, "refused");
            return Err(refused(
                p,
                "a vertex of the sphere has no face within a metre",
            ));
        }
        let n = self.g.vertices();
        // (put on the sphere once more, more than half of the vertices are where they are to the last digit: every line is known then)
        let own = filled(self.g.threads, n, |v| {
            let aparts = &self.aparts[self.near.places(v)];
            let sum = aparts.iter().fold(0.0, |s, a| s + f64::from(*a));
            f64::from((sum / aparts.len() as f64) as f32)
        });
        let off = filled(self.g.threads, n, |v| {
            let [x, y, z, _] = self.at[v];
            let q = [x, y, z];
            let near = self.near.of(v);
            if self.near_face[v] && self.whole[v] && near.len() <= MANY && onto(q, self.radius) == q
            {
                let all = near.iter().fold(own[v], |s, &w| s + own[w as usize]);
                return (all / (near.len() + 1) as f64) as f32;
            }
            self.around_at(v, q)
        });
        // (in the file's order)
        let new_of = self.order.new_of().iter();
        let sum = new_of.fold(0.0, |s, &v| s + f64::from(off[v as usize]));
        let parallel = 0.5 * sum;
        if let Some(v) = watch::watched(p, n) {
            let e = off[self.order.new_of()[v] as usize];
            let t = format!("E_parallel: vno = {v}, E = {}\n", text("%f", e.into()));
            p.put_out(t.as_bytes());
        }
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
        let step = 0.1 * self.g.totals.distance;
        let pulls = filled(self.g.threads, d.len(), |v| self.pull_of(v, step));
        if let Some(v) = watch::watched(p, d.len()) {
            self.tell(p, v, step);
        }
        for (d, &v) in d.iter_mut().zip(self.order.new_of()) {
            for (d, p) in d.iter_mut().zip(pulls[v as usize]) {
                *d += p;
            }
        }
        Ok(d)
    }

    /// The way downhill of a vertex, looked for `step` mm along its axes.
    fn pull_of(&self, v: usize, step: f64) -> [f32; 3] {
        let q = &self.at[v];
        let there = |e: &[f32; 3], by: f64| {
            let c = |k: usize| (f64::from(q[k]) + f64::from(e[k]) * by) as f32;
            self.around_at(v, [c(0), c(1), c(2)])
        };
        let [e1, e2] = &self.axes[v];
        let slope =
            |e: &[f32; 3]| (f64::from(there(e, step) - there(e, -step)) / (2.0 * step)) as f32;
        let (mut a, mut b) = (slope(e1), slope(e2));
        let long = (a * a + b * b).sqrt();
        if long > 1.0 {
            (a, b) = (a / long, b / long);
        }
        let m: [f32; 3] = std::array::from_fn(|k| -(a * e1[k] + b * e2[k]));
        // (never uphill: turned round, or left out, where the energy rises that way)
        let now = there(&m, 0.0);
        if there(&m, AHEAD) <= now {
            m
        } else if there(&m, -AHEAD) < now {
            m.map(|c| -c)
        } else {
            [0.0; 3]
        }
    }
}

impl Aim<'_> {
    /// `-v`: where the watched vertex lies on the sphere, inside and outside, and its slopes.
    fn tell(&self, p: &mut Process, watched: usize, step: f64) {
        let v = self.order.new_of()[watched] as usize;
        let (at, white, line) = (&self.at[v], &self.white[v], &self.lines[v]);
        let place = self.point(self.last[v], [at[0], at[1], at[2]], 8);
        let pial = place.unwrap_or_default().1;
        let (one, three) = (
            |q: &[f32]| watch::triple("%2.1f", q),
            |q: &[f32]| watch::triple("%2.3f", q),
        );
        let there = |e: &[f32; 3], by: f64| {
            let c = |k: usize| (f64::from(at[k]) + f64::from(e[k]) * by) as f32;
            self.around_at(v, [c(0), c(1), c(2)])
        };
        let [e1, e2] = &self.axes[v];
        let slope = |e: &[f32; 3]| f64::from(there(e, step) - there(e, -step)) / (2.0 * step);
        let pull = self.pull_of(v, step);
        p.put_out(
            format!(
                "v {watched}: C={} W={} P={} DX={}\nl_thick_parallel: v {watched}: E0={}, E1={}, dE = ({}, {}), e1 = {}, e2 = {}, DX = {}\n",
                one(at),
                one(white),
                one(&pial),
                one(line),
                text("%f", there(&pull, 0.0).into()),
                text("%f", there(&pull, AHEAD).into()),
                text("%2.3f", slope(e1)),
                text("%2.3f", slope(e2)),
                one(e1),
                one(e2),
                three(&pull)
            )
            .as_bytes(),
        );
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
            // (no step, but measured all the same: the vertices are on the sphere)
            self.g.measure(p)?;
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

/// The outer surface's positions replaced, vertex by vertex, by the points that belong to the inner one's vertices; `radius`: the sphere's.
pub(super) fn aim(
    p: &mut Process,
    s: &Shape,
    canonical: Vec<Four>,
    pial: &mut [Four],
    wide: f32,
    radius: f64,
) -> Result<(), Stop> {
    // the axes: how the sphere bends at a vertex, looked at in the inner surface's tangent plane there
    let mut g = s.clone();
    g.place(canonical.clone());
    let axes = g.curvatures(p)?.map(|c| c.planes).unwrap_or_default();
    g.release_all();
    g.release_faces();
    // (it keeps the kind it was read with: chords for distances, no scale for the pull to the areas)
    g.radius = radius;
    // everything by numbers of its own, along a curve over the sphere
    let order = &Arrangement::new(&s.mesh, &canonical).order;
    let new = |f: &[u32; 3]| f.map(|v| order.new_of()[v as usize]);
    let mut file: Vec<u32> = (0..s.mesh.faces().len() as u32).collect();
    file.sort_unstable_by_key(|&f| {
        let [a, b, c] = new(&s.mesh.faces()[f as usize]);
        (a.min(b).min(c), f)
    });
    let faces = file.iter().map(|&f| new(&s.mesh.faces()[f as usize]));
    let mesh = Mesh::new(s.vertices(), faces.collect());
    let at = order.arranged(&canonical);
    let there = |f: usize| !s.is_face_ripped(file[f] as usize);
    let table = FaceTable::new(&mesh, &at, wide, there, s.threads).listed_by(&file);
    let near = Near::new(s, order);
    let first = |v: usize| {
        let corner = mesh.corners().of(v).first();
        corner.map_or(0, |c| c.face() as u32)
    };
    let mut a = Aim {
        g,
        order,
        faces: mesh.faces(),
        follow: Follow::new(&table, &mesh, &at, there, radius, s.threads),
        // (a vertex begins at the corner of a face of its own)
        last: (0..at.len()).map(first).collect(),
        at: Vec::new(),
        white: order.arranged(&s.at),
        pial: order.arranged(pial),
        lines: vec![[0.0; 4]; at.len()],
        near_face: vec![false; at.len()],
        aparts: vec![0.0; near.items.len()],
        near,
        whole: Vec::new(),
        axes: order.arranged(&axes),
        radius,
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
    // (one after the other: a later vertex's point is read from positions that are points already)
    for &v in order.new_of() {
        let v = v as usize;
        let q = [a.at[v][0], a.at[v][1], a.at[v][2]];
        let far = ((q[0] * q[0] + q[1] * q[1]) + q[2] * q[2]).sqrt();
        // (projected once more unless its distance from the middle is the radius to the last digit)
        let q = if none(f64::from(far) - radius) {
            q
        } else {
            onto(q, radius)
        };
        if let Some((Place { face, weights }, within)) = a.follow.place(a.last[v], q, 8) {
            // (the middle of the nearest face, wherever in it the place lies, when none was found in the voxels around)
            let l = if within { weights } else { [1.0 / 3.0; 3] };
            let [x, y, z] = weighted(&a.pial, &a.faces[face as usize], &l);
            a.pial[v] = [x, y, z, 0.0];
        }
    }
    pial.copy_from_slice(&order.restored(&a.pial));
    p.note(
        &FS_2067,
        "a few vertices' points are read from points already found",
    );
    Ok(())
}
