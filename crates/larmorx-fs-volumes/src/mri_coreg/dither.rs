// SPDX-License-Identifier: Apache-2.0
//! The random fields of `mri_coreg` (`specs/mri_coreg.md` §4): RANLUX389's stream (`specs/ranlux.md`)
//! from any place on.
//!
//! The program draws three numbers for every voxel of the reference and reads those of every fourth
//! voxel along each axis: one of 64. A subtract-with-borrow generator can go to the ones it needs:
//! with the digits `x_i` in base `b = 2^24`, `X_i = sum_(j<24) x_(i-24+j) b^j - sum_(j<10) x_(i-10+j) b^j
//! + c_(i-1)` and `m = b^24 - b^10 + 1`, the digits from `x_i` on are those of `-X_i / m` written in base
//! `b` from the lowest one, and `X_(i+1) = X_i / b` modulo `m` (Marsaglia and Zaman 1991; Lüscher 1994).
//! So a step of any length is one multiplication modulo `m` (Sibidanov 2017), and 24 digits are two
//! shifts and additions, as `1 / m = 1 + b^10 + b^20` modulo `b^24`.

use larmorx_core::defects::FS_101;
use larmorx_fs_core::Process;

/// A number of 576 bits, its lowest 64 first.
type Big = [u64; 9];

/// The numbers a group delivers, and the steps from one group to the next.
const DELIVERED: u64 = 24;
const GROUP: u32 = 389;
/// `1 / b` modulo `m`: `2^576 - 2^552 - 2^240 + 2^216 + 1`.
const BACK: Big = [
    1,
    0,
    0,
    0xffff_0000_0100_0000,
    u64::MAX,
    u64::MAX,
    u64::MAX,
    u64::MAX,
    0xffff_feff_ffff_ffff,
];

/// `a << bits` modulo `2^576`, for a shift of whole words and 48 bits (240) or of 32 (480).
fn shifted(a: &Big, bits: usize) -> Big {
    let (words, bits) = (bits / 64, bits % 64);
    std::array::from_fn(|k| {
        if k < words {
            return 0;
        }
        let low = if k > words {
            a[k - words - 1] >> (64 - bits)
        } else {
            0
        };
        a[k - words] << bits | low
    })
}

/// `l + h 2^576` modulo `m = 2^576 - 2^240 + 1`, at least 0 and below `m`.
fn reduced(l: &Big, h: &Big) -> Big {
    // h 2^240 = low 2^240 + high 2^576, and 2^576 = 2^240 - 1
    let low = shifted(h, 240);
    let high: Big = std::array::from_fn(|k| {
        if k < 4 {
            h[k + 5] >> 16 | h.get(k + 6).map_or(0, |v| v << 48)
        } else {
            0
        }
    });
    let again = shifted(&high, 240);
    let mut out = [0u64; 9];
    let mut carry = 0i128;
    for (k, o) in out.iter_mut().enumerate() {
        let v = i128::from(l[k]) + i128::from(low[k]) + i128::from(again[k])
            - i128::from(high[k])
            - i128::from(h[k])
            + carry;
        *o = v as u64;
        carry = v >> 64;
    }
    while carry != 0 {
        // carry 2^576 = carry (2^240 - 1)
        let more = std::mem::take(&mut carry);
        for (k, o) in out.iter_mut().enumerate() {
            let mut v = i128::from(*o) + carry;
            if k == 0 {
                v -= more;
            }
            if k == 3 {
                v += more << 48;
            }
            *o = v as u64;
            carry = v >> 64;
        }
    }
    // (m has the bits from 240 on, and 1)
    let ones = out[4..].iter().all(|&v| v == u64::MAX) && out[3] >= 0xffff_0000_0000_0000;
    if ones && (out[0] != 0 || out[1] != 0 || out[2] != 0 || out[3] != 0xffff_0000_0000_0000) {
        out[4..].fill(0);
        out[3] &= 0x0000_ffff_ffff_ffff;
        let mut k = 0;
        loop {
            let (v, borrow) = out[k].overflowing_sub(1);
            out[k] = v;
            if !borrow {
                break;
            }
            k += 1;
        }
    }
    out
}

/// `a b` modulo `m`.
fn times(a: &Big, b: &Big) -> Big {
    let mut all = [0u64; 18];
    for (i, &x) in a.iter().enumerate() {
        let mut carry = 0u128;
        for (j, &y) in b.iter().enumerate() {
            let v = u128::from(x) * u128::from(y) + u128::from(all[i + j]) + carry;
            all[i + j] = v as u64;
            carry = v >> 64;
        }
        all[i + 9] = carry as u64;
    }
    let half = |from: usize| -> Big { std::array::from_fn(|k| all[from + k]) };
    reduced(&half(0), &half(9))
}

/// The 24 digits from `x_i` on, of `X_i`.
fn digits(x: &Big, out: &mut [u32; DELIVERED as usize]) {
    let (b, c) = (shifted(x, 240), shifted(x, 480));
    let mut d = [0u64; 10];
    // the sum's complement and 1: its negative
    let (mut carry, mut one) = (0u128, 1u128);
    for k in 0..9 {
        let v = u128::from(x[k]) + u128::from(b[k]) + u128::from(c[k]) + carry;
        carry = v >> 64;
        let n = u128::from(!(v as u64)) + one;
        d[k] = n as u64;
        one = n >> 64;
    }
    for (k, o) in out.iter_mut().enumerate() {
        let (word, bit) = (k * 24 / 64, k * 24 % 64);
        let v = u128::from(d[word]) | u128::from(d[word + 1]) << 64;
        *o = (v >> bit) as u32 & 0xff_ffff;
    }
}

/// The stream of one seed.
pub struct Stream {
    /// The first group's `X`, as it is (it may lie below 0), and modulo `m`.
    first: Big,
    start: Big,
    /// The multipliers of 1, 2, 4, ... groups.
    steps: Vec<Big>,
}

impl Stream {
    /// The stream of a program's `int` seed, which C converts to an `unsigned long`; 0 asks for the time of day's
    /// (FS-29).
    pub fn new(p: &mut Process, seed: i32) -> Stream {
        let seed = match i64::from(seed) as u64 {
            0 => p.pdf_tod_seed(),
            seed => seed,
        };
        // the history (specs/ranlux.md §2.2)
        let mut t = seed as i64;
        let mut x = [0u32; 24];
        for v in x.iter_mut().rev() {
            t = 40_014 * (t % 53_668) - 12_211 * (t / 53_668);
            if t < 0 {
                t += 2_147_483_563;
            }
            *v = (t & 0xff_ffff) as u32;
        }
        let mut carry = 0;
        if x == [0; 24] {
            let what = if p.mode().reproduce() {
                "0 for ever"
            } else {
                carry = 1;
                "started with a carry of 1"
            };
            p.note(&FS_101, format!("seed {}: {what}", seed as i64));
        }
        Stream::from_history(&x, carry)
    }

    fn from_history(x: &[u32; 24], carry: u64) -> Stream {
        let mut first = [0u64; 9];
        let mut borrow = i128::from(carry);
        // (three digits fill 72 bits: bit by bit of the words is simplest)
        let place = |digits: &[u32]| {
            let mut out = [0u64; 10];
            for (k, &v) in digits.iter().enumerate() {
                let (word, bit) = (k * 24 / 64, k * 24 % 64);
                let v = u128::from(v) << bit;
                out[word] |= v as u64;
                out[word + 1] |= (v >> 64) as u64;
            }
            out
        };
        let (long, short) = (place(x), place(&x[14..]));
        for (k, o) in first.iter_mut().enumerate() {
            let v = i128::from(long[k]) - i128::from(short[k]) + borrow;
            *o = v as u64;
            borrow = v >> 64;
        }
        // (below 0: the words are those of the number + 2^576, and m - 2^576 = 1 - 2^240)
        let start = if borrow < 0 {
            let mut low = first;
            let mut carry = 0i128;
            for (k, o) in low.iter_mut().enumerate() {
                let less = if k == 3 { 1i128 << 48 } else { 0 };
                let v = i128::from(*o) + i128::from(k == 0) - less + carry;
                *o = v as u64;
                carry = v >> 64;
            }
            low
        } else {
            reduced(&first, &[0; 9])
        };
        let mut step = [0; 9];
        step[0] = 1;
        for k in (0..32 - GROUP.leading_zeros()).rev() {
            step = times(&step, &step);
            if GROUP >> k & 1 == 1 {
                step = times(&step, &BACK);
            }
        }
        let mut steps = vec![step];
        while steps.len() < 40 {
            let last = steps[steps.len() - 1];
            steps.push(times(&last, &last));
        }
        Stream {
            first,
            start,
            steps,
        }
    }

    /// The numbers from the `place`th on.
    pub fn at(&self, place: u64) -> Draws<'_> {
        let mut draws = Draws {
            stream: self,
            group: 0,
            x: self.start,
            numbers: [0; DELIVERED as usize],
            next: 0,
        };
        digits(&self.first, &mut draws.numbers);
        draws.go_to(place);
        draws
    }
}

/// A place in a stream.
#[derive(Clone)]
pub struct Draws<'a> {
    stream: &'a Stream,
    /// The group, its `X` and its numbers.
    group: u64,
    x: Big,
    numbers: [u32; DELIVERED as usize],
    next: usize,
}

impl Draws<'_> {
    /// On to the `place`th number, which is not before this one's group.
    pub fn go_to(&mut self, place: u64) {
        let group = place / DELIVERED;
        let mut ahead = group.saturating_sub(self.group);
        if ahead > 0 {
            for step in &self.stream.steps {
                if ahead & 1 == 1 {
                    self.x = times(&self.x, step);
                }
                ahead >>= 1;
                if ahead == 0 {
                    break;
                }
            }
            self.group = group;
            digits(&self.x, &mut self.numbers);
        }
        self.next = (place % DELIVERED) as usize;
    }

    /// The next numbers, each in [0, 1): `x 2^-24`, exact.
    pub fn fill(&mut self, out: &mut [f32]) {
        let mut out = out;
        while !out.is_empty() {
            if self.next == DELIVERED as usize {
                self.go_to((self.group + 1) * DELIVERED);
            }
            let left = &self.numbers[self.next..];
            let n = left.len().min(out.len());
            let (now, later) = out.split_at_mut(n);
            for (o, &v) in now.iter_mut().zip(left) {
                *o = v as f32 * (1.0 / 16_777_216.0);
            }
            self.next += n;
            out = later;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use larmorx_core::defects::UpstreamDefects;
    use larmorx_core::ranlux::Ranlux;
    use larmorx_fs_core::Environment;

    #[test]
    fn the_stream_is_the_generators_from_every_place() {
        for mode in [UpstreamDefects::Fix, UpstreamDefects::Reproduce] {
            for seed in [
                53,
                1,
                2,
                1234,
                -1,
                -53,
                2_147_483_562,
                2_147_483_563,
                -2_147_483_563,
                77,
            ] {
                let mut p = Process::silent(Environment::default(), mode);
                let stream = Stream::new(&mut p, seed);
                let mut all = vec![0u32; 5000];
                Ranlux::new(i64::from(seed) as u64, mode).fill_u24(&mut all);
                let all: Vec<f32> = all
                    .iter()
                    .map(|&v| (f64::from(v) / 16_777_216.0) as f32)
                    .collect();
                let mut mine = vec![0f32; 5000];
                stream.at(0).fill(&mut mine);
                assert_eq!(mine, all, "seed {seed}");
                let mut draws = stream.at(3);
                for (place, n) in [
                    (3, 1),
                    (4, 30),
                    (34, 14),
                    (48, 24),
                    (100, 7),
                    (1003, 100),
                    (4872, 128),
                ] {
                    draws.go_to(place);
                    let mut some = vec![0f32; n];
                    draws.fill(&mut some);
                    assert_eq!(some, all[place as usize..][..n], "seed {seed} at {place}");
                    stream.at(place).fill(&mut some);
                    assert_eq!(some, all[place as usize..][..n], "seed {seed} from {place}");
                }
            }
        }
    }

    /// Far along the stream, with the numbers that lie at the ends of the words.
    #[test]
    fn a_long_step_is_many_short_ones() {
        let mut p = Process::silent(Environment::default(), UpstreamDefects::Fix);
        let stream = Stream::new(&mut p, 53);
        let mut one = Ranlux::new(53, UpstreamDefects::Fix);
        let mut skipped = vec![0u32; 24 * 100_000];
        one.fill_u24(&mut skipped);
        let mut mine = [0f32; 48];
        stream.at(24 * 100_000 - 24).fill(&mut mine);
        assert!(
            mine.iter()
                .zip(&skipped[24 * 100_000 - 24..])
                .all(|(a, &b)| *a == b as f32 / 16_777_216.0)
        );
        assert_eq!(mine[24], one.next_u24() as f32 / 16_777_216.0);
        let last = reduced(&[u64::MAX; 9], &[u64::MAX; 9]);
        assert_eq!(times(&last, &[1, 0, 0, 0, 0, 0, 0, 0, 0]), last);
    }
}
