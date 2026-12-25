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
    /// The tanh's argument for a contrast.
    #[inline(always)]
    fn argument(&self, d: f64) -> f64 {
        let x = self.slope * (d - self.centre);
        match self.form {
            Form::Sign(s) => f64::from(s) * x,
            Form::Abs => -x.abs(),
            Form::IgnoreNegative => {
                if d >= 0.0 {
                    -x
                } else {
                    0.0
                }
            }
        }
    }

    /// The costs of contrasts.
    #[inline(always)]
    pub fn costs(&self, d: &[f64; LANES]) -> [f64; LANES] {
        let mut a = [0.0; LANES];
        for i in 0..LANES {
            a[i] = self.argument(d[i]);
        }
        let mut y = tanh(&a);
        for y in &mut y {
            *y += 1.0;
        }
        y
    }
}

/// Sixteen vertices: their points in white matter and in cortex, and the voxels around those.
#[derive(Clone)]
struct Pack {
    white: [Lane; 3],
    cortex: [Lane; 3],
    around: [Around; 2],
    /// The contrasts aimed at, when there are any.
    target: Lane,
    /// 1 for a vertex, 0 for a place left over at the end.
    there: [u32; LANES],
}

/// What a pack's vertices give.
#[derive(Clone, Copy)]
struct Given {
    white: [f64; LANES],
    cortex: [f64; LANES],
    contrast: [f64; LANES],
    cost: [f64; LANES],
    /// 1 where the vertex counts.
    counts: [u32; LANES],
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

impl Pack {
    fn new(v: &[Vertex]) -> Pack {
        let last = v[v.len() - 1];
        let of = |i: usize| v.get(i).copied().unwrap_or(last);
        let lane = |f: &dyn Fn(Vertex) -> f32| std::array::from_fn(|i| f(of(i)));
        Pack {
            white: std::array::from_fn(|k| lane(&|v| v.white[k])),
            cortex: std::array::from_fn(|k| lane(&|v| v.cortex[k])),
            around: Default::default(),
            target: lane(&|v| v.target),
            there: std::array::from_fn(|i| u32::from(i < v.len())),
        }
    }

    /// The values read, and what follows from them.
    #[inline(always)]
    fn given(&mut self, s: &Setting, m: &Rows) -> Given {
        let [w, c] = match s.reading {
            Reading::Linear => {
                let [a, b] = &mut self.around;
                let white = s.image.linear_pack(m, &self.white, a);
                [white, s.image.linear_pack(m, &self.cortex, b)]
            }
            Reading::Nearest => {
                [&self.white, &self.cortex].map(|p| s.image.nearest_pack(m, p))
            }
        };
        self.followed(s, w, c)
    }

    /// What follows from the values in white matter and cortex.
    #[inline(always)]
    fn followed(&self, s: &Setting, white: [f64; LANES], cortex: [f64; LANES]) -> Given {
        let zeros = u32::from(s.penalty.zeros);
        let e = if s.penalty.zeros {
            f64::from(f32::EPSILON)
        } else {
            0.0
        };
        let mut counts = [0; LANES];
        let mut contrast = [0.0; LANES];
        for i in 0..LANES {
            let (w, c) = (white[i], cortex[i]);
            counts[i] = self.there[i] & (zeros | u32::from((w != 0.0) & (c != 0.0)));
            contrast[i] = 100.0 * (c - w) / ((c + w) / 2.0 + e);
        }
        let mut cost = s.penalty.costs(&contrast);
        if s.targets {
            for i in 0..LANES {
                let d = contrast[i] - f64::from(self.target[i]);
                cost[i] = if self.target[i].is_nan() { cost[i] } else { d * d };
            }
        }
        for i in 0..LANES {
            if counts[i] == 0 {
                cost[i] = 0.0;
            }
        }
        Given {
            white,
            cortex,
            contrast,
            cost,
            counts,
        }
    }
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

/// The packs of a piece of work.
const PIECE: usize = 48;

/// The vertices of an evaluation.
#[derive(Clone)]
pub(crate) struct Vertices {
    packs: Vec<Pack>,
}

/// The costs of a piece's packs at one position, added to a sum in the vertices' order.
struct Adding<'a, 'b> {
    packs: &'a mut [Pack],
    setting: &'a Setting<'b>,
    m: &'a Rows,
    sum: f64,
}

impl Kernel for Adding<'_, '_> {
    type Out = (f64, usize);
    #[inline(always)]
    fn run<const BYTES: usize>(self) -> (f64, usize) {
        let (mut sum, mut count) = (self.sum, 0);
        for p in self.packs {
            let g = p.given(self.setting, self.m);
            for c in g.cost {
                sum += c;
            }
            count += g.counts.iter().sum::<u32>();
        }
        (sum, count as usize)
    }
}

/// The same, the costs kept for another thread to add.
struct Keeping<'a, 'b> {
    packs: &'a mut [Pack],
    setting: &'a Setting<'b>,
    m: &'a Rows,
    to: &'a mut [[f64; LANES]],
}

impl Kernel for Keeping<'_, '_> {
    type Out = usize;
    #[inline(always)]
    fn run<const BYTES: usize>(self) -> usize {
        let mut count = 0;
        for (p, to) in self.packs.iter_mut().zip(self.to) {
            let g = p.given(self.setting, self.m);
            *to = g.cost;
            count += g.counts.iter().sum::<u32>();
        }
        count as usize
    }
}

/// A piece of the packs with its costs, while an evaluation runs.
struct Piece<'a> {
    packs: &'a mut [Pack],
    cost: [[f64; LANES]; PIECE],
    count: usize,
}

impl Vertices {
    pub fn new(v: &[Vertex]) -> Vertices {
        Vertices {
            packs: v.chunks(LANES).map(Pack::new).collect(),
        }
    }

    /// The mean cost at a position (`m` from the surfaces' coordinates to voxels). On more threads than one, inside a team of them
    /// ([`larmorx_fs_surf::threads::team`]).
    pub fn mean_cost(&mut self, s: &Setting, m: &Rows, threads: usize) -> Mean {
        if threads <= 1 || self.packs.len() <= PIECE {
            let (packs, setting, sum) = (&mut self.packs[..], s, 0.0);
            let (sum, count) = wide::run(Adding {
                packs,
                setting,
                m,
                sum,
            });
            return mean(sum, count);
        }
        let pieces: Vec<Mutex<Piece>> = self
            .packs
            .chunks_mut(PIECE)
            .map(|packs| {
                Mutex::new(Piece {
                    packs,
                    cost: [[0.0; LANES]; PIECE],
                    count: 0,
                })
            })
            .collect();
        let done: Vec<AtomicBool> = pieces.iter().map(|_| AtomicBool::new(false)).collect();
        let next = AtomicUsize::new(0);
        // the next piece computed; false when none is left
        let work = || {
            let k = next.fetch_add(1, Ordering::Relaxed);
            let Some(piece) = pieces.get(k) else {
                return false;
            };
            let mut piece = piece.lock().unwrap_or_else(PoisonError::into_inner);
            let Piece { packs, cost, count } = &mut *piece;
            *count = wide::run(Keeping {
                packs,
                setting: s,
                m,
                to: cost,
            });
            drop(piece);
            done[k].store(true, Ordering::Release);
            true
        };
        let mut sum = 0.0;
        let mut count = 0;
        rayon::in_place_scope(|scope| {
            for _ in 1..threads.min(pieces.len()) {
                scope.spawn(|_| while work() {});
            }
            for (piece, done) in pieces.iter().zip(&done) {
                while !done.load(Ordering::Acquire) {
                    if !work() {
                        std::hint::spin_loop();
                    }
                }
                let piece = piece.lock().unwrap_or_else(PoisonError::into_inner);
                for c in piece.cost[..piece.packs.len()].as_flattened() {
                    sum += c;
                }
                count += piece.count;
            }
        });
        mean(sum, count)
    }

    /// Everything about a position; each vertex's own values go to `own` in the vertices' order (`None`: it does not count).
    pub fn measures(&mut self, s: &Setting, m: &Rows, own: impl FnMut(Option<Own>)) -> Measures {
        self.measures_of(s, |p| p.given(s, m), own)
    }

    /// The same with the values read by `read` (for each vertex its two), for the readings that are not computed side by side.
    pub fn measures_read<E>(
        &mut self,
        s: &Setting,
        m: &Rows,
        mut read: impl FnMut([f32; 3]) -> Result<f64, E>,
        own: impl FnMut(Option<Own>),
    ) -> Result<Measures, E> {
        let mut failed = None;
        let measures = self.measures_of(
            s,
            |p| {
                let mut values = |at: &[Lane; 3]| {
                    let c = Image::moved(m, at);
                    let mut to = [0.0; LANES];
                    for i in 0..LANES {
                        if p.there[i] != 0 && failed.is_none() {
                            match read([c[0][i], c[1][i], c[2][i]]) {
                                Ok(v) => to[i] = v,
                                Err(e) => failed = Some(e),
                            }
                        }
                    }
                    to
                };
                let (w, c) = (values(&p.white), values(&p.cortex));
                p.followed(s, w, c)
            },
            own,
        );
        match failed {
            None => Ok(measures),
            Some(e) => Err(e),
        }
    }

    fn measures_of(
        &mut self,
        _s: &Setting,
        mut given: impl FnMut(&mut Pack) -> Given,
        mut own: impl FnMut(Option<Own>),
    ) -> Measures {
        let mut sums = [[0.0f64; 2]; 3];
        let (mut cost, mut count) = (0.0, 0);
        for p in &mut self.packs {
            let g = given(p);
            for i in 0..LANES {
                if p.there[i] == 0 {
                    break;
                }
                if g.counts[i] == 0 {
                    own(None);
                    continue;
                }
                for (sum, v) in sums.iter_mut().zip([g.white[i], g.cortex[i], g.contrast[i]]) {
                    sum[0] += v;
                    sum[1] += v * v;
                }
                cost += g.cost[i];
                count += 1;
                own(Some(Own {
                    contrast: g.contrast[i],
                    cost: g.cost[i],
                }));
            }
        }
        let pair = |k: usize| {
            let [sum, squares] = sums[k];
            [
                sum / count as f64,
                sum2stddev(sum, squares, count as i32),
            ]
        };
        Measures {
            count,
            white: pair(0),
            cortex: pair(1),
            contrast: pair(2),
            cost: mean(cost, count).cost,
        }
    }
}
