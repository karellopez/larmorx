// SPDX-License-Identifier: Apache-2.0
//! The cost of a position (spec §5).
//!
//! The vertices that count stand in packs of sixteen, in the surfaces' order, each pack with its own points and the voxels around
//! them. A pack's values, contrasts and costs are computed side by side; the sums run over the vertices one after the other, as
//! FreeSurfer's do, because their last bits steer Powell's search. On several threads the packs are shared out in pieces and the
//! calling thread adds the pieces up in their order, working on others while it waits.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Mutex, PoisonError};

use larmorx_core::wide::{self, Kernel};
use larmorx_fs_core::numbers::sum2stddev;

use super::image::{Around, Image, Lane, Rows};
use super::tanh::{LANES, tanh};

/// The cost's form (§5).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Form {
    /// `1 + tanh(sign * x)`: -1 the cortex brighter, 1 the white matter.
    Sign(i32),
    /// `1 + tanh(-|x|)`.
    Abs,
    /// `1 + tanh(-x)` where the contrast is not below 0, else 1.
    IgnoreNegative,
}

/// What a contrast costs.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Penalty {
    pub form: Form,
    pub slope: f64,
    pub centre: f64,
    /// Values of exactly 0 count too.
    pub zeros: bool,
}

impl Form {
    /// The number FreeSurfer prints for it.
    pub fn shown(self) -> i32 {
        match self {
            Form::Sign(s) => s,
            Form::Abs => 0,
            Form::IgnoreNegative => -2,
        }
    }
}

impl Penalty {
    /// The costs of contrasts.
    #[inline(always)]
    pub fn costs(&self, d: &[f64; LANES]) -> [f64; LANES] {
        let mut a = [0.0; LANES];
        for i in 0..LANES {
            a[i] = self.slope * (d[i] - self.centre);
        }
        match self.form {
            Form::Sign(s) => {
                let s = f64::from(s);
                for a in &mut a {
                    *a *= s;
                }
            }
            Form::Abs => {
                for a in &mut a {
                    *a = -a.abs();
                }
            }
            Form::IgnoreNegative => {
                for i in 0..LANES {
                    a[i] = if d[i] >= 0.0 { -a[i] } else { 0.0 };
                }
            }
        }
        let mut y = tanh(&a);
        for y in &mut y {
            *y += 1.0;
        }
        y
    }
}

/// How the volume is read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Reading {
    Nearest,
    Linear,
}

/// The volume and what is computed from it.
pub(crate) struct Setting<'a> {
    pub image: &'a Image,
    pub reading: Reading,
    pub penalty: Penalty,
    /// The vertices' costs are their squared distances from the contrasts aimed at, where there is one.
    pub targets: bool,
}

/// A vertex with its two points.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Vertex {
    pub white: [f32; 3],
    pub cortex: [f32; 3],
    /// The contrast aimed at (NaN: none).
    pub target: f32,
}

/// Sixteen vertices' points in white matter and in cortex.
#[derive(Clone)]
struct Pack {
    white: [Lane; 3],
    cortex: [Lane; 3],
}

impl Pack {
    fn new(v: &[Vertex]) -> Pack {
        let last = v[v.len() - 1];
        let of = |i: usize| v.get(i).copied().unwrap_or(last);
        let lane = |f: &dyn Fn(Vertex) -> f32| std::array::from_fn(|i| f(of(i)));
        Pack {
            white: std::array::from_fn(|k| lane(&|v| v.white[k])),
            cortex: std::array::from_fn(|k| lane(&|v| v.cortex[k])),
        }
    }
}

/// The packs of a piece of work, and its vertices.
const PIECE: usize = 48;
const MANY: usize = PIECE * LANES;

/// One number of each vertex of a piece.
type Column = [[f64; LANES]; PIECE];

const NONE: Column = [[0.0; LANES]; PIECE];

/// What a piece's vertices give: the values in white matter and in cortex, the contrasts, the costs (0 where a vertex does not
/// count).
struct Given {
    white: Column,
    cortex: Column,
    contrast: Column,
    cost: Column,
}

impl Given {
    const EMPTY: Given = Given {
        white: NONE,
        cortex: NONE,
        contrast: NONE,
        cost: NONE,
    };
}

/// What follows from a piece's values, in short loops over whole columns: the contrasts and the costs. Gives how many of its `n`
/// vertices count.
#[inline(always)]
fn followed(s: &Setting, g: &mut Given, targets: &[f32], n: usize) -> usize {
    let n = n.min(MANY);
    let e = if s.penalty.zeros {
        f64::from(f32::EPSILON)
    } else {
        0.0
    };
    let white = &g.white.as_flattened()[..n];
    let cortex = &g.cortex.as_flattened()[..n];
    let contrast = &mut g.contrast.as_flattened_mut()[..n];
    for ((d, w), c) in contrast.iter_mut().zip(white).zip(cortex) {
        *d = 100.0 * (c - w) / ((c + w) / 2.0 + e);
    }
    for (d, to) in g.contrast[..n.div_ceil(LANES)].iter().zip(&mut g.cost) {
        *to = s.penalty.costs(d);
    }
    let cost = &mut g.cost.as_flattened_mut()[..n];
    if s.targets {
        let contrast = &g.contrast.as_flattened()[..n];
        for ((cost, d), t) in cost.iter_mut().zip(contrast).zip(targets) {
            let far = d - f64::from(*t);
            *cost = if t.is_nan() { *cost } else { far * far };
        }
    }
    if s.penalty.zeros {
        return n;
    }
    let mut count = 0u64;
    for ((cost, w), c) in cost.iter_mut().zip(white).zip(cortex) {
        let counts = (*w != 0.0) & (*c != 0.0);
        *cost = if counts { *cost } else { 0.0 };
        count += u64::from(counts);
    }
    count as usize
}

/// A mean cost and the number of vertices behind it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Mean {
    pub cost: f64,
    pub count: usize,
}

/// The cost where no vertex is left.
const NOTHING: f64 = 10.0;

fn mean(sum: f64, count: usize) -> Mean {
    let cost = if count == 0 {
        NOTHING
    } else {
        sum / count as f64
    };
    Mean { cost, count }
}

/// Everything an evaluation gives (§5): each pair the mean and the standard deviation.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Measures {
    pub count: usize,
    pub white: [f64; 2],
    pub cortex: [f64; 2],
    pub contrast: [f64; 2],
    pub cost: f64,
}

/// A vertex's own values of an evaluation.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Own {
    pub contrast: f64,
    pub cost: f64,
}

/// The vertices of an evaluation.
#[derive(Clone)]
pub(crate) struct Vertices {
    packs: Vec<Pack>,
    /// The voxels around each pack's points, for a volume whose cells are not kept.
    around: Vec<[Around; 2]>,
    target: Vec<f32>,
    len: usize,
}

/// A piece of the vertices.
struct Piece<'a> {
    packs: &'a [Pack],
    around: &'a mut [[Around; 2]],
    target: &'a [f32],
}

/// A piece's values read at one position, and what follows from them.
struct Work<'a, 'b> {
    piece: &'a mut Piece<'b>,
    setting: &'a Setting<'a>,
    m: &'a Rows,
    to: &'a mut Given,
}

impl Kernel for Work<'_, '_> {
    type Out = usize;
    #[inline(always)]
    fn run<const BYTES: usize>(self) -> usize {
        let (s, m, to) = (self.setting, self.m, self.to);
        let packs = self.piece.packs;
        match s.reading {
            Reading::Nearest => {
                for (p, to) in packs.iter().zip(&mut to.white) {
                    *to = s.image.nearest_pack(m, &p.white);
                }
                for (p, to) in packs.iter().zip(&mut to.cortex) {
                    *to = s.image.nearest_pack(m, &p.cortex);
                }
            }
            Reading::Linear if s.image.is_small() => {
                for (p, to) in packs.iter().zip(&mut to.white) {
                    *to = s.image.linear_small(m, &p.white);
                }
                for (p, to) in packs.iter().zip(&mut to.cortex) {
                    *to = s.image.linear_small(m, &p.cortex);
                }
            }
            Reading::Linear => {
                for ((p, a), to) in packs.iter().zip(&mut *self.piece.around).zip(&mut to.white) {
                    *to = s.image.linear_large(m, &p.white, &mut a[0]);
                }
                for ((p, a), to) in packs.iter().zip(&mut *self.piece.around).zip(&mut to.cortex) {
                    *to = s.image.linear_large(m, &p.cortex, &mut a[1]);
                }
            }
        }
        followed(s, to, self.piece.target, self.piece.target.len())
    }
}

/// A piece with its costs, while several threads evaluate.
struct Shared<'a> {
    piece: Piece<'a>,
    given: Given,
    count: usize,
}

impl Vertices {
    /// `v` for a volume.
    pub fn new(v: &[Vertex], image: &Image) -> Vertices {
        let packs: Vec<Pack> = v.chunks(LANES).map(Pack::new).collect();
        let kept = if image.is_small() { 0 } else { packs.len() };
        Vertices {
            around: vec![Default::default(); kept],
            target: v.iter().map(|v| v.target).collect(),
            len: v.len(),
            packs,
        }
    }

    fn pieces(&mut self) -> impl Iterator<Item = Piece<'_>> {
        let mut around = self.around.chunks_mut(PIECE);
        let packs = self.packs.chunks(PIECE).zip(self.target.chunks(MANY));
        packs.map(move |(packs, target)| Piece {
            packs,
            around: around.next().unwrap_or_default(),
            target,
        })
    }

    /// The mean cost at a position (`m` from the surfaces' coordinates to voxels). On more threads than one, inside a team of them
    /// ([`larmorx_fs_surf::threads::team`]).
    pub fn mean_cost(&mut self, setting: &Setting, m: &Rows, threads: usize) -> Mean {
        let (mut sum, mut count) = (0.0, 0);
        if threads <= 1 || self.packs.len() <= PIECE {
            let mut to = Given::EMPTY;
            for mut piece in self.pieces() {
                let n = piece.target.len();
                count += wide::run(Work {
                    piece: &mut piece,
                    setting,
                    m,
                    to: &mut to,
                });
                for c in &to.cost.as_flattened()[..n] {
                    sum += c;
                }
            }
            return mean(sum, count);
        }
        let share = |piece| {
            Mutex::new(Shared {
                piece,
                given: Given::EMPTY,
                count: 0,
            })
        };
        let pieces: Vec<Mutex<Shared>> = self.pieces().map(share).collect();
        let done: Vec<AtomicBool> = pieces.iter().map(|_| AtomicBool::new(false)).collect();
        let next = AtomicUsize::new(0);
        // the next piece computed; false when none is left
        let work = || {
            let k = next.fetch_add(1, Ordering::Relaxed);
            let Some(shared) = pieces.get(k) else {
                return false;
            };
            let mut shared = shared.lock().unwrap_or_else(PoisonError::into_inner);
            let Shared {
                piece,
                given: to,
                count,
            } = &mut *shared;
            *count = wide::run(Work {
                piece,
                setting,
                m,
                to,
            });
            drop(shared);
            done[k].store(true, Ordering::Release);
            true
        };
        rayon::in_place_scope(|scope| {
            for _ in 1..threads.min(pieces.len()) {
                scope.spawn(|_| while work() {});
            }
            for (shared, done) in pieces.iter().zip(&done) {
                while !done.load(Ordering::Acquire) {
                    if !work() {
                        std::hint::spin_loop();
                    }
                }
                let shared = shared.lock().unwrap_or_else(PoisonError::into_inner);
                for c in &shared.given.cost.as_flattened()[..shared.piece.target.len()] {
                    sum += c;
                }
                count += shared.count;
            }
        });
        mean(sum, count)
    }

    /// Everything about a position; each vertex's own values go to `own` in the vertices' order (`None`: it does not count).
    pub fn measures(
        &mut self,
        setting: &Setting,
        m: &Rows,
        mut own: impl FnMut(Option<Own>),
    ) -> Measures {
        let mut sums = Sums::default();
        let mut to = Given::EMPTY;
        for mut piece in self.pieces() {
            let n = piece.target.len();
            wide::run(Work {
                piece: &mut piece,
                setting,
                m,
                to: &mut to,
            });
            sums.add(&to, n, setting.penalty.zeros, &mut own);
        }
        sums.measures()
    }

    /// The same with the values read by `read`, for the readings that are not computed side by side.
    pub fn measures_read<E>(
        &mut self,
        setting: &Setting,
        m: &Rows,
        mut read: impl FnMut([f32; 3]) -> Result<f64, E>,
        mut own: impl FnMut(Option<Own>),
    ) -> Result<Measures, E> {
        let mut sums = Sums::default();
        let mut to = Given::EMPTY;
        for piece in self.pieces() {
            let n = piece.target.len();
            for (k, p) in piece.packs.iter().enumerate() {
                for (at, to) in [(&p.white, &mut to.white[k]), (&p.cortex, &mut to.cortex[k])] {
                    let c = Image::moved(m, at);
                    for i in 0..LANES.min(n - k * LANES) {
                        to[i] = read([c[0][i], c[1][i], c[2][i]])?;
                    }
                }
            }
            followed(setting, &mut to, piece.target, n);
            sums.add(&to, n, setting.penalty.zeros, &mut own);
        }
        Ok(sums.measures())
    }
}

/// The sums of an evaluation, over the vertices in their order.
#[derive(Default)]
struct Sums {
    /// Of the values in white matter, in cortex and of the contrasts, each with their squares'.
    values: [[f64; 2]; 3],
    cost: f64,
    count: usize,
}

impl Sums {
    fn add(&mut self, g: &Given, n: usize, zeros: bool, own: &mut impl FnMut(Option<Own>)) {
        let [w, c, d, y] =
            [&g.white, &g.cortex, &g.contrast, &g.cost].map(|column| column.as_flattened());
        for i in 0..n {
            if !zeros && (w[i] == 0.0 || c[i] == 0.0) {
                own(None);
                continue;
            }
            for (sum, v) in self.values.iter_mut().zip([w[i], c[i], d[i]]) {
                sum[0] += v;
                sum[1] += v * v;
            }
            self.cost += y[i];
            self.count += 1;
            own(Some(Own {
                contrast: d[i],
                cost: y[i],
            }));
        }
    }

    fn measures(&self) -> Measures {
        let n = self.count;
        let [white, cortex, contrast] = self
            .values
            .map(|[sum, squares]| [sum / n as f64, sum2stddev(sum, squares, n as i32)]);
        Measures {
            count: n,
            white,
            cortex,
            contrast,
            cost: mean(self.cost, n).cost,
        }
    }
}

#[cfg(test)]
mod speed {
    use super::*;
    use std::time::Instant;

    #[test]
    #[ignore = "a timing"]
    fn an_evaluation() {
        let mut p = larmorx_fs_core::Process::silent(Default::default(), Default::default());
        let mut volume = |n: [i32; 3]| {
            let mut m = p.mri_alloc(n[0], n[1], n[2], 3, 1, true).unwrap_or_else(|_| panic!());
            for (k, v) in m.voxels.as_mut().unwrap().as_chunks_mut::<4>().0.iter_mut().enumerate() {
                *v = ((k * 7919 % 1000) as f32 + 1.0).to_le_bytes();
            }
            Image::new(&m)
        };
        let penalty = Penalty { form: Form::Sign(-1), slope: 0.5, centre: 0.0, zeros: false };
        for n in [[64, 64, 36], [192, 224, 160]] {
            let image = volume(n);
            let v: Vec<Vertex> = (0..165_000)
                .map(|i| {
                    let a = i as f32 * 0.001;
                    let wave = [(a * 0.1).sin(), (a * 0.13).cos(), (a * 0.17).sin()];
                    let at = std::array::from_fn(|k| n[k] as f32 * (0.5 + 0.3 * wave[k]));
                    Vertex { white: at, cortex: at.map(|x| x + 0.7), target: f32::NAN }
                })
                .collect();
            let s = Setting { image: &image, reading: Reading::Linear, penalty, targets: false };
            let rows: Rows = [[1.0, 0.0, 0.0, 0.01], [0.0, 1.0, 0.0, 0.02], [0.0, 0.0, 1.0, 0.0]];
            let mut other = rows;
            other[0][3] = 3.0;
            let (mut all, mut few) = (Vertices::new(&v, &image), Vertices::new(&v[..MANY], &image));
            for w in wide::widths() {
                wide::limit(w);
                let mut time = |name: &str, f: &mut dyn FnMut() -> f64| {
                    let mut best = f64::INFINITY;
                    let mut x = 0.0;
                    for _ in 0..30 {
                        let t = Instant::now();
                        x += f();
                        best = best.min(t.elapsed().as_secs_f64());
                    }
                    println!("{n:?} {w:?} {name}: {:.3} ms ({x:.1})", best * 1e3);
                };
                let mut turn = 0;
                time("the first piece, 215 times", &mut || (0..215).map(|_| few.mean_cost(&s, &rows, 1).cost).sum());
                time("the same cells", &mut || all.mean_cost(&s, &rows, 1).cost);
                time("other cells", &mut || {
                    turn += 1;
                    all.mean_cost(&s, if turn % 2 == 0 { &rows } else { &other }, 1).cost
                });
            }
        }
    }
}
