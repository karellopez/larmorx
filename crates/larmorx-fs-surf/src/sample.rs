// SPDX-License-Identifier: Apache-2.0
//! Neighbours far away (`specs/freesurfer-surfio.md` §140): a few vertices of each of a vertex's farther rings, drawn at random but apart
//! from each other as seen from there, with the length of the way to them along the edges. The rings around every vertex are walked on all
//! threads; the draws, which follow one stream of random numbers through all vertices, are made in order.

use larmorx_core::defects::{FS_974, FS_975, FS_976, FS_977};
use larmorx_fs_core::clib::atoi;
use larmorx_fs_core::files::path_of;
use larmorx_fs_core::mri::geom::DIAG_SHOW;
use larmorx_fs_core::process::{DIAG_HEARTBEAT, DIAG_VERBOSE, Process, Stop, codes};

use crate::real::{Exact, Real, less, three};
use crate::rings::{ALL, Rings};
use crate::shape::{Four, Shape, failed};
use crate::threads::each;

type E = Exact;

const FILE: &str = "mrisurf_vals.cpp";
/// A search goes to rings below this one.
const MOST: i32 = 100;
/// A way along edges is longer than the one across the faces, of triangles and of quadrangles.
const LONGER: f32 = 1.09;
const LONGER_SQUARES: f32 = 1.207_106_8;
/// The vertices around one that a walk may find.
const ROOM: usize = 20_000;
/// The vertices walked around before the draws of them are made.
const BLOCK: usize = 2048;
/// No way there.
const NOWHERE: f32 = 1_000_000.0;

fn straight(p: &Four, q: &Four) -> f32 {
    let [x, y, z] = less::<E>(three(p), three(q));
    E::sqrt(E::add(E::add(E::mul(x, x), E::mul(y, y)), E::mul(z, z)))
}

/// The angle between two offsets (`Vector3Angle`).
fn angle(a: [f32; 3], b: [f32; 3]) -> f32 {
    let length = |v: [f32; 3]| {
        let [x, y, z] = v.map(E::wide);
        E::sqrt64(E::add64(
            E::add64(E::mul64(x, x), E::mul64(y, y)),
            E::mul64(z, z),
        ))
    };
    let mut norm = E::mul64(length(a), length(b));
    if norm.abs() < f64::from(f32::EPSILON) {
        return 0.0;
    }
    let dot = E::add(
        E::add(E::mul(a[0], b[0]), E::mul(a[1], b[1])),
        E::mul(a[2], b[2]),
    );
    let dot = E::wide(dot);
    if dot.abs() > norm {
        norm = dot.abs();
    }
    E::narrow(if dot > norm {
        0.0
    } else {
        larmorx_core::math::acos(E::div64(dot, norm))
    })
}

/// The rings around some vertices, one vertex after the other.
#[derive(Default)]
struct Walked {
    near: Vec<u32>,
    along: Vec<f32>,
    /// Where each ring ends in the lists, `m` of them a vertex.
    ends: Vec<u32>,
    /// The first vertex without a way to it, and what ends the program there.
    lost: Option<(usize, String)>,
}

/// The edges to every vertex's first ring as parts of a longer way.
struct Edges {
    start: Vec<u32>,
    along: Vec<f32>,
}

impl Edges {
    fn new(s: &Shape, longer: f32) -> Edges {
        let n = s.vertices();
        let mut start = Vec::with_capacity(n + 1);
        start.push(0u32);
        for v in 0..n {
            start.push(start[v] + s.rings.within(v, 1).len() as u32);
        }
        let mut along = vec![0f32; start[n] as usize];
        let (mut jobs, mut rest) = (Vec::new(), &mut along[..]);
        for first in (0..n).step_by(BLOCK) {
            let end = (first + BLOCK).min(n);
            let (part, more) = rest.split_at_mut((start[end] - start[first]) as usize);
            jobs.push(((first, end), part));
            rest = more;
        }
        each(
            s.threads,
            jobs,
            |((first, end), to): ((usize, usize), &mut [f32])| {
                let near =
                    (first..end).flat_map(|v| s.rings.within(v, 1).iter().map(move |&w| (v, w)));
                for (to, (v, w)) in to.iter_mut().zip(near) {
                    *to = E::div(straight(&s.at[v], &s.at[w as usize]), longer);
                }
            },
        );
        Edges { start, along }
    }

    fn of(&self, v: usize) -> &[f32] {
        &self.along[self.start[v] as usize..self.start[v + 1] as usize]
    }
}

struct Walk<'a> {
    s: &'a Shape,
    edges: &'a Edges,
    rings: usize,
    /// 0, or the ring a vertex was found in; the way there.
    mark: Vec<u32>,
    along: Vec<f32>,
}

impl Walk<'_> {
    fn around(&mut self, v: usize, to: &mut Walked) {
        let first = to.near.len();
        self.mark[v] = 1;
        self.along[v] = 0.0;
        let at = &self.s.at;
        let near = |u: usize| self.s.rings.within(u, 1);
        let mut from = first..first;
        for r in 1..=self.rings as u32 {
            let begin = to.near.len();
            if r == 1 {
                for &w in near(v) {
                    if !self.s.is_ripped(w as usize) && self.mark[w as usize] == 0 {
                        self.mark[w as usize] = r;
                        to.near.push(w);
                    }
                }
            }
            for i in from.clone() {
                for &w in near(to.near[i] as usize) {
                    if !self.s.is_ripped(w as usize) && self.mark[w as usize] == 0 {
                        self.mark[w as usize] = r;
                        to.near.push(w);
                    }
                }
            }
            let before = to.near[from].to_vec();
            from = begin..to.near.len();
            for i in from.clone() {
                let w = to.near[i] as usize;
                let mut best = NOWHERE;
                if r <= 2 {
                    best = straight(&at[w], &at[v]);
                } else {
                    for (&u, &e) in near(w).iter().zip(self.edges.of(w)) {
                        let u = u as usize;
                        if self.mark[u] == 0 || self.mark[u] == r || self.s.is_ripped(u) {
                            continue;
                        }
                        let d = E::add(e, self.along[u]);
                        if d < best {
                            best = d;
                        }
                    }
                }
                self.along[w] = best;
                if best >= 500_000.0 && to.lost.is_none() {
                    // (the vertex it was found from)
                    let has = |u: &&u32| near(**u as usize).contains(&(w as u32));
                    let one = before.iter().find(has).copied().unwrap_or(v as u32);
                    let k = i - first + 1;
                    let t = format!(
                        "***** WARNING - surface distance not found at vno {v}, vall[{k}] = {w} (vnb[{k}] = {one} ******"
                    );
                    to.lost = Some((v, t));
                }
            }
            for i in from.clone() {
                let w = to.near[i] as usize;
                let mut best = self.along[w];
                for (&u, &e) in near(w).iter().zip(self.edges.of(w)) {
                    let u = u as usize;
                    if self.mark[u] != r || self.s.is_ripped(u) {
                        continue;
                    }
                    // (the first ring's edges are whole)
                    let e = if r > 1 { e } else { straight(&at[w], &at[u]) };
                    let d = E::add(self.along[u], e);
                    if d < best {
                        best = d;
                    }
                }
                self.along[w] = best;
            }
            to.ends.push((to.near.len() - first) as u32);
        }
        self.mark[v] = 0;
        for i in first..to.near.len() {
            let w = to.near[i] as usize;
            to.along.push(self.along[w]);
            self.mark[w] = 0;
        }
    }
}

/// Of a ring's vertices, what the draws so far say.
#[derive(Clone, Copy)]
struct Seen {
    toward: [f32; 3],
    /// The angle to the nearest one taken of the first `with`.
    nearest: f32,
    with: usize,
    taken: bool,
}

/// The vertices chosen, vertex by vertex in the file's order, and the ways to them.
#[derive(Default)]
struct Chosen {
    items: Vec<u32>,
    along: Vec<f32>,
    /// Each vertex's first place, and how many.
    first: Vec<u32>,
    many: Vec<u16>,
}

impl Shape {
    /// `MRISsampleAtEachDistance(surface, n, k)` (§140.3): `k` vertices of each ring to the `n`th.
    pub fn sample_at_each_distance(&mut self, p: &mut Process, n: i32, k: i32) -> Result<(), Stop> {
        if n == 0 {
            return Ok(());
        }
        if p.gdiag & (DIAG_HEARTBEAT | DIAG_SHOW) != 0 {
            p.put_out(b"sampling long-range distances");
        }
        if n >= 200 {
            p.note(
                &FS_975,
                "the counts of more than 200 rings kept (FreeSurfer writes them past its array)",
            );
        }
        // (as many as anybody looks at)
        let rings = n.clamp(0, MOST) as usize;
        self.sample_distances(p, &vec![k; rings + 1], n)
    }

    /// `MRISsampleDistances(surface, counts, m)` (§140.1, §140.2): `counts[r]` vertices of ring `r`, for `r` from 1 to `m`, put
    /// after each vertex's neighbours, with the way to them as their original distances; the neighbours' become the straight ones.
    pub fn sample_distances(
        &mut self,
        p: &mut Process,
        counts: &[i32],
        m: i32,
    ) -> Result<(), Stop> {
        if m >= MOST {
            return p.error_exit(
                codes::OUT_OF_BOUNDS,
                b"MRISsampleDistances: temporaries are too small",
            );
        }
        let named = |name: &str| p.env.get(name).map_or(-1, atoi);
        let pair = [named("VDIAG1"), named("VDIAG2")];
        if p.env.is_set("VDIAG1") {
            let [a, b] = pair;
            p.put_out(format!("\nlooking for vertex pair {a}, {b}").as_bytes());
        }
        let m = m.max(0) as usize;
        let wanted: Vec<i32> = (0..=m)
            .map(|r| counts.get(r).copied().unwrap_or(0))
            .collect();
        if p.gdiag & DIAG_HEARTBEAT != 0 {
            self.tell_size(p, &wanted);
        }
        if self.distance.values.is_none() {
            // (forgotten distances are there again, whatever they are)
            let kept = self
                .spare
                .take()
                .filter(|v| v.len() == self.rings.items.len());
            self.distance.values = Some(kept.unwrap_or_else(|| vec![0.0; self.rings.items.len()]));
            self.distance.without.clone_from(&self.ripped);
        }
        let chosen = self.choose(p, &wanted, pair)?;
        self.append(chosen);
        self.measure_neighbours_straight();
        self.tell_none(p);
        self.log_vertex(p)?;
        self.sampled = true;
        if let Some(v) = (0..self.vertices()).find(|&v| !self.is_ripped(v)) {
            self.hops = self.rings.known(v).into();
        }
        self.count_neighbours();
        if p.gdiag & DIAG_SHOW != 0 && p.gdiag & DIAG_VERBOSE != 0 {
            let a = text("%2.1f", self.mean_neighbours.into());
            p.put_out(format!("avg_nbrs = {a}\n").as_bytes());
        }
        if p.gdiag & DIAG_HEARTBEAT != 0 {
            p.put_out(b" done.\n");
        }
        Ok(())
    }

    /// The heartbeat's line about the lists' size.
    fn tell_size(&self, p: &mut Process, wanted: &[i32]) {
        let there = (0..self.vertices()).filter(|&v| !self.is_ripped(v)).count();
        let hops = self.hops.max(0) as usize;
        let k: i32 = wanted.iter().skip(hops + 1).sum();
        let each = E::div(k as f32, (wanted.len() as i32 - 1 - self.hops) as f32);
        let mb = k as f32 * there as f32 * 4.0 * 3.0 / 1_048_576.0;
        let one = |v: f32| text("%2.1f", v.into());
        let t = format!(
            "\nsampling {k} dists/vertex ({} at each dist) = {}MB\n",
            one(each),
            one(mb)
        );
        p.put_out(t.as_bytes());
    }

    /// The heartbeat's lines on the way.
    fn tell_share(&self, p: &mut Process, v: usize) -> Result<(), Stop> {
        let n = self.vertices();
        if n < 10 {
            if p.mode().reproduce() {
                p.note(&FS_974, "FreeSurfer's crash");
                return Err(Stop::Exit(136));
            }
            p.note(&FS_974, "every vertex told");
        }
        if v.is_multiple_of((n / 10).max(1)) {
            let share = text("%1.0f", f64::from(100.0 * v as f32 / n as f32));
            p.put_out(format!("%{share} done\n").as_bytes());
        }
        Ok(())
    }

    /// The vertices of every vertex's rings, drawn in the file's order.
    fn choose(&self, p: &mut Process, wanted: &[i32], pair: [i32; 2]) -> Result<Chosen, Stop> {
        let m = wanted.len() - 1;
        let n = self.vertices();
        let longer = if self.quadrangles {
            LONGER_SQUARES
        } else {
            LONGER
        };
        let edges = Edges::new(self, longer);
        let mut c = Chosen {
            first: vec![0; n],
            many: vec![0; n],
            ..Chosen::default()
        };
        let mut hops = None;
        let mut seen: Vec<Seen> = Vec::new();
        let mut order: Vec<usize> = Vec::new();
        let sum: i64 = wanted[1..].iter().map(|&k| i64::from(k)).sum();
        // (the walks serve the draws in the file's order)
        let file: Vec<usize> = self.in_file_order().collect();
        for (block, vertices) in file.chunks(BLOCK).enumerate() {
            let piece = vertices.len().div_ceil(self.threads * 2).max(1);
            let mut walks: Vec<Walked> = Vec::new();
            walks.resize_with(vertices.len().div_ceil(piece), Walked::default);
            let jobs: Vec<_> = vertices.chunks(piece).zip(&mut walks).collect();
            each(
                self.threads,
                jobs,
                |(vertices, to): (&[usize], &mut Walked)| {
                    let mut walk = Walk {
                        s: self,
                        edges: &edges,
                        rings: m,
                        mark: vec![0; n],
                        along: vec![0.0; n],
                    };
                    for &v in vertices.iter().filter(|&&v| !self.is_ripped(v)) {
                        walk.around(v, to);
                    }
                },
            );
            for (j, (part, walked)) in vertices.chunks(piece).zip(&walks).enumerate() {
                let (mut base, mut k) = (0, 0);
                for (i, &v) in part.iter().enumerate() {
                    if p.gdiag & DIAG_HEARTBEAT != 0 {
                        self.tell_share(p, block * BLOCK + j * piece + i)?;
                    }
                    if self.is_ripped(v) {
                        continue;
                    }
                    let known = self.rings.known(v);
                    if known == 0 {
                        return Err(failed(p, FILE, 3604, "vt->nsizeMax > 0"));
                    }
                    if *hops.get_or_insert(known) != known {
                        p.error_exit(
                            codes::BAD_PARM,
                            b"MRISsampleDistances: different vertexs had different nsizeMax",
                        )?;
                    }
                    let own = self.rings.places(v, known).len() as i64;
                    let ends = &walked.ends[k * m..(k + 1) * m];
                    // (what the rings hold is all that is ever stored, however many are asked for)
                    let ring = |i: usize| i64::from(ends[i] - if i == 0 { 0 } else { ends[i - 1] });
                    let stored = (0..m).map(|i| i64::from(wanted[i + 1].max(0)).min(ring(i)));
                    if sum < 0 || own + stored.sum::<i64>() > 32_767 {
                        p.note(
                            &FS_976,
                            "the sampling refused (FreeSurfer reads and writes outside a vertex's list)",
                        );
                        let v = self.file_number(v);
                        let t = format!(
                            "MRISsampleDistances: cannot sample {sum} neighbours beside the {own} of vertex {v}"
                        );
                        p.error_exit(codes::BAD_PARM, t.as_bytes())?;
                    }
                    let end = base + ends.last().map_or(0, |&e| e as usize);
                    let (found, way) = (&walked.near[base..end], &walked.along[base..end]);
                    (base, k) = (end, k + 1);
                    if found.len() > ROOM {
                        p.error_exit(codes::BAD_PARM, b"MRISsampleDistances: too many neighbors")?;
                    }
                    if let Some(t) = walked.lost.as_ref().filter(|l| l.0 == v) {
                        p.put_out(t.1.as_bytes());
                        return Err(Stop::Exit(1));
                    }
                    if i64::from(self.file_number(v)) == i64::from(pair[0]) {
                        self.tell_pair(p, pair, ends, found, way);
                    }
                    c.first[v] = c.items.len() as u32;
                    let mut from = 0;
                    for (&e, &want) in ends.iter().zip(&wanted[1..]) {
                        let ring = from..e as usize;
                        from = e as usize;
                        if want <= 0 {
                            continue;
                        }
                        if ring.len() <= want as usize {
                            c.items.extend_from_slice(&found[ring.clone()]);
                            c.along.extend_from_slice(&way[ring]);
                        } else {
                            self.draw(p, v, &found[ring.clone()], want, &mut seen, &mut order)?;
                            let places = order.iter().map(|&i| ring.start + i);
                            c.items.extend(places.clone().map(|i| found[i]));
                            c.along.extend(places.map(|i| way[i]));
                        }
                    }
                    c.many[v] = (c.items.len() - c.first[v] as usize) as u16;
                }
            }
        }
        Ok(c)
    }

    fn tell_pair(
        &self,
        p: &mut Process,
        [a, b]: [i32; 2],
        ends: &[u32],
        found: &[u32],
        way: &[f32],
    ) {
        let Some(i) =
            (found.iter()).position(|&w| i64::from(self.file_number(w as usize)) == i64::from(b))
        else {
            return;
        };
        let ring = 1 + ends.iter().take_while(|&&e| e as usize <= i).count();
        let d = text("%2.3f", way[i].into());
        p.put_out(format!("vn {b} is {d} mm from v {a} at ring {ring}\n").as_bytes());
    }

    /// `want` vertices of a ring of `v`, apart as seen from there: their places in the ring, in the order they were drawn. A vertex
    /// that is too near to one taken counts as a try; more tries for one vertex than the ring has make the angle smaller.
    fn draw(
        &self,
        p: &mut Process,
        v: usize,
        ring: &[u32],
        want: i32,
        seen: &mut Vec<Seen>,
        order: &mut Vec<usize>,
    ) -> Result<(), Stop> {
        let from = three(&self.at[v]);
        seen.clear();
        seen.extend(ring.iter().map(|&w| Seen {
            toward: less::<E>(three(&self.at[w as usize]), from),
            nearest: f32::INFINITY,
            with: 0,
            taken: false,
        }));
        order.clear();
        let mut apart = (0.9 * 2.0 * std::f64::consts::PI / f64::from(want)) as f32;
        for _ in 0..want {
            let mut tries = 0;
            loop {
                let i = loop {
                    let r = p.random_number(0.0, (ring.len() - 1) as f64)?;
                    let i = p.nint(r) as usize;
                    if !seen[i].taken {
                        break i;
                    }
                };
                tries += 1;
                let mut one = seen[i];
                for &k in &order[one.with..] {
                    let a = angle(one.toward, seen[k].toward);
                    if a < one.nearest {
                        one.nearest = a;
                    }
                }
                one.with = order.len();
                let near = one.nearest < apart;
                // (the draw that is taken is a try as well)
                if tries > ring.len() {
                    apart = E::mul(apart, 0.75);
                    tries = 0;
                }
                let near = near && apart >= f32::EPSILON;
                one.taken = !near;
                seen[i] = one;
                if !near {
                    order.push(i);
                    break;
                }
            }
        }
        Ok(())
    }

    /// The vertices chosen put after each vertex's own neighbours.
    fn append(&mut self, chosen: Chosen) {
        let n = self.vertices();
        let old = std::mem::replace(&mut self.rings, std::sync::Arc::new(Rings::none(0)));
        let size = old.items.len() + chosen.items.len();
        let mut new = Rings {
            start: Vec::with_capacity(n + 1),
            items: Vec::with_capacity(size),
            count: old.count.clone(),
            known: old.known.clone(),
            used: old.used.clone(),
        };
        new.start.push(0);
        let now = self.distance.values.take();
        let was = self.original_distance.values.take();
        let mut original = Vec::with_capacity(size);
        for v in 0..n {
            let ripped = self.is_ripped(v);
            let own = if ripped {
                old.start[v] as usize..old.start[v + 1] as usize
            } else {
                old.places(v, old.known[v])
            };
            let more =
                chosen.first[v] as usize..chosen.first[v] as usize + usize::from(chosen.many[v]);
            new.items.extend_from_slice(&old.items[own.clone()]);
            new.items.extend_from_slice(&chosen.items[more.clone()]);
            new.start.push(new.items.len() as u32);
            if !ripped {
                new.count[v][3] = (own.len() + more.len()) as u16;
                new.used[v] = ALL;
            }
            match &was {
                Some(was) => original.extend_from_slice(&was[own]),
                None => original.resize(new.items.len() - more.len(), 0.0),
            }
            original.extend_from_slice(&chosen.along[more]);
        }
        // (the longest lists of all: what was chosen goes before the next is made)
        drop(chosen);
        let kept = was.is_some();
        drop(was);
        self.distance.values = now.map(|now| {
            let mut long = Vec::with_capacity(size);
            for v in 0..n {
                let own = if self.is_ripped(v) {
                    old.start[v] as usize..old.start[v + 1] as usize
                } else {
                    old.places(v, old.known[v])
                };
                long.extend_from_slice(&now[own]);
                long.resize(new.start[v + 1] as usize, 0.0);
            }
            long
        });
        self.rings = std::sync::Arc::new(new);
        self.spare = None;
        let d = &mut self.original_distance;
        let ripped = self.ripped.clone().filter(|r| r.contains(&true));
        d.without = match (kept, d.without.take(), ripped) {
            (true, without, None) => without.map(|w| vec![false; w.len()]),
            (true, Some(without), Some(ripped)) => {
                Some(without.iter().zip(ripped).map(|(&w, r)| w && r).collect())
            }
            (true, None, Some(_)) => None,
            (false, _, ripped) => ripped,
        };
        // (a surface of which nothing is left gets none)
        let some = (0..n).any(|v| !self.ripped.as_ref().is_some_and(|r| r[v]));
        d.values = (kept || some).then_some(original);
        d.hops = 3;
    }

    /// §140.2: the neighbours' straight distances; two vertices that have each other keep one distance, the mean.
    fn measure_neighbours_straight(&mut self) {
        let rings = self.rings.clone();
        let Some(mut d) = self.original_distance.values.take() else {
            return;
        };
        for v in 0..self.vertices() {
            if self.is_ripped(v) {
                continue;
            }
            for i in rings.places(v, rings.known[v]) {
                let w = rings.items[i] as usize;
                // (one taken out keeps what it had)
                if !self.is_ripped(w) {
                    d[i] = straight(&self.at[v], &self.at[w]);
                }
            }
        }
        for v in self.in_file_order() {
            if self.is_ripped(v) {
                continue;
            }
            for i in rings.places(v, rings.used[v]) {
                let w = rings.items[i] as usize;
                if self.is_ripped(w) {
                    continue;
                }
                let back = rings.places(w, rings.used[w]);
                let place = rings.items[back.clone()]
                    .iter()
                    .position(|&x| x as usize == v);
                if let Some(k) = place {
                    let k = back.start + k;
                    let mean = E::mul(E::add(d[k], d[i]), 0.5);
                    (d[i], d[k]) = (mean, mean);
                }
            }
        }
        self.original_distance.values = Some(d);
    }

    /// The lines about original distances of 0.
    fn tell_none(&self, p: &mut Process) {
        let Some(d) = &self.original_distance.values else {
            return;
        };
        let (mut some, mut none, mut all) = (0usize, 0usize, 0usize);
        for v in self.in_file_order() {
            if self.is_ripped(v) {
                continue;
            }
            let number = self.file_number(v);
            for (j, i) in self.rings.places(v, self.rings.used[v]).enumerate() {
                all += 1;
                let w = self.file_number(self.rings.items[i] as usize);
                let place = format!("at v {number}, n {j} (vn = {w})\n");
                if f64::from(d[i]).abs() < 1e-15 {
                    none += 1;
                    if none < 50 {
                        p.put_err(format!("zero distance {place}").as_bytes());
                    } else if none == 50 {
                        p.put_err(b"further zeroes elided\n");
                    }
                } else {
                    if some == 0 && number > 0 {
                        p.put_err(format!("first zero distance {place}").as_bytes());
                    }
                    some += 1;
                }
            }
        }
        if none > 0 {
            p.put_err(format!("Of {all} neighbours, {none} are at distance zero\n").as_bytes());
        }
    }

    /// The file about the diagnostic vertex.
    fn log_vertex(&self, p: &mut Process) -> Result<(), Stop> {
        let Ok(number) = usize::try_from(p.gdiag_no) else {
            return Ok(());
        };
        let v = self.in_file_order().nth(number);
        let Some((v, d)) = v
            .filter(|&v| self.original_distance.has(v))
            .zip(self.original_distance.values.as_ref())
        else {
            if v.is_some() && p.mode().reproduce() {
                p.note(&FS_977, "FreeSurfer's crash");
                return Err(Stop::Exit(139));
            }
            p.note(&FS_977, "no file about a vertex that is not there");
            return Ok(());
        };
        let mut t = String::new();
        for (j, i) in self.rings.places(v, self.rings.used[v]).enumerate() {
            let w = self.file_number(self.rings.items[i] as usize);
            t += &format!("{j}: {w}, {}\n", text("%f", d[i].into()));
        }
        // (FreeSurfer says nothing of a file that cannot be made)
        let _ = std::fs::write(path_of(format!("v{number}.log").as_bytes()), t);
        Ok(())
    }
}

fn text(format: &str, v: f64) -> String {
    use larmorx_fs_core::clib::printf::sprintf_f64;
    String::from_utf8_lossy(&sprintf_f64(format.as_bytes(), v)).into_owned()
}
