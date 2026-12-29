// SPDX-License-Identifier: Apache-2.0
//! What runs side by side. The script goes through its steps in FreeSurfer's order and hands every command over; here each waits for the commands
//! before it that write what it reads, or read or write what it writes ([`crate::files`]), and no longer. The threads of the call are shared by all
//! that runs at once, and so is the memory that FreeSurfer's largest program takes.
//!
//! What the script says is kept in its order, with each command's text in its place: standard output, the log and the lists read as if the steps had
//! run one after the other, whatever ended first. A command that fails ends the run at its place in that order; what was begun beside it is
//! let run to its end, and nothing after it is begun.
//!
//! On one thread there is no engine: every command runs where the script stands.

use std::cmp::Reverse;
use std::collections::{HashMap, VecDeque};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, SystemTime};

use larmorx_core::defects::UpstreamDefects;
use larmorx_fs_core::{Environment, Stop};

use crate::files::{self, Access};
use crate::programs::{Call, Ended, Programs, Stream};
use crate::stage::{Stage, To, own_work, system_work};
use crate::system::Clocked;
use crate::words::{Line, text};

/// What runs at once may hold this much together, MiB on a head of 1 mm: what FreeSurfer's largest program (`mri_ca_register`) takes there, and a tenth.
const MEMORY: u32 = 2300;

/// The variable that says how many threads the commands of a run share; 1: one command after the other, as FreeSurfer's script runs them.
pub const AT_ONCE: &str = "LARMORX_RECON_ALL_AT_ONCE";

/// The number of a command.
pub(crate) type Id = usize;

/// What a command said on its two streams, in the order in which it came.
pub(crate) type Said = Vec<(Stream, Vec<u8>)>;

/// Something the script does when all before it is done and told.
type Later = Box<dyn FnOnce(&mut Stage)>;

/// What stands in the script's order.
enum Piece {
    Text(To, Vec<u8>),
    Later(Later),
    Command(Id),
    /// The end of commands that ran beside each other whatever became of the others: here one that failed ends the run.
    Group(Id),
}

/// How a command is run and told.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct How {
    /// Where its two streams go; `None`: they are kept for the script.
    pub told: Option<(To, To)>,
    /// Its time after it.
    pub clock: bool,
    /// The script looks at its status: one that fails does not end the run.
    pub asked: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum State {
    Waiting,
    Runs,
    Done,
    /// Not run, as one before it failed.
    Left,
}

struct Command {
    line: Line,
    how: How,
    folder: Vec<u8>,
    env: Environment,
    /// What it makes anew: an old one goes before it begins.
    away: Vec<Vec<u8>>,
    /// The line and the folder that the record of an error names.
    last: Vec<u8>,
    /// What stands above its text.
    head: Vec<u8>,
    /// The commands that it waits for, those that wait for it, and the one before it in its list.
    before: usize,
    after: Vec<Id>,
    chained: Option<Id>,
    group: Option<usize>,
    access: Access,
    state: State,
    threads: usize,
    said: Said,
    clock: Option<Clocked>,
    ended: Option<std::io::Result<Ended>>,
    times: Vec<u8>,
    begun: f64,
    over: f64,
    /// The clock of the files at its start, less a tick of it.
    began: Option<SystemTime>,
}

/// What a command does with a file.
#[derive(Default)]
struct Known {
    writer: Option<Id>,
    readers: Vec<Id>,
    /// The last one took it away.
    gone: bool,
}

struct Job {
    id: Id,
    line: Line,
    folder: Vec<u8>,
    env: Environment,
    mode: UpstreamDefects,
    threads: Option<usize>,
}

enum Event {
    Said(Id, Stream, Vec<u8>),
    Ended(Id, std::io::Result<Ended>),
}

/// The commands of a run and what they wait for.
#[derive(Default)]
pub(crate) struct Engine {
    jobs: Option<Sender<Job>>,
    events: Option<Receiver<Event>>,
    threads: usize,
    commands: Vec<Command>,
    pieces: VecDeque<Piece>,
    files: HashMap<Vec<u8>, Known>,
    /// Links that the run made, and where they lead.
    links: HashMap<Vec<u8>, Vec<u8>>,
    /// What a file was to be newer than when the script looked.
    sources: HashMap<Vec<u8>, Vec<Vec<u8>>>,
    /// Files that go when the next command begins, which makes them anew.
    first_away: Vec<Vec<u8>>,
    /// The last command that waits for everything before it and everything after it for it.
    wall: Option<Id>,
    groups: Vec<bool>,
    group: Option<usize>,
    /// No command after this one is begun.
    until: Option<Id>,
    running: usize,
    /// The run is over: what the script still says is not said.
    stopped: Option<Stop>,
    /// The pieces are being told.
    telling: bool,
    begun: Option<std::time::Instant>,
}

impl Engine {
    pub fn open(&self) -> bool {
        self.jobs.is_some()
    }

    fn now(&self) -> f64 {
        self.begun.map_or(0.0, |b| b.elapsed().as_secs_f64())
    }

    /// Whether something of a file is still to come: who writes or takes it away last.
    fn pending(&self, name: &[u8]) -> Option<(&Known, Id)> {
        let known = self.files.get(name)?;
        let id = known.writer?;
        matches!(self.commands[id].state, State::Waiting | State::Runs).then_some((known, id))
    }

    /// Whether there is a file of this name when all before is done, where a command decides it.
    pub fn there(&self, name: &[u8]) -> Option<bool> {
        self.pending(name).map(|(known, _)| !known.gone)
    }

    /// Where a link of this name leads that a command is still to make.
    pub fn leads(&self, name: &[u8]) -> Option<Vec<u8>> {
        self.pending(name)?;
        self.links.get(name).cloned()
    }

    /// The command that may write a file, or leave it as it was, and has not ended.
    pub fn undecided(&self, name: &[u8]) -> Option<Id> {
        let (_, id) = self.pending(name)?;
        let maybe = &self.commands[id].access.maybe;
        maybe.iter().any(|m| m == name).then_some(id)
    }

    /// Which of the run's commands wrote a file last.
    fn made_by(&self, name: &[u8]) -> Option<Id> {
        let known = self.files.get(name)?;
        known.writer.filter(|_| !known.gone)
    }

    /// Whether the target is older than the source where the run's own order says it; `None` where only the files can.
    pub fn older(&self, target: &[u8], source: &[u8]) -> Option<bool> {
        match (self.made_by(target), self.made_by(source)) {
            (Some(t), Some(s)) => Some(s > t),
            (Some(_), None) => Some(false),
            (None, Some(_)) => Some(true),
            (None, None) => None,
        }
    }

    /// A file that is to be newer than its sources is made after them.
    pub fn follows(&mut self, target: Vec<u8>, sources: Vec<Vec<u8>>) {
        if self.open() {
            self.sources.insert(target, sources);
        }
    }

    /// The commands that must have ended before one that reads and writes this may begin; the files' last users brought up to date.
    fn order(&mut self, id: Id, access: &Access) -> Vec<Id> {
        let mut before: Vec<Id> = self.wall.into_iter().collect();
        if access.alone {
            before.extend(0..id);
            self.wall = Some(id);
            // (what it does to files nobody knows: they are asked themselves from here on)
            self.files.clear();
            self.links.clear();
            return before;
        }
        let mut reads = access.reads.clone();
        for w in &access.writes {
            reads.extend(self.sources.remove(w).unwrap_or_default());
        }
        let through = |names: &[Vec<u8>], links: &HashMap<Vec<u8>, Vec<u8>>| {
            let more: Vec<Vec<u8>> = names.iter().filter_map(|n| links.get(n).cloned()).collect();
            [names, &more].concat()
        };
        let reads = through(&reads, &self.links);
        for name in reads {
            let known = self.files.entry(name).or_default();
            before.extend(known.writer);
            known.readers.push(id);
        }
        let writes = if access.link.is_some() || access.gone {
            access.writes.clone()
        } else {
            through(&access.writes, &self.links)
        };
        for name in writes {
            let known = self.files.entry(name).or_default();
            before.extend(known.writer);
            before.append(&mut known.readers);
            known.writer = Some(id);
            known.gone = access.gone;
        }
        for name in &access.writes {
            self.links.remove(name);
        }
        if let Some((name, to)) = &access.link {
            self.links.insert(name.clone(), to.clone());
        }
        if let Some(from) = &access.moved {
            let known = self.files.entry(from.clone()).or_default();
            before.extend(known.writer);
            before.append(&mut known.readers);
            (known.writer, known.gone) = (Some(id), true);
        }
        before
    }

    /// Whether nothing runs beside a command.
    pub fn is_alone(&self, id: Id) -> bool {
        self.commands[id].access.alone
    }

    fn unended(&self, id: Id) -> bool {
        matches!(self.commands[id].state, State::Waiting | State::Runs)
    }

    /// Where the way from a command to the end of all that waits for it is longest, seconds on one thread.
    fn ways(&self) -> Vec<f32> {
        let mut ways = vec![0.0_f32; self.commands.len()];
        for id in (0..self.commands.len()).rev() {
            if self.unended(id) {
                let c = &self.commands[id];
                let next = c.after.iter().map(|&a| ways[a]).fold(0.0, f32::max);
                ways[id] = next + c.access.seconds / c.access.most.min(self.threads).max(1) as f32;
            }
        }
        ways
    }
}

/// Runs jobs until there are no more.
fn runner(jobs: &Mutex<Receiver<Job>>, events: &Sender<Event>, programs: &dyn Programs) {
    loop {
        let Ok(job) = jobs.lock().unwrap_or_else(PoisonError::into_inner).recv() else {
            return;
        };
        let ended = if own_work(&job.line) {
            let (status, said) = system_work(&job.folder, &job.line);
            if !said.is_empty() {
                let _ = events.send(Event::Said(job.id, Stream::Out, said));
            }
            Ok(Ended {
                status,
                ..Ended::default()
            })
        } else {
            let call = Call {
                argv: &job.line,
                folder: &job.folder,
                env: &job.env,
                mode: job.mode,
                threads: job.threads,
            };
            programs.run(&call, &mut |from, text| {
                let _ = events.send(Event::Said(job.id, from, text.to_vec()));
            })
        };
        if events.send(Event::Ended(job.id, ended)).is_err() {
            return;
        }
    }
}

impl<'a> Stage<'a> {
    /// Runs `script` with up to `threads` commands side by side; what it began has ended when this returns.
    pub fn side_by_side(
        &mut self,
        threads: usize,
        script: impl FnOnce(&mut Stage<'a>) -> Result<(), Stop>,
    ) -> Result<(), Stop> {
        // (texts of a relative name go into the folder that the script is in at that moment, FS-1818)
        let near = |name: &[u8]| !name.is_empty() && !crate::system::whole(name);
        let moving = self.mode().reproduce()
            && (near(&self.texts.log_name) || near(&self.texts.status_name));
        // (what `-parallel` lets go side by side has its order here too)
        if (threads < 2 && !self.o.parallel) || self.o.dry || moving {
            return script(self);
        }
        let programs = self.programs;
        let (jobs, taken) = channel();
        let (said, events) = channel();
        let taken = Arc::new(Mutex::new(taken));
        std::thread::scope(|scope| {
            for _ in 0..threads.max(1) {
                let (taken, said) = (Arc::clone(&taken), said.clone());
                scope.spawn(move || runner(&taken, &said, programs));
            }
            self.engine = Engine {
                jobs: Some(jobs),
                events: Some(events),
                threads: threads.max(1),
                begun: Some(std::time::Instant::now()),
                ..Engine::default()
            };
            let done = script(self);
            // (what stood before an end that the script came to is told first)
            let done = self.settle().and(done);
            // (an end that the script itself came to: what still runs is waited for)
            while self.engine.running > 0 {
                self.hear();
            }
            self.plan_written();
            self.engine = Engine::default();
            done
        })
    }

    /// How many threads the commands of this run share: the call's; with `-parallel` two hemispheres at least. [`AT_ONCE`] says another number.
    pub fn together(&self) -> usize {
        if let Some(own) = self.p.env.non_empty(AT_ONCE) {
            return std::str::from_utf8(own).map_or(1, |n| n.trim().parse().unwrap_or(1));
        }
        let count = std::str::from_utf8(&self.threads).ok();
        let count = count
            .and_then(|t| t.trim().parse::<usize>().ok())
            .unwrap_or(1);
        count.max(if self.o.parallel { 2 } else { 1 })
    }

    /// After a command beside which nothing runs the files themselves are asked, so the script waits for it.
    pub fn alone(&mut self, id: Id) -> Result<(), Stop> {
        if self.engine.is_alone(id) {
            self.settle()
        } else {
            Ok(())
        }
    }

    /// Waits for the command that writes a file, before the script reads it.
    pub fn ready(&mut self, name: &[u8]) -> Result<(), Stop> {
        let name = files::plain(&self.here(name));
        match self.engine.pending(&name).map(|(_, id)| id) {
            Some(id) => self.await_end(id).map(|_| ()),
            None => Ok(()),
        }
    }

    /// Hands a command over: it runs when what it needs is there.
    pub fn hand_over(&mut self, line: &Line, how: How, head: Vec<u8>, chained: Option<Id>) -> Id {
        let id = self.engine.commands.len();
        let access = files::of(self, line);
        let mut before = self.engine.order(id, &access);
        before.extend(chained);
        before.sort_unstable();
        before.dedup();
        before.retain(|&b| b != id && self.engine.unended(b));
        for &b in &before {
            self.engine.commands[b].after.push(id);
        }
        let last = self.last.clone();
        self.engine.commands.push(Command {
            line: line.clone(),
            how,
            folder: self.folder.clone(),
            env: self.env.clone(),
            away: std::mem::take(&mut self.engine.first_away),
            last,
            head,
            before: before.len(),
            after: Vec::new(),
            chained,
            group: self.engine.group,
            access,
            state: State::Waiting,
            threads: 0,
            said: Vec::new(),
            clock: None,
            ended: None,
            times: Vec::new(),
            begun: 0.0,
            over: 0.0,
            began: None,
        });
        self.engine.pieces.push_back(Piece::Command(id));
        id
    }

    /// What the script does when all before it is done and told.
    pub fn later(&mut self, what: impl FnOnce(&mut Stage) + 'static) {
        if !self.engine.open() || self.engine.telling {
            what(self);
        } else if self.engine.stopped.is_none() {
            self.engine.pieces.push_back(Piece::Later(Box::new(what)));
        }
    }

    /// Text that waits for its turn: whether it does.
    pub fn text_later(&mut self, to: To, text: &[u8]) -> bool {
        if !self.engine.open() || self.engine.telling {
            return false;
        }
        if self.engine.stopped.is_some() {
            return true;
        }
        match self.engine.pieces.back_mut() {
            Some(Piece::Text(place, before)) if *place == to => before.extend_from_slice(text),
            _ => self.engine.pieces.push_back(Piece::Text(to, text.to_vec())),
        }
        true
    }

    /// Commands from here to [`Stage::group_over`] run to their ends whatever becomes of the others beside them.
    pub fn group(&mut self) {
        self.engine.groups.push(false);
        self.engine.group = Some(self.engine.groups.len() - 1);
    }

    pub fn group_over(&mut self) {
        let last = self.engine.commands.len();
        self.engine.group = None;
        let (line, folder) = (self.last.clone(), self.folder.clone());
        let group = self.engine.groups.len() - 1;
        self.engine.pieces.push_back(Piece::Group(last));
        self.later_failed(group, line, folder);
    }

    fn later_failed(&mut self, group: usize, line: Vec<u8>, folder: Vec<u8>) {
        self.engine
            .pieces
            .push_back(Piece::Later(Box::new(move |s| {
                if s.engine.groups[group] {
                    s.over(line, folder);
                }
            })));
    }

    /// The run ends here in the script's order.
    fn over(&mut self, last: Vec<u8>, folder: Vec<u8>) {
        if self.engine.stopped.is_some() {
            return;
        }
        self.engine.pieces.clear();
        self.engine.until = Some(0);
        for c in &mut self.engine.commands {
            if c.state == State::Waiting {
                c.state = State::Left;
            }
        }
        while self.engine.running > 0 {
            self.hear();
        }
        (self.last, self.folder) = (last, folder);
        let telling = std::mem::replace(&mut self.engine.telling, true);
        crate::records::error_exit(self);
        self.engine.telling = telling;
        self.engine.stopped = Some(Stop::Exit(1));
        self.engine.pieces.clear();
    }

    /// Whether the run goes on.
    pub fn goes_on(&self) -> Result<(), Stop> {
        match &self.engine.stopped {
            Some(_) => Err(Stop::Exit(1)),
            None => Ok(()),
        }
    }

    /// Waits until all that the script handed over is done and told.
    pub fn settle(&mut self) -> Result<(), Stop> {
        if !self.engine.open() || self.engine.telling {
            return Ok(());
        }
        loop {
            self.tell_all();
            self.goes_on()?;
            if self.engine.pieces.is_empty() {
                self.p.flush();
                return Ok(());
            }
            self.start_ready();
            self.hear();
        }
    }

    /// Waits for a command: how it ended and, where they are kept, its texts.
    pub fn await_end(&mut self, id: Id) -> Result<(std::io::Result<Ended>, Said), Stop> {
        loop {
            self.tell_all();
            self.goes_on()?;
            match self.engine.commands[id].state {
                State::Done => break,
                State::Left => return Err(Stop::Exit(1)),
                State::Waiting | State::Runs => {}
            }
            self.start_ready();
            self.hear();
        }
        let c = &mut self.engine.commands[id];
        let ended = match &c.ended {
            Some(Ok(ended)) => Ok(ended.clone()),
            Some(Err(e)) => Err(std::io::Error::new(e.kind(), e.to_string())),
            None => Ok(Ended::default()),
        };
        let said = if c.how.told.is_none() {
            std::mem::take(&mut c.said)
        } else {
            Vec::new()
        };
        Ok((ended, said))
    }

    /// Takes a file away that the next command makes anew: whether there was one. The commands before it that use it have ended when that one begins.
    pub fn anew(&mut self, name: &str) -> bool {
        let (there, name) = (self.there(name), self.here(name.as_bytes()));
        if self.engine.open() {
            self.engine.first_away.push(name);
            there
        } else {
            std::fs::remove_file(larmorx_fs_core::files::path_of(&name)).is_ok()
        }
    }

    /// Begins what can run now, the longest way to the end first.
    fn start_ready(&mut self) {
        let e = &self.engine;
        let until = e.until.unwrap_or(usize::MAX);
        let ready: Vec<Id> = (0..e.commands.len())
            .filter(|&k| k <= until && e.commands[k].state == State::Waiting)
            .filter(|&k| e.commands[k].before == 0)
            .collect();
        if ready.is_empty() {
            return;
        }
        let runs = e.commands.iter().filter(|c| c.state == State::Runs);
        let (mut used, mut held) =
            runs.fold((0, 0), |(t, m), c| (t + c.threads, m + c.access.memory));
        let ways = e.ways();
        let mut ready = ready;
        ready.sort_by_key(|&k| (Reverse((ways[k] * 1000.0) as u64), k));
        // (each gets threads in the measure of its work, one at least)
        let mut work: f32 = ready.iter().map(|&k| e.commands[k].access.seconds).sum();
        for id in ready {
            let e = &self.engine;
            let access = &e.commands[id].access;
            let free = e.threads.saturating_sub(used);
            if free == 0 || access.whole && used > 0 {
                break;
            }
            let fits = held == 0 || held + access.memory <= MEMORY;
            let seconds = access.seconds;
            let share = (free as f32 * seconds / work.max(1e-6)).round() as usize;
            work -= seconds;
            if !fits {
                continue;
            }
            let share = if access.whole {
                free
            } else {
                share.clamp(1, access.most.clamp(1, free))
            };
            used += share;
            held += access.memory;
            self.start(id, share);
        }
    }

    fn start(&mut self, id: Id, threads: usize) {
        let now = self.engine.now();
        let line = self.engine.commands[id].line.clone();
        let clock = self.engine.commands[id]
            .how
            .clock
            .then(|| Clocked::start(self.p, &line))
            .flatten();
        let all = threads >= self.engine.threads;
        let c = &mut self.engine.commands[id];
        (c.state, c.threads, c.clock, c.begun) = (State::Runs, threads, clock, now);
        let away = std::mem::take(&mut c.away);
        c.began = SystemTime::now().checked_sub(Duration::from_millis(20));
        let job = Job {
            id,
            line,
            folder: c.folder.clone(),
            env: c.env.clone(),
            mode: self.p.mode(),
            threads: (!all).then_some(threads),
        };
        for old in away {
            let _ = std::fs::remove_file(larmorx_fs_core::files::path_of(&old));
        }
        self.engine.running += 1;
        if let Some(jobs) = &self.engine.jobs {
            // (the runners stay until the engine is closed)
            let _ = jobs.send(job);
        }
    }

    /// Waits for the next thing that a command says or for its end.
    fn hear(&mut self) {
        if self.engine.running == 0 {
            return;
        }
        let event = self.engine.events.as_ref().and_then(|e| e.recv().ok());
        match event {
            Some(Event::Said(id, from, text)) => self.engine.commands[id].said.push((from, text)),
            Some(Event::Ended(id, ended)) => self.ended_now(id, ended),
            None => self.engine.running = 0,
        }
    }

    fn ended_now(&mut self, id: Id, ended: std::io::Result<Ended>) {
        self.engine.running -= 1;
        let now = self.engine.now();
        let failed = !matches!(&ended, Ok(e) if e.status == 0);
        let clock = self.engine.commands[id].clock.take();
        let times = match (&ended, clock) {
            (Ok(e), Some(clock)) => clock.stop(self.p, e),
            _ => Vec::new(),
        };
        let c = &mut self.engine.commands[id];
        (c.state, c.over, c.times) = (State::Done, now, times);
        c.ended = Some(ended);
        let began = c.began;
        let (after, group, asked) = (std::mem::take(&mut c.after), c.group, c.how.asked);
        if failed && !asked {
            // (nothing that stands after it is begun; those of its group are)
            let until = match group {
                None => id,
                Some(g) => {
                    self.engine.groups[g] = true;
                    let last = self.engine.pieces.iter().find_map(|p| match p {
                        Piece::Group(n) if *n > id => Some(*n - 1),
                        _ => None,
                    });
                    last.unwrap_or(id)
                }
            };
            self.engine.until = Some(self.engine.until.map_or(until, |u| u.min(until)));
        }
        if let Some(began) = began {
            // (what it was expected to write and did not is as old as it was)
            let made = |name: &[u8]| crate::system::age(name).is_some_and(|age| age >= began);
            for name in &self.engine.commands[id].access.writes {
                if let Some(known) = self.engine.files.get_mut(name)
                    && known.writer == Some(id)
                    && !known.gone
                    && !made(name)
                {
                    known.writer = None;
                }
            }
        }
        let mut free = vec![(id, after)];
        while let Some((id, after)) = free.pop() {
            for a in after {
                let left = failed && !asked && self.engine.commands[a].chained == Some(id)
                    || self.engine.commands[a].chained == Some(id)
                        && self.engine.commands[id].state == State::Left;
                let c = &mut self.engine.commands[a];
                c.before -= 1;
                if left && c.state == State::Waiting {
                    c.state = State::Left;
                    let next = std::mem::take(&mut c.after);
                    free.push((a, next));
                }
            }
        }
    }

    /// Tells what stands first in the script's order as far as it is done.
    fn tell_all(&mut self) {
        if self.engine.telling || self.engine.stopped.is_some() {
            return;
        }
        self.engine.telling = true;
        while let Some(piece) = self.engine.pieces.pop_front() {
            match piece {
                Piece::Text(to, text) => self.put(to, &text),
                Piece::Later(what) => what(self),
                Piece::Group(_) => {}
                Piece::Command(id) => {
                    if !self.tell_command(id) {
                        self.engine.pieces.push_front(Piece::Command(id));
                        break;
                    }
                }
            }
            if self.engine.stopped.is_some() {
                break;
            }
        }
        self.engine.telling = false;
        self.p.flush();
    }

    /// Tells what a command said so far; whether it has ended.
    fn tell_command(&mut self, id: Id) -> bool {
        let c = &mut self.engine.commands[id];
        if c.state == State::Left {
            return true;
        }
        if c.state == State::Waiting {
            return false;
        }
        let head = std::mem::take(&mut c.head);
        let Some((out, err)) = c.how.told else {
            return c.state == State::Done;
        };
        let (said, done) = (std::mem::take(&mut c.said), c.state == State::Done);
        if !head.is_empty() {
            self.put(out, &head);
        }
        for (from, text) in said {
            match from {
                Stream::Out => self.put(out, &text),
                Stream::Err => self.put(if err == To::OUT { To::ERR } else { err }, &text),
            }
        }
        if !done {
            return false;
        }
        let c = &mut self.engine.commands[id];
        let times = std::mem::take(&mut c.times);
        let (asked, group) = (c.how.asked, c.group);
        let (last, folder, name) = (c.last.clone(), c.folder.clone(), c.line[0].clone());
        let (status, notices) = match &c.ended {
            Some(Ok(e)) => (e.status, e.notices.clone()),
            Some(Err(e)) => {
                let text = text![name, b": ", e.to_string(), b"."];
                self.say(To::BOTH, text);
                (1, Vec::new())
            }
            None => (0, Vec::new()),
        };
        self.notices(&notices);
        self.put(To::BOTH, &times);
        if status != 0 && !asked && group.is_none() {
            self.over(last, folder);
        }
        true
    }

    /// `LARMORX_RECON_ALL_PLAN=<file>`: every command with what it read and wrote and when it ran, for the tools that check and draw the plan.
    fn plan_written(&mut self) {
        let Some(name) = self.p.env.non_empty("LARMORX_RECON_ALL_PLAN") else {
            return;
        };
        let name = name.to_vec();
        let mut table = Vec::new();
        for c in self
            .engine
            .commands
            .iter()
            .filter(|c| c.state == State::Done)
        {
            let alone = if c.access.alone { "alone" } else { "" };
            table.extend(text![
                c.line.join(&b' '),
                b"\t",
                alone,
                b"\t",
                c.access.reads.join(&b' '),
                b"\t",
                c.access.writes.join(&b' '),
                format!("\t{:.3}\t{:.3}\t{}\n", c.begun, c.over, c.threads)
            ]);
        }
        let _ = std::fs::write(larmorx_fs_core::files::path_of(&name), table);
    }
}
