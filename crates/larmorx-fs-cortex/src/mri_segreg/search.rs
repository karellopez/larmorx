// SPDX-License-Identifier: Apache-2.0
//! The searches (spec §6): the relative cost, one parameter's range, the grid over six, Powell's method.

use std::io::Write;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Instant;

use larmorx_core::defects::{FS_2050, FS_2052};
use larmorx_fs_core::maths::matrix::Matrix;
use larmorx_fs_core::mri::volume::ENOMEM;
use larmorx_fs_core::process::codes;
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::threads::{each, pieces, team};

use super::cost::{Mean, Measures, Vertices};
use super::evaluate::{Ground, Parameters, START, changed};
use super::options::{Options, Range};
use super::points::{Side, chosen};
use super::report::{File, Text, create, text};

/// What Powell's search ended with.
pub(crate) struct Found {
    pub iterations: i32,
    pub evaluations: usize,
    pub seconds: f64,
}

pub(crate) struct Search<'a> {
    ground: &'a Ground,
    pub vertices: Vertices,
    threads: usize,
}

/// Where a search's lowest cost begins.
const HIGHEST: f64 = 10e10;

/// `--cur-reg`'s file. FreeSurfer writes it at every better evaluation, some dozens of times a second; a file written again and again
/// waits for a busy disk each time. Here it is written at the first one, then once a second, and at the search's end: the same file
/// in the end.
#[derive(Default)]
struct Current {
    written: Option<Instant>,
    /// Better than the file.
    waiting: Option<Matrix>,
}

impl Current {
    fn better(&mut self, m: &Matrix, write: impl FnOnce(&Matrix) -> i32) {
        if self.written.is_some_and(|t| t.elapsed().as_secs() < 1) {
            self.waiting = Some(m.clone());
            return;
        }
        // (one that cannot be written is tried, and its error said, every time, as FreeSurfer does)
        self.written = (write(m) == 0).then(Instant::now);
        self.waiting = None;
    }
}

/// `--preopt-file`, when it was asked for.
fn searched(p: &mut Process, o: &Options) -> Result<Option<File>, Stop> {
    o.search_file.as_ref().map(|n| create(p, n)).transpose()
}

/// The positions of a grid evaluated before their lines are printed.
const BATCH: usize = 2048;

impl<'a> Search<'a> {
    pub fn new(ground: &'a Ground, vertices: Vertices, threads: usize) -> Search<'a> {
        Search {
            ground,
            vertices,
            threads,
        }
    }

    pub fn measures(&mut self, p: &mut Process, at: &Matrix) -> Result<Measures, Stop> {
        self.ground.measures(p, &self.vertices, at, |_| {})
    }

    /// The mean costs of several positions, each on one thread, in their order.
    fn costs(
        &self,
        p: &mut Process,
        vertices: &Vertices,
        at: &[Matrix],
    ) -> Result<Vec<Mean>, Stop> {
        let g = self.ground;
        if !g.quick() {
            let mut quiet = Process::silent(p.env.clone(), p.mode());
            let one = |m| g.mean_cost(&mut quiet, vertices, m, 1);
            return at.iter().map(one).collect();
        }
        let mut to = vec![
            Mean {
                cost: 0.0,
                count: 0
            };
            at.len()
        ];
        let size = at.len().div_ceil(self.threads.max(1) * 4).max(1);
        each(self.threads, pieces(&mut to, size), |(first, to)| {
            for (k, to) in to.iter_mut().enumerate() {
                *to = vertices.mean_cost(&g.setting(), &g.rows(&at[first + k]), 1);
            }
        });
        Ok(to)
    }

    /// The cost of a registration over the mean cost at eight turns around it (§5).
    pub fn relative(&mut self, p: &mut Process, at: &Matrix) -> Result<f64, Stop> {
        p.put_out(b"Computing relative cost\n");
        self.ground.checked(p)?;
        let turns: Vec<[f64; 3]> = (0..8)
            .map(|k| [4, 2, 1].map(|bit| if k & bit == 0 { -25.0 } else { 25.0 }))
            .collect();
        let mut places = Vec::new();
        for t in &turns {
            let mut q = START;
            q[3..6].copy_from_slice(t);
            places.push(changed(p, at, &q, 6)?);
        }
        places.push(changed(p, at, &START, 6)?);
        let costs = self.costs(p, &self.vertices, &places)?;
        let mut sum = 0.0;
        let said = self.ground.said();
        let mut t = text().words(&said);
        for (k, (turn, c)) in turns.iter().zip(&costs).enumerate() {
            sum += c.cost;
            t = t
                .words(&said)
                .words(format!("{k:2}  "))
                .numbers(b"%5.1f ", turn)
                .numbers(b"  %8.6f\n", &[c.cost]);
        }
        let mean = sum / 8.0;
        let here = costs[8].cost;
        let relative = here / mean;
        t = t
            .words(b"REL:  8  ")
            .numbers(b"%8.6f ", &[here])
            .numbers(b"%11.6f  ", &[sum])
            .numbers(b"%8.6f ", &[mean])
            .numbers(b"rel = %g \n", &[relative]);
        p.put_out(&t.0);
        Ok(relative)
    }

    /// `--1dpreopt`: one parameter over a range.
    pub fn one(
        &mut self,
        p: &mut Process,
        sum: &mut File,
        o: &Options,
        at: &mut Parameters,
    ) -> Result<(), Stop> {
        let range = &o.range;
        let mut file = searched(p, o)?;
        let head = text()
            .words(b"\nPerforming 1D preopt ")
            .numbers(b"%g ", &[range.from, range.to])
            .numbers(b"%g\n", &[range.step]);
        both(p, sum, &head);
        let n = self.ground.parameters;
        // (past its parameters the registration does not change: reproduced, its value is shown all the same)
        let which = usize::try_from(o.one_of).ok().filter(|&k| k < START.len());
        if !(0..n).contains(&o.one_of) {
            let what = format!("--preopt-dim {} of {n} parameters", o.one_of);
            p.note(&FS_2052, what);
            if p.mode().fix() {
                let last = n - 1;
                p.put_err(format!("ERROR: --preopt-dim must be 0 to {last}\n").as_bytes());
                return Err(Stop::Exit(1));
            }
        }
        stepped(p, range)?;
        let mut lowest = HIGHEST;
        let mut best = which.map_or(0.0, |k| at[k]);
        let mut x = range.from;
        while x <= range.to {
            let mut q = *at;
            if let Some(k) = which {
                q[k] = x;
            }
            p.put_out(&self.ground.said());
            let m = self.ground.registration(p, &q)?;
            let c = self.cost(p, &m)?.cost;
            if c < lowest {
                (lowest, best) = (c, x);
            }
            let t = text().numbers(b"%8.4lf ", &[x, c, lowest]).words(b"\n");
            both(p, sum, &t);
            sum.flush();
            if let Some(f) = &mut file {
                f.write(&text().numbers(b"%8.8lf ", &[x, c]).words(b"\n").0);
            }
            x += range.step;
        }
        file.iter_mut().for_each(File::flush);
        if let Some(k) = which {
            at[k] = best;
        }
        if !o.search_only {
            // (FreeSurfer evaluates the best place once more)
            p.put_out(&self.ground.said());
            both(p, sum, &text().words(b"\n"));
        }
        Ok(())
    }

    fn cost(&mut self, p: &mut Process, m: &Matrix) -> Result<Mean, Stop> {
        let threads = self.threads;
        self.ground.mean_cost(p, &self.vertices, m, threads)
    }

    /// `--brute`: six parameters over a grid.
    pub fn grid(
        &mut self,
        p: &mut Process,
        sum: &mut File,
        o: &Options,
        sides: &[Side; 2],
        at: &mut Parameters,
    ) -> Result<(), Stop> {
        let begun = Instant::now();
        let mut file = searched(p, o)?;
        let turns = o.range;
        let shifts = o.grid_shift.unwrap_or(turns);
        stepped(p, &shifts)?;
        if o.grid_turns {
            stepped(p, &turns)?;
        } else {
            p.note(&FS_2050, "the shifts alone searched for --brute_trans");
        }
        // (the count shown is of steps that need not be whole)
        let one = (turns.to - turns.from) / turns.step + 1.0;
        let head = text()
            .words(b"Brute force preopt ")
            .numbers(b"%g ", &[turns.from, turns.to])
            .numbers(b"%g, ", &[turns.step])
            .words(format!("n = {}\n", one.powi(6) as i32));
        p.put_out(b"\n------------------------------------\n");
        p.put_out(&head.0);
        sum.write(b"\n");
        sum.write(&head.0);
        let along = |r: &Range| {
            let mut v = Vec::new();
            let mut x = r.from;
            while x <= r.to {
                v.push(x);
                x += r.step;
            }
            v
        };
        let shift = along(&shifts);
        let turn = if o.grid_turns {
            along(&turns)
        } else {
            vec![0.0]
        };
        let sizes = [
            shift.len(),
            shift.len(),
            shift.len(),
            turn.len(),
            turn.len(),
            turn.len(),
        ];
        let all: usize = sizes.iter().product();
        let place = |mut k: usize| {
            let mut q = *at;
            for d in (0..6).rev() {
                let list = if d < 3 { &shift } else { &turn };
                q[d] = list[k % sizes[d]];
                k /= sizes[d];
            }
            q
        };
        let (vertices, _) = chosen(sides, o.grid_every.max(1) as usize);
        let mut lowest = HIGHEST;
        let mut best = *at;
        let said = self.ground.said();
        for first in (0..all).step_by(BATCH) {
            let list: Vec<Parameters> = (first..all.min(first + BATCH)).map(place).collect();
            let mut positions = Vec::with_capacity(list.len());
            for q in &list {
                positions.push(self.ground.registration(p, q)?);
            }
            let costs = self.costs(p, &vertices, &positions)?;
            for (k, (q, c)) in list.iter().zip(&costs).enumerate() {
                let (count, c) = (first + k, c.cost);
                let lower = c < lowest;
                p.put_out(&said);
                if lower {
                    (lowest, best) = (c, *q);
                }
                if let Some(f) = &mut file {
                    let t = text().numbers(b"%8.8lf ", &q[..6]);
                    f.write(&t.numbers(b"   %8.8lf\n", &[c]).0);
                }
                if lower || count % 1000 == 0 {
                    let minutes = begun.elapsed().as_secs_f64() / 60.0;
                    let t = text()
                        .words(format!("{count:6} "))
                        .numbers(b"%8.4lf ", &q[..6])
                        .numbers(b"   %8.4lf", &[c])
                        .numbers(b" %8.4lf ", &[lowest])
                        .numbers(b"%4.1f\n", &[minutes]);
                    both(p, sum, &t);
                    p.flush();
                    sum.flush();
                }
            }
        }
        file.iter_mut().for_each(File::flush);
        *at = best;
        // (FreeSurfer evaluates the best place once more)
        p.put_out(&said);
        let t = text()
            .words(b"Brute Force --------------------------\n")
            .numbers(b"Min cost was %lf\n", &[lowest])
            .words(format!("Number of iterations {all:5}\n"))
            .numbers(b"Search time %lf sec\n", &[begun.elapsed().as_secs_f64()])
            .words(b"Parameters at best (transmm, rotdeg)\n")
            .numbers(b"%7.3lf ", &best[..3])
            .numbers(b"%6.3lf ", &best[3..6])
            .words(b"\n--------------------------------------------\n");
        p.put_out(&t.0);
        if !o.search_only {
            both(p, sum, &text().words(b"\n"));
        }
        Ok(())
    }

    /// Powell's method from `at`.
    pub fn powell(
        &mut self,
        p: &mut Process,
        o: &Options,
        _volume: &[u8],
        at: &mut Parameters,
    ) -> Result<Found, Stop> {
        let begun = Instant::now();
        let n = self.ground.parameters;
        let mut t = text().words(format!(
            "Starting Powell Minimization\nInit Powel Params dof = {n}\n"
        ));
        if n < 0 {
            return Err(unallocated(p, n, &t));
        }
        let n = n as usize;
        for (k, x) in at[..n].iter().enumerate() {
            t = t.words(format!("{k} ")).numbers(b"%g\n", &[*x]);
        }
        p.put_out(&t.0);
        let mut evaluations = match &o.evaluations_file {
            Some(name) => Some(create(p, name)?),
            None => None,
        };
        let mut x = vec![0f32; n + 1];
        for (to, from) in x[1..].iter_mut().zip(&at[..n]) {
            *to = *from as f32;
        }
        let mut directions = vec![0f32; n * n];
        for k in 0..n {
            directions[k * n + k] = 1.0;
        }
        // the minimiser prints on a process of its own, whose lines are passed on before each of the evaluations'
        let said = Said::default();
        let mut minimiser = Process::new(
            p.env.clone(),
            p.mode(),
            Box::new(said.clone()),
            Box::new(said.clone()),
        );
        minimiser.gdiag_no = p.gdiag_no;
        let (mut iterations, mut count) = (0, 0usize);
        let mut lowest = f64::INFINITY;
        let mut stop = None;
        let (ground, threads) = (self.ground, self.threads);
        let vertices = &self.vertices;
        let start = *at;
        let mut current = Current::default();
        let status = team(threads, || {
            let mut lowest_cost = 0f32;
            let mut evaluate = |x: &[f32]| -> f32 {
                if stop.is_some() {
                    return 0.0;
                }
                said.pass(p);
                p.put_out(&ground.said());
                let mut q = start;
                for (to, from) in q.iter_mut().zip(&x[1..]) {
                    *to = f64::from(*from);
                }
                let one = ground
                    .registration(p, &q)
                    .and_then(|m| Ok((ground.mean_cost(p, vertices, &m, threads)?, m)));
                let (c, m) = match one {
                    Ok(v) => v,
                    Err(e) => {
                        stop = Some(e);
                        return 0.0;
                    }
                };
                let lower = c.cost < lowest;
                if lower {
                    if count > 0 {
                        let t = text().words(format!("{count:4} "));
                        let t = shown(t, &q, n).numbers(b"  %12.10lf\n", &[c.cost]);
                        p.put_out(&t.0);
                        p.flush();
                    }
                    lowest = c.cost;
                    if let Some(name) = o.current.as_ref().filter(|_| count > 0) {
                        let write =
                            |m: &Matrix| super::write_register(p, o, &ground.volume, m, name);
                        current.better(&m, write);
                    }
                }
                if let Some(f) = &mut evaluations {
                    let t = shown(text().words(format!("{count:4} ")), &q, n);
                    let t = t.numbers(b"  %8.5lf ", &[c.cost]);
                    let t = t.numbers(b"%8.5lf ", &[lowest]);
                    f.write(&t.words(format!("{:7}\n", c.count)).0);
                }
                count += 1;
                c.cost as f32
            };
            minimiser.open_powell2(
                &mut x,
                Some(&mut directions),
                n as i32,
                o.tolerance as f32,
                o.line_tolerance as f32,
                o.most,
                &mut iterations,
                &mut lowest_cost,
                &mut evaluate,
                None,
            )
        });
        let _ = status;
        if let (Some(name), Some(m)) = (&o.current, current.waiting.take()) {
            super::write_register(p, o, &ground.volume, &m, name);
        }
        evaluations.iter_mut().for_each(File::flush);
        said.pass(p);
        let notices = minimiser.take_notices();
        for n in notices.as_slice() {
            p.note(n.defect, n.detail.clone());
        }
        if let Some(e) = stop {
            return Err(e);
        }
        for (to, from) in at.iter_mut().zip(&x[1..]) {
            *to = f64::from(*from);
        }
        p.put_out(format!("Powell done niters = {iterations}\n").as_bytes());
        p.put_out(&self.ground.said());
        Ok(Found {
            iterations,
            evaluations: count,
            seconds: begun.elapsed().as_secs_f64(),
        })
    }
}

/// FreeSurfer's end when it makes room for a number of parameters below 0 (FS-1938).
fn unallocated(p: &mut Process, n: i32, t: &Text) -> Stop {
    if n == -1 {
        p.put_err(b"terminate called after throwing an instance of 'std::bad_alloc'\n");
        p.put_err(b"  what():  std::bad_alloc\n");
        return Stop::Exit(134);
    }
    p.put_out(&t.0);
    p.errno = ENOMEM;
    let t = format!("could not allocate vector(1, {n})");
    match p.error_exit(codes::NO_MEMORY, t.as_bytes()) {
        Err(stop) => stop,
        Ok(()) => Stop::Exit(254),
    }
}

/// The parameters of an evaluation's line.
fn shown(t: Text, q: &Parameters, n: usize) -> Text {
    let mut t = t.numbers(b"%6.3lf ", &q[..6]);
    if n > 6 {
        t = t.words(b"sc: ").numbers(b"%5.3lf ", &q[6..9]);
    }
    if n > 9 {
        t = t.words(b"sh: ").numbers(b"%6.3lf ", &q[9..12]);
    }
    t
}

/// A search with a step that never ends (FS-2050).
fn stepped(p: &mut Process, r: &Range) -> Result<(), Stop> {
    if r.step > 0.0 || r.from > r.to {
        return Ok(());
    }
    p.note(&FS_2050, "an error: the search would never end");
    p.put_err(b"ERROR: a search's step must be above 0\n");
    Err(Stop::Exit(1))
}

fn both(p: &mut Process, sum: &mut File, t: &Text) {
    p.put_out(&t.0);
    sum.write(&t.0);
}

/// Lines written by one process and passed on to another.
#[derive(Clone, Default)]
struct Said(Arc<Mutex<Vec<u8>>>);

impl Said {
    fn pass(&self, p: &mut Process) {
        let mut b = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if !b.is_empty() {
            p.put_out(&b);
            b.clear();
        }
    }
}

impl Write for Said {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .extend_from_slice(b);
        Ok(b.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}
