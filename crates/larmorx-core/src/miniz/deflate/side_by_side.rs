// SPDX-License-Identifier: Apache-2.0
//! miniz's parser on several threads, with the bytes it gives on one.
//!
//! What the parser finds at a place hangs on the 32 KiB before it, on where every three bytes stood last
//! (their places are told whatever was found), and on whether a match is kept back. So a part of the data
//! can be parsed from a state made for it, as if nothing were kept back at its first byte. The parser
//! of the part before goes on into it until it stands, with nothing kept back, where this one stood too:
//! from there on both find the same. That takes some hundred bytes as a rule; where the two never meet
//! (a run of one value, told in steps of 258 from another place), the part before goes on through the
//! whole part, which is cheap then.

use rayon::prelude::*;

use super::{Bits, Block, MOST, Parser, Sink, WINDOW, hash_of, room};

/// Bytes a thread parses at a time: more than a window. (Some milliseconds: making the state costs a
/// hundredth of that.)
const PART: usize = 1 << 16;
/// Parts for each thread in a round: a run of one value takes a fraction of the time of noise.
const EACH: usize = 2;
/// The most parts of a round: each takes up to half a megabyte.
const MOST_PARTS: usize = 16;

/// A literal or a match as a number: a byte, or a length less 3 with a distance less 1 above it.
type Token = u32;
const IS_MATCH: Token = 1 << 23;
/// The match began at the byte before the parser's.
const KEPT: Token = 1 << 24;
/// The parser's step ends with it.
const ENDS: Token = 1 << 25;
/// A match is kept back after it.
const PENDING: Token = 1 << 26;

fn length(token: Token) -> usize {
    if token & IS_MATCH == 0 {
        1
    } else {
        (token & 0xff) as usize + 3
    }
}

/// What a parser found.
#[derive(Default)]
struct Tokens {
    all: Vec<Token>,
    /// How many there were after the step before.
    before: usize,
}

impl Sink for Tokens {
    fn literal(&mut self, byte: u8) {
        self.all.push(byte.into());
    }

    fn matched(&mut self, len: usize, distance: usize, kept: bool) {
        let kept = if kept { KEPT } else { 0 };
        let token = (len - 3) as Token | ((distance - 1) as Token) << 8;
        self.all.push(token | IS_MATCH | kept);
    }

    fn after(&mut self, parser: &Parser) {
        if self.all.len() > self.before {
            let pending = if parser.saved.1 > 0 { PENDING } else { 0 };
            if let Some(last) = self.all.last_mut() {
                *last |= ENDS | pending;
            }
            self.before = self.all.len();
        }
    }
}

impl Parser {
    /// One of the same level that has read nothing.
    fn like(&self) -> Parser {
        Parser {
            window: room(),
            next: room(),
            hash: room(),
            at: 0,
            ahead: 0,
            behind: 0,
            saved: (0, 0, 0),
            ..*self
        }
    }

    /// Reads `data`, whose first byte is byte `at` of the stream, without looking for matches: the state of a
    /// parser that comes to its end with nothing kept back. `self.hash`: the places before `at`.
    fn pass(&mut self, at: u32, mut data: &[u8]) {
        (self.at, self.ahead, self.behind) = (at, 0, 0);
        self.saved = (0, 0, 0);
        while !data.is_empty() {
            data = self.fill(data);
            self.at = self.at.wrapping_add(self.ahead as u32);
            self.behind = (self.behind + self.ahead).min(WINDOW);
            self.ahead = 0;
        }
    }
}

/// The parts of a stream that are parsed side by side.
pub(super) struct Threads {
    /// Parts of a round.
    n: usize,
    /// The data not parsed yet, with a window's length before it.
    held: Vec<u8>,
    /// The parser's place in it.
    place: usize,
    /// The same in the stream.
    at: u64,
    spare: Vec<Parser>,
}

impl Threads {
    pub fn new(n: usize) -> Threads {
        Threads {
            n: (n * EACH).min(MOST_PARTS),
            held: Vec::new(),
            place: 0,
            at: 0,
            spare: Vec::new(),
        }
    }

    pub fn take(&mut self, data: &[u8], parser: &mut Parser, block: &mut Block, out: &mut Vec<u8>) {
        // (A round's worth at a time: no more is held than two of them.)
        for data in data.chunks(self.n * PART) {
            self.held.reserve_exact(data.len());
            self.held.extend_from_slice(data);
            while self.held.len() - self.place >= self.n * PART + MOST {
                self.round(self.n, parser, block, out);
            }
            let done = self.place.saturating_sub(WINDOW + 2);
            self.held.drain(..done);
            self.place -= done;
        }
    }

    /// The end of the data: what is left for one thread, after the parts that are worth several.
    pub fn rest(mut self, parser: &mut Parser, block: &mut Block, out: &mut Vec<u8>) -> Vec<u8> {
        loop {
            let parts = (self.held.len() - self.place).saturating_sub(MOST) / PART;
            if parts < 2 {
                return self.held.split_off(self.place + parser.ahead);
            }
            self.round(parts.min(self.n), parser, block, out);
        }
    }

    /// The last places of every three bytes between `from` and `to`, counted from 1 on.
    fn heads(&self, from: usize, to: usize) -> Vec<u32> {
        let mut last = vec![0; 1 << super::HASH_BITS];
        for (i, three) in (1..).zip(self.held[from..to + 2].windows(3)) {
            last[hash_of([three[0], three[1], three[2]])] = from as u32 + i;
        }
        last
    }

    /// Parses `parts` parts side by side and tells the block what they hold.
    fn round(&mut self, parts: usize, parser: &mut Parser, block: &mut Block, out: &mut Vec<u8>) {
        let (base, at) = (self.place, self.at);
        let begin = |k: usize| base + k * PART;
        // A place of `held` in the stream (as the parser counts, modulo 2^32).
        let stream = |i: usize| (at as u32).wrapping_add((i as u32).wrapping_sub(base as u32));
        // The places whose three bytes the parser has seen, and those up to a window before each part.
        let seen = (base + parser.ahead).saturating_sub(2);
        let warm = |k: usize| if k == 0 { seen } else { begin(k) - WINDOW };
        let heads: Vec<Vec<u32>> = (1..parts)
            .into_par_iter()
            .map(|k| self.heads(warm(k - 1), warm(k)))
            .collect();
        let pending = u64::from(parser.saved.1 > 0);
        let mut hash = parser.hash.clone();
        let mut spare = || self.spare.pop().unwrap_or_else(|| parser.like());
        let mut others = Vec::with_capacity(parts);
        for heads in heads {
            for (head, last) in hash.iter_mut().zip(heads) {
                if last > 0 {
                    *head = stream(last as usize - 1) as u16;
                }
            }
            let mut own = spare();
            own.hash.copy_from_slice(&*hash);
            others.push(own);
        }
        let empty = spare();
        let held = &self.held;
        let jobs = std::iter::once(std::mem::replace(parser, empty)).chain(others);
        let jobs: Vec<(usize, Parser)> = (0..).zip(jobs).collect();
        let parsed: Vec<(Parser, Tokens)> = jobs
            .into_par_iter()
            .map(|(k, mut own)| {
                let mut tokens = Tokens::default();
                tokens.all.reserve_exact(PART / 2);
                if k > 0 {
                    own.pass(stream(warm(k)), &held[warm(k)..begin(k)]);
                }
                let mut data = &held[begin(k) + own.ahead..];
                own.parse_lazy(&mut data, false, PART as u64, &mut tokens);
                (own, tokens)
            })
            .collect();
        // One after the other: where each part's parser meets the next one's.
        let mut teller = Teller {
            block,
            full: Vec::new(),
            at: at - pending,
        };
        let mut parsed = parsed.into_iter();
        let Some((mut truth, tokens)) = parsed.next() else {
            return;
        };
        teller.tell(&tokens.all);
        for (k, (own, tokens)) in (1..).zip(parsed) {
            let place = |p: &Parser| base + p.at.wrapping_sub(at as u32) as usize;
            let mut walk = Walk {
                tokens: &tokens.all,
                place: begin(k),
            };
            let mut more = Tokens::default();
            let met = loop {
                let here = place(&truth);
                if truth.saved.1 == 0 && walk.stands_at(here) {
                    break true;
                }
                if here >= begin(k + 1) {
                    break false;
                }
                let mut data = &held[here + truth.ahead..];
                truth.parse_lazy(&mut data, false, 1, &mut more);
            };
            teller.tell(&more.all);
            if met {
                teller.tell(walk.tokens);
                self.spare.push(std::mem::replace(&mut truth, own));
            } else {
                self.spare.push(own);
            }
        }
        let full = teller.full;
        let window = |begins: u32, n: usize| {
            let from = base.wrapping_add_signed(begins.wrapping_sub(at as u32) as i32 as isize);
            [&held[from..from + n], &[][..]]
        };
        let coded: Vec<(Full, Vec<u8>)> = full
            .into_par_iter()
            .map(|mut full| {
                let mut coded = Vec::new();
                full.block.code(&mut coded);
                (full, coded)
            })
            .collect();
        for (full, coded) in coded {
            full.join(&coded, &mut block.bits, window, out);
        }
        let done = truth.at.wrapping_sub(at as u32);
        self.place += done as usize;
        self.at += u64::from(done);
        self.spare.push(std::mem::replace(parser, truth));
    }
}

/// Tokens of a part, as far as another parser has not come to them.
struct Walk<'a> {
    tokens: &'a [Token],
    /// Where the first of them begins, with nothing kept back.
    place: usize,
}

impl Walk<'_> {
    /// Goes on until `place` or beyond; whether the part's parser stood there with nothing kept back.
    fn stands_at(&mut self, place: usize) -> bool {
        while self.place < place {
            let step = |t: &Token| t & (ENDS | PENDING) == ENDS;
            let Some(n) = self.tokens.iter().position(step) else {
                return false;
            };
            let (step, rest) = self.tokens.split_at(n + 1);
            self.place += step.iter().map(|&t| length(t)).sum::<usize>();
            self.tokens = rest;
        }
        self.place == place
    }
}

/// A block that is written when all of a round are found.
struct Full {
    block: Block,
    reach: (u32, usize),
}

impl Full {
    /// Writes the block behind those before it: `coded`, or its bytes as they are where that is shorter.
    fn join<'w>(
        &self,
        coded: &[u8],
        bits: &mut Bits,
        window: impl Fn(u32, usize) -> [&'w [u8]; 2],
        out: &mut Vec<u8>,
    ) {
        bits.put(0, 1, out);
        let rest = self.block.bits;
        let written = coded.len() + (bits.n + rest.n) as usize / 8;
        if self.block.expands(written, self.reach) {
            let parts = window(self.block.block_begins, self.block.block_bytes);
            bits.as_they_are(parts, out);
        } else {
            bits.join(coded, rest, out);
        }
    }
}

/// Tells a block the tokens of a stream.
struct Teller<'a> {
    block: &'a mut Block,
    full: Vec<Full>,
    /// The place in the stream after what is told.
    at: u64,
}

impl Teller<'_> {
    fn tell(&mut self, tokens: &[Token]) {
        for &token in tokens {
            let n = length(token);
            if token & IS_MATCH == 0 {
                self.block.literal(token as u8);
            } else {
                let distance = (token >> 8 & 0x7fff) as usize + 1;
                self.block.matched(n, distance);
            }
            self.at += n as u64;
            if token & ENDS != 0 && self.block.full(false) {
                self.end_block(token, n as u64);
            }
        }
    }

    /// Puts the block aside after a step of the parser that ended with `token`, of `n` bytes.
    fn end_block(&mut self, token: Token, n: u64) {
        let pending = u64::from(token & PENDING != 0);
        let at = self.at + pending;
        let step = match token & (IS_MATCH | KEPT) {
            0 => 1,
            IS_MATCH => n,
            _ => n - 1,
        };
        // How far the window reached back when the step began, 258 bytes ahead being in it.
        let behind = (at - step).min((WINDOW - MOST) as u64) + step;
        let behind = behind.min(WINDOW as u64) as usize;
        let mut next = Block::new();
        next.bits = std::mem::take(&mut self.block.bits);
        let bytes = self.block.block_bytes as u32;
        next.block_begins = self.block.block_begins.wrapping_add(bytes);
        self.full.push(Full {
            block: std::mem::replace(self.block, next),
            reach: (at as u32, behind),
        });
    }
}
