// SPDX-License-Identifier: Apache-2.0
//! The distances a vertex keeps while the surface spreads over the sphere (`specs/freesurfer-mris-sphere.md` §4.3): those to its first
//! three rings, straight, and to a few vertices of each farther ring, drawn at random but apart from each other, along the edges.
//!
//! Every vertex draws from a stream of its own, begun from the seed and the vertex's number in the file: the draw is the same for any
//! number of threads and any numbering in memory.

use larmorx_core::math::cos;

use super::{Globe, Pairs, Patch, Places16};
use crate::average::BLOCK;
use crate::lanes::LANES;
use crate::patches::Pack;
use crate::rings::Found;
use crate::shape::Four;
use crate::threads::each;

/// A path along edges is longer than the way across the faces.
const LONGER: f32 = 1.09;

/// Which distances are kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Reach {
    /// The rings kept whole.
    pub whole: usize,
    /// The farthest ring, and how many of its vertices, and of each ring's from `whole` on.
    pub rings: usize,
    pub each: usize,
    pub seed: u64,
}

/// Vertex by vertex, the neighbours by the arrangement's numbers and the distances to them on the original surface, mm.
#[derive(Clone, Debug, Default)]
pub struct Rings7 {
    start: Vec<u32>,
    /// How many of each list are of the whole rings.
    whole: Vec<u16>,
    near: Vec<u32>,
    distance: Vec<f32>,
}

/// A stream of numbers (Steele, Lea and Flood's splitmix64).
struct Stream(u64);

impl Stream {
    fn new(seed: u64, vertex: u32) -> Stream {
        let mut s = Stream(seed);
        let first = s.next();
        Stream(first ^ (u64::from(vertex) + 1).wrapping_mul(0xd6e8_feb8_6659_fd93))
    }

    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let z = (self.0 ^ self.0 >> 30).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        let z = (z ^ z >> 27).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ z >> 31
    }

    /// One of `n`.
    fn below(&mut self, n: usize) -> usize {
        ((self.next() >> 32) * n as u64 >> 32) as usize
    }
}

fn length(p: &Four, q: &Four) -> f32 {
    let d = [q[0] - p[0], q[1] - p[1], q[2] - p[2]];
    (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
}

/// The search around one vertex after the other.
struct Search<'a> {
    start: &'a [u32],
    near: &'a [u32],
    at: &'a [Four],
    reach: Reach,
    /// The cosines of the angles two drawn vertices are at least apart, each three quarters of the one before.
    apart: Vec<f32>,
    found: Found,
    /// Of each vertex found: its ring and its distance along the edges.
    ring: Vec<u8>,
    along: Vec<f32>,
    /// The vertices found, and where each ring ends.
    all: Vec<u32>,
    ends: Vec<usize>,
}

impl Search<'_> {
    fn list(&self, v: u32) -> &[u32] {
        &self.near[self.start[v as usize] as usize..self.start[v as usize + 1] as usize]
    }

    /// The least way to `w` by an edge from a neighbour of ring `r`.
    fn by_edge(&self, w: u32, r: u8, from: f32) -> f32 {
        let p = &self.at[w as usize];
        let mut best = from;
        for &u in self.list(w) {
            if self.ring[u as usize] == r {
                let d = length(p, &self.at[u as usize]) / LONGER + self.along[u as usize];
                best = if d < best { d } else { best };
            }
        }
        best
    }

    /// The rings around `v`.
    fn walk(&mut self, v: u32) {
        self.all.clear();
        self.ends.clear();
        self.found.begin();
        self.found.first(v);
        self.all.push(v);
        self.ring[v as usize] = 0;
        self.along[v as usize] = 0.0;
        self.ends.push(1);
        let mut from = 0;
        for r in 1..=self.reach.rings as u8 {
            let end = self.all.len();
            for i in from..end {
                let u = self.all[i] as usize;
                for k in self.start[u] as usize..self.start[u + 1] as usize {
                    let w = self.near[k];
                    if self.found.first(w) {
                        self.ring[w as usize] = r;
                        self.all.push(w);
                    }
                }
            }
            from = end;
            for i in end..self.all.len() {
                let w = self.all[i];
                self.along[w as usize] = if r <= 2 {
                    length(&self.at[v as usize], &self.at[w as usize])
                } else {
                    self.by_edge(w, r - 1, f32::MAX)
                };
            }
            for i in end..self.all.len() {
                let w = self.all[i];
                let d = self.by_edge(w, r, self.along[w as usize]);
                self.along[w as usize] = d;
            }
            self.ends.push(self.all.len());
        }
        // (the next search sees none of these rings)
        for &w in &self.all {
            self.ring[w as usize] = u8::MAX;
        }
    }

    /// `count` vertices of the ring `list`, apart as seen from `v`.
    fn draw(&self, v: u32, list: &[u32], random: &mut Stream, taken: &mut Vec<(usize, [f32; 3])>) {
        taken.clear();
        let p = self.at[v as usize];
        let toward = |w: u32| {
            let q = &self.at[w as usize];
            let l = length(&p, q);
            let by = if l > 0.0 { 1.0 / l } else { 0.0 };
            [(q[0] - p[0]) * by, (q[1] - p[1]) * by, (q[2] - p[2]) * by]
        };
        let (mut tries, mut angle) = (0, 0);
        while taken.len() < self.reach.each {
            let i = random.below(list.len());
            if taken.iter().any(|t| t.0 == i) {
                continue;
            }
            let u = toward(list[i]);
            let most = self.apart.get(angle).copied().unwrap_or(2.0);
            let near = |t: &(usize, [f32; 3])| t.1[0] * u[0] + t.1[1] * u[1] + t.1[2] * u[2] > most;
            tries += 1;
            if !taken.iter().any(near) {
                taken.push((i, u));
                tries = 0;
            } else if tries > list.len() {
                angle += 1;
                tries = 0;
            }
        }
    }
}

impl Globe {
    /// The neighbours `reach` asks for and the distances to them on the surface of the positions `original` (in the file's order).
    #[must_use]
    pub fn measure(&self, original: &[Four], reach: Reach) -> Rings7 {
        let (start, near) = self.arrangement.lists();
        let order = &self.arrangement.order;
        let at = order.arranged(original);
        let n = at.len();
        let mut parts: Vec<Rings7> = vec![Rings7::default(); n.div_ceil(BLOCK)];
        let first = 0.9 * 2.0 * std::f64::consts::PI / reach.each.max(1) as f64;
        let apart: Vec<f32> = (0..60)
            .map(|k| cos(first * 0.75f64.powi(k)) as f32)
            .collect();
        let jobs: Vec<_> = parts.iter_mut().enumerate().collect();
        each(self.threads, jobs, |(k, part): (usize, &mut Rings7)| {
            let mut s = Search {
                start: &start,
                near,
                at: &at,
                reach,
                apart: apart.clone(),
                found: Found::new(n),
                ring: vec![u8::MAX; n],
                along: vec![0.0; n],
                all: Vec::with_capacity(512),
                ends: Vec::with_capacity(reach.rings + 1),
            };
            let mut taken = Vec::with_capacity(reach.each);
            for v in (k * BLOCK) as u32..((k + 1) * BLOCK).min(n) as u32 {
                part.start.push(part.near.len() as u32);
                s.walk(v);
                let ends = |r: usize| s.ends.get(r).copied().unwrap_or(s.all.len());
                for &w in &s.all[1..ends(reach.whole)] {
                    part.near.push(w);
                    part.distance.push(length(&at[v as usize], &at[w as usize]));
                }
                part.whole.push((ends(reach.whole) - 1) as u16);
                let mut random = Stream::new(reach.seed, order.old_of()[v as usize]);
                for r in reach.whole.max(1)..=reach.rings {
                    if reach.each == 0 || r < reach.whole {
                        continue;
                    }
                    let list = &s.all[ends(r - 1)..ends(r)];
                    if list.len() <= reach.each {
                        part.near.extend_from_slice(list);
                        part.distance
                            .extend(list.iter().map(|&w| s.along[w as usize]));
                        continue;
                    }
                    s.draw(v, list, &mut random, &mut taken);
                    for &(i, _) in &taken {
                        part.near.push(list[i]);
                        part.distance.push(s.along[list[i] as usize]);
                    }
                }
            }
        });
        let mut all = Rings7::default();
        for p in parts {
            let base = all.near.len() as u32;
            all.start.extend(p.start.iter().map(|s| s + base));
            all.whole.extend(p.whole);
            all.near.extend(p.near);
            all.distance.extend(p.distance);
        }
        all.start.push(all.near.len() as u32);
        all.settled(self.threads)
    }

    /// The distances `rings` kept from now on.
    pub fn keep(&mut self, rings: &Rings7) {
        let n = self.vertices();
        self.mean_neighbours = rings.near.len() as f64 / n as f64;
        let by = (1.0 / self.scale.length()) as f32;
        let patches: Vec<_> = self.patches.iter_mut().enumerate().collect();
        each(self.threads, patches, |(k, patch): (usize, &mut Patch)| {
            patch.pack(k, n, rings, by);
        });
    }

    /// Whether every patch has room for its neighbours.
    pub fn has_room(&self) -> bool {
        self.patches.iter().all(|p| p.all.len() <= super::ROOM)
    }
}

impl Rings7 {
    /// Every distance added up, mm.
    pub fn total(&self) -> f64 {
        let part = |d: &[f32]| d.iter().map(|&d| f64::from(d)).sum::<f64>();
        self.distance.chunks(1 << 16).map(part).sum()
    }

    /// The first `rings` rings alone, whose distances are straight.
    #[must_use]
    pub fn whole_rings(&self, rings: usize, globe: &Globe) -> Rings7 {
        let (start, _) = globe.arrangement.lists();
        let mut out = Rings7::default();
        for v in 0..self.whole.len() {
            out.start.push(out.near.len() as u32);
            // (the first ring begins each list)
            let many = if rings == 1 {
                (start[v + 1] - start[v]) as usize
            } else {
                usize::from(self.whole[v])
            };
            let r = self.of(v);
            out.near.extend(&self.near[r.start..r.start + many]);
            out.distance.extend(&self.distance[r.start..r.start + many]);
            out.whole.push(many as u16);
        }
        out.start.push(out.near.len() as u32);
        out
    }

    fn of(&self, v: usize) -> std::ops::Range<usize> {
        self.start[v] as usize..self.start[v + 1] as usize
    }

    /// Where two vertices drew each other, both distances their mean. A vertex drawn from the last whole ring stands in the list twice:
    /// the drawn one becomes the mean of the straight way and the one along the edges, and the straight one a quarter of the way there
    /// for each of the two that drew the other (what `specs/freesurfer-surfio.md` §140.2 gives on average over the vertices' order).
    fn settled(mut self, threads: usize) -> Rings7 {
        let mut settled = self.distance.clone();
        let n = self.whole.len();
        let mut lists: Vec<(usize, &mut [f32])> = Vec::with_capacity(n);
        let mut rest = &mut settled[..];
        for v in 0..n {
            let (l, r) = rest.split_at_mut(self.of(v).len());
            lists.push((v, l));
            rest = r;
        }
        let mut jobs: Vec<Vec<(usize, &mut [f32])>> = Vec::new();
        let mut lists = lists.into_iter();
        loop {
            let part: Vec<_> = lists.by_ref().take(BLOCK).collect();
            if part.is_empty() {
                break;
            }
            jobs.push(part);
        }
        let place = |v: usize, w: u32, drawn: bool| {
            let r = self.of(v);
            let whole = usize::from(self.whole[v]);
            let (list, base) = if drawn {
                (&self.near[r.start + whole..r.end], r.start + whole)
            } else {
                (&self.near[r.start..r.start + whole], r.start)
            };
            list.iter().position(|&x| x == w).map(|i| base + i)
        };
        each(threads, jobs, |part: Vec<(usize, &mut [f32])>| {
            for (v, to) in part {
                let r = self.of(v);
                let whole = usize::from(self.whole[v]);
                for (i, to) in to.iter_mut().enumerate() {
                    let (w, d) = (self.near[r.start + i], self.distance[r.start + i]);
                    if i >= whole {
                        // drawn: with the straight one when it stands in the whole rings, else with the other's
                        let other =
                            place(v, w, false).or_else(|| place(w as usize, v as u32, true));
                        if let Some(o) = other {
                            *to = (d + self.distance[o]) * 0.5;
                        }
                    }
                }
                // the last whole ring's, of those drawn by one of the two
                for i in whole..r.len() {
                    let (w, d) = (self.near[r.start + i], self.distance[r.start + i]);
                    if let Some(o) = place(v, w, false) {
                        to[o - r.start] += (d - self.distance[o]) * 0.25;
                    }
                }
            }
        });
        // (and of those the other drew)
        let mut more: Vec<(usize, f32)> = Vec::new();
        for v in 0..n {
            let r = self.of(v);
            for i in r.start + usize::from(self.whole[v])..r.end {
                let w = self.near[i] as usize;
                if place(v, self.near[i], false).is_some()
                    && let Some(o) = place(w, v as u32, false)
                {
                    more.push((o, (self.distance[i] - self.distance[o]) * 0.25));
                }
            }
        }
        for (o, d) in more {
            settled[o] += d;
        }
        self.distance = settled;
        self
    }
}

impl Patch {
    /// The neighbours and distances of block `k` of `n` vertices in rows of sixteen vertices, `by` times as long.
    fn pack(&mut self, k: usize, n: usize, rings: &Rings7, by: f32) {
        let first = k * BLOCK;
        let own = BLOCK.min(n - first);
        // (the vertices only the distances kept before needed stay: they are few)
        let mut places = Places16::of(&self.all, n);
        let mut list: Vec<u16> = (0..own as u16).collect();
        let many = |i: u16| rings.of(first + usize::from(i)).len();
        list.sort_by_key(|&i| many(i));
        let mut p = Pairs::default();
        for part in list.chunks(LANES) {
            let vertices = std::array::from_fn(|l| *part.get(l).unwrap_or(&part[0]));
            let rows = many(part[part.len() - 1]);
            let at = p.near.len();
            p.packs.push(Pack {
                own: vertices,
                count: part.len() as u32,
                near: 0,
                rows: rows as u32,
                at: at as u32,
            });
            p.near.resize(at + rows, vertices);
            p.wanted.resize(at + rows, [0.0; LANES]);
            for (l, &i) in part.iter().enumerate() {
                for (row, e) in rings.of(first + usize::from(i)).enumerate() {
                    // (a patch without room for a neighbour leaves it out: never on a surface of any use)
                    if let Some(place) = places.of_vertex(rings.near[e], &mut self.all) {
                        p.near[at + row][l] = place;
                        p.wanted[at + row][l] = rings.distance[e] * by;
                    }
                }
            }
            p.most = p.most.max(rows);
        }
        self.pairs = p;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::globe::{Scale, Weights, unit};
    use crate::mesh::Mesh;

    /// A cube's sides cut in squares, each square in two, blown up.
    fn ball(n: i32) -> (Mesh, Vec<Four>) {
        let mut at: Vec<[i32; 3]> = Vec::new();
        let mut faces = Vec::new();
        let mut place = |p: [i32; 3]| {
            at.iter().position(|q| *q == p).unwrap_or_else(|| {
                at.push(p);
                at.len() - 1
            }) as u32
        };
        for axis in 0..3 {
            for side in [0, n] {
                for i in 0..n {
                    for j in 0..n {
                        let of = |a: i32, b: i32| {
                            let mut p = [0; 3];
                            p[axis] = side;
                            p[(axis + 1) % 3] = a;
                            p[(axis + 2) % 3] = b;
                            p
                        };
                        let q = [of(i, j), of(i + 1, j), of(i + 1, j + 1), of(i, j + 1)]
                            .map(&mut place);
                        let q = if side == 0 {
                            [q[0], q[3], q[2], q[1]]
                        } else {
                            q
                        };
                        faces.push([q[0], q[1], q[2]]);
                        faces.push([q[0], q[2], q[3]]);
                    }
                }
            }
        }
        let half = n as f32 / 2.0;
        let at = at
            .iter()
            .map(|p| {
                unit([
                    p[0] as f32 - half,
                    p[1] as f32 - half,
                    p[2] as f32 - half,
                    0.0,
                ])
            })
            .collect();
        (Mesh::new(6 * (n * n) as usize + 2, faces), at)
    }

    /// The draw, the energy and the pull are the same for any number of threads; the rings are what they should be.
    #[test]
    fn the_same_on_any_thread() {
        let (mesh, at) = ball(12);
        let reach = Reach {
            whole: 3,
            rings: 7,
            each: 8,
            seed: 5,
        };
        let scale = Scale::new(100.0, 90_000.0);
        let original: Vec<Four> = at.iter().map(|p| p.map(|c| c * 80.0)).collect();
        let areas = vec![1.0; mesh.faces().len()];
        let look = |threads: usize| {
            let mut g = Globe::new(&mesh, &at, &areas, scale, threads).unwrap();
            let r = g.measure(&original, reach);
            g.keep(&r);
            let mut pull = vec![[0.0; 4]; at.len()];
            let a = g.arrangement.order.arranged(&at);
            let w = Weights {
                distance: 1.0,
                sharp: 1.0,
                sharpness: 10.0,
                ..Weights::default()
            };
            let e = g.look(&a, &w, Some(&mut pull));
            let f = g.look(&a, &w, None);
            assert_eq!((e.distance, e.sharp), (f.distance, f.sharp));
            assert!(r.of(0).len() > 40 && r.whole.iter().all(|&w| w > 20));
            (e.total(&w).to_bits(), pull, r.distance)
        };
        let one = look(1);
        assert!(one == look(3));
    }

    /// Eight of a ring of a flat sheet stand apart.
    #[test]
    fn numbers_from_a_stream() {
        let mut s = Stream::new(1234, 7);
        let mut seen = [0; 10];
        for _ in 0..10_000 {
            seen[s.below(10)] += 1;
        }
        assert!(seen.iter().all(|&c| (900..1100).contains(&c)), "{seen:?}");
    }
}
