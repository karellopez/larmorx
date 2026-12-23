// SPDX-License-Identifier: Apache-2.0
//! Connected regions as runs of voxels along the rows: what the components (§15) and the clusters that only need their
//! sizes (§19's islands) are found with. A row of voxels becomes a few runs, two runs of neighbouring rows touch or not,
//! and a region is a set of runs: no volume of labels, and one walk through the voxels.

use super::map;

/// A run: `len` voxels from column `x` of a row, and its region's first run.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Run {
    pub(crate) x: u32,
    pub(crate) len: u32,
    root: u32,
}

/// Which voxels touch.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Touch {
    /// By a face.
    Faces,
    /// By a face or an edge.
    Edges,
    /// By a face, an edge or a corner.
    Corners,
}

/// The runs of a volume in memory order, joined into regions.
pub(crate) struct Regions {
    pub(crate) runs: Vec<Run>,
    /// The first run of each row (rows of slice after slice), and the number of runs.
    pub(crate) rows: Vec<u32>,
}

fn top(runs: &mut [Run], mut k: u32) -> u32 {
    while runs[k as usize].root != k {
        let up = runs[runs[k as usize].root as usize].root;
        runs[k as usize].root = up;
        k = up;
    }
    k
}

impl Regions {
    /// The regions of the voxels for which `on(y, z, row)` sets the row's flags.
    pub(crate) fn find(
        [w, h, d]: [usize; 3],
        touch: Touch,
        threads: usize,
        on: impl Fn(usize, usize, &mut [bool]) + Sync + Send,
    ) -> Regions {
        // each slice's runs (the walk through the voxels), then the joins (few)
        let slices = map(threads, (0..d).collect(), |z| {
            let mut flags = vec![false; w];
            let (mut runs, mut ends) = (Vec::new(), Vec::with_capacity(h));
            for y in 0..h {
                on(y, z, &mut flags);
                let mut x = 0;
                while let Some(from) = flags[x..].iter().position(|&f| f).map(|p| p + x) {
                    let to = flags[from..]
                        .iter()
                        .position(|&f| !f)
                        .map_or(w, |p| p + from);
                    runs.push((from as u32, (to - from) as u32));
                    x = to;
                }
                ends.push(runs.len() as u32);
            }
            (runs, ends)
        });
        let mut r = Regions {
            runs: Vec::with_capacity(slices.iter().map(|s| s.0.len()).sum()),
            rows: vec![0],
        };
        for (runs, ends) in slices {
            let first = r.runs.len() as u32;
            for (x, len) in runs {
                let root = r.runs.len() as u32;
                r.runs.push(Run { x, len, root });
            }
            r.rows.extend(ends.into_iter().map(|e| first + e));
        }
        let (edge, corner) = (touch != Touch::Faces, touch == Touch::Corners);
        for z in 0..d {
            for y in 0..h {
                if y > 0 {
                    r.join(z * h + y, z * h + y - 1, edge);
                }
                if z > 0 {
                    r.join(z * h + y, (z - 1) * h + y, edge);
                    if edge && y > 0 {
                        r.join(z * h + y, (z - 1) * h + y - 1, corner);
                    }
                    if edge && y + 1 < h {
                        r.join(z * h + y, (z - 1) * h + y + 1, corner);
                    }
                }
            }
        }
        for k in 0..r.runs.len() as u32 {
            let t = top(&mut r.runs, k);
            r.runs[k as usize].root = t;
        }
        r
    }

    /// Joins the runs of two rows that share a column (`beside`: or whose columns are neighbours).
    fn join(&mut self, a: usize, b: usize, beside: bool) {
        let (mut i, ie) = (self.rows[a], self.rows[a + 1]);
        let (mut j, je) = (self.rows[b], self.rows[b + 1]);
        let more = u32::from(beside);
        while i < ie && j < je {
            let (p, q) = (self.runs[i as usize], self.runs[j as usize]);
            let (pe, qe) = (p.x + p.len, q.x + q.len);
            if p.x < qe + more && q.x < pe + more {
                let (s, t) = (top(&mut self.runs, i), top(&mut self.runs, j));
                if s != t {
                    self.runs[s.max(t) as usize].root = s.min(t);
                }
            }
            if pe < qe {
                i += 1;
            } else {
                j += 1;
            }
        }
    }

    /// Each run with its row's number and its region (the region's first run's number).
    pub(crate) fn each_run(&self) -> impl Iterator<Item = (usize, usize, Run)> + '_ {
        self.rows.windows(2).enumerate().flat_map(move |(row, w)| {
            self.runs[w[0] as usize..w[1] as usize]
                .iter()
                .map(move |&r| (row, r.root as usize, r))
        })
    }
}
