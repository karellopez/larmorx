// SPDX-License-Identifier: Apache-2.0
//! The one measure of a surface that some programs' steps look at: the mean distance from a vertex to its neighbours in use
//! ([`Shape::spacing`]), without the normals, areas and lists of distances that [`Shape::measure`] works out beside it.
//!
//! The number is the same to the last bit. The sum is one of single-precision numbers in double precision: exact, whatever the order, while
//! none is below 2^-7 and their sum is below 2^22 (they are multiples of 2^-30 then), so each pair is measured once, near ones together. And a
//! surface one of whose vertices has no normal, which moves when it is measured (`specs/freesurfer-surfio.md` §40), is left to the measure.

use larmorx_core::wide::{self, Kernel};
use larmorx_fs_core::process::{Process, Stop};

use crate::lanes::LANES;
use crate::mesh::{Mesh, Order};
use crate::shape::{Four, Shape};
use crate::threads::{each, filled, pieces};

/// The pairs of neighbours of a surface whose vertices move, by numbers that follow a curve through space.
pub struct Spacer {
    order: Order,
    mesh: Mesh,
    /// The vertices whose normal is looked at.
    asked: Vec<bool>,
    /// The later neighbours of each vertex, for pairs that count from both ends.
    start: Vec<u32>,
    twice: Vec<u32>,
    /// The pairs that count from one end only: the other vertex is left out.
    once: Vec<[u32; 2]>,
    count: u64,
}

/// A vertex whose faces' unit normals add up to less than this is asked for the sum FreeSurfer makes.
const LEAST: f32 = 0.01;

impl Spacer {
    /// For a surface as it is now; none where its distances are no straight lines or some of its faces are left out.
    pub fn new(s: &Shape) -> Option<Spacer> {
        if crate::distance::along_sphere(s.kind) != Some(false) || s.ripped_faces.is_some() {
            return None;
        }
        let n = s.vertices();
        let used = |v: usize| s.rings.used(v);
        // (rings of one width: who is a neighbour is one the other way round too)
        let all = (0..n).filter(|&v| !s.is_ripped(v)).map(used);
        let hops = all.clone().next()?;
        if all.clone().any(|u| u != hops) || (0..n).any(|v| used(v) != hops) {
            return None;
        }
        let order = s.mesh.arrangement(&s.at).order.clone();
        let mut faces: Vec<[u32; 3]> = (s.mesh.faces().iter())
            .map(|f| f.map(|v| order.new_of()[v as usize]))
            .collect();
        faces.sort_unstable_by_key(|f| (f[0].min(f[1]).min(f[2]), *f));
        let (mut start, mut twice, mut once) = (vec![0], Vec::new(), Vec::new());
        for (i, &v) in order.old_of().iter().enumerate() {
            let there = !s.is_ripped(v as usize);
            for &w in s.rings.within(v as usize, hops).iter().filter(|_| there) {
                let j = order.new_of()[w as usize];
                if s.is_ripped(w as usize) {
                    once.push([i as u32, j]);
                } else if i < j as usize {
                    twice.push(j);
                }
            }
            start.push(twice.len() as u32);
        }
        let count = 2 * twice.len() as u64 + once.len() as u64;
        let mesh = Mesh::new(n, faces);
        let asked = (order.old_of().iter().enumerate())
            .map(|(i, &v)| !s.is_ripped(v as usize) && !mesh.corners().of(i).is_empty());
        let asked = asked.collect();
        (count > 0).then_some(Spacer {
            order,
            mesh,
            asked,
            start,
            twice,
            once,
            count,
        })
    }

    /// The mean distance as [`Shape::measure`] gives it, and the box; every other measure of `s` stays as it was, unless a vertex has no
    /// normal: then all are made.
    pub fn measure(&self, p: &mut Process, s: &mut Shape) -> Result<f64, Stop> {
        let at = filled(s.threads, s.at.len(), |i| {
            s.at[self.order.old_of()[i] as usize]
        });
        let directed = |v: usize| s.has_direction(self.order.old_of()[v] as usize);
        if let Some(mean) = self
            .mean(&at, s.threads)
            .filter(|_| self.have_normals(&at, s.threads, directed))
        {
            s.forget_distances();
            s.measure_bounds();
            return Ok(mean);
        }
        s.measure(p)?;
        Ok(s.spacing())
    }

    fn mean(&self, at: &[Four], threads: usize) -> Option<f64> {
        let n = at.len();
        let mut parts = vec![(0f64, true); n.div_ceil(4096)];
        each(threads, pieces(&mut parts, 1), |(k, to)| {
            let range = k * 4096..n.min((k + 1) * 4096);
            to[0] = wide::run(Part {
                of: self,
                at,
                range,
            });
        });
        let exact = |d: f32| d >= SHORTEST;
        let (mut sum, mut good) = (0.0, parts.iter().all(|p| p.1));
        for &[v, w] in &self.once {
            let d = long(&at[v as usize], &at[w as usize]);
            sum += f64::from(d);
            good &= exact(d);
        }
        let sum = parts.iter().fold(sum, |s, p| s + 2.0 * p.0);
        (good && sum < 4_194_304.0).then(|| sum / self.count as f64)
    }

    /// Whether the unit normals of every vertex's faces add up to a direction: beyond doubt, or as the measure itself finds it (`directed`; a
    /// vertex whose faces are folded onto each other).
    fn have_normals(
        &self,
        at: &[Four],
        threads: usize,
        directed: impl Fn(usize) -> bool + Sync,
    ) -> bool {
        let faces = self.mesh.faces();
        let mut normals = vec![[0f32; 4]; faces.len()];
        each(threads, pieces(&mut normals, 8192), |(first, to)| {
            wide::run(Normals {
                at,
                faces: &faces[first..][..to.len()],
                to,
            });
        });
        let corners = self.mesh.corners();
        let mut good = vec![true; at.len().div_ceil(8192)];
        each(threads, pieces(&mut good, 1), |(k, to)| {
            let range = k * 8192..at.len().min((k + 1) * 8192);
            to[0] = range.filter(|&v| self.asked[v]).all(|v| {
                let mut n = [0f32; 3];
                for c in corners.of(v) {
                    let own = &normals[c.face()];
                    n = std::array::from_fn(|k| n[k] + own[k]);
                }
                n[0] * n[0] + n[1] * n[1] + n[2] * n[2] > LEAST * LEAST || directed(v)
            });
        });
        !good.contains(&false)
    }
}

/// The shortest distance whose sums are exact, mm.
const SHORTEST: f32 = 0.007_812_5;

/// The distance between two places, as [`Shape::measure_distances`] has it.
#[inline(always)]
fn long(p: &Four, q: &Four) -> f32 {
    let (x, y, z) = (p[0] - q[0], p[1] - q[1], p[2] - q[2]);
    (z * z + (y * y + x * x)).sqrt()
}

/// The sum of some vertices' distances to their later neighbours, and whether none is too short for it to be exact.
struct Part<'a> {
    of: &'a Spacer,
    at: &'a [Four],
    range: std::ops::Range<usize>,
}

impl Kernel for Part<'_> {
    type Out = (f64, bool);
    #[inline(always)]
    fn run<const BYTES: usize>(self) -> (f64, bool) {
        let (start, at) = (&self.of.start, self.at);
        let mut sum = 0.0;
        let mut good = true;
        for v in self.range {
            let p = &at[v];
            for near in self.of.twice[start[v] as usize..start[v + 1] as usize].chunks(LANES) {
                // (what lies beyond the list is a vertex 1 mm away, and is taken off again)
                let mut q = [[p[0] + 1.0; LANES], [p[1]; LANES], [p[2]; LANES]];
                for (l, &w) in near.iter().enumerate() {
                    let w = &at[w as usize];
                    (q[0][l], q[1][l], q[2][l]) = (w[0], w[1], w[2]);
                }
                let mut d = [0f32; LANES];
                for l in 0..LANES {
                    let (x, y, z) = (p[0] - q[0][l], p[1] - q[1][l], p[2] - q[2][l]);
                    d[l] = (z * z + (y * y + x * x)).sqrt();
                }
                for d in &mut d[near.len()..] {
                    *d = 1.0;
                }
                let mut own = 0.0;
                for d in d {
                    own += f64::from(d);
                    // (a number that is none is no such number)
                    good &= d >= SHORTEST;
                }
                sum += own - (LANES - near.len()) as f64;
            }
        }
        (sum, good)
    }
}

/// Some faces' normals, of length 1 but for the last digits; nothing where a face has hardly any area.
struct Normals<'a> {
    at: &'a [Four],
    faces: &'a [[u32; 3]],
    to: &'a mut [Four],
}

impl Kernel for Normals<'_> {
    type Out = ();
    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        for (faces, to) in self.faces.chunks(LANES).zip(self.to.chunks_mut(LANES)) {
            let mut c = [[[0f32; LANES]; 3]; 3];
            for (l, f) in faces.iter().enumerate() {
                for (k, &v) in f.iter().enumerate() {
                    let p = &self.at[v as usize];
                    (c[k][0][l], c[k][1][l], c[k][2][l]) = (p[0], p[1], p[2]);
                }
            }
            let mut n = [[0f32; LANES]; 3];
            for l in 0..LANES {
                let u: [f32; 3] = [0, 1, 2].map(|i| c[1][i][l] - c[0][i][l]);
                let w: [f32; 3] = [0, 1, 2].map(|i| c[2][i][l] - c[0][i][l]);
                let x = u[1] * w[2] - u[2] * w[1];
                let y = u[2] * w[0] - u[0] * w[2];
                let z = u[0] * w[1] - u[1] * w[0];
                let long = (x * x + y * y + z * z).sqrt();
                let by = if long > 1e-12 { 1.0 / long } else { 0.0 };
                (n[0][l], n[1][l], n[2][l]) = (x * by, y * by, z * by);
            }
            for (l, to) in to.iter_mut().enumerate() {
                *to = [n[0][l], n[1][l], n[2][l], 0.0];
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use larmorx_core::defects::UpstreamDefects::Reproduce;
    use larmorx_fs_core::Environment;

    use super::*;

    /// A sheet of waves with vertices left out, one place where two vertices meet, one where a vertex has no normal: the number, the places
    /// and the box of the measure.
    #[test]
    fn beside_the_measure() {
        let n = 40u32;
        let height = |i: u32| ((i * i) % 17) as f32 / 23.0;
        let sheet: Vec<Four> = (0..n * n)
            .map(|v| {
                [
                    (v % n) as f32 * 0.8,
                    (v / n) as f32 * 0.9,
                    height(v % n) + height(v / n),
                    0.0,
                ]
            })
            .collect();
        let corner = (0..(n - 1) * (n - 1)).map(|k| k / (n - 1) * n + k % (n - 1));
        let faces: Vec<[u32; 3]> = corner
            .flat_map(|a| [[a, a + 1, a + n], [a + 1, a + n + 1, a + n]])
            .collect();
        for case in 0..4 {
            let mut at = sheet.clone();
            if case == 1 {
                at[405] = at[406].map(|c| c + 1e-4);
            }
            if case == 2 {
                // (all of a vertex's faces at one point)
                for v in [820, 819, 821, 780, 860, 781, 859] {
                    at[v] = at[820];
                }
            }
            for threads in [1, 3] {
                let mut s = Shape::new(
                    Arc::new(Mesh::new(at.len(), faces.clone())),
                    at.clone(),
                    threads,
                );
                let env = Environment::from_pairs([("OMP_NUM_THREADS", "1")]);
                let sink = || Box::new(std::io::sink());
                let mut p = Process::new(env, Reproduce, sink(), sink());
                s.set_hops(&mut p, 2).unwrap();
                for v in (0..at.len()).filter(|v| case == 3 && v % 11 == 5) {
                    s.rip(v);
                }
                let mut want = s.clone();
                want.measure(&mut p).unwrap();
                let spacer = Spacer::new(&s).unwrap();
                let got = spacer.measure(&mut p, &mut s).unwrap();
                assert_eq!(got.to_bits(), want.spacing().to_bits(), "case {case}");
                assert!(s.at == want.at && s.bounds.centre == want.bounds.centre);
                assert_eq!(
                    s.distance.values().is_some(),
                    case == 1 || case == 2,
                    "case {case}"
                );
            }
        }
    }
}
