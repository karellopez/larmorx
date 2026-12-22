// SPDX-License-Identifier: Apache-2.0
//! A decoder of deflate blocks (RFC 1951) that can begin at any block of a stream: into bytes when the
//! 32 KiB before it are known, or into 16-bit numbers in which 256 + `k` stands for byte `k` of the
//! unknown 32 KiB ([`Unit`]). [`super::pargz`] reads volumes on several threads with it and
//! [`super::tailgz`] a file's last bytes.
//!
//! It takes up to three literals from one table look-up, writes them in one store and copies matches in
//! blocks of 16. What zlib refuses it refuses ([`Step::Bad`]): its callers then leave the file to
//! zlib's own rules.

/// The history a match reaches back into.
pub(super) const WINDOW: usize = 32 * 1024;
/// The input a step wants ahead of a block: its codes' longest description and more. A caller at its file's
/// end puts as many zeros after the last byte.
pub(super) const PADDING: usize = 1024;
/// The values a step may write past the ones it made: the longest match and the last store's excess.
pub(super) const MARGIN: usize = 258 + 32;

/// The bits of the literal and length table's first look-up.
const LIT_BITS: u32 = 11;
/// The bits of the distance table's first look-up.
const DIST_BITS: u32 = 8;
/// The most bits of a code.
const MAX_BITS: usize = 15;

// A literal and length table's entry: bits 0 to 4 the code's length (of all its literals), bits 5 and 6 the
// count of literals (their bytes from bit 8 on), else bit 7 clear: a length (bits 8 to 10 its extra bits,
// from bit 16 on its base), bit 7 set: the block's end, a longer code's table (bits 8 to 11 its bits,
// from bit 16 on its place) or no code. A distance table's: the same without literals (bits 8 to 11 the
// extra bits).
const COUNT_SHIFT: u32 = 5;
const COUNT: u32 = 3 << COUNT_SHIFT;
const SPECIAL: u32 = 0x80;
const END: u32 = SPECIAL | 0x8000;
const NONE: u32 = SPECIAL | 0x4000;

/// A decoded value: a byte, or a number that also names the unknown bytes.
pub(super) trait Unit: Copy + Default {
    /// A stored or literal byte.
    fn of(v: u8) -> Self;
    /// The three literals of a table's entry (from its bit 8 on).
    fn literals(e: u32) -> [Self; 4];
}

impl Unit for u8 {
    #[inline(always)]
    fn of(v: u8) -> u8 {
        v
    }
    #[inline(always)]
    fn literals(e: u32) -> [u8; 4] {
        (e >> 8).to_le_bytes()
    }
}

impl Unit for u16 {
    #[inline(always)]
    fn of(v: u8) -> u16 {
        u16::from(v)
    }
    #[inline(always)]
    fn literals(e: u32) -> [u16; 4] {
        [
            (e >> 8 & 255) as u16,
            (e >> 16 & 255) as u16,
            (e >> 24) as u16,
            0,
        ]
    }
}

/// What [`Decoder::run`] stopped at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Step {
    /// A block's end, another one after it.
    Block,
    /// The stream's end.
    End,
    /// More input is wanted.
    Input,
    /// The output is full.
    Room,
    /// Not a deflate stream.
    Bad,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    /// A block's first bit.
    Block,
    /// A stored block's bytes left.
    Stored(usize),
    /// A block of codes.
    Codes,
}

/// The decoder: its place in the input, and the codes of its block.
pub(super) struct Decoder {
    /// The next bit of the input.
    at: usize,
    stage: Stage,
    last: bool,
    lit: Vec<u32>,
    dist: Vec<u32>,
    /// Whether the tables are the fixed codes'.
    fixed: bool,
}

/// The base and extra bits of the length codes 257 to 285, and of the distance codes.
const LENGTHS: [(u16, u8); 29] = {
    let mut t = [(0u16, 0u8); 29];
    let (mut i, mut base) = (0, 3u16);
    while i < 28 {
        let extra = if i < 8 { 0 } else { (i as u8 - 4) / 4 };
        t[i] = (base, extra);
        base += 1 << extra;
        i += 1;
    }
    t[28] = (258, 0);
    t
};
const DISTANCES: [(u16, u8); 30] = {
    let mut t = [(0u16, 0u8); 30];
    let (mut i, mut base) = (0, 1u32);
    while i < 30 {
        let extra = if i < 4 { 0 } else { (i as u8 - 2) / 2 };
        t[i] = (base as u16, extra);
        base += 1 << extra;
        i += 1;
    }
    t
};

/// The order the code-length codes' lengths come in.
const ORDER: [usize; 19] = [
    16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
];

/// The room four code lengths of three bits take, in parts of 128 (a code is complete at 128).
const TAKEN: [u16; 4096] = {
    let mut t = [0u16; 4096];
    let mut i = 0;
    while i < 4096 {
        let mut k = 0;
        while k < 4 {
            let l = i >> (3 * k) & 7;
            if l > 0 {
                t[i] += 128 >> l;
            }
            k += 1;
        }
        i += 1;
    }
    t
};

/// The input's bits from the bit `at` on, 57 of them at least; zeros past its end.
#[inline(always)]
fn bits_at(b: &[u8], at: usize) -> u64 {
    let i = at / 8;
    let w = match b.get(i..i + 8) {
        Some(w) => u64::from_le_bytes(w.try_into().expect("8 bytes")),
        None => {
            let mut w = [0; 8];
            let rest = b.get(i..).unwrap_or_default();
            w[..rest.len()].copy_from_slice(rest);
            u64::from_le_bytes(w)
        }
    };
    w >> (at % 8)
}

/// A code's entries in the table of `first` bits from the lengths of its symbols; longer codes in tables
/// after it. `false` for lengths that are no code (too many, or too few but for one code of one bit).
fn build(lens: &[u8], first: u32, table: &mut Vec<u32>, entry: impl Fn(usize) -> u32) -> bool {
    let mut count = [0u16; MAX_BITS + 1];
    for &l in lens {
        count[usize::from(l)] += 1;
    }
    count[0] = 0;
    let size = 1usize << first;
    table.clear();
    let mut left = 1i32;
    let mut next = [0u32; MAX_BITS + 2];
    let mut code = 0u32;
    let mut longest = 0;
    for l in 1..=MAX_BITS {
        left = (left << 1) - i32::from(count[l]);
        if left < 0 {
            return false;
        }
        next[l] = code;
        code = (code + u32::from(count[l])) << 1;
        if count[l] > 0 {
            longest = l;
        }
    }
    if left > 0 && longest > 1 {
        return false;
    }
    table.resize(size, NONE);
    let sub_bits = (longest as u32).saturating_sub(first);
    for (symbol, &l) in lens.iter().enumerate() {
        if l == 0 {
            continue;
        }
        let l32 = u32::from(l);
        let c = next[usize::from(l)];
        next[usize::from(l)] += 1;
        // the code's bits come first to last from the lowest bit of the input
        let c = (c.reverse_bits() >> (32 - l32)) as usize;
        let e = entry(symbol);
        if l32 <= first {
            for t in table[c..size].iter_mut().step_by(1 << l) {
                *t = e | l32;
            }
        } else {
            let head = c & (size - 1);
            if table[head] == NONE {
                let at = table.len();
                table.resize(at + (1 << sub_bits), NONE);
                table[head] = SPECIAL | sub_bits << 8 | (at as u32) << 16 | first;
            }
            let at = (table[head] >> 16) as usize;
            let rest = l32 - first;
            for t in table[at + (c >> first)..at + (1 << sub_bits)]
                .iter_mut()
                .step_by(1 << rest)
            {
                *t = e | rest;
            }
        }
    }
    true
}

/// The literals that follow one another within the first look-up's bits joined in one entry; `lens` are the
/// lengths of their codes.
fn join_literals(table: &mut [u32], lens: &[u8]) {
    const ONE: u32 = 1 << COUNT_SHIFT;
    let shortest = lens.iter().map(|&l| u32::from(l.wrapping_sub(1))).min();
    // the longest code another one can follow
    let Some(longest) = shortest.and_then(|s| LIT_BITS.checked_sub(s + 1)) else {
        return;
    };
    if longest < LIT_BITS - longest {
        return;
    }
    let single: [u32; 1 << LIT_BITS] = table[..1 << LIT_BITS].try_into().expect("the size");
    for (i, t) in table[..1 << LIT_BITS].iter_mut().enumerate() {
        let a = single[i];
        if a & COUNT == 0 {
            continue;
        }
        let la = a & 31;
        if la > longest {
            continue;
        }
        let b = single[i >> la];
        let lb = b & 31;
        if b & COUNT == 0 || la + lb > LIT_BITS {
            continue;
        }
        let two = (a & 0xff00) | (b & 0xff00) << 8;
        let c = single[i >> (la + lb)];
        let lc = c & 31;
        *t = if c & COUNT == 0 || la + lb + lc > LIT_BITS {
            two | (2 * ONE) | (la + lb)
        } else {
            two | (c & 0xff00) << 16 | (3 * ONE) | (la + lb + lc)
        };
    }
}

fn literal_entry(s: usize) -> u32 {
    match s {
        0..=255 => (s as u32) << 8 | 1 << COUNT_SHIFT,
        256 => END,
        257..=285 => {
            let (base, extra) = LENGTHS[s - 257];
            u32::from(base) << 16 | u32::from(extra) << 8
        }
        _ => NONE,
    }
}

fn distance_entry(s: usize) -> u32 {
    match DISTANCES.get(s) {
        Some(&(base, extra)) => u32::from(base) << 16 | u32::from(extra) << 8,
        None => NONE,
    }
}

impl Decoder {
    pub(super) fn new() -> Decoder {
        Decoder {
            at: 0,
            stage: Stage::Block,
            last: false,
            lit: Vec::new(),
            dist: Vec::new(),
            fixed: false,
        }
    }

    /// A block begins at the input's bit `at`.
    pub(super) fn begin(&mut self, at: usize) {
        (self.at, self.stage, self.last) = (at, Stage::Block, false);
    }

    /// The next bit.
    pub(super) fn at(&self) -> usize {
        self.at
    }

    /// The input was cut at its byte `n`: the bits counted from there.
    pub(super) fn drop_input(&mut self, n: usize) {
        self.at -= 8 * n;
    }

    /// Whether a block that is not the last one, with codes of its own, all of them whole, begins at the bit
    /// `at`. The answer depends on the bits alone.
    pub(super) fn begins(&mut self, b: &[u8], at: usize) -> bool {
        let head = bits_at(b, at);
        if head & 7 != 4 || head >> 3 & 31 > 29 || head >> 8 & 31 > 29 || !whole_lengths(b, at) {
            return false;
        }
        let mut place = at + 3;
        self.fixed = false;
        self.codes_of(b, &mut place)
    }

    /// The first bit from `from` on and before `to` where [`Decoder::begins`] holds.
    pub(super) fn first(&mut self, b: &[u8], from: usize, to: usize) -> Option<usize> {
        // the places of 48 bits at a time whose first 13 bits can be: not the last block, codes of its own, at
        // most 286 and 30 of them
        const STEP: usize = 48;
        let mut base = from - from % 8;
        while base < to {
            let w = bits_at(b, base);
            let mut can = !w & !(w >> 1) & w >> 2;
            can &= !(w >> 4 & w >> 5 & w >> 6 & w >> 7);
            can &= !(w >> 9 & w >> 10 & w >> 11 & w >> 12);
            can &= (1 << STEP) - 1;
            if base < from {
                can &= u64::MAX << (from - base);
            }
            while can != 0 {
                let at = base + can.trailing_zeros() as usize;
                can &= can - 1;
                if at >= to {
                    return None;
                }
                if whole_lengths(b, at) && self.begins(b, at) {
                    return Some(at);
                }
            }
            base += STEP;
        }
        None
    }

    /// Decodes from where it stopped into `out` from `made` on; what stands before `made`, from `oldest` on, is
    /// the history. It stops at every block's end ([`Step::Block`]).
    pub(super) fn run<T: Unit>(
        &mut self,
        b: &[u8],
        out: &mut [T],
        made: &mut usize,
        oldest: usize,
    ) -> Step {
        loop {
            match self.stage {
                Stage::Block => {
                    if self.at / 8 + PADDING > b.len() {
                        return Step::Input;
                    }
                    if !self.block(b) {
                        return Step::Bad;
                    }
                }
                Stage::Stored(left) => {
                    let from = self.at / 8;
                    let n = left.min(b.len().saturating_sub(from));
                    let n = n.min(out.len() - *made);
                    for (o, &v) in out[*made..*made + n].iter_mut().zip(&b[from..from + n]) {
                        *o = T::of(v);
                    }
                    self.at += 8 * n;
                    *made += n;
                    if n < left {
                        self.stage = Stage::Stored(left - n);
                        return if *made == out.len() {
                            Step::Room
                        } else {
                            Step::Input
                        };
                    }
                    return self.block_done();
                }
                Stage::Codes => {
                    let step = self.symbols(b, out, made, oldest);
                    if step == Step::Block {
                        return self.block_done();
                    }
                    return step;
                }
            }
        }
    }

    fn block_done(&mut self) -> Step {
        self.stage = Stage::Block;
        if self.last { Step::End } else { Step::Block }
    }

    /// A block's first bits and codes.
    fn block(&mut self, b: &[u8]) -> bool {
        let head = bits_at(b, self.at);
        let mut at = self.at + 3;
        self.last = head & 1 == 1;
        match head >> 1 & 3 {
            0 => {
                at = at.next_multiple_of(8);
                let n = bits_at(b, at);
                if n & 0xffff != !(n >> 16) & 0xffff {
                    return false;
                }
                at += 32;
                self.stage = Stage::Stored((n & 0xffff) as usize);
            }
            1 => {
                if !self.fixed {
                    let mut lens = [8u8; 288];
                    lens[144..256].fill(9);
                    lens[256..280].fill(7);
                    build(&lens, LIT_BITS, &mut self.lit, literal_entry);
                    join_literals(&mut self.lit, &lens[..256]);
                    build(&[5; 32], DIST_BITS, &mut self.dist, distance_entry);
                    self.fixed = true;
                }
                self.stage = Stage::Codes;
            }
            2 => {
                self.fixed = false;
                if !self.codes_of(b, &mut at) {
                    return false;
                }
                self.stage = Stage::Codes;
            }
            _ => return false,
        }
        self.at = at;
        true
    }

    /// A block's own codes from their description at `at`.
    fn codes_of(&mut self, b: &[u8], at: &mut usize) -> bool {
        let mut take = |n: u32| {
            let v = bits_at(b, *at) & ((1 << n) - 1);
            *at += n as usize;
            v as usize
        };
        let (nlen, ndist, ncode) = (take(5) + 257, take(5) + 1, take(4) + 4);
        if nlen > 286 || ndist > 30 {
            return false;
        }
        let mut lens = [0u8; 19];
        for &k in ORDER.iter().take(ncode) {
            lens[k] = take(3) as u8;
        }
        let mut table = std::mem::take(&mut self.dist);
        // zlib refuses an incomplete code here even when it is one code of one bit
        let used = lens.iter().filter(|&&l| l > 0).count();
        let mut ok = used >= 2 && build(&lens, 7, &mut table, |s| (s as u32) << 16);
        let mut lens = [0u8; 286 + 30 + 138];
        let mut n = 0;
        while ok && n < nlen + ndist {
            let e = table[(bits_at(b, *at) & 127) as usize];
            *at += (e & 31) as usize;
            let mut more = |n: u32| {
                let v = bits_at(b, *at) & ((1 << n) - 1);
                *at += n as usize;
                v as usize
            };
            let (value, times) = match e >> 16 {
                _ if e & SPECIAL != 0 => (0, 0),
                16 if n == 0 => (0, 0),
                16 => (lens[n - 1], 3 + more(2)),
                17 => (0, 3 + more(3)),
                18 => (0, 11 + more(7)),
                l => (l as u8, 1),
            };
            ok = times > 0;
            lens[n..n + times].fill(value);
            n += times;
        }
        ok = ok
            && n == nlen + ndist
            && lens[256] > 0
            && build(&lens[..nlen], LIT_BITS, &mut self.lit, literal_entry)
            && build(&lens[nlen..n], DIST_BITS, &mut table, distance_entry);
        if ok {
            join_literals(&mut self.lit, &lens[..256]);
        }
        self.dist = table;
        ok
    }

    /// The bit buffer topped up to 56 bits at least.
    #[inline(always)]
    fn top_up(input: &[u8], pos: &mut usize, bits: &mut u64, nbits: &mut u32) {
        let w = u64::from_le_bytes(input[*pos..*pos + 8].try_into().expect("8 bytes"));
        *bits |= w << *nbits;
        *pos += ((63 - *nbits) >> 3) as usize;
        *nbits |= 56;
    }

    /// A block's symbols: until its end ([`Step::Block`]), the input's or the output's.
    fn symbols<T: Unit>(
        &mut self,
        input: &[u8],
        out: &mut [T],
        made: &mut usize,
        oldest: usize,
    ) -> Step {
        let (Some(lit), Some(dist)) = (
            self.lit.first_chunk::<{ 1 << LIT_BITS }>(),
            self.dist.first_chunk::<{ 1 << DIST_BITS }>(),
        ) else {
            return Step::Bad;
        };
        let (lit_all, dist_all) = (&self.lit[..], &self.dist[..]);
        let limit = out.len().saturating_sub(MARGIN);
        let Some(safe) = input.len().checked_sub(16) else {
            return Step::Input;
        };
        let mut o = *made;
        let (mut pos, mut bits, mut nbits) = (self.at / 8, 0u64, 0u32);
        if pos > safe {
            return Step::Input;
        }
        Self::top_up(input, &mut pos, &mut bits, &mut nbits);
        bits >>= self.at % 8;
        nbits -= (self.at % 8) as u32;
        let mut step = Step::Room;
        'symbols: while o < limit {
            if pos > safe {
                step = Step::Input;
                break;
            }
            Self::top_up(input, &mut pos, &mut bits, &mut nbits);
            let mut e = lit[bits as usize & ((1 << LIT_BITS) - 1)];
            // up to three look-ups of literals (33 bits), then the symbol that is none
            for k in 0..3 {
                if e & COUNT == 0 {
                    break;
                }
                out[o..o + 4].copy_from_slice(&T::literals(e));
                o += ((e & COUNT) >> COUNT_SHIFT) as usize;
                bits >>= e & 31;
                nbits -= e & 31;
                if k == 2 {
                    continue 'symbols;
                }
                e = lit[bits as usize & ((1 << LIT_BITS) - 1)];
            }
            if e & SPECIAL != 0 {
                if e & NONE == NONE {
                    step = Step::Bad;
                    break;
                }
                if e & END != END {
                    // a longer code
                    bits >>= LIT_BITS;
                    nbits -= LIT_BITS;
                    let n = (e >> 8) & 15;
                    e = lit_all[(e >> 16) as usize + (bits as usize & ((1 << n) - 1))];
                }
                if e & COUNT != 0 {
                    bits >>= e & 31;
                    nbits -= e & 31;
                    out[o] = T::of((e >> 8) as u8);
                    o += 1;
                    continue;
                }
                if e & SPECIAL != 0 {
                    if e & NONE == NONE {
                        step = Step::Bad;
                        break;
                    }
                    nbits -= e & 31;
                    step = Step::Block;
                    break;
                }
            }
            // a match: its length, then its distance
            bits >>= e & 31;
            let extra = (e >> 8) & 7;
            let len = (e >> 16) as usize + (bits as usize & ((1 << extra) - 1));
            bits >>= extra;
            nbits -= (e & 31) + extra;
            Self::top_up(input, &mut pos, &mut bits, &mut nbits);
            let mut e = dist[bits as usize & ((1 << DIST_BITS) - 1)];
            if e & SPECIAL != 0 {
                if e & NONE == NONE {
                    step = Step::Bad;
                    break;
                }
                bits >>= DIST_BITS;
                nbits -= DIST_BITS;
                let n = (e >> 8) & 15;
                e = dist_all[(e >> 16) as usize + (bits as usize & ((1 << n) - 1))];
                if e & SPECIAL != 0 {
                    step = Step::Bad;
                    break;
                }
            }
            bits >>= e & 31;
            let extra = (e >> 8) & 15;
            let back = (e >> 16) as usize + (bits as usize & ((1 << extra) - 1));
            bits >>= extra;
            nbits -= (e & 31) + extra;
            if back > o - oldest {
                step = Step::Bad;
                break;
            }
            copy_match(out, o, back, len);
            o += len;
        }
        self.at = 8 * pos - nbits as usize;
        *made = o;
        step
    }
}

/// Whether the lengths of a block's code-length codes, whose block would begin at `at`, are a complete code.
#[inline(always)]
fn whole_lengths(b: &[u8], at: usize) -> bool {
    let w = bits_at(b, at + 13);
    let n = (w & 15) as u32 + 4;
    // the count and 17 lengths are in the bits read
    let lens = if n <= 17 { w >> 4 } else { bits_at(b, at + 17) };
    let lens = lens & ((1u64 << (3 * n)) - 1);
    let four = |k: u32| TAKEN[(lens >> (12 * k) & 4095) as usize];
    four(0) + four(1) + four(2) + four(3) + four(4) == 128
}

/// `len` values from `back` before `o` written at `o` (some values after them may be written too).
#[inline(always)]
fn copy_match<T: Unit>(out: &mut [T], o: usize, back: usize, len: usize) {
    let (mut from, mut to) = (o - back, o);
    let end = o + len;
    if back >= 16 {
        while to < end {
            let w: [T; 16] = out[from..from + 16].try_into().expect("16 values");
            out[to..to + 16].copy_from_slice(&w);
            from += 16;
            to += 16;
        }
        return;
    }
    if back == 1 {
        let v = out[from];
        out[to..end].fill(v);
        return;
    }
    // a short pattern: its first copies one value at a time until 16 values repeat it
    let grown = (16usize.div_ceil(back) * back).min(len);
    for _ in 0..grown {
        out[to] = out[from];
        from += 1;
        to += 1;
    }
    from = o - back;
    while to < end {
        // `to - from` is a multiple of the pattern of 16 values or more
        let w: [T; 16] = out[from..from + 16].try_into().expect("16 values");
        out[to..to + 16].copy_from_slice(&w);
        from += 16;
        to += 16;
    }
}
