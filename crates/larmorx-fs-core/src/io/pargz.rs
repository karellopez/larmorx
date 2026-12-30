// SPDX-License-Identifier: Apache-2.0
//! A volume's voxels read from their file on several threads: from a gzip file of one stream, as every
//! program writes it ([`gzip_volume`]), and from a plain file ([`plain_volume`]); or shown to a visitor instead of kept ([`gzip_visit`],
//! [`plain_visit`]).
//!
//! A deflate stream has no index, and every block may copy from the 32 KiB before it. The compressed
//! bytes are parted in chunks; a worker looks for the first block of its chunk (one with codes of its own
//! that are whole, not the last one), decodes it with the 32 KiB before it unknown ([`super::blocks`])
//! and stops at the first such block at or after the next chunk's beginning. The chunks are then taken
//! in order: one whose beginning is where the one before it ended is right; one that began elsewhere is
//! decoded again from the right place, its history known. What was unknown is filled in, summed (CRC-32)
//! and turned into voxels on the threads again, each piece straight into its place in the volume.
//!
//! So a wrong guess costs time and never a byte, and the answer is the same for every number of threads: it is
//! given only for a stream that ends at the file's trailer with the length and the CRC-32 written there.
//! For anything else (a damaged file, a second stream, bytes after the end) there is none, and the caller reads
//! the file on one thread by zlib's rules.

use std::collections::BTreeMap;
use std::fs::File;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};

use flate2::Crc;

use super::blocks::{Decoder, MARGIN, PADDING, Step, WINDOW};
use super::inflate::{HEADER, header_length};
use crate::files::Here;

/// The voxels worth more than one thread.
const LEAST: usize = 1 << 20;
/// The data a chunk of the file holds, about: the fewest and the most. What is decoded of one is held until its
/// place is known, as two bytes each while the bytes before the chunk are not.
const DATA: (usize, usize) = (128 << 10, 384 << 10);
/// The memory for all of them beside the volume: a tenth of the volume and this.
const BESIDE: usize = 7 << 19;
/// The compressed bytes of a chunk, the fewest and the most.
const CHUNK: (u64, u64) = (16 << 10, 1 << 20);
/// The input read past a chunk's end, for its last block, and each time that was too little.
const MORE: usize = 64 << 10;
/// The data after the voxels (a volume's tags) kept at most.
const AFTER: u64 = 1 << 20;
/// The bytes filled in, summed and turned at a time.
const PIECE: usize = 64 << 10;

/// The voxels' numbers in the file turned into the volume's: `run` takes any count of them, `from` bytes each (at
/// most 16) in the file and `to` in the volume; it may change the bytes it reads.
pub(crate) struct Convert<'a> {
    pub(crate) from: usize,
    pub(crate) to: usize,
    pub(crate) run: &'a (dyn Fn(&mut [u8], &mut [u8]) + Sync),
}

/// Who looks at a file's numbers without keeping them: a piece's place among the bytes asked for, and its bytes, whole numbers. The pieces
/// come in any order and from any thread.
pub type Visitor<'a> = dyn Fn(u64, &[u8]) + Sync + 'a;

/// What becomes of the data between the two ends of what is wanted.
#[derive(Clone, Copy)]
enum Sink<'a> {
    Volume(&'a Convert<'a>),
    /// The bytes of a number, and the visitor.
    Visit(usize, &'a Visitor<'a>),
}

impl Sink<'_> {
    /// The bytes of a number in the file and in the volume.
    fn sizes(&self) -> [usize; 2] {
        match self {
            Sink::Volume(c) => [c.from, c.to],
            Sink::Visit(size, _) => [*size, 0],
        }
    }

    /// Whole numbers, the first at the byte `at` of what is wanted.
    fn take(&self, at: u64, b: &mut [u8], to: &mut [u8]) {
        match self {
            Sink::Volume(c) => (c.run)(b, to),
            Sink::Visit(_, each) => each(at, b),
        }
    }
}

/// A file's bytes from the place `at` on: how many of `b` they fill (fewer at its end), or `None` for a failure.
fn read_at(file: &File, b: &mut [u8], at: u64) -> Option<usize> {
    let mut got = 0;
    while got < b.len() {
        #[cfg(unix)]
        let r = std::os::unix::fs::FileExt::read_at(file, &mut b[got..], at + got as u64);
        #[cfg(windows)]
        let r = std::os::windows::fs::FileExt::seek_read(file, &mut b[got..], at + got as u64);
        match r {
            Ok(0) => break,
            Ok(n) => got += n,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            Err(_) => return None,
        }
    }
    Some(got)
}

/// `work` on `threads` threads, this one among them.
pub(super) fn on_threads(threads: usize, work: &(dyn Fn() + Sync)) {
    let threads = larmorx_core::parallel::allowed(threads);
    let here = Here::now();
    std::thread::scope(|s| {
        for _ in 1..threads {
            // fewer threads do the same work
            let _ = std::thread::Builder::new().spawn_scoped(s, || here.enter(work));
        }
        work();
    });
}

/// What is done when a worker panics: the ones that wait for it are told.
pub(super) struct OnPanic<F: Fn()>(pub(super) F);

impl<F: Fn()> Drop for OnPanic<F> {
    fn drop(&mut self) {
        if std::thread::panicking() {
            (self.0)();
        }
    }
}

/// The voxels of a plain file from its place `from` on into `to`; `false` when they are not all there.
pub(super) fn plain_volume(
    file: &File,
    from: u64,
    to: &mut [u8],
    convert: &Convert<'_>,
    threads: usize,
) -> bool {
    if threads < 2 || to.len() < LEAST {
        return false;
    }
    // whole numbers of voxels, about a megabyte of them
    let step = LEAST / (convert.to * 2) * convert.to;
    let pieces = Mutex::new(to.chunks_mut(step).enumerate());
    let failed = AtomicBool::new(false);
    on_threads(threads, &|| {
        let count = PIECE / (convert.from * 2) * convert.from;
        let mut b = vec![0u8; count];
        while !failed.load(Ordering::Relaxed) {
            let Some((k, piece)) = pieces.lock().expect("no panic").next() else {
                return;
            };
            let mut at = from + (k * (step / convert.to) * convert.from) as u64;
            for voxels in piece.chunks_mut(count / convert.from * convert.to) {
                let n = voxels.len() / convert.to * convert.from;
                if read_at(file, &mut b[..n], at) != Some(n) {
                    failed.store(true, Ordering::Relaxed);
                    return;
                }
                (convert.run)(&mut b[..n], voxels);
                at += n as u64;
            }
        }
    });
    !failed.into_inner()
}

/// The `n` bytes of a plain file from its place `from` on shown to a visitor, `size` bytes a number; `false` when they are not all there.
pub(super) fn plain_visit(
    file: &File,
    from: u64,
    n: u64,
    size: usize,
    each: &Visitor<'_>,
    threads: usize,
) -> bool {
    // whole numbers, about a megabyte of them
    let step = (LEAST / size * size) as u64;
    let next = std::sync::atomic::AtomicU64::new(0);
    let failed = AtomicBool::new(false);
    on_threads(threads, &|| {
        let mut b = vec![0u8; step.min(n) as usize];
        while !failed.load(Ordering::Relaxed) {
            let at = next.fetch_add(step, Ordering::Relaxed);
            if at >= n {
                return;
            }
            let b = &mut b[..step.min(n - at) as usize];
            if read_at(file, b, from + at) != Some(b.len()) {
                failed.store(true, Ordering::Relaxed);
                return;
            }
            each(at, b);
        }
    });
    !failed.into_inner()
}

/// How the file is parted, and where its voxels are.
struct Plan {
    /// The deflate data's place in the file and their length.
    begin: u64,
    data: u64,
    /// A chunk's length and the count of them (the last one takes the rest).
    chunk: u64,
    count: usize,
    /// The stream's data: those before the voxels, the voxels' and all of them.
    skip: u64,
    raw: u64,
    whole: u64,
    /// The data of a chunk held at a time: one that holds more waits for its turn and goes on in parts.
    full: usize,
    /// The chunks held before their turn at most.
    ahead: usize,
    /// The bytes of a voxel's number in the file and in the volume.
    sizes: [u64; 2],
}

/// The compressed bytes around a decoder's place.
struct Input {
    decoder: Decoder,
    /// The bytes, then [`PADDING`] zeros once the file has no more.
    bytes: Vec<u8>,
    /// Their place in the deflate data.
    base: u64,
    ended: bool,
}

/// What was decoded of a chunk: numbers with the bytes before the chunk unknown, then plain bytes, each after
/// the [`WINDOW`] before it.
struct Data {
    marked: Vec<u16>,
    plain: Vec<u8>,
    /// The values made of each, their windows not counted.
    marks: usize,
    bytes: usize,
}

/// Why a chunk's decoding stopped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum How {
    /// At a block another chunk may begin with.
    Block,
    /// At the stream's end.
    End,
    /// Its data are as many as are held at a time.
    Full,
    Failed,
}

struct Chunk {
    input: Input,
    data: Data,
    /// The bits of the deflate data it began and stopped at.
    start: u64,
    end: u64,
    how: How,
    /// The 32 KiB before it were known.
    known: bool,
}

/// A chunk's data on their way into the volume.
struct Place<'a> {
    data: Data,
    window: Arc<Vec<u8>>,
    /// The bytes before the voxels, those of the voxels, and the ones of a number begun before.
    skip: u64,
    left: u64,
    begun: usize,
    /// The place of the first of them, or of the number begun before, among all the voxels' bytes.
    first: u64,
    to: &'a mut [u8],
    order: usize,
}

/// The stream's place, a bit, and the 32 KiB before it (from `oldest` on when they are fewer).
struct Known {
    at: u64,
    window: Arc<Vec<u8>>,
    oldest: usize,
}

enum Job<'a> {
    /// A chunk from its beginning, which is known or looked for.
    Decode(usize, Option<Known>),
    /// The rest of a chunk that holds more than is held at a time.
    Rest(usize, Input, Known),
    Place(Place<'a>),
}

/// What the workers share.
struct State<'a> {
    /// The next chunk to be decoded, and the one whose turn it is.
    next: usize,
    turn: usize,
    /// The turn's chunk is decoded again; or its rest is.
    again: bool,
    rest: Option<Input>,
    waiting: BTreeMap<usize, Chunk>,
    /// Where the stream is: its next bit, the data so far and the last 32 KiB of them.
    at: u64,
    length: u64,
    window: Arc<Vec<u8>>,
    /// The volume's part not given out yet, and the data after the voxels.
    to: &'a mut [u8],
    after: Vec<u8>,
    places: Vec<Place<'a>>,
    sums: Vec<Option<Crc>>,
    /// The chunks' data in use, and what is left of the others.
    live: usize,
    spare: Vec<Data>,
    inputs: Vec<Input>,
    ended: bool,
    failed: bool,
}

struct Shared<'a, 'b> {
    file: &'b File,
    plan: Plan,
    sink: Sink<'b>,
    state: Mutex<State<'a>>,
    news: Condvar,
    /// Nothing more is wanted.
    over: AtomicBool,
}

/// What each number of a chunk stands for: a byte, or one of the window before it.
struct Key(Box<[u8; 1 << 16]>);

impl Key {
    fn of(window: &[u8]) -> Key {
        let mut k: Box<[u8; 1 << 16]> = vec![0; 1 << 16].try_into().expect("the size");
        for (v, k) in k[..256].iter_mut().enumerate() {
            *k = v as u8;
        }
        k[256..256 + WINDOW].copy_from_slice(&window[..WINDOW]);
        Key(k)
    }

    fn read(&self, from: &[u16], to: &mut [u8]) {
        for (from, to) in from.chunks(64).zip(to.chunks_mut(64)) {
            if from.iter().fold(0, |all, &v| all | v) < 256 {
                for (t, &v) in to.iter_mut().zip(from) {
                    *t = v as u8;
                }
            } else {
                for (t, &v) in to.iter_mut().zip(from) {
                    *t = self.0[usize::from(v)];
                }
            }
        }
    }
}

impl Input {
    fn new() -> Input {
        Input {
            decoder: Decoder::new(),
            bytes: Vec::new(),
            base: 0,
            ended: false,
        }
    }

    /// The decoder's place in the deflate data, a bit.
    fn at(&self) -> u64 {
        8 * self.base + self.decoder.at() as u64
    }

    /// The input from the byte `base` on, `n` bytes of it or more.
    fn begin(&mut self, file: &File, plan: &Plan, base: u64, n: usize) -> bool {
        self.bytes.clear();
        (self.base, self.ended) = (base, false);
        self.decoder.begin(0);
        self.more(file, plan, n)
    }

    /// `n` more bytes; `false` when there are none.
    fn more(&mut self, file: &File, plan: &Plan, n: usize) -> bool {
        if self.ended {
            return false;
        }
        let used = self.decoder.at() / 8;
        if used >= 2 * MORE {
            self.bytes.drain(..used);
            self.base += used as u64;
            self.decoder.drop_input(used);
        }
        let have = self.bytes.len();
        // the trailer's bytes too: a stream cut short does not end before them
        let left = plan.data + 8 - (self.base + have as u64);
        let n = left.min(n as u64) as usize;
        self.bytes.reserve_exact(n + PADDING);
        self.bytes.resize(have + n, 0);
        let at = plan.begin + self.base + have as u64;
        if read_at(file, &mut self.bytes[have..], at) != Some(n) {
            return false;
        }
        if n as u64 == left {
            self.ended = true;
            self.bytes.resize(have + n + PADDING, 0);
        }
        true
    }

    /// Decodes until the first block at or after the bit `stop` that a chunk may begin with, the stream's end
    /// or as many data as are held.
    fn decode(
        &mut self,
        shared: &Shared<'_, '_>,
        data: &mut Data,
        stop: u64,
        before: Option<&Known>,
    ) -> How {
        let (file, plan) = (shared.file, &shared.plan);
        let mut known = before.is_some();
        if let Some(b) = before {
            data.plain[..WINDOW].copy_from_slice(&b.window);
        }
        let oldest = before.map_or(0, |b| b.oldest);
        let (mut marks, mut bytes) = (WINDOW, WINDOW);
        let how = loop {
            if shared.over.load(Ordering::Relaxed) {
                break How::Failed;
            }
            let step = if known {
                // a byte for each one, two for each number
                let room = plan
                    .full
                    .min(2 * plan.full - 2 * (marks - WINDOW).min(plan.full));
                let out = &mut data.plain[..WINDOW + room + MARGIN];
                self.decoder.run(&self.bytes, out, &mut bytes, oldest)
            } else {
                self.decoder
                    .run(&self.bytes, &mut data.marked, &mut marks, 0)
            };
            match step {
                Step::Room => break How::Full,
                Step::Bad => break How::Failed,
                Step::End => break How::End,
                Step::Input => {
                    if !self.more(file, plan, MORE) {
                        break How::Failed;
                    }
                }
                Step::Block => {
                    if self.at() >= stop {
                        while self.decoder.at() / 8 + PADDING > self.bytes.len() {
                            if !self.more(file, plan, MORE) {
                                break;
                            }
                        }
                        let at = self.decoder.at();
                        if self.decoder.begins(&self.bytes, at) {
                            break How::Block;
                        }
                    }
                    if !known {
                        let last = &data.marked[marks - WINDOW..marks];
                        if last
                            .chunks(512)
                            .all(|c| c.iter().fold(0, |a, &v| a | v) < 256)
                        {
                            known = true;
                            for (o, &v) in data.plain[..WINDOW].iter_mut().zip(last) {
                                *o = v as u8;
                            }
                        }
                    }
                }
            }
        };
        (data.marks, data.bytes) = (marks - WINDOW, bytes - WINDOW);
        how
    }
}

impl Data {
    /// Room for `full` numbers and for as many bytes.
    fn new(full: usize) -> Data {
        let mut marked = vec![0; WINDOW + full + MARGIN];
        for (k, v) in marked[..WINDOW].iter_mut().enumerate() {
            *v = 256 + k as u16;
        }
        Data {
            marked,
            plain: vec![0; WINDOW + full + MARGIN],
            marks: 0,
            bytes: 0,
        }
    }

    fn clear(&mut self) {
        (self.marks, self.bytes) = (0, 0);
    }

    fn len(&self) -> usize {
        self.marks + self.bytes
    }

    /// The last [`WINDOW`] bytes of the stream after these data, `before` the ones before them.
    fn window(&self, before: &[u8]) -> Vec<u8> {
        if self.bytes > 0 {
            // they stand after a window of their own
            return self.plain[self.bytes..self.bytes + WINDOW].to_vec();
        }
        let mut w = vec![0; WINDOW];
        Key::of(before).read(&self.marked[self.marks..self.marks + WINDOW], &mut w);
        w
    }

    /// The last `n` bytes of these data.
    fn last(&self, n: usize, window: &[u8]) -> Vec<u8> {
        let plain = n.min(self.bytes);
        let marks = n - plain;
        let mut b = vec![0; marks];
        let end = WINDOW + self.marks;
        if marks > 0 {
            Key::of(window).read(&self.marked[end - marks..end], &mut b);
        }
        let end = WINDOW + self.bytes;
        b.extend_from_slice(&self.plain[end - plain..end]);
        b
    }
}

/// The stream's data on their way through the converter.
struct Feed<'a, 'b> {
    skip: u64,
    left: u64,
    /// A number cut by the end of what came before.
    part: [u8; 16],
    parts: usize,
    /// The place of the next whole number.
    at: u64,
    to: &'a mut [u8],
    sink: Sink<'b>,
}

impl Feed<'_, '_> {
    fn feed(&mut self, b: &mut [u8]) {
        let skipped = self.skip.min(b.len() as u64);
        self.skip -= skipped;
        let b = &mut b[skipped as usize..];
        let n = self.left.min(b.len() as u64);
        self.left -= n;
        let mut b = &mut b[..n as usize];
        let [from, to] = self.sink.sizes();
        if self.parts > 0 {
            let n = (from - self.parts).min(b.len());
            let (now, rest) = b.split_at_mut(n);
            self.part[self.parts..self.parts + n].copy_from_slice(now);
            self.parts += n;
            b = rest;
            if self.parts < from {
                return;
            }
            let (now, rest) = std::mem::take(&mut self.to).split_at_mut(to);
            self.sink.take(self.at, &mut self.part[..from], now);
            self.at += from as u64;
            (self.to, self.parts) = (rest, 0);
        }
        let count = b.len() / from;
        let (whole, part) = b.split_at_mut(count * from);
        let (now, rest) = std::mem::take(&mut self.to).split_at_mut(count * to);
        if count > 0 {
            self.sink.take(self.at, whole, now);
        }
        self.at += whole.len() as u64;
        self.to = rest;
        self.part[..part.len()].copy_from_slice(part);
        self.parts = part.len();
    }
}

impl Place<'_> {
    /// The data into the volume; their CRC-32.
    fn run(&mut self, sink: Sink<'_>) -> Crc {
        let mut sum = Crc::new();
        let mut feed = Feed {
            skip: self.skip,
            left: self.left,
            part: [0; 16],
            parts: self.begun,
            at: self.first,
            to: std::mem::take(&mut self.to),
            sink,
        };
        feed.part[..self.begun].copy_from_slice(&self.window[WINDOW - self.begun..]);
        let data = &mut self.data;
        if data.marks > 0 {
            let key = Key::of(&self.window);
            let mut b = vec![0; PIECE.min(data.marks)];
            for marks in data.marked[WINDOW..WINDOW + data.marks].chunks(PIECE) {
                let b = &mut b[..marks.len()];
                key.read(marks, b);
                sum.update(b);
                feed.feed(b);
            }
        }
        for b in data.plain[WINDOW..WINDOW + data.bytes].chunks_mut(PIECE) {
            sum.update(b);
            feed.feed(b);
        }
        sum
    }
}

impl<'a> State<'a> {
    fn known(&self) -> Known {
        Known {
            at: self.at,
            window: Arc::clone(&self.window),
            oldest: WINDOW - self.length.min(WINDOW as u64) as usize,
        }
    }

    /// The next thing to do, if there is one now: what the others wait for first. [`Plan::ahead`] chunks may be
    /// held before their turn; the turn's own finds room beside them once a place is taken.
    fn job(&mut self, plan: &Plan) -> Option<Job<'a>> {
        if self.live < plan.ahead + 2
            && let Some(input) = self.rest.take()
        {
            self.live += 1;
            return Some(Job::Rest(self.turn, input, self.known()));
        }
        if self.again {
            self.again = false;
            self.live += 1;
            return Some(Job::Decode(self.turn, Some(self.known())));
        }
        if let Some(p) = self.places.pop() {
            return Some(Job::Place(p));
        }
        let k = self.next;
        let room = plan.ahead + if k == self.turn { 2 } else { 0 };
        if self.ended || k >= plan.count || self.live >= room {
            return None;
        }
        self.next += 1;
        self.live += 1;
        Some(Job::Decode(k, (k == self.turn).then(|| self.known())))
    }

    fn give_back(&mut self, chunk: Chunk) {
        self.inputs.push(chunk.input);
        self.spare.push(chunk.data);
        self.live -= 1;
    }

    /// The chunks whose turn it is taken; `false` when the file is not what it seems.
    fn advance(&mut self, plan: &Plan) -> bool {
        while let Some(chunk) = self.waiting.remove(&self.turn) {
            let sure = chunk.known || (chunk.start == self.at && self.length >= WINDOW as u64);
            if !sure || chunk.how == How::Failed {
                if chunk.known {
                    return false;
                }
                self.give_back(chunk);
                self.again = true;
                #[cfg(test)]
                tests::AGAIN.fetch_add(1, Ordering::Relaxed);
                return true;
            }
            let (from, to) = (self.length, self.length + chunk.data.len() as u64);
            if to > plan.whole {
                return false;
            }
            self.place(plan, chunk.data, from, to);
            self.at = chunk.end;
            match chunk.how {
                How::Full => {
                    self.rest = Some(chunk.input);
                    #[cfg(test)]
                    tests::RESTS.fetch_add(1, Ordering::Relaxed);
                    return true;
                }
                How::End => {
                    self.ended = true;
                    return self.length == plan.whole && self.at.div_ceil(8) == plan.data;
                }
                _ => {
                    self.inputs.push(chunk.input);
                    // the chunk the stream is in now: the blocks of those between had no beginning in them
                    let k = (self.at / 8 / plan.chunk).min(plan.count as u64 - 1) as usize;
                    self.turn = k.max(self.turn + 1);
                    self.next = self.next.max(self.turn);
                    let later = self.waiting.split_off(&self.turn);
                    for (_, c) in std::mem::replace(&mut self.waiting, later) {
                        self.give_back(c);
                    }
                }
            }
        }
        true
    }

    /// The stream's data `from..to` ready for their place; the window after them.
    fn place(&mut self, plan: &Plan, data: Data, from: u64, to: u64) {
        let window = Arc::new(data.window(&self.window));
        let before = std::mem::replace(&mut self.window, window);
        let past = to.saturating_sub(from.max(plan.skip + plan.raw)) as usize;
        if past > 0 {
            self.after.extend_from_slice(&data.last(past, &before));
        }
        // the voxels' numbers that end in these data
        let voxels = |at: u64| at.clamp(plan.skip, plan.skip + plan.raw) - plan.skip;
        let (a, b) = (voxels(from), voxels(to));
        let [size, sized] = plan.sizes;
        let n = (b / size - a / size) * sized;
        let (now, rest) = std::mem::take(&mut self.to).split_at_mut(n as usize);
        self.to = rest;
        self.places.push(Place {
            data,
            window: before,
            skip: plan.skip.saturating_sub(from),
            left: b - a,
            begun: (a % size) as usize,
            first: a / size * size,
            to: now,
            order: self.sums.len(),
        });
        self.sums.push(None);
        self.length = to;
    }
}

impl<'a> Shared<'a, '_> {
    fn lock(&self) -> MutexGuard<'_, State<'a>> {
        self.state.lock().expect("no worker panicked")
    }

    /// One worker.
    fn work(&self) {
        let _told = OnPanic(|| {
            if let Ok(mut state) = self.state.lock() {
                state.failed = true;
            }
            self.news.notify_all();
        });
        let mut state = self.lock();
        loop {
            if state.failed || (state.ended && state.places.is_empty()) {
                return;
            }
            let Some(job) = state.job(&self.plan) else {
                state = self.news.wait(state).expect("no worker panicked");
                continue;
            };
            let (k, input, known) = match job {
                Job::Place(mut p) => {
                    drop(state);
                    let sum = p.run(self.sink);
                    state = self.lock();
                    state.sums[p.order] = Some(sum);
                    state.spare.push(p.data);
                    state.live -= 1;
                    self.news.notify_all();
                    continue;
                }
                Job::Decode(k, known) => (k, None, known),
                Job::Rest(k, input, known) => (k, Some(input), Some(known)),
            };
            let resumed = input.is_some();
            let input = input.or_else(|| state.inputs.pop());
            let data = state.spare.pop();
            drop(state);
            let chunk = self.chunk(
                k,
                input.unwrap_or_else(Input::new),
                data.unwrap_or_else(|| Data::new(self.plan.full)),
                known,
                resumed,
            );
            state = self.lock();
            if state.ended || k < state.turn {
                state.give_back(chunk);
            } else {
                state.waiting.insert(k, chunk);
                if !state.advance(&self.plan) {
                    state.failed = true;
                }
                if state.failed || state.ended {
                    self.over.store(true, Ordering::Relaxed);
                }
            }
            self.news.notify_all();
        }
    }

    /// The chunk `k` decoded: its beginning known or looked for, or its rest.
    fn chunk(
        &self,
        k: usize,
        mut input: Input,
        mut data: Data,
        known: Option<Known>,
        resumed: bool,
    ) -> Chunk {
        let plan = &self.plan;
        let end = if k + 1 < plan.count {
            (k as u64 + 1) * plan.chunk
        } else {
            plan.data
        };
        let mut ready = true;
        if !resumed {
            let base = known.as_ref().map_or(k as u64 * plan.chunk, |k| k.at / 8);
            let n = end.saturating_sub(base) as usize;
            ready = input.begin(self.file, plan, base, n + MORE);
            let first = match &known {
                Some(known) => Some((known.at % 8) as usize),
                None if ready => input.decoder.first(&input.bytes, 0, 8 * n),
                None => None,
            };
            input.decoder.begin(first.unwrap_or(0));
            ready &= first.is_some();
        }
        let start = input.at();
        let stop = if k + 1 < plan.count {
            8 * end
        } else {
            u64::MAX
        };
        let how = if ready {
            input.decode(self, &mut data, stop, known.as_ref())
        } else {
            data.clear();
            How::Failed
        };
        Chunk {
            end: input.at(),
            input,
            data,
            start,
            how,
            known: known.is_some(),
        }
    }
}

/// The voxels of a gzip file of one stream, the bytes `skip..` of its data, into `to` (empty: none, only passed
/// over); what follows them. `None`
/// (and anything in `to`) where one thread must read the file: see the module's text.
pub(super) fn gzip_volume(
    file: &File,
    skip: u64,
    to: &mut [u8],
    convert: &Convert<'_>,
    threads: usize,
) -> Option<Vec<u8>> {
    let raw = (to.len() / convert.to * convert.from) as u64;
    gzip_data(file, skip, raw, to, Sink::Volume(convert), threads)
}

/// The numbers of a gzip file of one stream, the bytes `skip..skip + n` of its data, `size` bytes each (at most 16), shown to a visitor as
/// they are decoded; what follows them. `None` where one thread must read the file: what the visitor saw is then worth nothing.
pub(super) fn gzip_visit(
    file: &File,
    skip: u64,
    n: u64,
    size: usize,
    each: &Visitor<'_>,
    threads: usize,
) -> Option<Vec<u8>> {
    gzip_data(file, skip, n, &mut [], Sink::Visit(size, each), threads)
}

fn gzip_data(
    file: &File,
    skip: u64,
    raw: u64,
    to: &mut [u8],
    sink: Sink<'_>,
    threads: usize,
) -> Option<Vec<u8>> {
    let end = skip.checked_add(raw)?;
    if threads < 2 || end < LEAST as u64 {
        return None;
    }
    let size = file.metadata().ok()?.len();
    let mut head = vec![0; HEADER];
    let n = read_at(file, &mut head, 0)?;
    let begin = header_length(&head[..n])? as u64;
    let data = size.checked_sub(begin + 8)?;
    let mut b = [0u8; 8];
    if read_at(file, &mut b, size - 8)? != 8 {
        return None;
    }
    let word = |i: usize| u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]);
    // the data's length modulo 2^32 is the file's last number
    let past = word(4).wrapping_sub(end as u32);
    if u64::from(past) > AFTER {
        return None;
    }
    let whole = end.checked_add(u64::from(past))?;
    if raw == 0 && whole / 16 > data {
        // long runs that nobody needs: one thread passes over them as soon
        return None;
    }
    // a chunk's numbers take twice its bytes and up to half as many again, and its input stands beside them
    let held = ((to.len() / 10 + BESIDE) / (threads + 1)).saturating_sub(2 * MORE) * 2 / 7;
    let held = held.clamp(DATA.0, DATA.1);
    let chunk = (held as u128 * u128::from(data) / u128::from(whole)) as u64;
    let chunk = chunk.clamp(CHUNK.0, CHUNK.1);
    let shared = Shared {
        file,
        plan: Plan {
            begin,
            data,
            chunk,
            count: ((data + chunk / 2) / chunk).max(1) as usize,
            skip,
            raw,
            whole,
            full: held * 3 / 2,
            // long runs are decoded quickly: most threads place what one has decoded
            ahead: 1 + if whole / 50 > data {
                threads / 2
            } else {
                threads
            },
            sizes: sink.sizes().map(|n| n as u64),
        },
        sink,
        state: Mutex::new(State {
            next: 0,
            turn: 0,
            again: false,
            rest: None,
            waiting: BTreeMap::new(),
            at: 0,
            length: 0,
            window: Arc::new(vec![0; WINDOW]),
            to,
            after: Vec::new(),
            places: Vec::new(),
            sums: Vec::new(),
            live: 0,
            spare: Vec::new(),
            inputs: Vec::new(),
            ended: false,
            failed: false,
        }),
        news: Condvar::new(),
        over: AtomicBool::new(false),
    };
    on_threads(threads, &|| shared.work());
    let state = shared.state.into_inner().expect("no worker panicked");
    if state.failed {
        return None;
    }
    let mut sum = Crc::new();
    for s in &state.sums {
        sum.combine(s.as_ref()?);
    }
    (sum.sum() == word(0)).then_some(state.after)
}

#[cfg(test)]
mod tests {
    use std::io::Write;
    use std::sync::atomic::AtomicUsize;

    use flate2::{Compress, Compression, FlushCompress, Status};

    use super::*;

    /// The chunks decoded again and the ones that went on, so far.
    pub(super) static AGAIN: AtomicUsize = AtomicUsize::new(0);
    pub(super) static RESTS: AtomicUsize = AtomicUsize::new(0);

    struct Draw(u64);

    impl Draw {
        fn below(&mut self, n: usize) -> usize {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            (self.0 >> 20) as usize % n
        }
    }

    /// Voxels of several kinds: noise, runs, copies from far and near, text-like.
    fn bytes(r: &mut Draw, n: usize) -> Vec<u8> {
        let mut b: Vec<u8> = Vec::with_capacity(n + 70_000);
        while b.len() < n {
            let len = 1 + r.below(60_000);
            match r.below(6) {
                0 => b.extend((0..len).map(|_| r.below(256) as u8)),
                1 => b.resize(b.len() + len, 0),
                2 => b.extend((0..len).map(|_| r.below(9) as u8)),
                3 => {
                    for _ in 0..len {
                        let back = 1 + r.below(32_768);
                        let from = b.len().saturating_sub(back);
                        let n = (3 + r.below(20)).min(b.len() - from);
                        b.extend_from_within(from..from + n);
                        b.push(r.below(256) as u8);
                    }
                }
                4 => b.extend((0..len).map(|k| (k % 251) as u8)),
                _ => b.resize(b.len() + 20 * len, r.below(256) as u8),
            }
        }
        b.truncate(n);
        b
    }

    /// `data` as a gzip file at a level; with `parts` its blocks end at places of their own.
    fn gzip(data: &[u8], level: u32, parts: Option<usize>) -> Vec<u8> {
        let mut c = Compress::new(Compression::new(level), false);
        let mut b = vec![0x1f, 0x8b, 8, 0, 0, 0, 0, 0, 0, 3];
        let head = b.len();
        b.resize(head + data.len() + data.len() / 8 + 100_000, 0);
        let mut stop = parts.unwrap_or(data.len()).min(data.len());
        loop {
            let last = stop == data.len();
            let flush = if last {
                FlushCompress::Finish
            } else {
                FlushCompress::Sync
            };
            let (used, made) = (c.total_in() as usize, c.total_out() as usize);
            let r = c.compress(&data[used..stop], &mut b[head + made..], flush);
            if r.expect("deflate") == Status::StreamEnd {
                break;
            }
            stop = (stop + parts.unwrap_or(0)).min(data.len());
        }
        b.truncate(head + c.total_out() as usize);
        let mut crc = Crc::new();
        crc.update(data);
        b.extend_from_slice(&crc.sum().to_le_bytes());
        b.extend_from_slice(&(data.len() as u32).to_le_bytes());
        b
    }

    /// A file of these bytes, removed when it is dropped.
    struct Named(File, std::path::PathBuf);

    impl Named {
        fn new(b: &[u8], name: &str) -> Named {
            let path =
                std::env::temp_dir().join(format!("larmorx-par-{}-{name}", std::process::id()));
            let mut f = File::create(&path).expect("a file");
            f.write_all(b).expect("written");
            Named(File::open(&path).expect("the file"), path)
        }
    }

    impl Drop for Named {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.1);
        }
    }

    const SAME: Convert<'static> = Convert {
        from: 1,
        to: 1,
        run: &|f, t| t.copy_from_slice(f),
    };

    #[test]
    fn a_stream_of_any_encoder_is_read_whole() {
        let mut r = Draw(0x0123_4567_89ab_cdef);
        for case in 0..14u32 {
            let n = 2_500_000 + r.below(900_000);
            let data = bytes(&mut r, n);
            let parts = (case % 3 == 2).then(|| 5_000 + r.below(300_000));
            let file = gzip(&data, 1 + case % 9, parts);
            let f = Named::new(&file, "whole");
            let skip = r.below(400);
            let past = if case % 4 == 0 { 0 } else { r.below(5_000) };
            for threads in [2, 3, 8] {
                let mut to = vec![1; n - skip - past];
                let after = gzip_volume(&f.0, skip as u64, &mut to, &SAME, threads);
                assert!(after.as_deref() == Some(&data[n - past..]), "case {case}");
                assert!(to == data[skip..n - past], "case {case}, {threads} threads");
            }
        }
    }

    #[test]
    fn blocks_within_the_voxels_are_no_beginnings() {
        // files within the file: their bytes cannot be made shorter, so they stand in stored blocks as they are
        let mut r = Draw(0x1111_2222_3333_4444);
        let mut data = Vec::new();
        while data.len() < 6_000_000 {
            let n = 100_000 + r.below(900_000);
            data.extend_from_slice(&gzip(&bytes(&mut r, n), 6, None));
            let n = r.below(300_000);
            data.extend_from_slice(&bytes(&mut r, n));
        }
        // and a run longer than what is held at a time
        data.resize(data.len() + 5_000_000, 7);
        data.extend_from_slice(&gzip(&data[..700_000], 9, None));
        let f = Named::new(&gzip(&data, 6, None), "within");
        let before = [&AGAIN, &RESTS].map(|n| n.load(Ordering::Relaxed));
        for threads in [2, 4, 7] {
            let mut to = vec![0; data.len()];
            let after = gzip_volume(&f.0, 0, &mut to, &SAME, threads);
            assert!(
                after.is_some_and(|a| a.is_empty()) && to == data,
                "{threads} threads"
            );
        }
        let after = [&AGAIN, &RESTS].map(|n| n.load(Ordering::Relaxed));
        assert!(
            after[0] > before[0] && after[1] > before[1],
            "{before:?} {after:?}"
        );
    }

    #[test]
    fn numbers_cut_by_the_chunks_are_turned_whole() {
        let mut r = Draw(0xfeed_f00d_dead_beef);
        let n = 2_400_000;
        let data = bytes(&mut r, n);
        let f = Named::new(&gzip(&data, 6, None), "turned");
        let wide = |b: &[u8]| -> Vec<u8> {
            // each number of 7 bytes as its sum and its first, five bytes
            b.as_chunks::<7>()
                .0
                .iter()
                .flat_map(|c| {
                    let s: u32 = c.iter().map(|&v| u32::from(v)).sum();
                    [s.to_le_bytes().as_slice(), &c[..1]].concat()
                })
                .collect()
        };
        let run = |from: &mut [u8], to: &mut [u8]| to.copy_from_slice(&wide(from));
        let convert = Convert {
            from: 7,
            to: 5,
            run: &run,
        };
        for skip in [0, 3, 284, 100_001] {
            let count = (n - skip - 1_000) / 7;
            let want = wide(&data[skip..skip + 7 * count]);
            for threads in [2, 5] {
                let mut to = vec![0; 5 * count];
                let after = gzip_volume(&f.0, skip as u64, &mut to, &convert, threads);
                assert!(after.as_deref() == Some(&data[skip + 7 * count..]));
                assert!(to == want, "after {skip}");
                let mut plain = vec![0; 5 * count];
                let g = Named::new(&data, "plain");
                assert!(plain_volume(
                    &g.0,
                    skip as u64,
                    &mut plain,
                    &convert,
                    threads
                ));
                assert!(plain == want);
            }
        }
        // more than the plain file holds
        let g = Named::new(&data, "short");
        assert!(!plain_volume(&g.0, 1, &mut vec![0; n], &SAME, 4));
    }

    #[test]
    fn what_is_no_whole_stream_is_left_to_one_thread() {
        let mut r = Draw(0x5555_1234_9876_0001);
        let n = 2_200_000;
        let data = bytes(&mut r, n);
        let whole = gzip(&data, 6, None);
        let refused = |b: &[u8], what: &str| {
            let f = Named::new(b, "odd");
            let mut to = vec![0; n - 10];
            let after = gzip_volume(&f.0, 0, &mut to, &SAME, 4);
            assert!(after.is_none(), "{what}");
        };
        for k in 0..40 {
            let mut b = whole.clone();
            let at = 10 + r.below(b.len() - 10);
            b[at] ^= 1 << r.below(8);
            refused(&b, &format!("a bit of byte {at} changed ({k})"));
        }
        refused(&whole[..whole.len() - 1], "the last byte missing");
        refused(&whole[..whole.len() / 2], "half of it");
        refused(&[&whole[..], b"x"].concat(), "a byte after it");
        refused(&[&whole[..], &whole[..]].concat(), "twice");
        refused(&data, "no gzip file");
        refused(&[], "nothing");
        // blocks that no chunk can begin with: one thread reads them as soon
        let f = Named::new(&gzip(&data, 0, None), "stored");
        let mut to = vec![0; n];
        if let Some(after) = gzip_volume(&f.0, 0, &mut to, &SAME, 4) {
            assert!(after.is_empty() && to == data);
        }
        // one thread, few voxels
        let f = Named::new(&whole, "one");
        assert!(gzip_volume(&f.0, 0, &mut to, &SAME, 1).is_none());
        assert!(gzip_volume(&f.0, 0, &mut to[..1000], &SAME, 4).is_none());
        assert!(gzip_volume(&f.0, u64::MAX - 5, &mut to, &SAME, 4).is_none());
    }
}
