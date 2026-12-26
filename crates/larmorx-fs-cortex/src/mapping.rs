// SPDX-License-Identifier: Apache-2.0
//! Values of one surface's vertices on another's, by their registered spheres (`specs/mri_surf2surf.md` §4): each target vertex takes
//! the values of the nearest source vertex; then, both ways, each source vertex that none took gives its own to its nearest target
//! vertex, and a target vertex has the mean of what it got.

use larmorx_fs_surf::threads::each;

use crate::nearest::{Cells, Search};

/// Which vertex gives its values to which.
pub struct Mapping {
    /// The source vertex each target vertex takes.
    pub from: Vec<u32>,
    /// The source vertices none took, in their order, and the target vertex each gives to.
    pub given: Vec<[u32; 2]>,
    /// How often each vertex was used.
    pub source_hits: Vec<u32>,
    pub target_hits: Vec<u32>,
}

impl Mapping {
    /// The first half: the target's vertices. The error: a vertex no source vertex is near.
    pub fn forward(
        source: &Cells,
        target: &Cells,
        how: Search,
        threads: usize,
    ) -> Result<Mapping, usize> {
        let from = source.nearest_to(target.points(), how, threads)?;
        let mut source_hits = vec![0; source.points().len()];
        for &s in &from {
            source_hits[s as usize] += 1;
        }
        Ok(Mapping {
            target_hits: vec![1; from.len()],
            from,
            given: Vec::new(),
            source_hits,
        })
    }

    /// The other half: the source's vertices none took.
    pub fn back(
        &mut self,
        source: &Cells,
        target: &Cells,
        how: Search,
        threads: usize,
    ) -> Result<(), usize> {
        let left: Vec<u32> = (0..self.source_hits.len() as u32)
            .filter(|&s| self.source_hits[s as usize] == 0)
            .collect();
        let points = left.iter().map(|&s| source.points().at(s as usize));
        let points = larmorx_fs_surf::Columns::from_triples(points.collect::<Vec<_>>().into_iter());
        let to = target
            .nearest_to(&points, how, threads)
            .map_err(|k| left[k] as usize)?;
        for (s, t) in left.into_iter().zip(to) {
            self.source_hits[s as usize] += 1;
            self.target_hits[t as usize] += 1;
            self.given.push([s, t]);
        }
        Ok(())
    }

    /// The target's values: `source` and `to` hold a `float` a vertex, frame after frame. `shared`: how many target vertices took each
    /// source vertex, whose values are then shared out among them, and what a target vertex gets is added and not averaged (the
    /// frames' totals stay: areas, volumes).
    pub fn apply(&self, source: &[u8], to: &mut [u8], shared: Option<&[u32]>, threads: usize) {
        let (n, m) = (self.source_hits.len(), self.from.len());
        let source = source.as_chunks::<4>().0;
        let to = to.as_chunks_mut::<4>().0;
        let several: Vec<(usize, f32)> = (self.target_hits.iter().enumerate())
            .filter(|(_, h)| **h > 1 && shared.is_none())
            .map(|(t, &h)| (t, h as f32))
            .collect();
        let frames = source.chunks(n.max(1)).zip(to.chunks_mut(m.max(1)));
        each(threads, frames.collect(), |(source, to)| {
            for (x, &s) in to.iter_mut().zip(&self.from) {
                // (added to 0, as FreeSurfer's sums begin: a 0 below 0 becomes one above)
                *x = (0.0 + f32::from_le_bytes(source[s as usize])).to_le_bytes();
            }
            if let Some(hits) = shared {
                for (x, &s) in to.iter_mut().zip(&self.from) {
                    let part = f32::from_le_bytes(source[s as usize]) / hits[s as usize] as f32;
                    *x = (0.0 + part).to_le_bytes();
                }
            }
            for &[s, t] in &self.given {
                let t = &mut to[t as usize];
                let sum = f32::from_le_bytes(*t) + f32::from_le_bytes(source[s as usize]);
                *t = sum.to_le_bytes();
            }
            for &(t, hits) in &several {
                to[t] = (f32::from_le_bytes(to[t]) / hits).to_le_bytes();
            }
        });
    }
}

/// How many vertices were used once, never, not once, and how often on average those not used once (FreeSurfer's four numbers).
pub fn counted(hits: &[u32]) -> (usize, usize, usize, f64) {
    let once = hits.iter().filter(|&&h| h == 1).count();
    let never = hits.iter().filter(|&&h| h == 0).count();
    let others = hits.len() - once;
    let sum: f64 = hits
        .iter()
        .filter(|&&h| h != 1)
        .map(|&h| f64::from(h))
        .sum();
    let mean = if others > 0 { sum / others as f64 } else { 0.0 };
    (once, never, others, mean)
}
