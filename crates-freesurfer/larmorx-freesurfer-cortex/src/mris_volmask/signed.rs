// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The signs of a volume's distances to a surface (`mris_volmask.cpp` 590-786, the second half of
//! `ComputeSurfaceDistanceFunction`): negative outside, positive inside.
//!
//! FreeSurfer visits the voxels with x slowest and z fastest. A voxel not seen before is tested
//! against the surface (`fs.surf`'s `obbtree`), then its answer spreads: to its six neighbours when
//! its distance is above 1, from those on in the same way. So every group of voxels farther than 1
//! that touch by their sides has the answer of its first voxel in that order; a voxel within 1 has
//! the answer of the earliest group beside it when that group starts before it, else its own.
//! [`apply_signs`] works that out from the rows' runs, tests the voxels on the threads and gives
//! the same signs; [`plain`] is FreeSurfer's own loop, for a test that gives no answer (0: the
//! voxel then counts as not seen) and for the tests.

use std::collections::VecDeque;

use larmorx_freesurfer_surf::par;

/// The voxels tested: all, outside, inside, without an answer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tested {
    pub all: i32,
    pub outside: i32,
    pub inside: i32,
    pub zeros: i32,
}

impl Tested {
    fn count(&mut self, res: i32) {
        self.all += 1;
        match res {
            -1 => self.outside += 1,
            1 => self.inside += 1,
            _ => self.zeros += 1,
        }
    }
}

/// Voxels of a row farther than 1 from the surface: from `x0` to before `x1`, and their group.
#[derive(Clone, Copy)]
struct Run {
    x0: u32,
    x1: u32,
    group: u32,
}

/// The runs of every row (y fastest), `starts[r]..starts[r + 1]` those of row `r`.
struct Runs {
    runs: Vec<Run>,
    starts: Vec<u32>,
}

impl Runs {
    fn row(&self, r: usize) -> &[Run] {
        &self.runs[self.starts[r] as usize..self.starts[r + 1] as usize]
    }

    /// The group of the voxel `x` of row `r`.
    fn group(&self, r: usize, x: u32) -> Option<u32> {
        let row = self.row(r);
        let k = row.partition_point(|run| run.x1 <= x);
        row.get(k).filter(|run| run.x0 <= x).map(|run| run.group)
    }
}

/// The root of a group and a shorter way to it.
fn root(parent: &mut [u32], mut k: u32) -> u32 {
    while parent[k as usize] != k {
        parent[k as usize] = parent[parent[k as usize] as usize];
        k = parent[k as usize];
    }
    k
}

/// The rows' runs, joined into groups.
fn find_runs(dist: &[f32], [w, h, d]: [usize; 3], threads: usize) -> Runs {
    let slabs = slabs(d, threads);
    let found = par::run_parts(&slabs, slabs.clone(), |z0, z1, _| {
        let mut runs = Vec::new();
        let mut ends = Vec::with_capacity((z1 - z0) * h);
        for row in dist[z0 * h * w..z1 * h * w].chunks_exact(w) {
            let mut x = 0;
            while let Some(n) = row[x..].iter().position(|&v| v > 1.0) {
                let x0 = x + n;
                let x1 = row[x0..]
                    .iter()
                    .position(|&v| v <= 1.0)
                    .map_or(w, |n| x0 + n);
                runs.push(Run {
                    x0: x0 as u32,
                    x1: x1 as u32,
                    group: 0,
                });
                x = x1;
                if x == w {
                    break;
                }
            }
            ends.push(runs.len() as u32);
        }
        (runs, ends)
    });
    let mut all = Runs {
        runs: Vec::new(),
        starts: vec![0],
    };
    for (runs, ends) in found {
        let n = all.runs.len() as u32;
        all.runs.extend(runs);
        all.starts.extend(ends.iter().map(|e| e + n));
    }
    let mut parent: Vec<u32> = (0..all.runs.len() as u32).collect();
    for r in 0..h * d {
        for before in [(r % h > 0).then(|| r - 1), (r >= h).then(|| r - h)] {
            let Some(q) = before else { continue };
            let (mut a, mut b) = (all.starts[r], all.starts[q]);
            while a < all.starts[r + 1] && b < all.starts[q + 1] {
                let (s, t) = (all.runs[a as usize], all.runs[b as usize]);
                if s.x0 < t.x1 && t.x0 < s.x1 {
                    let (i, j) = (root(&mut parent, a), root(&mut parent, b));
                    let (low, high) = (i.min(j), i.max(j));
                    parent[high as usize] = low;
                }
                if s.x1 < t.x1 { a += 1 } else { b += 1 }
            }
        }
    }
    for k in 0..parent.len() as u32 {
        let g = root(&mut parent, k);
        all.runs[k as usize].group = g;
    }
    all
}

/// Contiguous slices, one part a thread.
fn slabs(d: usize, threads: usize) -> Vec<(usize, usize)> {
    let t = threads.clamp(1, d.max(1));
    (0..t).map(|k| (k * d / t, (k + 1) * d / t)).collect()
}

/// The voxels of a part that are within 1, and their signs.
type Near = Vec<(usize, i32)>;
/// A part's number, its voxels and its [`Near`].
type Share<'a> = (usize, &'a mut [f32], Near);

/// The signs put on `dist` (x fastest), `inside(x, y, z)` being the test of a voxel; how many were
/// tested.
pub fn apply_signs<F>(dist: &mut [f32], dims: [usize; 3], threads: usize, inside: F) -> Tested
where
    F: Fn(i32, i32, i32) -> i32 + Sync,
{
    let [w, h, d] = dims;
    let runs = find_runs(dist, dims, threads);
    // a voxel's place in FreeSurfer's order
    let place = |x: usize, y: usize, z: usize| ((x * h + y) * d + z) as u64;
    let mut first = vec![u64::MAX; runs.runs.len()];
    for r in 0..h * d {
        for run in runs.row(r) {
            let f = &mut first[run.group as usize];
            *f = (*f).min(place(run.x0 as usize, r % h, r / h));
        }
    }
    let test = |p: u64| {
        let (xy, z) = (p as usize / d, p as usize % d);
        inside((xy / h) as i32, (xy % h) as i32, z as i32)
    };
    let mut tested = Tested::default();
    let sign: Vec<i32> = first
        .iter()
        .map(|&p| {
            if p == u64::MAX {
                return 0;
            }
            let s = test(p);
            tested.count(s);
            s
        })
        .collect();
    // the voxels within 1, in slices whose work is about the same: many short parts, dealt out
    let nparts = if threads > 1 { d } else { 1 };
    let parts = slabs(d, nparts);
    let near = |z0: usize, z1: usize| {
        let mut out: Near = Vec::new();
        let mut tested = Tested::default();
        for z in z0..z1 {
            for y in 0..h {
                let r = z * h + y;
                let mut x = 0;
                for run in runs
                    .row(r)
                    .iter()
                    .map(|r| (r.x0 as usize, r.x1 as usize))
                    .chain([(w, w)])
                {
                    for x in x..run.0 {
                        let beside = [
                            (x > 0).then(|| (r, x - 1)),
                            (x + 1 < w).then(|| (r, x + 1)),
                            (y > 0).then(|| (r - 1, x)),
                            (y + 1 < h).then(|| (r + 1, x)),
                            (z > 0).then(|| (r - h, x)),
                            (z + 1 < d).then(|| (r + h, x)),
                        ];
                        let group = beside
                            .into_iter()
                            .flatten()
                            .filter(|&(r, x)| dist[r * w + x] > 1.0)
                            .filter_map(|(r, x)| runs.group(r, x as u32))
                            .min_by_key(|&g| first[g as usize]);
                        let s = match group {
                            Some(g) if first[g as usize] < place(x, y, z) => sign[g as usize],
                            _ => {
                                let s = inside(x as i32, y as i32, z as i32);
                                tested.count(s);
                                s
                            }
                        };
                        out.push((r * w + x, s));
                    }
                    x = run.1;
                }
            }
        }
        (out, tested)
    };
    let mut shares: Vec<(Near, Tested)> = Vec::new();
    par::map_blocks_ordered(
        threads,
        parts.len(),
        |k| near(parts[k].0, parts[k].1),
        |s| shares.push(s),
    );
    for (_, t) in &shares {
        tested.all += t.all;
        tested.outside += t.outside;
        tested.inside += t.inside;
        tested.zeros += t.zeros;
    }
    if tested.zeros > 0 {
        return plain(dist, dims, inside);
    }
    let cuts: Vec<(usize, usize)> = parts.iter().map(|&(a, b)| (a * h * w, b * h * w)).collect();
    let views = par::cut(dist, &cuts);
    let items: Vec<_> = views.into_iter().zip(shares).collect();
    let each = slabs(d, threads);
    let mut grouped: Vec<Vec<Share>> = each.iter().map(|_| Vec::new()).collect();
    for (k, (view, (list, _))) in items.into_iter().enumerate() {
        let t = each.iter().position(|&(_, b)| parts[k].0 < b).unwrap_or(0);
        grouped[t].push((k, view, list));
    }
    par::run_parts(&each, grouped, |_, _, views| {
        for (k, view, list) in views {
            let (z0, z1) = parts[k];
            for r in z0 * h..z1 * h {
                let row = &mut view[(r - z0 * h) * w..][..w];
                for run in runs.row(r) {
                    if sign[run.group as usize] < 0 {
                        for v in &mut row[run.x0 as usize..run.x1 as usize] {
                            *v = -*v;
                        }
                    }
                }
            }
            for (at, s) in list {
                let v = &mut view[at - z0 * h * w];
                *v *= s as f32;
            }
        }
    });
    tested
}

/// FreeSurfer's loop: the voxels with x slowest and z fastest, each unseen one tested and its answer
/// spread through a queue; an answer of 0 leaves its voxels unseen, their distance 0.
pub fn plain<F>(dist: &mut [f32], [w, h, d]: [usize; 3], inside: F) -> Tested
where
    F: Fn(i32, i32, i32) -> i32,
{
    let mut visited = vec![0i8; dist.len()];
    let mut queue: VecDeque<(usize, usize, usize)> = VecDeque::new();
    let mut tested = Tested::default();
    let at = |x: usize, y: usize, z: usize| (z * h + y) * w + x;
    for i in 0..w {
        for j in 0..h {
            for k in 0..d {
                if visited[at(i, j, k)] != 0 {
                    continue;
                }
                let res = inside(i as i32, j as i32, k as i32);
                tested.count(res);
                queue.push_back((i, j, k));
                while let Some((x, y, z)) = queue.pop_front() {
                    let n = at(x, y, z);
                    if visited[n] != 0 {
                        continue;
                    }
                    visited[n] = res as i8;
                    let v = dist[n];
                    dist[n] = v * res as f32;
                    if v > 1.0 {
                        let beside = [
                            (x > 0).then(|| (x - 1, y, z)),
                            (y > 0).then(|| (x, y - 1, z)),
                            (z > 0).then(|| (x, y, z - 1)),
                            (x + 1 < w).then(|| (x + 1, y, z)),
                            (y + 1 < h).then(|| (x, y + 1, z)),
                            (z + 1 < d).then(|| (x, y, z + 1)),
                        ];
                        for (x, y, z) in beside.into_iter().flatten() {
                            if visited[at(x, y, z)] == 0 {
                                queue.push_back((x, y, z));
                            }
                        }
                    }
                }
            }
        }
    }
    tested
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_runs_give_freesurfers_loop_at_any_thread_count() {
        let mut s = 11u64;
        let mut u = || {
            s = s
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (s >> 40) as f64 / (1u64 << 24) as f64
        };
        for case in 0..60 {
            let dims = [3 + case % 7, 4 + case % 5, 2 + case % 9];
            let n = dims.iter().product::<usize>();
            // from mostly near to mostly far, so that groups join in many ways
            let share = u();
            let dist: Vec<f32> = (0..n)
                .map(|_| {
                    if u() < share {
                        1.5
                    } else {
                        (u() * 1.001) as f32
                    }
                })
                .collect();
            let answers: Vec<i32> = (0..n).map(|_| if u() < 0.5 { -1 } else { 1 }).collect();
            for zero in [false, true] {
                let ask = |x: i32, y: i32, z: i32| {
                    let at = (z as usize * dims[1] + y as usize) * dims[0] + x as usize;
                    if zero && at % 13 == 5 { 0 } else { answers[at] }
                };
                let mut want = dist.clone();
                let t0 = plain(&mut want, dims, ask);
                for threads in [1, 2, 3, 8] {
                    let mut got = dist.clone();
                    let t1 = apply_signs(&mut got, dims, threads, ask);
                    assert_eq!(t0, t1, "case {case}, zero {zero}, {threads} threads");
                    assert!(
                        got.iter()
                            .zip(&want)
                            .all(|(a, b)| a.to_bits() == b.to_bits()),
                        "case {case}, zero {zero}, {threads} threads"
                    );
                }
            }
        }
    }
}
