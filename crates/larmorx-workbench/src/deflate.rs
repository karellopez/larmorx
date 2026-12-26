// SPDX-License-Identifier: Apache-2.0
//! A compressor for arrays of 4-byte numbers: deflate streams (RFC 1951) in zlib's frame (RFC 1950)
//! or gzip's (RFC 1952), made much faster than a general compressor makes them, and no larger.
//!
//! Measured on surfaces' and metrics' arrays (2026-12-24): zlib's level 6 finds next to nothing to
//! repeat among floating point numbers, and its search is all of its time; coding the bytes by their
//! frequency alone gives files as small. What does repeat is known beforehand, because the numbers
//! stand on 4-byte places:
//!
//! - a number equal to the one before it (the zeros outside a region): a copy from 4 bytes back, as
//!   long as the run is;
//! - in whole numbers ([`Numbers::Whole`], the triangles), a number that has the upper three bytes of
//!   one of the few before it: a copy of those, a triangle's vertices having numbers near each other.
//!
//! The input is cut into pieces of a fixed size, each coded by itself and ended on a whole byte, so
//! threads can share the work and the bytes never depend on their number.

/// What an array holds, which says where repeats are looked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Numbers {
    /// Floating point numbers: runs of one number alone.
    Real,
    /// Whole numbers near those before them.
    Whole,
}

/// Input bytes of a piece (a multiple of 4).
pub const PIECE: usize = 192 * 1024;

/// Input bytes of a block, which has codes of its own.
const BLOCK: usize = 48 * 1024;

/// How many numbers back [`Numbers::Whole`] looks for one with the same upper bytes.
const BACK: usize = 9;

/// The empty stored block that ends a piece on a whole byte.
const EMPTY: [u8; 4] = [0, 0, 0xff, 0xff];

const LITERALS: usize = 286;
const DISTANCES: usize = 30;

/// A length's code (from 257), its extra bits and their count.
const fn length_symbol(n: usize) -> (usize, u32, u32) {
    if n == 258 {
        return (285, 0, 0);
    }
    if n < 11 {
        return (254 + n, 0, 0);
    }
    let m = n - 3;
    let bits = m.ilog2() - 2;
    (
        257 + 4 * (bits as usize + 1) + ((m >> bits) & 3),
        (m & ((1 << bits) - 1)) as u32,
        bits,
    )
}

/// A distance's code, its extra bits and their count.
const fn distance_symbol(d: usize) -> (usize, u32, u32) {
    if d < 5 {
        return (d - 1, 0, 0);
    }
    let m = d - 1;
    let bits = m.ilog2() - 1;
    (
        2 * (bits as usize + 1) + ((m >> bits) & 1),
        (m & ((1 << bits) - 1)) as u32,
        bits,
    )
}

/// Code lengths for `count`, none above `limit` bits: Huffman's, by merging the two rarest, and
/// where that gives longer ones the lengths evened out until they fit.
fn code_lengths(count: &[u32], limit: usize, lengths: &mut [u8]) {
    lengths.fill(0);
    let mut leaf: Vec<(u32, u16)> = count
        .iter()
        .enumerate()
        .filter(|&(_, &c)| c > 0)
        .map(|(s, &c)| (c, s as u16))
        .collect();
    match leaf[..] {
        [] => return,
        [(_, only)] => {
            lengths[only as usize] = 1;
            return;
        }
        _ => {}
    }
    leaf.sort_unstable();
    let n = leaf.len();
    // nodes: the leaves, rarest first, then each merged pair in the order they are made
    let mut weight: Vec<u64> = leaf.iter().map(|&(c, _)| u64::from(c)).collect();
    let mut parent = vec![0usize; 2 * n - 1];
    let (mut a, mut b) = (0, n);
    for made in n..2 * n - 1 {
        let mut least = || {
            if b >= made || (a < n && weight[a] <= weight[b]) {
                a += 1;
                a - 1
            } else {
                b += 1;
                b - 1
            }
        };
        let (x, y) = (least(), least());
        weight.push(weight[x] + weight[y]);
        parent[x] = made;
        parent[y] = made;
    }
    let mut depth = vec![0usize; 2 * n - 1];
    let mut of_length = [0usize; 64];
    for i in (0..2 * n - 2).rev() {
        depth[i] = depth[parent[i]] + 1;
        if i < n {
            of_length[depth[i].min(limit)] += 1;
        }
    }
    // (codes cut to `limit` take too much of the code space: a shorter one is lengthened for each)
    let mut taken: usize = (1..=limit).map(|l| of_length[l] << (limit - l)).sum();
    while taken > 1 << limit {
        let l = (1..limit).rev().find(|&l| of_length[l] > 0).unwrap_or(1);
        of_length[l] -= 1;
        of_length[l + 1] += 2;
        of_length[limit] -= 1;
        taken -= 1;
    }
    let mut rarest = leaf.iter();
    for l in (1..=limit).rev() {
        for (_, s) in rarest.by_ref().take(of_length[l]) {
            lengths[*s as usize] = l as u8;
        }
    }
}

/// The codes of `lengths` (RFC 1951, 3.2.2), first bit lowest, each with its length above bit 24.
fn codes(lengths: &[u8], out: &mut [u32]) {
    let mut of_length = [0u32; 16];
    for &l in lengths {
        of_length[l as usize] += 1;
    }
    of_length[0] = 0;
    let mut next = [0u32; 16];
    for l in 1..16 {
        next[l] = (next[l - 1] + of_length[l - 1]) << 1;
    }
    for (o, &l) in out.iter_mut().zip(lengths) {
        *o = if l == 0 {
            0
        } else {
            let c = next[l as usize];
            next[l as usize] += 1;
            (c.reverse_bits() >> (32 - u32::from(l))) | u32::from(l) << 24
        };
    }
}

/// Bits put one behind the other, the first one lowest.
struct Bits<'a> {
    out: &'a mut Vec<u8>,
    held: u64,
    count: u32,
}

impl Bits<'_> {
    /// Adds the low `n` bits of `v` (at most 32; the others are 0).
    #[inline(always)]
    fn put(&mut self, v: u32, n: u32) {
        self.held |= u64::from(v) << self.count;
        self.count += n;
        if self.count >= 32 {
            self.out
                .extend_from_slice(&(self.held as u32).to_le_bytes());
            self.held >>= 32;
            self.count -= 32;
        }
    }

    /// Fills up the last byte with zeros.
    fn align(&mut self) {
        while self.count > 0 {
            self.out.push(self.held as u8);
            self.held >>= 8;
            self.count = self.count.saturating_sub(8);
        }
        self.held = 0;
    }
}

/// Some bytes as they are, then a copy of `length` bytes (0: none) from `distance` back.
#[derive(Clone, Copy)]
struct Step {
    plain: u32,
    length: u32,
    distance: u32,
}

/// The lengths that one copy is written in: each from 3 to 258.
fn lengths(mut n: usize) -> impl Iterator<Item = usize> {
    std::iter::from_fn(move || {
        let k = match n {
            0 => return None,
            259 | 260 => n - 3,
            _ => n.min(258),
        };
        n -= k;
        Some(k)
    })
}

/// The steps of the block `from..to` (in numbers) of `all`.
fn steps(all: &[[u8; 4]], from: usize, to: usize, what: Numbers, found: &mut Vec<Step>) {
    found.clear();
    let word = |i: usize| u32::from_le_bytes(all[i]);
    // (in bytes: what is not yet in a step)
    let mut done = 4 * from;
    let mut step = |at: usize, length: usize, back: usize| {
        found.push(Step {
            plain: (at - done) as u32,
            length: length as u32,
            distance: 4 * back as u32,
        });
        done = at + length;
    };
    let mut i = from.max(1);
    let mut before = if to > 0 { word(i - 1) } else { 0 };
    while i < to {
        let v = word(i);
        if v == before {
            let mut n = 1;
            while i + n < to && word(i + n) == v {
                n += 1;
            }
            step(4 * i, 4 * n, 1);
            i += n;
            continue;
        }
        before = v;
        if what == Numbers::Whole {
            let back = &all[i.saturating_sub(BACK)..i];
            let same = |bits: u32| {
                back.iter()
                    .rev()
                    .position(|&w| (u32::from_le_bytes(w) ^ v) >> bits == 0)
            };
            if let Some(k) = same(0) {
                step(4 * i, 4, k + 1);
            } else if let Some(k) = same(8) {
                step(4 * i + 1, 3, k + 1);
            }
        }
        i += 1;
    }
    step(4 * to, 0, 0);
}

/// How often each byte, length and distance comes in a block.
fn count(all: &[u8], from: usize, steps: &[Step], literal: &mut [u32], distance: &mut [u32]) {
    literal.fill(0);
    distance.fill(0);
    let mut lanes = [[0u32; 256]; 4];
    let mut at = from;
    for s in steps {
        let plain = &all[at..at + s.plain as usize];
        let (fours, rest) = plain.as_chunks::<4>();
        for b in fours {
            for (lane, &b) in lanes.iter_mut().zip(b) {
                lane[b as usize] += 1;
            }
        }
        for &b in rest {
            lanes[0][b as usize] += 1;
        }
        at += (s.plain + s.length) as usize;
        for n in lengths(s.length as usize) {
            literal[length_symbol(n).0] += 1;
            distance[distance_symbol(s.distance as usize).0] += 1;
        }
    }
    for lane in &lanes {
        for (c, n) in literal.iter_mut().zip(lane) {
            *c += n;
        }
    }
    literal[256] = 1;
}

/// The order in which the lengths of the lengths' own code are written.
const ORDER: [usize; 19] = [
    16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
];

/// The head of a block with codes of its own: both codes' lengths, runs of one length shortened.
fn head(bits: &mut Bits, literal: &[u8], distance: &[u8], last: bool) {
    let used = |l: &[u8], least: usize| {
        l.iter()
            .rposition(|&l| l > 0)
            .map_or(least, |i| (i + 1).max(least))
    };
    let (nl, nd) = (used(literal, 257), used(distance, 1));
    let all: Vec<u8> = literal[..nl]
        .iter()
        .chain(&distance[..nd])
        .copied()
        .collect();
    // (symbol, extra bits' value, their count)
    let mut written: Vec<(u8, u32, u32)> = Vec::with_capacity(all.len());
    let mut i = 0;
    while i < all.len() {
        let l = all[i];
        let mut run = all[i..].iter().take_while(|&&x| x == l).count();
        i += run;
        if l == 0 {
            while run >= 3 {
                let n = run.min(138);
                written.push(if n < 11 {
                    (17, n as u32 - 3, 3)
                } else {
                    (18, n as u32 - 11, 7)
                });
                run -= n;
            }
        } else {
            written.push((l, 0, 0));
            run -= 1;
            while run >= 3 {
                let n = run.min(6);
                written.push((16, n as u32 - 3, 2));
                run -= n;
            }
        }
        written.extend(std::iter::repeat_n((l, 0, 0), run));
    }
    let mut count = [0u32; 19];
    for w in &written {
        count[w.0 as usize] += 1;
    }
    let (mut lengths, mut code) = ([0u8; 19], [0u32; 19]);
    code_lengths(&count, 7, &mut lengths);
    codes(&lengths, &mut code);
    let n = ORDER
        .iter()
        .rposition(|&s| lengths[s] > 0)
        .unwrap_or(3)
        .max(3)
        + 1;
    bits.put(u32::from(last) | 2 << 1, 3);
    bits.put((nl - 257) as u32, 5);
    bits.put((nd - 1) as u32, 5);
    bits.put((n - 4) as u32, 4);
    for &s in &ORDER[..n] {
        bits.put(u32::from(lengths[s]), 3);
    }
    for (s, v, k) in written {
        let c = code[s as usize];
        bits.put(c & 0xff_ffff, c >> 24);
        bits.put(v, k);
    }
}

/// `input` (whole numbers of 4 bytes, and at the very end what is left) as deflate blocks on whole
/// bytes, added to `out`; `last`: the stream ends with them.
pub(crate) fn deflate(input: &[u8], what: Numbers, last: bool, out: &mut Vec<u8>) {
    let (words, tail) = input.as_chunks::<4>();
    let mut bits = Bits {
        out,
        held: 0,
        count: 0,
    };
    let mut plan: Vec<Step> = Vec::new();
    let (mut literal, mut distance) = ([0u32; LITERALS], [0u32; DISTANCES]);
    let (mut long, mut far) = ([0u8; LITERALS], [0u8; DISTANCES]);
    let (mut literals, mut distances) = ([0u32; LITERALS], [0u32; DISTANCES]);
    let blocks = words.len().div_ceil(BLOCK / 4).max(1);
    for b in 0..blocks {
        let from = b * (BLOCK / 4);
        let to = (from + BLOCK / 4).min(words.len());
        steps(words, from, to, what, &mut plan);
        let ends = b + 1 == blocks;
        if ends && !tail.is_empty() {
            plan.push(Step {
                plain: tail.len() as u32,
                length: 0,
                distance: 0,
            });
        }
        count(input, 4 * from, &plan, &mut literal, &mut distance);
        // (14 bits at most: four of them and what is held fit into 64)
        code_lengths(&literal, 14, &mut long);
        code_lengths(&distance, 15, &mut far);
        codes(&long, &mut literals);
        codes(&far, &mut distances);
        head(&mut bits, &long, &far, last && ends);
        let mut at = 4 * from;
        for s in &plan {
            plain(&mut bits, &literals, &input[at..at + s.plain as usize]);
            at += (s.plain + s.length) as usize;
            let (d, v, k) = distance_symbol((s.distance as usize).max(1));
            for n in lengths(s.length as usize) {
                let (l, w, m) = length_symbol(n);
                let c = literals[l];
                bits.put(c & 0xff_ffff, c >> 24);
                bits.put(w, m);
                let c = distances[d];
                bits.put(c & 0xff_ffff, c >> 24);
                bits.put(v, k);
            }
        }
        let c = literals[256];
        bits.put(c & 0xff_ffff, c >> 24);
    }
    if last {
        bits.align();
    } else {
        empty(&mut bits);
    }
}

/// An empty block, which ends on a whole byte.
fn empty(bits: &mut Bits) {
    bits.put(0, 3);
    bits.align();
    bits.out.extend_from_slice(&EMPTY);
}

/// Bytes by their codes, four at a time.
fn plain(bits: &mut Bits, literals: &[u32; LITERALS], bytes: &[u8]) {
    let (fours, rest) = bytes.as_chunks::<4>();
    let start = bits.out.len();
    // (at most 14 bits a byte, and 8 bytes are put at once)
    bits.out.resize(start + 7 * fours.len() + 16, 0);
    let (mut held, mut count, mut at) = (bits.held, bits.count, start);
    for four in fours {
        // fewer than 8 bits stay held: four codes always fit
        bits.out[at..at + 8].copy_from_slice(&held.to_le_bytes());
        at += (count / 8) as usize;
        held >>= count & !7;
        count &= 7;
        for &b in four {
            let c = literals[b as usize];
            held |= u64::from(c & 0xff_ffff) << count;
            count += c >> 24;
        }
    }
    bits.out[at..at + 8].copy_from_slice(&held.to_le_bytes());
    let whole = count / 32 * 4;
    at += whole as usize;
    bits.out.truncate(at);
    bits.held = if whole == 8 { 0 } else { held >> (8 * whole) };
    bits.count = count - 8 * whole;
    for &b in rest {
        let c = literals[b as usize];
        bits.put(c & 0xff_ffff, c >> 24);
    }
}

/// The two bytes a zlib stream begins with (a window of 32 KiB, the usual level).
pub const ZLIB_HEAD: [u8; 2] = [0x78, 0x9c];

/// Piece `i` of `input` ([`PIECE`] bytes each) compressed.
fn piece(input: &[u8], i: usize, what: Numbers) -> Vec<u8> {
    let from = i * PIECE;
    let to = (from + PIECE).min(input.len());
    let mut out = Vec::with_capacity((to - from) / 8 * 7 + 1024);
    deflate(&input[from..to], what, to == input.len(), &mut out);
    out
}

/// How many pieces `n` bytes make.
pub fn pieces(n: usize) -> usize {
    n.div_ceil(PIECE).max(1)
}

/// Adler-32 (RFC 1950) of `bytes`, going on from `sum`.
pub fn adler32(sum: u32, bytes: &[u8]) -> u32 {
    const BASE: u32 = 65521;
    let (mut a, mut b) = (sum & 0xffff, sum >> 16);
    // (as many bytes as the sums of 32 bits hold without a remainder taken)
    for some in bytes.chunks(5552) {
        let (blocks, rest) = some.as_chunks::<16>();
        for c in blocks {
            let mut s = 0u32;
            let mut t = 0u32;
            for (k, &x) in c.iter().enumerate() {
                s += u32::from(x);
                t += (16 - k as u32) * u32::from(x);
            }
            b += 16 * a + t;
            a += s;
        }
        for &x in rest {
            a += u32::from(x);
            b += a;
        }
        a %= BASE;
        b %= BASE;
    }
    b << 16 | a
}

/// The sum of two stretches put together, from each one's own and the second one's length.
pub fn adler32_together(first: u32, second: u32, n: usize) -> u32 {
    const BASE: u64 = 65521;
    let (a1, b1) = (u64::from(first & 0xffff), u64::from(first >> 16));
    let (a2, b2) = (u64::from(second & 0xffff), u64::from(second >> 16));
    let n = n as u64 % BASE;
    let a = (a1 + a2 + BASE - 1) % BASE;
    // (the second one's sum began at 1, not at the first one's end)
    let b = (b1 + b2 + n * a1 + BASE * BASE - n) % BASE;
    (b << 16 | a) as u32
}

/// A zlib stream of `input`.
pub fn zlib(input: &[u8], what: Numbers) -> Vec<u8> {
    let mut out = ZLIB_HEAD.to_vec();
    for i in 0..pieces(input.len()) {
        out.extend_from_slice(&piece(input, i, what));
    }
    out.extend_from_slice(&adler32(1, input).to_be_bytes());
    out
}

/// A piece of a stream that will stand in base64: compressed bytes a multiple of 3 long (unless it is
/// the last piece) by empty blocks behind them, and the piece's own checksum. The first piece begins
/// with [`ZLIB_HEAD`].
pub fn piece_in_threes(input: &[u8], i: usize, what: Numbers) -> (Vec<u8>, u32) {
    let from = i * PIECE;
    let to = (from + PIECE).min(input.len());
    let mut out = Vec::with_capacity((to - from) / 8 * 7 + 1024);
    if i == 0 {
        out.extend_from_slice(&ZLIB_HEAD);
    }
    let last = to == input.len();
    deflate(&input[from..to], what, last, &mut out);
    if !last {
        // (an empty block is 5 bytes)
        while out.len() % 3 != 0 {
            out.push(0);
            out.extend_from_slice(&EMPTY);
        }
    }
    (out, adler32(1, &input[from..to]))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn inflated(z: &[u8], n: usize) -> Vec<u8> {
        let mut d = flate2::Decompress::new(true);
        let mut out = Vec::with_capacity(n + 16);
        let status = d
            .decompress_vec(z, &mut out, flate2::FlushDecompress::Finish)
            .unwrap();
        assert_eq!(status, flate2::Status::StreamEnd);
        assert_eq!(d.total_in() as usize, z.len());
        out
    }

    fn random(seed: &mut u64) -> u64 {
        *seed ^= *seed << 13;
        *seed ^= *seed >> 7;
        *seed ^= *seed << 17;
        *seed
    }

    #[test]
    fn what_is_compressed_comes_back() {
        let mut seed = 0x9e37_79b9_7f4a_7c15;
        for n in [
            0usize,
            1,
            2,
            3,
            4,
            5,
            8,
            64,
            65,
            66,
            67,
            1000,
            BLOCK - 4,
            BLOCK,
            BLOCK + 3,
            PIECE,
            PIECE + 5,
            3 * PIECE + 1001,
        ] {
            for kind in 0..6 {
                let mut bytes: Vec<u8> = Vec::with_capacity(n + 4);
                while bytes.len() < n {
                    let r = random(&mut seed);
                    let v = match kind {
                        0 => r as u32,
                        1 => ((r >> 20) as f32).sqrt().to_bits(),
                        2 => u32::from(r.is_multiple_of(7)) * 0x3f80_0000,
                        3 => (bytes.len() / 9) as u32 + (r % 40) as u32,
                        4 => 0,
                        _ => 0x0101_0101 * u32::from(r.is_multiple_of(700)),
                    };
                    bytes.extend_from_slice(&v.to_le_bytes());
                }
                bytes.truncate(n);
                for what in [Numbers::Real, Numbers::Whole] {
                    let z = zlib(&bytes, what);
                    assert!(inflated(&z, n) == bytes, "{n} {kind} {what:?}");
                    let mut in_threes = Vec::new();
                    let mut sum = 1;
                    for i in 0..pieces(n) {
                        let (p, s) = piece_in_threes(&bytes, i, what);
                        assert!(i + 1 == pieces(n) || p.len().is_multiple_of(3));
                        in_threes.extend_from_slice(&p);
                        sum = adler32_together(sum, s, (n - i * PIECE).min(PIECE));
                    }
                    in_threes.extend_from_slice(&sum.to_be_bytes());
                    assert!(
                        inflated(&in_threes, n) == bytes,
                        "{n} {kind} {what:?} in threes"
                    );
                }
            }
        }
    }

    #[test]
    fn lengths_that_a_code_may_not_have_are_evened_out() {
        // Fibonacci's numbers give the longest codes
        let mut count = vec![1u32, 1];
        while count.len() < 40 {
            count.push(count[count.len() - 1] + count[count.len() - 2]);
        }
        for limit in [7, 14, 15] {
            let mut lengths = vec![0u8; 40];
            code_lengths(&count, limit, &mut lengths);
            let space: usize = lengths.iter().map(|&l| (1 << limit) >> l).sum();
            assert_eq!(space, 1 << limit);
            assert!(lengths.iter().all(|&l| l >= 1 && usize::from(l) <= limit));
        }
    }

    #[test]
    fn every_length_and_distance_has_its_symbol() {
        const BASE: [usize; 29] = [
            3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99,
            115, 131, 163, 195, 227, 258,
        ];
        for n in 3..=258 {
            let (s, v, _) = length_symbol(n);
            assert_eq!(BASE[s - 257] + v as usize, n);
        }
        for n in 1..2000 {
            let all: Vec<usize> = lengths(n).collect();
            assert_eq!(all.iter().sum::<usize>(), n);
            assert!(n < 3 || all.iter().all(|&k| (3..=258).contains(&k)));
        }
    }
}
