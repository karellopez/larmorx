// SPDX-License-Identifier: Apache-2.0
//! Edges on the sphere laid out side by side, sixteen together, and the question asked of them more often than any other: does one of them
//! cross this edge? FreeSurfer's filter in single precision (`specs/mris_fix_topology.md` §4b step 9) is asked of sixteen at once, the
//! test on the sphere only of those it lets through.

use larmorx_fs_surf::shape::Four;

use super::arcs::Arc;

/// How many edges are looked at together.
const LANES: usize = 16;

/// Two edges closer to one direction than this are looked at in another way: the first single-precision number above 1e-8.
const STEEP: f32 = f32::from_bits(1e-8f32.to_bits() + 1);

/// An edge as FreeSurfer's filter sees it when it asks: laid out on a plane that touches the sphere in the middle of the defect, and the
/// cells of a grid of 16 by 16 its box covers.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Line {
    pub ends: [u32; 2],
    pub w: [f32; 2],
    pub h: [f32; 2],
    /// The cells' columns and rows, a bit each; every bit for an edge that leaves the grid.
    pub cells: u32,
    pub out: bool,
    /// Whether its first end has the lesser number: from there it is laid out once it is there (observed).
    pub rises: bool,
}

impl Line {
    fn arc(&self, sphere: &[Four]) -> Arc {
        let [a, b] = self.ends.map(|v| &sphere[v as usize]);
        Arc::new(a, b)
    }
}

/// Sixteen edges that are there: where each begins, the way along it, its cells, its ends, and whether it leaves the grid.
#[derive(Clone, Debug, Default)]
struct Block {
    w: [f32; LANES],
    h: [f32; LANES],
    along: [[f32; LANES]; 2],
    cells: [u32; LANES],
    ends: [[u32; LANES]; 2],
    out: [u32; LANES],
}

/// The edges that are there.
#[derive(Clone, Debug, Default)]
pub(crate) struct Laid {
    blocks: Vec<Block>,
    arcs: Vec<Arc>,
    /// The numbers they were given.
    numbers: Vec<u32>,
}

/// Whether the filter lets the edge that begins at `(w, h)` and runs along `(a, c)` through to the exact test for the query `q`.
fn may_cross([w, h]: [f32; 2], [a, c]: [f32; 2], q: &Line) -> bool {
    let (b, d) = (q.w[0] - q.w[1], q.h[0] - q.h[1]);
    let (x, y) = (q.w[0] - w, q.h[0] - h);
    let whole = a * d - b * c;
    if whole.abs() >= STEEP {
        let half = whole / 2.0;
        return half.abs() >= (d * x - b * y - half).abs()
            && half.abs() >= (a * y - c * x - half).abs();
    }
    // nearly along each other: the query's ends along and across the edge
    let place = |k: usize| {
        let (x, y) = (q.w[k] - w, q.h[k] - h);
        (x * a + y * c, y * a - x * c)
    };
    let end = a * a + c * c;
    let ((w0, h0), (w1, h1)) = (place(0), place(1));
    let apart = (h0 > 0.0 && h1 > 0.0)
        || (h0 < 0.0 && h1 < 0.0)
        || (w0 < 0.0 && w1 < 0.0)
        || (w0 > end && w1 > end);
    if apart {
        return false;
    }
    // where the query's line meets the edge's, times the difference of the heights
    let (over, at) = (h1 - h0, w0 * h1 - w1 * h0);
    if over == 0.0 {
        return true;
    }
    let at = if over < 0.0 { -at } else { at };
    at >= 0.0 && at <= end * over.abs()
}

impl Laid {
    pub fn clear(&mut self) {
        self.blocks.clear();
        self.arcs.clear();
        self.numbers.clear();
    }

    /// One more edge, by a number.
    pub fn push(&mut self, e: &Line, number: u32, sphere: &[Four]) {
        let k = self.arcs.len() % LANES;
        if k == 0 {
            self.blocks.push(Block::default());
        }
        self.arcs.push(e.arc(sphere));
        self.numbers.push(number);
        let [from, to] = if e.rises { [0, 1] } else { [1, 0] };
        if let Some(b) = self.blocks.last_mut() {
            b.w[k] = e.w[from];
            b.h[k] = e.h[from];
            b.along[0][k] = e.w[to] - e.w[from];
            b.along[1][k] = e.h[to] - e.h[from];
            b.cells[k] = e.cells;
            b.ends[0][k] = e.ends[0];
            b.ends[1][k] = e.ends[1];
            b.out[k] = e.out.into();
        }
    }

    /// The edge with a number taken away: the last one comes into its place.
    pub fn remove(&mut self, number: u32) {
        let Some(i) = self.numbers.iter().position(|n| *n == number) else {
            return;
        };
        let last = self.numbers.len() - 1;
        self.numbers.swap_remove(i);
        self.arcs.swap_remove(i);
        let b = self.blocks[last / LANES].clone();
        let (to, k, l) = (&mut self.blocks[i / LANES], i % LANES, last % LANES);
        to.w[k] = b.w[l];
        to.h[k] = b.h[l];
        for j in 0..2 {
            to.along[j][k] = b.along[j][l];
            to.ends[j][k] = b.ends[j][l];
        }
        to.cells[k] = b.cells[l];
        to.out[k] = b.out[l];
        self.blocks[last / LANES].cells[l] = 0;
        if l == 0 {
            self.blocks.pop();
        }
    }

    /// The number of an edge that crosses the edge `q`, when there is one. (Called inside a kernel, so that sixteen are asked at once.)
    #[inline(always)]
    pub fn crossing(&self, q: &Line, sphere: &[Four]) -> Option<u32> {
        let (b, d) = (q.w[0] - q.w[1], q.h[0] - q.h[1]);
        let all = q.out;
        let mut own = None;
        for (k, block) in self.blocks.iter().enumerate() {
            let mut met = [false; LANES];
            let mut any = false;
            for (met, cells) in met.iter_mut().zip(&block.cells) {
                let shared = cells & q.cells;
                *met = (shared & 0xffff != 0) & (shared >> 16 != 0);
                any |= *met;
            }
            if !any {
                continue;
            }
            // 1 where the filter lets an edge through, 2 where it is to be asked in full
            let mut may = [0u8; LANES];
            for i in 0..LANES {
                let (v, w) = (block.ends[0][i], block.ends[1][i]);
                let apart =
                    (v != q.ends[0]) & (v != q.ends[1]) & (w != q.ends[0]) & (w != q.ends[1]);
                let (a, c) = (block.along[0][i], block.along[1][i]);
                let (x, y) = (q.w[0] - block.w[i], q.h[0] - block.h[i]);
                let whole = a * d - b * c;
                let half = whole / 2.0;
                let inside = (half.abs() >= (d * x - b * y - half).abs())
                    & (half.abs() >= (a * y - c * x - half).abs());
                let steep = whole.abs() >= STEEP;
                let ask = !steep | (block.out[i] != 0) | all;
                let what = if ask { 2 } else { u8::from(inside) };
                may[i] = if met[i] & apart { what } else { 0 };
            }
            let mut left = u128::from_le_bytes(may);
            while left != 0 {
                let i = left.trailing_zeros() as usize / 8;
                left &= !(0xff << (8 * i));
                let leaves = all || block.out[i] != 0;
                if may[i] == 2
                    && !leaves
                    && !may_cross(
                        [block.w[i], block.h[i]],
                        [block.along[0][i], block.along[1][i]],
                        q,
                    )
                {
                    continue;
                }
                let own = own.get_or_insert_with(|| q.arc(sphere));
                let j = LANES * k + i;
                if own.crosses(&self.arcs[j]) {
                    return Some(self.numbers[j]);
                }
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Edges on a small piece of the sphere, some along each other, asked one by one and sixteen at a time.
    #[test]
    fn sixteen_at_a_time_as_one_by_one() {
        let mut state = 5u32;
        let mut draw = || {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (state >> 8) as f32 / (1 << 24) as f32
        };
        let sphere: Vec<Four> = (0..60)
            .map(|i| {
                let (x, y) = if i % 4 == 0 {
                    (draw() * 8.0, 0.0)
                } else {
                    (draw() * 8.0, draw() * 8.0)
                };
                [x, y, (10_000.0 - x * x - y * y).sqrt(), 0.0]
            })
            .collect();
        let line = |v: u32, w: u32, out: bool| {
            let [p, q] = [v, w].map(|v| sphere[v as usize]);
            let cells = [0, 1].map(|k| {
                let c = [p[k], q[k]].map(|x| (x * 2.0) as u32);
                ((1u32 << (c[0].max(c[1]) + 1)) - 1) & !((1u32 << c[0].min(c[1])) - 1)
            });
            Line {
                ends: [v, w],
                w: [p[0] / p[2], q[0] / q[2]],
                h: [p[1] / p[2], q[1] / q[2]],
                cells: if out {
                    u32::MAX
                } else {
                    cells[0] | cells[1] << 16
                },
                out,
                rises: v < w,
            }
        };
        let mut laid = Laid::default();
        let mut list = Vec::new();
        let mut crossed = 0;
        for i in 0..600u32 {
            let (v, w) = ((draw() * 60.0) as u32, (draw() * 60.0) as u32);
            if v == w {
                continue;
            }
            let q = line(v, w, i % 17 == 0);
            let want = list.iter().any(|(e, _): &(Line, u32)| {
                let shared = e.cells & q.cells;
                let from = usize::from(!e.rises);
                let begin = [e.w[from], e.h[from]];
                let along = [e.w[1 - from] - e.w[from], e.h[1 - from] - e.h[from]];
                shared & 0xffff != 0
                    && shared >> 16 != 0
                    && !e.ends.iter().any(|v| q.ends.contains(v))
                    && (e.out || q.out || may_cross(begin, along, &q))
                    && q.arc(&sphere).crosses(&e.arc(&sphere))
            });
            let found = laid.crossing(&q, &sphere);
            assert_eq!(found.is_some(), want, "{q:?}");
            crossed += usize::from(want);
            if i % 3 == 0 && list.len() > 20 {
                let (_, n) = list.swap_remove(i as usize % 20);
                laid.remove(n);
            }
            if i % 2 == 0 {
                laid.push(&q, i, &sphere);
                list.push((q, i));
            }
        }
        assert!((20..580).contains(&crossed), "{crossed} of 600 crossed");
    }
}
