// SPDX-License-Identifier: Apache-2.0
//! The last bytes of a gzip file without its others: what follows a volume's voxels (its scan parameters
//! and tags) read from the compressed file's end, for a header that needs no voxel.
//!
//! A deflate stream (RFC 1951) can be entered at any of its blocks but for the 32 KiB before it, which
//! are not known: the decoder here starts at the first block it finds some way before the end, keeps a
//! number for each unknown byte, and gives the last bytes when none of them is unknown and the
//! stream ends where the file's trailer begins. A block is recognised by its description, whose three codes must
//! each be complete; a false one cannot reach the stream's end. Whatever else happens the answer is `None`
//! and the file is read whole.
//!
//! The file's CRC-32, which only all its data give, is not checked: this is for a header alone.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};

/// The history a match reaches back into.
const WINDOW: usize = 32 * 1024;
/// The bytes of the file's end tried, one after the other.
const TRIED: [u64; 3] = [64 << 10, 512 << 10, 1536 << 10];
/// The longest end looked for.
const LONGEST: u64 = 1 << 20;
/// The decoded bytes held before the older ones are dropped.
const HELD: usize = 1 << 20;
/// A file whose data are more than this many times its size is read whole as soon.
const DENSE: u64 = 5;
/// The bits of a code table's first look-up.
const FIRST: u32 = 10;
/// A table's entry of a longer code: the place of its own table and that table's bits.
const LONGER: u32 = 1 << 31;

/// The input as bits, lowest first; zeros past the end.
struct Bits<'a> {
    b: &'a [u8],
    at: usize,
}

impl Bits<'_> {
    #[inline]
    fn peek(&self) -> u64 {
        let i = self.at / 8;
        let w = match self.b.get(i..i + 8) {
            Some(w) => u64::from_le_bytes(w.try_into().expect("8 bytes")),
            None => {
                let mut w = [0; 8];
                let rest = self.b.get(i..).unwrap_or_default();
                w[..rest.len()].copy_from_slice(rest);
                u64::from_le_bytes(w)
            }
        };
        w >> (self.at % 8)
    }

    fn take(&mut self, n: u32) -> usize {
        let v = self.peek() & ((1 << n) - 1);
        self.at += n as usize;
        v as usize
    }
}

/// A code's table: for each [`FIRST`] bits of input, the symbol and its length (`symbol << 8 | length`, 0 for
/// no code), or a longer code's table after it.
struct Code {
    table: Vec<u32>,
}

impl Code {
    /// `None` for lengths that are not a complete code (a distance code of one symbol or none is taken).
    fn of(lens: &[u8], distances: bool) -> Option<Code> {
        let mut count = [0u32; 16];
        for &l in lens {
            count[usize::from(l)] += 1;
        }
        count[0] = 0;
        let used: u32 = count.iter().sum();
        let sum: u32 = (1..16).map(|l| count[l] << (15 - l)).sum();
        if sum != 1 << 15 && !(distances && used <= 1) {
            return None;
        }
        let longest = (1..16).rev().find(|&l| count[l] > 0).unwrap_or(1) as u32;
        let beyond = longest.saturating_sub(FIRST);
        let mut next = [0u32; 16];
        let mut code = 0;
        for l in 1..16 {
            code = (code + count[l - 1]) << 1;
            next[l] = code;
        }
        let mut table = vec![0u32; 1 << FIRST];
        for (s, &l) in lens.iter().enumerate().filter(|(_, l)| **l > 0) {
            let l = u32::from(l);
            let c = (next[l as usize].reverse_bits() >> (32 - l)) as usize;
            next[l as usize] += 1;
            let e = (s as u32) << 8 | l;
            if l <= FIRST {
                for t in table[c..1 << FIRST].iter_mut().step_by(1 << l) {
                    *t = e;
                }
                continue;
            }
            let head = c & ((1 << FIRST) - 1);
            if table[head] == 0 {
                table[head] = LONGER | (table.len() as u32) << 4 | beyond;
                table.resize(table.len() + (1 << beyond), 0);
            }
            let at = (table[head] & !LONGER) as usize >> 4;
            for t in table[at..at + (1 << beyond)][c >> FIRST..]
                .iter_mut()
                .step_by(1 << (l - FIRST))
            {
                *t = e;
            }
        }
        Some(Code { table })
    }

    #[inline]
    fn next(&self, bits: &mut Bits<'_>) -> Option<usize> {
        let w = bits.peek() as usize;
        let mut e = self.table[w & ((1 << FIRST) - 1)];
        if e & LONGER != 0 {
            let of = w >> FIRST & ((1 << (e & 15)) - 1);
            e = self.table[((e & !LONGER) as usize >> 4) + of];
        }
        bits.at += (e & 255) as usize;
        (e != 0).then_some((e >> 8) as usize)
    }
}

/// Whether a block with codes of its own, not the last one, may begin at a bit: its counts can be and the code of
/// its codes' lengths is complete (one place in some thousands).
#[inline]
fn may_begin(b: &[u8], at: usize) -> bool {
    let head = Bits { b, at }.peek();
    if head & 7 != 4 || head >> 3 & 31 > 29 || head >> 8 & 31 > 29 {
        return false;
    }
    let n = (head >> 13 & 15) as u32 + 4;
    let lens = Bits { b, at: at + 17 }.peek() & ((1u64 << (3 * n)) - 1);
    let sum: u32 = (0..n)
        .map(|k| match lens >> (3 * k) & 7 {
            0 => 0,
            l => 128 >> l,
        })
        .sum();
    sum == 128
}

/// A block's two codes from its description after the type's bits.
fn description(bits: &mut Bits<'_>) -> Option<(Code, Code)> {
    const ORDER: [usize; 19] = [
        16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
    ];
    let (nlen, ndist, n) = (bits.take(5) + 257, bits.take(5) + 1, bits.take(4) + 4);
    if nlen > 286 || ndist > 30 {
        return None;
    }
    let mut lens = [0u8; 19];
    let mut sum = 0u32;
    for &at in &ORDER[..n] {
        let l = bits.take(3);
        lens[at] = l as u8;
        sum += if l > 0 { 128 >> l } else { 0 };
    }
    if sum != 128 {
        return None;
    }
    let code = Code::of(&lens, false)?;
    let mut lens = [0u8; 286 + 30 + 138];
    let mut k = 0;
    while k < nlen + ndist {
        let (value, times) = match code.next(bits)? {
            16 if k == 0 => return None,
            16 => (lens[k - 1], 3 + bits.take(2)),
            17 => (0, 3 + bits.take(3)),
            18 => (0, 11 + bits.take(7)),
            l => (l as u8, 1),
        };
        lens[k..k + times].fill(value);
        k += times;
    }
    if k != nlen + ndist || lens[256] == 0 {
        return None;
    }
    Some((
        Code::of(&lens[..nlen], false)?,
        Code::of(&lens[nlen..k], true)?,
    ))
}

/// The stream decoded from a block's first bit to its end, the last `keep` bytes or more in `out`: a value of
/// 256 or more is an unknown byte. `None` unless the stream ends at byte `end`.
fn decode(b: &[u8], start: usize, end: usize, keep: usize) -> Option<Vec<u16>> {
    let mut bits = Bits { b, at: start };
    let mut out: Vec<u16> = (0..WINDOW as u16).map(|k| 256 + k).collect();
    let keep = keep.max(WINDOW);
    let mut whole = 0u64;
    loop {
        let last = bits.take(1) == 1;
        match bits.take(2) {
            0 => {
                bits.at = bits.at.next_multiple_of(8);
                let (n, not) = (bits.take(16), bits.take(16));
                if n ^ not != 0xffff {
                    return None;
                }
                let data = b.get(bits.at / 8..bits.at / 8 + n)?;
                out.extend(data.iter().map(|&v| u16::from(v)));
                bits.at += 8 * n;
            }
            2 => {
                let (lit, dist) = description(&mut bits)?;
                loop {
                    if bits.at > 8 * end {
                        return None;
                    }
                    match lit.next(&mut bits)? {
                        s @ 0..=255 => out.push(s as u16),
                        256 => break,
                        s => {
                            let s = s - 257;
                            let len = match s {
                                28 => 258,
                                0..=7 => 3 + s,
                                _ => {
                                    let extra = s as u32 / 4 - 1;
                                    3 + ((4 + s % 4) << extra) + bits.take(extra)
                                }
                            };
                            let s = dist.next(&mut bits)?;
                            let back = match s {
                                0..=3 => 1 + s,
                                4..=29 => {
                                    let extra = s as u32 / 2 - 1;
                                    1 + ((2 + s % 2) << extra) + bits.take(extra)
                                }
                                _ => return None,
                            };
                            let from = out.len() - back;
                            if back >= len {
                                out.extend_from_within(from..from + len);
                            } else {
                                for k in from..from + len {
                                    out.push(out[k]);
                                }
                            }
                        }
                    }
                    if out.len() >= HELD + keep {
                        let old = out.len() - keep;
                        whole += old as u64;
                        out.drain(..old);
                    }
                }
            }
            // the fixed codes: a short stream's; not looked for
            _ => return None,
        }
        if last {
            let known = whole + (out.len() - WINDOW.min(out.len())) as u64;
            return (bits.at.div_ceil(8) == end && known > 0).then_some(out);
        }
    }
}

/// The bytes of a gzip file's data from the place `from` to their end, when they are few and the file's last
/// blocks give them; the file's place is anywhere afterwards.
pub(super) fn tail(file: &mut File, from: u64) -> Option<Vec<u8>> {
    let size = file.metadata().ok().filter(|m| m.is_file())?.len();
    for tried in TRIED {
        if size < 4 * tried {
            return None;
        }
        let mut b = vec![0u8; tried as usize];
        file.seek(SeekFrom::Start(size - tried)).ok()?;
        file.read_exact(&mut b).ok()?;
        let end = b.len() - 8;
        // the data's length modulo 2^32 is the file's last number
        let length = u32::from_le_bytes(b[end + 4..].try_into().ok()?);
        let n = length.wrapping_sub(from as u32) as usize;
        if n as u64 > LONGEST || from + n as u64 > DENSE * size {
            return None;
        }
        let mut at = 0;
        while at < 8 * end {
            if may_begin(&b, at)
                && let Some(out) = decode(&b, at, end, n)
            {
                let last = &out[out.len().checked_sub(n)?..];
                if last.iter().all(|&v| v < 256) {
                    return Some(last.iter().map(|&v| v as u8).collect());
                }
                break;
            }
            at += 1;
        }
    }
    None
}
