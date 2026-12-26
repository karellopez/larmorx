// SPDX-License-Identifier: Apache-2.0
//! Workbench's own order of asking a surface's triangles (`specs/wb-surface-sphere-project-unproject.md`
//! §5.3): the cells they stand in, and which cell's turn it is.
//!
//! [`crate::nearest`] finds the nearest triangle faster and in another order. The order matters in few
//! places, and only there these cells are made and asked: where two triangles are equally near and their
//! answers differ (a folded surface, vertices at one place); where a triangle without an inside counts as a
//! half-line or a half-plane, which reaches far out of the cells its corners stand in (WB-11, WB-25); where
//! the first triangle asked has a corner that is no number, which ends the search; and where rounding alone
//! says that a ray crosses a triangle beside it ([`crate::side`]).

type V3 = [f32; 3];

/// A cell is looked at each time this many more triangles were counted in it.
const FULL: usize = 50;

struct Cell {
    low: V3,
    high: V3,
    holds: Holds,
}

enum Holds {
    /// Nobody has looked into it yet: these triangles, in the order of their numbers.
    Unseen(Vec<u32>),
    /// It is whole: these triangles.
    Whole(Vec<u32>),
    /// Eight parts, which stand one after the other from this one on: by the half of the first axis, then the
    /// second's, then the third's.
    Parts(u32),
}

/// The cells of a surface, the first one all of it.
pub struct Cells {
    cells: Vec<Cell>,
    /// Each triangle's own box.
    boxes: Vec<(V3, V3)>,
    /// Some cell would be divided without end: Workbench crashes here (WB-19).
    pub endless: bool,
}

/// Cells to search in.
pub enum Look<'a> {
    /// All of them are divided already.
    Divided(&'a Cells),
    /// One is divided when the search comes to it: for a few points.
    AsNeeded(&'a mut Cells),
}

impl Look<'_> {
    fn cell(&mut self, i: u32) -> &Cell {
        match self {
            Look::Divided(cells) => &cells.cells[i as usize],
            Look::AsNeeded(cells) => {
                cells.divide(i);
                &cells.cells[i as usize]
            }
        }
    }

    fn distance(&self, i: u32, p: V3) -> f32 {
        match self {
            Look::Divided(cells) => cells.cells[i as usize].distance(p),
            Look::AsNeeded(cells) => cells.cells[i as usize].distance(p),
        }
    }

    /// Asks for the triangle nearest to `p` in Workbench's order; `ask` gives a triangle's answer and its
    /// distance. `limit`: only distances below it count; without one the first triangle counts whatever its
    /// distance.
    pub fn nearest<T>(
        &mut self,
        p: V3,
        limit: Option<f32>,
        mut ask: impl FnMut(u32) -> (f32, T),
    ) -> Option<(f32, T)> {
        let mut best: Option<(f32, T)> = None;
        let mut heap = Heap::default();
        heap.add(self.distance(0, p), 0);
        while let Some((far, cell)) = heap.take() {
            let below = |d: f32, best: &Option<(f32, T)>| match (best, limit) {
                (Some(b), _) => d < b.0,
                (None, Some(limit)) => d < limit,
                (None, None) => true,
            };
            if !below(far, &best) {
                continue;
            }
            let first = match &self.cell(cell).holds {
                Holds::Parts(first) => *first,
                Holds::Whole(those) | Holds::Unseen(those) => {
                    for &t in those {
                        let found = ask(t);
                        if below(found.0, &best) {
                            best = Some(found);
                        }
                    }
                    continue;
                }
            };
            for part in first..first + 8 {
                let far = self.distance(part, p);
                if below(far, &best) {
                    heap.add(far, part);
                }
            }
        }
        best
    }
}

/// The least and the greatest coordinates of a triangle. A coordinate of the first corner that is no number
/// stays; one of the others is passed over.
fn reach(c: [V3; 3]) -> (V3, V3) {
    let (mut low, mut high) = (c[0], c[0]);
    for p in &c[1..] {
        for k in 0..3 {
            if p[k] < low[k] {
                low[k] = p[k];
            }
            if p[k] > high[k] {
                high[k] = p[k];
            }
        }
    }
    (low, high)
}

/// Whether a cell with these triangles is divided at `middle`.
fn divided(those: &[u32], boxes: &[(V3, V3)], middle: V3) -> bool {
    let (mut all, mut whole) = (0usize, true);
    for (i, &t) in those.iter().enumerate() {
        let (low, high) = boxes[t as usize];
        let takes: usize = (0..3)
            .map(|k| 1 + usize::from(low[k] < middle[k] && !(high[k] < middle[k])))
            .product();
        all += takes;
        whole &= takes == 8;
        let n = i + 1;
        if n % FULL == 0 && !whole && all < 3 * n {
            return true;
        }
    }
    false
}

impl Cells {
    /// The cells, not divided yet.
    pub fn new(points: &[V3], triangles: &[[i32; 3]]) -> Cells {
        let (mut low, mut high) = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
        for &v in triangles.as_flattened() {
            for (k, x) in points[v as usize].into_iter().enumerate() {
                low[k] = low[k].min(x);
                high[k] = high[k].max(x);
            }
        }
        Cells {
            cells: vec![Cell {
                low,
                high,
                holds: Holds::Unseen((0..triangles.len() as u32).collect()),
            }],
            boxes: triangles
                .iter()
                .map(|t| reach(t.map(|v| points[v as usize])))
                .collect(),
            endless: false,
        }
    }

    /// The same, all of them divided.
    pub fn divided(points: &[V3], triangles: &[[i32; 3]]) -> Cells {
        let mut out = Cells::new(points, triangles);
        let mut i = 0;
        while i < out.cells.len() {
            out.divide(i as u32);
            i += 1;
        }
        out
    }

    /// Divides a cell that nobody has looked into yet, if it is to be divided.
    fn divide(&mut self, i: u32) {
        let next = self.cells.len() as u32;
        let cell = &mut self.cells[i as usize];
        let Holds::Unseen(those) = &mut cell.holds else {
            return;
        };
        let those = std::mem::take(those);
        let (low, high) = (cell.low, cell.high);
        let middle: V3 = std::array::from_fn(|k| (low[k] + high[k]) * 0.5);
        if divided(&those, &self.boxes, middle) {
            let boxes = &self.boxes;
            let part = |part: usize| {
                let upper = |k: usize| part >> (2 - k) & 1 == 1;
                let some = those.iter().copied().filter(|&t| {
                    let (least, most) = boxes[t as usize];
                    (0..3).all(|k| {
                        if upper(k) {
                            !(most[k] < middle[k])
                        } else {
                            !(least[k] > middle[k])
                        }
                    })
                });
                Cell {
                    low: std::array::from_fn(|k| if upper(k) { middle[k] } else { low[k] }),
                    high: std::array::from_fn(|k| if upper(k) { high[k] } else { middle[k] }),
                    holds: Holds::Unseen(some.collect()),
                }
            };
            let parts: Vec<Cell> = (0..8).map(part).collect();
            // (a part that is the cell itself would be divided in its turn, for ever)
            let bits = |v: V3| v.map(f32::to_bits);
            let same = |p: &Cell| {
                bits(p.low) == bits(low)
                    && bits(p.high) == bits(high)
                    && matches!(&p.holds, Holds::Unseen(some) if some.len() == those.len())
            };
            if parts.iter().any(same) {
                self.endless = true;
            } else {
                self.cells[i as usize].holds = Holds::Parts(next);
                self.cells.extend(parts);
                return;
            }
        }
        self.cells[i as usize].holds = Holds::Whole(those);
    }

    /// The first triangle that is asked for `p` without a limit.
    pub fn first(&self, p: V3) -> Option<u32> {
        let mut heap = Heap::default();
        heap.add(self.cells[0].distance(p), 0);
        while let Some((_, cell)) = heap.take() {
            match &self.cells[cell as usize].holds {
                Holds::Parts(first) => (*first..first + 8)
                    .for_each(|part| heap.add(self.cells[part as usize].distance(p), part)),
                Holds::Whole(those) | Holds::Unseen(those) => {
                    if let Some(&t) = those.first() {
                        return Some(t);
                    }
                }
            }
        }
        None
    }

    /// Whether triangle `t` is asked for the ray that goes up from `p`: whether it stands in a whole cell that
    /// the ray meets.
    pub fn meets(&self, p: V3, t: u32) -> bool {
        // (the ray is the way to the place 1 higher: from 2^24 on there is none)
        let still = (p[2] + 1.0) - p[2] == 0.0;
        let mut waiting = vec![0u32];
        while let Some(cell) = waiting.pop() {
            let cell = &self.cells[cell as usize];
            let (low, high) = (cell.low, cell.high);
            let beside = (0..2).any(|k| p[k] < low[k] || p[k] > high[k]);
            if beside || high[2] < p[2] || (still && low[2] > p[2]) {
                continue;
            }
            match &cell.holds {
                Holds::Parts(first) => waiting.extend(*first..first + 8),
                Holds::Whole(those) | Holds::Unseen(those) => {
                    if those.binary_search(&t).is_ok() {
                        return true;
                    }
                }
            }
        }
        false
    }
}

impl Cells {
    /// Whether triangle `t` stands in a whole cell that the straight way from `p` comes to before `length`.
    pub fn along(&self, p: V3, way: V3, length: f32, t: u32) -> bool {
        let mut waiting = vec![0u32];
        while let Some(cell) = waiting.pop() {
            let cell = &self.cells[cell as usize];
            let (mut first, mut last) = (0.0f32, length);
            let mut beside = false;
            for k in 0..3 {
                let (a, b) = (cell.low[k] - p[k], cell.high[k] - p[k]);
                if way[k] == 0.0 {
                    beside |= a > 0.0 || b < 0.0;
                } else {
                    let (x, y) = (a / way[k], b / way[k]);
                    first = first.max(x.min(y));
                    last = last.min(x.max(y));
                }
            }
            if beside || first > last {
                continue;
            }
            match &cell.holds {
                Holds::Parts(first) => waiting.extend(*first..first + 8),
                Holds::Whole(those) | Holds::Unseen(those) => {
                    if those.binary_search(&t).is_ok() {
                        return true;
                    }
                }
            }
        }
        false
    }
}

impl Cell {
    /// The length of the way from a place to the cell, 0 within it.
    fn distance(&self, p: V3) -> f32 {
        let d: V3 = std::array::from_fn(|k| {
            if p[k] < self.low[k] {
                self.low[k] - p[k]
            } else if p[k] > self.high[k] {
                self.high[k] - p[k]
            } else {
                0.0
            }
        });
        (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
    }
}

/// Cells that wait, the nearest first. Which of two equally near ones comes first is a matter of the heap's
/// own moves: they are those of the specification.
#[derive(Default)]
struct Heap(Vec<(f32, u32)>);

impl Heap {
    fn add(&mut self, distance: f32, cell: u32) {
        let mut n = self.0.len();
        self.0.push((distance, cell));
        while n > 0 {
            let above = (n - 1) / 2;
            if !(self.0[n].0 < self.0[above].0) {
                break;
            }
            self.0.swap(n, above);
            n = above;
        }
    }

    fn take(&mut self) -> Option<(f32, u32)> {
        if self.0.is_empty() {
            return None;
        }
        let first = self.0.swap_remove(0);
        let mut n = 0;
        loop {
            let (a, b) = (2 * n + 1, 2 * n + 2);
            if a >= self.0.len() {
                break;
            }
            let nearer = if b < self.0.len() && self.0[b].0 < self.0[a].0 {
                b
            } else {
                a
            };
            if !(self.0[nearer].0 < self.0[n].0) {
                break;
            }
            self.0.swap(n, nearer);
            n = nearer;
        }
        Some(first)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A strip of triangles along x, two for each step.
    fn strip(n: usize) -> (Vec<V3>, Vec<[i32; 3]>) {
        let points = (0..2 * n + 2)
            .map(|i| [(i / 2) as f32, (i % 2) as f32, 0.0])
            .collect();
        let triangles = (0..2 * n as i32).map(|i| [i, i + 1, i + 2]).collect();
        (points, triangles)
    }

    #[test]
    fn a_strip_is_divided_and_all_of_it_is_found() {
        let (points, triangles) = strip(100);
        let cells = Cells::divided(&points, &triangles);
        assert!(cells.cells.len() > 1 && !cells.endless);
        let mut needed = Cells::new(&points, &triangles);
        for i in 0..200 {
            let x = i as f32 / 2.0 + 0.2;
            let far = |t: u32| {
                let c = triangles[t as usize].map(|v| points[v as usize]);
                let middle = (c[0][0] + c[1][0] + c[2][0]) / 3.0;
                ((middle - x).abs(), t)
            };
            let found = Look::Divided(&cells)
                .nearest([x, 0.5, 1.0], None, far)
                .unwrap();
            let again = Look::AsNeeded(&mut needed).nearest([x, 0.5, 1.0], None, far);
            assert_eq!(again, Some(found));
            let least = (0..200).map(|t| far(t).0).fold(f32::INFINITY, f32::min);
            assert_eq!(found.0, least, "{x}");
        }
        assert!(
            Look::Divided(&cells)
                .nearest([0.0, 0.5, 9.0], Some(8.0), |t| (0.0, t))
                .is_none()
        );
        assert!(cells.meets([3.2, 0.5, -5.0], 6));
        assert!(!cells.meets([3.2, 0.5, 5.0], 6));
    }

    #[test]
    fn a_place_would_be_divided_without_end() {
        let points = vec![[1.0; 3]; 60];
        let many = |n: i32| (0..n).map(|i| [i, i + 1, i + 2]).collect::<Vec<_>>();
        assert!(Cells::divided(&points, &many(58)).endless);
        assert!(!Cells::divided(&points, &many(49)).endless);
        assert_eq!(Cells::divided(&points, &many(58)).first([1e9; 3]), Some(0));
    }

    #[test]
    fn equally_near_cells_come_in_the_heaps_order() {
        let mut heap = Heap::default();
        for cell in 0..5 {
            heap.add(1.0, cell);
        }
        let order: Vec<u32> = std::iter::from_fn(|| heap.take()).map(|c| c.1).collect();
        assert_eq!(order, [0, 4, 3, 2, 1]);
    }
}
