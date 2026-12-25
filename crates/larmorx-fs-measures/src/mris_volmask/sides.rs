// SPDX-License-Identifier: Apache-2.0
//! Which voxels lie inside a surface (`specs/mris_volmask.md` §3).
//!
//! FreeSurfer tests a voxel and lets its answer flow through the voxels farther than 1 from the surface, until every voxel has one. Here
//! nothing flows. The voxels farther than 1 fall into connected groups; of each only the first in FreeSurfer's order (the columns slowest)
//! can have been tested. A voxel within 1 of the surface has the answer of the neighbouring group that began first, if that began before
//! the voxel's own turn; else its own. So each answer is known by itself, on any thread, and where a surface crosses itself it is still
//! FreeSurfer's.

use larmorx_fs_surf::threads::each;

use super::bits::{Bits, clear_runs, fill};
use super::near::{Placed, cross, dot, sub};
use super::view::{self, View};

/// The answers for one surface.
pub(crate) struct Sides {
    /// The voxels inside.
    pub inside: Bits,
    /// The voxels without an answer (FS-1908), which FreeSurfer gives the distance 0; empty when each has one.
    pub without: Vec<[u32; 3]>,
    /// Whether a voxel's line had to go through another face than the first one that its line can cross.
    pub another: bool,
}

/// A run of far voxels in a row, and its group (first another run, at last the group's number).
#[derive(Clone, Copy, Debug)]
pub(super) struct Run {
    pub from: u32,
    pub to: u32,
    pub group: u32,
}

/// The runs of every row and the groups they make.
pub(super) struct Far {
    runs: Vec<Run>,
    /// Each row's place in `runs`.
    row: Vec<u32>,
    /// Each group's first voxel in FreeSurfer's order.
    pub begins: Vec<u64>,
}

/// A voxel's turn in FreeSurfer's order: the columns slowest, the slices fastest.
fn turn(dims: [usize; 3], x: usize, y: usize, z: usize) -> u64 {
    ((x * dims[1] + y) * dims[2] + z) as u64
}

fn root(runs: &mut [Run], mut k: u32) -> u32 {
    while runs[k as usize].group != k {
        let up = runs[k as usize].group;
        runs[k as usize].group = runs[up as usize].group;
        k = up;
    }
    k
}

impl Far {
    pub fn new(near: &Bits) -> Far {
        let [w, h, d] = near.dims;
        let mut runs: Vec<Run> = Vec::with_capacity(4 * h * d);
        let mut row = Vec::with_capacity(h * d + 1);
        for z in 0..d {
            for y in 0..h {
                row.push(runs.len() as u32);
                clear_runs(near.row(y, z), w, |from, to| {
                    runs.push(Run {
                        from: from as u32,
                        to: to as u32,
                        group: runs.len() as u32,
                    });
                });
            }
        }
        row.push(runs.len() as u32);
        // rows side by side: runs that touch are of one group
        let mut join = |a: usize, b: usize| {
            let (mut i, mut j) = (row[a], row[b]);
            while i < row[a + 1] && j < row[b + 1] {
                let (p, q) = (runs[i as usize], runs[j as usize]);
                if p.from < q.to && q.from < p.to {
                    let (r, s) = (root(&mut runs, i), root(&mut runs, j));
                    runs[r.max(s) as usize].group = r.min(s);
                }
                if p.to <= q.to {
                    i += 1;
                } else {
                    j += 1;
                }
            }
        };
        for z in 0..d {
            for y in 0..h {
                if y > 0 {
                    join(z * h + y, z * h + y - 1);
                }
                if z > 0 {
                    join(z * h + y, (z - 1) * h + y);
                }
            }
        }
        let mut begins = Vec::new();
        let mut at = 0;
        for z in 0..d {
            for y in 0..h {
                while at < row[z * h + y + 1] {
                    let turn = turn(near.dims, runs[at as usize].from as usize, y, z);
                    let up = runs[at as usize].group;
                    // (a run's group is itself or a run before it, whose number is there by now)
                    let g = if up == at {
                        begins.push(turn);
                        begins.len() - 1
                    } else {
                        runs[up as usize].group as usize
                    };
                    begins[g] = begins[g].min(turn);
                    runs[at as usize].group = g as u32;
                    at += 1;
                }
            }
        }
        Far { runs, row, begins }
    }

    pub fn of(&self, row: usize) -> &[Run] {
        &self.runs[self.row[row] as usize..self.row[row + 1] as usize]
    }
}

/// The test of single voxels.
struct Test<'a> {
    s: &'a Placed<'a>,
    bounds: [[f64; 3]; 2],
    view: Option<View<'a>>,
    /// The first face whose plane a line can cross at all, and its unit normal.
    face: usize,
    normal: [f64; 3],
    reproduce: bool,
}

/// A test's answer.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Answer {
    Inside,
    Outside,
    None,
}

fn centre_of(s: &Placed, f: usize) -> [f64; 3] {
    let [a, b, c] = s.corners(f);
    [0, 1, 2].map(|k| (a[k] + b[k] + c[k]) / 3.0)
}

fn unit_normal(s: &Placed, f: usize) -> [f64; 3] {
    let [a, b, c] = s.corners(f);
    let n = cross(sub(b, a), sub(c, a));
    let long = dot(n, n).sqrt();
    n.map(|v| v / long)
}

/// Whether the plane's unit normal and a segment are parallel.
fn beside(normal: [f64; 3], p: [f64; 3], centre: [f64; 3]) -> bool {
    let way = sub(centre, p).map(|v| 2.0 * v);
    // (a face without a normal is no aim either)
    let across = dot(normal, way).abs();
    across < view::PARALLEL || across.is_nan()
}

impl<'a> Test<'a> {
    fn new(s: &'a Placed<'a>, reproduce: bool) -> Test<'a> {
        let first = (0..s.faces.len()).find(|&f| unit_normal(s, f).iter().all(|v| v.is_finite()));
        Test {
            s,
            bounds: s.bounds(),
            view: first.map(|f| View::new(s, centre_of(s, f))),
            face: first.unwrap_or(0),
            normal: first.map_or([0.0; 3], |f| unit_normal(s, f)),
            reproduce,
        }
    }

    /// A voxel's side, and whether its line went through another face than the first.
    fn side(&self, v: [usize; 3]) -> (Answer, bool) {
        let p = v.map(|c| c as f64);
        let [lo, hi] = self.bounds;
        if (0..3).any(|k| !(p[k] >= lo[k] && p[k] <= hi[k])) {
            return (Answer::Outside, false);
        }
        let Some(view) = &self.view else {
            return (Answer::Outside, false);
        };
        let of = |c: view::Crossing| {
            if c.leaves {
                Answer::Inside
            } else {
                Answer::Outside
            }
        };
        if !beside(self.normal, p, view.centre) {
            if let Some(c) = view.first(p) {
                return (of(c), false);
            }
            if self.reproduce {
                return (Answer::None, true);
            }
        }
        // the next faces, one by one
        let all = 0..self.s.faces.len() as u32;
        for f in self.face + 1..self.s.faces.len() {
            let centre = centre_of(self.s, f);
            if beside(unit_normal(self.s, f), p, centre) {
                continue;
            }
            match view::first(self.s, all.clone(), p, centre) {
                Some(c) => return (of(c), true),
                None if self.reproduce => return (Answer::None, true),
                None => {}
            }
        }
        (Answer::Outside, true)
    }
}

/// The slices one job answers for.
const SLAB: usize = 4;

/// The side of every voxel of a surface whose voxels at most 1 away are `near`.
pub(crate) fn sides(s: &Placed, near: &Bits, reproduce: bool, threads: usize) -> Sides {
    let dims @ [w, h, d] = near.dims;
    let far = Far::new(near);
    let test = Test::new(s, reproduce);
    let groups: Vec<(Answer, bool)> = far
        .begins
        .iter()
        .map(|&t| {
            let (t, h, d) = (t as usize, h, d);
            test.side([t / (h * d), t / d % h, t % d])
        })
        .collect();
    let mut inside = Bits::new(dims, false);
    let words = inside.words;
    let count = d.div_ceil(SLAB);
    let mut without = vec![(Vec::new(), false); count];
    let jobs: Vec<_> = inside
        .data
        .chunks_mut(words * h * SLAB)
        .zip(&mut without)
        .enumerate()
        .collect();
    each(threads, jobs, |(k, (out, (without, another)))| {
        // for each voxel of a row: the turn of the group that gives its answer, and the answer
        let mut given = vec![(0u64, Answer::Outside); w];
        for (r, out) in out.chunks_exact_mut(words).enumerate() {
            let (z, y) = (k * SLAB + r / h, r % h);
            let own = z * h + y;
            let mut answer = |a: Answer, x: usize| {
                if a == Answer::None {
                    without.push([x as u32, y as u32, z as u32]);
                }
            };
            let mut at = 0;
            let mut gaps: Vec<(usize, usize)> = Vec::new();
            for run in far.of(own) {
                let (from, to) = (run.from as usize, run.to as usize);
                match groups[run.group as usize].0 {
                    Answer::Inside => fill(out, from, to),
                    Answer::Outside => {}
                    a => (from..to).for_each(|x| answer(a, x)),
                }
                if from > at {
                    gaps.push((at, from));
                }
                at = to;
            }
            if at < w {
                gaps.push((at, w));
            }
            if gaps.is_empty() {
                continue;
            }
            for &(a, b) in &gaps {
                for (x, g) in given[a..b].iter_mut().enumerate() {
                    *g = (turn(dims, a + x, y, z), Answer::None);
                }
            }
            // a neighbouring group's answer, when it came before
            let mut give = |x: usize, group: u32| {
                let began = far.begins[group as usize];
                if began < given[x].0 {
                    given[x] = (began, groups[group as usize].0);
                }
            };
            for run in far.of(own) {
                if run.from > 0 {
                    give(run.from as usize - 1, run.group);
                }
                if (run.to as usize) < w {
                    give(run.to as usize, run.group);
                }
            }
            for (there, row) in [
                (y > 0, own.wrapping_sub(1)),
                (y + 1 < h, own + 1),
                (z > 0, own.wrapping_sub(h)),
                (z + 1 < d, own + h),
            ] {
                if !there {
                    continue;
                }
                let mut gap = gaps.iter().peekable();
                for run in far.of(row) {
                    let (from, to) = (run.from as usize, run.to as usize);
                    while let Some(&&(a, b)) = gap.peek() {
                        for x in a.max(from)..b.min(to) {
                            give(x, run.group);
                        }
                        if b > to {
                            break;
                        }
                        gap.next();
                    }
                }
            }
            for &(a, b) in &gaps {
                for (x, &(began, mut side)) in given.iter().enumerate().take(b).skip(a) {
                    if began == turn(dims, x, y, z) {
                        let (a, other) = test.side([x, y, z]);
                        *another |= other;
                        side = a;
                    }
                    if side == Answer::Inside {
                        fill(out, x, x + 1);
                    }
                    answer(side, x);
                }
            }
        }
    });
    let another = groups.iter().any(|g| g.1) || without.iter().any(|w| w.1);
    let mut without: Vec<[u32; 3]> = without.into_iter().flat_map(|w| w.0).collect();
    without.sort_unstable();
    Sides {
        inside,
        without,
        another,
    }
}
