// SPDX-License-Identifier: Apache-2.0
//! Closed loops of faces a surface with holes can be cut open along (`specs/mris_topo_fixer.md` §3). A front grows from a seed over the
//! faces, the nearest first; where it meets itself the ways back from both sides to the seed close a loop. Two races from there over what the
//! front has not reached tell whether that loop only closes a region off, and find a second one that crosses the first.

use larmorx_core::defects::{FS_1547, FS_1548};
use larmorx_fs_core::Process;

use super::cloth::{Cloth, NONE, far};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum State {
    #[default]
    Far,
    Waiting,
    Taken,
}

/// A face as the front sees it.
#[derive(Clone, Copy, Debug, Default)]
struct Front {
    state: State,
    /// How many faces beside it are taken.
    met: u8,
    /// The face it was reached from.
    back: u32,
    value: f64,
}

/// A face as the races see it: 0 for none, 1 or 2 for the race it belongs to.
#[derive(Clone, Copy, Debug, Default)]
struct Race {
    of: u8,
    back: u32,
    value: f64,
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
        loop {
            let (left, right) = (2 * hole + 1, 2 * hole + 2);
            let next = match (left < n, right < n) {
                (true, true) if self.0[right].0 > self.0[left].0 => left,
                (_, true) => right,
                (true, false) => left,
                (false, false) => break,
            };
            self.0[hole] = self.0[next];
            hole = next;
        }
        self.rise(hole, last);
        Some(first)
    }
}

/// Whether a sorted list of faces holds one.
fn inside(list: &[u32], f: u32) -> bool {
    list.binary_search(&f).is_ok()
}

/// A loop: its faces one after the other.
pub(crate) type Loop = Vec<u32>;

/// Looks for loops of a surface, one seed after the other.
pub(crate) struct Finder<'a> {
    c: &'a Cloth,
    beside: Vec<[u32; 3]>,
    middle: Vec<[f64; 3]>,
    front: Vec<Front>,
    /// The face that took each vertex.
    taker: Vec<u32>,
    race: Vec<Race>,
    queue: Queue,
    /// The faces that joined the front with a closed region before it had reached them.
    joined: Vec<bool>,
}

/// What the races found.
enum End {
    /// They met: the two faces beside each other.
    Met([u32; 2]),
    /// Both touch the surface's border.
    Open,
    /// These faces join the front (none may).
    Closed(Vec<u32>),
}

impl<'a> Finder<'a> {
    pub fn new(c: &'a Cloth) -> Finder<'a> {
        let n = c.faces.len();
        Finder {
            c,
            beside: (0..n).map(|f| c.beside(f)).collect(),
            middle: (0..n).map(|f| c.middle(f)).collect(),
            front: vec![Front::default(); n],
            taker: vec![NONE; c.at.len()],
            race: vec![Race::default(); n],
            queue: Queue::default(),
            joined: vec![false; n],
        }
    }

    /// Nothing kept of the searches before: a cut begins (each has records of its own).
    pub fn forget(&mut self) {
        self.front.fill(Front::default());
    }

    fn step(&self, f: u32, g: u32) -> f64 {
        far(&self.middle[f as usize], &self.middle[g as usize])
    }

    /// How long a loop is.
    pub fn long(&self, l: &[u32]) -> f64 {
        let next = l.iter().skip(1).chain(l.first());
        l.iter().zip(next).map(|(&f, &g)| self.step(f, g)).sum()
    }

    fn take(&mut self, f: u32) {
        self.front[f as usize].state = State::Taken;
        for v in self.c.faces[f as usize] {
            let t = &mut self.taker[v as usize];
            if *t == NONE {
                *t = f;
            }
        }
        for g in self.beside[f as usize] {
            if g == NONE {
                continue;
            }
            match self.front[g as usize].state {
                State::Far => {
                    let value = self.front[f as usize].value + self.step(f, g);
                    self.front[g as usize] = Front {
                        state: State::Waiting,
                        met: 1,
                        back: f,
                        value,
                    };
                    self.queue.push(value, g);
                }
                State::Waiting => self.front[g as usize].met += 1,
                State::Taken => {}
            }
        }
    }

    /// The front goes on until it meets itself: the face where it does and the face that took the corner ahead of it.
    fn grow(&mut self) -> Option<[u32; 2]> {
        loop {
            let f = self.queue.pop()?;
            let state = self.front[f as usize];
            if state.state == State::Taken {
                continue;
            }
            let t = self.c.faces[f as usize];
            if state.met >= 2 || t.iter().any(|&v| self.taker[v as usize] == NONE) {
                self.take(f);
                continue;
            }
            let waits = |g: &u32| {
                *g != NONE && {
                    let g = &self.front[*g as usize];
                    g.state == State::Waiting && g.met >= 2
                }
            };
            if let Some(g) = self.beside[f as usize].into_iter().find(waits) {
                self.take(f);
                self.take(g);
                continue;
            }
            let back = self.c.faces[state.back as usize];
            let ahead = t.iter().find(|v| !back.contains(v));
            let other = ahead.map_or(NONE, |&v| self.taker[v as usize]);
            return Some([f, other]);
        }
    }

    /// The two races from the face where the front met itself.
    fn races(&mut self, clash: u32) -> End {
        let mut queue = Queue::default();
        let mut of: [Vec<u32>; 2] = [Vec::new(), Vec::new()];
        let mut waiting = [0usize; 2];
        let mut touches = [false; 2];
        let mut n = 0;
        let mut first: Option<usize> = None;
        for g in self.beside[clash as usize] {
            if g == NONE {
                touches[n] = true;
            } else if self.front[g as usize].state != State::Taken {
                self.race[g as usize] = Race {
                    of: n as u8 + 1,
                    back: NONE,
                    value: 0.0,
                };
                queue.push(0.0, g);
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
                    let whole = self.euler(&of[a]) >= 0;
                    return End::Closed(match (whole, touches[a]) {
                        (true, _) => std::mem::take(&mut of[a]),
                        (false, true) => std::mem::take(&mut of[b]),
                        (false, false) => Vec::new(),
                    });
                }
            }
            let Some(g) = queue.pop() else {
                return End::Open;
            };
            let own = self.race[g as usize];
            let r = usize::from(own.of) - 1;
            let mut met: Option<u32> = None;
            for h in self.beside[g as usize] {
                if h != NONE && usize::from(self.race[h as usize].of) == 2 - r {
                    let nearer = |m: u32| self.race[h as usize].value < self.race[m as usize].value;
                    if met.is_none_or(nearer) {
                        met = Some(h);
                    }
                }
            }
            if let Some(h) = met {
                return End::Met(if r == 0 { [g, h] } else { [h, g] });
            }
            waiting[r] -= 1;
            of[r].push(g);
            for h in self.beside[g as usize] {
                if h == NONE {
                    touches[r] = true;
                } else if self.front[h as usize].state != State::Taken
                    && self.race[h as usize].of == 0
                {
                    let value = own.value + self.step(g, h);
                    self.race[h as usize] = Race {
                        of: r as u8 + 1,
                        back: g,
                        value,
                    };
                    queue.push(value, h);
                    waiting[r] += 1;
                }
            }
        }
    }

    /// Vertices less edges plus faces of a list of faces.
    fn euler(&self, list: &[u32]) -> i64 {
        let mut vertices: Vec<u32> = Vec::with_capacity(3 * list.len());
        let mut edges: Vec<[u32; 2]> = Vec::with_capacity(3 * list.len());
        for &f in list {
            let t = self.c.faces[f as usize];
            vertices.extend(t);
            for k in 0..3 {
                let (a, b) = (t[k], t[(k + 1) % 3]);
                edges.push([a.min(b), a.max(b)]);
            }
        }
        vertices.sort_unstable();
        vertices.dedup();
        edges.sort_unstable();
        edges.dedup();
        vertices.len() as i64 - edges.len() as i64 + list.len() as i64
    }

    /// The faces from `f` back to `end`, each from the one before by `back`; nothing where that does not lead there: a way that goes round in
    /// a circle ends here, no way being longer than the surface has faces.
    fn way(&self, f: u32, end: u32, back: impl Fn(u32) -> u32) -> Option<Vec<u32>> {
        let mut way = Vec::new();
        let mut at = f;
        while at != end {
            if at == NONE || way.len() >= self.front.len() {
                return None;
            }
            way.push(at);
            at = back(at);
        }
        Some(way)
    }

    /// The faces from `f` back to the seed, the seed the last.
    fn way_back(&self, f: u32, seed: u32) -> Option<Vec<u32>> {
        let mut way = self.way(f, seed, |f| self.front[f as usize].back)?;
        way.push(seed);
        Some(way)
    }

    /// The faces from `f` back to where its race began.
    fn way_raced(&self, f: u32) -> Option<Vec<u32>> {
        self.way(f, NONE, |f| self.race[f as usize].back)
    }

    /// A way as far as the first of its faces that has a corner of a kind, what lies between two faces beside each other left out, and that
    /// corner.
    fn until(&self, way: &[u32], is: impl Fn(u32) -> bool) -> (Vec<u32>, u32) {
        let mut out: Vec<u32> = Vec::new();
        for &f in way {
            let beside = self.beside[f as usize];
            if let Some(i) = out.iter().position(|g| beside.contains(g)) {
                out.truncate(i + 1);
            }
            out.push(f);
            if let Some(&v) = self.c.faces[f as usize].iter().find(|&&v| is(v)) {
                return (out, v);
            }
        }
        (out, NONE)
    }

    /// The faces between two that share the corner `v`, on the shorter way round it that no face of the loop blocks.
    fn between(
        &self,
        p: &mut Process,
        [f, g]: [u32; 2],
        v: u32,
        taken: &[bool],
    ) -> Option<Vec<u32>> {
        if f == g || self.beside[f as usize].contains(&g) {
            return Some(Vec::new());
        }
        if v == NONE {
            p.put_out(b"_FindFacePath: could not find the common vertex! ");
            return None;
        }
        let mut best: Option<(f64, Vec<u32>)> = None;
        for first in self.beside[f as usize] {
            if first == NONE || !self.c.faces[first as usize].contains(&v) {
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
                long += self.step(from, at);
                let next =
                    |&n: &u32| n != NONE && n != from && self.c.faces[n as usize].contains(&v);
                let next = self.beside[at as usize].into_iter().find(next);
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
            p.put_out(b"_FindFacePath: could not find path!");
        }
        best.map(|(_, l)| l)
    }

    /// The loop two ways back from a clash close.
    fn first(&self, p: &mut Process, [f, g]: [u32; 2], seed: u32) -> Option<Loop> {
        let ways = [self.way_back(f, seed), self.way_back(g, seed)];
        // (a way that ends nowhere began at one of them or ran into one)
        let through = |w: &Option<Vec<u32>>| {
            w.as_ref()
                .is_none_or(|w| w.iter().any(|&f| self.joined[f as usize]))
        };
        if ways.iter().any(through) {
            p.note(
                &FS_1547,
                "a loop through a face that joined the front with a closed region",
            );
        }
        let [Some(a), Some(b)] = ways else {
            return None;
        };
        let t = self.c.faces[g as usize];
        let aside = *self.c.faces[f as usize].iter().find(|v| t.contains(v))?;
        // the way from the clash ends where it meets a corner of the other, and the other way at that corner
        let mut has = vec![false; self.c.at.len()];
        for t in b.iter().map(|&f| self.c.faces[f as usize]) {
            t.iter().for_each(|&v| has[v as usize] = true);
        }
        has[aside as usize] = false;
        let (one, meet) = self.until(&a, |v| has[v as usize]);
        let (two, _) = self.until(&b, |v| v == meet);
        let mut taken = vec![false; self.front.len()];
        one.iter()
            .chain(&two)
            .for_each(|&h| taken[h as usize] = true);
        let gap = self.between(p, [f, g], aside, &taken)?;
        gap.iter().for_each(|&h| taken[h as usize] = true);
        let ends = [one[one.len() - 1], two[two.len() - 1]];
        let end = self.between(p, ends, meet, &taken)?;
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
    fn ordered(&self, p: &mut Process, list: &[u32]) -> Option<Loop> {
        let first = list[0];
        let mut inside = vec![false; self.front.len()];
        list.iter().for_each(|&f| inside[f as usize] = true);
        let about = |f: u32| {
            let beside = self.beside[f as usize].into_iter();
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
        let mut left = vec![false; self.front.len()];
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
            p.put_out(b"e");
            p.note(&FS_1548, "a loop that is not one ring of faces");
            if p.mode().fix() {
                return None;
            }
            out.resize(list.len(), 0);
        }
        Some(out)
    }

    /// The one or two loops found from a seed.
    pub fn from(&mut self, p: &mut Process, seed: u32) -> Vec<Loop> {
        for f in &mut self.front {
            f.state = State::Far;
            f.met = 0;
        }
        self.taker.fill(NONE);
        self.race.fill(Race::default());
        self.joined.fill(false);
        self.queue.0.clear();
        self.front[seed as usize].value = 0.0;
        self.take(seed);
        while let Some(clash) = self.grow() {
            self.take(clash[0]);
            match self.races(clash[0]) {
                End::Closed(mut region) => {
                    region.sort_unstable();
                    // The region's faces keep the values the race gave them, those that wait in the queue too, whose places there no longer
                    // fit: what waits below one of them may come late. (Observed: where a large region is closed, only so are the loops
                    // found that FreeSurfer finds.)
                    for (value, f) in &mut self.queue.0 {
                        if inside(&region, *f) {
                            *value = self.race[*f as usize].value;
                        }
                    }
                    for &f in &region {
                        let race = self.race[f as usize];
                        let front = &mut self.front[f as usize];
                        front.value = race.value;
                        if front.state == State::Far {
                            self.joined[f as usize] = true;
                            if p.mode().fix() {
                                front.back = if race.back == NONE {
                                    clash[0]
                                } else {
                                    race.back
                                };
                            }
                        }
                        front.state = State::Taken;
                    }
                    for &f in &region {
                        self.take(f);
                    }
                    self.race.fill(Race::default());
                }
                End::Open => {
                    let l = self.first(p, clash, seed);
                    let l = l.and_then(|l| self.ordered(p, &l));
                    return l.into_iter().collect();
                }
                End::Met([g, h]) => {
                    let Some(one) = self.first(p, clash, seed) else {
                        return Vec::new();
                    };
                    let two = self.way_raced(g).zip(self.way_raced(h));
                    let two = two.map(|(mut two, other)| {
                        two.push(clash[0]);
                        two.extend(other.into_iter().rev());
                        two
                    });
                    let one = self.ordered(p, &one);
                    let two = two.and_then(|l| self.ordered(p, &l));
                    return one.into_iter().chain(two).collect();
                }
            }
        }
        Vec::new()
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
        let mut f = Finder::new(&c);
        for (g, back) in [1, 2, 3, NONE].into_iter().enumerate() {
            (f.race[g].back, f.front[g].back) = (back, back);
        }
        assert_eq!(f.way_raced(0), Some(vec![0, 1, 2, 3]));
        assert_eq!(f.way_back(0, 3), Some(vec![0, 1, 2, 3]));
        (f.race[3].back, f.front[2].back) = (1, 0);
        assert_eq!(f.way_raced(0), None);
        assert_eq!(f.way_back(0, 3), None);
    }
}
