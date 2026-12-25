// SPDX-License-Identifier: Apache-2.0
//! Which faces of a surface may meet: the pairs whose boxes do, but for those that share a corner.
//!
//! A cortex is a crumpled sheet: a face has a dozen others close by, wherever they stand in the list. The faces are put in the order of the
//! cells of a grid their boxes' low corners lie in, so that those of a row of cells lie side by side; what a box can meet stands in a few
//! such rows, and is compared with it sixteen at a time. Each face looks at those behind it only: a pair is told once.

use larmorx_core::wide::{self, Kernel};

use crate::lanes::LANES;
use crate::threads::{each, pieces};

/// A face's box: its low and its high corner.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bounds {
    pub low: [f32; 3],
    pub high: [f32; 3],
}

impl Bounds {
    /// No point at all.
    pub const NONE: Bounds = Bounds {
        low: [f32::INFINITY; 3],
        high: [f32::NEG_INFINITY; 3],
    };

    /// The box around this one and another.
    #[inline(always)]
    #[must_use]
    pub fn and(&self, b: &Bounds) -> Bounds {
        Bounds {
            low: std::array::from_fn(|k| self.low[k].min(b.low[k])),
            high: std::array::from_fn(|k| self.high[k].max(b.high[k])),
        }
    }

    /// Grown by `by` to every side.
    #[inline(always)]
    #[must_use]
    pub fn grown(&self, by: f32) -> Bounds {
        Bounds {
            low: self.low.map(|c| c - by),
            high: self.high.map(|c| c + by),
        }
    }

    #[inline(always)]
    pub fn holds(&self, p: &[f32; 3]) -> bool {
        (0..3).all(|k| self.low[k] <= p[k] && p[k] <= self.high[k])
    }

    #[inline(always)]
    pub fn meets(&self, b: &Bounds) -> bool {
        (0..3).all(|k| self.low[k] <= b.high[k] && b.low[k] <= self.high[k])
    }
}

/// Two faces' numbers.
pub type Pair = [u32; 2];

/// The faces' boxes, in the order of the cells their low corners lie in.
#[derive(Clone, Debug, Default)]
pub struct Closeby {
    /// The cells' width, and how far a box in them reaches at most, mm.
    width: f32,
    reach: f32,
    /// The first cell on each axis, and how many there are.
    first: [i32; 3],
    size: [usize; 3],
    /// Where each cell's faces start in the lists below; those of a row of cells lie side by side.
    start: Vec<u32>,
    face: Vec<u32>,
    low: [Vec<f32>; 3],
    high: [Vec<f32>; 3],
    corner: [Vec<u32>; 3],
    /// The few that reach further, and their boxes.
    large: Vec<(u32, Bounds)>,
}

/// A place of the grid's lists that holds no face lies behind the last one: a comparison may read sixteen at once.
const SPARE: usize = LANES;

impl Closeby {
    /// Lists the faces by their boxes. A box of no point is left out.
    pub fn new(boxes: &[Bounds], faces: &[[u32; 3]], threads: usize) -> Closeby {
        let long = |b: &Bounds| {
            let [x, y, z] = [0, 1, 2].map(|k| b.high[k] - b.low[k]);
            x.max(y).max(z)
        };
        // one box in a thousand may be larger than the rest
        const STEPS: usize = 512;
        const PER_MM: f32 = 32.0;
        let mut sizes = [0u32; STEPS];
        let mut all = Bounds::NONE;
        let mut n = 0;
        for b in boxes {
            let l = long(b);
            if l >= 0.0 {
                sizes[((l * PER_MM) as usize).min(STEPS - 1)] += 1;
                all = all.and(b);
                n += 1;
            }
        }
        if n == 0 {
            return Closeby::default();
        }
        let mut left = n / 1000;
        let mut top = STEPS;
        while top > 1 && sizes[top - 1] <= left {
            left -= sizes[top - 1];
            top -= 1;
        }
        let extent = (0..3).fold(0f32, |a, k| a.max(all.high[k] - all.low[k]));
        // (boxes larger than the steps counted: every one reaches as far as there is anything)
        let reach = if top == STEPS {
            extent + 1.0
        } else {
            top as f32 / PER_MM
        };
        // (not more than some millions of cells, whatever the surface's size)
        let width = (WIDTH * reach).min(extent + 1.0).max(extent / 200.0);
        let mut c = Closeby {
            width,
            reach,
            ..Closeby::default()
        };
        c.first = all.low.map(|l| c.cell(l));
        c.size = std::array::from_fn(|k| (c.cell(all.high[k]) - c.first[k] + 1) as usize);
        let mut start = vec![0u32; c.size.iter().product::<usize>() + 2];
        let mut cells = vec![u32::MAX; boxes.len()];
        each(threads, pieces(&mut cells, 16384), |(first, to)| {
            for (to, b) in to.iter_mut().zip(&boxes[first..]) {
                let l = long(b);
                if l >= 0.0 && l < reach {
                    let i = [0, 1, 2].map(|k| (c.cell(b.low[k]) - c.first[k]) as usize);
                    *to = ((i[0] * c.size[1] + i[1]) * c.size[2] + i[2]) as u32;
                }
            }
        });
        for (f, &cell) in cells.iter().enumerate() {
            if cell != u32::MAX {
                start[cell as usize + 2] += 1;
            } else if long(&boxes[f]) >= 0.0 {
                c.large.push((f as u32, boxes[f]));
            }
        }
        for i in 2..start.len() {
            start[i] += start[i - 1];
        }
        let listed = start[start.len() - 1] as usize;
        c.face = vec![0; listed];
        for (f, &cell) in cells.iter().enumerate() {
            if cell != u32::MAX {
                let to = &mut start[cell as usize + 1];
                c.face[*to as usize] = f as u32;
                *to += 1;
            }
        }
        start.pop();
        c.start = start;
        let column = |of: &(dyn Fn(usize) -> f32 + Sync), none: f32| {
            let mut v = vec![none; listed + SPARE];
            each(threads, pieces(&mut v[..listed], 16384), |(first, to)| {
                for (to, &f) in to.iter_mut().zip(&c.face[first..]) {
                    *to = of(f as usize);
                }
            });
            v
        };
        c.low = [0, 1, 2].map(|k| column(&|f| boxes[f].low[k], f32::INFINITY));
        c.high = [0, 1, 2].map(|k| column(&|f| boxes[f].high[k], f32::NEG_INFINITY));
        c.corner = [0, 1, 2].map(|k| {
            let mut v: Vec<u32> = c.face.iter().map(|&f| faces[f as usize][k]).collect();
            v.resize(listed + SPARE, u32::MAX);
            v
        });
        c
    }

    #[inline(always)]
    fn cell(&self, c: f32) -> i32 {
        // (cut towards 0, which is downwards for a number above it: no call of a rounding function)
        const FAR: f32 = 4096.0;
        (c / self.width + FAR) as i32 - FAR as i32
    }

    /// Every pair of faces whose boxes meet and that share no corner, in pieces, each through `keep`, which adds to its last argument what
    /// it wants of them.
    pub fn pairs<T: Send>(
        &self,
        faces: &[[u32; 3]],
        threads: usize,
        keep: impl Fn(&[Pair], &mut Vec<T>) + Sync,
    ) -> Vec<Vec<T>> {
        let mut found: Vec<Vec<T>> = (0..=self.size[0]).map(|_| Vec::new()).collect();
        each(
            threads,
            found.iter_mut().enumerate().collect(),
            |(x, to)| {
                let mut pairs = Vec::new();
                if x < self.size[0] {
                    wide::run(Layer {
                        of: self,
                        x,
                        to: &mut pairs,
                    });
                } else {
                    self.large_pairs(faces, &mut pairs);
                }
                keep(&pairs, to);
            },
        );
        found
    }

    /// The pairs of the large faces, with every other one.
    fn large_pairs(&self, faces: &[[u32; 3]], to: &mut Vec<Pair>) {
        for (i, (f, b)) in self.large.iter().enumerate() {
            let own = &faces[*f as usize];
            let mut add = |g: u32| {
                if !own.iter().any(|v| faces[g as usize].contains(v)) {
                    to.push([*f, g]);
                }
            };
            self.scan(b, |j| add(self.face[j]));
            for (g, _) in self.large[i + 1..].iter().filter(|(_, c)| c.meets(b)) {
                add(*g);
            }
        }
    }

    /// The places in the lists of the faces whose boxes meet `b`.
    fn scan(&self, b: &Bounds, mut each: impl FnMut(usize)) {
        let range = |k: usize| {
            let low =
                (self.cell((b.low[k] - self.reach).max(-1e6)) - self.first[k]).max(0) as usize;
            let high = (self.cell(b.high[k].min(1e6)) - self.first[k]).min(self.size[k] as i32 - 1);
            low..(high + 1).max(0) as usize
        };
        if self.size[0] == 0 {
            return;
        }
        let z = range(2);
        for x in range(0) {
            for y in range(1) {
                let row = (x * self.size[1] + y) * self.size[2];
                if z.is_empty() {
                    continue;
                }
                for j in self.start[row + z.start] as usize..self.start[row + z.end] as usize {
                    let there =
                        (0..3).all(|k| self.low[k][j] <= b.high[k] && b.low[k] <= self.high[k][j]);
                    if there {
                        each(j);
                    }
                }
            }
        }
    }

    /// The faces whose boxes meet `b`.
    pub fn around(&self, b: &Bounds, mut each: impl FnMut(u32)) {
        self.scan(b, |j| each(self.face[j]));
        for (f, _) in self.large.iter().filter(|(_, c)| c.meets(b)) {
            each(*f);
        }
    }
}

/// How wide a cell is beside the boxes in it.
const WIDTH: f32 = 1.0;

/// The pairs of one layer of cells: each face there with those behind it in the lists.
struct Layer<'a> {
    of: &'a Closeby,
    x: usize,
    to: &'a mut Vec<Pair>,
}

impl Kernel for Layer<'_> {
    type Out = ();
    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        let c = self.of;
        let [_, ny, nz] = c.size;
        let first = self.x * ny * nz;
        let ([lx, ly, lz], [hx, hy, hz]) = (&c.low, &c.high);
        let [ca, cb, cc] = &c.corner;
        let place =
            |v: f32, k: usize| (c.cell(v) - c.first[k]).clamp(0, c.size[k] as i32 - 1) as usize;
        for y in 0..ny {
            let row = first + y * nz;
            for i in c.start[row] as usize..c.start[row + nz] as usize {
                let low = [lx[i], ly[i], lz[i]];
                let high = [hx[i], hy[i], hz[i]];
                let own = [ca[i], cb[i], cc[i]];
                let (z0, z1) = (place(low[2] - c.reach, 2), place(high[2], 2));
                let (y0, y1) = (place(low[1] - c.reach, 1), place(high[1], 1));
                let x1 = place(high[0], 0);
                for x in self.x..=x1 {
                    // (in its own layer the rows behind its own, and what is behind it in its own)
                    let y0 = if x == self.x { y } else { y0 };
                    for yy in y0..=y1 {
                        let row = (x * ny + yy) * nz;
                        let mut j = c.start[row + z0] as usize;
                        let end = c.start[row + z1 + 1] as usize;
                        if x == self.x && yy == y {
                            j = j.max(i + 1);
                        }
                        while j < end {
                            let n = (end - j).min(LANES);
                            let f = |v: &[f32]| -> [f32; LANES] { *v[j..].first_chunk().unwrap() };
                            let u = |v: &[u32]| -> [u32; LANES] { *v[j..].first_chunk().unwrap() };
                            let (ax, ay, az) = (f(lx), f(ly), f(lz));
                            let (bx, by, bz) = (f(hx), f(hy), f(hz));
                            let (p, q, r) = (u(ca), u(cb), u(cc));
                            let mut hit = [0u8; LANES];
                            for l in 0..LANES {
                                let meet = (ax[l] <= high[0])
                                    & (low[0] <= bx[l])
                                    & (ay[l] <= high[1])
                                    & (low[1] <= by[l])
                                    & (az[l] <= high[2])
                                    & (low[2] <= bz[l]);
                                let shared = (p[l] == own[0])
                                    | (p[l] == own[1])
                                    | (p[l] == own[2])
                                    | (q[l] == own[0])
                                    | (q[l] == own[1])
                                    | (q[l] == own[2])
                                    | (r[l] == own[0])
                                    | (r[l] == own[1])
                                    | (r[l] == own[2]);
                                hit[l] = u8::from(meet & !shared);
                            }
                            // (eight flags at once: a byte each)
                            for (half, eight) in hit.as_chunks::<8>().0.iter().enumerate() {
                                let mut bits = u64::from_le_bytes(*eight);
                                while bits != 0 {
                                    let l = half * 8 + bits.trailing_zeros() as usize / 8;
                                    bits &= bits - 1;
                                    if l < n {
                                        self.to.push([c.face[i], c.face[j + l]]);
                                    }
                                }
                            }
                            j += n;
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every pair of boxes that meet, once, beside a loop over all pairs.
    #[test]
    fn pairs_beside_every_pair() {
        let mut state = 7u32;
        let mut draw = || {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (state >> 8) as f32 / (1 << 24) as f32
        };
        // (some boxes a few times larger than the rest; some larger than any the steps count)
        for large in [6.0, 40.0] {
            let n = 700;
            let boxes: Vec<Bounds> = (0..n)
                .map(|i| {
                    let low = [draw() * 20.0 - 9.0, draw() * 5.0, draw() * 9.0 - 4.0];
                    let size = if i % 50 == 0 { large } else { 1.2 };
                    Bounds {
                        low,
                        high: low.map(|c| c + draw() * size),
                    }
                })
                .collect();
            let faces: Vec<[u32; 3]> = (0..n)
                .map(|_| [0; 3].map(|_| (draw() * 900.0) as u32))
                .collect();
            let mut want = Vec::new();
            for i in 0..n {
                for j in i + 1..n {
                    if boxes[i].meets(&boxes[j]) && !faces[i].iter().any(|v| faces[j].contains(v)) {
                        want.push([i as u32, j as u32]);
                    }
                }
            }
            for threads in [1, 3] {
                let close = Closeby::new(&boxes, &faces, threads);
                let mut got = close
                    .pairs(&faces, threads, |p, to| {
                        to.extend(p.iter().map(|[f, g]| [*f.min(g), *f.max(g)]))
                    })
                    .concat();
                got.sort_unstable();
                assert_eq!(got, want);
                for (i, b) in boxes.iter().enumerate() {
                    let mut near = Vec::new();
                    close.around(b, |f| near.push(f));
                    assert!(
                        (0..n).all(|j| !boxes[j].meets(b) || near.contains(&(j as u32))),
                        "{i}"
                    );
                }
            }
        }
    }
}
