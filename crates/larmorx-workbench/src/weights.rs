// SPDX-License-Identifier: Apache-2.0
//! For each of many places, the vertices or voxels it gets its value from and what each counts.

use rayon::prelude::*;

/// A vertex or a voxel, and its weight.
pub type Entry = (u32, f32);

/// Lists of weights, one behind the other.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Weights {
    pub(crate) start: Vec<u32>,
    pub(crate) entries: Vec<Entry>,
}

impl Weights {
    /// The list of a place.
    pub fn of(&self, v: usize) -> &[Entry] {
        &self.entries[self.start[v] as usize..self.start[v + 1] as usize]
    }

    /// How many lists there are.
    pub fn rows(&self) -> usize {
        self.start.len() - 1
    }

    /// Empty lists.
    pub fn none(rows: usize) -> Weights {
        Weights {
            start: vec![0; rows + 1],
            entries: Vec::new(),
        }
    }

    /// Lists made by `row`, each for itself.
    pub fn made(n: usize, row: impl Fn(usize, &mut Vec<Entry>) + Sync) -> Weights {
        Weights::made_with(n, 1 << 12, || (), |(), v, entries| row(v, entries))
    }

    /// Lists made by `row` with something that every thread has for itself; `some`: how many at a time.
    pub fn made_with<S>(
        n: usize,
        some: usize,
        own: impl Fn() -> S + Sync + Send,
        row: impl Fn(&mut S, usize, &mut Vec<Entry>) + Sync,
    ) -> Weights {
        let parts: Vec<(Vec<u32>, Vec<Entry>)> = (0..n.div_ceil(some))
            .into_par_iter()
            .map_init(&own, |own, k| {
                let (mut ends, mut entries) =
                    (Vec::with_capacity(some), Vec::with_capacity(4 * some));
                for v in k * some..((k + 1) * some).min(n) {
                    row(own, v, &mut entries);
                    ends.push(entries.len() as u32);
                }
                (ends, entries)
            })
            .collect();
        let mut out = Weights {
            start: Vec::with_capacity(n + 1),
            entries: Vec::with_capacity(parts.iter().map(|p| p.1.len()).sum()),
        };
        out.start.push(0);
        for (ends, entries) in parts {
            let base = out.entries.len() as u32;
            out.start.extend(ends.into_iter().map(|e| base + e));
            out.entries.extend(entries);
        }
        out
    }
}
