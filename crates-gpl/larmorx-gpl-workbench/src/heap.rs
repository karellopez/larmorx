// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2014 Washington University School of Medicine (Connectome Workbench 2.2.1,
// GPL-2.0-or-later). Translated to Rust for larmorx-gpl, 2026: Copyright 2026 Karel Lopez Vilaret.
//! Workbench's binary heap (`CaretSimpleMinHeap`): the order it gives equal keys in decides which
//! of two equally near triangles a point belongs to, so it is translated step by step.

/// A heap whose smallest key comes out first.
#[derive(Clone, Debug, Default)]
pub struct MinHeap<T> {
    heap: Vec<(f32, T)>,
}

impl<T: Copy> MinHeap<T> {
    /// Empties the heap and keeps its memory.
    pub fn clear(&mut self) {
        self.heap.clear();
    }

    /// Adds an item.
    pub fn push(&mut self, data: T, key: f32) {
        self.heap.push((key, data));
        let mut at = self.heap.len() - 1;
        while at > 0 {
            let above = (at - 1) >> 1;
            if key < self.heap[above].0 {
                self.heap[at] = self.heap[above];
                at = above;
            } else {
                break;
            }
        }
        self.heap[at] = (key, data);
    }

    /// Takes the item with the smallest key.
    pub fn pop(&mut self) -> Option<(f32, T)> {
        let last = self.heap.pop()?;
        if self.heap.is_empty() {
            return Some(last);
        }
        let first = self.heap[0];
        let (mut at, mut next) = (0, 1);
        while next < self.heap.len() {
            if next + 1 < self.heap.len() && self.heap[next + 1].0 < self.heap[next].0 {
                next += 1;
            }
            if self.heap[next].0 < last.0 {
                self.heap[at] = self.heap[next];
                at = next;
                next = (at << 1) + 1;
            } else {
                break;
            }
        }
        self.heap[at] = last;
        Some(first)
    }
}

/// Workbench's binary heap whose keys can change (`CaretMinHeap`): items are known by the ticket
/// [`TicketHeap::push`] gives.
#[derive(Clone, Debug, Default)]
pub struct TicketHeap {
    /// The keys and tickets.
    heap: Vec<(f32, u32)>,
    /// By ticket: the item and its place in the heap.
    items: Vec<(u32, u32)>,
    free: Vec<u32>,
}

impl TicketHeap {
    /// Empties the heap and keeps its memory.
    pub fn clear(&mut self) {
        self.heap.clear();
        self.items.clear();
        self.free.clear();
    }

    #[inline(always)]
    fn put(&mut self, at: usize, entry: (f32, u32)) {
        self.heap[at] = entry;
        self.items[entry.1 as usize].1 = at as u32;
    }

    fn up(&mut self, start: usize) {
        let entry = self.heap[start];
        let mut at = start;
        while at > 0 {
            let above = (at - 1) >> 1;
            if entry.0 < self.heap[above].0 {
                self.put(at, self.heap[above]);
                at = above;
            } else {
                break;
            }
        }
        self.put(at, entry);
    }

    fn down(&mut self, start: usize) {
        let entry = self.heap[start];
        let mut at = start;
        let mut next = 2 * at + 1;
        while next < self.heap.len() {
            if next + 1 < self.heap.len() && self.heap[next + 1].0 < self.heap[next].0 {
                next += 1;
            }
            if self.heap[next].0 < entry.0 {
                self.put(at, self.heap[next]);
                at = next;
                next = 2 * at + 1;
            } else {
                break;
            }
        }
        self.put(at, entry);
    }

    /// Adds an item and gives its ticket.
    pub fn push(&mut self, item: u32, key: f32) -> u32 {
        let ticket = self.free.pop().unwrap_or(self.items.len() as u32);
        if ticket as usize == self.items.len() {
            self.items.push((item, 0));
        } else {
            self.items[ticket as usize].0 = item;
        }
        self.heap.push((key, ticket));
        self.up(self.heap.len() - 1);
        ticket
    }

    /// Takes the item with the smallest key.
    pub fn pop(&mut self) -> Option<(f32, u32)> {
        let last = self.heap.pop()?;
        let first = if self.heap.is_empty() {
            last
        } else {
            let first = self.heap[0];
            self.heap[0] = last;
            self.down(0);
            first
        };
        self.free.push(first.1);
        Some((first.0, self.items[first.1 as usize].0))
    }

    /// Gives an item another key.
    pub fn change(&mut self, ticket: u32, key: f32) {
        let at = self.items[ticket as usize].1 as usize;
        let old = std::mem::replace(&mut self.heap[at].0, key);
        if old < key {
            self.down(at);
        } else {
            self.up(at);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_come_out_in_order() {
        let mut h = MinHeap::default();
        assert!(h.pop().is_none());
        for (i, k) in [5.0, 1.0, 4.0, 1.0, 3.0, 9.0, 0.5].into_iter().enumerate() {
            h.push(i, k);
        }
        let out: Vec<f32> = std::iter::from_fn(|| h.pop().map(|p| p.0)).collect();
        assert_eq!(out, [0.5, 1.0, 1.0, 3.0, 4.0, 5.0, 9.0]);
        h.push(1, f32::NAN);
        h.clear();
        assert!(h.pop().is_none());
    }

    #[test]
    fn keys_change() {
        let mut h = TicketHeap::default();
        let tickets: Vec<u32> = (0..20).map(|i| h.push(i, (i * 7 % 20) as f32)).collect();
        for (i, &t) in tickets.iter().enumerate() {
            h.change(t, (i * 3 % 20) as f32 - 5.0);
        }
        assert_eq!(h.pop(), Some((-5.0, 0)));
        let again = h.push(99, 30.0);
        h.change(again, -9.0);
        assert_eq!(h.pop(), Some((-9.0, 99)));
        let keys: Vec<f32> = std::iter::from_fn(|| h.pop().map(|p| p.0)).collect();
        assert_eq!(keys, (-4..15).map(|k| k as f32).collect::<Vec<_>>());
    }
}
