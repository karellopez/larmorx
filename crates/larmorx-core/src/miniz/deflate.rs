// SPDX-License-Identifier: Apache-2.0
//! miniz 1.15's compressor (Rich Geldreich, `miniz.c` v1.15; public domain, the Unlicense; NOTICE):
//! `tdefl_compress` with its two parsers, its blocks and Huffman codes, as `mz_deflate` runs it at
//! levels 1 to 10: the same bytes for the same data, however it is cut into pieces, on any number of
//! threads.
//!
//! The Huffman code lengths come from A. Moffat and J. Katajainen's in-place method (1996), as in miniz.
//! Left out: what no level uses (runs only, no long matches, blocks of one kind, flushes in between).

mod side_by_side;

use std::sync::LazyLock;

use side_by_side::Threads;

const WINDOW: usize = 32768;
const MASK: usize = WINDOW - 1;
const LEAST: usize = 3;
const MOST: usize = 258;
/// Room of a block's literals and matches.
const CODES: usize = 64 * 1024;
const HASH_BITS: u32 = 15;
const HASH_SHIFT: u32 = HASH_BITS.div_ceil(3);
/// Bytes level 1 looks ahead.
const AHEAD: usize = 4096;
/// Places a level looks at.
const PROBES: [u32; 11] = [0, 1, 6, 32, 16, 32, 128, 256, 512, 768, 1500];

/// Each length's symbol and extra bits (from the length less 3), and each distance's (less 1).
struct Symbols {
    length: [(u16, u8); 256],
    near: [(u8, u8); 512],
    far: [(u8, u8); 128],
}

static SYMBOLS: LazyLock<Symbols> = LazyLock::new(|| {
    let mut length = [(0, 0); 256];
    let mut at = 0;
    for code in 0..28u16 {
        let extra = if code < 8 { 0 } else { (code - 4) / 4 };
        for _ in 0..1 << extra {
            if at < 255 {
                length[at] = (257 + code, extra as u8);
                at += 1;
            }
        }
    }
    length[255] = (285, 0);
    let distance = |d: usize| {
        if d < 4 {
            return (d as u8, 0);
        }
        let bits = d.ilog2();
        let half = (d >> (bits - 1)) & 1;
        ((2 * bits as usize + half) as u8, bits as u8 - 1)
    };
    Symbols {
        length,
        near: std::array::from_fn(distance),
        far: std::array::from_fn(|i| distance((i << 8).max(512))),
    }
});

impl Symbols {
    fn distance(&self, d: usize) -> (u8, u8) {
        if d < 512 {
            self.near[d]
        } else {
            self.far[d >> 8]
        }
    }
}

/// A Huffman code being counted, then made.
struct Code<const N: usize> {
    count: [u16; N],
    size: [u8; N],
    bits: [u16; N],
}

impl<const N: usize> Default for Code<N> {
    fn default() -> Self {
        Code {
            count: [0; N],
            size: [0; N],
            bits: [0; N],
        }
    }
}

/// The lengths of the codes of symbols counted in rising order, in place of the counts.
fn code_sizes(a: &mut [u16]) {
    let n = a.len();
    if n < 2 {
        a.iter_mut().for_each(|a| *a = 1);
        return;
    }
    a[0] = a[0].wrapping_add(a[1]);
    let (mut root, mut leaf) = (0, 2);
    for next in 1..n - 1 {
        if leaf >= n || a[root] < a[leaf] {
            a[next] = a[root];
            a[root] = next as u16;
            root += 1;
        } else {
            a[next] = a[leaf];
            leaf += 1;
        }
        if leaf >= n || (root < next && a[root] < a[leaf]) {
            a[next] = a[next].wrapping_add(a[root]);
            a[root] = next as u16;
            root += 1;
        } else {
            a[next] = a[next].wrapping_add(a[leaf]);
            leaf += 1;
        }
    }
    a[n - 2] = 0;
    for next in (0..n - 2).rev() {
        a[next] = a[usize::from(a[next])] + 1;
    }
    let (mut free, mut depth) = (1, 0);
    let (mut root, mut next) = (n - 1, n); // each one past the place it means
    while free > 0 {
        let mut used = 0;
        while root > 0 && a[root - 1] == depth {
            used += 1;
            root -= 1;
        }
        while free > used {
            next -= 1;
            a[next] = depth;
            free -= 1;
        }
        free = 2 * used;
        depth += 1;
    }
}

/// How many codes of each size there are once none is longer than `most`.
fn limit(sizes: &mut [i32; 33], symbols: usize, most: usize) {
    if symbols <= 1 {
        return;
    }
    let longer: i32 = sizes[most + 1..].iter().sum();
    sizes[most] += longer;
    let mut total: u32 = (1..=most).map(|i| (sizes[i] as u32) << (most - i)).sum();
    while total != 1 << most {
        sizes[most] -= 1;
        if let Some(i) = (1..most).rev().find(|&i| sizes[i] != 0) {
            sizes[i] -= 1;
            sizes[i + 1] += 2;
        }
        total -= 1;
    }
}

impl<const N: usize> Code<N> {
    /// The code for the counts, none longer than `most` bits.
    fn make(&mut self, most: usize) {
        let mut used: Vec<(u16, u16)> = self
            .count
            .iter()
            .zip(0..)
            .filter(|(count, _)| **count != 0)
            .map(|(&count, symbol)| (count, symbol))
            .collect();
        used.sort_by_key(|(count, _)| *count); // (stable, as the original's radix sort)
        let mut sizes: Vec<u16> = used.iter().map(|(count, _)| *count).collect();
        code_sizes(&mut sizes);
        let mut of_size = [0i32; 33];
        for &size in &sizes {
            of_size[usize::from(size)] += 1;
        }
        limit(&mut of_size, used.len(), most);
        self.size = [0; N];
        let mut symbols = used.iter().rev();
        for (size, &n) in of_size.iter().enumerate().take(most + 1).skip(1) {
            for (_, symbol) in symbols.by_ref().take(n.max(0) as usize) {
                self.size[usize::from(*symbol)] = size as u8;
            }
        }
        self.assign();
    }

    /// The bits of every symbol from the sizes, the last one first as deflate writes them.
    fn assign(&mut self) {
        let mut of_size = [0u32; 17];
        for &size in &self.size {
            of_size[usize::from(size)] += 1;
        }
        let mut next = [0u32; 17];
        let mut code = 0;
        for size in 2..=16 {
            code = (code + of_size[size - 1]) << 1;
            next[size] = code;
        }
        self.bits = [0; N];
        for (bits, &size) in self.bits.iter_mut().zip(&self.size) {
            if size > 0 {
                let next = &mut next[usize::from(size)];
                *bits = (*next as u16).reverse_bits() >> (16 - size);
                *next += 1;
            }
        }
    }
}

/// Bits on their way to the bytes.
#[derive(Clone, Copy, Default)]
struct Bits {
    held: u64,
    n: u32,
}

impl Bits {
    fn put(&mut self, value: u32, n: u32, out: &mut Vec<u8>) {
        self.held |= u64::from(value) << self.n;
        self.n += n;
        while self.n >= 8 {
            out.push(self.held as u8);
            self.held >>= 8;
            self.n -= 8;
        }
    }

    /// Up to a whole byte.
    fn fill(&mut self, out: &mut Vec<u8>) {
        if self.n > 0 {
            self.put(0, 8 - self.n, out);
        }
    }

    /// A block of bytes as they are, after the bit that tells whether it is the last.
    fn as_they_are(&mut self, parts: [&[u8]; 2], out: &mut Vec<u8>) {
        self.put(0, 2, out);
        self.fill(out);
        let n = parts.iter().map(|part| part.len()).sum::<usize>() as u32;
        self.put(n & 0xffff, 16, out);
        self.put(!n & 0xffff, 16, out);
        parts.iter().for_each(|part| out.extend_from_slice(part));
    }

    /// Bits that were put together from a byte's beginning: `bytes`, then what `rest` holds.
    fn join(&mut self, bytes: &[u8], rest: Bits, out: &mut Vec<u8>) {
        if self.n == 0 {
            out.extend_from_slice(bytes);
        } else {
            let (eights, last) = bytes.as_chunks::<8>();
            for eight in eights {
                let more = u64::from_le_bytes(*eight);
                out.extend((self.held | more << self.n).to_le_bytes());
                self.held = more >> (64 - self.n);
            }
            last.iter().for_each(|&b| self.put(b.into(), 8, out));
        }
        self.put(rest.held as u32, rest.n, out);
    }
}

/// What reads the data: the window, the places of every three bytes, and the match kept back.
struct Parser {
    /// How many places are looked at for a match, and once 32 bytes are found.
    probes: [u32; 2],
    fast: bool,
    greedy: bool,
    window: Box<[u8; WINDOW + MOST - 1]>,
    next: Box<[u16; WINDOW]>,
    hash: Box<Heads>,
    /// The next byte to be told, counted from the beginning (as the original: 32 bits).
    at: u32,
    ahead: usize,
    /// Bytes of the window that matches may reach back to.
    behind: usize,
    /// A match kept until the one at the next byte is known: distance, length and the byte.
    saved: (usize, usize, u8),
}

/// The last place of every three bytes, by their hash.
type Heads = [u16; 1 << HASH_BITS];

fn hash_of(three: [u8; 3]) -> usize {
    let [a, b, c] = three.map(usize::from);
    ((a << (2 * HASH_SHIFT)) ^ (b << HASH_SHIFT) ^ c) & ((1 << HASH_BITS) - 1)
}

/// Where literals and matches go as they are found.
trait Sink {
    fn literal(&mut self, byte: u8);
    /// `kept`: the match began at the byte before the parser's.
    fn matched(&mut self, len: usize, distance: usize, kept: bool);
    /// After each step of the parser.
    fn after(&mut self, parser: &Parser);
}

/// A block's literals and matches, and the bits written so far.
struct Block {
    /// A byte of eight flags before each eight.
    codes: Box<[u8; CODES]>,
    codes_at: usize,
    flags_at: usize,
    flags_left: u32,
    block_bytes: usize,
    block_begins: u32,
    lengths: Code<288>,
    distances: Code<32>,
    bits: Bits,
}

/// A block and where its bytes go once it is full.
struct Writing<'a>(&'a mut Block, &'a mut Vec<u8>);

impl Sink for Writing<'_> {
    fn literal(&mut self, byte: u8) {
        self.0.literal(byte);
    }

    fn matched(&mut self, len: usize, distance: usize, _: bool) {
        self.0.matched(len, distance);
    }

    fn after(&mut self, parser: &Parser) {
        if self.0.full(parser.fast) {
            let state = (parser.at, parser.behind);
            self.0
                .write(false, state, |at, n| parser.bytes(at, n), self.1);
        }
    }
}

/// A stream being compressed: raw deflate data (RFC 1951), without zlib's or gzip's frame.
pub struct Deflater {
    parser: Parser,
    block: Block,
    side_by_side: Option<Threads>,
}

fn room<const N: usize, T: Copy + Default>() -> Box<[T; N]> {
    let all = vec![T::default(); N].into_boxed_slice();
    all.try_into().unwrap_or_else(|_| unreachable!("N of them"))
}

impl Deflater {
    /// `level`: 1 (fast) to 10 (small); 6 is miniz's usual one.
    pub fn new(level: u32) -> Deflater {
        Deflater {
            parser: Parser::new(level),
            block: Block::new(),
            side_by_side: None,
        }
    }

    /// Works on parts of the data side by side, on the threads of the pool it is called in (level 1, whose
    /// table hangs on every match before, stays on one). The bytes are the same.
    pub fn on_threads(mut self, n: usize) -> Deflater {
        self.side_by_side = (n > 1 && !self.parser.fast).then(|| Threads::new(n));
        self
    }

    /// Takes more data; compressed bytes are added to `out` as blocks fill.
    pub fn compress(&mut self, data: &[u8], out: &mut Vec<u8>) {
        match &mut self.side_by_side {
            Some(threads) => threads.take(data, &mut self.parser, &mut self.block, out),
            None => self
                .parser
                .parse(data, false, &mut Writing(&mut self.block, out)),
        }
    }

    /// The end: every byte that is left.
    pub fn finish(mut self, out: &mut Vec<u8>) {
        let rest = self.side_by_side.take();
        let rest = rest.map(|t| t.rest(&mut self.parser, &mut self.block, out));
        let rest = rest.unwrap_or_default();
        let (parser, block) = (&mut self.parser, &mut self.block);
        parser.parse(&rest, true, &mut Writing(block, out));
        let state = (parser.at, parser.behind);
        block.write(true, state, |at, n| parser.bytes(at, n), out);
        block.bits.fill(out);
    }
}

impl Parser {
    fn new(level: u32) -> Parser {
        let level = level.clamp(1, 10);
        let probes = PROBES[level as usize];
        Parser {
            probes: [1 + probes.div_ceil(3), 1 + (probes >> 2).div_ceil(3)],
            fast: level == 1,
            greedy: level <= 3,
            window: room(),
            next: room(),
            hash: room(),
            at: 0,
            ahead: 0,
            behind: 0,
            saved: (0, 0, 0),
        }
    }

    fn parse(&mut self, mut data: &[u8], end: bool, sink: &mut impl Sink) {
        if self.fast {
            self.parse_fast(data, end, sink);
        } else {
            self.parse_lazy(&mut data, end, u64::MAX, sink);
        }
    }

    /// Bytes of the window, the older part first.
    fn bytes(&self, at: u32, n: usize) -> [&[u8]; 2] {
        let from = at as usize & MASK;
        let first = n.min(WINDOW - from);
        [&self.window[from..from + first], &self.window[..n - first]]
    }

    /// A byte of the window, and of the piece after it that repeats its beginning.
    fn keep(&mut self, at: usize, byte: u8) {
        self.window[at] = byte;
        if at < MOST - 1 {
            self.window[WINDOW + at] = byte;
        }
    }

    fn pair(&self, at: usize) -> [u8; 2] {
        [self.window[at], self.window[at + 1]]
    }

    /// How far two places of the window agree, up to 258 bytes.
    fn agree(&self, a: usize, b: usize) -> usize {
        let a = &self.window[a..(a + MOST).min(WINDOW + MOST - 1)];
        let b = &self.window[b..(b + MOST).min(WINDOW + MOST - 1)];
        let eights = a.as_chunks::<8>().0.iter().zip(b.as_chunks::<8>().0);
        for (i, (a, b)) in eights.enumerate() {
            let other = u64::from_le_bytes(*a) ^ u64::from_le_bytes(*b);
            if other != 0 {
                return i * 8 + other.trailing_zeros() as usize / 8;
            }
        }
        let done = a.len().min(b.len()) / 8 * 8;
        let rest = a[done..].iter().zip(&b[done..]);
        done + rest.take_while(|(a, b)| a == b).count()
    }

    /// The longest match for the bytes ahead that is longer than `len`: (distance, length).
    fn find(&self, mut len: usize) -> (usize, usize) {
        let here = self.at as usize & MASK;
        let mut found = (0, len);
        let mut left = self.probes[usize::from(len >= 32)];
        if self.ahead <= len {
            return found;
        }
        let mut last = self.pair(here + len - 1);
        let first = self.pair(here);
        let mut place = here;
        'more: loop {
            // Three places for each probe counted.
            let distance = 'found: loop {
                left -= 1;
                if left == 0 {
                    return found;
                }
                for _ in 0..3 {
                    let next = self.next[place];
                    let distance = usize::from((self.at as u16).wrapping_sub(next));
                    if next == 0 || distance > self.behind {
                        return found;
                    }
                    place = usize::from(next) & MASK;
                    if self.pair(place + len - 1) == last {
                        break 'found distance;
                    }
                }
            };
            if distance == 0 {
                return found;
            }
            if self.pair(place) != first {
                continue 'more;
            }
            let same = self.agree(here, place);
            if same >= MOST {
                return (distance, self.ahead.min(MOST));
            }
            if same > len {
                len = same.min(self.ahead);
                found = (distance, len);
                if len == self.ahead {
                    return found;
                }
                last = self.pair(here + len - 1);
            }
        }
    }

    /// Bytes into the window and their places into the chains, until 258 are ahead.
    fn fill<'d>(&mut self, mut data: &'d [u8]) -> &'d [u8] {
        let take = data.len().min(MOST - self.ahead);
        let (now, rest) = data.split_at(take);
        data = rest;
        for &byte in now {
            let end = self.at.wrapping_add(self.ahead as u32);
            self.keep(end as usize & MASK, byte);
            self.ahead += 1;
            if self.ahead + self.behind >= LEAST {
                let from = end.wrapping_sub(2);
                let at = from as usize;
                let before = [self.window[at & MASK], self.window[(at + 1) & MASK]];
                let head = &mut self.hash[hash_of([before[0], before[1], byte])];
                self.next[at & MASK] = *head;
                *head = from as u16;
            }
        }
        data
    }

    /// Levels 2 and on: a match is kept back until the next byte's is known to be no longer (but
    /// for levels 2 and 3).
    /// Stops once `most` bytes are told.
    fn parse_lazy(&mut self, data: &mut &[u8], end: bool, most: u64, sink: &mut impl Sink) {
        let mut done = 0;
        while done < most && (!data.is_empty() || (end && self.ahead > 0)) {
            *data = self.fill(data);
            self.behind = self.behind.min(WINDOW - self.ahead);
            if !end && self.ahead < MOST {
                break;
            }
            let here = self.at as usize & MASK;
            let byte = self.window[here];
            let (saved_distance, saved_len, saved_byte) = self.saved;
            let (mut distance, mut len) = self.find(saved_len.max(LEAST - 1));
            if (len == LEAST && distance >= 8 * 1024) || here == distance {
                (distance, len) = (0, 0);
            }
            let mut step = 1;
            if saved_len > 0 {
                if len > saved_len {
                    sink.literal(saved_byte);
                    if len >= 128 {
                        sink.matched(len, distance, false);
                        self.saved.1 = 0;
                        step = len;
                    } else {
                        self.saved = (distance, len, byte);
                    }
                } else {
                    sink.matched(saved_len, saved_distance, true);
                    step = saved_len - 1;
                    self.saved.1 = 0;
                }
            } else if distance == 0 {
                sink.literal(byte);
            } else if self.greedy || len >= 128 {
                sink.matched(len, distance, false);
                step = len;
            } else {
                self.saved = (distance, len, byte);
            }
            self.advance(step);
            sink.after(self);
            done += step as u64;
        }
    }

    fn advance(&mut self, step: usize) {
        self.at = self.at.wrapping_add(step as u32);
        self.ahead -= step;
        self.behind = (self.behind + step).min(WINDOW);
    }

    /// Level 1: the last place with the same three bytes, nothing kept back.
    fn parse_fast(&mut self, mut data: &[u8], end: bool, sink: &mut impl Sink) {
        while !data.is_empty() || (end && self.ahead > 0) {
            let (mut now, rest) = data.split_at(data.len().min(AHEAD - self.ahead));
            data = rest;
            while !now.is_empty() {
                let to = self.at.wrapping_add(self.ahead as u32) as usize & MASK;
                let (piece, more) = now.split_at(now.len().min(WINDOW - to));
                self.window[to..to + piece.len()].copy_from_slice(piece);
                if to < MOST - 1 {
                    let again = piece.len().min(MOST - 1 - to);
                    self.window[WINDOW + to..][..again].copy_from_slice(&piece[..again]);
                }
                self.ahead += piece.len();
                now = more;
            }
            self.behind = self.behind.min(WINDOW - self.ahead);
            if !end && self.ahead < AHEAD {
                break;
            }
            while self.ahead >= 4 {
                let here = self.at as usize & MASK;
                let three = |at: usize| {
                    let w = &self.window[at..at + 3];
                    u32::from_le_bytes([w[0], w[1], w[2], 0])
                };
                let first = three(here);
                let hash = (first ^ (first >> (24 - (HASH_BITS - 8)))) as usize & 4095;
                let place = self.hash[hash];
                self.hash[hash] = self.at as u16;
                let distance = usize::from((self.at as u16).wrapping_sub(place));
                let place = usize::from(place) & MASK;
                let mut len = 1;
                if distance <= self.behind && three(place) == first {
                    let same = self.agree(here, place);
                    let same = if same >= MOST && distance == 0 {
                        0
                    } else {
                        same
                    };
                    if same > LEAST || (same == LEAST && distance < 8 * 1024) {
                        len = same.min(self.ahead);
                    }
                }
                if len == 1 {
                    sink.literal(first as u8);
                } else {
                    sink.matched(len, distance, false);
                }
                self.advance(len);
                sink.after(self);
            }
            while self.ahead > 0 {
                sink.literal(self.window[self.at as usize & MASK]);
                self.advance(1);
                sink.after(self);
            }
        }
    }
}

impl Block {
    fn new() -> Block {
        Block {
            codes: room(),
            codes_at: 1,
            flags_at: 0,
            flags_left: 8,
            block_bytes: 0,
            block_begins: 0,
            lengths: Code::default(),
            distances: Code::default(),
            bits: Bits::default(),
        }
    }

    /// Whether the block is written before more is told: its room is used up, or, but for level 1, it
    /// does not get shorter.
    fn full(&self, fast: bool) -> bool {
        let expands =
            !fast && self.block_bytes > 31 * 1024 && (self.codes_at * 115) >> 7 >= self.block_bytes;
        self.codes_at > CODES - 8 || expands
    }

    fn flag(&mut self, is_match: bool) {
        let flags = &mut self.codes[self.flags_at];
        *flags = (*flags >> 1) | (u8::from(is_match) << 7);
        self.flags_left -= 1;
        if self.flags_left == 0 {
            self.flags_left = 8;
            self.flags_at = self.codes_at;
            self.codes_at += 1;
        }
    }

    fn literal(&mut self, byte: u8) {
        self.block_bytes += 1;
        self.codes[self.codes_at] = byte;
        self.codes_at += 1;
        self.flag(false);
        let count = &mut self.lengths.count[usize::from(byte)];
        *count = count.wrapping_add(1);
    }

    fn matched(&mut self, len: usize, distance: usize) {
        self.block_bytes += len;
        let [low, high] = ((distance - 1) as u16).to_le_bytes();
        let code = [(len - LEAST) as u8, low, high];
        self.codes[self.codes_at..self.codes_at + 3].copy_from_slice(&code);
        self.codes_at += 3;
        self.flag(true);
        let symbols = &*SYMBOLS;
        let count = &mut self.distances.count[usize::from(symbols.distance(distance - 1).0)];
        *count = count.wrapping_add(1);
        let count = &mut self.lengths.count[usize::from(symbols.length[len - LEAST].0)];
        *count = count.wrapping_add(1);
    }

    /// Writes the block told so far: compressed, or as it is where that is shorter. `reach`: the place
    /// after everything told and kept back, and how far the window reaches back then; `window`: gives the
    /// bytes from a place on.
    fn write<'w>(
        &mut self,
        last: bool,
        reach: (u32, usize),
        window: impl Fn(u32, usize) -> [&'w [u8]; 2],
        out: &mut Vec<u8>,
    ) {
        let mut bits = std::mem::take(&mut self.bits);
        bits.put(u32::from(last), 1, out);
        let (begins, before) = (out.len(), bits);
        self.bits = bits;
        self.code(out);
        if self.expands(out.len() - begins, reach) {
            out.truncate(begins);
            self.bits = before;
            let parts = window(self.block_begins, self.block_bytes);
            self.bits.as_they_are(parts, out);
        }
        self.clear();
    }

    /// The block's codes and what they stand for, behind the bits held.
    fn code(&mut self, out: &mut Vec<u8>) {
        // (The flags that are left stay below those told.)
        let flags = &mut self.codes[self.flags_at];
        *flags = flags.checked_shr(self.flags_left).unwrap_or(0);
        self.codes_at -= usize::from(self.flags_left == 8);
        if self.block_bytes < 48 {
            self.usual_codes();
            self.bits.put(1, 2, out);
        } else {
            self.own_codes(out);
        }
        self.write_codes(out);
    }

    /// Whether `written` whole bytes are no fewer than the data's own, which the window still holds.
    fn expands(&self, written: usize, (at, behind): (u32, usize)) -> bool {
        let whole = at.wrapping_sub(self.block_begins) as usize <= behind;
        self.block_bytes > 0 && written + 1 >= self.block_bytes && whole
    }

    fn clear(&mut self) {
        self.lengths.count = [0; 288];
        self.distances.count = [0; 32];
        (self.codes_at, self.flags_at, self.flags_left) = (1, 0, 8);
        self.block_begins = self.block_begins.wrapping_add(self.block_bytes as u32);
        self.block_bytes = 0;
    }

    /// Deflate's fixed codes.
    fn usual_codes(&mut self) {
        self.lengths.size = std::array::from_fn(|i| match i {
            0..=143 => 8,
            144..=255 => 9,
            256..=279 => 7,
            _ => 8,
        });
        self.distances.size = [5; 32];
        self.lengths.assign();
        self.distances.assign();
    }

    /// Codes made for this block, and their sizes written before it.
    fn own_codes(&mut self, out: &mut Vec<u8>) {
        /// The order in which the sizes of the sizes' own code are told.
        const ORDER: [u8; 19] = [
            16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
        ];
        self.lengths.count[256] = 1;
        self.lengths.make(15);
        self.distances.make(15);
        let used = |sizes: &[u8], least: usize| {
            let last = sizes.iter().rposition(|&s| s != 0);
            last.map_or(least, |last| (last + 1).max(least))
        };
        let lengths = used(&self.lengths.size[..286], 257);
        let distances = used(&self.distances.size[..30], 1);
        let sizes = [
            &self.lengths.size[..lengths],
            &self.distances.size[..distances],
        ]
        .concat();
        // Runs: 16 the last size again, 17 and 18 zeros; each with how many.
        let mut code = Code::<19>::default();
        let mut told: Vec<(u8, Option<u8>)> = Vec::new();
        let mut say = |symbol: u8, n: Option<u8>| {
            code.count[usize::from(symbol)] += 1;
            told.push((symbol, n));
        };
        let mut rest = sizes.as_slice();
        let mut before = 0xff;
        while let Some(&size) = rest.first() {
            let run = rest.iter().take_while(|&&s| s == size).count();
            if size == 0 {
                let mut left = run;
                while left > 0 {
                    let n = left.min(138);
                    match n {
                        1 | 2 => (0..n).for_each(|_| say(0, None)),
                        3..=10 => say(17, Some(n as u8 - 3)),
                        _ => say(18, Some(n as u8 - 11)),
                    }
                    left -= n;
                }
            } else {
                let mut left = run;
                if size != before {
                    say(size, None);
                    left -= 1;
                }
                while left > 0 {
                    let n = left.min(6);
                    if n < 3 {
                        (0..n).for_each(|_| say(size, None));
                    } else {
                        say(16, Some(n as u8 - 3));
                    }
                    left -= n;
                }
            }
            before = size;
            rest = &rest[run..];
        }
        code.make(7);
        let put = |bits: &mut Bits, value: usize, n: u32, out: &mut Vec<u8>| {
            bits.put(value as u32, n, out);
        };
        let bits = &mut self.bits;
        put(bits, 2, 2, out);
        put(bits, lengths - 257, 5, out);
        put(bits, distances - 1, 5, out);
        let size = |i: &u8| code.size[usize::from(*i)];
        let last = ORDER.iter().rposition(|i| size(i) != 0).unwrap_or(0);
        let last = (last + 1).max(4);
        put(bits, last - 4, 4, out);
        for i in &ORDER[..last] {
            bits.put(u32::from(size(i)), 3, out);
        }
        for (symbol, n) in told {
            let k = usize::from(symbol);
            bits.put(u32::from(code.bits[k]), u32::from(code.size[k]), out);
            if let Some(n) = n {
                bits.put(u32::from(n), [2, 3, 7][k - 16], out);
            }
        }
    }

    fn write_codes(&mut self, out: &mut Vec<u8>) {
        let symbols = &*SYMBOLS;
        // A symbol's bits with the extra ones behind them, for every length and literal.
        let one = |k: usize| {
            (
                u64::from(self.lengths.bits[k]),
                u32::from(self.lengths.size[k]),
            )
        };
        let of_length: [(u64, u32); 256] = std::array::from_fn(|len| {
            let (symbol, extra) = symbols.length[len];
            let (bits, n) = one(usize::from(symbol));
            let rest = len as u64 & ((1 << extra) - 1);
            (bits | rest << n, n + u32::from(extra))
        });
        let of_literal: [(u64, u32); 256] = std::array::from_fn(one);
        // No code takes more than two bytes for each of its own.
        let begins = out.len();
        out.resize(begins + 2 * self.codes_at + 16, 0);
        let room = &mut out[begins..];
        let (mut held, mut n) = (self.bits.held, self.bits.n);
        let mut to = 0;
        let mut codes = &self.codes[..self.codes_at];
        while let Some((&flags, rest)) = codes.split_first() {
            codes = rest;
            let mut flags = u32::from(flags) | 0x100;
            while flags != 1 && !codes.is_empty() {
                if flags & 1 == 0 {
                    let (bits, k) = of_literal[usize::from(codes[0])];
                    held |= bits << n;
                    n += k;
                    codes = &codes[1..];
                } else {
                    let distance = usize::from(u16::from_le_bytes([codes[1], codes[2]]));
                    let (bits, k) = of_length[usize::from(codes[0])];
                    held |= bits << n;
                    n += k;
                    let (symbol, extra) = symbols.distance(distance);
                    let symbol = usize::from(symbol);
                    held |= u64::from(self.distances.bits[symbol]) << n;
                    n += u32::from(self.distances.size[symbol]);
                    held |= (distance as u64 & ((1 << extra) - 1)) << n;
                    n += u32::from(extra);
                    codes = &codes[3..];
                }
                flags >>= 1;
                room[to..to + 8].copy_from_slice(&held.to_le_bytes());
                to += n as usize / 8;
                held >>= n & !7;
                n &= 7;
            }
        }
        out.truncate(begins + to);
        self.bits = Bits { held, n };
        let (bits, k) = (self.lengths.bits[256], self.lengths.size[256]);
        self.bits.put(u32::from(bits), u32::from(k), out);
    }
}

#[cfg(test)]
mod tests {
    use std::fmt::Write as _;

    use super::super::streams::Rng;
    use super::super::{InflateStream, MZ_DEFAULT_WINDOW_BITS, MZ_FINISH, MZ_STREAM_END};
    use super::*;
    use crate::defects::UpstreamDefects;
    use crate::parallel::with_threads;
    use crate::zlib::crc32;

    /// Noise, runs, a ramp, few values, an image of 16 bits, repeats at a distance, words, long codes.
    fn made(kind: usize, n: usize) -> Vec<u8> {
        let mut r = Rng(kind as u64 * 7919 + n as u64);
        let mut value = 900i64;
        let part: Vec<u8> = (0..8191).map(|_| r.below(256) as u8).collect();
        let one = |i: usize| match kind {
            0 => r.below(256) as u8,
            1 => 7,
            2 => ((i * 257) >> 3) as u8,
            3 => [3, 250, 17][r.below(3) as usize],
            4 => {
                if i.is_multiple_of(2) {
                    value += r.below(21) as i64 - 10;
                }
                value.to_le_bytes()[i % 2]
            }
            5 => part[i % part.len()],
            6 => b"the voxel of a slice and another "[((i * i) >> 5) % 33],
            _ => r.next_u64().trailing_zeros() as u8,
        };
        (0..n).map(one).collect()
    }

    fn packed(data: &[u8], level: u32, piece: usize) -> Vec<u8> {
        let mut out = Vec::new();
        let mut deflater = Deflater::new(level);
        for piece in data.chunks(piece) {
            deflater.compress(piece, &mut out);
        }
        deflater.finish(&mut out);
        out
    }

    /// The constants are miniz's own: `LARMORX_MINIZ_KEEP=<folder>` keeps the data, which
    /// `validation/investigations/dcm2niix/compare_deflate.py --files` gives to miniz.
    #[test]
    fn the_bytes_of_miniz() {
        let mut found = String::new();
        for kind in 0..8 {
            for n in [0, 3, 47, 700, 70_000] {
                let data = made(kind, n);
                if let Some(keep) = std::env::var_os("LARMORX_MINIZ_KEEP") {
                    let name = format!("{kind}-{n}.raw");
                    std::fs::write(std::path::Path::new(&keep).join(name), &data).unwrap();
                }
                let mut sum = 0;
                let mut size = 0;
                for level in 1..=10 {
                    let out = packed(&data, level, 1 << 20);
                    assert_eq!(out, packed(&data, level, 311), "{kind} {n} {level}");
                    let mut back = vec![0; n + 1];
                    let mut stream = InflateStream::new(UpstreamDefects::Fix);
                    stream.init2(-MZ_DEFAULT_WINDOW_BITS);
                    let done = stream.inflate(&out, &mut back, MZ_FINISH);
                    assert_eq!(done.ret, MZ_STREAM_END, "{kind} {n} {level}");
                    assert_eq!(back[..n], data);
                    sum = crc32(sum, Some(&out));
                    size += out.len();
                }
                writeln!(found, "{kind} {n} {size} {sum:08x}").unwrap();
            }
        }
        assert_eq!(found, EXPECTED);
    }

    /// A run whose parts never meet, few values, an image, repeats at a distance.
    #[test]
    fn the_same_bytes_on_threads() {
        for (kind, level) in [(1, 6), (3, 2), (4, 6), (5, 9)] {
            let mut data = made(kind, 800_000);
            data[300_000..300_700].fill(9);
            let one = packed(&data, level, 1 << 20);
            for piece in [1 << 20, 77_777] {
                let three = with_threads(3, || {
                    let mut out = Vec::new();
                    let mut deflater = Deflater::new(level).on_threads(3);
                    for piece in data.chunks(piece) {
                        deflater.compress(piece, &mut out);
                    }
                    deflater.finish(&mut out);
                    out
                });
                assert!(three.unwrap() == one, "{kind} {level} {piece}");
            }
        }
    }

    const EXPECTED: &str = "\
0 0 20 b2797a9f
0 3 80 f8f4f338
0 47 520 23314667
0 700 7050 c155934a
0 70000 700194 cebfe56c
1 0 20 b2797a9f
1 3 80 3175294c
1 47 59 6a73638d
1 700 183 6c61469e
1 70000 1106 6ac0f519
2 0 20 b2797a9f
2 3 80 2fe25df4
2 47 520 cc892eb1
2 700 4252 d984b2dd
2 70000 13717 53fa0c48
3 0 20 b2797a9f
3 3 80 a32fb2b2
3 47 326 64ad6ceb
3 700 2257 f736a8d7
3 70000 179180 33f50223
4 0 20 b2797a9f
4 3 80 9be48289
4 47 441 44354a45
4 700 4376 1f8b5ec0
4 70000 421918 87ba856b
5 0 20 b2797a9f
5 3 80 34796a1e
5 47 520 4c4f4fda
5 700 7050 7f9b42dc
5 70000 92163 df33c351
6 0 20 b2797a9f
6 3 80 aacf09b4
6 47 439 fc549c97
6 700 2895 298d3a4f
6 70000 7511 b0a3d8e1
7 0 20 b2797a9f
7 3 80 2f6551f2
7 47 370 2f40e228
7 700 2549 094815bb
7 70000 233273 ad2763c6
";
}
