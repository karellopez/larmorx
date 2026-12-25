// SPDX-License-Identifier: Apache-2.0 AND BSD-2-Clause
//! The code-blocks of JPEG 2000 (ISO/IEC 15444-1, annex D): the coefficients' bit planes, each in up to three passes
//! (OpenJPEG's `t1.c`).

use super::mq::{Contexts, Decoder, Encoder, RUN, Raw, UNIFORM};

/// The code-block style's bits.
pub(super) const BYPASS: u8 = 1;
pub(super) const RESET: u8 = 2;
pub(super) const TERMINATE: u8 = 4;
pub(super) const CAUSAL: u8 = 8;
pub(super) const SEGMENTATION: u8 = 32;

/// What is known of a coefficient: the significant neighbours (above, below, right, left, then the diagonal ones), the signs
/// of the first four, and its own state.
const ABOVE: u16 = 1;
const BELOW: u16 = 2;
const RIGHT: u16 = 4;
const LEFT: u16 = 8;
const ABOVE_RIGHT: u16 = 16;
const ABOVE_LEFT: u16 = 32;
const BELOW_RIGHT: u16 = 64;
const BELOW_LEFT: u16 = 128;
const AROUND: u16 = 255;
/// From a neighbour's bit to that of its sign.
const SIGN: u32 = 8;
const SIGNIFICANT: u16 = 1 << 12;
const VISITED: u16 = 1 << 13;
const REFINED: u16 = 1 << 14;

/// Table D.1: the context of a coefficient that may become significant, by its neighbours.
const fn zero_context(band: u8, around: u16) -> u8 {
    let (mut h, mut v, mut d) = (0, 0, 0);
    let mut k = 0;
    while k < 8 {
        let one = (around >> k & 1) as u8;
        match k {
            0 | 1 => v += one,
            2 | 3 => h += one,
            _ => d += one,
        }
        k += 1;
    }
    if band == 1 {
        (h, v) = (v, h);
    }
    if band == 3 {
        let n = if h + v > 2 { 2 } else { h + v };
        return match d {
            0 => n,
            1 => 3 + n,
            2 => 6 + if n > 1 { 1 } else { n },
            _ => 8,
        };
    }
    match (h, v, d) {
        (2, _, _) => 8,
        (1, 0, 0) => 5,
        (1, 0, _) => 6,
        (1, _, _) => 7,
        (_, 2, _) => 4,
        (_, 1, _) => 3,
        (_, _, 0 | 1) => d,
        _ => 2,
    }
}

const ZERO: [[u8; 256]; 4] = {
    let mut t = [[0; 256]; 4];
    let mut band = 0;
    while band < 4 {
        let mut k = 0;
        while k < 256 {
            t[band][k] = zero_context(band as u8, k as u16);
            k += 1;
        }
        band += 1;
    }
    t
};

/// Tables D.2 and D.3: the context of a sign and whether the bit is turned over (16), by the first four neighbours and
/// their signs.
const SIGNS: [u8; 256] = {
    let mut t = [0; 256];
    let mut k = 0;
    while k < 256 {
        let mut sum = [0i8; 2];
        let mut n = 0;
        while n < 4 {
            if k >> n & 1 == 1 {
                // Above and below, then right and left.
                sum[n / 2] += if k >> (n + 4) & 1 == 1 { -1 } else { 1 };
            }
            n += 1;
        }
        let (v, h) = (sum[0].signum(), sum[1].signum());
        t[k] = match (h, v) {
            (1, 1) => 13,
            (1, 0) => 12,
            (1, _) => 11,
            (0, 1) => 10,
            (0, 0) => 9,
            (0, _) => 10 | 16,
            (_, 1) => 11 | 16,
            (_, 0) => 12 | 16,
            _ => 13 | 16,
        };
        k += 1;
    }
    t
};

/// The state of a block being coded or decoded, with a border around it, column by column: the passes go down the columns of
/// a stripe, whose four states are one 64-bit word.
pub(super) struct State {
    pub w: usize,
    pub h: usize,
    stride: usize,
    flags: Vec<u16>,
    zero: &'static [u8; 256],
    causal: bool,
}

impl State {
    pub fn new(w: usize, h: usize, band: u8, style: u8) -> Self {
        State {
            w,
            h,
            stride: h + 6,
            flags: vec![0; (w + 2) * (h + 6)],
            zero: &ZERO[usize::from(band & 3)],
            causal: style & CAUSAL != 0,
        }
    }

    #[inline]
    fn at(&self, x: usize, y: usize) -> usize {
        (x + 1) * self.stride + y + 1
    }

    /// The bits any of the four states from `p` down has.
    #[inline]
    fn any(&self, p: usize, bits: u16) -> bool {
        let four: [u16; 4] = self.flags[p..p + 4].try_into().expect("four");
        bytemuck::cast::<[u16; 4], u64>(four) & bytemuck::cast::<[u16; 4], u64>([bits; 4]) != 0
    }

    #[inline]
    fn zero_context(&self, p: usize) -> usize {
        usize::from(self.zero[usize::from(self.flags[p] & AROUND)])
    }

    #[inline]
    fn sign_context(&self, p: usize) -> (usize, bool) {
        let f = self.flags[p];
        let v = SIGNS[usize::from(f & 15 | f >> (SIGN - 4) & 0xf0)];
        (usize::from(v & 15), v & 16 != 0)
    }

    /// Table D.4: the context of one more bit of a significant coefficient.
    #[inline]
    fn refinement_context(&self, p: usize) -> usize {
        match self.flags[p] {
            f if f & REFINED != 0 => 16,
            f if f & AROUND != 0 => 15,
            _ => 14,
        }
    }

    /// The column of four at `p` holds nothing and has no significant neighbour: one bit may stand for all of it.
    #[inline]
    fn untouched(&self, p: usize) -> bool {
        !self.any(p, u16::MAX)
    }

    /// Tells the neighbours; in the causal mode not those of the stripe above.
    fn become_significant(&mut self, p: usize, y: usize, negative: bool) {
        let (s, f) = (self.stride, &mut self.flags);
        let beside = |bit: u16| bit | if negative { bit << SIGN } else { 0 };
        f[p] |= SIGNIFICANT;
        f[p - s] |= beside(RIGHT);
        f[p + s] |= beside(LEFT);
        f[p + 1] |= beside(ABOVE);
        f[p - s + 1] |= ABOVE_RIGHT;
        f[p + s + 1] |= ABOVE_LEFT;
        if !(self.causal && y.is_multiple_of(4)) {
            f[p - 1] |= beside(BELOW);
            f[p - s - 1] |= BELOW_RIGHT;
            f[p + s - 1] |= BELOW_LEFT;
        }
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

/// Bits read one by one: coded in their contexts, or raw.
trait Symbols {
    fn symbol(&mut self, contexts: &mut Contexts, context: usize) -> bool;
    /// Whether a coefficient is negative; a coded sign is `turned` over in some contexts.
    fn sign(&mut self, contexts: &mut Contexts, context: usize, turned: bool) -> bool;
}

impl Symbols for Decoder<'_> {
    #[inline]
    fn symbol(&mut self, contexts: &mut Contexts, context: usize) -> bool {
        self.bit(contexts, context)
    }

    #[inline]
    fn sign(&mut self, contexts: &mut Contexts, context: usize, turned: bool) -> bool {
        self.bit(contexts, context) ^ turned
    }
}

impl Symbols for Raw<'_> {
    #[inline]
    fn symbol(&mut self, _: &mut Contexts, _: usize) -> bool {
        self.bit()
    }

    #[inline]
    fn sign(&mut self, _: &mut Contexts, _: usize, _: bool) -> bool {
        self.bit()
    }
}

/// The coefficients of a block, twice their value (the lowest bit stands for one half).
pub(super) struct Decoding {
    state: State,
    contexts: Contexts,
    pub values: Vec<i32>,
}

impl Decoding {
    fn become_significant(&mut self, p: usize, (x, y): (usize, usize), negative: bool, value: i32) {
        self.values[y * self.state.w + x] = if negative { -value } else { value };
        self.state.become_significant(p, y, negative);
    }

    fn sign(&mut self, d: &mut Decoder<'_>, p: usize) -> bool {
        let (k, turned) = self.state.sign_context(p);
        d.bit(&mut self.contexts, k) ^ turned
    }

    fn significance(&mut self, source: &mut impl Symbols, value: i32) {
        stripes!(self.state, x, top, {
            let mut p = self.state.at(x, top);
            if !self.state.any(p, AROUND) {
                continue;
            }
            for y in top..(top + 4).min(self.state.h) {
                let f = self.state.flags[p];
                if f & SIGNIFICANT == 0 && f & AROUND != 0 {
                    let k = self.state.zero_context(p);
                    if source.symbol(&mut self.contexts, k) {
                        let (k, turned) = self.state.sign_context(p);
                        let negative = source.sign(&mut self.contexts, k, turned);
                        self.become_significant(p, (x, y), negative, value);
                    }
                    self.state.flags[p] |= VISITED;
                }
                p += 1;
            }
        });
    }

    fn refinement(&mut self, source: &mut impl Symbols, half: i32) {
        stripes!(self.state, x, top, {
            let mut p = self.state.at(x, top);
            if !self.state.any(p, SIGNIFICANT) {
                continue;
            }
            for y in top..(top + 4).min(self.state.h) {
                if self.state.flags[p] & (SIGNIFICANT | VISITED) == SIGNIFICANT {
                    let k = self.state.refinement_context(p);
                    let bit = source.symbol(&mut self.contexts, k);
                    let v = &mut self.values[y * self.state.w + x];
                    *v += if bit ^ (*v < 0) { half } else { -half };
                    self.state.flags[p] |= REFINED;
                }
                p += 1;
            }
        });
    }

    fn cleanup(&mut self, d: &mut Decoder<'_>, value: i32, segmentation: bool) {
        stripes!(self.state, x, top, {
            let mut from = top;
            let mut first = false;
            if top + 4 <= self.state.h && self.state.untouched(self.state.at(x, top)) {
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
                    let k = self.state.zero_context(p);
                    if known || d.bit(&mut self.contexts, k) {
                        let negative = self.sign(d, p);
                        self.become_significant(p, (x, y), negative, value);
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
                (0, Source::Coded(d)) => t.significance(d, one | half),
                (0, Source::Raw(r)) => t.significance(r, one | half),
                (1, Source::Coded(d)) => t.refinement(d, half),
                (1, Source::Raw(r)) => t.refinement(r, half),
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

/// A coded block: its bit planes, the passes a layer takes and their bytes.
pub(super) struct Coded {
    pub planes: u32,
    pub passes: u32,
    pub data: Vec<u8>,
}

/// The distortion a refined coefficient takes away, or nothing (`lut_nmsedec_ref`, `lut_nmsedec_ref0`): `t` from 0 to 2
/// is what is left of it in units of the bit plane.
fn refines(value: u32, plane: u32) -> bool {
    let t = if plane > 0 {
        // Seven bits from the plane down.
        f64::from(((u64::from(value) << 6) >> plane & 127) as u32) / 64.0
    } else {
        f64::from(value & 1)
    };
    let left = (t - 1.0) * (t - 1.0);
    let after = match plane {
        0 => 0.0,
        _ if t >= 1.0 => (t - 1.5) * (t - 1.5),
        _ => (t - 0.5) * (t - 0.5),
    };
    ((left - after) * 64.0 + 0.5).floor() > 0.0
}

/// [`refines`] of the seven bits from the plane down (of the lowest plane: of the last bit).
fn refining() -> &'static [[bool; 128]; 2] {
    static TABLE: std::sync::OnceLock<[[bool; 128]; 2]> = std::sync::OnceLock::new();
    TABLE.get_or_init(|| {
        [
            std::array::from_fn(|v| refines(v as u32 & 1, 0)),
            std::array::from_fn(|v| refines(v as u32, 6)),
        ]
    })
}

/// A block being coded.
struct Coding {
    state: State,
    contexts: Contexts,
    out: Encoder,
    /// Column by column, as the states.
    size: Vec<u32>,
    negative: Vec<bool>,
}

impl Coding {
    /// The sign of a coefficient that becomes significant.
    fn sign(&mut self, p: usize, y: usize) {
        let negative = self.negative[p];
        let (k, turned) = self.state.sign_context(p);
        self.out.bit(&mut self.contexts, k, negative ^ turned);
        self.state.become_significant(p, y, negative);
    }

    /// Each pass says whether it brought precision.
    fn significance(&mut self, plane: u32) -> bool {
        let mut brought = false;
        stripes!(self.state, x, top, {
            let start = self.state.at(x, top);
            if !self.state.any(start, AROUND) {
                continue;
            }
            for (p, y) in (start..).zip(top..(top + 4).min(self.state.h)) {
                let f = self.state.flags[p];
                if f & SIGNIFICANT == 0 && f & AROUND != 0 {
                    let k = self.state.zero_context(p);
                    let one = self.size[p] >> plane & 1 == 1;
                    self.out.bit(&mut self.contexts, k, one);
                    if one {
                        self.sign(p, y);
                        brought = true;
                    }
                    self.state.flags[p] |= VISITED;
                }
            }
        });
        brought
    }

    fn refinement(&mut self, plane: u32) -> bool {
        let mut brought = false;
        let refining = &refining()[usize::from(plane > 0)];
        stripes!(self.state, x, top, {
            let start = self.state.at(x, top);
            if !self.state.any(start, SIGNIFICANT) {
                continue;
            }
            for p in start..start + (self.state.h - top).min(4) {
                if self.state.flags[p] & (SIGNIFICANT | VISITED) == SIGNIFICANT {
                    let k = self.state.refinement_context(p);
                    let size = self.size[p];
                    self.out.bit(&mut self.contexts, k, size >> plane & 1 == 1);
                    self.state.flags[p] |= REFINED;
                    brought |= refining[((u64::from(size) << 6) >> plane & 127) as usize
                        >> if plane > 0 { 0 } else { 6 }];
                }
            }
        });
        brought
    }

    fn cleanup(&mut self, plane: u32) -> bool {
        let mut brought = false;
        stripes!(self.state, x, top, {
            let start = self.state.at(x, top);
            let rows = (self.state.h - top).min(4);
            let mut from = 0;
            let mut first = false;
            if rows == 4 && self.state.untouched(start) {
                let one = (0..4).position(|k| self.size[start + k] >> plane & 1 == 1);
                self.out.bit(&mut self.contexts, RUN, one.is_some());
                let Some(k) = one else {
                    continue;
                };
                self.out.bit(&mut self.contexts, UNIFORM, k & 2 != 0);
                self.out.bit(&mut self.contexts, UNIFORM, k & 1 != 0);
                from = k;
                first = true;
            }
            for (y, p) in (top..top + rows).zip(start..).skip(from) {
                if self.state.flags[p] & (SIGNIFICANT | VISITED) == 0 {
                    let one = self.size[p] >> plane & 1 == 1;
                    if !std::mem::take(&mut first) {
                        let k = self.state.zero_context(p);
                        self.out.bit(&mut self.contexts, k, one);
                    }
                    if one {
                        self.sign(p, y);
                        brought = true;
                    }
                }
                self.state.flags[p] &= !VISITED;
            }
        });
        brought
    }
}

/// Codes a block of `w` × `h` coefficients in all its passes, one segment. With `whole` every pass is kept; else the last
/// ones that bring neither a byte nor precision are left out, as ITK's older OpenJPEG does (`tcd_makelayer`).
pub(super) fn encode(values: &[i32], (w, h): (usize, usize), band: u8, whole: bool) -> Coded {
    let most = values.iter().map(|v| v.unsigned_abs()).max().unwrap_or(0);
    let planes = u32::BITS - most.leading_zeros();
    if planes == 0 {
        return Coded {
            planes: 0,
            passes: 0,
            data: Vec::new(),
        };
    }
    let state = State::new(w, h, band, 0);
    let mut size = vec![0; state.flags.len()];
    let mut negative = vec![false; state.flags.len()];
    for (y, row) in values.chunks_exact(w).enumerate() {
        for (x, v) in row.iter().enumerate() {
            let p = state.at(x, y);
            (size[p], negative[p]) = (v.unsigned_abs(), *v < 0);
        }
    }
    let mut c = Coding {
        state,
        contexts: Contexts::new(),
        out: Encoder::new(),
        size,
        negative,
    };
    // After each pass: the bytes a decoder needs for it, and whether it brought precision.
    let mut passes: Vec<(i64, bool)> = Vec::new();
    for plane in (0..planes).rev() {
        if plane < planes - 1 {
            let brought = c.significance(plane);
            passes.push((c.out.count() + 3, brought));
            let brought = c.refinement(plane);
            passes.push((c.out.count() + 3, brought));
        }
        let brought = c.cleanup(plane);
        passes.push((c.out.count() + 3, brought));
    }
    let mut data = c.out.end();
    if whole {
        return Coded {
            planes,
            passes: passes.len() as u32,
            data,
        };
    }
    let total = data.len() as i64;
    let mut kept = (0, 0);
    for (n, (bytes, brought)) in passes.into_iter().enumerate() {
        let mut bytes = bytes.min(total);
        if bytes > 1 && data[bytes as usize - 1] == 0xff {
            bytes -= 1;
        }
        if bytes != kept.1 || brought {
            kept = (n as u32 + 1, bytes);
        }
    }
    data.truncate(kept.1 as usize);
    Coded {
        planes,
        passes: kept.0,
        data,
    }
}
