// SPDX-License-Identifier: Apache-2.0
//! The search for a defect's best patch as FreeSurfer makes it (`specs/mris_fix_topology.md` §4d): generations of ten orders, the best
//! kept, crossed and mutated.
//!
//! The draws come from one stream, and what is drawn next hangs on one question only: is a child better than the best so far? It hardly
//! ever is. So a generation's orders are drawn as if none were, and judged side by side; their results are taken in turn, and where one
//! is better, what was drawn after it is drawn again from where the stream stood. The answer is the one of a single thread.

use larmorx_core::defects::{FS_1565, FS_1566};
use larmorx_core::math;
use larmorx_fs_core::process::codes;
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::threads::each;

use super::bench::Bench;
use super::clusters::{clusters, first_order, mutate};
use super::draws::Draws;
use super::fitness::{Fitness, Judge, Room};
use super::moves::Memory;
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
    /// The defects searched so far, the eliminations made, the surfaces saved for a movie.
    pub searched: i32,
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
            eliminations: 0,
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
    /// The elimination that took each of them out; 0 for none.
    pub gone_by: Vec<u8>,
    /// How far each of the defect's vertices moved on average, over all patches of the search.
    pub moved: Vec<f32>,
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
            memory: Memory::default(),
            story: String::new(),
        }
    }
}

/// An order and how likely its patch is.
#[derive(Clone, Default)]
struct Candidate {
    order: Vec<u32>,
    fitness: f64,
}

/// What a judged patch leaves.
#[derive(Clone, Default)]
struct Judged {
    fitness: Fitness,
    /// The defect's vertices it reaches, and how far each moved.
    moved: Vec<(u32, f32)>,
    /// Its vertices, edges and faces, and the kept vertices it does not reach.
    counts: [usize; 4],
    /// The vertices whose faces' directions cancelled while it was moved, and how many faces each has.
    flat: Vec<(u32, u32)>,
    trouble: Trouble,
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
    /// The most edges in the list of those that cross an edge (`-edge_table`).
    pub crossing: usize,
}

impl Limits {
    pub fn new(p: &mut Process, o: &Options, edges: usize) -> Limits {
        let (mut patches, mut unchanged) = (o.patches, o.unchanged);
        let mut crossing = 1000;
        let advice = b"This often happens because cerebellum or dura has not been removed from wm.mgz.\nThis may cause recon-all to run very slowly or crash.\nif so, see https://surfer.nmr.mgh.harvard.edu/fswiki/FsTutorial/TopologicalDefect_freeview\n";
        if edges > 200_000 {
            p.put_out(&[&b"An extra large defect has been detected...\n"[..], advice].concat());
            patches = patches.clamp(1, 3);
            crossing = 25;
            unchanged = unchanged.min(1);
        } else if edges > 100_000 {
            p.put_out(&[&b"A large defect has been detected...\n"[..], advice].concat());
            patches = patches.min(10);
            crossing = 100;
            unchanged = unchanged.min(1);
        } else if edges > 50_000 {
            patches = (patches / 2).max(1);
            unchanged /= 5;
            crossing = 200;
        }
        Limits {
            patches: patches.max(1) as usize,
            unchanged,
            crossing,
        }
    }
}

/// The line about a vertex without a direction.
fn tell_flat(p: &mut Process, v: u32, faces: u32) {
    p.put_err(
        format!("normal vector of length zero at vertex {v} with {faces} faces\n").as_bytes(),
    );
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
        }
    }

    /// The patches of some orders, judged side by side.
    fn score(&mut self, orders: &[&[u32]]) -> Result<Vec<Judged>, Stop> {
        let (b, judge, gone) = (self.b, self.judge, &self.gone[..]);
        let mut out: Vec<Result<Judged, Stop>> = Vec::new();
        out.resize_with(orders.len(), || Ok(Judged::default()));
        let many = self.rooms.len().min(orders.len()).max(1);
        let next = std::sync::atomic::AtomicUsize::new(0);
        let slots: Vec<std::sync::Mutex<&mut Result<Judged, Stop>>> =
            out.iter_mut().map(std::sync::Mutex::new).collect();
        each(
            many,
            self.rooms[..many].iter_mut().collect(),
            |room: &mut Room| {
                loop {
                    let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    let Some(order) = orders.get(i) else {
                        break;
                    };
                    let judged = judge.score(room, b, order, gone).map(|fitness| {
                        let inside = &room.patch.inside;
                        let left = gone.iter().filter(|g| !**g).count();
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
                                left - inside.len(),
                            ],
                            flat: std::mem::take(&mut room.lay.flat),
                            trouble: room.patch.trouble,
                        }
                    });
                    if let Ok(mut to) = slots[i].lock() {
                        **to = judged;
                    }
                }
            },
        );
        drop(slots);
        out.into_iter().collect()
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

    /// Whether a patch is the best so far, which it is then: `what` is told.
    fn take(&mut self, order: &[u32], j: &Judged, what: &str) -> Result<bool, Stop> {
        j.trouble.check(self.p)?;
        for &(v, n) in &j.flat {
            tell_flat(self.p, self.b.global[v as usize], n);
        }
        self.count(j);
        self.judged += 1;
        if j.fitness.whole <= self.best_fitness || j.fitness.whole.is_nan() {
            return Ok(false);
        }
        self.keep(order, j);
        self.say(what);
        self.tell(j);
        Ok(true)
    }

    fn keep(&mut self, order: &[u32], j: &Judged) {
        self.best_fitness = j.fitness.whole;
        self.best.order = order.to_vec();
        self.best.gone.clone_from(&self.gone);
        self.best.gone_by.clone_from(&self.gone_by);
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
        let orders: Vec<Vec<u32>> = (0..count)
            .map(|i| first_order(i, n, &groups, crossing, g))
            .collect();
        let refs: Vec<&[u32]> = orders.iter().map(Vec::as_slice).collect();
        let judged = self.score(&refs)?;
        for (i, (order, j)) in orders.iter().zip(&judged).enumerate() {
            j.trouble.check(self.p)?;
            let f = j.fitness.whole;
            if self.o.select {
                let t = format!("for the patch #{i}, we have fitness = {} \n", text("%f", f));
                self.say_low(&t);
            }
            self.save(order, &format!("select{i}"))?;
            self.save_movie(order)?;
            if i == 0 {
                self.run.first = j.fitness;
                for &(v, n) in &j.flat {
                    tell_flat(self.p, self.b.global[v as usize], n);
                }
                self.count(j);
                self.judged += 1;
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
                if self.take(order, j, &t)? {
                    self.save_best(order, Some(format!("best_0_{i}")))?;
                }
            }
            if self.is_enough() {
                break;
            }
        }
        Ok(orders
            .into_iter()
            .zip(&judged)
            .map(|(order, j)| Candidate {
                order,
                fitness: j.fitness.whole,
            })
            .collect())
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
        let glibc = self.p.mode().reproduce();
        let exp = |x: f64| {
            if glibc {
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
            for r in 0..replaced {
                let mut order = all[rank[r]].order.clone();
                mutate(&mut order, self.b.crossing.as_deref(), self.run.draws());
                self.tried[0] += 1;
                let j = self.score(&[&order])?;
                let at = next.len();
                let f = j[0].fitness.whole;
                let t = format!(
                    "replacement {r} MUTATION: new optimal fitness found at {at}: {}\n",
                    text("%2.4e", f)
                );
                if self.take(&order, &j[0], &t)? {
                    idle = 0;
                    self.run.mutations += 1;
                    self.won[0] += 1;
                    // (named by its parent's place, a crossover by its parents' ranks: observed)
                    let at = rank[r];
                    self.save(&all[at].order, &format!("surf_{}_{at}", g - 1))?;
                    self.save_best(&order, Some(format!("best_{g}_{at}m")))?;
                    self.save_movie(&order)?;
                    if self.is_enough() {
                        return Ok(self.end());
                    }
                }
                next.push(Candidate { order, fitness: f });
            }
            let parents = self.parents(&all, &rank, chosen, children);
            self.cross(&all, &rank, &parents, &mut next, g)?;
            if self.is_enough() {
                return Ok(self.end());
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
            let refs: Vec<&[u32]> = orders.iter().map(Vec::as_slice).collect();
            for (order, j) in orders.iter().zip(self.score(&refs)?) {
                if i % 100 == 0 {
                    self.p.put_err(format!("iteration {i}\n").as_bytes());
                }
                j.trouble.check(self.p)?;
                for &(v, n) in &j.flat {
                    tell_flat(self.p, self.b.global[v as usize], n);
                }
                self.count(&j);
                self.judged += 1;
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

    /// The children of a generation, drawn ahead, judged side by side and taken in turn.
    fn cross(
        &mut self,
        all: &[Candidate],
        rank: &[usize],
        parents: &[usize],
        next: &mut Vec<Candidate>,
        generation: i32,
    ) -> Result<(), Stop> {
        let children = parents.len();
        if children > 0 && parents.iter().all(|r| *r == parents[0]) {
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
        /// A child, its mutation, and the stream between the two.
        struct Drawn {
            other: usize,
            order: Vec<u32>,
            mutated: Vec<u32>,
            between: Draws,
        }
        let mut done = 0;
        while done < children {
            // every child from here on, drawn as if none were better
            let mut ahead: Vec<Drawn> = Vec::new();
            let mut g = self.run.draws().clone();
            for &own in &parents[done..] {
                let other = loop {
                    let r = parents[g.next(0.0, children as f64 - 0.001) as usize];
                    if r != own {
                        break r;
                    }
                };
                let (a, b) = (&all[rank[own]].order, &all[rank[other]].order);
                let order = if g.next(0.0, 1.0) < 0.5 {
                    mix(a, b)
                } else {
                    mix(b, a)
                };
                let between = g.clone();
                let mut mutated = order.clone();
                mutate(&mut mutated, self.b.crossing.as_deref(), &mut g);
                ahead.push(Drawn {
                    other,
                    order,
                    mutated,
                    between,
                });
            }
            let mut judged: Vec<Judged> = Vec::new();
            let mut again = false;
            for (i, d) in ahead.iter().enumerate() {
                let own = parents[done];
                let what = |s: &str, f: f64, at: usize| {
                    format!(
                        "CROSSOVER ({own} x {}){s}: new optimal fitness found at {at}: {}\n",
                        d.other,
                        text("%2.4e", f)
                    )
                };
                let mut one = |s: &mut Self, k: usize| -> Result<Judged, Stop> {
                    if judged.len() <= k {
                        let from = judged.len();
                        let to = (from + s.rooms.len()).min(2 * ahead.len());
                        let orders: Vec<&[u32]> = (from..to)
                            .map(|k| {
                                let d = &ahead[k / 2];
                                if k % 2 == 0 {
                                    &d.order[..]
                                } else {
                                    &d.mutated[..]
                                }
                            })
                            .collect();
                        judged.extend(s.score(&orders)?);
                    }
                    Ok(judged[k].clone())
                };
                let j = one(self, 2 * i)?;
                let at = next.len();
                let f = j.fitness.whole;
                done += 1;
                self.tried[1] += 1;
                if self.take(&d.order, &j, &what("", f, at))? {
                    self.run.crossovers += 1;
                    self.won[1] += 1;
                    self.save_child(all, rank, [own, d.other], (&d.order, at, "c"), generation)?;
                    next.push(Candidate {
                        order: d.order.clone(),
                        fitness: f,
                    });
                    self.run.draws = Some(d.between.clone());
                    if self.is_enough() {
                        return Ok(());
                    }
                    again = true;
                    break;
                }
                let j = one(self, 2 * i + 1)?;
                let f = j.fitness.whole;
                self.tried[0] += 1;
                if self.take(&d.mutated, &j, &what(" & MUTATION", f, at))? {
                    self.run.crossovers += 1;
                    self.run.mutations += 1;
                    self.won[0] += 1;
                    let new = (&d.mutated[..], at, "cm");
                    self.save_child(all, rank, [own, d.other], new, generation)?;
                    if self.is_enough() {
                        return Ok(());
                    }
                }
                next.push(Candidate {
                    order: d.mutated.clone(),
                    fitness: f,
                });
            }
            if !again {
                self.run.draws = Some(g);
            }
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
        self.run.eliminations = self.run.eliminations.wrapping_add(1);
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
