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
use super::options::{Options, text};
use super::save::Saver;

/// What the searches of a run share.
pub(crate) struct Run {
    pub draws: Draws,
    /// The patches made by a mutation, by a crossover; the vertices taken out of the patches kept.
    pub mutations: usize,
    pub crossovers: usize,
    pub eliminated: usize,
    /// The terms of the present defect's first patch.
    first: Fitness,
    /// The place in a defect below which its worst vertex ends an elimination: halved each time, and 0 after 151 times (a
    /// single-precision number: observed).
    threshold: f32,
}

impl Run {
    pub fn new(p: &mut Process) -> Result<Run, Stop> {
        Ok(Run {
            draws: Draws::new(p)?,
            mutations: 0,
            crossovers: 0,
            eliminated: 0,
            first: Fitness::default(),
            threshold: 4.0,
        })
    }
}

/// The best patch found: its order and the defect's vertices it does without.
pub(crate) struct Best {
    pub order: Vec<u32>,
    pub gone: Vec<bool>,
    /// How far each of the defect's vertices moved on average, over all patches of the search.
    pub moved: Vec<f32>,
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
struct Limits {
    patches: usize,
    unchanged: i32,
}

impl Limits {
    fn new(p: &mut Process, o: &Options, edges: usize) -> Limits {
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
    if o.verbose < 2 {
        return;
    }
    let j = Judged {
        fitness: *f,
        moved: Vec::new(),
        flat: Vec::new(),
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
    uses: Vec<Use>,
    best: Best,
    best_fitness: f64,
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
        } = site;
        let rooms = (0..threads.max(1))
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
            uses: vec![Use::default(); b.kept],
            best: Best {
                order: Vec::new(),
                gone: Vec::new(),
                moved: Vec::new(),
            },
            best_fitness: f64::NEG_INFINITY,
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

    fn say(&mut self, t: &str) {
        if self.o.verbose >= 2 {
            self.p.put_err(t.as_bytes());
        }
    }

    /// The lines about a patch.
    fn tell(&mut self, j: &Judged) {
        let t = lines(j, &self.run.first);
        self.say(&t);
    }

    /// Whether a patch is the best so far, which it is then.
    fn take(&mut self, order: &[u32], j: &Judged, what: &str) -> bool {
        for &(v, n) in &j.flat {
            tell_flat(self.p, self.b.global[v as usize], n);
        }
        self.count(j);
        if j.fitness.whole <= self.best_fitness || j.fitness.whole.is_nan() {
            return false;
        }
        self.best_fitness = j.fitness.whole;
        self.best = Best {
            order: order.to_vec(),
            gone: self.gone.clone(),
            moved: Vec::new(),
        };
        self.say(what);
        self.tell(j);
        true
    }

    /// The first patches.
    fn begin(&mut self, count: usize) -> Result<Vec<Candidate>, Stop> {
        let groups = if self.o.select {
            clusters(self.p, self.b)
        } else {
            Vec::new()
        };
        let n = self.b.edges.len();
        let g = &mut self.run.draws;
        let orders: Vec<Vec<u32>> = (0..count).map(|i| first_order(i, n, &groups, g)).collect();
        let refs: Vec<&[u32]> = orders.iter().map(Vec::as_slice).collect();
        if let Some(s) = self.saver {
            for (i, order) in orders.iter().enumerate() {
                let name = format!("rh.defect_{}_select{i}", s.defect);
                let what = (&order[..], &self.gone[..]);
                s.patch(self.p, self.b, self.judge, &mut self.rooms[0], what, &name)?;
            }
        }
        let judged = self.score(&refs)?;
        for (i, (order, j)) in orders.iter().zip(&judged).enumerate() {
            let f = j.fitness.whole;
            if self.o.select {
                let t = format!("for the patch #{i}, we have fitness = {} \n", text("%f", f));
                self.say(&t);
            }
            if i == 0 {
                self.run.first = j.fitness;
                self.best_fitness = f64::NEG_INFINITY;
                self.take(order, j, "initial defect\n");
                self.best_fitness = f;
                if self.best.order.is_empty() {
                    self.best = Best {
                        order: order.clone(),
                        gone: self.gone.clone(),
                        moved: Vec::new(),
                    };
                }
            } else {
                let t = format!("new optimal fitness found at {i}: {}\n", text("%2.4f", f));
                self.take(order, j, &t);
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
            let p = self.run.draws.next(0.0, 1.0);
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
        let limits = Limits::new(self.p, self.o, self.b.edges.len());
        let m = limits.patches;
        let mut all = self.begin(m)?;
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
        while idle < limits.unchanged && g != self.o.generations {
            let rank = self.ranks(&all);
            let mut next: Vec<Candidate> = (0..elite).map(|r| all[rank[r]].clone()).collect();
            for r in 0..replaced {
                let mut order = all[rank[r]].order.clone();
                mutate(&mut order, &mut self.run.draws);
                let j = self.score(&[&order])?;
                let at = next.len();
                let f = j[0].fitness.whole;
                let t = format!(
                    "replacement {r} MUTATION: new optimal fitness found at {at}: {}\n",
                    text("%2.4e", f)
                );
                if self.take(&order, &j[0], &t) {
                    idle = 0;
                    self.run.mutations += 1;
                }
                next.push(Candidate { order, fitness: f });
            }
            let parents = self.parents(&all, &rank, chosen, children);
            self.cross(&all, &rank, &parents, &mut next)?;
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
            if same(top, last) {
                idle += 1;
            } else {
                last = top;
                idle = 0;
            }
            if !self.o.eliminate {
                continue;
            }
            if idle >= limits.unchanged {
                match noted {
                    Some((at, best)) if top <= best => {
                        if g - at >= NEXT {
                            break;
                        }
                    }
                    _ => noted = Some((g, top)),
                }
                idle -= 5;
                self.say("Deleting worst vertices : ");
                let n = self.eliminate(0.2);
                self.say(&format!("{n} vertices have been deleted\n"));
                if n == 0 {
                    break;
                }
            } else if g > 10 && (g - 1) % 3 == 0 {
                match self.eliminate(0.1) {
                    0 => {}
                    1 => self.say("Worst vertex has been deleted\n"),
                    n => {
                        self.say(&format!(
                            "Worst {n} vertices have been deleted (corresponds to ~1%)\n"
                        ));
                    }
                }
            }
        }
        self.best.moved = self.uses.iter().map(|u| u.mean).collect();
        Ok(self.best)
    }

    /// The children of a generation, drawn ahead, judged side by side and taken in turn.
    fn cross(
        &mut self,
        all: &[Candidate],
        rank: &[usize],
        parents: &[usize],
        next: &mut Vec<Candidate>,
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
            let mut g = self.run.draws.clone();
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
                mutate(&mut mutated, &mut g);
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
                if self.take(&d.order, &j, &what("", f, at)) {
                    self.run.crossovers += 1;
                    next.push(Candidate {
                        order: d.order.clone(),
                        fitness: f,
                    });
                    self.run.draws = d.between.clone();
                    again = true;
                    break;
                }
                let j = one(self, 2 * i + 1)?;
                let f = j.fitness.whole;
                if self.take(&d.mutated, &j, &what(" & MUTATION", f, at)) {
                    self.run.crossovers += 1;
                    self.run.mutations += 1;
                }
                next.push(Candidate {
                    order: d.mutated.clone(),
                    fitness: f,
                });
            }
            if !again {
                self.run.draws = g;
            }
        }
        Ok(())
    }

    /// The defect's vertices that no patch used taken out, and of the others the worst, a part `p` of them: how many.
    fn eliminate(&mut self, p: f64) -> usize {
        let mut count = 0;
        for (g, u) in self.gone.iter_mut().zip(&self.uses) {
            if !*g && u.count == 0 {
                *g = true;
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
