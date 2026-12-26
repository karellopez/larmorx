// SPDX-License-Identifier: Apache-2.0 AND BSD-2-Clause
//! The arithmetic coder of JPEG 2000 (ISO/IEC 15444-1, annex C), as OpenJPEG runs it (`mqc.c`).

/// One state of the probability table: the estimate, the states after a less and a more probable symbol, and whether the
/// more probable symbol changes.
struct State {
    qe: u32,
    lps: u8,
    mps: u8,
    switch: bool,
}

const fn s(qe: u32, mps: u8, lps: u8, switch: u8) -> State {
    State {
        qe,
        lps,
        mps,
        switch: switch == 1,
    }
}

/// Table C.2.
const STATES: [State; 47] = [
    s(0x5601, 1, 1, 1),
    s(0x3401, 2, 6, 0),
    s(0x1801, 3, 9, 0),
    s(0x0ac1, 4, 12, 0),
    s(0x0521, 5, 29, 0),
    s(0x0221, 38, 33, 0),
    s(0x5601, 7, 6, 1),
    s(0x5401, 8, 14, 0),
    s(0x4801, 9, 14, 0),
    s(0x3801, 10, 14, 0),
    s(0x3001, 11, 17, 0),
    s(0x2401, 12, 18, 0),
    s(0x1c01, 13, 20, 0),
    s(0x1601, 29, 21, 0),
    s(0x5601, 15, 14, 1),
    s(0x5401, 16, 14, 0),
    s(0x5101, 17, 15, 0),
    s(0x4801, 18, 16, 0),
    s(0x3801, 19, 17, 0),
    s(0x3401, 20, 18, 0),
    s(0x3001, 21, 19, 0),
    s(0x2801, 22, 19, 0),
    s(0x2401, 23, 20, 0),
    s(0x2201, 24, 21, 0),
    s(0x1c01, 25, 22, 0),
    s(0x1801, 26, 23, 0),
    s(0x1601, 27, 24, 0),
    s(0x1401, 28, 25, 0),
    s(0x1201, 29, 26, 0),
    s(0x1101, 30, 27, 0),
    s(0x0ac1, 31, 28, 0),
    s(0x09c1, 32, 29, 0),
    s(0x08a1, 33, 30, 0),
    s(0x0521, 34, 31, 0),
    s(0x0441, 35, 32, 0),
    s(0x02a1, 36, 33, 0),
    s(0x0221, 37, 34, 0),
    s(0x0141, 38, 35, 0),
    s(0x0111, 39, 36, 0),
    s(0x0085, 40, 37, 0),
    s(0x0049, 41, 38, 0),
    s(0x0025, 42, 39, 0),
    s(0x0015, 43, 40, 0),
    s(0x0009, 44, 41, 0),
    s(0x0005, 45, 42, 0),
    s(0x0001, 45, 43, 0),
    s(0x5601, 46, 46, 0),
];

/// The contexts: zero coding 0 to 8, sign 9 to 13, refinement 14 to 16, run length, uniform.
pub(super) const RUN: usize = 17;
pub(super) const UNIFORM: usize = 18;

/// The state and the more probable symbol of each context.
#[derive(Clone, Copy)]
pub(super) struct Contexts([u8; 19]);

/// A state of the table with its more probable symbol: the estimate, and the numbers of the pairs that follow. The number of a
/// pair is twice the state's and the symbol.
#[derive(Clone, Copy)]
struct Pair {
    qe: u32,
    more: u8,
    less: u8,
}

/// (128 of them, so that a number below 128 needs no test; the last ones are never met.)
const PAIRS: [Pair; 128] = {
    let mut t = [Pair {
        qe: 0,
        more: 0,
        less: 0,
    }; 128];
    let mut k = 0;
    while k < 2 * STATES.len() {
        let (s, symbol) = (&STATES[k / 2], k as u8 & 1);
        t[k] = Pair {
            qe: s.qe,
            more: s.mps * 2 + symbol,
            less: s.lps * 2 + (symbol ^ s.switch as u8),
        };
        k += 1;
    }
    t
};

impl Contexts {
    /// Table D.7.
    pub fn new() -> Self {
        let mut c = [0; 19];
        c[0] = 2 * 4;
        c[RUN] = 2 * 3;
        c[UNIFORM] = 2 * 46;
        Contexts(c)
    }

    /// The pair a context is in, and its more probable symbol.
    #[inline]
    fn pair(&self, k: usize) -> (&'static Pair, bool) {
        let n = self.0[k];
        (&PAIRS[usize::from(n & 127)], n & 1 == 1)
    }
}

/// The decoder of one codeword segment; past its end it reads bytes `0xff`.
pub(super) struct Decoder<'a> {
    data: &'a [u8],
    at: usize,
    a: u32,
    c: u32,
    left: u32,
}

impl<'a> Decoder<'a> {
    pub fn new(data: &'a [u8]) -> Self {
        let mut d = Decoder {
            data,
            at: 0,
            a: 0x8000,
            c: 0,
            left: 0,
        };
        d.c = d.byte(0) << 16;
        d.next();
        d.c <<= 7;
        d.left -= 7;
        d
    }

    fn byte(&self, at: usize) -> u32 {
        self.data.get(at).map_or(0xff, |b| u32::from(*b))
    }

    fn next(&mut self) {
        let b = self.byte(self.at + 1);
        if self.byte(self.at) == 0xff {
            if b > 0x8f {
                self.c += 0xff00;
                self.left = 8;
            } else {
                self.at += 1;
                self.c += b << 9;
                self.left = 7;
            }
        } else {
            self.at += 1;
            self.c += b << 8;
            self.left = 8;
        }
    }

    #[inline]
    pub fn bit(&mut self, contexts: &mut Contexts, k: usize) -> bool {
        let (pair, mut d) = contexts.pair(k);
        let qe = pair.qe;
        self.a -= qe;
        if self.c >> 16 < qe {
            if self.a < qe {
                contexts.0[k] = pair.more;
            } else {
                d = !d;
                contexts.0[k] = pair.less;
            }
            self.a = qe;
        } else {
            self.c -= qe << 16;
            if self.a & 0x8000 != 0 {
                return d;
            }
            if self.a < qe {
                d = !d;
                contexts.0[k] = pair.less;
            } else {
                contexts.0[k] = pair.more;
            }
        }
        // Shifted until the interval's highest bit stands at 0x8000 again.
        let mut n = self.a.leading_zeros() - 16;
        loop {
            if self.left == 0 {
                self.next();
            }
            let now = n.min(self.left);
            self.a <<= now;
            self.c <<= now;
            self.left -= now;
            n -= now;
            if n == 0 {
                return d;
            }
        }
    }
}

/// The bits of a segment that is not coded (the bypass mode), a bit of stuffing after a byte `0xff`.
pub(super) struct Raw<'a> {
    data: &'a [u8],
    at: usize,
    c: u32,
    left: u32,
}

impl<'a> Raw<'a> {
    pub fn new(data: &'a [u8]) -> Self {
        Raw {
            data,
            at: 0,
            c: 0,
            left: 0,
        }
    }

    pub fn bit(&mut self) -> bool {
        if self.left == 0 {
            let b = self.data.get(self.at).map_or(0xff, |b| u32::from(*b));
            if self.c == 0xff && b > 0x8f {
                self.left = 8;
            } else {
                self.left = if self.c == 0xff { 7 } else { 8 };
                self.c = b;
                self.at += 1;
            }
        }
        self.left -= 1;
        self.c >> self.left & 1 == 1
    }
}

/// The coder of one codeword segment (C.2).
pub(super) struct Encoder {
    /// The bytes after one of no meaning, which a carry never reaches.
    out: Vec<u8>,
    a: u32,
    c: u32,
    left: u32,
}

impl Encoder {
    pub fn new() -> Self {
        Encoder {
            out: vec![0],
            a: 0x8000,
            c: 0,
            left: 12,
        }
    }

    fn byte(&mut self) {
        let last = self.out.len() - 1;
        if self.out[last] != 0xff && self.c & 0x0800_0000 != 0 {
            self.out[last] += 1;
            self.c &= 0x07ff_ffff;
        }
        let bits = if self.out[last] == 0xff { 7 } else { 8 };
        let shift = 27 - bits;
        self.out.push((self.c >> shift) as u8);
        self.c &= (1 << shift) - 1;
        self.left = bits;
    }

    #[inline]
    pub fn bit(&mut self, contexts: &mut Contexts, k: usize, bit: bool) {
        let (pair, more) = contexts.pair(k);
        let qe = pair.qe;
        self.a -= qe;
        if bit == more {
            if self.a & 0x8000 != 0 {
                self.c += qe;
                return;
            }
            if self.a < qe {
                self.a = qe;
            } else {
                self.c += qe;
            }
            contexts.0[k] = pair.more;
        } else {
            if self.a < qe {
                self.c += qe;
            } else {
                self.a = qe;
            }
            contexts.0[k] = pair.less;
        }
        let mut n = self.a.leading_zeros() - 16;
        while n > 0 {
            let now = n.min(self.left);
            self.a <<= now;
            self.c <<= now;
            self.left -= now;
            n -= now;
            if self.left == 0 {
                self.byte();
            }
        }
    }

    /// `opj_mqc_numbytes`: the bytes before the one being made, or -1.
    pub fn count(&self) -> i64 {
        self.out.len() as i64 - 2
    }

    /// The end of the segment: its bytes, never one of ones last.
    pub fn end(mut self) -> Vec<u8> {
        let top = self.c + self.a;
        self.c |= 0xffff;
        if self.c >= top {
            self.c -= 0x8000;
        }
        for _ in 0..2 {
            self.c <<= self.left;
            self.byte();
        }
        if self.out.last() == Some(&0xff) {
            self.out.pop();
        }
        self.out.remove(0);
        self.out
    }
}
