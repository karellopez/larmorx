// SPDX-License-Identifier: Apache-2.0
//! The random orders of the visits (`specs/mri_ca_label.md` §4.12): permutations of all voxels drawn
//! one after the other from the program's generator (`specs/freesurfer-core.md` §9,
//! `specs/freesurfer-volume.md` §38), of which only the places of the voxels that matter are
//! followed.
//!
//! **The numbers.** The generator's 32-bit words are each the difference of two earlier ones, 24 and
//! 37 back, with a borrow from the word before: 24 words are one long subtraction, done here two
//! words at a time. Two words make a draw, a draw the place an entry is exchanged with.
//!
//! **The permutation.** An exchange of two places that both hold a voxel nobody asks about changes
//! nothing that will be read. One bit a place says whether it holds one that is asked about (2 MB
//! for a volume of 256^3, within a core's cache); the list of voxels itself is touched for those
//! alone.

use larmorx_core::vnl_random::VnlRandom;
use larmorx_core::wide::{self, Kernel};
use rayon::prelude::*;

/// How far back a word's two terms lie.
const LONG: usize = 37;
const SHORT: usize = 24;
/// The draws made at a time.
const DRAWS: usize = 2048;
const WORDS: usize = 2 * DRAWS;
const MAX32: f64 = 4_294_967_295.0;

/// The generator between two draws: the next 37 words, made already, and the borrow after them.
#[derive(Clone)]
pub struct Stream {
    next: [u32; LONG],
    borrow: bool,
}

/// A block of words with the 37 before it.
type Block = [u32; LONG + WORDS];

impl Stream {
    /// The program's generator after `setRandomSeed(seed)`: seeded, one draw thrown away.
    pub fn seeded(seed: i64) -> Stream {
        let mut g = VnlRandom::new(seed as u64);
        g.drand64(0.0, 1.0);
        let next = std::array::from_fn(|_| g.lrand32());
        // the borrow after them is seen in the word that follows
        let plain = next[LONG - SHORT].wrapping_sub(next[0]);
        Stream {
            next,
            borrow: g.lrand32() != plain,
        }
    }

    /// The next `words` (even, at most [`WORDS`]) words, at the front of `block`.
    #[inline]
    fn fill(&mut self, block: &mut Block, words: usize) {
        block[..LONG].copy_from_slice(&self.next);
        let mut borrow = self.borrow;
        let two = |b: &Block, k: usize| u64::from(b[k]) | u64::from(b[k + 1]) << 32;
        for k in (LONG..LONG + words).step_by(2) {
            let (d, one) = two(block, k - SHORT).overflowing_sub(two(block, k - LONG));
            let (d, other) = d.overflowing_sub(u64::from(borrow));
            borrow = one | other;
            block[k] = d as u32;
            block[k + 1] = (d >> 32) as u32;
        }
        self.next.copy_from_slice(&block[words..words + LONG]);
        self.borrow = borrow;
    }

    /// The stream past the draws of a permutation of `n` places.
    pub fn skip(&mut self, n: usize) {
        let mut block = [0u32; LONG + WORDS];
        let mut left = n;
        while left > 0 {
            let draws = left.min(DRAWS);
            self.fill(&mut block, 2 * draws);
            left -= draws;
        }
    }
}

/// The places the entries are exchanged with: `(int)(draw (n - 0.0001))`, the draw in single
/// precision.
struct Places<'a> {
    words: &'a [u32],
    upto: f64,
    to: &'a mut [u32],
}

impl Kernel for Places<'_> {
    type Out = ();
    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        for (to, w) in self.to.iter_mut().zip(self.words.as_chunks::<2>().0) {
            let draw = f64::from(w[0]) / MAX32 + f64::from(w[1]) / (MAX32 * MAX32);
            *to = (f64::from(draw as f32) * self.upto) as i32 as u32;
        }
    }
}

/// Of a random order of `n` voxels, the visits of the voxels `asked` (each once), in order: each by
/// its place in `asked`. The stream is left past the permutation's draws.
pub fn visits(stream: &mut Stream, n: usize, asked: &[u32]) -> Vec<u32> {
    let mut holds = vec![0u64; n.div_ceil(64)];
    let mut who = vec![0u32; n];
    for (k, &v) in (0..).zip(asked) {
        holds[v as usize / 64] |= 1 << (v % 64);
        who[v as usize] = k;
    }
    let mut block = [0u32; LONG + WORDS];
    let mut places = [0u32; DRAWS];
    let upto = n as f64 - 0.0001;
    let mut first = 0;
    while first < n {
        let draws = (n - first).min(DRAWS);
        stream.fill(&mut block, 2 * draws);
        wide::run(Places {
            words: &block[..2 * draws],
            upto,
            to: &mut places[..draws],
        });
        for (k, &j) in places[..draws].iter().enumerate() {
            let (i, j) = (first + k, j as usize);
            let (wi, wj) = (i / 64, j / 64);
            let a = holds[wi] >> (i % 64) & 1;
            let b = holds[wj] >> (j % 64) & 1;
            if a | b != 0 {
                who.swap(i, j);
                if a != b {
                    holds[wi] ^= 1 << (i % 64);
                    holds[wj] ^= 1 << (j % 64);
                }
            }
        }
        first += draws;
    }
    let mut out = Vec::with_capacity(asked.len());
    for (w, &bits) in holds.iter().enumerate() {
        let mut bits = bits;
        while bits != 0 {
            out.push(who[64 * w + bits.trailing_zeros() as usize]);
            bits &= bits - 1;
        }
    }
    out
}

/// The random orders of a run, one after the other. Several are made at once, one a thread: an order
/// depends on the seed and the count of voxels alone, and so does where the next one's numbers
/// begin.
pub struct Orders {
    /// The generator where the next order begins.
    stream: Stream,
    n: usize,
    /// The orders made ahead with the voxels they were asked for, the next one last.
    ahead: Vec<(Vec<u32>, Stream)>,
}

impl Orders {
    /// The orders of `n` voxels after `setRandomSeed(seed)`.
    pub fn new(seed: i64, n: usize) -> Orders {
        Orders {
            stream: Stream::seeded(seed),
            n,
            ahead: Vec::new(),
        }
    }

    /// The next order, of the voxels `asked`, which stay the same until [`Orders::forget`].
    pub fn next(&mut self, asked: &[u32]) -> Vec<u32> {
        if self.ahead.is_empty() {
            let mut streams = vec![self.stream.clone()];
            for _ in 1..rayon::current_num_threads() {
                let mut s = streams[streams.len() - 1].clone();
                s.skip(self.n);
                streams.push(s);
            }
            self.ahead = streams
                .into_par_iter()
                .map(|mut s| (visits(&mut s, self.n, asked), s))
                .collect();
            self.ahead.reverse();
        }
        match self.ahead.pop() {
            Some((order, after)) => {
                self.stream = after;
                order
            }
            None => Vec::new(),
        }
    }

    /// The orders made ahead dropped: the next one is asked for other voxels.
    pub fn forget(&mut self) {
        self.ahead.clear();
    }

    /// The next order, of `asked` alone.
    pub fn one(&mut self, asked: &[u32]) -> Vec<u32> {
        self.forget();
        visits(&mut self.stream, self.n, asked)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use larmorx_core::defects::UpstreamDefects;
    use larmorx_fs_core::{Environment, Process};

    /// The library's permutation (an exchange a draw), one after the other.
    #[test]
    fn the_library_s_permutations() {
        let sink = || Box::new(std::io::sink());
        let mut p = Process::new(Environment::default(), UpstreamDefects::Fix, sink(), sink());
        for seed in [-1i64, 7, 1234] {
            p.set_random_seed(seed);
            let mut s = Stream::seeded(seed);
            for n in [1usize, 2, 63, 64, 1000, 2048, 5000, 70_001] {
                let all = p.compute_permutation(n as i32).ok().unwrap_or_default();
                let asked: Vec<u32> = (0..n as u32).filter(|v| v % 7 != 3).collect();
                let mut skipped = s.clone();
                let got: Vec<u32> = visits(&mut s, n, &asked)
                    .into_iter()
                    .map(|k| asked[k as usize])
                    .collect();
                let want: Vec<u32> = all
                    .iter()
                    .map(|&v| v as u32)
                    .filter(|v| v % 7 != 3)
                    .collect();
                assert_eq!(got, want, "seed {seed}, {n} places");
                skipped.skip(n);
                assert_eq!(skipped.next, s.next);
                assert_eq!(skipped.borrow, s.borrow);
            }
        }
    }
}
