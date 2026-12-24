// SPDX-License-Identifier: Apache-2.0
//! The neighbours in use (§88) and the distances to them (§15, §20): straight, or along a sphere.

use std::sync::Arc;

use larmorx_core::defects::FS_357;
use larmorx_core::wide::{self, Kernel};
use larmorx_fs_core::process::{Process, Stop};

use crate::real::{Exact, Plain, Real, less, three};
use crate::rings::Found;
use crate::shape::{Distances, Four, Shape, failed, form};
use crate::threads::each;

const TOPOLOGY: &str = "mrisurf_topology.cpp";
const METRIC: &str = "mrisurf_metricProperties.cpp";
const WORKER: &str = "mrisComputeVertexDistancesWkr_extracted.h";
/// The most hops a search goes.
const MOST_HOPS: i32 = 50;

/// Whether distances on this kind of surface go along a sphere (§4); `None` for a kind there is not.
pub(crate) fn along_sphere(kind: i32) -> Option<bool> {
    match kind {
        form::SPHERE | form::PARAMETERIZED_SPHERE => Some(true),
        form::SURFACE..=form::PIAL_SURFACE => Some(false),
        _ => None,
    }
}

/// The straight distance (§20).
#[inline(always)]
fn straight<R: Real>(p: [f32; 3], q: [f32; 3]) -> f32 {
    let [x, y, z] = less::<R>(p, q);
    R::sqrt(R::add(R::mul(z, z), R::add(R::mul(y, y), R::mul(x, x))))
}

/// A position's length and direction (`specs/freesurfer-maths.md` §8.5's normalised load).
#[inline(always)]
fn direction<R: Real>(p: [f32; 3]) -> ([f32; 3], f32) {
    let [x, y, z] = p.map(R::wide);
    let len = R::narrow(R::sqrt64(R::add64(
        R::add64(R::mul64(x, x), R::mul64(y, y)),
        R::mul64(z, z),
    )));
    if len == 0.0 {
        return ([1.0, 0.0, 0.0], len);
    }
    let by = R::div(1.0, len);
    (p.map(|c| R::mul(c, by)), len)
}

/// The distance along the sphere from a vertex of direction `u` and length `r` to the position `q` of length `l`.
#[inline(always)]
fn along<R: Real>(u: [f32; 3], r: f32, q: [f32; 3], l: f32) -> f32 {
    let (a, b) = (u.map(R::wide), q.map(R::wide));
    let dot = R::narrow(R::add64(
        R::add64(R::mul64(a[0], b[0]), R::mul64(a[1], b[1])),
        R::mul64(b[2], a[2]),
    ));
    let norm = if dot.abs() > l { dot.abs() } else { l };
    let c = R::wide(R::div(dot, norm));
    let angle = if c < f64::from(0.99f32) {
        R::narrow(larmorx_core::math::acos(c))
    } else {
        R::narrow(R::sqrt64(R::mul64(2.0, R::sub64(1.0, c))))
    };
    R::mul(angle.abs(), r)
}

/// The neighbours worked on side by side.
const SIDE: usize = 8;

/// The distances of the vertices from `first` on, whose lists begin at place `base`.
struct Lengths<'a> {
    s: &'a Shape,
    at: &'a [Four],
    /// The vertices' lengths, on a sphere.
    length: Option<&'a [f32]>,
    first: usize,
    count: usize,
    base: usize,
    to: &'a mut [f32],
}

/// The vertices whose errors are added up side by side.
pub(crate) const GROUP: usize = 4;
/// The most neighbours of a vertex in such a group.
pub(crate) const MANY: usize = 256;

/// The sums of the squared differences between four vertices' distances along the sphere, times `scale`, and the original ones, without the
/// distances being kept. `None` when something asks for more care: a number that is none, a distance of 0 or too large, a longer list.
pub(crate) struct Look<'a> {
    pub s: &'a Shape,
    /// The vertices' lengths.
    pub length: &'a [f32],
    pub was: &'a [f32],
    pub first: usize,
    pub scale: f64,
    /// Original distances from here on are none.
    pub far: f32,
}

impl Kernel for Look<'_> {
    type Out = Option<[f64; GROUP]>;

    #[inline(always)]
    fn run<const BYTES: usize>(self) -> Option<[f64; GROUP]> {
        let rings = &*self.s.rings;
        let at = &self.s.at[..];
        let mut terms = [[0f64; GROUP]; MANY];
        let mut most = 0;
        for k in 0..GROUP {
            let v = self.first + k;
            let places = rings.places(v, rings.used[v]);
            if places.len() > MANY - SIDE {
                return None;
            }
            most = most.max(places.len());
            let p = three(&at[v]);
            let (u, r) = direction::<Plain>(p);
            let wide = u.map(f64::from);
            let lists = rings.items[places.clone()].chunks(SIDE);
            for (j, (near, was)) in lists.zip(self.was[places].chunks(SIDE)).enumerate() {
                let mut q = [[0f32; SIDE]; 3];
                let mut l = [1f32; SIDE];
                for (i, &w) in near.iter().enumerate() {
                    let w = w as usize;
                    for k in 0..3 {
                        q[k][i] = at[w][k];
                    }
                    l[i] = self.length[w];
                }
                let (mut c, mut d) = ([0f64; SIDE], [0f32; SIDE]);
                for i in 0..SIDE {
                    let dot = (wide[0] * f64::from(q[0][i])
                        + wide[1] * f64::from(q[1][i])
                        + f64::from(q[2][i]) * wide[2]) as f32;
                    let norm = if dot.abs() > l[i] { dot.abs() } else { l[i] };
                    c[i] = f64::from(dot / norm);
                    d[i] = ((2.0 * (1.0 - c[i])).sqrt() as f32).abs() * r;
                }
                let wide_angle = |c: f64| c < f64::from(0.99f32);
                if c.iter().fold(false, |any, &c| any | wide_angle(c)) {
                    for (d, &c) in d.iter_mut().zip(&c).take(near.len()) {
                        if wide_angle(c) {
                            *d = (larmorx_core::math::acos(c) as f32).abs() * r;
                        }
                    }
                }
                let mut before = [1f32; SIDE];
                before[..was.len()].copy_from_slice(was);
                let mut odd = false;
                let mut own = [0f64; SIDE];
                for i in 0..SIDE {
                    let there = i < near.len();
                    let e = self.scale * f64::from(d[i]) - f64::from(before[i]);
                    own[i] = if there { e * e } else { 0.0 };
                    let some = (before[i] < self.far) & (f64::from(before[i]).abs() >= 1e-15);
                    odd |= there & (!some | e.is_nan() | (l[i] < f32::EPSILON));
                }
                if odd {
                    return None;
                }
                for (row, t) in terms[j * SIDE..].iter_mut().zip(own) {
                    row[k] = t;
                }
            }
        }
        // (a shorter list adds zeros, which change nothing)
        let mut sums = [0f64; GROUP];
        for row in &terms[..most] {
            for (s, t) in sums.iter_mut().zip(row) {
                *s += t;
            }
        }
        Some(sums)
    }
}

/// The straight distances from `p` to some of its neighbours.
#[inline(always)]
fn straight_to(at: &[Four], p: [f32; 3], near: &[u32], to: &mut [f32]) {
    for (near, to) in near.chunks(SIDE).zip(to.chunks_mut(SIDE)) {
        let mut q = [[0f32; SIDE]; 3];
        for (i, &w) in near.iter().enumerate() {
            let w = &at[w as usize];
            for k in 0..3 {
                q[k][i] = w[k];
            }
        }
        let mut d = [0f32; SIDE];
        for i in 0..SIDE {
            d[i] = straight::<Plain>(p, [q[0][i], q[1][i], q[2][i]]);
        }
        to.copy_from_slice(&d[..to.len()]);
        if d.iter().any(|d| d.is_nan()) {
            for (i, to) in to.iter_mut().enumerate() {
                *to = straight::<Exact>(p, [q[0][i], q[1][i], q[2][i]]);
            }
        }
    }
}

/// The distances along the sphere from `p` to some of its neighbours, of the given lengths.
#[inline(always)]
fn along_to(s: &Shape, at: &[Four], length: &[f32], p: [f32; 3], near: &[u32], to: &mut [f32]) {
    let (u, r) = direction::<Plain>(p);
    let wide = u.map(f64::from);
    let whole = s.ripped.is_none();
    for (near, to) in near.chunks(SIDE).zip(to.chunks_mut(SIDE)) {
        let mut q = [[0f32; SIDE]; 3];
        let mut l = [1f32; SIDE];
        for (i, &w) in near.iter().enumerate() {
            let w = w as usize;
            for k in 0..3 {
                q[k][i] = at[w][k];
            }
            l[i] = length[w];
        }
        // the cosine, and the distance where the angle is small, which it nearly always is
        let (mut c, mut d) = ([0f64; SIDE], [0f32; SIDE]);
        for i in 0..SIDE {
            let dot = (wide[0] * f64::from(q[0][i])
                + wide[1] * f64::from(q[1][i])
                + f64::from(q[2][i]) * wide[2]) as f32;
            let norm = if dot.abs() > l[i] { dot.abs() } else { l[i] };
            c[i] = f64::from(dot / norm);
            d[i] = ((2.0 * (1.0 - c[i])).sqrt() as f32).abs() * r;
        }
        // (a place without a neighbour counts as an ordinary one)
        let mut odd = false;
        for i in 0..SIDE {
            let there = i < near.len();
            odd |= there & ((l[i] < f32::EPSILON) | (c[i] < f64::from(0.99f32)) | d[i].is_nan());
        }
        if whole && !odd {
            to.copy_from_slice(&d[..to.len()]);
            continue;
        }
        for (i, (&w, to)) in near.iter().zip(to).enumerate() {
            let w = w as usize;
            *to = if l[i] < f32::EPSILON || s.is_ripped(w) {
                0.0
            } else if c[i] < f64::from(0.99f32) || d[i].is_nan() {
                let (u, r) = direction::<Exact>(p);
                along::<Exact>(u, r, three(&at[w]), l[i])
            } else {
                d[i]
            };
        }
    }
}

impl Kernel for Lengths<'_> {
    type Out = ();

    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        let rings = &*self.s.rings;
        for v in self.first..self.first + self.count {
            if self.s.is_ripped(v) {
                continue;
            }
            let places = rings.places(v, rings.used[v]);
            let near = &rings.items[places.clone()];
            let to = &mut self.to[places.start - self.base..places.end - self.base];
            let p = three(&self.at[v]);
            match self.length {
                None => straight_to(self.at, p, near, to),
                Some(length) => along_to(self.s, self.at, length, p, near, to),
            }
        }
    }
}

/// The positions' distances from 0.
pub(crate) fn lengths_of(at: &[Four]) -> Vec<f32> {
    at.iter()
        .map(|p| {
            let l = direction::<Plain>(three(p)).1;
            if l.is_nan() {
                direction::<Exact>(three(p)).1
            } else {
                l
            }
        })
        .collect()
}

impl Shape {
    /// The distances forgotten (§15: freed).
    pub fn forget_distances(&mut self) {
        self.pending = false;
        let old = std::mem::take(&mut self.distance);
        // (its memory serves the next ones)
        self.spare = old.values.or(self.spare.take());
    }

    /// The original distances forgotten, their hops kept.
    pub fn forget_original_distances(&mut self) {
        let hops = self.original_distance.hops;
        self.original_distance = Distances {
            hops,
            ..Distances::default()
        };
    }

    /// The mean number of neighbours in use over the vertices there are.
    pub(crate) fn count_neighbours(&mut self) {
        let (mut sum, mut n) = (0i64, 0i32);
        for v in 0..self.vertices() {
            if !self.is_ripped(v) {
                sum += self.rings.places(v, self.rings.used[v]).len() as i64;
                n += 1;
            }
        }
        self.mean_neighbours = larmorx_fs_core::sse::div32(sum as f32, n as f32);
    }

    /// The distances from these positions to the neighbours in use, on a surface of the kind (§20): `None` when no vertex
    /// has a neighbour. `spare`: a list of them no longer wanted.
    fn lengths(&self, at: &[Four], sphere: bool, spare: Option<Vec<f32>>) -> Option<Vec<f32>> {
        let n = self.vertices();
        let rings = &*self.rings;
        let any = (0..n).any(|v| !self.is_ripped(v) && rings.known[v] > 0 && rings.count[v][2] > 0);
        if !any {
            return None;
        }
        let length: Option<Vec<f32>> = sphere.then(|| lengths_of(at));
        let mut values = match spare {
            // (beyond the rings in use it keeps what it held, as FreeSurfer's lists do)
            Some(v) if v.len() == rings.items.len() => v,
            _ => larmorx_core::pages::zeros::<f32>(rings.items.len()),
        };
        // the vertices in pieces, each with its part of the lists
        let size = n.div_ceil(self.threads * 4).max(1);
        let mut jobs = Vec::new();
        let mut rest = &mut values[..];
        for first in (0..n).step_by(size) {
            let count = size.min(n - first);
            let (base, end) = (
                rings.start[first] as usize,
                rings.start[first + count] as usize,
            );
            let (to, more) = rest.split_at_mut(end - base);
            rest = more;
            jobs.push(Lengths {
                s: self,
                at,
                length: length.as_deref(),
                first,
                count,
                base,
                to,
            });
        }
        each(self.threads, jobs, wide::run);
        Some(values)
    }

    /// §20's checks of the hops, and the way a kind measures.
    fn way(&self, p: &mut Process, hops: i32, kind: i32) -> Result<bool, Stop> {
        if hops <= 0 {
            return Err(failed(p, WORKER, 15, "0 < new_dist_nsize"));
        }
        if hops > 3 {
            return Err(failed(p, WORKER, 16, "new_dist_nsize <= 3"));
        }
        along_sphere(kind).ok_or_else(|| failed(p, "mrisurf_base.cpp", 63, "false"))
    }

    /// The distances to the neighbours in use computed (`mrisComputeVertexDistances`).
    pub fn measure_distances(&mut self, p: &mut Process) -> Result<(), Stop> {
        self.pending = false;
        let sphere = self.way(p, self.hops, self.kind)?;
        let spare = self.distance.values.take().or_else(|| self.spare.take());
        self.distance = Distances {
            values: self.lengths(&self.at, sphere, spare),
            without: self.ripped.clone(),
            hops: self.hops,
        };
        Ok(())
    }

    /// The original distances computed from the original positions (`mrisComputeOriginalVertexDistances`).
    pub fn measure_original_distances(&mut self, p: &mut Process) -> Result<(), Stop> {
        let sphere = self.way(p, self.hops, self.original_kind)?;
        let at = self.positions(crate::shape::set::ORIGINAL).into_owned();
        self.original_distance = Distances {
            values: self.lengths(&at, sphere, None),
            without: self.ripped.clone(),
            hops: self.hops,
        };
        Ok(())
    }

    /// `MRISresetNeighborhoodSize(surface, hops)` (§88): the neighbours in use of every vertex there is.
    pub fn reset_hops(&mut self, p: &mut Process, hops: i32) -> Result<(), Stop> {
        let mut size = hops;
        let ripped = self.ripped.clone();
        let rings = Arc::make_mut(&mut self.rings);
        for v in 0..rings.used.len() {
            if ripped.as_ref().is_some_and(|r| r[v]) {
                continue;
            }
            let known = rings.known[v];
            if (1..=3).contains(&hops) {
                if hops > i32::from(known) {
                    return Err(failed(p, TOPOLOGY, 821, "nsize <= vt->nsizeMax"));
                }
                rings.used[v] = hops as u8;
                continue;
            }
            if known == 0 {
                return Err(failed(p, TOPOLOGY, 971, "vt->nsizeMax > 0"));
            }
            if size < 0 {
                size = i32::from(known);
            }
            if size != i32::from(known) {
                return Err(failed(p, TOPOLOGY, 974, "new_mris_nsize == vt->nsizeMax"));
            }
            rings.used[v] = known;
        }
        self.hops = size;
        self.count_neighbours();
        Ok(())
    }

    /// `MRISsetNeighborhoodSizeAndDist(surface, hops)` (§88): that many hops in use, their distances known.
    pub fn set_hops(&mut self, p: &mut Process, hops: i32) -> Result<(), Stop> {
        if !(1..=3).contains(&hops) {
            return Err(failed(p, METRIC, 4276, "1 <= nsize && nsize < 4"));
        }
        // (the three rings are always there; FreeSurfer looks for them here, and not around a vertex that was taken out)
        if hops > self.hops_known && self.ripped.as_ref().is_some_and(|r| r.contains(&true)) {
            return Err(failed(p, TOPOLOGY, 1246, "!v->ripflag"));
        }
        self.hops_known = self.hops_known.max(hops);
        self.reset_hops(p, hops)?;
        if self.distance.hops < hops {
            let original = self.original_distance.values.is_some();
            self.measure_distances(p)?;
            if original {
                self.measure_original_distances(p)?;
            }
        }
        if self.distance.values.is_none() && self.distance.hops != 0 {
            return Err(failed(p, METRIC, 4260, "mris->dist_nsize == 0"));
        }
        Ok(())
    }

    /// `MRISfindNeighborsAtVertex(surface, v, hops, room, ...)` (§88): vertex `v`'s neighbours within `hops` hops, nearest
    /// rings first, and how many hops away each is. A ripped vertex on the way ends what was known: the rings from there on
    /// are searched again and kept in its place.
    pub fn neighbours_within(
        &mut self,
        p: &mut Process,
        v: usize,
        hops: i32,
        room: usize,
    ) -> Result<(Vec<u32>, Vec<i32>), Stop> {
        if self.is_ripped(v) {
            return Err(failed(p, TOPOLOGY, 1246, "!v->ripflag"));
        }
        if hops > MOST_HOPS {
            return Err(failed(
                p,
                TOPOLOGY,
                1250,
                "nlinks <= MRIS_MAX_NEIGHBORHOOD_LINKS",
            ));
        }
        let mut found = Found::new(self.vertices());
        found.begin();
        found.first(v as u32);
        let (mut list, mut far) = (Vec::new(), Vec::new());
        let rings = &*self.rings;
        let mut ends = [0usize; 3];
        // the rings known, up to the first that has lost a vertex
        let mut known = 0;
        let mut lost = false;
        for h in 1..=hops.min(i32::from(rings.known[v])) {
            let from = if h == 1 {
                0
            } else {
                rings.places(v, h as u8 - 1).len()
            };
            for &w in &rings.within(v, h as u8)[from..] {
                if self.is_ripped(w as usize) {
                    lost = true;
                    continue;
                }
                if found.first(w) {
                    list.push(w);
                    far.push(h);
                }
            }
            if lost {
                break;
            }
            known = h;
            ends[h as usize - 1] = list.len();
        }
        if hops < 1 {
            return Err(failed(p, TOPOLOGY, 1310, "ringLinks >= 2"));
        }
        if lost {
            p.note(
                &FS_357,
                "a neighbour search over a ripped vertex ends its ring where it was filled (FreeSurfer reads list entries it did not fill)",
            );
        }
        let near = self.mesh.clone();
        let near = near.neighbours();
        for h in known + 1..=hops {
            // (from the ring before; a damaged ring keeps what it already gave)
            let before: Vec<u32> = if h == 1 {
                vec![v as u32]
            } else {
                let ring = |f: &i32| *f == h - 1;
                list.iter()
                    .zip(&far)
                    .filter(|(_, f)| ring(f))
                    .map(|(&u, _)| u)
                    .collect()
            };
            for u in before {
                for &w in near.of(u as usize) {
                    if !self.is_ripped(w as usize) && found.first(w) {
                        list.push(w);
                        far.push(h);
                    }
                }
            }
            if h <= 3 {
                ends[h as usize - 1] = list.len();
            }
        }
        if list.len() > room {
            return Err(self.too_many(p, v, &list, &far, room, known));
        }
        let keep = hops.min(3);
        if known < keep {
            let rings = Arc::make_mut(&mut self.rings);
            let at = rings.start[v] as usize;
            for (k, c) in rings.count[v].iter_mut().enumerate() {
                *c = ends[k.min(keep as usize - 1)] as u16;
            }
            let n = ends[keep as usize - 1];
            rings.items[at..at + n].copy_from_slice(&list[..n]);
            rings.known[v] = keep as u8;
            rings.used[v] = rings.used[v].min(keep as u8);
        }
        Ok((list, far))
    }

    /// The end of a search that found more than the caller has room for.
    fn too_many(
        &self,
        p: &mut Process,
        v: usize,
        list: &[u32],
        far: &[i32],
        room: usize,
        known: i32,
    ) -> Stop {
        let mut t = format!(
            "MRISfindNeighborsAtVertex: vno:{v} has {} neighbours, but listCapacity is {room}\n",
            list.len()
        );
        let near = self.mesh.neighbours();
        for (&w, &h) in list.iter().zip(far) {
            if h <= known {
                t += &format!("  vnoCandidate:{w} known to be in ring:{h}\n");
                continue;
            }
            // the first vertex of the ring before that has it as a neighbour
            let before = list
                .iter()
                .zip(far)
                .filter(|(_, f)| **f == h - 1)
                .map(|(&u, _)| u)
                .find(|&u| near.of(u as usize).contains(&w))
                .unwrap_or(v as u32);
            let place = near
                .of(before as usize)
                .iter()
                .position(|&x| x == w)
                .unwrap_or(0);
            t += &format!("  vnoCandidate:{w} is neighbour of vno:{before} in ring:{place}\n");
        }
        p.put_out(t.as_bytes());
        failed(p, TOPOLOGY, 1409, "false")
    }
}
