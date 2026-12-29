// SPDX-License-Identifier: Apache-2.0
//! The search for a defect's best patch as FreeSurfer makes it (`specs/mris_fix_topology.md` §4d): generations of ten orders, the best
//! kept, crossed and mutated.
//!
//! The draws come from one stream, and what is drawn next hangs on one question only: is a child better than the best so far? It seldom
//! is. So a generation's orders are drawn as if none were, one while those before it are judged side by side; their results are taken in
//! turn, and where a child is better nothing more is begun, and what was drawn after it is drawn again from where the stream stood. The
//! answer is the one of a single thread.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use larmorx_core::defects::{FS_1565, FS_1566};
use larmorx_core::math;
use larmorx_fs_core::process::codes;
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::threads::each;

use super::bench::{Bench, Crossing};
use super::clusters::{clusters, first_order, mutate};
use super::draws::Draws;
use super::fitness::{Fitness, Judge, Room};
use super::moves::{Flat, Memory, tell_flat};
use super::options::{Options, text};
use super::patch::Trouble;
use super::save::Saver;

/// What the searches of a run share.
pub(crate) struct Run {
    /// (from the first defect searched on: a run without a search needs no seed)
    pub draws: Option<Draws>,
    /// The patches made by a mutation, by a crossover; the vertices taken out of the patches kept.
    pub mutations: usize,
    pub crossovers: usize,
    pub eliminated: usize,
    /// The defects searched so far, the number the next elimination of a fifth goes by (those of a tenth have it too), the surfaces saved
    /// for a movie.
    pub searched: i32,
    /// Whether an edge on the far side of the sphere has been told of.
    pub curious: bool,
    eliminations: u8,
    pub movie: usize,
    /// The weights in use: the options', or the environment's from the first defect searched on.
    pub weights: [f64; 4],
    /// The terms of the present defect's first patch.
    first: Fitness,
    /// The place in a defect below which its worst vertex ends an elimination: halved each time, and 0 after 151 times (a
    /// single-precision number: observed).
    threshold: f32,
}

impl Run {
    pub fn new(o: &Options) -> Run {
        Run {
            draws: None,
            mutations: 0,
            crossovers: 0,
            eliminated: 0,
            searched: 0,
            curious: false,
            eliminations: 1,
            movie: 0,
            weights: o.weights,
            first: Fitness::default(),
            threshold: 4.0,
        }
    }

    fn draws(&mut self) -> &mut Draws {
        self.draws.get_or_insert_with(Draws::none)
    }
}

/// The best patch found: its order and the defect's vertices it does without.
pub(crate) struct Best {
    pub order: Vec<u32>,
    pub gone: Vec<bool>,
    /// The elimination that took each of the vertices out by the search's end; 0 for none.
    pub gone_by: Vec<u8>,
    /// How far each of the defect's vertices moved on average, over all patches of the search.
    pub moved: Vec<f32>,
    pub fitness: f64,
    /// What the patches left for those after them.
    pub memory: Memory,
    /// The lines about the search as a whole (`-errors`).
    pub story: String,
}

impl Best {
    /// The table's order itself, no vertex taken out.
    pub fn plain(edges: usize, kept: usize) -> Best {
        Best {
            order: (0..edges as u32).collect(),
            gone: vec![false; kept],
            gone_by: vec![0; kept],
            moved: vec![0.0; kept],
            fitness: 0.0,
            memory: Memory::default(),
            story: String::new(),
        }
    }
}

/// An order and how likely its patch is.
#[derive(Clone, Default)]
struct Candidate {
    order: Arc<Vec<u32>>,
    fitness: f64,
}

/// What an order is made from: one that is there, or two whose edges it takes in turns.
#[derive(Clone)]
enum Base {
    Of(Arc<Vec<u32>>),
    Mix(Arc<Vec<u32>>, Arc<Vec<u32>>),
}

/// An order to be judged: what it is made from, and which of its places are exchanged then, in turn.
struct Job {
    base: Base,
    swaps: Vec<[u32; 2]>,
    /// Whether what is drawn after it is another if it is the best so far.
    turns: bool,
    /// By which other parent a child was made, and where the stream stands after its draws.
    other: usize,
    after: Draws,
}

impl Job {
    /// One that is drawn already.
    fn of(order: Arc<Vec<u32>>) -> Job {
        Job {
            base: Base::Of(order),
            swaps: Vec::new(),
            turns: false,
            other: 0,
            after: Draws::none(),
        }
    }

    fn order(&self) -> Arc<Vec<u32>> {
        let mut order = match &self.base {
            Base::Of(a) if self.swaps.is_empty() => return a.clone(),
            Base::Of(a) => a.to_vec(),
            Base::Mix(a, b) => mix(a, b),
        };
        for &[i, j] in &self.swaps {
            order.swap(i as usize, j as usize);
        }
        Arc::new(order)
    }
}

/// A job done.
struct Done {
    job: Job,
    order: Arc<Vec<u32>>,
    judged: Judged,
}

impl Done {
    fn candidate(self) -> Candidate {
        Candidate {
            fitness: self.judged.fitness.whole,
            order: self.order,
        }
    }
}

/// What the threads that judge share.
struct Desk<I> {
    /// The jobs not begun yet, and how many are begun.
    jobs: I,
    begun: usize,
    /// Those that are done, and how many have been looked at in turn.
    done: Vec<Option<Result<Done, Stop>>>,
    seen: usize,
    best: f64,
    /// Whether nothing more is to be begun.
    over: bool,
}

/// What a judged patch leaves.
#[derive(Clone, Default)]
struct Judged {
    fitness: Fitness,
    /// The defect's vertices it reaches, and how far each moved.
    moved: Vec<(u32, f32)>,
    /// Its vertices, edges and faces, and the kept vertices it does not reach.
    counts: [usize; 4],
    /// The vertices without a direction it met.
    flat: Vec<(u32, Flat)>,
    trouble: Trouble,
}

impl Judged {
    fn new(room: &mut Room, fitness: Fitness) -> Judged {
        let inside = &room.patch.inside;
        Judged {
            fitness,
            moved: inside
                .iter()
                .map(|&v| (v, room.moved[v as usize]))
                .collect(),
            counts: [
                inside.len(),
                room.patch.taken.len(),
                room.patch.faces.len(),
                0,
            ],
            flat: std::mem::take(&mut room.lay.flat),
            trouble: room.patch.trouble,
        }
    }

    /// The same patch made again: what is left out of it, and what went wrong on the way, are this time's.
    fn again(mut self, room: &Room, gone: &[bool]) -> Judged {
        let left = gone.iter().filter(|g| !**g).count();
        self.counts[3] = left - room.patch.inside.len();
        self.trouble = room.patch.trouble;
        self
    }
}

/// How far each of the defect's vertices moved in the patches that used it, on average.
#[derive(Clone, Copy, Default)]
struct Use {
    mean: f32,
    count: u32,
}

/// Numbers closer than this are one.
fn same(a: f64, b: f64) -> bool {
    (a - b).abs() < f64::from(f32::EPSILON)
}

/// How far a search may go.
pub(crate) struct Limits {
    patches: usize,
    unchanged: i32,
}

impl Limits {
    pub fn new(p: &mut Process, o: &Options, edges: usize) -> Limits {
        let (mut patches, mut unchanged) = (o.patches, o.unchanged);
        let advice = b"This often happens because cerebellum or dura has not been removed from wm.mgz.\nThis may cause recon-all to run very slowly or crash.\nif so, see https://surfer.nmr.mgh.harvard.edu/fswiki/FsTutorial/TopologicalDefect_freeview\n";
        if edges > 200_000 {
            p.put_out(&[&b"An extra large defect has been detected...\n"[..], advice].concat());
            patches = patches.clamp(1, 3);
            unchanged = unchanged.min(1);
        } else if edges > 100_000 {
            p.put_out(&[&b"A large defect has been detected...\n"[..], advice].concat());
            patches = patches.min(10);
            unchanged = unchanged.min(1);
        } else if edges > 50_000 {
            patches = (patches / 2).max(1);
            unchanged /= 5;
        }
        Limits {
            patches: patches.max(1) as usize,
            unchanged,
        }
    }
}

/// The lines about the patch that is kept.
pub(crate) fn tell_last(
    p: &mut Process,
    o: &Options,
    room: &Room,
    best: &Best,
    f: &Fitness,
    run: &Run,
) {
    if o.verbose != 2 {
        return;
    }
    let j = Judged {
        fitness: *f,
        moved: Vec::new(),
        flat: Vec::new(),
        trouble: Trouble::default(),
        counts: [
            room.patch.inside.len(),
            room.patch.taken.len(),
            room.patch.faces.len(),
            best.gone.iter().filter(|g| !**g).count() - room.patch.inside.len(),
        ],
    };
    p.put_err(lines(&j, &run.first).as_bytes());
}

/// A patch's lines: its counts and terms, and how far these are from the first patch's.
fn lines(j: &Judged, first: &Fitness) -> String {
    let [v, e, f, left] = j.counts;
    let x = v as i64 + f as i64 - e as i64;
    let four = |v: f32| text("%2.4f", v.into());
    let a = j.fitness;
    let term = |a: f64, o: f64| format!("{} ({})", four(a as f32), four((a - o) as f32));
    format!(
        "X={x} (v={v},e={e},f={f}): {left} vertices were discarded\nfll={}, vll={},cll={},qcll={} umll={}\n",
        term(a.face, first.face),
        term(a.vertex, first.vertex),
        term(a.dots, first.dots),
        term(a.curvature, first.curvature),
        term(a.volume, first.volume),
    )
}

/// What one defect's search works on.
pub(crate) struct Site<'a> {
    pub b: &'a Bench,
    pub judge: &'a Judge<'a>,
    pub saver: Option<&'a Saver<'a>>,
    /// The places of the bench's own vertices in the defect's whole list.
    pub places: Vec<u32>,
    /// How many vertices the whole defect has.
    pub whole: usize,
    pub limits: Limits,
    /// The search ends with so many patches each better than all before it (`FS_DEBUG_PATCH_N`).
    pub last_best: Option<i32>,
}

/// One defect's search.
pub(crate) struct Search<'a> {
    p: &'a mut Process,
    run: &'a mut Run,
    o: &'a Options,
    b: &'a Bench,
    judge: &'a Judge<'a>,
    saver: Option<&'a Saver<'a>>,
    places: Vec<u32>,
    rooms: Vec<Room>,
    /// The patches judged so far, by their edges in the order they were taken: one in ten is made again.
    known: Mutex<HashMap<Vec<u32>, Judged>>,
    gone: Vec<bool>,
    gone_by: Vec<u8>,
    uses: Vec<Use>,
    best: Best,
    best_fitness: f64,
    whole: usize,
    limits: Limits,
    last_best: Option<i32>,
    /// The patches judged, the last best one's number, how many bests there were.
    judged: usize,
    best_at: usize,
    bests: i32,
    /// The mutations and the crossovers that were judged, and of those the ones that were the best so far.
    tried: [usize; 2],
    won: [usize; 2],
    /// The same of the bests alone, a mutated crossover in both.
    sum: [usize; 2],
    /// Whether a replacement of this generation was the best so far.
    replaced: bool,
}

impl<'a> Search<'a> {
    pub fn new(
        p: &'a mut Process,
        run: &'a mut Run,
        o: &'a Options,
        site: Site<'a>,
        threads: usize,
    ) -> Search<'a> {
        let Site {
            b,
            judge,
            saver,
            places,
            whole,
            limits,
            last_best,
        } = site;
        let threads = if judge.pull.remembers() {
            1
        } else {
            threads.max(1)
        };
        let rooms = (0..threads)
            .map(|_| Room::new(p, b, judge.volume))
            .collect();
        Search {
            p,
            run,
            o,
            b,
            judge,
            saver,
            places,
            rooms,
            known: Mutex::default(),
            gone: vec![false; b.kept],
            gone_by: vec![0; b.kept],
            uses: vec![Use::default(); b.kept],
            best: Best::plain(b.edges.len(), b.kept),
            best_fitness: f64::NEG_INFINITY,
            whole,
            limits,
            last_best,
            judged: 0,
            best_at: 0,
            bests: 0,
            tried: [0; 2],
            won: [0; 2],
            sum: [0; 2],
            replaced: false,
        }
    }

    /// Jobs done side by side, in their turn: each is drawn when a thread is free for it. After one that changes what is drawn after it
    /// none is given back.
    fn score(&mut self, jobs: impl Iterator<Item = Job> + Send) -> Result<Vec<Done>, Stop> {
        let (b, judge, gone) = (self.b, self.judge, &self.gone[..]);
        let (known, remembers) = (&self.known, judge.pull.remembers());
        let desk = Mutex::new(Desk {
            jobs,
            begun: 0,
            done: Vec::new(),
            seen: 0,
            best: self.best_fitness,
            over: false,
        });
        let open = || desk.lock().unwrap_or_else(PoisonError::into_inner);
        let work = |room: &mut Room| {
            loop {
                let (k, job) = {
                    let mut d = open();
                    if d.over {
                        return;
                    }
                    let Some(job) = d.jobs.next() else {
                        d.over = true;
                        return;
                    };
                    d.done.push(None);
                    d.begun += 1;
                    (d.begun - 1, job)
                };
                let order = job.order();
                room.patch.make(b, &order, gone);
                let known = || known.lock().unwrap_or_else(PoisonError::into_inner);
                let before = if remembers {
                    None
                } else {
                    known().get(&room.patch.taken).cloned()
                };
                let judged = match before {
                    Some(j) => Ok(j),
                    None => judge.score_made(room, b).map(|fitness| {
                        let j = Judged::new(room, fitness);
                        if !remembers {
                            known().insert(room.patch.taken.clone(), j.clone());
                        }
                        j
                    }),
                };
                let done = judged.map(|j| Done {
                    judged: j.again(room, gone),
                    job,
                    order,
                });
                let mut d = open();
                // (one begun after the last that counts has no place any more)
                if let Some(to) = d.done.get_mut(k) {
                    *to = Some(done);
                }
                while let Some(Some(next)) = d.done.get(d.seen) {
                    let (better, turns, failed) = match next {
                        Ok(n) => (n.judged.fitness.whole, n.job.turns, false),
                        Err(_) => (f64::NAN, false, true),
                    };
                    d.seen += 1;
                    let is_best = better > d.best;
                    if is_best {
                        d.best = better;
                    }
                    if failed || (is_best && turns) {
                        d.over = true;
                        let seen = d.seen;
                        d.done.truncate(seen);
                        break;
                    }
                }
            }
        };
        each(self.rooms.len(), self.rooms.iter_mut().collect(), work);
        let desk = desk.into_inner().unwrap_or_else(PoisonError::into_inner);
        desk.done.into_iter().flatten().collect()
    }

    /// A judged patch counted at the vertices it used.
    fn count(&mut self, j: &Judged) {
        for &(v, m) in &j.moved {
            let u = &mut self.uses[v as usize];
            let n = u.count as f32;
            u.mean = (m + n * u.mean) / (n + 1.0);
            u.count += 1;
        }
    }

    /// A line of `-verbose_low` alone, or of every mode from it on.
    fn say_low(&mut self, t: &str) {
        if self.o.verbose == 2 {
            self.p.put_err(t.as_bytes());
        }
    }

    fn say(&mut self, t: &str) {
        if self.o.verbose >= 2 {
            self.p.put_err(t.as_bytes());
        }
    }

    /// The lines about a patch.
    fn tell(&mut self, j: &Judged) {
        let t = lines(j, &self.run.first);
        self.say_low(&t);
    }

    /// A judged patch met in its turn: what went wrong while it was made and judged is told.
    fn meet(&mut self, j: &Judged) -> Result<(), Stop> {
        j.trouble.check(self.p, &mut self.run.curious)?;
        tell_flat(self.p, self.b, &j.flat);
        self.count(j);
        self.judged += 1;
        Ok(())
    }

    /// Whether a patch is the best so far, which it is then: `what` is told.
    fn take(&mut self, order: &[u32], j: &Judged, what: &str) -> bool {
        if j.fitness.whole <= self.best_fitness || j.fitness.whole.is_nan() {
            return false;
        }
        self.keep(order, j);
        self.say(what);
        self.tell(j);
        true
    }

    fn keep(&mut self, order: &[u32], j: &Judged) {
        self.best_fitness = j.fitness.whole;
        self.best.order = order.to_vec();
        self.best.gone.clone_from(&self.gone);
        self.best_at = self.judged;
        self.bests += 1;
    }

    /// Whether the search is to end here.
    fn is_enough(&self) -> bool {
        self.last_best.is_some_and(|n| self.bests >= n)
    }

    /// The patch of an order saved, where the defect's files are asked for.
    fn save(&mut self, order: &[u32], name: &str) -> Result<(), Stop> {
        let Some(s) = self.saver else {
            return Ok(());
        };
        let name = format!("rh.defect_{}_{name}", s.defect);
        let what = (order, &self.gone[..]);
        let room = &mut self.rooms[0];
        s.patch(self.p, self.b, self.judge, room, what, &name)
    }

    /// The best patch saved by a name that tells how it was found and by its number among the bests.
    fn save_best(&mut self, order: &[u32], name: Option<String>) -> Result<(), Stop> {
        if let Some(name) = name {
            self.save(order, &name)?;
        }
        self.save(order, &format!("best_{}", self.bests - 1))
    }

    fn save_movie(&mut self, order: &[u32]) -> Result<(), Stop> {
        if self.o.movie && self.saver.is_some() {
            self.run.movie += 1;
            self.save(order, &format!("movie_{}", self.run.movie))?;
        }
        Ok(())
    }

    /// The first patches.
    fn begin(&mut self, count: usize) -> Result<Vec<Candidate>, Stop> {
        let groups = if self.o.select {
            clusters(self.p, self.b)
        } else {
            Vec::new()
        };
        if let Some(s) = self.saver.filter(|_| self.o.select) {
            s.clusters(self.p, self.b, &groups)?;
        }
        let n = self.b.edges.len();
        let g = self.run.draws();
        let crossing = self.b.crossing.as_deref();
        let orders: Vec<Job> = (0..count)
            .map(|i| Job::of(Arc::new(first_order(i, n, &groups, crossing, g))))
            .collect();
        let done = self.score(orders.into_iter())?;
        for (i, d) in done.iter().enumerate() {
            let (order, j) = (&d.order[..], &d.judged);
            self.meet(j)?;
            let f = j.fitness.whole;
            if self.o.select {
                let t = format!("for the patch #{i}, we have fitness = {} \n", text("%f", f));
                self.say_low(&t);
            }
            self.save(order, &format!("select{i}"))?;
            self.save_movie(order)?;
            if i == 0 {
                self.run.first = j.fitness;
                self.keep(order, j);
                if self.o.select {
                    self.say_low("initial defect\n");
                } else {
                    let t = format!(
                        "defect {}: initial fitness = {}, nvertices={}, nedges={n}, max patches={count}\n",
                        self.run.searched - 1,
                        text("%2.4e", f),
                        self.whole,
                    );
                    self.say_low(&t);
                }
                self.tell(j);
                self.save_best(order, None)?;
            } else {
                let t = format!("new optimal fitness found at {i}: {}\n", text("%2.4f", f));
                if self.take(order, j, &t) {
                    self.save_best(order, Some(format!("best_0_{i}")))?;
                }
            }
            if self.is_enough() {
                break;
            }
        }
        Ok(done.into_iter().map(Done::candidate).collect())
    }

    /// The patches by their ranks.
    fn ranks(&mut self, all: &[Candidate]) -> Vec<usize> {
        let mut at = vec![usize::MAX; all.len()];
        for (i, a) in all.iter().enumerate() {
            let rank = all
                .iter()
                .enumerate()
                .filter(|&(j, o)| {
                    j != i
                        && if same(o.fitness, a.fitness) {
                            j < i
                        } else {
                            o.fitness > a.fitness
                        }
                })
                .count();
            at[rank] = i;
        }
        if at.contains(&usize::MAX) {
            self.p
                .note(&FS_1565, "a rank no patch was given: the first patch");
        }
        at.into_iter()
            .map(|i| if i == usize::MAX { 0 } else { i })
            .collect()
    }

    /// The mean of a generation's fitnesses and how far they are spread.
    fn spread(all: &[Candidate]) -> [f64; 2] {
        let n = f64::from(all.len() as f32);
        let mean = all.iter().map(|c| c.fitness).sum::<f64>() / n;
        let square = all.iter().map(|c| c.fitness * c.fitness).sum::<f64>() / n;
        [mean, (square - mean * mean).sqrt()]
    }

    /// The parents of a generation's children, by their ranks.
    fn parents(
        &mut self,
        all: &[Candidate],
        rank: &[usize],
        chosen: usize,
        children: usize,
    ) -> Vec<usize> {
        let exp = |x: f64| {
            if super::GLIBC {
                math::exp_glibc(x)
            } else {
                math::exp(x)
            }
        };
        let f = |r: usize| all[rank[r.min(rank.len() - 1)]].fitness;
        let best = f(0);
        let mut w = best - f(chosen - 1);
        if w.abs() < f64::from(f32::EPSILON) {
            w = 1.0;
        }
        let share: Vec<f64> = (0..chosen).map(|r| exp((f(r) - best) / w)).collect();
        let norm: f64 = share.iter().sum();
        let mut list = Vec::with_capacity(children);
        for (r, s) in share.iter().enumerate() {
            let copies = super::statistics::nearest(children as f64 * s / norm);
            let copies = copies.min(children as i32 - 1).max(1);
            for _ in 0..copies {
                if list.len() < children {
                    list.push(r);
                }
            }
        }
        while list.len() < children {
            let p = self.run.draws().next(0.0, 1.0);
            let mut sum = 0.0;
            let r = (0..chosen).find(|&r| {
                sum += exp(f(r) / w) / norm;
                sum > p
            });
            list.push(r.unwrap_or(chosen - 1));
        }
        list
    }

    /// The search.
    pub fn run(mut self, number: usize) -> Result<Best, Stop> {
        const NEXT: i32 = 5;
        let (m, unchanged) = (self.limits.patches, self.limits.unchanged);
        let mut all = self.begin(m)?;
        if self.is_enough() {
            return Ok(self.end());
        }
        let tenth = |n: usize| super::statistics::nearest(0.1 * n as f64) as usize;
        let elite = tenth(m).max(1);
        let chosen = (super::statistics::nearest(0.5 * m as f64) as usize).max(2);
        let replaced = tenth(m).min(m - elite.min(m));
        let children = m.saturating_sub(elite + replaced);
        let [mean, sd] = Search::spread(&all);
        // (rounding may leave less than nothing under the root: 0 here, no number in the generations' lines)
        let sd = if sd.is_nan() { 0.0 } else { sd };
        let place = (0..m).fold(0, |b, i| {
            if all[i].fitness > all[b].fitness {
                i
            } else {
                b
            }
        });
        let t = format!(
            "Initial population for defect {number}:\nbest fitness at {place}: {} ({} +- {})\n",
            text("%2.4f", all[place].fitness),
            text("%2.4f", mean),
            text("%2.4f", sd)
        );
        self.say(&t);
        let mut last = self.best_fitness;
        let (mut idle, mut g) = (0, 0);
        let mut noted: Option<(i32, f64)> = None;
        while idle < unchanged && g != self.o.generations {
            let rank = self.ranks(&all);
            let mut next: Vec<Candidate> = (0..elite).map(|r| all[rank[r]].clone()).collect();
            // the replacements are drawn first, then the parents, then the children
            let last_place = self.b.edges.len();
            let crossing = self.b.crossing.as_deref();
            let ahead: Vec<Job> = (0..replaced)
                .map(|r| {
                    let base = all[rank[r]].order.clone();
                    let g = self.run.draws();
                    let (base, swaps) = mutated(Base::Of(base), last_place, crossing, g);
                    Job {
                        base,
                        swaps,
                        turns: false,
                        other: 0,
                        after: g.clone(),
                    }
                })
                .collect();
            let parents = self.parents(&all, &rank, chosen, children);
            self.cross(&all, &rank, (ahead, &parents), &mut next, g)?;
            if self.is_enough() {
                return Ok(self.end());
            }
            if std::mem::take(&mut self.replaced) {
                idle = 0;
            }
            all = next;
            g += 1;
            let place = (0..m).fold(0, |b, i| {
                if all[i].fitness >= all[b].fitness {
                    i
                } else {
                    b
                }
            });
            let top = all[place].fitness;
            let [mean, sd] = Search::spread(&all);
            let e = |v: f64| text("%2.4e", v);
            let t = format!(
                "generation {g} complete, optimal fitness = {} ({} +- {})\n",
                e(top),
                e(mean),
                e(sd)
            );
            self.say(&t);
            if self.saver.is_some() {
                let order = all[place].order.clone();
                self.save(&order, &format!("generation_{}", g - 1))?;
            }
            if same(top, last) {
                idle += 1;
            } else {
                last = top;
                idle = 0;
            }
            if !self.o.eliminate {
                continue;
            }
            if idle >= unchanged {
                match noted {
                    Some((at, best)) if top <= best => {
                        if g - at >= NEXT {
                            break;
                        }
                    }
                    _ => noted = Some((g, top)),
                }
                idle -= 5;
                self.say_low("Deleting worst vertices : ");
                let n = self.eliminate(0.2);
                self.say_low(&format!("{n} vertices have been deleted\n"));
                if n == 0 {
                    break;
                }
                self.run.eliminations = self.run.eliminations.wrapping_add(1);
            } else if g > 10 && (g - 1) % 3 == 0 {
                match self.eliminate(0.1) {
                    0 => {}
                    1 => self.say_low("Worst vertex has been deleted\n"),
                    n => {
                        self.say_low(&format!(
                            "Worst {n} vertices have been deleted (corresponds to ~1%)\n"
                        ));
                    }
                }
            }
        }
        Ok(self.end())
    }

    /// The best patch, and the lines about the search.
    fn end(mut self) -> Best {
        // (a search that is ended early leaves nothing in the run's sums)
        if !self.is_enough() {
            self.run.mutations += self.sum[0];
            self.run.crossovers += self.sum[1];
        }
        self.best.gone_by = std::mem::take(&mut self.gone_by);
        self.best.fitness = self.best_fitness;
        self.best.memory = std::mem::take(&mut self.rooms[0].lay.memory);
        self.best.moved = self.uses.iter().map(|u| u.mean).collect();
        let gone = self.best.gone.iter().filter(|g| **g).count();
        self.best.story = format!(
            "PATCH #:{:03}:  FITNESS:   {}\n              MUTATIONS: {} (out of {})\n              CROSSOVERS: {} (out of {})\n              ELIMINATED VERTICES:  {gone} (out of {})\n              BEST PATCH #: {} (out of {} generated patches)\n",
            self.run.searched - 1,
            text("%2.2f", self.best_fitness),
            self.won[0],
            self.tried[0],
            self.won[1],
            self.tried[1],
            self.whole,
            self.best_at,
            self.judged,
        );
        self.best
    }

    /// The random search (`specs/mris_fix_topology.md` §4f step 5): the table's order, then `tries` orders shuffled anew, each from the
    /// one before.
    pub fn shuffle(mut self, tries: i32) -> Result<Best, Stop> {
        let n = self.b.edges.len();
        self.run.first = Fitness::default();
        let mut order: Vec<u32> = (0..n as u32).collect();
        let last = (n as i32 - 1).into();
        let mut i = 0;
        while i <= tries {
            let many = (tries - i + 1).min(self.rooms.len() as i32);
            let orders: Vec<Vec<u32>> = (i..i + many)
                .map(|i| {
                    for j in 0..if i == 0 { 0 } else { 11 * n } {
                        let k = super::statistics::nearest(self.run.draws().next(0.0, last));
                        order.swap(j % n, k as usize);
                    }
                    order.clone()
                })
                .collect();
            let jobs = orders.into_iter().map(|o| Job::of(Arc::new(o)));
            for Done {
                order, judged: j, ..
            } in self.score(jobs)?
            {
                let order = &order[..];
                if i % 100 == 0 {
                    self.p.put_err(format!("iteration {i}\n").as_bytes());
                }
                self.meet(&j)?;
                if i == 0 || j.fitness.whole > self.best_fitness {
                    self.keep(order, &j);
                    let f = text("%2.4f", j.fitness.whole);
                    let t = format!("new optimal fitness found at {i}: {f}\n");
                    self.p.put_out(t.as_bytes());
                    self.tell(&j);
                    self.save_best(order, Some(format!("best_0_{i}")))?;
                }
                i += 1;
            }
        }
        self.p.put_err(
            format!(
                "0 (out of {}) vertices were eliminated from retessellated patch\nbest patch # is {} - total number of generated patches {tries}\n",
                self.whole,
                self.best_at - 1
            )
            .as_bytes(),
        );
        let mut best = self.end();
        best.story.clear();
        Ok(best)
    }

    /// The replacements and the children of a generation, drawn ahead, judged side by side and taken in turn.
    fn cross(
        &mut self,
        all: &[Candidate],
        rank: &[usize],
        (replaced, parents): (Vec<Job>, &[usize]),
        next: &mut Vec<Candidate>,
        generation: i32,
    ) -> Result<(), Stop> {
        let children = parents.len();
        if children > 0 && parents.iter().all(|r| *r == parents[0]) {
            // (the replacements come first all the same)
            for (r, d) in self.score(replaced.into_iter())?.into_iter().enumerate() {
                self.replace(all, (r, rank[r]), &d, next.len(), generation)?;
                next.push(d.candidate());
            }
            self.p.note(
                &FS_1566,
                "no second parent: an error (FreeSurfer looks for one for ever)",
            );
            self.p.error_exit(
                codes::BAD_PARM,
                b"mris_fix_topology: every parent of a generation is the same patch, so none has a second one (-patches 3 or more)",
            )?;
            return Err(Stop::Exit(1));
        }
        let (n, crossing) = (self.b.edges.len(), self.b.crossing.as_deref());
        let first = replaced.len();
        let mut replaced = replaced.into_iter();
        let (mut met, mut done) = (0, 0);
        loop {
            let mut g = self.run.draws().clone();
            // the replacements not judged yet, then every child from here on and its mutation, drawn as if none were better
            let mut own = parents[done..].iter();
            let mut child: Option<(Base, usize)> = None;
            let drawn = std::iter::from_fn(|| {
                if let Some((base, other)) = child.take() {
                    let (base, swaps) = mutated(base, n, crossing, &mut g);
                    return Some(Job {
                        base,
                        swaps,
                        turns: false,
                        other,
                        after: g.clone(),
                    });
                }
                let own = *own.next()?;
                let other = loop {
                    let r = parents[g.next(0.0, children as f64 - 0.001) as usize];
                    if r != own {
                        break r;
                    }
                };
                let (a, b) = (&all[rank[own]].order, &all[rank[other]].order);
                let base = if g.next(0.0, 1.0) < 0.5 {
                    Base::Mix(a.clone(), b.clone())
                } else {
                    Base::Mix(b.clone(), a.clone())
                };
                child = Some((base.clone(), other));
                Some(Job {
                    base,
                    swaps: Vec::new(),
                    turns: true,
                    other,
                    after: g.clone(),
                })
            });
            let judged = self.score(replaced.by_ref().chain(drawn))?;
            let mut again = false;
            let mut mutated = false;
            for d in judged {
                let (j, order, other) = (&d.judged, &d.order[..], d.job.other);
                let at = next.len();
                if met < first {
                    let r = met;
                    met += 1;
                    self.replace(all, (r, rank[r]), &d, at, generation)?;
                    if self.is_enough() {
                        self.run.draws = Some(d.job.after);
                        return Ok(());
                    }
                    next.push(d.candidate());
                    continue;
                }
                let own = parents[done];
                let f = text("%2.4e", j.fitness.whole);
                let how = if mutated { " & MUTATION" } else { "" };
                let t = format!(
                    "CROSSOVER ({own} x {other}){how}: new optimal fitness found at {at}: {f}\n"
                );
                self.tried[usize::from(!mutated)] += 1;
                self.meet(j)?;
                let better = self.take(order, j, &t);
                if better {
                    self.sum[1] += 1;
                    self.sum[0] += usize::from(mutated);
                    self.won[usize::from(!mutated)] += 1;
                    let how = if mutated { "cm" } else { "c" };
                    self.save_child(all, rank, [own, other], (order, at, how), generation)?;
                    if self.is_enough() {
                        self.run.draws = Some(d.job.after);
                        return Ok(());
                    }
                }
                again = better && !mutated;
                if again {
                    self.run.draws = Some(d.job.after.clone());
                }
                if mutated || better {
                    done += 1;
                    next.push(d.candidate());
                }
                mutated = !mutated && !better;
            }
            if !again {
                self.run.draws = Some(g);
                return Ok(());
            }
            if done == children {
                return Ok(());
            }
        }
    }

    /// A replacement in its turn: a mutation of the patch of the rank `r`, which stood at the place `was`.
    fn replace(
        &mut self,
        all: &[Candidate],
        (r, was): (usize, usize),
        d: &Done,
        at: usize,
        generation: i32,
    ) -> Result<(), Stop> {
        let (j, order) = (&d.judged, &d.order[..]);
        self.tried[0] += 1;
        let f = text("%2.4e", j.fitness.whole);
        let t = format!("replacement {r} MUTATION: new optimal fitness found at {at}: {f}\n");
        self.meet(j)?;
        if self.take(order, j, &t) {
            self.replaced = true;
            self.sum[0] += 1;
            self.won[0] += 1;
            // (named by its parent's place, a crossover by its parents' ranks: observed)
            self.save(&all[was].order, &format!("surf_{}_{was}", generation - 1))?;
            self.save_best(order, Some(format!("best_{generation}_{was}m")))?;
            self.save_movie(order)?;
        }
        Ok(())
    }

    /// A child better than all before it saved after its two parents.
    fn save_child(
        &mut self,
        all: &[Candidate],
        rank: &[usize],
        parents: [usize; 2],
        (order, at, how): (&[u32], usize, &str),
        generation: i32,
    ) -> Result<(), Stop> {
        for r in parents {
            self.save(&all[rank[r]].order, &format!("surf_{}_{r}", generation - 1))?;
        }
        let [a, b] = parents;
        let name = format!("best_{generation}_{at}{how}{a}_{b}");
        self.save_best(order, Some(name))?;
        self.save_movie(order)
    }

    /// The defect's vertices that no patch used taken out, and of the others the worst, a part `p` of them: how many.
    fn eliminate(&mut self, p: f64) -> usize {
        let mut count = 0;
        let by = self.run.eliminations;
        for (v, u) in self.uses.iter().enumerate() {
            if !self.gone[v] && u.count == 0 {
                self.gone[v] = true;
                self.gone_by[v] = by;
                count += 1;
            }
        }
        let kept = self.gone.iter().filter(|g| !**g).count();
        if kept < 10 {
            return 0;
        }
        self.run.threshold /= 2.0;
        let most = ((p * kept as f64) as usize).max(1);
        for n in 0..most {
            let mut worst: Option<usize> = None;
            for (v, u) in self.uses.iter().enumerate() {
                if !self.gone[v] && u.mean > worst.map_or(0.0, |w| self.uses[w].mean) {
                    worst = Some(v);
                }
            }
            let Some(v) = worst else {
                break;
            };
            if 2 * n > most && (self.places[v] as f32) < self.run.threshold {
                break;
            }
            self.gone[v] = true;
            self.gone_by[v] = by;
            count += 1;
        }
        count
    }
}

/// What becomes of an order by a mutation: which places are exchanged; the order itself where that hangs on what stands there.
fn mutated(
    base: Base,
    n: usize,
    crossing: Option<&[Crossing]>,
    g: &mut Draws,
) -> (Base, Vec<[u32; 2]>) {
    if crossing.is_none() {
        let last = n as f64 - 0.1;
        let mut swaps = Vec::with_capacity(n / 8);
        for i in 0..n as u32 {
            if g.next(0.0, 1.0) < 0.1 {
                swaps.push([i, g.next(0.0, last) as u32]);
            }
        }
        return (base, swaps);
    }
    let mut order = match base {
        Base::Of(a) => a.to_vec(),
        Base::Mix(a, b) => mix(&a, &b),
    };
    mutate(&mut order, crossing, g);
    (Base::Of(Arc::new(order)), Vec::new())
}

/// An order that takes the next edge not taken yet from two others: one of the first, then two of each in turn, the second's first
/// (observed).
fn mix(a: &[u32], b: &[u32]) -> Vec<u32> {
    let mut taken = vec![false; a.len()];
    let mut out = Vec::with_capacity(a.len());
    let mut at = [0usize; 2];
    let of = [a, b];
    for k in 0..a.len() {
        let w = k.div_ceil(2) % 2;
        while taken[of[w][at[w]] as usize] {
            at[w] += 1;
        }
        let e = of[w][at[w]];
        taken[e as usize] = true;
        out.push(e);
    }
    out
}
