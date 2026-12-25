// SPDX-License-Identifier: Apache-2.0
//! A yes or no for every voxel of a volume, 64 to a word: the marks of a whole head take 2 MB.

/// One bit a voxel, each row of columns in words of its own.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Bits {
    /// Columns, rows, slices.
    pub dims: [usize; 3],
    /// Words in a row.
    pub words: usize,
    pub data: Vec<u64>,
}

impl Bits {
    /// Every voxel `yes` or not.
    pub fn new(dims: [usize; 3], yes: bool) -> Bits {
        let words = dims[0].div_ceil(64);
        let mut b = Bits {
            dims,
            words,
            data: vec![0; words * dims[1] * dims[2]],
        };
        if yes {
            b.turn();
        }
        b
    }

    /// Every voxel the other way.
    pub fn turn(&mut self) {
        let last = !0 >> (self.words * 64 - self.dims[0]);
        for row in self.data.chunks_exact_mut(self.words) {
            row.iter_mut().for_each(|w| *w = !*w);
            row[self.words - 1] &= last;
        }
    }

    /// Every voxel at most `by` voxels from a marked one along every axis marked too.
    pub fn spread(&mut self, by: usize) {
        let [w, h, d] = self.dims;
        if w == 0 {
            return;
        }
        let words = self.words;
        let last = !0 >> (words * 64 - w);
        // along the columns, a voxel a time
        for row in self.data.chunks_exact_mut(words) {
            if row.iter().all(|&b| b == 0) {
                continue;
            }
            for _ in 0..by {
                let mut before = 0;
                for k in 0..words {
                    let after = row.get(k + 1).copied().unwrap_or(0);
                    let own = row[k];
                    row[k] = own | own << 1 | before >> 63 | own >> 1 | after << 63;
                    before = own;
                }
                row[words - 1] &= last;
            }
        }
        // along the rows, then the slices
        for (step, count, each) in [(1, h, d), (h, d, h)] {
            let given = self.data.clone();
            for other in 0..each {
                for k in 0..count {
                    let place = |k: usize| {
                        let row = if step == 1 {
                            other * h + k
                        } else {
                            k * h + other
                        };
                        row * words..(row + 1) * words
                    };
                    for near in k.saturating_sub(by)..=(k + by).min(count - 1) {
                        if near == k {
                            continue;
                        }
                        let (to, from) = (place(k), place(near));
                        for (t, f) in self.data[to].iter_mut().zip(&given[from]) {
                            *t |= f;
                        }
                    }
                }
            }
        }
    }

    /// The words of the row `(y, z)`.
    pub fn row(&self, y: usize, z: usize) -> &[u64] {
        let at = (z * self.dims[1] + y) * self.words;
        &self.data[at..at + self.words]
    }

    pub fn set(&mut self, x: usize, y: usize, z: usize) {
        let at = (z * self.dims[1] + y) * self.words + x / 64;
        self.data[at] |= 1 << (x % 64);
    }

    pub fn clear(&mut self, x: usize, y: usize, z: usize) {
        let at = (z * self.dims[1] + y) * self.words + x / 64;
        self.data[at] &= !(1 << (x % 64));
    }

    pub fn has(&self, x: usize, y: usize, z: usize) -> bool {
        self.row(y, z)[x / 64] >> (x % 64) & 1 != 0
    }
}

/// Sets the bits `from..to` of a row.
pub(crate) fn fill(row: &mut [u64], from: usize, to: usize) {
    if from >= to {
        return;
    }
    let (a, b) = (from / 64, (to - 1) / 64);
    let first = !0u64 << (from % 64);
    let last = !0u64 >> (63 - (to - 1) % 64);
    if a == b {
        row[a] |= first & last;
        return;
    }
    row[a] |= first;
    row[a + 1..b].fill(!0);
    row[b] |= last;
}

/// The runs of clear bits among the first `n` of a row: each run's first bit and the bit after its last.
pub(crate) fn clear_runs(row: &[u64], n: usize, mut each: impl FnMut(usize, usize)) {
    let next = |from: usize, set: bool| -> usize {
        let mut k = from / 64;
        let mut w = if set { row[k] } else { !row[k] } & (!0u64 << (from % 64));
        while w == 0 {
            k += 1;
            if k == row.len() {
                return n;
            }
            w = if set { row[k] } else { !row[k] };
        }
        (k * 64 + w.trailing_zeros() as usize).min(n)
    };
    let mut at = 0;
    while at < n {
        let from = next(at, false);
        if from == n {
            return;
        }
        at = next(from, true);
        each(from, at);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runs_of_every_length() {
        for n in [1, 5, 63, 64, 65, 130, 256] {
            for seed in 0..40u64 {
                let mut row = vec![0u64; usize::div_ceil(n, 64)];
                let mut want = vec![false; n];
                let mut s = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
                let mut at = 0;
                while at < n {
                    s = s
                        .wrapping_mul(6_364_136_223_846_793_005)
                        .wrapping_add(1_442_695_040_888_963_407);
                    let to = (at + 1 + (s >> 33) as usize % (1 + seed as usize * 3)).min(n);
                    if s >> 63 == 1 {
                        fill(&mut row, at, to);
                        want[at..to].fill(true);
                    }
                    at = to;
                }
                let mut got = vec![true; n];
                let mut last = None;
                clear_runs(&row, n, |a, b| {
                    assert!(a < b && last.is_none_or(|l| l < a), "{n} {seed}");
                    last = Some(b);
                    got[a..b].fill(false);
                });
                assert_eq!(got, want, "{n} {seed}");
            }
        }
    }

    #[test]
    fn whole_volume() {
        let b = Bits::new([70, 2, 2], true);
        assert!(b.has(69, 1, 1) && b.data.iter().map(|w| w.count_ones()).sum::<u32>() == 280);
    }
}
