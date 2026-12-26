// SPDX-License-Identifier: Apache-2.0
//! A volume's values at places between its voxels (`specs/wb-command.md` §9.2). Where the places are among
//! the voxels is worked out once, for all frames.

use rayon::prelude::*;

use crate::matrix::inverse;
use crate::report::Report;
use crate::volume::{Grid, Volume};

/// How a value is found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Method {
    /// The voxel's in which the place lies.
    Enclosing,
    /// Between the eight voxels around the place.
    Trilinear,
    /// By uniform cubic B-splines through all voxels.
    Cubic,
}

/// How far behind the outermost voxels' middles a place may be, in voxels.
const BEYOND: f32 = 0.01;

/// Places that one thread takes at a time.
const SOME: usize = 1 << 12;

/// A place outside of the volume.
const OUTSIDE: usize = usize::MAX;

/// A place: the voxel it is counted from, and how far behind it it is along each axis.
#[derive(Clone, Copy, Debug)]
struct Spot {
    voxel: usize,
    past: [f32; 3],
}

/// Places in a volume.
pub struct Places {
    method: Method,
    dims: [usize; 3],
    spots: Vec<Spot>,
}

/// The middle of a voxel, or a place between them, by a matrix's three rows.
#[inline(always)]
pub fn moved(m: &[[f32; 4]; 4], p: [f32; 3]) -> [f32; 3] {
    std::array::from_fn(|r| m[r][0] * p[0] + m[r][1] * p[1] + m[r][2] * p[2] + m[r][3])
}

impl Places {
    /// Where `points`, in millimetres, are in a volume.
    pub fn new(grid: &Grid, points: &[[f32; 3]], method: Method) -> Places {
        let dims = grid.dims;
        // (between one voxel and itself there is nothing)
        let method = if dims.contains(&1) {
            Method::Enclosing
        } else {
            method
        };
        let back = inverse(&grid.matrix);
        let spots = points
            .par_iter()
            .with_min_len(SOME)
            .map(|&p| spot(moved(&back, p), dims, method))
            .collect();
        Places {
            method,
            dims,
            spots,
        }
    }

    /// Whether one of them is outside of the volume.
    pub fn outside(&self) -> bool {
        self.spots.par_iter().any(|s| s.voxel == OUTSIDE)
    }

    /// The values there of frames that `coefficients` prepared; `nothing`: the value outside.
    pub fn values(&self, frame: &[f32], nothing: f32) -> Vec<f32> {
        let mut out = vec![0.0; self.spots.len()];
        out.par_chunks_mut(SOME)
            .zip(self.spots.par_chunks(SOME))
            .for_each(|(out, spots)| {
                for (v, s) in out.iter_mut().zip(spots) {
                    *v = if s.voxel == OUTSIDE {
                        nothing
                    } else {
                        self.value(frame, s)
                    };
                }
            });
        out
    }

    fn value(&self, frame: &[f32], s: &Spot) -> f32 {
        let [nx, ny, nz] = self.dims;
        let plane = nx * ny;
        match self.method {
            Method::Enclosing => frame[s.voxel],
            Method::Trilinear => {
                let [x, y, z] = s.past;
                let between = |a: f32, b: f32, t: f32| a * (1.0 - t) + b * t;
                let line = |at: usize| between(frame[at], frame[at + 1], x);
                let sheet = |at: usize| between(line(at), line(at + nx), y);
                between(sheet(s.voxel), sheet(s.voxel + plane), z)
            }
            Method::Cubic => {
                let at = [s.voxel % nx, s.voxel / nx % ny, s.voxel / plane];
                let ends = |c: usize, n: usize, t: f32| {
                    // (a coefficient behind an end is the last one again: their shares are added first)
                    let ([a, b, c_, d], mut from) = (shares(t), c);
                    let mut w = [a, b, c_, d];
                    if c == 0 {
                        w = [a + b, c_, d, 0.0];
                    } else {
                        from = c - 1;
                    }
                    let behind = from + 4 - usize::from(c == 0) > n;
                    if behind {
                        let last = n - 1 - from;
                        w[last] += w[last + 1];
                        w[last + 1] = 0.0;
                    }
                    (from, (n - from).min(4 - usize::from(c == 0)), w)
                };
                let [x, y, z] = [
                    ends(at[0], nx, s.past[0]),
                    ends(at[1], ny, s.past[1]),
                    ends(at[2], nz, s.past[2]),
                ];
                let mut sum = 0.0;
                for (k, wz) in (z.0..z.0 + z.1).zip(z.2) {
                    let mut sheet = 0.0;
                    for (j, wy) in (y.0..y.0 + y.1).zip(y.2) {
                        let row = &frame[k * plane + j * nx + x.0..][..x.1];
                        let line: f32 = row.iter().zip(x.2).map(|(c, w)| c * w).sum();
                        sheet += line * wy;
                    }
                    sum += sheet * wz;
                }
                sum
            }
        }
    }
}

/// Where among the voxels a place is.
fn spot(at: [f32; 3], dims: [usize; 3], method: Method) -> Spot {
    let outside = Spot {
        voxel: OUTSIDE,
        past: [0.0; 3],
    };
    let mut cell = [0usize; 3];
    let mut past = [0.0; 3];
    for a in 0..3 {
        let last = (dims[a] - 1) as f32;
        if method == Method::Enclosing {
            let near = (at[a] + 0.5).floor();
            if !(near >= 0.0 && near <= last) {
                return outside;
            }
            cell[a] = near as usize;
        } else {
            if !(at[a] >= -BEYOND && at[a] <= last + BEYOND) {
                return outside;
            }
            cell[a] = (at[a].max(0.0) as usize).min(dims[a] - 2);
            past[a] = at[a] - cell[a] as f32;
        }
    }
    Spot {
        voxel: (cell[2] * dims[1] + cell[1]) * dims[0] + cell[0],
        past,
    }
}

/// What the four coefficients around a place count, `t` behind the second one.
fn shares(t: f32) -> [f32; 4] {
    let (t2, t3) = (t * t, t * t * t);
    [
        (-t3 + 3.0 * t2 - 3.0 * t + 1.0) / 6.0,
        (3.0 * t3 - 6.0 * t2 + 4.0) / 6.0,
        (-3.0 * t3 + 3.0 * t2 + 3.0 * t + 1.0) / 6.0,
        t3 / 6.0,
    ]
}

/// A frame's coefficients: along each axis, (c\[i-1\] + 4 c\[i\] + c\[i+1\]) / 6 is the value, and behind the
/// ends the last one stands again. (An axis makes a single large voxel up to 1.73 times larger: from a fifth
/// of the largest number on one can become infinite, and spoil the rest, as in Workbench.) Voxels that are no numbers count as 0; `true`: there are some.
fn coefficients(frame: &[f32], dims: [usize; 3]) -> (Vec<f32>, bool) {
    let [nx, ny, _] = dims;
    let mut c: Vec<f32> = frame.to_vec();
    let odd = c
        .par_chunks_mut(1 << 16)
        .map(|some| {
            let odd = some.iter().any(|v| !v.is_finite());
            if odd {
                some.iter_mut()
                    .filter(|v| !v.is_finite())
                    .for_each(|v| *v = 0.0);
            }
            odd
        })
        .reduce(|| false, |a, b| a | b);
    let [fx, fy, fz] = dims.map(factors);
    c.par_chunks_mut(nx * ny).for_each(|plane| {
        for row in plane.chunks_exact_mut(nx) {
            row[0] /= fx[0].0;
            for i in 1..nx {
                row[i] = (row[i] - SIDE * row[i - 1]) / fx[i].0;
            }
            for i in (0..nx - 1).rev() {
                row[i] -= fx[i].1 * row[i + 1];
            }
        }
        solved(plane, nx, &fy);
    });
    solved(&mut c, nx * ny, &fz);
    (c, odd)
}

/// What a coefficient beside a voxel counts, and one at it.
const SIDE: f32 = 1.0 / 6.0;
const MIDDLE: f32 = 2.0 / 3.0;

/// The elimination's factors for a line of `n` values, for each the divisor on the way forwards and what the
/// next one counts on the way back.
fn factors(n: usize) -> Vec<(f32, f32)> {
    let mut before = 0.0;
    (0..n)
        .map(|i| {
            let divisor = if i == 0 {
                MIDDLE + SIDE
            } else if i + 1 == n {
                MIDDLE + SIDE - SIDE * before
            } else {
                MIDDLE - SIDE * before
            };
            before = SIDE
                / if i == 0 {
                    divisor
                } else {
                    MIDDLE - SIDE * before
                };
            (divisor, before)
        })
        .collect()
}

/// Solves lines that go from one stretch of `step` values to the next.
fn solved(all: &mut [f32], step: usize, f: &[(f32, f32)]) {
    const PART: usize = 1 << 12;
    let n = f.len();
    all[..step].iter_mut().for_each(|v| *v /= f[0].0);
    for i in 1..n {
        let (before, here) = all.split_at_mut(i * step);
        here[..step]
            .par_chunks_mut(PART)
            .zip(before[(i - 1) * step..].par_chunks(PART))
            .for_each(|(h, b)| {
                h.iter_mut()
                    .zip(b)
                    .for_each(|(h, b)| *h = (*h - SIDE * b) / f[i].0)
            });
    }
    for i in (0..n - 1).rev() {
        let (here, after) = all.split_at_mut((i + 1) * step);
        here[i * step..]
            .par_chunks_mut(PART)
            .zip(after[..step].par_chunks(PART))
            .for_each(|(h, a)| h.iter_mut().zip(a).for_each(|(h, a)| *h -= f[i].1 * a));
    }
}

/// The values of some of a volume's frames at places, a list for each frame.
pub fn sampled(
    volume: &Volume,
    frames: &[usize],
    points: &[[f32; 3]],
    method: Method,
    report: &mut Report,
) -> Vec<Vec<f32>> {
    let places = Places::new(&volume.grid, points, method);
    let found: Vec<(Vec<f32>, bool)> = frames
        .par_iter()
        .map(|&f| {
            let nothing = volume.nothing[f / volume.components];
            if places.method == Method::Cubic {
                let (c, odd) = coefficients(volume.frame(f), volume.grid.dims);
                (places.values(&c, nothing), odd)
            } else {
                // (with a single voxel along an axis there are no splines, but the look at the voxels)
                let frame = volume.frame(f);
                let odd = method == Method::Cubic && !frame.iter().all(|v| v.is_finite());
                (places.values(frame, nothing), odd)
            }
        })
        .collect();
    frames
        .iter()
        .zip(found)
        .map(|(&f, (values, odd))| {
            if odd {
                ignored(volume, f, report);
            }
            values
        })
        .collect()
}

/// Says that a frame has voxels that are no numbers.
fn ignored(volume: &Volume, frame: usize, report: &mut Report) {
    report.warn(format!(
        "ignored non-numeric input value when calculating cubic splines in volume '{}', frame #{}",
        volume.name,
        frame / volume.components + 1
    ));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splines_go_through_the_voxels() {
        let dims = [5, 2, 3];
        let frame: Vec<f32> = (0..30).map(|i| ((i * 7919) % 31) as f32 - 9.0).collect();
        let (c, odd) = coefficients(&frame, dims);
        assert!(!odd);
        let grid = Grid {
            dims,
            matrix: crate::matrix::IDENTITY,
        };
        let points: Vec<[f32; 3]> = (0..30)
            .map(|i| [(i % 5) as f32, (i / 5 % 2) as f32, (i / 10) as f32])
            .collect();
        for (method, frame) in [
            (Method::Cubic, &c),
            (Method::Trilinear, &frame),
            (Method::Enclosing, &frame),
        ] {
            let found = Places::new(&grid, &points, method).values(frame, 0.0);
            for (f, v) in found.iter().zip(
                &(0..30)
                    .map(|i| ((i * 7919) % 31) as f32 - 9.0)
                    .collect::<Vec<_>>(),
            ) {
                assert!((f - v).abs() < 1e-4, "{method:?}: {f} {v}");
            }
        }
        let far = Places::new(
            &grid,
            &[[4.02, 0.0, 0.0], [f32::NAN, 0.0, 0.0]],
            Method::Trilinear,
        );
        assert_eq!(far.values(&frame, 7.0), [7.0, 7.0]);
    }
}
