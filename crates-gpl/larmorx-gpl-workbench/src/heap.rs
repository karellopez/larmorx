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
}
