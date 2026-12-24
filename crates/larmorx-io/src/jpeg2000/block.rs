// SPDX-License-Identifier: Apache-2.0 AND BSD-2-Clause
//! The code-blocks of JPEG 2000 (ISO/IEC 15444-1, annex D): the coefficients' bit planes, each in up to three passes
//! (OpenJPEG's `t1.c`).

use super::mq::{Contexts, Decoder, RUN, Raw, UNIFORM};

/// The code-block style's bits.
pub(super) const BYPASS: u8 = 1;
pub(super) const RESET: u8 = 2;
pub(super) const TERMINATE: u8 = 4;
pub(super) const CAUSAL: u8 = 8;
pub(super) const SEGMENTATION: u8 = 32;

/// What is known of a coefficient.
const SIGNIFICANT: u8 = 1;
const NEGATIVE: u8 = 2;
const VISITED: u8 = 4;
const REFINED: u8 = 8;

/// The state of a block being coded or decoded, with a border of one coefficient around it.
pub(super) struct State {
    pub w: usize,
    pub h: usize,
    stride: usize,
    flags: Vec<u8>,
    band: u8,
    causal: bool,
}

impl State {
    pub fn new(w: usize, h: usize, band: u8, style: u8) -> Self {
        State {
            w,
            h,
            stride: w + 2,
            flags: vec![0; (w + 2) * (h + 2)],
            band,
            causal: style & CAUSAL != 0,
        }
    }

    #[inline]
    fn at(&self, x: usize, y: usize) -> usize {
        (y + 1) * self.stride + x + 1
    }

    /// The row below a stripe, which the causal mode does not look at.
    #[inline]
    fn below(&self, y: usize) -> u8 {
        if self.causal && y % 4 == 3 {
            0
        } else {
            u8::MAX
        }
    }

    /// The number of significant neighbours: beside, above and below, diagonal.
    #[inline]
    fn neighbours(&self, p: usize, y: usize) -> (u8, u8, u8) {
        let f = &self.flags;
        let (up, down, below) = (p - self.stride, p + self.stride, self.below(y));
        let one = |i: usize| f[i] & SIGNIFICANT;
        (
            one(p - 1) + one(p + 1),
            one(up) + (one(down) & below),
            one(up - 1) + one(up + 1) + ((one(down - 1) + one(down + 1)) & below),
        )
    }

    /// Table D.1: the context of a coefficient that may become significant.
    #[inline]
    fn zero_context(&self, p: usize, y: usize) -> usize {
        let (mut h, mut v, d) = self.neighbours(p, y);
        if self.band == 3 {
            return match (d, h + v) {
                (0, n) => usize::from(n.min(2)),
                (1, n) => 3 + usize::from(n.min(2)),
                (2, 0) => 6,
                (2, _) => 7,
                _ => 8,
            };
        }
        if self.band == 1 {
            std::mem::swap(&mut h, &mut v);
        }
        match (h, v, d) {
            (2, _, _) => 8,
            (1, 1.., _) => 7,
            (1, 0, 1..) => 6,
            (1, 0, 0) => 5,
            (0, 2, _) => 4,
            (0, 1, _) => 3,
            (0, 0, n) => usize::from(n.min(2)),
            _ => 8,
        }
    }

    /// Tables D.2 and D.3: the context of a sign, and whether the bit is turned over.
    #[inline]
    fn sign_context(&self, p: usize, y: usize) -> (usize, bool) {
        let sign = |i: usize, seen: u8| match self.flags[i] & seen & (SIGNIFICANT | NEGATIVE) {
            SIGNIFICANT => 1i8,
            0 | NEGATIVE => 0,
            _ => -1,
        };
        let all = u8::MAX;
        let h = (sign(p - 1, all) + sign(p + 1, all)).clamp(-1, 1);
        let v = (sign(p - self.stride, all) + sign(p + self.stride, self.below(y))).clamp(-1, 1);
        match (h, v) {
            (1, 1) => (13, false),
            (1, 0) => (12, false),
            (1, _) => (11, false),
            (0, 1) => (10, false),
            (0, 0) => (9, false),
            (0, _) => (10, true),
            (_, 1) => (11, true),
            (_, 0) => (12, true),
            _ => (13, true),
        }
    }

    /// Table D.4: the context of one more bit of a significant coefficient.
    #[inline]
    fn refinement_context(&self, p: usize, y: usize) -> usize {
        if self.flags[p] & REFINED != 0 {
            return 16;
        }
        let (h, v, d) = self.neighbours(p, y);
        if h + v + d > 0 { 15 } else { 14 }
    }

    /// The column of four from `y` holds nothing and has no significant neighbour: one bit may stand for all of it.
    #[inline]
    fn untouched(&self, x: usize, y: usize) -> bool {
        (y..y + 4).all(|j| {
            let p = self.at(x, j);
            self.flags[p] == 0 && self.neighbours(p, j) == (0, 0, 0)
        })
    }
}

/// The positions of a pass: stripes of four rows, column by column.
macro_rules! stripes {
    ($s:expr, $x:ident, $top:ident, $body:block) => {
        for $top in (0..$s.h).step_by(4) {
            for $x in 0..$s.w {
                $body
            }
        }
    };
}

/// One pass's source of bits.
enum Source<'a> {
    Coded(Decoder<'a>),
    Raw(Raw<'a>),
}

/// The coefficients of a block, twice their value (the lowest bit stands for one half).
pub(super) struct Decoding {
    state: State,
    contexts: Contexts,
    pub values: Vec<i32>,
}

impl Decoding {
    fn become_significant(&mut self, p: usize, at: usize, negative: bool, value: i32) {
        self.values[at] = if negative { -value } else { value };
        self.state.flags[p] |= SIGNIFICANT | if negative { NEGATIVE } else { 0 };
    }

    fn sign(&mut self, d: &mut Decoder<'_>, p: usize, y: usize) -> bool {
        let (k, turned) = self.state.sign_context(p, y);
        d.bit(&mut self.contexts, k) ^ turned
    }

    fn significance(&mut self, source: &mut Source<'_>, value: i32) {
        stripes!(self.state, x, top, {
            for y in top..(top + 4).min(self.state.h) {
                let p = self.state.at(x, y);
                let k = self.state.zero_context(p, y);
                if self.state.flags[p] & SIGNIFICANT != 0 || k == 0 {
                    continue;
                }
                let at = y * self.state.w + x;
                match source {
                    Source::Coded(d) => {
                        if d.bit(&mut self.contexts, k) {
                            let negative = self.sign(d, p, y);
                            self.become_significant(p, at, negative, value);
                        }
                    }
                    Source::Raw(r) => {
                        if r.bit() {
                            let negative = r.bit();
                            self.become_significant(p, at, negative, value);
                        }
                    }
                }
                self.state.flags[p] |= VISITED;
            }
        });
    }

    fn refinement(&mut self, source: &mut Source<'_>, half: i32) {
        stripes!(self.state, x, top, {
            for y in top..(top + 4).min(self.state.h) {
                let p = self.state.at(x, y);
                if self.state.flags[p] & (SIGNIFICANT | VISITED) != SIGNIFICANT {
                    continue;
                }
                let bit = match source {
                    Source::Coded(d) => {
                        let k = self.state.refinement_context(p, y);
                        d.bit(&mut self.contexts, k)
                    }
                    Source::Raw(r) => r.bit(),
                };
                let v = &mut self.values[y * self.state.w + x];
                *v += if bit ^ (*v < 0) { half } else { -half };
                self.state.flags[p] |= REFINED;
            }
        });
    }

    fn cleanup(&mut self, d: &mut Decoder<'_>, value: i32, segmentation: bool) {
        stripes!(self.state, x, top, {
            let mut from = top;
            let mut first = false;
            if top + 4 <= self.state.h && self.state.untouched(x, top) {
                if !d.bit(&mut self.contexts, RUN) {
                    continue;
                }
                let high = d.bit(&mut self.contexts, UNIFORM);
                let low = d.bit(&mut self.contexts, UNIFORM);
                from += 2 * usize::from(high) + usize::from(low);
                first = true;
            }
            for y in from..(top + 4).min(self.state.h) {
                let p = self.state.at(x, y);
                if self.state.flags[p] & (SIGNIFICANT | VISITED) == 0 {
                    let known = std::mem::take(&mut first);
                    let k = self.state.zero_context(p, y);
                    if known || d.bit(&mut self.contexts, k) {
                        let negative = self.sign(d, p, y);
                        self.become_significant(p, y * self.state.w + x, negative, value);
                    }
                }
                self.state.flags[p] &= !VISITED;
            }
        });
        if segmentation {
            for _ in 0..4 {
                d.bit(&mut self.contexts, UNIFORM);
            }
        }
    }
}

/// Decodes a block of `w` × `h` coefficients of the band (0 LL, 1 HL, 2 LH, 3 HH): `planes` bit planes, of which the lowest
/// `coded` decide the bypass mode; each segment is its number of passes and its bytes.
pub(super) fn decode(
    (w, h): (usize, usize),
    band: u8,
    style: u8,
    planes: u32,
    coded: u32,
    segments: &[(u32, &[u8])],
) -> Vec<i32> {
    let mut t = Decoding {
        state: State::new(w, h, band, style),
        contexts: Contexts::new(),
        values: vec![0; w * h],
    };
    let mut plane = planes;
    let mut pass = 2;
    for (passes, data) in segments {
        let raw = style & BYPASS != 0 && pass < 2 && plane + 4 <= coded;
        let mut source = if raw {
            Source::Raw(Raw::new(data))
        } else {
            Source::Coded(Decoder::new(data))
        };
        for _ in 0..*passes {
            if plane == 0 {
                break;
            }
            let (one, half) = (1i32 << plane, 1i32 << plane >> 1);
            match (pass, &mut source) {
                (0, s) => t.significance(s, one | half),
                (1, s) => t.refinement(s, half),
                (_, Source::Coded(d)) => t.cleanup(d, one | half, style & SEGMENTATION != 0),
                // A segment of raw bits holds no cleanup pass.
                (_, Source::Raw(_)) => {
                    t.cleanup(&mut Decoder::new(&[]), one | half, false);
                }
            }
            if style & RESET != 0 && !raw {
                t.contexts = Contexts::new();
            }
            pass += 1;
            if pass == 3 {
                pass = 0;
                plane -= 1;
            }
        }
    }
    t.values
}
