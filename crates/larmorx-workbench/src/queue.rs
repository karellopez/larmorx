// SPDX-License-Identifier: Apache-2.0
//! Things that wait with a number, the least first.
//!
//! Many may wait with the same number, and which of them comes first can decide a result (which voxels a way
//! passes, which of two equally far vertices is the nearer one). So the moves are those that the specification
//! gives for the search's cells (`specs/wb-surface-sphere-project-unproject.md` §5.3), and one whose number
//! gets less moves up from where it stands. (That voxels and vertices wait in the same way was observed:
//! `validation/investigations/workbench-cleanroom/ways.py`.)

/// A binary heap over things from 0 to n - 1.
pub struct Queue {
    /// The number, the thing, and whether it can move up.
    heap: Vec<(f32, u32, bool)>,
    /// Where each one stands that can.
    at: Vec<u32>,
}

/// Not waiting, or not where it can move up.
const NOWHERE: u32 = u32::MAX;

impl Queue {
    pub fn new(things: usize) -> Queue {
        Queue {
            heap: Vec::new(),
            at: vec![NOWHERE; things],
        }
    }

    pub fn clear(&mut self) {
        for (_, i, _) in self.heap.drain(..) {
            self.at[i as usize] = NOWHERE;
        }
    }

    #[inline(always)]
    fn set(&mut self, n: usize, entry: (f32, u32, bool)) {
        self.heap[n] = entry;
        if entry.2 {
            self.at[entry.1 as usize] = n as u32;
        }
    }

    fn up(&mut self, mut n: usize) {
        let entry = self.heap[n];
        while n > 0 {
            let above = (n - 1) / 2;
            if !(entry.0 < self.heap[above].0) {
                break;
            }
            self.set(n, self.heap[above]);
            n = above;
        }
        self.set(n, entry);
    }

    /// Lets something wait with a number that stays.
    pub fn wait(&mut self, value: f32, i: usize) {
        self.heap.push((value, i as u32, false));
        self.up(self.heap.len() - 1);
    }

    /// Whether something waits that can move up.
    #[inline(always)]
    pub fn stands(&self, i: usize) -> bool {
        self.at[i] != NOWHERE
    }

    /// Lets something wait, or moves it up to a lesser number.
    #[inline(always)]
    pub fn put(&mut self, value: f32, i: usize) {
        if self.stands(i) {
            let n = self.at[i] as usize;
            self.heap[n].0 = value;
            self.up(n);
        } else {
            self.heap.push((value, i as u32, true));
            self.up(self.heap.len() - 1);
        }
    }

    /// The first one.
    #[inline(always)]
    pub fn take(&mut self) -> Option<(f32, usize)> {
        let last = self.heap.pop()?;
        let first = self.heap.first().copied().unwrap_or(last);
        if first.2 {
            self.at[first.1 as usize] = NOWHERE;
        }
        if !self.heap.is_empty() {
            let mut n = 0;
            loop {
                let (a, b) = (2 * n + 1, 2 * n + 2);
                if a >= self.heap.len() {
                    break;
                }
                let below = if b < self.heap.len() && self.heap[b].0 < self.heap[a].0 {
                    b
                } else {
                    a
                };
                if !(self.heap[below].0 < last.0) {
                    break;
                }
                self.set(n, self.heap[below]);
                n = below;
            }
            self.set(n, last);
        }
        Some((first.0, first.1 as usize))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn equal_numbers_come_in_the_heaps_order() {
        let mut q = Queue::new(9);
        (0..5).for_each(|i| q.put(1.0, i));
        q.wait(0.5, 7);
        q.put(0.5, 3);
        let order: Vec<usize> = std::iter::from_fn(|| q.take()).map(|t| t.1).collect();
        assert_eq!(order, [7, 3, 4, 1, 0, 2]);
        assert!((0..9).all(|i| !q.stands(i)));
    }
}
