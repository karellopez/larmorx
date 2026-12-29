// SPDX-License-Identifier: Apache-2.0
//! The planes of least variance (`specs/freesurfer-filter.md` §39): the 22 directions, the plane of a voxel whose
//! values vary least, the medians of the planes along its normal, and the labels they give the ambiguous voxels
//! (`MRIcentralPlaneOfLeastVarianceNormalVoxel`, `MRIcpolvMedianAtVoxel`, `MRIcpolvMedianCurveVoxel`,
//! `MRIcpolvMedianCurveSegment`); the two tests of a strand's planes (`MRIcpolvMaxWhiteAtVoxel`,
//! `MRIcpolvAllQuadrantsFilled`).
//!
//! What is computed is FreeSurfer's; how much of it is not:
//! - a direction's points, rounded, lie at the same steps from every voxel but for the last bits of its coordinates: the steps
//!   are tables, checked for every coordinate of the volume, and the 22 variances of sixteen neighbouring voxels run side by side
//!   as whole numbers;
//! - the label of a voxel mostly needs only whether a plane's median is on one side of a limit, which a count answers: no
//!   sorting; and the planes are asked from the voxel outwards, so the walk ends where the answer is known (most often
//!   at the voxel itself).

use larmorx_core::defects::{FS_1216, FS_1217, FS_1218};
use larmorx_core::wide::{self, Kernel};

use super::border::{AMBIGUOUS, NOT_WHITE, WHITE};
use super::{extents, frame, map, plain};
use crate::clib::printf::sprintf_f64;
use crate::mri::{Mri, types};
use crate::process::{DIAG_VERBOSE, Process, Stop, codes};
use crate::volume::VolOut;
use crate::volume::sample::cvtt;

/// The number of directions.
pub const DIRECTIONS: usize = 22;

/// The unscaled directions.
const RAW: [[f32; 3]; DIRECTIONS] = [
    [0.0, 0.0, 1.0],
    [0.8944, 0.0, 0.4472],
    [0.2764, 0.8507, 0.4472],
    [-0.7236, 0.5257, 0.4472],
    [-0.7236, -0.5257, 0.4472],
    [0.2764, -0.8507, 0.4472],
    [-0.4253, -0.309, 0.8507],
    [-0.8507, 0.0, 0.5257],
    [-0.4253, 0.309, 0.8507],
    [0.1625, -0.5, 0.8507],
    [-0.2629, -0.809, 0.5257],
    [0.5257, 0.0, 0.8507],
    [0.6882, -0.5, 0.5257],
    [0.1625, 0.5, 0.8507],
    [0.6882, 0.5, 0.5257],
    [-0.2629, 0.809, 0.5257],
    [-0.5878, 0.809, 0.0],
    [0.0, 1.0, 0.0],
    [-0.9511, 0.309, 0.0],
    [-0.9511, -0.309, 0.0],
    [-0.5878, -0.809, 0.0],
    [1.0, 0.0, 0.0],
];

/// The step along a normal.
const STEP: f32 = 0.25;
/// FreeSurfer's table of positions along a normal, and of a plane's values.
const POSITIONS: usize = 200;
const VALUES: i32 = 256;
/// `MRI_AMBIGUOUS`'s distance before a voxel of a class is met.
const FAR: f32 = 1000.0;
/// Voxels of a row whose variances run side by side.
const BLOCK: usize = 16;

/// A direction and its plane's two axes, scaled so that the largest component is 1.
#[derive(Clone, Copy, Debug)]
pub struct Direction {
    pub v: [f32; 3],
    pub e1: [f32; 3],
    pub e2: [f32; 3],
}

const fn abs(a: f32) -> f32 {
    if a < 0.0 { -a } else { a }
}

const fn scaled(a: [f32; 3]) -> [f32; 3] {
    let (x, y, z) = (abs(a[0]), abs(a[1]), abs(a[2]));
    let m = if x > y && x > z {
        x
    } else if y > z {
        y
    } else {
        z
    };
    let k = 1.0 / m;
    [a[0] * k, a[1] * k, a[2] * k]
}

const fn direction(e3: [f32; 3]) -> Direction {
    let [x, y, z] = e3;
    let e1 = scaled([z * z - x * y, x * x - y * z, y * y - z * x]);
    let e2 = scaled([
        e1[1] * z - e1[2] * y,
        e1[0] * z - e1[2] * x,
        e1[1] * x - e1[0] * y,
    ]);
    Direction {
        v: scaled(e3),
        e1,
        e2,
    }
}

/// The directions, scaled (§39).
pub const TABLE: [Direction; DIRECTIONS] = {
    let mut t = [Direction {
        v: [0.0; 3],
        e1: [0.0; 3],
        e2: [0.0; 3],
    }; DIRECTIONS];
    let mut k = 0;
    while k < DIRECTIONS {
        t[k] = direction(RAW[k]);
        k += 1;
    }
    t
};

/// `nint` of a coordinate of this module (never near the `int` range's ends).
#[inline(always)]
fn nint(v: f32) -> i32 {
    let v = f64::from(v);
    (if v < 0.0 { v - 0.5 } else { v + 0.5 }) as i32
}

/// Component `k` of a plane's point: `yk` steps along `e2`, then `xk` along `e1`.
#[inline(always)]
fn along(c: f32, d: &Direction, k: usize, yk: i32, xk: i32) -> f32 {
    (c + yk as f32 * d.e2[k]) + xk as f32 * d.e1[k]
}

/// A volume of bytes, as the samplers see it.
#[derive(Clone, Copy)]
pub(crate) struct Bytes<'a> {
    pub(crate) v: &'a [u8],
    pub(crate) n: [usize; 3],
    pub(crate) outside: f64,
}

impl<'a> Bytes<'a> {
    pub(crate) fn of(m: &'a Mri) -> Option<Bytes<'a>> {
        (m.kind == types::UCHAR && plain(m, 0) && !extents(m).contains(&0)).then(|| Bytes {
            v: frame(m, 0),
            n: extents(m),
            outside: m.outside_val,
        })
    }

    #[inline(always)]
    fn at(&self, [x, y, z]: [usize; 3]) -> u8 {
        self.v[(z * self.n[1] + y) * self.n[0] + x]
    }

    /// The voxel nearest a whole position (the index tables).
    #[inline]
    fn near(&self, p: [i32; 3]) -> u8 {
        self.at(std::array::from_fn(|k| {
            p[k].clamp(0, self.n[k] as i32 - 1) as usize
        }))
    }

    /// `MRIsampleVolume` as a float ([`sample_of`]).
    pub(crate) fn sample(&self, p: [f32; 3]) -> f32 {
        sample_of(p, self.n, self.outside, |p| self.at(p.map(|c| c as usize)))
    }

    /// The samples of plane `d` through `p`, `N = (2h + 1)²` of them, when every one lies inside the volume.
    #[inline(always)]
    fn plane<const N: usize>(
        &self,
        d: &Direction,
        p: [f32; 3],
        h: i32,
        out: &mut [f32; N],
    ) -> bool {
        let mut c = [[0f32; N]; 3];
        let (mut lo, mut hi) = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
        for k in 0..3 {
            let mut i = 0;
            for yk in -h..=h {
                let b = p[k] + yk as f32 * d.e2[k];
                for xk in -h..=h {
                    c[k][i] = b + xk as f32 * d.e1[k];
                    i += 1;
                }
            }
            // (a plane's extreme points are its corners)
            for i in [0, 2 * h as usize, N - 1 - 2 * h as usize, N - 1] {
                lo[k] = lo[k].min(c[k][i]);
                hi[k] = hi[k].max(c[k][i]);
            }
        }
        // the voxel after each point's inside too
        if (0..3).any(|k| !(lo[k] >= 0.0 && hi[k] < self.n[k] as f32 - 1.0)) {
            return false;
        }
        let (w, s) = (self.n[0], self.n[0] * self.n[1]);
        let (mut m, mut q) = ([[0f64; N]; 3], [[0f64; N]; 3]);
        let mut at = [0usize; N];
        let mut whole = [true; N];
        for (k, step) in [1, w, s].into_iter().enumerate() {
            for i in 0..N {
                let low = c[k][i] as i32;
                m[k][i] = f64::from(c[k][i]) - f64::from(low);
                q[k][i] = 1.0 - m[k][i];
                at[i] += low as usize * step;
                whole[i] &= m[k][i] < f64::from(f32::EPSILON);
            }
        }
        // the eight voxels around each point: bits 2, 1, 0 of the corner are x, y, z
        let mut v = [[0f64; N]; 8];
        for i in 0..N {
            let a = &self.v[at[i]..at[i] + s + w + 2];
            for (k, v) in v.iter_mut().enumerate() {
                v[i] = f64::from(a[(k & 1) * s + (k >> 1 & 1) * w + (k >> 2)]);
            }
        }
        let mut sum = [0f64; N];
        for (k, v) in v.iter().enumerate() {
            let x = if k & 4 == 0 { &q[0] } else { &m[0] };
            let y = if k & 2 == 0 { &q[1] } else { &m[1] };
            let z = if k & 1 == 0 { &q[2] } else { &m[2] };
            for i in 0..N {
                let t = x[i] * y[i] * z[i] * v[i];
                sum[i] = if k == 0 { t } else { sum[i] + t };
            }
        }
        for i in 0..N {
            out[i] = if whole[i] {
                v[0][i] as f32
            } else {
                sum[i] as f32
            };
        }
        true
    }
}

/// `MRIsampleVolume` (`specs/freesurfer-volume.md` §18) of a volume of bytes as a float; `at` reads a voxel of the volume.
pub(crate) fn sample_of(
    p: [f32; 3],
    n: [usize; 3],
    outside: f64,
    at: impl Fn([i32; 3]) -> u8,
) -> f32 {
    let c = p.map(f64::from);
    let last = n.map(|e| e as f64 - 1.0);
    let inside = (0..3).all(|k| c[k] >= 0.0 && c[k] <= last[k]);
    if !inside {
        let near = (0..3).all(|k| {
            let q = c[k].round_ties_even() as f32;
            q >= 0.0 && q < n[k] as f32
        });
        if !near {
            return outside as f32;
        }
    }
    let whole = |c: f64| (f64::from(cvtt(c)) - c).abs() < f64::from(f32::EPSILON);
    if c.iter().all(|&c| whole(c)) {
        return f32::from(at(std::array::from_fn(|k| {
            nint(p[k]).clamp(0, n[k] as i32 - 1)
        })));
    }
    let (mut lo, mut hi, mut m) = ([0i32; 3], [0i32; 3], [0f64; 3]);
    for k in 0..3 {
        let mut c = if c[k] >= n[k] as f64 { last[k] } else { c[k] };
        if c < 0.0 {
            c = 0.0;
        }
        lo[k] = c as i32;
        hi[k] = (lo[k] + 1).min(n[k] as i32 - 1);
        m[k] = c - f64::from(lo[k]);
    }
    let q = m.map(|m| 1.0 - m);
    let mut s = 0.0;
    for corner in 0..8 {
        let far = [corner & 4 != 0, corner & 2 != 0, corner & 1 != 0];
        let w: [f64; 3] = std::array::from_fn(|k| if far[k] { m[k] } else { q[k] });
        let v = f64::from(at(std::array::from_fn(
            |k| if far[k] { hi[k] } else { lo[k] },
        )));
        let t = w[0] * w[1] * w[2] * v;
        s = if corner == 0 { t } else { s + t };
    }
    s as f32
}

/// The places of the planes' rounded points around a voxel, for one window and one volume's extent.
struct Steps {
    h: i32,
    n: [usize; 3],
    /// Points a plane.
    points: usize,
    /// For each direction and point, the place relative to the voxel's.
    place: Vec<isize>,
    /// How far the points reach along each axis.
    reach: [usize; 3],
    /// For each axis and coordinate: whether every direction's points round to the table's steps from there.
    regular: [Vec<bool>; 3],
}

impl Steps {
    fn new(wsize: i32, n: [usize; 3]) -> Steps {
        let h = wsize.wrapping_sub(1) / 2;
        let side = (2 * i64::from(h) + 1).max(0) as usize;
        let points = side * side;
        let mut step = vec![[0i32; 3]; DIRECTIONS * points];
        let mut reach = [0usize; 3];
        let mut regular = n.map(|e| vec![true; e]);
        for k in 0..3 {
            // the steps are those from the middle of the axis
            let middle = (n[k] / 2) as i32;
            for c in std::iter::once(middle).chain(0..n[k] as i32) {
                let mut i = 0;
                for d in &TABLE {
                    for yk in -h..=h {
                        for xk in -h..=h {
                            let s = nint(along(c as f32, d, k, yk, xk)) - c;
                            if c == middle {
                                step[i][k] = s;
                                reach[k] = reach[k].max(s.unsigned_abs() as usize);
                            } else if step[i][k] != s {
                                regular[k][c as usize] = false;
                            }
                            i += 1;
                        }
                    }
                }
            }
        }
        let (w, s) = (n[0] as isize, (n[0] * n[1]) as isize);
        let place = step
            .iter()
            .map(|p| p[2] as isize * s + p[1] as isize * w + p[0] as isize)
            .collect();
        Steps {
            h,
            n,
            points,
            place,
            reach,
            regular,
        }
    }

    fn holds(&self, k: usize, c: usize) -> bool {
        self.regular[k][c] && c >= self.reach[k] && c + self.reach[k] < self.n[k]
    }

    /// The direction of least variance of each voxel `x..x + BLOCK` of a row whose planes all lie inside the volume.
    #[inline(always)]
    fn block(&self, v: &[u8], at: usize) -> [i32; BLOCK] {
        let mut best = [-1i32; BLOCK];
        let mut least = [100_000f32; BLOCK];
        let mut done = [false; BLOCK];
        let n = self.points as f32;
        for (k, places) in self.place.chunks_exact(self.points).enumerate() {
            let mut sum = [0u32; BLOCK];
            let mut squares = [0u32; BLOCK];
            for &p in places {
                let from = at.wrapping_add_signed(p);
                let b: &[u8; BLOCK] = v[from..from + BLOCK].try_into().expect("a block");
                for x in 0..BLOCK {
                    let b = u32::from(b[x]);
                    sum[x] += b;
                    squares[x] += b * b;
                }
            }
            let mut all = true;
            for x in 0..BLOCK {
                let mean = sum[x] as f32 / n;
                let var = squares[x] as f32 / n - mean * mean;
                if !done[x] && var < least[x] {
                    least[x] = var;
                    best[x] = k as i32;
                }
                done[x] |= var.abs() < f32::EPSILON;
                all &= done[x];
            }
            if all {
                break;
            }
        }
        best
    }

    /// The direction of one voxel, wherever it lies: `read` a byte at a clamped position.
    fn one(&self, at: [i32; 3], read: impl Fn([i32; 3]) -> u8) -> i32 {
        let (mut best, mut least) = (-1, 100_000f32);
        for (k, d) in TABLE.iter().enumerate() {
            let (mut n, mut sum, mut squares) = (0, 0f32, 0f32);
            for yk in -self.h..=self.h {
                for xk in -self.h..=self.h {
                    let p = std::array::from_fn(|k| {
                        nint(along(at[k] as f32, d, k, yk, xk)).clamp(0, self.n[k] as i32 - 1)
                    });
                    let v = f32::from(read(p));
                    sum += v;
                    squares += v * v;
                    n += 1;
                }
            }
            let mean = sum / n as f32;
            let var = if n == 0 {
                0.0
            } else {
                squares / n as f32 - mean * mean
            };
            if var < least {
                least = var;
                best = k as i32;
            }
            if var.abs() < f32::EPSILON {
                break;
            }
        }
        best
    }
}

/// What a voxel's curve of medians is asked with.
#[derive(Clone, Copy)]
struct Curve {
    wsize: i32,
    len: f32,
    gray_hi: f32,
    wm_low: f32,
    /// The whole curve is wanted (the diagnostics write it), so the centre does not end it.
    whole: bool,
}

/// The decision after the curve (§39): the distances of the nearest white and gray median, their values and the
/// centre's.
fn decide(c: &Curve, curve: &[(f32, f32)], mut what: i32, val: f32, near: [(f32, f32); 2]) -> i32 {
    let [
        (mut white_dist, mut white_val),
        (mut gray_dist, mut gray_val),
    ] = near;
    if white_dist > c.len {
        for &(d, m) in curve {
            if m > white_val && m > c.wm_low {
                white_val = m;
                white_dist = d.abs();
            }
        }
        if white_dist < f32::EPSILON {
            what = WHITE;
        }
    }
    if gray_dist > c.len {
        gray_val = 10_000.0;
        for &(d, m) in curve {
            if m < gray_val && m < c.gray_hi {
                gray_val = m;
                gray_dist = d.abs();
            }
        }
        if gray_dist < f32::EPSILON {
            what = NOT_WHITE;
        }
    }
    if what == AMBIGUOUS {
        let (w, g) = (f64::from(white_dist), f64::from(gray_dist));
        if w < g - 0.75 {
            what = WHITE;
        } else if g < w - 0.75 {
            what = NOT_WHITE;
        }
    }
    if what == AMBIGUOUS {
        what = if white_dist > 2.0 || (white_val - val).abs() > (gray_val - val).abs() {
            NOT_WHITE
        } else {
            WHITE
        };
    }
    what
}

/// The centre of the plane `dist` along direction `k`'s normal.
fn normal(k: usize) -> [f32; 3] {
    let v = TABLE[k].v;
    let len = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    v.map(|v| v / len)
}

/// A voxel's label from planes of 5 x 5 or 3 x 3 points inside a volume of bytes, asked from the voxel outwards; `None` where
/// a plane leaves the volume or the walk is not the ordinary one.
#[inline(always)]
fn label_inside<const N: usize>(b: &Bytes, k: usize, at: [i32; 3], c: &Curve) -> Option<i32> {
    let steps = c.len / STEP;
    let limits = c.gray_hi.is_nan() || c.wm_low.is_nan();
    if c.whole || limits || steps != steps.trunc() || !(0.0..=99.0).contains(&steps) {
        return None;
    }
    let (steps, h) = (steps as i32, c.wsize / 2);
    let (d, n) = (&TABLE[k], normal(k));
    let middle = N / 2;
    // whether the median is at or above `gray_hi`, at or below `wm_low`: how many values are
    let side = |v: &[f32; N]| {
        let (mut below, mut above) = (0, 0);
        for &v in v {
            below += usize::from(v < c.gray_hi);
            above += usize::from(v > c.wm_low);
        }
        (below <= middle, above < N - middle)
    };
    let median = |mut v: [f32; N]| *v.select_nth_unstable_by(middle, f32::total_cmp).1;
    let plane = |s: i32, v: &mut [f32; N]| {
        let dist = s as f32 * STEP;
        b.plane(d, std::array::from_fn(|k| at[k] as f32 + n[k] * dist), h, v)
    };
    let mut centre = [0f32; N];
    if !plane(0, &mut centre) {
        return None;
    }
    let (white, gray) = side(&centre);
    if white {
        return Some(WHITE);
    }
    if gray {
        return Some(NOT_WHITE);
    }
    let mut curve = [[0f32; N]; 2 * 99 + 1];
    let curve = &mut curve[..2 * steps as usize + 1];
    curve[steps as usize] = centre;
    let (mut w, mut g) = (None, None);
    for s in 1..=steps {
        for s in [-s, s] {
            let v = &mut curve[(s + steps) as usize];
            if !plane(s, v) {
                return None;
            }
            let (white, gray) = side(v);
            if white {
                w = w.or(Some(s));
            } else if gray {
                g = g.or(Some(s));
            }
        }
        if w.is_some() && g.is_some() {
            break;
        }
    }
    let near = |s: Option<i32>, curve: &[[f32; N]]| match s {
        Some(s) => ((s as f32 * STEP).abs(), median(curve[(s + steps) as usize])),
        None => (FAR, -1.0),
    };
    let near = [near(w, curve), near(g, curve)];
    let all: Vec<(f32, f32)> = if w.is_none() || g.is_none() {
        curve
            .iter()
            .enumerate()
            .map(|(i, v)| ((i as i32 - steps) as f32 * STEP, median(*v)))
            .collect()
    } else {
        Vec::new()
    };
    // (a voxel that both distances decide needs no median)
    Some(decide(c, &all, AMBIGUOUS, median(centre), near))
}

/// The value at `middle` of the first `take` entries of a plane's table, sorted as glibc sorts floats.
fn sorted_middle(v: &mut Vec<f32>, take: usize, middle: usize) -> f32 {
    v.resize(take.max(v.len()), 0.0);
    let v = &mut v[..take];
    larmorx_core::glibc_qsort::merge_order(v, |a, b| {
        a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal)
    });
    v.get(middle).copied().unwrap_or(0.0)
}

impl Process {
    /// A plane's window: FS-1217's notice, or FS-1218's refusal (false).
    fn plane_window(&mut self, wsize: i32) -> Result<bool, Stop> {
        if i64::from(wsize) * i64::from(wsize) > i64::from(VALUES) {
            self.note(&FS_1218, format!("a plane's window of {wsize}: refused (FreeSurfer writes past its table of 256 values)"));
            self.error_exit(
                codes::BAD_PARM,
                b"MRIcpolvMedianAtVoxel: the window has more than 256 values",
            )?;
            return Ok(false);
        }
        if wsize <= 0 || wsize % 2 == 0 {
            self.note(
                &FS_1217,
                format!("a plane's window of {wsize}: the values FreeSurfer never samples are 0"),
            );
        }
        Ok(true)
    }

    /// `MRIcentralPlaneOfLeastVarianceNormalVoxel(src, w, x, y, z)`: the direction, or -1.
    pub fn mri_plane_of_least_variance(
        &mut self,
        m: &Mri,
        wsize: i32,
        at: [i32; 3],
    ) -> Result<i32, Stop> {
        let n = extents(m);
        let s = Steps {
            h: wsize.wrapping_sub(1) / 2,
            n,
            points: 0,
            place: Vec::new(),
            reach: [0; 3],
            regular: Default::default(),
        };
        if let Some(b) = Bytes::of(m) {
            return Ok(s.one(at, |p| b.near(p)));
        }
        let name = "MRIcentralPlaneOfLeastVarianceNormalVoxel";
        self.direct_needs_voxels(m, name)?;
        if n.contains(&0) {
            return Ok(-1);
        }
        // the bytes of a volume of another type, read one after the other: every point's first
        let mut bytes = std::collections::HashMap::new();
        for d in &TABLE {
            for yk in -s.h..=s.h {
                for xk in -s.h..=s.h {
                    let p: [i32; 3] = std::array::from_fn(|k| {
                        nint(along(at[k] as f32, d, k, yk, xk)).clamp(0, n[k] as i32 - 1)
                    });
                    if let std::collections::hash_map::Entry::Vacant(e) = bytes.entry(p) {
                        let place = self.row_place(m, p[0].into(), p[1].into(), p[2].into(), 0, 1);
                        e.insert(self.direct_read8(m, place, 1, name)[0]);
                    }
                }
            }
        }
        Ok(s.one(at, |p| bytes[&p]))
    }

    /// `MRIcpolvMedianAtVoxel(src, k, x, y, z, w)`.
    pub fn mri_plane_median(
        &mut self,
        m: &Mri,
        k: i32,
        p: [f32; 3],
        wsize: i32,
    ) -> Result<f32, Stop> {
        if !self.plane_window(wsize)? {
            return Ok(0.0);
        }
        let d = &TABLE[k.clamp(0, DIRECTIONS as i32 - 1) as usize];
        let h = wsize.wrapping_sub(1) / 2;
        let bytes = Bytes::of(m);
        let mut v = Vec::with_capacity(VALUES as usize);
        for yk in -h..=h {
            for xk in -h..=h {
                let q: [f32; 3] = std::array::from_fn(|k| along(p[k], d, k, yk, xk));
                v.push(match &bytes {
                    Some(b) => b.sample(q),
                    None => {
                        let mut s = 0.0;
                        self.mri_sample_volume(m, q[0].into(), q[1].into(), q[2].into(), &mut s)?;
                        crate::sse::narrow(s)
                    }
                });
            }
        }
        let take = (wsize * wsize) as usize;
        Ok(sorted_middle(&mut v, take, take / 2))
    }

    /// `MRIcpolvMedianCurveVoxel(src, labeled, x, y, z, w, len, gray_hi, wm_low)`: the voxel's label.
    pub fn mri_plane_curve_label(
        &mut self,
        m: &Mri,
        at: [i32; 3],
        wsize: i32,
        len: f32,
        gray_hi: f32,
        wm_low: f32,
    ) -> Result<i32, Stop> {
        let k = self.mri_plane_of_least_variance(m, wsize, at)?;
        let c = Curve {
            wsize,
            len,
            gray_hi,
            wm_low,
            whole: self.curve_written(),
        };
        self.curve_label(m, k, at, &c)
    }

    /// Whether the diagnostics write a voxel's curve (`med.plt`).
    fn curve_written(&self) -> bool {
        let both = crate::maths::histo::DIAG_WRITE | DIAG_VERBOSE;
        self.gdiag & both == both
    }

    fn curve_label(&mut self, m: &Mri, k: i32, at: [i32; 3], c: &Curve) -> Result<i32, Stop> {
        let k = k.max(0);
        if let Some(b) = Bytes::of(m) {
            let fast = match c.wsize {
                5 => label_inside::<25>(&b, k as usize, at, c),
                3 => label_inside::<9>(&b, k as usize, at, c),
                _ => None,
            };
            if let Some(l) = fast {
                return Ok(l);
            }
        }
        let n = normal(k as usize);
        let mut curve: Vec<(f32, f32)> = Vec::new();
        let (mut white, mut gray) = ((FAR, -1f32), (FAR, -1f32));
        let (mut what, mut val) = (AMBIGUOUS, -1f32);
        let mut dist = -c.len;
        while dist <= c.len {
            let p = std::array::from_fn(|k| at[k] as f32 + n[k] * dist);
            let v = self.mri_plane_median(m, k, p, c.wsize)?;
            if curve.len() == POSITIONS {
                self.note(&FS_1216, "more than 200 positions along a normal: refused (FreeSurfer writes past its tables)");
                self.error_exit(
                    codes::BAD_PARM,
                    b"MRIcpolvMedianCurveVoxel: more than 200 positions along the normal",
                )?;
                return Ok(AMBIGUOUS);
            }
            curve.push((dist, v));
            let d = dist.abs();
            if v >= c.gray_hi {
                if d < white.0 {
                    white = (d, v);
                }
            } else if v <= c.wm_low && d < gray.0 {
                gray = (d, v);
            }
            if d < f32::EPSILON {
                val = v;
                if v >= c.gray_hi {
                    what = WHITE;
                } else if v <= c.wm_low {
                    what = NOT_WHITE;
                }
                if what != AMBIGUOUS && !c.whole {
                    return Ok(what);
                }
            }
            dist += STEP;
        }
        if c.whole {
            let mut text = Vec::new();
            for &(d, v) in &curve {
                text.extend(sprintf_f64(b"%2.2f  ", f64::from(d)));
                text.extend(sprintf_f64(b"%2.3f\n", f64::from(v)));
            }
            let _ = std::fs::write(crate::files::path_of(b"med.plt"), text);
        }
        Ok(decide(c, &curve, what, val, [white, gray]))
    }

    /// `MRIcpolvMedianCurveSegment(src, labeled, NULL, w, len, gray_hi, wm_low)`: the labels, each ambiguous voxel's
    /// taken from its planes.
    #[allow(clippy::too_many_arguments)]
    pub fn mri_plane_curve_segment(
        &mut self,
        m: &Mri,
        labeled: &mut Mri,
        wsize: i32,
        len: f32,
        gray_hi: f32,
        wm_low: f32,
        threads: usize,
    ) -> Result<VolOut, Stop> {
        let g = |v: f32| String::from_utf8_lossy(&sprintf_f64(b"%g", f64::from(v))).into_owned();
        self.put_out(
            format!(
                "MRIcpolvMedianCurveSegment(): wsize={wsize}, len={}, gmhi={}, wmlow={}\n",
                g(len),
                g(gray_hi),
                g(wm_low)
            )
            .as_bytes(),
        );
        let Some(mut out) = self.mri_copy(labeled, None)?.new_object() else {
            return Ok(VolOut::Nothing);
        };
        let c = Curve {
            wsize,
            len,
            gray_hi,
            wm_low,
            whole: self.curve_written(),
        };
        let n = extents(m);
        let name = "MRIcpolvMedianCurveSegment";
        // each slice's ambiguous voxels with their labels; those a plane of which leaves the volume come after
        let mut slices: Vec<Vec<(usize, i32)>> = vec![Vec::new(); n[2]];
        let mut fast = false;
        if let (Some(b), Some(l)) = (Bytes::of(m), Bytes::of(labeled))
            && l.n == n
            && (wsize == 5 || wsize == 3)
        {
            let steps = Steps::new(wsize, n);
            let work = Slices {
                b,
                labels: l.v,
                steps: &steps,
                c: &c,
            };
            slices = map(threads, (0..n[2]).collect(), |z| {
                if wsize == 5 {
                    wide::run(Wide::<25>(&work, z))
                } else {
                    wide::run(Wide::<9>(&work, z))
                }
            });
            fast = true;
        }
        let (mut done, mut white) = (0i32, 0i32);
        for (z, found) in slices.into_iter().enumerate() {
            self.diag_show_pct_done(z as f32 / (n[2] as i32 - 1) as f32, 5);
            let found = if fast {
                found
            } else {
                let mut found = Vec::new();
                for y in 0..n[1] {
                    for x in 0..n[0] {
                        let place = self.row_place(labeled, x as i64, y as i64, z as i64, 0, 1);
                        if i32::from(self.direct_read8(labeled, place, 1, name)[0]) == AMBIGUOUS {
                            found.push((y * n[0] + x, 0));
                        }
                    }
                }
                found
            };
            for (i, label) in found {
                let (x, y) = (i % n[0], i / n[0]);
                let label = if label != 0 {
                    label
                } else {
                    self.mri_plane_curve_label(
                        m,
                        [x as i32, y as i32, z as i32],
                        wsize,
                        len,
                        gray_hi,
                        wm_low,
                    )?
                };
                done += 1;
                white += i32::from(label == WHITE);
                let place = self.row_place(&out, x as i64, y as i64, z as i64, 0, 1);
                self.direct_write(&mut out, place, &[label as u8], name);
            }
        }
        let all = m
            .geom
            .width
            .wrapping_mul(m.geom.height)
            .wrapping_mul(m.geom.depth) as f32;
        for (k, what) in [
            (done, "processed"),
            (white, "white"),
            (done - white, "non-white"),
        ] {
            let p =
                String::from_utf8_lossy(&sprintf_f64(b"%2.2f", f64::from(100.0 * k as f32 / all)))
                    .into_owned();
            self.put_out(format!("  {k:8} voxels {what} ({p}%)\n").as_bytes());
        }
        Ok(VolOut::New(out))
    }

    /// `MRIcpolvMaxWhiteAtVoxel(mri, x, y, z, w)`: the last direction with the most voxels above 0.5 in its plane.
    pub fn mri_plane_most_white(&mut self, m: &Mri, at: [i32; 3], wsize: i32) -> Result<i32, Stop> {
        if let Some(b) = Bytes::of(m) {
            return Ok(most_white_of(at, wsize, |p| b.near(p) > 0));
        }
        let e = [m.geom.width, m.geom.height, m.geom.depth];
        let h = wsize.wrapping_sub(1) / 2;
        let (mut best, mut most) = (0, 0);
        for (k, d) in TABLE.iter().enumerate() {
            let mut n = 0;
            for yk in -h..=h {
                for xk in -h..=h {
                    let p: [i32; 3] = std::array::from_fn(|k| {
                        nint(along(at[k] as f32, d, k, yk, xk)).clamp(0, e[k] - 1)
                    });
                    n += i32::from(self.mri_get_vox_val(m, p[0], p[1], p[2], 0, 0)? > 0.5);
                }
            }
            if n >= most {
                (best, most) = (k as i32, n);
            }
        }
        Ok(best)
    }

    /// `MRIcpolvAllQuadrantsFilled(mri, x, y, z, k, w)`.
    pub fn mri_plane_quadrants_filled(
        &mut self,
        m: &Mri,
        at: [i32; 3],
        k: i32,
        wsize: i32,
    ) -> Result<bool, Stop> {
        let bytes = Bytes::of(m);
        quadrants(at, k, wsize, |p| match &bytes {
            Some(b) => Ok(b.sample(p)),
            None => {
                let mut s = 0.0;
                self.mri_sample_volume(m, p[0].into(), p[1].into(), p[2].into(), &mut s)?;
                Ok(crate::sse::narrow(s))
            }
        })
    }
}

/// The last direction with the most points that are `on` in its plane (`on` takes a position as it is rounded).
pub(crate) fn most_white_of(at: [i32; 3], wsize: i32, on: impl Fn([i32; 3]) -> bool) -> i32 {
    let h = wsize.wrapping_sub(1) / 2;
    let (mut best, mut most) = (0, 0);
    for (k, d) in TABLE.iter().enumerate() {
        let mut n = 0;
        for yk in -h..=h {
            for xk in -h..=h {
                n += i32::from(on(std::array::from_fn(|k| {
                    nint(along(at[k] as f32, d, k, yk, xk))
                })));
            }
        }
        if n >= most {
            (best, most) = (k as i32, n);
        }
    }
    best
}

/// Whether a sample above 0.5 lies on each of a plane's four sides.
pub(crate) fn quadrants<E>(
    at: [i32; 3],
    k: i32,
    wsize: i32,
    mut sample: impl FnMut([f32; 3]) -> Result<f32, E>,
) -> Result<bool, E> {
    let d = &TABLE[k.clamp(0, DIRECTIONS as i32 - 1) as usize];
    let h = (wsize.wrapping_sub(1) / 2) as f32;
    for (e, back) in [(d.e1, false), (d.e1, true), (d.e2, false), (d.e2, true)] {
        let mut dist = 0.75f32;
        let mut found = false;
        while dist <= h {
            let p = std::array::from_fn(|k| {
                let (c, s) = (at[k] as f32, dist * e[k]);
                if back { c - s } else { c + s }
            });
            if sample(p)? > 0.5 {
                found = true;
                break;
            }
            dist += 0.75;
        }
        if !found {
            return Ok(false);
        }
    }
    Ok(true)
}

/// The work of [`Process::mri_plane_curve_segment`] on volumes of bytes.
struct Slices<'a> {
    b: Bytes<'a>,
    labels: &'a [u8],
    steps: &'a Steps,
    c: &'a Curve,
}

/// [`Slices::slice`] in the widest vectors the processor has.
struct Wide<'a, 'b, const N: usize>(&'a Slices<'b>, usize);

impl<const N: usize> Kernel for Wide<'_, '_, N> {
    type Out = Vec<(usize, i32)>;
    #[inline(always)]
    fn run<const BYTES: usize>(self) -> Self::Out {
        self.0.slice::<N>(self.1)
    }
}

impl Slices<'_> {
    /// The ambiguous voxels of slice `z` (their place in it) and their labels, 0 for one that is not decided here.
    #[inline(always)]
    fn slice<const N: usize>(&self, z: usize) -> Vec<(usize, i32)> {
        let [w, h, _] = self.b.n;
        let mut out = Vec::new();
        for y in 0..h {
            let row = (z * h + y) * w;
            let labels = &self.labels[row..row + w];
            let ordinary = self.steps.holds(1, y) && self.steps.holds(2, z);
            let mut x = 0;
            while let Some(from) = labels[x..]
                .iter()
                .position(|&l| i32::from(l) == AMBIGUOUS)
                .map(|p| p + x)
            {
                let block = ordinary
                    && from + BLOCK <= w
                    && (from..from + BLOCK).all(|x| self.steps.holds(0, x));
                let n = if block { BLOCK } else { 1 };
                let k = if block {
                    self.steps.block(self.b.v, row + from)
                } else {
                    [-1; BLOCK]
                };
                for x in from..from + n {
                    if i32::from(labels[x]) != AMBIGUOUS {
                        continue;
                    }
                    let at = [x as i32, y as i32, z as i32];
                    let k = if block {
                        k[x - from]
                    } else {
                        self.steps.one(at, |p| self.b.near(p))
                    };
                    out.push((
                        y * w + x,
                        label_inside::<N>(&self.b, k.max(0) as usize, at, self.c).unwrap_or(0),
                    ));
                }
                x = from + n;
            }
        }
        out
    }
}
