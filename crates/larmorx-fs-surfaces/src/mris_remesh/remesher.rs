// SPDX-License-Identifier: Apache-2.0
//! A surface's triangles made even (`specs/mris_remesh.md` §3 to §9): long edges split, short ones contracted, the points moved along the
//! surface.
//!
//! What is made hangs on the order of everything: edges are numbered as the triangles name them, equal lengths go by those numbers, and a
//! point that moved is what the next one sees. So the steps are the specification's, one after the other; what is left to choose is how the
//! tables lie in memory ([`Lists`]) and what is worked out at all: the tables are made again only when something changed, the neighbours'
//! links are not kept while edges are split (nobody asks for them before the tables are made again), and the lengths and the normals are
//! measured on threads.

use larmorx_core::defects::{FS_1520, FS_2341};
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::threads::{each, pieces};

use super::lists::Lists;
use super::queue::{First, Queue};
use crate::mris_inflate::text;

type Point = [f64; 3];

/// The cosine of the largest turn of a triangle when an edge is contracted: 60 degrees, as the double nearest to pi / 3 has it.
const TURN: f64 = f64::from_bits(0x3fe0_0000_0000_0001);
/// The edges or triangles of one job.
const PIECE: usize = 8192;
const NEXT: [usize; 3] = [1, 2, 0];

#[inline(always)]
fn sub(a: Point, b: Point) -> Point {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

#[inline(always)]
fn times(a: Point, s: f64) -> Point {
    [a[0] * s, a[1] * s, a[2] * s]
}

#[inline(always)]
fn dot(a: Point, b: Point) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

#[inline(always)]
fn cross(u: Point, v: Point) -> Point {
    [
        u[1] * v[2] - u[2] * v[1],
        u[2] * v[0] - u[0] * v[2],
        u[0] * v[1] - u[1] * v[0],
    ]
}

#[inline(always)]
fn long(a: Point) -> f64 {
    dot(a, a).sqrt()
}

/// `%g`, as C++ prints a number.
pub(super) fn g(v: f64) -> String {
    text("%g", v)
}

/// `x, y, ` of a list.
fn listed(list: &[u32]) -> String {
    list.iter().map(|x| format!("{x}, ")).collect()
}

fn say(p: &mut Process, line: &str) {
    p.put_out(line.as_bytes());
    p.flush();
}

/// A place in the original where a check fails: its line, its function and what it tests.
struct Check(i32, &'static str, &'static str);

/// The one check a call can fail: the target was not reached.
const REACHED: Check = Check(
    517,
    "void Remesher::remeshBKV(unsigned int, int, bool)",
    "maxndown == 0",
);

/// The program's end at a failed check of the remesher's (FS-1520).
fn fails(p: &mut Process, Check(line, function, test): &Check) -> Stop {
    let root = larmorx_fs_core::process::BUILD_ROOT;
    let t = format!(
        "mris_remesh: {root}/mris_remesh/remesher.cpp:{line}: {function}: Assertion `{test}' failed.\n"
    );
    p.put_err(t.as_bytes());
    if p.mode().reproduce() {
        p.note(&FS_1520, "the abort of FreeSurfer");
        return Stop::Exit(134);
    }
    p.note(&FS_1520, "status 1 after the message (FreeSurfer aborts)");
    Stop::Exit(1)
}

/// The same for a table that is not what the steps leave behind; no call has been seen to get there.
fn broken(p: &mut Process, what: &'static str) -> Stop {
    fails(p, &Check(0, "Remesher", what))
}

pub(super) struct Remesher {
    pub points: Vec<Point>,
    pub triangles: Vec<[u32; 3]>,
    /// The edge from each corner to the next.
    sides: Vec<[u32; 3]>,
    /// The two points of an edge, and its triangles.
    ends: Vec<[u32; 2]>,
    beside: Lists<u32>,
    /// The triangles of a point; its neighbours in their order, each with the edge between.
    fans: Lists<u32>,
    links: Lists<(u32, u32)>,
    border: Vec<bool>,
    manifold: bool,
    threads: usize,
    /// The tables are those of the triangles.
    fresh: bool,
    /// The triangles' edges are right but for their numbers.
    known: bool,
    /// The triangles of each point; a number an edge: memory used again and again.
    count: Vec<u32>,
    count_edges: Vec<u32>,
    measures: Vec<(f64, Point)>,
    some: Vec<u32>,
    near: Vec<(u32, u32)>,
}

/// A list to be made again.
enum Table<'a> {
    Fans(&'a mut Lists<u32>),
    /// The triangle that names an edge twice, and the edge.
    Beside(&'a mut Lists<u32>, &'a mut Option<(usize, u32)>),
    Links(&'a mut Lists<(u32, u32)>),
}

impl Remesher {
    pub fn new(
        p: &mut Process,
        points: Vec<Point>,
        triangles: Vec<[u32; 3]>,
        threads: usize,
    ) -> Result<Remesher, Stop> {
        let mut r = Remesher {
            points,
            triangles,
            sides: Vec::new(),
            ends: Vec::new(),
            beside: Lists::default(),
            fans: Lists::default(),
            links: Lists::default(),
            border: Vec::new(),
            manifold: true,
            threads,
            fresh: false,
            known: false,
            count: Vec::new(),
            count_edges: Vec::new(),
            measures: Vec::new(),
            some: Vec::new(),
            near: Vec::new(),
        };
        r.rebuild(p)?;
        Ok(r)
    }

    /// The points without a triangle taken out, and every table made (§3).
    fn rebuild(&mut self, p: &mut Process) -> Result<(), Stop> {
        if self.fresh {
            return Ok(());
        }
        let mut count = std::mem::take(&mut self.count);
        count.clear();
        count.resize(self.points.len(), 0);
        for &v in self.triangles.iter().flatten() {
            count[v as usize] += 1;
        }
        if count.contains(&0) {
            let mut number = Vec::with_capacity(count.len());
            let mut n = 0;
            for (v, &c) in count.iter().enumerate() {
                number.push(n);
                if c > 0 {
                    self.points[n as usize] = self.points[v];
                    n += 1;
                }
            }
            self.points.truncate(n as usize);
            for v in self.triangles.iter_mut().flatten() {
                *v = number[*v as usize];
            }
            count.retain(|&c| c > 0);
        }
        if self.known {
            self.number_again();
        } else {
            self.find_edges(&count);
        }
        self.count = count;
        self.tables(p)
    }

    /// The edges by their first appearance, each looked for among those of its lower point.
    fn find_edges(&mut self, count: &[u32]) {
        let mut higher: Lists<(u32, u32)> = Lists::with_room(count.iter().copied(), 0);
        self.ends.clear();
        self.sides.clear();
        for corners in &self.triangles {
            self.sides.push(std::array::from_fn(|k| {
                let (a, b) = (corners[k], corners[NEXT[k]]);
                let (a, b) = (a.min(b), a.max(b));
                let e = higher.of(a).iter().find(|x| x.0 == b).map(|x| x.1);
                e.unwrap_or_else(|| {
                    let e = self.ends.len() as u32;
                    self.ends.push([a, b]);
                    higher.push(a, (b, e));
                    e
                })
            }));
        }
    }

    /// The same when the triangles know their edges, whose numbers alone are old: splitting and contracting keep them.
    fn number_again(&mut self) {
        let mut new = std::mem::take(&mut self.count_edges);
        new.clear();
        new.resize(self.ends.len(), u32::MAX);
        self.ends.clear();
        for (corners, sides) in self.triangles.iter().zip(&mut self.sides) {
            for (k, side) in sides.iter_mut().enumerate() {
                let to = &mut new[*side as usize];
                if *to == u32::MAX {
                    *to = self.ends.len() as u32;
                    let (a, b) = (corners[k], corners[NEXT[k]]);
                    self.ends.push([a.min(b), a.max(b)]);
                }
                *side = *to;
            }
        }
        self.count_edges = new;
    }

    /// The triangles of each point and of each edge, the border and the neighbours' links, from the triangles and their edges: the three
    /// lists side by side where there are threads.
    fn tables(&mut self, p: &mut Process) -> Result<(), Stop> {
        let mut found = std::mem::take(&mut self.count_edges);
        found.clear();
        found.resize(self.ends.len(), 0);
        for &e in self.sides.iter().flatten() {
            found[e as usize] += 1;
        }
        let mut doubled = None;
        let jobs = vec![
            Table::Fans(&mut self.fans),
            Table::Beside(&mut self.beside, &mut doubled),
            Table::Links(&mut self.links),
        ];
        let (triangles, sides) = (&self.triangles, &self.sides);
        let (ends, count) = (&self.ends, &self.count);
        each(self.threads, jobs, |table| match table {
            Table::Fans(fans) => {
                fans.empty(count.iter().copied(), 4);
                for (t, corners) in triangles.iter().enumerate() {
                    for &v in corners {
                        if fans.of(v).last() != Some(&(t as u32)) {
                            fans.push(v, t as u32);
                        }
                    }
                }
            }
            Table::Beside(beside, doubled) => {
                beside.empty(found.iter().map(|&n| n.max(2)), 0);
                for (t, sides) in sides.iter().enumerate() {
                    for &e in sides {
                        if beside.of(e).last() == Some(&(t as u32)) {
                            *doubled = Some((t, e));
                            return;
                        }
                        beside.push(e, t as u32);
                    }
                }
            }
            Table::Links(links) => {
                // (a point within the surface has as many neighbours as triangles)
                links.empty(count.iter().copied(), 3);
                for (e, &[a, b]) in ends.iter().enumerate() {
                    links.push(a, (b, e as u32));
                    links.push(b, (a, e as u32));
                }
                for v in 0..links.len() as u32 {
                    links.of_mut(v).sort_unstable_by_key(|x| x.0);
                }
            }
        });
        if let Some((t, e)) = doubled {
            let t = format!(
                "\nTria {t} found in e_to_t[ {e} ] : [{}]\n Maybe tria has double vertex? tria : [{}]\n",
                listed(self.beside.of(e)),
                listed(&self.triangles[t])
            );
            p.put_err(t.as_bytes());
            return Err(broken(p, "a triangle has three edges"));
        }
        if self.ends.is_empty() {
            return Err(broken(p, "there are edges"));
        }
        self.border.clear();
        self.border.resize(self.points.len(), false);
        let mut worst = (2, None);
        for (e, &[a, b]) in self.ends.iter().enumerate() {
            if found[e] == 1 {
                self.border[a as usize] = true;
                self.border[b as usize] = true;
            }
            if found[e] > worst.0 {
                worst = (found[e], Some(e as u32));
            }
        }
        self.manifold = worst.1.is_none();
        if let (n, Some(e)) = worst {
            let [a, b] = self.ends[e as usize];
            let t = format!(
                "NOT Manifold: e.g. edge {e} ( {a} , {b} )  has {n} triangles: [{}]\n",
                listed(self.beside.of(e))
            );
            p.put_err(t.as_bytes());
        }
        self.count_edges = found;
        // (the line about an edge of three triangles comes every time)
        self.fresh = self.manifold;
        self.known = true;
        Ok(())
    }

    #[inline(always)]
    fn length(&self, e: u32) -> f64 {
        let [a, b] = self.ends[e as usize];
        long(sub(self.points[a as usize], self.points[b as usize]))
    }

    fn lengths(&self) -> Vec<f64> {
        let mut l = vec![0.0; self.ends.len()];
        each(self.threads, pieces(&mut l, PIECE), |(first, to)| {
            for (k, l) in to.iter_mut().enumerate() {
                *l = self.length((first + k) as u32);
            }
        });
        l
    }

    pub fn mean_length(&self) -> f64 {
        self.lengths().into_iter().sum::<f64>() / self.ends.len() as f64
    }

    #[inline(always)]
    fn corners(&self, t: usize) -> [Point; 3] {
        self.triangles[t].map(|v| self.points[v as usize])
    }

    /// Twice each triangle's area, and its unit normal (zeros where it has none).
    fn measured(&self, mut out: Vec<(f64, Point)>) -> Vec<(f64, Point)> {
        out.resize(self.triangles.len(), (0.0, [0.0; 3]));
        each(self.threads, pieces(&mut out, PIECE), |(first, to)| {
            for (k, to) in to.iter_mut().enumerate() {
                let [a, b, c] = self.corners(first + k);
                let n = cross(sub(b, a), sub(c, a));
                let l = long(n);
                *to = (
                    l,
                    if l < 1e-11 {
                        [0.0; 3]
                    } else {
                        times(n, 1.0 / l)
                    },
                );
            }
        });
        out
    }

    pub fn area(&self) -> f64 {
        self.measured(Vec::new()).iter().map(|m| m.0).sum::<f64>() / 2.0
    }

    /// The mean of the triangles' qualities (1: all sides alike).
    pub fn quality(&self) -> f64 {
        let of = |t: usize| {
            let [a, b, c] = self.corners(t);
            let (d1, d2, d3) = (sub(b, a), sub(c, b), sub(c, a));
            let sides = dot(d1, d1) + dot(d2, d2) + dot(d3, d3);
            let area = 0.5 * long(cross(d1, d3));
            ((4.0 * 3f64.sqrt()) * area / sides).abs()
        };
        let mut q = vec![0.0; self.triangles.len()];
        each(self.threads, pieces(&mut q, PIECE), |(first, to)| {
            for (k, to) in to.iter_mut().enumerate() {
                *to = of(first + k);
            }
        });
        q.into_iter().sum::<f64>() / self.triangles.len() as f64
    }

    /// One pass over the edges longer than `limit` (§4): how many were split.
    fn split_long(&mut self, p: &mut Process, limit: f64) -> Result<usize, Stop> {
        let lengths = self.lengths();
        let all = lengths.iter().enumerate().map(|(e, &l)| (l, e as u32));
        let mut queue = Queue::new(First::Longest, limit, all);
        let mut count = 0;
        while let Some((l, e)) = queue.next() {
            if self.beside.of(e).is_empty() {
                continue;
            }
            let now = self.length(e);
            if now < l {
                queue.again((now, e));
                continue;
            }
            self.split(p, e)?;
            count += 1;
        }
        Ok(count)
    }

    /// An edge split in its middle (§4.1).
    fn split(&mut self, p: &mut Process, e: u32) -> Result<(), Stop> {
        let [x, y] = self.ends[e as usize];
        let (a, b) = (x.min(y), x.max(y));
        let (pa, pb) = (self.points[a as usize], self.points[b as usize]);
        let middle: Point = std::array::from_fn(|k| pa[k] * 0.5 + pb[k] * 0.5);
        if middle[0].is_nan() {
            let [x, y, z] = middle.map(g);
            let t = format!(" createVertexOnEdge ERROR point nan? [{x}, {y}, {z}]\n");
            p.put_err(t.as_bytes());
            return Err(Stop::Exit(1));
        }
        self.fresh = false;
        let n = self.points.len() as u32;
        self.points.push(middle);
        // (new points are asked for their border only after the tables are made again)
        for end in &mut self.ends[e as usize] {
            if *end == b {
                *end = n;
            }
        }
        let other = self.ends.len() as u32;
        self.ends.push([n, b]);
        self.beside.add(&[]);
        let mut list = std::mem::take(&mut self.some);
        list.clear();
        list.extend_from_slice(self.beside.of(e));
        // (more than two triangles at an edge, or two on the same points: some of the new edges may be one)
        let tips = |t: u32| {
            self.triangles[t as usize]
                .into_iter()
                .find(|&v| v != a && v != b)
        };
        if list.len() > 2 || list.len() == 2 && tips(list[0]) == tips(list[1]) {
            self.known = false;
        }
        self.beside.clear(e);
        for &t in &list {
            let corners = self.triangles[t as usize];
            let Some(i) = corners.iter().position(|&v| v != a && v != b) else {
                return Err(broken(p, "the triangle has a third point"));
            };
            let (j, k) = (NEXT[i], NEXT[NEXT[i]]);
            let turned = corners[j] == b;
            if [corners[j], corners[k]] != if turned { [b, a] } else { [a, b] } {
                return Err(broken(p, "the edge is the triangle's"));
            }
            let (o, side) = (corners[i], self.sides[t as usize][i]);
            let between = self.ends.len() as u32;
            self.ends.push([o, n]);
            let new = self.triangles.len() as u32;
            self.beside.add(&[t, new]);
            let (mine, its) = if turned { (e, other) } else { (other, e) };
            self.triangles.push([n, o, corners[j]]);
            self.sides.push([between, side, its]);
            for at in self.beside.of_mut(side).iter_mut().filter(|at| **at == t) {
                *at = new;
            }
            self.triangles[t as usize][j] = n;
            self.sides[t as usize][i] = between;
            self.sides[t as usize][j] = mine;
            self.beside.push(its, new);
            self.beside.push(mine, t);
        }
        self.some = list;
        Ok(())
    }

    /// One pass over the edges shorter than `limit` within the surface (§5), `most` contractions at most: how many were contracted.
    fn contract_short(
        &mut self,
        p: &mut Process,
        limit: f64,
        most: Option<usize>,
    ) -> Result<usize, Stop> {
        let memory = std::mem::take(&mut self.measures);
        let normals = self.measured(memory);
        let lengths = self.lengths();
        let inner = |e: usize| {
            let [a, b] = self.ends[e];
            !(self.border[a as usize] || self.border[b as usize])
                && self.beside.of(e as u32).len() >= 2
        };
        let all = lengths.iter().enumerate().filter(|(e, _)| inner(*e));
        let mut queue = Queue::new(First::Shortest, limit, all.map(|(e, &l)| (l, e as u32)));
        let mut count = 0;
        while most != Some(count)
            && let Some((l, e)) = queue.next()
        {
            if self.beside.of(e).is_empty() {
                continue;
            }
            let now = self.length(e);
            if now > l {
                queue.again((now, e));
                continue;
            }
            count += usize::from(self.contract(p, e, &normals)?);
        }
        self.measures = normals;
        if count > 0 {
            self.fresh = false;
            let mut t = 0;
            while t < self.triangles.len() {
                if self.triangles[t] == GONE {
                    self.triangles.swap_remove(t);
                    self.sides.swap_remove(t);
                } else {
                    t += 1;
                }
            }
        }
        self.rebuild(p)?;
        Ok(count)
    }

    fn link(&self, a: u32, b: u32) -> Option<(usize, u32)> {
        let list = self.links.of(a);
        let k = list.iter().position(|x| x.0 == b)?;
        Some((k, list[k].1))
    }

    fn unlink(&mut self, a: u32, b: u32) {
        for (a, b) in [(a, b), (b, a)] {
            if let Some((k, _)) = self.link(a, b) {
                self.links.remove(a, k);
            }
        }
    }

    fn link_both(&mut self, a: u32, b: u32, e: u32) {
        for (a, b) in [(a, b), (b, a)] {
            let list = self.links.of(a);
            match list.binary_search_by_key(&b, |x| x.0) {
                Ok(k) => self.links.of_mut(a)[k].1 = e,
                Err(k) => self.links.insert(a, k, (b, e)),
            }
        }
    }

    fn clear_edge(&mut self, e: u32) {
        self.beside.clear(e);
        self.ends[e as usize] = [u32::MAX; 2];
    }

    /// A triangle taken out of a point's list: each entry's place taken by the last, the next one looked at.
    fn leave(&mut self, v: u32, t: u32) {
        let mut k = 0;
        while k < self.fans.of(v).len() {
            if self.fans.of(v)[k] == t {
                self.fans.swap_out(v, k);
            }
            k += 1;
        }
    }

    /// Whether contracting an edge would lose more than its two triangles or turn one of the others by more than 60 degrees.
    fn harms(
        &self,
        [a, b]: [u32; 2],
        tips: [u32; 2],
        two: [u32; 2],
        normals: &[(f64, Point)],
    ) -> Option<Point> {
        let theirs = self.links.of(b).iter().map(|x| x.0);
        for y in theirs.filter(|y| *y != a && !tips.contains(y)) {
            if self.links.of(a).iter().any(|x| x.0 == y) {
                return None;
            }
        }
        let (pa, pb) = (self.points[a as usize], self.points[b as usize]);
        let middle: Point = std::array::from_fn(|k| (pa[k] + pb[k]) * 0.5);
        for v in [a, b] {
            for &t in self.fans.of(v).iter().filter(|t| !two.contains(t)) {
                let corners = self.triangles[t as usize];
                let k = corners.iter().position(|&c| c == v).unwrap_or(0);
                let at = |k: usize| sub(self.points[corners[k] as usize], middle);
                let n = cross(at(NEXT[k]), at(NEXT[NEXT[k]]));
                if dot(n, normals[t as usize].1) / long(n) < TURN {
                    return None;
                }
            }
        }
        Some(middle)
    }

    /// An edge contracted to its middle (§6); false when that would do harm.
    fn contract(
        &mut self,
        p: &mut Process,
        e: u32,
        normals: &[(f64, Point)],
    ) -> Result<bool, Stop> {
        let [a, b] = self.ends[e as usize];
        let &[t0, t1] = self.beside.of(e) else {
            return Err(broken(p, "the edge has two triangles"));
        };
        if !self.manifold {
            return Err(broken(p, "the surface is a manifold"));
        }
        let tip = |t: u32| {
            let corners = self.triangles[t as usize];
            corners.into_iter().find(|&v| v != a && v != b)
        };
        let (Some(c0), Some(c1)) = (tip(t0), tip(t1)) else {
            return Err(broken(p, "the triangle has a third point"));
        };
        let Some(middle) = self.harms([a, b], [c0, c1], [t0, t1], normals) else {
            return Ok(false);
        };
        self.points[a as usize] = middle;
        for t in [t0, t1] {
            let sides = self.sides[t as usize];
            let k = sides.iter().position(|&s| s == e).unwrap_or(0);
            let (kept, lost) = (sides[NEXT[NEXT[k]]], sides[NEXT[k]]);
            let &[x, y] = self.beside.of(lost) else {
                return Err(broken(p, "the triangle's other edge has two triangles"));
            };
            if kept == lost || self.beside.of(kept).len() != 2 {
                return Err(broken(p, "the triangle's other edges are two"));
            }
            let behind = if x == t { y } else { x };
            for at in self.beside.of_mut(kept).iter_mut().filter(|at| **at == t) {
                *at = behind;
            }
            for side in self.sides[behind as usize]
                .iter_mut()
                .filter(|s| **s == lost)
            {
                *side = kept;
            }
            let [x, y] = self.ends[lost as usize];
            self.unlink(x, y);
            self.clear_edge(lost);
        }
        for k in 0..self.fans.of(b).len() {
            let t = self.fans.of(b)[k];
            for v in self.triangles[t as usize].iter_mut().filter(|v| **v == b) {
                *v = a;
            }
        }
        for v in [a, b] {
            self.leave(v, t0);
            self.leave(v, t1);
        }
        self.leave(c0, t0);
        self.leave(c1, t1);
        for k in 0..self.fans.of(b).len() {
            let t = self.fans.of(b)[k];
            self.fans.push(a, t);
        }
        self.fans.clear(b);
        self.unlink(a, b);
        let mut special = 0;
        let mut theirs = std::mem::take(&mut self.near);
        theirs.clear();
        theirs.extend_from_slice(self.links.of(b));
        for &(y, f) in &theirs {
            for end in self.ends[f as usize].iter_mut().filter(|v| **v == b) {
                *end = a;
            }
            self.unlink(b, y);
            match self.link(a, y) {
                None => self.link_both(y, a, f),
                Some((_, g)) => {
                    self.absorb(p, g, f)?;
                    special += 1;
                }
            }
        }
        self.near = theirs;
        self.clear_edge(e);
        for t in [t0, t1] {
            self.triangles[t as usize] = GONE;
            self.sides[t as usize] = GONE;
        }
        for tip in [c0, c1] {
            let mut from = Some(tip);
            while let Some(x) = from {
                from = self.fold_away(p, x, a)?;
                special -= i32::from(from.is_some());
            }
        }
        if special != 0 {
            return Err(broken(p, "every doubled edge had a collapsed triangle"));
        }
        Ok(true)
    }

    /// Edge `g` takes the triangles of `f`, which joins the same two points (§6.1).
    fn absorb(&mut self, p: &mut Process, g: u32, f: u32) -> Result<(), Stop> {
        if g == f {
            return Ok(());
        }
        let ([a, b], [c, d]) = (self.ends[g as usize], self.ends[f as usize]);
        if [a, b] != [c, d] && [a, b] != [d, c] {
            say(
                p,
                &format!(
                    "Remesher::mergeEdges( {g} , {f} )\n e_to_v[{g}] : [{}]\n e_to_v[{f}] : [{}]\n",
                    listed(&[a, b]),
                    listed(&[c, d])
                ),
            );
            return Err(broken(p, "both edges join the same points"));
        }
        for t in self.beside.of(f).to_vec() {
            for side in self.sides[t as usize].iter_mut().filter(|s| **s == f) {
                *side = g;
            }
            if !self.beside.of(g).contains(&t) {
                self.beside.push(g, t);
            }
        }
        self.link_both(a, b, g);
        self.clear_edge(f);
        Ok(())
    }

    /// Two triangles at point `x` that lie on each other taken out (§6.2): the point to look at next, or none when there are no two.
    fn fold_away(&mut self, p: &mut Process, x: u32, kept: u32) -> Result<Option<u32>, Stop> {
        let (one, two) = match *self.fans.of(x) {
            [one, two] => (one, two),
            [t] => {
                let t = listed(&self.triangles[t as usize]);
                say(p, &format!(" tria: [{t}]\n"));
                return Err(broken(p, "no point has one triangle"));
            }
            _ => return Ok(None),
        };
        let (of_one, of_two) = (self.triangles[one as usize], self.triangles[two as usize]);
        let place = |t: [u32; 3]| t.iter().position(|&v| v == x).unwrap_or(0);
        let (i, j) = (place(of_one), place(of_two));
        let ahead = |k: usize| (NEXT[k], NEXT[NEXT[k]]);
        let ((i1, i2), (j1, j2)) = (ahead(i), ahead(j));
        if of_two[j2] != of_one[i1] || of_two[j1] != of_one[i2] {
            return Ok(None);
        }
        say(
            p,
            &format!(
                " Remesher::removeCollapsedTrias( {x} , {kept} )\n v_to_t[vidx] : [{}]\n Trias are identical : ... removing ... \n",
                listed(self.fans.of(x))
            ),
        );
        let (s1, s2) = (self.sides[one as usize], self.sides[two as usize]);
        let two_each = [s1[i], s1[i2], s2[j], s2[j2]];
        let ends = |e: u32| {
            let [a, b] = self.ends[e as usize];
            [a.min(b), a.max(b)]
        };
        let (f0, f1) = (s1[i1], s2[j1]);
        let sound = two_each.iter().all(|&e| self.beside.of(e).len() == 2)
            && s1[i] == s2[j2]
            && s2[j] == s1[i2]
            && ends(f0) == ends(f1)
            && ends(f0).contains(&kept);
        if !sound {
            return Err(broken(p, "the two triangles share two edges"));
        }
        let [u, v] = ends(f0);
        let next = if u == kept { v } else { u };
        self.absorb(p, f0, f1)?;
        self.take_out(p, two)?;
        self.take_out(p, one)?;
        say(p, &format!(" NEXTIDX : {next}\n"));
        Ok(Some(next))
    }

    /// A triangle taken out of every table (§6.3).
    fn take_out(&mut self, p: &mut Process, t: u32) -> Result<(), Stop> {
        say(p, &format!("Remesher::removeTria( {t} )\n"));
        if self.triangles[t as usize] == GONE {
            return Ok(());
        }
        for e in self.sides[t as usize] {
            let before = listed(self.beside.of(e));
            say(p, &format!(" e_to_t[ {e} ] before: [{before}]\n"));
            let mut out = 0;
            while let Some(k) = self.beside.of(e).iter().position(|&x| x == t) {
                self.beside.swap_out(e, k);
                out += 1;
            }
            let after = listed(self.beside.of(e));
            say(p, &format!(" e_to_t[ {e} ] after: [{after}]\n"));
            if out != 1 {
                return Err(broken(p, "the edge had the triangle once"));
            }
            if self.beside.of(e).is_empty() {
                let [a, b] = self.ends[e as usize];
                self.unlink(a, b);
                self.ends[e as usize] = [u32::MAX; 2];
            }
        }
        for v in self.triangles[t as usize] {
            while let Some(k) = self.fans.of(v).iter().position(|&x| x == t) {
                self.fans.swap_out(v, k);
            }
        }
        self.triangles[t as usize] = GONE;
        self.sides[t as usize] = GONE;
        Ok(())
    }

    /// The points moved along the surface towards the middle of their neighbours, twice (§7).
    fn smooth(&mut self, p: &mut Process) {
        for _ in 0..2 {
            let memory = std::mem::take(&mut self.measures);
            let measured = self.measured(memory);
            let mut weight = vec![0.0; self.points.len()];
            let mut normal = vec![[0.0; 3]; self.points.len()];
            for (corners, (double, n)) in self.triangles.iter().zip(&measured) {
                let third = double / 2.0 / 3.0;
                for &v in corners {
                    weight[v as usize] += third;
                    let to = &mut normal[v as usize];
                    *to = [to[0] + n[0], to[1] + n[1], to[2] + n[2]];
                }
            }
            for (v, n) in normal.iter_mut().enumerate() {
                let l = long(*n);
                if l < 1e-7 {
                    self.tell_without_normal(p, v as u32, &measured);
                }
                *n = times(*n, 1.0 / l);
            }
            for (i, &n) in normal.iter().enumerate() {
                if self.border[i] || !n[0].is_finite() && self.keeps_unplaced(p) {
                    continue;
                }
                let near = self.links.of(i as u32);
                if near.is_empty()
                    || !self.manifold && near.iter().any(|x| self.beside.of(x.1).len() > 2)
                {
                    continue;
                }
                let (mut middle, mut sum) = ([0.0; 3], 0.0);
                for &(j, _) in near {
                    let (q, w) = (self.points[j as usize], weight[j as usize]);
                    sum += w;
                    middle = [
                        middle[0] + q[0] * w,
                        middle[1] + q[1] * w,
                        middle[2] + q[2] * w,
                    ];
                }
                let at = self.points[i];
                let v = sub(times(middle, 1.0 / sum), at);
                let to = |r: usize| {
                    let m = |c: usize| f64::from(u8::from(r == c)) - n[r] * n[c];
                    m(0) * v[0] + m(1) * v[1] + m(2) * v[2]
                };
                self.points[i] = std::array::from_fn(|r| at[r] + to(r) * 0.99);
            }
            self.measures = measured;
        }
    }

    /// A point whose triangles' normals cancel out stays where it is; FreeSurfer gives it no place (FS-2341).
    fn keeps_unplaced(&self, p: &mut Process) -> bool {
        if p.mode().reproduce() {
            return false;
        }
        p.note(
            &FS_2341,
            "a point whose triangles' normals cancel out left where it is (FreeSurfer loses it, then crashes)",
        );
        true
    }

    /// Whether a point has lost its place.
    pub fn lost(&self) -> bool {
        self.points.iter().flatten().any(|c| !c.is_finite())
    }

    fn tell_without_normal(&self, p: &mut Process, v: u32, measured: &[(f64, Point)]) {
        let mut t = format!(
            "Remesher.createVertexN {v}: normal length is zero!\n  tn : [{}]\n",
            listed(self.fans.of(v))
        );
        for &k in self.fans.of(v) {
            let [x, y, z] = measured[k as usize].1.map(g);
            t += &format!(
                " tria {k} : [{}] tnormal: [{x}, {y}, {z}]\n",
                listed(&self.triangles[k as usize])
            );
        }
        say(p, &t);
    }

    fn split_all(&mut self, p: &mut Process, limit: f64) -> Result<(), Stop> {
        while self.split_long(p, limit)? > 0 {}
        self.rebuild(p)
    }

    fn tell_quality(p: &mut Process, before: f64, after: f64) {
        let (a, b) = (g(before), g(after));
        say(p, &format!("\navg qual before   : {a}  after: {b}\n\n"));
    }

    /// Every edge about as long as `length` mm, or a little less than they are now (§8).
    pub fn reach_length(
        &mut self,
        p: &mut Process,
        length: Option<f64>,
        rounds: u32,
    ) -> Result<(), Stop> {
        let before = self.quality();
        let length = match length {
            Some(l) if l >= 0.0 || l.is_nan() => l,
            _ => {
                let l = 0.8 * self.mean_length();
                say(p, &format!("   adjusted l: {}\n", g(l)));
                l
            }
        };
        say(
            p,
            &format!(
                "remeshing to edge length {} with {rounds} iterations\n",
                g(length)
            ),
        );
        for _ in 0..rounds {
            self.split_all(p, (length * 4.0) / 3.0)?;
            while self.contract_short(p, (length * 4.0) / 5.0, None)? > 0 {}
            self.smooth(p);
        }
        self.rebuild(p)?;
        Remesher::tell_quality(p, before, self.quality());
        Ok(())
    }

    /// `wanted` points (§9).
    pub fn reach_count(&mut self, p: &mut Process, wanted: i32, rounds: u32) -> Result<(), Stop> {
        say(p, &format!(" Remesher::remeshBKV( {rounds} , {wanted} )\n"));
        if wanted < 0 {
            p.put_err(b"Error: specify number of target vertices!\n");
            return Err(Stop::Exit(1));
        }
        let before = self.quality();
        let (count, wanted_f) = (self.points.len(), f64::from(wanted));
        let (mean, area) = (self.mean_length(), self.area());
        let side = |n: f64| (2.0 * area / (3f64.sqrt() * n)).sqrt();
        let (now, then) = (side(count as f64), side(wanted_f));
        say(
            p,
            &format!(
                "vcount = {count}  vnum: {wanted}\narea   = {}  avel: {}\ns0     = {}  st:   {}\n",
                g(area),
                g(mean),
                g(now),
                g(then)
            ),
        );
        let (mut left, mut after): (i64, f64) = (-1, before);
        let all = f64::from(rounds);
        for round in 0..rounds {
            let k = f64::from(round) + 1.0;
            let (old, new) = ((all - k) / all, k / all);
            let points = (old * count as f64 + new * wanted_f) as i32;
            let length = old * mean + new * then;
            say(
                p,
                &format!(
                    "\nTargetn: {points}\npoints: {}\nTargetl: {}  avg l: {}\n",
                    self.points.len(),
                    g(length),
                    g(self.mean_length())
                ),
            );
            self.split_all(p, (length * 4.0) / 3.0)?;
            let here = self.points.len() as i64;
            left = here - i64::from(points);
            left = if left < 0 {
                (0.1 * (left.abs() as f64)) as i64
            } else {
                (1.1 * left as f64) as i64
            };
            if round + 1 == rounds {
                left = here - i64::from(wanted);
                if left < 0 {
                    let t = format!("Error, too small before last shrinking step: {here}\n");
                    p.put_err(t.as_bytes());
                    return Err(Stop::Exit(1));
                }
            }
            say(p, &format!("\n points: {here} Maxndown:{left}\n"));
            let mut made = 1;
            while made > 0 && left != 0 {
                made = self.contract_short(p, (length * 4.0) / 5.0, Some(left as usize))?;
                left -= made as i64;
            }
            // (told at the end as the tables have it: nothing makes them again after the last points have moved)
            if round + 1 == rounds {
                after = self.quality();
            }
            self.smooth(p);
            say(
                p,
                &format!(
                    " Points: {}\n  avg edge: {}\n",
                    self.points.len(),
                    g(self.mean_length())
                ),
            );
        }
        if left != 0 {
            return Err(fails(p, &REACHED));
        }
        say(
            p,
            &format!(
                "Final Points: {}\nfinal avg edge: {}\n",
                self.points.len(),
                g(self.mean_length())
            ),
        );
        Remesher::tell_quality(p, before, after);
        Ok(())
    }
}

/// A triangle that was taken out.
const GONE: [u32; 3] = [u32::MAX; 3];
