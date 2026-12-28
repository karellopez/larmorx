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
    /// How many of each list are of the whole rings, and how many of those drawn, the first ones, are of the last whole ring: these stand in
    /// the list twice.
    whole: Vec<u16>,
    twice: Vec<u16>,
    near: Vec<u32>,
    distance: Vec<f32>,
}

/// The distances a globe kept, set aside.
pub struct Kept {
    pairs: Vec<Pairs>,
    mean_neighbours: f64,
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

    /// One of `n`, the first and the last half as often as the others: FreeSurfer rounds a number from 0 to `n - 1`. A ring's list begins
    /// on the same side of every vertex, so this is part of where the neighbours lie, not of the chance.
    fn below(&mut self, n: usize) -> usize {
        (((self.next() >> 32) * (2 * n as u64 - 2) + (1 << 32)) >> 33) as usize
    }
}

fn length(p: &Four, q: &Four) -> f32 {
    let d = [q[0] - p[0], q[1] - p[1], q[2] - p[2]];
    (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
}

/// What a search knows of a vertex: a number that grows from search to search, with the ring added; the way there along the edges.
#[derive(Clone, Copy, Debug, Default)]
struct Seen {
    ring: u32,
    along: f32,
}

/// The search around one vertex after the other.
struct Search<'a> {
    start: &'a [u32],
    near: &'a [u32],
    /// The edges to them as parts of a path.
    edge: &'a [f32],
    at: &'a [Four],
    reach: Reach,
    /// The cosines of the angles two drawn vertices are at least apart, each three quarters of the one before.
    apart: &'a [f32],
    seen: Vec<Seen>,
    /// The number of this search's vertex; its rings count on from there.
    now: u32,
    /// The vertices found, and where each ring ends.
    all: Vec<u32>,
    ends: Vec<usize>,
    /// The edges of a vertex that lead to the next ring.
    out: Vec<(u32, f32)>,
    /// Of a ring: the directions its vertices are seen in, and the cosine of the angle to the nearest one drawn.
    toward: [Vec<f32>; 3],
    nearest: Vec<f32>,
}

impl Search<'_> {
    /// The rings around `v`. A vertex's way is the least one there is over the ring before; then the ways along the ring's own edges are looked
    /// at, in the ring's order. Its edges are gone through once for both: with its own way known, it gives the next ring theirs.
    fn walk(&mut self, v: u32) {
        let rings = self.reach.rings as u32;
        let step = rings + 1;
        if self.now > u32::MAX - 2 * step {
            self.seen.fill(Seen::default());
            self.now = 0;
        }
        self.now += step;
        let now = self.now;
        self.all.clear();
        self.all.push(v);
        self.ends.clear();
        self.ends.push(1);
        self.seen[v as usize] = Seen {
            ring: now,
            along: 0.0,
        };
        let p = self.at[v as usize];
        let mut from = 0;
        for r in 0..=rings {
            let end = self.all.len();
            for i in from..end {
                let u = self.all[i] as usize;
                let edges = self.start[u] as usize..self.start[u + 1] as usize;
                let (own, after) = (now + r, now + r + 1);
                let mut far = self.seen[u].along;
                self.out.clear();
                for (&w, &e) in self.near[edges.clone()].iter().zip(&self.edge[edges]) {
                    let s = self.seen[w as usize];
                    let d = e + s.along;
                    if s.ring == own && d < far {
                        far = d;
                    }
                    if s.ring < now || s.ring == after {
                        self.out.push((w, e));
                    }
                }
                self.seen[u].along = far;
                if r == rings {
                    continue;
                }
                for &(w, e) in &self.out {
                    let s = &mut self.seen[w as usize];
                    let d = e + far;
                    if s.ring < now {
                        *s = Seen {
                            ring: after,
                            along: d,
                        };
                        self.all.push(w);
                    } else if d < s.along {
                        s.along = d;
                    }
                }
            }
            if r == rings {
                break;
            }
            from = end;
            if r < 2 {
                // (straight to the first two rings)
                for &w in &self.all[end..] {
                    self.seen[w as usize].along = length(&p, &self.at[w as usize]);
                }
            }
            self.ends.push(self.all.len());
        }
    }

    /// `each` vertices of ring `ring` of `v`, apart as seen from there: their places in the ring. Every draw but of one taken already counts
    /// as a try; more tries for a vertex than the ring has make the angle smaller, for the rest of the ring.
    fn draw(
        &mut self,
        v: u32,
        ring: std::ops::Range<usize>,
        random: &mut Stream,
        taken: &mut Vec<usize>,
    ) {
        let p = self.at[v as usize];
        let n = ring.len();
        for t in &mut self.toward {
            t.clear();
        }
        for &w in &self.all[ring] {
            let q = &self.at[w as usize];
            let l = length(&p, q);
            let by = if l > 0.0 { 1.0 / l } else { 0.0 };
            for (k, t) in self.toward.iter_mut().enumerate() {
                t.push((q[k] - p[k]) * by);
            }
        }
        // (one drawn already is nearer than any angle)
        const TAKEN: f32 = 4.0;
        self.nearest.clear();
        self.nearest.resize(n, -2.0);
        taken.clear();
        let (mut tries, mut angle) = (0, 0);
        while taken.len() < self.reach.each {
            let i = random.below(n);
            let c = self.nearest[i];
            if c == TAKEN {
                continue;
            }
            tries += 1;
            if c > self.apart.get(angle).copied().unwrap_or(2.0) {
                if tries > n {
                    angle += 1;
                    tries = 0;
                }
                continue;
            }
            tries = 0;
            taken.push(i);
            let [x, y, z] = &self.toward;
            let u = [x[i], y[i], z[i]];
            for (((c, x), y), z) in self.nearest.iter_mut().zip(x).zip(y).zip(z) {
                let d = x * u[0] + y * u[1] + z * u[2];
                *c = if d > *c { d } else { *c };
            }
            self.nearest[i] = TAKEN;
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
        let mut angle = 0.9 * 2.0 * std::f64::consts::PI / reach.each.max(1) as f64;
        let mut apart = Vec::with_capacity(60);
        for _ in 0..60 {
            apart.push(cos(angle) as f32);
            angle *= 0.75;
        }
        let mut edge = vec![0f32; near.len()];
        let mut lists: Vec<(usize, &mut [f32])> = Vec::new();
        let mut rest = &mut edge[..];
        for v in (0..n).step_by(BLOCK) {
            let end = start[(v + BLOCK).min(n)] - start[v];
            let (block, more) = rest.split_at_mut(end as usize);
            lists.push((v, block));
            rest = more;
        }
        each(self.threads, lists, |(first, to): (usize, &mut [f32])| {
            for v in first..(first + BLOCK).min(n) {
                let r = start[v] as usize..start[v + 1] as usize;
                let base = start[first] as usize;
                for (to, &w) in to[r.start - base..r.end - base].iter_mut().zip(&near[r]) {
                    *to = length(&at[v], &at[w as usize]) / LONGER;
                }
            }
        });
        let jobs: Vec<_> = parts.iter_mut().enumerate().collect();
        each(self.threads, jobs, |(k, part): (usize, &mut Rings7)| {
            let mut s = Search {
                start: &start,
                near,
                edge: &edge,
                at: &at,
                reach,
                apart: &apart,
                seen: vec![Seen::default(); n],
                now: 0,
                all: Vec::with_capacity(512),
                ends: Vec::with_capacity(reach.rings + 1),
                out: Vec::with_capacity(16),
                toward: Default::default(),
                nearest: Vec::new(),
            };
            let mut taken = Vec::with_capacity(reach.each);
            for v in (k * BLOCK) as u32..((k + 1) * BLOCK).min(n) as u32 {
                part.start.push(part.near.len() as u32);
                s.walk(v);
                let (ends, whole) = (s.ends.clone(), s.all.len());
                let ends = |r: usize| ends.get(r).copied().unwrap_or(whole);
                for &w in &s.all[1..ends(reach.whole)] {
                    part.near.push(w);
                    part.distance.push(length(&at[v as usize], &at[w as usize]));
                }
                part.whole.push((ends(reach.whole) - 1) as u16);
                let mut twice = 0;
                let mut random = Stream::new(reach.seed, order.old_of()[v as usize]);
                for r in reach.whole.max(1)..=reach.rings {
                    if reach.each == 0 || r < reach.whole {
                        continue;
                    }
                    let ring = ends(r - 1)..ends(r);
                    taken.clear();
                    if ring.len() <= reach.each {
                        taken.extend(0..ring.len());
                    } else {
                        s.draw(v, ring.clone(), &mut random, &mut taken);
                    }
                    if r == reach.whole {
                        twice = taken.len() as u16;
                    }
                    for &i in &taken {
                        let w = s.all[ring.start + i];
                        part.near.push(w);
                        part.distance.push(s.seen[w as usize].along);
                    }
                }
                part.twice.push(twice);
            }
        });
        let mut all = Rings7::default();
        for p in parts {
            let base = all.near.len() as u32;
            all.start.extend(p.start.iter().map(|s| s + base));
            all.whole.extend(p.whole);
            all.twice.extend(p.twice);
            all.near.extend(p.near);
            all.distance.extend(p.distance);
        }
        all.start.push(all.near.len() as u32);
        all.settled(self.threads)
    }

    /// The distances `rings` kept from now on; those kept until now.
    pub fn keep(&mut self, rings: &Rings7) -> Kept {
        let n = self.vertices();
        let patches = self.patches.iter_mut();
        let before = Kept {
            pairs: patches.map(|p| std::mem::take(&mut p.pairs)).collect(),
            mean_neighbours: self.mean_neighbours,
        };
        self.mean_neighbours = rings.near.len() as f64 / n as f64;
        let by = (1.0 / self.scale.length()) as f32;
        let patches: Vec<_> = self.patches.iter_mut().enumerate().collect();
        each(self.threads, patches, |(k, patch): (usize, &mut Patch)| {
            patch.pack(k, n, rings, by);
        });
        before
    }

    /// Distances kept before kept again.
    pub fn keep_again(&mut self, kept: Kept) {
        for (p, pairs) in self.patches.iter_mut().zip(kept.pairs) {
            p.pairs = pairs;
        }
        self.mean_neighbours = kept.mean_neighbours;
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
            out.twice.push(0);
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
                let twice = whole + usize::from(self.twice[v]);
                for (i, to) in to.iter_mut().enumerate().skip(whole) {
                    let (w, d) = (self.near[r.start + i], self.distance[r.start + i]);
                    // drawn: with the straight one when it stands in the whole rings, else with the other's
                    let other = if i < twice {
                        place(v, w, false)
                    } else {
                        place(w as usize, v as u32, true)
                    };
                    if let Some(o) = other {
                        *to = (d + self.distance[o]) * 0.5;
                    }
                }
                // the last whole ring's, of those drawn by one of the two
                for i in whole..twice {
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
            let first = r.start + usize::from(self.whole[v]);
            for i in first..first + usize::from(self.twice[v]) {
                let w = self.near[i] as usize;
                if let Some(o) = place(w, v as u32, false) {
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

    /// The first and the last of a ring come half as often as the others.
    #[test]
    fn numbers_from_a_stream() {
        let mut s = Stream::new(1234, 7);
        let mut seen = [0; 10];
        for _ in 0..90_000 {
            seen[s.below(10)] += 1;
        }
        assert!(
            seen[1..9].iter().all(|&c| (9_700..10_300).contains(&c)),
            "{seen:?}"
        );
        assert!(
            (4_800..5_200).contains(&seen[0]) && (4_800..5_200).contains(&seen[9]),
            "{seen:?}"
        );
    }
}
