// SPDX-License-Identifier: Apache-2.0
//! The likelihood of the quick way (relay 51): its energy (§4.4) and direction (§4.7 step 2), sixteen nodes at a time.
//!
//! A node's voxels come out of memory as four or twelve short runs along the bytes' fastest axis; from there on
//! everything is single-precision arithmetic in lanes. A sample's fractions are exact (a coordinate below 256 in
//! single precision less its whole part), so it is FreeSurfer's within a few of the last places of single precision.
//! Nodes at the image's edge go one at a time through [`Image`]'s own samplers.

use larmorx_core::wide::Kernel;

use crate::image::Image;
use crate::reg::{D3, P3, dot};

/// The nodes that go together.
pub const L: usize = 16;

/// A slab's nodes with a likelihood, a list for each of their numbers.
#[derive(Default)]
pub struct Likely {
    /// Their places in the slab.
    pub at: Vec<u32>,
    /// Their places in a slab's rows of three components, one row after the other ([`crate::quick::cells::Rows`]).
    pub to: Vec<u32>,
    pub mean: Vec<f32>,
    /// The variances' reciprocals.
    pub share: Vec<f32>,
    pub logdet: Vec<f64>,
    pub unknown: Vec<bool>,
}

/// Where the nodes lie: at the slab's places, or moved from there by `t g`.
#[derive(Clone, Copy)]
pub struct Places<'a> {
    pub pos: &'a [P3],
    pub g: Option<&'a [D3]>,
}

impl Places<'_> {
    #[inline(always)]
    fn at(&self, i: usize, t: f32) -> [f32; 3] {
        let p = self.pos[i];
        match self.g {
            None => [p[0] as f32, p[1] as f32, p[2] as f32],
            Some(g) => {
                let g = g[i];
                [
                    (p[0] + f64::from(t * g[0])) as f32,
                    (p[1] + f64::from(t * g[1])) as f32,
                    (p[2] + f64::from(t * g[2])) as f32,
                ]
            }
        }
    }
}

type Lanes = [f32; L];

/// `a + f (b - a)`, lane by lane.
#[inline(always)]
fn between(f: &Lanes, a: &Lanes, b: &Lanes) -> Lanes {
    let mut r = [0.0; L];
    for l in 0..L {
        r[l] = a[l] + f[l] * (b[l] - a[l]);
    }
    r
}

/// The voxels below a batch's places: their indices and the fractions past them; `None` where one of the nodes has not
/// a voxel before it and two after it along every axis.
#[inline(always)]
fn voxels(p: &[Lanes; 3], dims: [usize; 3], step: [usize; 3]) -> Option<([usize; L], [Lanes; 3])> {
    let mut inside = true;
    let mut at = [0i32; L];
    let mut f = [[0.0; L]; 3];
    for a in 0..3 {
        let last = dims[a] as f32 - 2.0;
        let by = step[a] as i32;
        for l in 0..L {
            inside &= (p[a][l] >= 1.0) & (p[a][l] < last);
        }
        if !inside {
            return None;
        }
        for l in 0..L {
            let whole = p[a][l] as i32;
            f[a][l] = p[a][l] - whole as f32;
            at[l] += whole * by;
        }
    }
    let mut index = [0usize; L];
    for l in 0..L {
        index[l] = at[l] as usize;
    }
    Some((index, f))
}

/// The `N`-th of a run's voxels, in lanes.
#[inline(always)]
fn nth<const N: u32>(run: &[u32; L]) -> Lanes {
    let mut r = [0.0; L];
    for l in 0..L {
        r[l] = ((run[l] >> (8 * N)) & 255) as i32 as f32;
    }
    r
}

/// A run's samples between its voxels `A` and `B` along z.
#[inline(always)]
fn along<const A: u32, const B: u32>(f: &Lanes, run: &[u32; L]) -> Lanes {
    between(f, &nth::<A>(run), &nth::<B>(run))
}

/// `(1 - f) (b - a) + f (d - c)`.
#[inline(always)]
fn slope(f: &Lanes, [a, b, c, d]: [&Lanes; 4]) -> Lanes {
    let mut r = [0.0; L];
    for l in 0..L {
        let (before, after) = (b[l] - a[l], d[l] - c[l]);
        r[l] = before + f[l] * (after - before);
    }
    r
}

/// The samples between the `N`-th voxels of the four runs around the nodes.
#[inline(always)]
fn across<const N: u32>(fx: &Lanes, fy: &Lanes, run: &[[u32; L]; 12]) -> Lanes {
    let near = between(fy, &nth::<N>(&run[0]), &nth::<N>(&run[1]));
    let far = between(fy, &nth::<N>(&run[2]), &nth::<N>(&run[3]));
    between(fx, &near, &far)
}

#[inline(always)]
fn two(b: &[u8], i: usize) -> u32 {
    let v: [u8; 2] = b[i..i + 2].try_into().expect("two voxels");
    u32::from(u16::from_le_bytes(v))
}

#[inline(always)]
fn four(b: &[u8], i: usize) -> u32 {
    u32::from_le_bytes(b[i..i + 4].try_into().expect("four voxels"))
}

/// The trilinear samples at the voxels `at` and the fractions `f` past them.
#[inline(always)]
fn sample(b: &[u8], at: &[usize; L], [sx, sy, _]: [usize; 3], [fx, fy, fz]: &[Lanes; 3]) -> Lanes {
    let mut run = [[0u32; L]; 4];
    for l in 0..L {
        let i = at[l];
        run[0][l] = two(b, i);
        run[1][l] = two(b, i + sy);
        run[2][l] = two(b, i + sx);
        run[3][l] = two(b, i + sx + sy);
    }
    let near = between(fy, &along::<0, 1>(fz, &run[0]), &along::<0, 1>(fz, &run[1]));
    let far = between(fy, &along::<0, 1>(fz, &run[2]), &along::<0, 1>(fz, &run[3]));
    between(fx, &near, &far)
}

/// The image's slopes there, from the trilinear samples one voxel before and after along each axis: twice each axis'
/// difference over two voxels.
#[inline(always)]
fn slopes(
    b: &[u8],
    at: &[usize; L],
    [sx, sy, _]: [usize; 3],
    [fx, fy, fz]: &[Lanes; 3],
) -> [Lanes; 3] {
    let mut run = [[0u32; L]; 12];
    for l in 0..L {
        let i = at[l];
        let (near, far) = (i - 1, i + sx - 1);
        run[0][l] = four(b, near);
        run[1][l] = four(b, near + sy);
        run[2][l] = four(b, far);
        run[3][l] = four(b, far + sy);
        run[4][l] = two(b, i - sx);
        run[5][l] = two(b, i - sx + sy);
        run[6][l] = two(b, i + 2 * sx);
        run[7][l] = two(b, i + 2 * sx + sy);
        run[8][l] = two(b, i - sy);
        run[9][l] = two(b, i + sx - sy);
        run[10][l] = two(b, i + 2 * sy);
        run[11][l] = two(b, i + sx + 2 * sy);
    }
    let p00 = along::<1, 2>(fz, &run[0]);
    let p01 = along::<1, 2>(fz, &run[1]);
    let p10 = along::<1, 2>(fz, &run[2]);
    let p11 = along::<1, 2>(fz, &run[3]);
    let beside = [
        along::<0, 1>(fz, &run[4]),
        along::<0, 1>(fz, &run[5]),
        along::<0, 1>(fz, &run[6]),
        along::<0, 1>(fz, &run[7]),
        along::<0, 1>(fz, &run[8]),
        along::<0, 1>(fz, &run[9]),
        along::<0, 1>(fz, &run[10]),
        along::<0, 1>(fz, &run[11]),
    ];
    let x = slope(
        fx,
        [
            &between(fy, &beside[0], &beside[1]),
            &between(fy, &p10, &p11),
            &between(fy, &p00, &p01),
            &between(fy, &beside[2], &beside[3]),
        ],
    );
    let y = slope(
        fy,
        [
            &between(fx, &beside[4], &beside[5]),
            &between(fx, &p01, &p11),
            &between(fx, &p00, &p10),
            &between(fx, &beside[6], &beside[7]),
        ],
    );
    let z = slope(
        fz,
        [
            &across::<0>(fx, fy, &run),
            &across::<2>(fx, fy, &run),
            &across::<1>(fx, fy, &run),
            &across::<3>(fx, fy, &run),
        ],
    );
    [x, y, z]
}

/// The squared distances from the classes' means, in standard deviations.
#[inline(always)]
fn distances(v: &Lanes, mean: &Lanes, share: &Lanes) -> Lanes {
    let mut r = [0.0; L];
    for l in 0..L {
        let d = v[l] - mean[l];
        r[l] = d * d * share[l];
    }
    r
}

/// Adds the energies of the nodes that are not left out.
#[inline(always)]
fn add_up(sums: &mut [f64; L], squared: &Lanes, logdet: &[f64; L], out: &[bool; L]) {
    for l in 0..L {
        let e = f64::from(squared[l]) + logdet[l];
        sums[l] += if out[l] { 0.0 } else { e };
    }
}

fn total(mut s: [f64; L]) -> f64 {
    let mut n = L / 2;
    while n > 0 {
        for l in 0..n {
            s[l] += s[l + n];
        }
        n /= 2;
    }
    s[0]
}

/// The energy of a slab's nodes under two sets of marks (the nodes marked have none), and `weight` times the
/// directions of those the second set leaves, added to `out`.
pub struct Pull<'a> {
    pub nodes: &'a Likely,
    pub image: &'a Image,
    pub blurred: &'a Image,
    pub places: Places<'a>,
    pub marks: [&'a [bool]; 2],
    pub weight: f64,
    pub out: &'a mut [f32],
    /// The nodes of a row.
    pub nz: usize,
}

impl Kernel for Pull<'_> {
    type Out = [f64; 2];

    #[inline(always)]
    fn run<const BYTES: usize>(self) -> [f64; 2] {
        let Pull {
            nodes: n,
            image,
            blurred,
            places,
            marks,
            weight,
            out,
            nz,
        } = self;
        let (dims, step) = (image.dims, image.bytes_steps());
        let bytes = image.bytes().zip(blurred.bytes());
        let size: D3 = std::array::from_fn(|a| (0.5 / image.sizes[a]) as f32);
        let strong = weight as f32;
        let mut sums = [[0.0f64; L]; 2];
        let mut rest = [0.0f64; 2];
        for from in (0..n.at.len()).step_by(L) {
            let to = (from + L).min(n.at.len());
            let mut p = [[0.0f32; L]; 3];
            for (l, &i) in n.at[from..to].iter().enumerate() {
                let q = places.at(i as usize, 0.0);
                for a in 0..3 {
                    p[a][l] = q[a];
                }
            }
            let whole = to - from == L;
            let found = if whole { voxels(&p, dims, step) } else { None };
            let (Some((image, blurred)), Some((at, f))) = (bytes, found) else {
                for k in from..to {
                    let i = n.at[k] as usize;
                    let (e, g) = one(n, k, [image, blurred], places.pos[i], weight);
                    for s in 0..2 {
                        rest[s] += if marks[s][i] { 0.0 } else { e };
                    }
                    if !marks[1][i] {
                        let to = n.to[k] as usize;
                        out[to] += g[0];
                        out[to + nz] += g[1];
                        out[to + 2 * nz] += g[2];
                    }
                }
                continue;
            };
            let (mean, share) = (lanes(&n.mean, from), lanes(&n.share, from));
            let (unknown, logdet) = (lanes(&n.unknown, from), lanes(&n.logdet, from));
            let v = sample(image, &at, step, &f);
            let squared = distances(&v, mean, share);
            let mut left = [[false; L]; 2];
            for l in 0..L {
                let i = n.at[from + l] as usize;
                left[0][l] = marks[0][i];
                left[1][l] = marks[1][i];
            }
            add_up(&mut sums[0], &squared, logdet, &left[0]);
            add_up(&mut sums[1], &squared, logdet, &left[1]);
            let [gx, gy, gz] = slopes(blurred, &at, step, &f);
            let mut g = [[0.0f32; L]; 3];
            for l in 0..L {
                let d = [gx[l] * size[0], gy[l] * size[1], gz[l] * size[2]];
                let len = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
                let e = (mean[l] - v[l]).clamp(-1000.0, 1000.0) * share[l];
                // (nothing there: §4.7 step 2's limit for an unknown node)
                let e = if unknown[l] & (v[l] < f32::EPSILON) & (e > 0.5) {
                    0.5
                } else {
                    e
                };
                let k = strong * e / if len >= f32::EPSILON { len } else { 1.0 };
                (g[0][l], g[1][l], g[2][l]) = (d[0] * k, d[1] * k, d[2] * k);
            }
            for l in 0..L {
                if !left[1][l] {
                    let to = n.to[from + l] as usize;
                    out[to] += g[0][l];
                    out[to + nz] += g[1][l];
                    out[to + 2 * nz] += g[2][l];
                }
            }
        }
        std::array::from_fn(|s| rest[s] + total(sums[s]))
    }
}

/// The sixteen values from `i` on.
#[inline(always)]
fn lanes<T>(v: &[T], i: usize) -> &[T; L] {
    v[i..].first_chunk().expect("sixteen nodes")
}

/// Node `k`'s energy and its direction, by itself.
#[inline(never)]
fn one(n: &Likely, k: usize, [image, blurred]: [&Image; 2], p: P3, weight: f64) -> (f64, D3) {
    let v = image.sample_single(p);
    let d = v - n.mean[k];
    let mut e = (-d).clamp(-1000.0, 1000.0) * n.share[k];
    if n.unknown[k] && v.abs() < f32::EPSILON {
        e = e.min(0.5);
    }
    let g = blurred.gradient(p);
    let len = dot(g, g).sqrt();
    let by = weight * f64::from(e)
        / if len >= f64::from(f32::EPSILON) {
            len
        } else {
            1.0
        };
    let energy = f64::from(d * d * n.share[k]) + n.logdet[k];
    (energy, g.map(|g| (g * by) as f32))
}

/// The energies of a slab's nodes that `marks` leaves, moved by each of the sizes `sizes`.
pub struct Trials<'a> {
    pub nodes: &'a Likely,
    pub image: &'a Image,
    pub places: Places<'a>,
    pub marks: &'a [bool],
    pub sizes: &'a [f32],
    pub sums: &'a mut [f64],
}

impl Kernel for Trials<'_> {
    type Out = ();

    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        let Trials {
            nodes: n,
            image,
            places,
            marks,
            sizes,
            sums: out,
        } = self;
        let (dims, step) = (image.dims, image.bytes_steps());
        out.fill(0.0);
        for from in (0..n.at.len()).step_by(L) {
            let to = (from + L).min(n.at.len());
            for (&t, out) in sizes.iter().zip(out.iter_mut()) {
                let mut p = [[0.0f32; L]; 3];
                for (l, &i) in n.at[from..to].iter().enumerate() {
                    let q = places.at(i as usize, t);
                    for a in 0..3 {
                        p[a][l] = q[a];
                    }
                }
                let whole = to - from == L;
                let found = if whole { voxels(&p, dims, step) } else { None };
                let (Some(bytes), Some((at, f))) = (image.bytes(), found) else {
                    for k in from..to {
                        let i = n.at[k] as usize;
                        if !marks[i] {
                            let p = places.at(i, t).map(f64::from);
                            let d = image.sample_single(p) - n.mean[k];
                            *out += f64::from(d * d * n.share[k]) + n.logdet[k];
                        }
                    }
                    continue;
                };
                let v = sample(bytes, &at, step, &f);
                let squared = distances(&v, lanes(&n.mean, from), lanes(&n.share, from));
                let mut left = [false; L];
                for l in 0..L {
                    left[l] = marks[n.at[from + l] as usize];
                }
                let mut sums = [0.0; L];
                add_up(&mut sums, &squared, lanes(&n.logdet, from), &left);
                *out += total(sums);
            }
        }
    }
}
