// SPDX-License-Identifier: Apache-2.0
//! The edges in the order they are split or contracted (`specs/mris_remesh.md` §3): by length, then by number.
//!
//! The specification's queue is a heap of every edge. Lengths that are numbers leave no freedom in the order, so only the edges past the
//! limit are kept, sorted once; the few whose length has changed since wait in a heap beside them. A length that is no number makes the
//! order the heap's own: then it is that heap, step by step.

use std::cmp::Ordering;
use std::collections::BinaryHeap;

/// A length and an edge's number.
pub(super) type Entry = (f64, u32);

/// Which edges come first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum First {
    Longest,
    Shortest,
}

/// `a < b` as C++ compares pairs: of two lengths neither of which is below the other (equal, or one no number) the edges decide.
fn below(a: &Entry, b: &Entry) -> bool {
    a.0 < b.0 || b.0.partial_cmp(&a.0) != Some(Ordering::Less) && a.1 < b.1
}

impl First {
    /// Whether `a` stands behind `b`.
    fn behind(self, a: &Entry, b: &Entry) -> bool {
        match self {
            First::Longest => below(a, b),
            First::Shortest => below(b, a),
        }
    }

    /// Whether a length lies past the limit, where the edges are worked on.
    fn past(self, length: f64, limit: f64) -> bool {
        match self {
            First::Longest => length > limit,
            First::Shortest => length < limit,
        }
    }
}

/// An entry that the heap of the standard library puts in the queue's order; its length is a number.
struct Again(Entry, First);

impl PartialEq for Again {
    fn eq(&self, other: &Again) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}

impl Eq for Again {}

impl PartialOrd for Again {
    fn partial_cmp(&self, other: &Again) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Again {
    fn cmp(&self, other: &Again) -> Ordering {
        match (
            self.1.behind(&self.0, &other.0),
            self.1.behind(&other.0, &self.0),
        ) {
            (true, _) => Ordering::Less,
            (_, true) => Ordering::Greater,
            _ => Ordering::Equal,
        }
    }
}

enum Kept {
    /// Sorted, the first at the end; those that came again.
    Sorted(Vec<Entry>, BinaryHeap<Again>),
    /// A heap as libstdc++ keeps it.
    Heap(Vec<Entry>),
}

pub(super) struct Queue {
    first: First,
    limit: f64,
    kept: Kept,
}

impl Queue {
    /// A queue of `all`, which stand in the edges' order; [`Queue::next`] gives those past `limit`.
    pub fn new(first: First, limit: f64, all: impl Iterator<Item = Entry> + Clone) -> Queue {
        let kept = if limit.is_nan() {
            Kept::Sorted(Vec::new(), BinaryHeap::new())
        } else if all.clone().any(|(l, _)| l.is_nan()) {
            let mut heap = Vec::new();
            for e in all {
                heap.push(e);
                let last = heap.len() - 1;
                rise(&mut heap, last, e, first);
            }
            Kept::Heap(heap)
        } else {
            let mut list: Vec<Entry> = all.filter(|&(l, _)| first.past(l, limit)).collect();
            list.sort_unstable_by(|a, b| {
                let by_length = a.0.total_cmp(&b.0).then(a.1.cmp(&b.1));
                match first {
                    First::Longest => by_length,
                    First::Shortest => by_length.reverse(),
                }
            });
            Kept::Sorted(list, BinaryHeap::new())
        };
        Queue { first, limit, kept }
    }

    /// The first edge, when its length is past the limit.
    pub fn next(&mut self) -> Option<Entry> {
        match &mut self.kept {
            Kept::Sorted(list, again) => match (list.last(), again.peek()) {
                (Some(a), Some(b)) if self.first.behind(a, &b.0) => again.pop().map(|e| e.0),
                (None, _) => again.pop().map(|e| e.0),
                _ => list.pop(),
            },
            Kept::Heap(heap) => {
                let top = *heap.first()?;
                if !self.first.past(top.0, self.limit) {
                    return None;
                }
                let e = heap.pop()?;
                if !heap.is_empty() {
                    let hole = sink(heap, self.first);
                    rise(heap, hole, e, self.first);
                }
                Some(top)
            }
        }
    }

    /// An edge whose length has changed since.
    pub fn again(&mut self, e: Entry) {
        match &mut self.kept {
            Kept::Sorted(_, again) => {
                // (never the first before the end otherwise)
                if self.first.past(e.0, self.limit) {
                    again.push(Again(e, self.first));
                }
            }
            Kept::Heap(heap) => {
                heap.push(e);
                let last = heap.len() - 1;
                rise(heap, last, e, self.first);
            }
        }
    }
}

/// The entry into the hole at `k`, or as far up as its parents stand behind it.
fn rise(heap: &mut [Entry], mut k: usize, e: Entry, first: First) {
    while k > 0 && first.behind(&heap[(k - 1) / 2], &e) {
        heap[k] = heap[(k - 1) / 2];
        k = (k - 1) / 2;
    }
    heap[k] = e;
}

/// The hole at the root moved down to a leaf.
fn sink(heap: &mut [Entry], first: First) -> usize {
    let n = heap.len();
    let mut k = 0;
    while 2 * k + 2 < n {
        let mut child = 2 * k + 2;
        if first.behind(&heap[child], &heap[child - 1]) {
            child -= 1;
        }
        heap[k] = heap[child];
        k = child;
    }
    if 2 * k + 2 == n {
        heap[k] = heap[2 * k + 1];
        k = 2 * k + 1;
    }
    k
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The sorted list with its few that come again gives what the heap gives, equal lengths too.
    #[test]
    fn the_same_order_as_the_heap() {
        let mut x = 7u64;
        let mut draw = |n: u64| {
            x = x
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (x >> 33) % n
        };
        for first in [First::Longest, First::Shortest] {
            for n in [0, 1, 2, 3, 50, 777] {
                let all: Vec<Entry> = (0..n).map(|e| (draw(40) as f64 / 4.0, e as u32)).collect();
                let limit = 5.0;
                let mut a = Queue::new(first, limit, all.iter().copied());
                let mut heap = Vec::new();
                for &e in &all {
                    heap.push(e);
                    let last = heap.len() - 1;
                    rise(&mut heap, last, e, first);
                }
                let mut b = Queue {
                    first,
                    limit,
                    kept: Kept::Heap(heap),
                };
                for k in 0.. {
                    let (x, y) = (a.next(), b.next());
                    assert_eq!(x, y);
                    let Some((_, e)) = x else { break };
                    if k % 3 == 0 && k < 400 {
                        let e = (draw(60) as f64 / 4.0, e);
                        a.again(e);
                        b.again(e);
                    }
                }
            }
        }
    }
}
