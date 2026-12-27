// SPDX-License-Identifier: Apache-2.0
//! Points counted in the voxels they fall in, for many labels at once (spec §3).
//!
//! FreeSurfer keeps a volume a label. The points of a label are few beside a volume's voxels, so here a list of the voxels met takes
//! its place: every point gives its voxel and its label as one number, points that follow each other in one voxel are counted as they
//! come, and the sorted list has each voxel's labels side by side.

use larmorx_fs_surf::threads::each;
use rayon::slice::ParallelSliceMut;

/// The points of a job.
const PIECE: usize = 2048;
/// The greatest count FreeSurfer's 16 bits hold.
pub(super) const MOST: u32 = 32_767;

/// A label's point.
#[derive(Clone, Copy, Debug)]
pub(super) struct Point {
    pub at: [f32; 3],
    /// The way it goes for each millimetre, or each part of the thickness, of a depth.
    pub normal: [f32; 3],
    pub thickness: f32,
    pub stat: f32,
    pub label: u32,
}

/// The depths each point is taken at, and what a depth is a part of.
#[derive(Clone, Debug, Default)]
pub(super) struct Depths {
    pub of: Vec<f32>,
    pub fraction: bool,
}

/// The first three rows of the matrix from a point to a voxel, and the grid's extent.
#[derive(Clone, Copy, Debug)]
pub(super) struct Grid {
    pub rows: [[f32; 4]; 3],
    pub extent: [i32; 3],
}

impl Grid {
    /// The voxel of a place, rounded half to even, inside the grid or not.
    #[inline]
    pub fn voxel(&self, at: [f32; 3]) -> ([i32; 3], bool) {
        let voxel = self.rows.map(|m| {
            let v = m[0] * at[0] + m[1] * at[1] + m[2] * at[2] + m[3];
            // (what no `int` holds is outside)
            let v = f64::from(v).round_ties_even();
            if v.abs() < 2_147_483_648.0 {
                v as i32
            } else {
                i32::MIN
            }
        });
        let inside = (0..3).all(|k| voxel[k] >= 0 && voxel[k] < self.extent[k]);
        (voxel, inside)
    }

    /// The voxel's number in the volume.
    #[inline]
    pub fn number(&self, v: [i32; 3]) -> u64 {
        let [w, h, _] = self.extent.map(|n| n as u64);
        v[0] as u64 + w * (v[1] as u64 + h * v[2] as u64)
    }
}

impl Point {
    /// Its place at a depth.
    #[inline]
    pub fn deep(&self, d: f32, fraction: bool) -> [f32; 3] {
        let r = if fraction { d * self.thickness } else { d };
        std::array::from_fn(|k| self.at[k] + r * self.normal[k])
    }
}

/// What the points of a piece give.
#[derive(Default)]
struct Part {
    runs: Vec<(u64, u32)>,
    stats: Vec<(u64, f32)>,
}

/// The counts of a voxel's label.
pub(super) struct Hits {
    labels: u64,
    /// The voxel and the label as one number, and its points, sorted.
    runs: Vec<(u64, u32)>,
}

impl Hits {
    /// Counts points; `stat` gets each point's voxel and number, in the points' order.
    pub fn count(
        points: &[Point],
        grid: &Grid,
        depths: Option<&Depths>,
        labels: usize,
        threads: usize,
        mut stat: Option<&mut dyn FnMut(u64, f32)>,
    ) -> Hits {
        let many = labels.max(1) as u64;
        let wanted = stat.is_some();
        let mut parts: Vec<Part> = Vec::new();
        parts.resize_with(points.len().div_ceil(PIECE), Part::default);
        let jobs = parts.iter_mut().zip(points.chunks(PIECE)).collect();
        each(threads, jobs, |(to, piece): (&mut Part, &[Point])| {
            for x in piece {
                let mut one = |at: [f32; 3]| {
                    let (voxel, inside) = grid.voxel(at);
                    if !inside {
                        return;
                    }
                    let n = grid.number(voxel);
                    let key = n * many + u64::from(x.label);
                    match to.runs.last_mut() {
                        Some(last) if last.0 == key => last.1 += 1,
                        _ => to.runs.push((key, 1)),
                    }
                    if wanted {
                        to.stats.push((n, x.stat));
                    }
                };
                match depths {
                    None => one(x.at),
                    Some(d) => d.of.iter().for_each(|&r| one(x.deep(r, d.fraction))),
                }
            }
        });
        if let Some(stat) = &mut stat {
            for part in &parts {
                part.stats.iter().for_each(|&(n, v)| stat(n, v));
            }
        }
        let mut runs = Vec::with_capacity(parts.iter().map(|p| p.runs.len()).sum());
        for part in parts {
            runs.extend_from_slice(&part.runs);
        }
        if threads > 1 && runs.len() > 1 << 15 {
            larmorx_fs_surf::threads::team(threads, || runs.par_sort_unstable());
        } else {
            runs.sort_unstable();
        }
        runs.dedup_by(|b, a| {
            let same = a.0 == b.0;
            if same {
                a.1 += b.1;
            }
            same
        });
        Hits { labels: many, runs }
    }

    /// Whether a label has more points in a voxel than FreeSurfer can count.
    pub fn overflows(&self) -> bool {
        self.runs.iter().any(|r| r.1 > MOST)
    }

    /// Every count: the voxel, the label (from 0 on), its points as FreeSurfer's 16 bits hold them (`wrapped`), or the most they hold.
    pub fn each(&self, wrapped: bool) -> impl Iterator<Item = (usize, usize, i16)> + '_ {
        self.runs.iter().map(move |&(key, n)| {
            let n = if wrapped {
                n as i16
            } else {
                n.min(MOST) as i16
            };
            let (voxel, label) = (key / self.labels, key % self.labels);
            (voxel as usize, label as usize, n)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_on_any_number_of_threads() {
        let grid = Grid {
            rows: [
                [0.5, 0.0, 0.0, 2.0],
                [0.0, 0.5, 0.0, 2.0],
                [0.0, 0.0, 0.5, 2.0],
            ],
            extent: [5, 5, 5],
        };
        let points: Vec<Point> = (0..9000u32)
            .map(|k| Point {
                at: [k % 11, k % 7, k % 5].map(|v| v as f32 - 4.0),
                normal: [0.0, 0.0, 1.0],
                thickness: 2.0,
                stat: k as f32,
                label: k % 3,
            })
            .collect();
        let depths = Depths {
            of: vec![0.0, 0.5, 1.0],
            fraction: true,
        };
        let mut before = None;
        for threads in [1, 3] {
            let mut last = vec![-1.0; 125];
            let mut keep = |n: u64, v: f32| last[n as usize] = v;
            let hits = Hits::count(&points, &grid, Some(&depths), 3, threads, Some(&mut keep));
            let mut slow = vec![[0i32; 3]; 125];
            let mut stat = vec![-1.0; 125];
            for x in &points {
                for &d in &depths.of {
                    let (v, inside) = grid.voxel(x.deep(d, true));
                    if inside {
                        let n = grid.number(v) as usize;
                        slow[n][x.label as usize] += 1;
                        stat[n] = x.stat;
                    }
                }
            }
            let mut fast = vec![[0i32; 3]; 125];
            hits.each(false)
                .for_each(|(v, l, n)| fast[v][l] = i32::from(n));
            assert_eq!(fast, slow);
            assert_eq!(last, stat);
            assert!(before.is_none_or(|b| b == hits.runs));
            before = Some(hits.runs);
        }
    }

    #[test]
    fn halves_go_to_the_even_voxel() {
        let grid = Grid {
            rows: [
                [1.0, 0.0, 0.0, 0.0],
                [0.0, 1.0, 0.0, 0.0],
                [0.0, 0.0, 1.0, 0.0],
            ],
            extent: [4; 3],
        };
        assert_eq!(grid.voxel([0.5, 1.5, 2.5]), ([0, 2, 2], true));
        assert!(grid.voxel([-0.5, 0.0, 3.4]).1);
        assert_eq!(grid.voxel([f32::NAN; 3]), ([i32::MIN; 3], false));
        assert_eq!(grid.voxel([1.0, -2.0, 3e9]), ([1, -2, i32::MIN], false));
    }
}
