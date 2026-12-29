// SPDX-License-Identifier: Apache-2.0
//! Closed loops of faces a surface with holes can be cut open along (`specs/mris_topo_fixer.md` §3). A front grows from a seed over the
//! faces, the nearest first; where it meets itself the ways back from both sides to the seed close a loop. Two races from there over what the
//! front has not reached tell whether that loop only closes a region off, and find a second one that crosses the first.

use std::sync::atomic::{AtomicUsize, Ordering};

use larmorx_core::defects::{FS_1547, FS_1548};
use larmorx_fs_core::Process;
use larmorx_fs_surf::threads::each;

use super::cloth::{Cloth, NONE, far};

/// A face as the front sees it.
#[derive(Clone, Copy, Debug, Default)]
struct Front {
    value: f64,
    /// The face it was reached from.
    back: u32,
    /// The search it was reached in (none of this one: it is far), and there [`WAITS`] or [`TAKEN`], [`JOINED`], how many faces beside it
    /// are taken.
    mark: u32,
}

const WAITS: u32 = 1;
const TAKEN: u32 = 2;
/// It joined the front with a region before the front had reached it.
const JOINED: u32 = 4;
/// One taken face more beside it.
const MET: u32 = 8;
/// The bits below a search's number.
const BITS: u32 = 5;

/// A face as the races see it.
#[derive(Clone, Copy, Debug, Default)]
struct Race {
    value: f64,
    back: u32,
    /// Twice the number of the races it was in last, and which of the two it was.
    of: u32,
}

/// Both, side by side: the races ask for both.
#[derive(Clone, Copy, Debug, Default)]
struct Own {
    front: Front,
    race: Race,
}

/// The face that took a vertex, and in which search.
#[derive(Clone, Copy, Debug, Default)]
struct Taker {
    turn: u32,
    face: u32,
}

/// Faces in the order of their values, those of the same value in the order a binary heap gives them.
#[derive(Default)]
struct Queue(Vec<(f64, u32)>);

impl Queue {
    fn rise(&mut self, mut hole: usize, item: (f64, u32)) {
        while hole > 0 {
            let above = (hole - 1) / 2;
            if self.0[above].0 <= item.0 {
                break;
            }
            self.0[hole] = self.0[above];
            hole = above;
        }
        self.0[hole] = item;
    }

    fn push(&mut self, value: f64, face: u32) {
        self.0.push((value, face));
        self.rise(self.0.len() - 1, (value, face));
    }

    fn pop(&mut self) -> Option<u32> {
        let last = self.0.pop()?;
        let n = self.0.len();
        if n == 0 {
            return Some(last.1);
        }
        let first = self.0[0].1;
        // the hole sinks to the end along the smaller of each two (of two alike the second), then the last one rises from there
        let mut hole = 0;
        while 2 * hole + 2 < n {
            let right = 2 * hole + 2;
            let next = right - usize::from(self.0[right].0 > self.0[right - 1].0);
            self.0[hole] = self.0[next];
            hole = next;
        }
        if 2 * hole + 2 == n {
            self.0[hole] = self.0[n - 1];
            hole = n - 1;
        }
        self.rise(hole, last);
        Some(first)
    }
}

/// A loop: its faces one after the other.
pub(crate) type Loop = Vec<u32>;

/// What a search reads of the surface.
pub(crate) struct Ground<'a> {
    c: &'a Cloth,
    middle: Vec<[f64; 3]>,
    face: Vec<Face>,
}

/// A face's corners, the faces beside it, and how far their middles are from its own.
struct Face {
    step: [f64; 3],
    beside: [u32; 3],
    corners: [u32; 3],
}

impl<'a> Ground<'a> {
    pub fn new(c: &'a Cloth) -> Ground<'a> {
        let middle: Vec<[f64; 3]> = (0..c.faces.len()).map(|f| c.middle(f)).collect();
        let face = |(f, &corners): (usize, &[u32; 3])| {
            let beside = c.beside(f);
            Face {
                step: beside.map(|g| match g {
                    NONE => 0.0,
                    g => far(&middle[f], &middle[g as usize]),
                }),
                beside,
                corners,
            }
        };
        let face = c.faces.iter().enumerate().map(face).collect();
        Ground { c, middle, face }
    }

    pub fn faces(&self) -> usize {
        self.face.len()
    }

    fn corners(&self, f: u32) -> &[u32; 3] {
        &self.face[f as usize].corners
    }

    fn step(&self, f: u32, g: u32) -> f64 {
        far(&self.middle[f as usize], &self.middle[g as usize])
    }

    /// How long a loop is.
    pub fn long(&self, l: &[u32]) -> f64 {
        let next = l.iter().skip(1).chain(l.first());
        l.iter().zip(next).map(|(&f, &g)| self.step(f, g)).sum()
    }
}

/// What a search has to say, kept until its turn comes.
#[derive(Debug, Default)]
pub(crate) struct Said {
    out: Vec<u8>,
    /// A loop ran over a face that joined the front with a closed region.
    joined: bool,
    /// A loop was not one ring of faces.
    odd: bool,
}

impl Said {
    fn is_nothing(&self) -> bool {
        self.out.is_empty() && !self.joined && !self.odd
    }

    fn tell(&self, p: &mut Process) {
        p.put_out(&self.out);
        if self.joined {
            p.note(
                &FS_1547,
                "a loop through a face that joined the front with a closed region",
            );
        }
        if self.odd {
            p.note(&FS_1548, "a loop that is not one ring of faces");
        }
    }
}

/// Looks for loops of a surface, one seed after the other.
pub(crate) struct Finder<'a> {
    g: &'a Ground<'a>,
    /// Whether defects are corrected.
    fix: bool,
    /// The number of this search, and of its last races.
    turn: u32,
    run: u32,
    own: Vec<Own>,
    taker: Vec<Taker>,
    queue: Queue,
    /// The races' own queue and the faces each took.
    raced: Queue,
    of: [Vec<u32>; 2],
    /// The races that last counted each vertex.
    counted: Vec<u32>,
    said: Said,
}

/// What the races found.
enum End {
    /// They met: the two faces beside each other.
    Met([u32; 2]),
    /// Both touch the surface's border.
    Open,
    /// The faces of this race join the front, or none do.
    Closed(Option<usize>),
}

impl<'a> Finder<'a> {
    pub fn new(g: &'a Ground<'a>, fix: bool) -> Finder<'a> {
        let (n, v) = (g.faces(), g.c.at.len());
        Finder {
            g,
            fix,
            turn: 0,
            run: 0,
            own: vec![Own::default(); n],
            taker: vec![Taker::default(); v],
            queue: Queue::default(),
            raced: Queue::default(),
            of: [Vec::new(), Vec::new()],
            counted: vec![0; v],
            said: Said::default(),
        }
    }

    /// Nothing kept of the searches before: a cut begins (each has records of its own).
    pub fn forget(&mut self) {
        self.own.iter_mut().for_each(|o| o.front = Front::default());
        self.taker.fill(Taker::default());
        self.turn = 0;
    }

    /// Whether a face waits or is taken, 0 for a far one.
    fn mark(&self, f: u32) -> u32 {
        let mark = self.own[f as usize].front.mark;
        if mark >> BITS == self.turn { mark } else { 0 }
    }

    fn taker(&self, v: u32) -> u32 {
        let t = self.taker[v as usize];
        if t.turn == self.turn { t.face } else { NONE }
    }

    /// Which race a face is in: 1 or 2, 0 for none.
    fn race(&self, f: u32) -> usize {
        let of = self.own[f as usize].race.of;
        if of >> 1 == self.run {
            (of & 1) as usize + 1
        } else {
            0
        }
    }

    fn take(&mut self, f: u32) {
        let now = self.turn << BITS;
        let own = &mut self.own[f as usize].front;
        own.mark = own.mark & (JOINED | (MET * 3)) | now | TAKEN;
        let value = own.value;
        for &v in self.g.corners(f) {
            let t = &mut self.taker[v as usize];
            if t.turn != self.turn {
                *t = Taker {
                    turn: self.turn,
                    face: f,
                };
            }
        }
        let steps = &self.g.face[f as usize].step;
        for (&g, step) in self.g.face[f as usize].beside.iter().zip(steps) {
            if g == NONE {
                continue;
            }
            let other = &mut self.own[g as usize].front;
            if other.mark >> BITS != self.turn {
                let value = value + step;
                *other = Front {
                    value,
                    back: f,
                    mark: now | WAITS | MET,
                };
                self.queue.push(value, g);
            } else if other.mark & WAITS != 0 {
                other.mark += MET;
            }
        }
    }

    /// The front goes on until it meets itself: the face where it does and the face that took the corner ahead of it.
    fn grow(&mut self) -> Option<[u32; 2]> {
        loop {
            let f = self.queue.pop()?;
            let Front { back, mark, .. } = self.own[f as usize].front;
            if mark & TAKEN != 0 {
                continue;
            }
            let t = self.g.corners(f);
            if mark >= (self.turn << BITS) + 2 * MET || t.iter().any(|&v| self.taker(v) == NONE) {
                self.take(f);
                continue;
            }
            let waits = |&g: &u32| {
                g != NONE && {
                    let mark = self.mark(g);
                    mark & WAITS != 0 && mark >= (self.turn << BITS) + 2 * MET
                }
            };
            if let Some(g) = self.g.face[f as usize].beside.into_iter().find(waits) {
                self.take(f);
                self.take(g);
                continue;
            }
            let back = self.g.corners(back);
            let ahead = t.iter().find(|v| !back.contains(v));
            return Some([f, ahead.map_or(NONE, |&v| self.taker(v))]);
        }
    }

    /// The two races from the face where the front met itself.
    fn races(&mut self, clash: u32) -> End {
        self.run += 1;
        self.raced.0.clear();
        self.of.iter_mut().for_each(Vec::clear);
        let mut waiting = [0usize; 2];
        let mut touches = [false; 2];
        let mut n = 0;
        let mut first: Option<usize> = None;
        for g in self.g.face[clash as usize].beside {
            if g == NONE {
                touches[n] = true;
            } else if self.mark(g) & TAKEN == 0 {
                self.own[g as usize].race = Race {
                    value: 0.0,
                    back: NONE,
                    of: 2 * self.run + n as u32,
                };
                self.raced.push(0.0, g);
                waiting[n] += 1;
            } else {
                continue;
            }
            n += 1;
            if n == 2 {
                break;
            }
        }
        loop {
            // The race that has nothing left first decides (observed). One that never touched the border is a region the front has closed off:
            // it joins the front, or, where it has holes of its own, nothing does. For one that touched it the other goes on: does that touch the
            // border too, the loop is the only one; else it is the other that is closed off, and it joins where the first has holes of its own.
            let ended = waiting.map(|n| n == 0);
            first = first.or_else(|| ended.iter().position(|e| *e));
            if let Some(a) = first {
                let b = 1 - a;
                if touches[a] && touches[b] {
                    return End::Open;
                }
                if !touches[a] || ended[b] {
                    let whole = self.euler(a) >= 0;
                    return End::Closed(match (whole, touches[a]) {
                        (true, _) => Some(a),
                        (false, true) => Some(b),
                        (false, false) => None,
                    });
                }
            }
            let Some(g) = self.raced.pop() else {
                return End::Open;
            };
            let own = self.own[g as usize].race;
            let r = (own.of & 1) as usize;
            waiting[r] -= 1;
            self.of[r].push(g);
            let face = &self.g.face[g as usize];
            let mut met: Option<(f64, u32)> = None;
            for (h, step) in face.beside.into_iter().zip(face.step) {
                if h == NONE {
                    touches[r] = true;
                    continue;
                }
                let other = &mut self.own[h as usize];
                if other.race.of >> 1 == self.run {
                    let value = other.race.value;
                    if other.race.of != own.of && met.is_none_or(|(least, _)| value < least) {
                        met = Some((value, h));
                    }
                } else if other.front.mark >> BITS != self.turn || other.front.mark & TAKEN == 0 {
                    let value = own.value + step;
                    other.race = Race {
                        value,
                        back: g,
                        of: own.of,
                    };
                    self.raced.push(value, h);
                    waiting[r] += 1;
                }
            }
            if let Some((_, h)) = met {
                return End::Met(if r == 0 { [g, h] } else { [h, g] });
            }
        }
    }

    /// Vertices less edges plus faces of all a race took (where nothing is left for it, all its faces).
    fn euler(&mut self, r: usize) -> i64 {
        let mut vertices = 0;
        let mut ends = 0;
        for &f in &self.of[r] {
            for &v in self.g.corners(f) {
                let last = &mut self.counted[v as usize];
                // (each region is counted once at most, so the number of the races tells)
                if *last != self.run {
                    *last = self.run;
                    vertices += 1;
                }
            }
            // (an edge between two of its faces is half of each)
            for g in self.g.face[f as usize].beside {
                ends += if g != NONE && self.race(g) == r + 1 {
                    1
                } else {
                    2
                };
            }
        }
        vertices - ends / 2 + self.of[r].len() as i64
    }

    /// The region a race took joins the front.
    fn join(&mut self, r: usize, clash: u32) {
        // The region's faces keep the values the race gave them, those that wait in the queue too, whose places there no longer fit: what
        // waits below one of them may come late. (Observed: where a large region is closed, only so are the loops found that FreeSurfer finds.)
        let of = 2 * self.run + r as u32;
        for (value, f) in &mut self.queue.0 {
            let race = &self.own[*f as usize].race;
            if race.of == of {
                *value = race.value;
            }
        }
        let now = self.turn << BITS;
        for &f in &self.of[r] {
            let race = self.own[f as usize].race;
            let front = &mut self.own[f as usize].front;
            front.value = race.value;
            let mut mark = now | TAKEN;
            if front.mark >> BITS != self.turn {
                mark |= JOINED;
                if self.fix {
                    front.back = if race.back == NONE { clash } else { race.back };
                }
            }
            front.mark = mark;
            // (of its faces the one of the lowest number takes a vertex)
            for &v in self.g.corners(f) {
                let t = &mut self.taker[v as usize];
                if t.turn != self.turn || (f < t.face && self.own[t.face as usize].race.of == of) {
                    *t = Taker {
                        turn: self.turn,
                        face: f,
                    };
                }
            }
        }
    }

    /// The faces from `f` back to `end`, each from the one before by `back`; nothing where that does not lead there: a way that goes round in
    /// a circle ends here, no way being longer than the surface has faces.
    fn way(&self, f: u32, end: u32, back: impl Fn(u32) -> u32) -> Option<Vec<u32>> {
        let mut way = Vec::new();
        let mut at = f;
        while at != end {
            if at == NONE || way.len() >= self.own.len() {
                return None;
            }
            way.push(at);
            at = back(at);
        }
        Some(way)
    }

    /// The faces from `f` back to the seed, the seed the last.
    fn way_back(&self, f: u32, seed: u32) -> Option<Vec<u32>> {
        let mut way = self.way(f, seed, |f| self.own[f as usize].front.back)?;
        way.push(seed);
        Some(way)
    }

    /// The faces from `f` back to where its race began.
    fn way_raced(&self, f: u32) -> Option<Vec<u32>> {
        self.way(f, NONE, |f| self.own[f as usize].race.back)
    }

    /// A way as far as the first of its faces that has a corner of a kind, what lies between two faces beside each other left out, and that
    /// corner.
    fn until(&self, way: &[u32], is: impl Fn(u32) -> bool) -> (Vec<u32>, u32) {
        let mut out: Vec<u32> = Vec::new();
        for &f in way {
            let beside = self.g.face[f as usize].beside;
            if let Some(i) = out.iter().position(|g| beside.contains(g)) {
                out.truncate(i + 1);
            }
            out.push(f);
            if let Some(&v) = self.g.corners(f).iter().find(|&&v| is(v)) {
                return (out, v);
            }
        }
        (out, NONE)
    }

    /// The faces between two that share the corner `v`, on the shorter way round it that no face of the loop blocks.
    fn between(
        &self,
        out: &mut Vec<u8>,
        [f, g]: [u32; 2],
        v: u32,
        taken: &[bool],
    ) -> Option<Vec<u32>> {
        if f == g || self.g.face[f as usize].beside.contains(&g) {
            return Some(Vec::new());
        }
        if v == NONE {
            out.extend(b"_FindFacePath: could not find the common vertex! ");
            return None;
        }
        let mut best: Option<(f64, Vec<u32>)> = None;
        for first in self.g.face[f as usize].beside {
            if first == NONE || !self.g.corners(first).contains(&v) {
                continue;
            }
            let (mut list, mut long) = (Vec::new(), 0.0);
            let (mut from, mut at) = (f, first);
            let mut open = true;
            loop {
                // (the step to the last face does not count: observed)
                if at == g {
                    break;
                }
                long += self.g.step(from, at);
                let next = |&n: &u32| n != NONE && n != from && self.g.corners(n).contains(&v);
                let next = self.g.face[at as usize].beside.into_iter().find(next);
                let Some(next) = next.filter(|_| !taken[at as usize]) else {
                    open = false;
                    break;
                };
                list.push(at);
                (from, at) = (at, next);
            }
            if open && best.as_ref().is_none_or(|(b, _)| long < *b) {
                best = Some((long, list));
            }
        }
        if best.is_none() {
            out.extend(b"_FindFacePath: could not find path!");
        }
        best.map(|(_, l)| l)
    }

    /// The loop two ways back from a clash close.
    fn first(&self, said: &mut Said, [f, g]: [u32; 2], seed: u32) -> Option<Loop> {
        let ways = [self.way_back(f, seed), self.way_back(g, seed)];
        // (a way that ends nowhere began at one of them or ran into one)
        let through = |w: &Option<Vec<u32>>| {
            w.as_ref()
                .is_none_or(|w| w.iter().any(|&f| self.mark(f) & JOINED != 0))
        };
        said.joined |= ways.iter().any(through);
        let [Some(a), Some(b)] = ways else {
            return None;
        };
        let t = self.g.corners(g);
        let aside = *self.g.corners(f).iter().find(|v| t.contains(v))?;
        // the way from the clash ends where it meets a corner of the other, and the other way at that corner
        let mut has = vec![false; self.g.c.at.len()];
        for t in b.iter().map(|&f| self.g.corners(f)) {
            t.iter().for_each(|&v| has[v as usize] = true);
        }
        has[aside as usize] = false;
        let (one, meet) = self.until(&a, |v| has[v as usize]);
        let (two, _) = self.until(&b, |v| v == meet);
        let mut taken = vec![false; self.own.len()];
        one.iter()
            .chain(&two)
            .for_each(|&h| taken[h as usize] = true);
        let gap = self.between(&mut said.out, [f, g], aside, &taken)?;
        gap.iter().for_each(|&h| taken[h as usize] = true);
        let ends = [one[one.len() - 1], two[two.len() - 1]];
        let end = self.between(&mut said.out, ends, meet, &taken)?;
        let mut all: Vec<u32> = one;
        for h in end
            .into_iter()
            .chain(two.into_iter().rev())
            .chain(gap.into_iter().rev())
        {
            if !all.contains(&h) {
                all.push(h);
            }
        }
        Some(all)
    }

    /// Of a list of faces the shortest ring through its first one (where three of them lie around one vertex, a list has two ways to go), one
    /// face after the other.
    fn ordered(&self, said: &mut Said, list: &[u32]) -> Option<Loop> {
        let first = list[0];
        let mut inside = vec![false; self.own.len()];
        list.iter().for_each(|&f| inside[f as usize] = true);
        let about = |f: u32| {
            let beside = self.g.face[f as usize].beside.into_iter();
            beside.filter(|&g| g != NONE && inside[g as usize])
        };
        let mut ring: Option<Vec<u32>> = None;
        if list.iter().any(|&f| about(f).count() > 2) {
            for start in about(first) {
                // from one of the faces beside it to the nearest other one
                let mut back = std::collections::HashMap::from([(first, NONE), (start, first)]);
                let mut open = vec![start];
                let mut i = 0;
                let mut end = None;
                while end.is_none() && i < open.len() {
                    let f = open[i];
                    i += 1;
                    if f != start && about(f).any(|g| g == first) {
                        end = Some(f);
                    }
                    for g in about(f) {
                        if let std::collections::hash_map::Entry::Vacant(e) = back.entry(g) {
                            e.insert(f);
                            open.push(g);
                        }
                    }
                }
                let mut way = Vec::new();
                let mut at = end.unwrap_or(NONE);
                while at != NONE {
                    way.push(at);
                    at = back[&at];
                }
                if !way.is_empty() && ring.as_ref().is_none_or(|r| way.len() < r.len()) {
                    ring = Some(way);
                }
            }
        }
        let list = ring.as_deref().unwrap_or(list);
        let mut left = vec![false; self.own.len()];
        list.iter().for_each(|&f| left[f as usize] = true);
        left[first as usize] = false;
        let mut out = vec![first];
        let mut last = first;
        while let Some(next) = about(last).find(|&g| left[g as usize]) {
            left[next as usize] = false;
            out.push(next);
            last = next;
        }
        if out.len() < list.len() {
            said.out.push(b'e');
            said.odd = true;
            if self.fix {
                return None;
            }
            out.resize(list.len(), 0);
        }
        Some(out)
    }

    /// The one or two loops found from a seed.
    pub fn from(&mut self, seed: u32) -> Vec<Loop> {
        self.turn += 1;
        if self.turn >> (32 - BITS) != 0 || self.run >> 30 != 0 {
            // (so many searches that the numbers would come round: the marks begin anew, the ways back stay)
            for own in &mut self.own {
                (own.front.mark, own.race) = (0, Race::default());
            }
            self.taker.fill(Taker::default());
            self.counted.fill(0);
            (self.turn, self.run) = (1, 0);
        }
        self.queue.0.clear();
        let front = &mut self.own[seed as usize].front;
        (front.value, front.mark) = (0.0, 0);
        self.take(seed);
        while let Some(clash) = self.grow() {
            self.take(clash[0]);
            match self.races(clash[0]) {
                End::Closed(Some(r)) => self.join(r, clash[0]),
                End::Closed(None) => {}
                End::Open => {
                    let mut said = std::mem::take(&mut self.said);
                    let l = self.first(&mut said, clash, seed);
                    let l = l.and_then(|l| self.ordered(&mut said, &l));
                    self.said = said;
                    return l.into_iter().collect();
                }
                End::Met(met) => {
                    let mut said = std::mem::take(&mut self.said);
                    let both = self.both(&mut said, clash, met, seed);
                    self.said = said;
                    return both;
                }
            }
        }
        Vec::new()
    }

    /// The loop from a clash and the one the races found, which crosses it.
    fn both(&self, said: &mut Said, clash: [u32; 2], [g, h]: [u32; 2], seed: u32) -> Vec<Loop> {
        let Some(one) = self.first(said, clash, seed) else {
            return Vec::new();
        };
        let two = self.way_raced(g).zip(self.way_raced(h));
        let two = two.map(|(mut two, other)| {
            two.push(clash[0]);
            two.extend(other.into_iter().rev());
            two
        });
        let one = self.ordered(said, &one);
        let two = two.and_then(|l| self.ordered(said, &l));
        one.into_iter().chain(two).collect()
    }

    /// The same, what the search has to say said at once.
    pub fn told(&mut self, p: &mut Process, seed: u32) -> Vec<Loop> {
        let loops = self.from(seed);
        std::mem::take(&mut self.said).tell(p);
        loops
    }
}

/// The shortest loop found from any of the seeds, the first of those as short, looked for on up to `threads` threads. There is a finder; more
/// are made where they are needed.
pub(crate) fn shortest(
    p: &mut Process,
    finders: &mut Vec<Finder>,
    threads: usize,
    seeds: &[u32],
) -> Option<Loop> {
    let (g, fix) = (finders[0].g, finders[0].fix);
    // (a seed that comes again finds the same)
    let mut order: Vec<u32> = (0..seeds.len() as u32).collect();
    order.sort_unstable_by_key(|&i| (seeds[i as usize], i));
    let same = |a: &mut u32, b: &mut u32| seeds[*a as usize] == seeds[*b as usize];
    order.dedup_by(same);
    let next = AtomicUsize::new(0);
    // (threads only where there is work for them)
    let many = (order.len() * g.faces() / 200_000 + 1).min(threads.max(1));
    while finders.len() < many {
        finders.push(Finder::new(g, fix));
    }
    let mut found: Vec<Found> = Vec::new();
    found.resize_with(many, Found::default);
    let jobs: Vec<_> = finders[..many].iter_mut().zip(&mut found).collect();
    each(many, jobs, |(finder, found): (&mut Finder, &mut Found)| {
        while let Some(&i) = order.get(next.fetch_add(1, Ordering::Relaxed)) {
            let loops = finder.from(seeds[i as usize]);
            found.look(g, i, loops);
            let said = std::mem::take(&mut finder.said);
            if !said.is_nothing() {
                found.said.push((i, said));
            }
        }
    });
    let mut said: Vec<(u32, Said)> = found.iter_mut().flat_map(|f| f.said.drain(..)).collect();
    if !fix && said.iter().any(|(_, s)| s.joined) {
        // (a way back led through what an earlier seed's search had left behind: one after the other, then)
        finders[0].forget();
        let mut found = Found::default();
        for (i, &seed) in seeds.iter().enumerate() {
            let loops = finders[0].told(p, seed);
            found.look(g, i as u32, loops);
        }
        return found.best.map(|(_, _, l)| l);
    }
    if !said.is_empty() {
        said.sort_unstable_by_key(|(i, _)| seeds[*i as usize]);
        for s in seeds {
            if let Ok(k) = said.binary_search_by_key(s, |(i, _)| seeds[*i as usize]) {
                said[k].1.tell(p);
            }
        }
    }
    let best = found.into_iter().filter_map(|f| f.best);
    let best = best.min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    best.map(|(_, _, l)| l)
}

/// The shortest loop one thread has found: how long it is, its seed's place, the loop; and what was said on the way.
#[derive(Default)]
struct Found {
    best: Option<(f64, u32, Loop)>,
    said: Vec<(u32, Said)>,
}

impl Found {
    fn look(&mut self, g: &Ground, seed: u32, loops: Vec<Loop>) {
        for l in loops {
            let long = g.long(&l);
            let nearer = |(b, i, _): &(f64, u32, Loop)| long < *b || (long == *b && seed < *i);
            if self.best.as_ref().is_none_or(nearer) {
                self.best = Some((long, seed, l));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Ways back that go round in a circle end, with nothing found, instead of growing until the memory is full (an experiment with the
    /// races' marks did so on 2026-12-28: 127 GB).
    #[test]
    fn a_way_in_a_circle_ends() {
        let at = vec![
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            [0.0, 0.0, 1.0],
        ];
        let c = Cloth::new(at, vec![[0, 2, 1], [0, 1, 3], [1, 2, 3], [2, 0, 3]]);
        let g = Ground::new(&c);
        let mut f = Finder::new(&g, false);
        for (g, back) in [1, 2, 3, NONE].into_iter().enumerate() {
            (f.own[g].race.back, f.own[g].front.back) = (back, back);
        }
        assert_eq!(f.way_raced(0), Some(vec![0, 1, 2, 3]));
        assert_eq!(f.way_back(0, 3), Some(vec![0, 1, 2, 3]));
        (f.own[3].race.back, f.own[2].front.back) = (1, 0);
        assert_eq!(f.way_raced(0), None);
        assert_eq!(f.way_back(0, 3), None);
    }

    /// Two rooms beside a wall of taken faces, the left one the smaller: which joins the front, by whether each touches the border of the sheet
    /// and how many pillars of taken faces stand in it (observed of FreeSurfer's program on two heads' defects, 88 seeds each cut to the end).
    #[test]
    fn the_race_that_ends_first_decides() {
        const WIDE: usize = 20;
        const HIGH: usize = 9;
        const WALL: usize = 6;
        let vertex = |x: usize, y: usize| (y * (WIDE + 1) + x) as u32;
        let mut at = Vec::new();
        for y in 0..=HIGH {
            for x in 0..=WIDE {
                at.push([x as f64 + 0.01 * y as f64, y as f64, 0.0]);
            }
        }
        let mut faces = Vec::new();
        for y in 0..HIGH {
            for x in 0..WIDE {
                let [a, b, c, d] =
                    [(x, y), (x + 1, y), (x, y + 1), (x + 1, y + 1)].map(|(x, y)| vertex(x, y));
                faces.extend([[a, b, c], [b, d, c]]);
            }
        }
        let c = Cloth::new(at, faces);
        let g = Ground::new(&c);
        let clash = 2 * (HIGH / 2 * WIDE + WALL);
        // (the left room closed, its pillars; the right one closed, its pillars)
        for (rooms, want) in [
            ([(true, 0), (false, 0)], "left"),
            ([(true, 1), (false, 0)], "left"),
            ([(true, 2), (false, 0)], "none"),
            ([(true, 2), (true, 0)], "none"),
            ([(false, 0), (true, 0)], "left"),
            ([(false, 1), (true, 3)], "left"),
            ([(false, 2), (true, 0)], "right"),
            ([(false, 2), (true, 3)], "right"),
            ([(false, 2), (false, 0)], "open"),
        ] {
            let mut f = Finder::new(&g, false);
            f.turn = 1;
            for y in 0..HIGH {
                for x in 0..WIDE {
                    let (room, from, to) = if x < WALL {
                        (0, 0, WALL)
                    } else {
                        (1, WALL + 1, WIDE)
                    };
                    let (closed, pillars) = rooms[room];
                    let edge = y == 0
                        || y + 1 == HIGH
                        || (room == 0 && x == from)
                        || (room == 1 && x + 1 == to);
                    let pillar = (0..pillars).any(|k| x == from + 2 && y == 2 + 2 * k);
                    if x == WALL || (closed && edge) || pillar {
                        for k in 0..2 {
                            f.own[2 * (y * WIDE + x) + k].front.mark = 1 << BITS | TAKEN;
                        }
                    }
                }
            }
            // (from the wall's face the right room begins at the other half of its square)
            f.own[clash + 1].front.mark = 0;
            let end = f.races(clash as u32);
            let left = g.face[clash]
                .beside
                .iter()
                .position(|&g| g == clash as u32 - 1);
            let other = g.face[clash]
                .beside
                .iter()
                .position(|&g| g == clash as u32 + 1);
            let first = usize::from(left > other);
            let got = match end {
                End::Closed(Some(r)) if r == first => "left",
                End::Closed(Some(_)) => "right",
                End::Closed(None) => "none",
                End::Open => "open",
                End::Met(_) => "met",
            };
            assert_eq!(got, want, "{rooms:?}");
        }
    }
}
