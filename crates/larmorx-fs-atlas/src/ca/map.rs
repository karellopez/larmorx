// SPDX-License-Identifier: Apache-2.0
//! Where each voxel of the image falls in the atlas (`specs/mri_ca_label.md` §4.1): the morph's
//! inverse (`specs/freesurfer-mri-ca-register.md` §4.10, `specs/freesurfer-io.md` §142,
//! `specs/freesurfer-filter.md` §24) to FreeSurfer's last bit, so that every voxel gets FreeSurfer's
//! prior point.
//!
//! Every node of the morph is spread over the eight voxels around its place; a voxel that got enough
//! of them is a *control* and keeps its mean; the others are filled from the controls: outward layer
//! by layer, then the mean of the controls within two voxels, then means of 27 voxels until no index
//! moves by one. The sums are in single precision in FreeSurfer's order, which the rounding to a
//! prior point can show.
//!
//! **How it is laid out.** While voxels are filled one here and one there, a voxel's three indices and
//! its count lie together ([`Cell`]): the sums over what is around it are additions of four numbers at
//! once. For the last means, which touch every voxel of the volume at every pass, the three volumes lie
//! apart and a row's sums run sixteen voxels at a time.

use larmorx_core::wide::{self, Kernel};
use rayon::prelude::*;

use crate::em::affine::single;
use crate::gca::Atlas;
use crate::invert::MorphFile;
use crate::reg::P3;
use crate::renorm::NONE;

/// [`prior_points`] for a linear transform `l` from the image's voxels to the atlas's: the atlas
/// voxel in single precision, as FreeSurfer has it, over the prior grid's spacing, rounded.
pub fn prior_points_linear(l: &[[f32; 4]; 4], img: [usize; 3], atlas: &Atlas) -> Vec<u32> {
    let [w, h, d] = img;
    let grid = atlas.prior_dims;
    let mut out = vec![NONE; w * h * d];
    out.par_chunks_mut((w * h).max(1))
        .enumerate()
        .for_each(|(z, out)| {
            for (o, out) in out.iter_mut().enumerate() {
                let v = [o % w, o / w, z].map(|v| v as f32);
                let p = single::place(l, v).map(|v| nint(v / atlas.prior_spacing));
                if (0..3).all(|a| p[a] >= 0 && (p[a] as usize) < grid[a]) {
                    *out = atlas.prior_index(p[0] as usize, p[1] as usize, p[2] as usize) as u32;
                }
            }
        });
    out
}

/// A morph's nodes, x outermost: where each lies in the image and in the atlas (both 0: no valid place).
pub struct Nodes<'a> {
    pub pos: &'a [P3],
    pub orig: &'a [P3],
    pub dims: [usize; 3],
}

impl<'a> From<&'a MorphFile> for Nodes<'a> {
    fn from(m: &'a MorphFile) -> Self {
        Nodes {
            pos: &m.pos,
            orig: &m.orig,
            dims: m.dims,
        }
    }
}

/// The three index volumes (x fastest).
type Three = [Vec<f32>; 3];
/// Voxels a row kernel takes at a time.
const LANES: usize = 16;

/// Each voxel's prior point (its index with x outermost), [`NONE`] outside the grid.
pub fn prior_points(m: &Nodes<'_>, img: [usize; 3], grid: [usize; 3]) -> Vec<u32> {
    let index = indices(m, img);
    let slice = img[0] * img[1];
    let mut out = vec![NONE; slice * img[2]];
    out.par_chunks_mut(slice.max(1))
        .enumerate()
        .for_each(|(s, out)| {
            let of = |a: usize| &index[a][s * slice..(s + 1) * slice];
            let (x, y, z) = (of(0), of(1), of(2));
            for (o, out) in out.iter_mut().enumerate() {
                let p = [x[o], y[o], z[o]].map(nint);
                if (0..3).all(|a| p[a] >= 0 && (p[a] as usize) < grid[a]) {
                    *out = ((p[0] as usize * grid[1] + p[1] as usize) * grid[2] + p[2] as usize)
                        as u32;
                }
            }
        });
    out
}

pub(super) fn nint(v: f32) -> i32 {
    let v = f64::from(v);
    (if v >= 0.0 { v + 0.5 } else { v - 0.5 }) as i32
}

/// A voxel while the volumes are filled: its three indices, and 1 where it has them (all 0 where it
/// has none).
type Cell = [f32; 4];

/// The index volumes: each voxel the node coordinates of the morph there.
pub fn indices(m: &Nodes<'_>, img: [usize; 3]) -> Three {
    let mut marks = crate::diag::Marks::new("LARMORX_CALABEL_TIMES");
    let mut cells = spread(m, img);
    marks.mark("map: spread");
    let control: Vec<u8> = cells
        .par_iter()
        .with_min_len(4096)
        .map(|c| c[3] as u8)
        .collect();
    let Some(mut region) = bounds(&control, img) else {
        return std::array::from_fn(|_| vec![0.0; cells.len()]); // no node in the image
    };
    let mut now = near_means(&cells, &control, img, widened(region, 2, img));
    marks.mark("map: means of the near controls");
    layers(&mut cells, &control, img);
    marks.mark("map: layers");
    // from here on `value` is FreeSurfer's work copy, `now` its destination: the layers' value where
    // no control was near
    let mut value: Three =
        std::array::from_fn(|a| cells.par_iter().with_min_len(4096).map(|c| c[a]).collect());
    drop(cells);
    let slice = img[0] * img[1];
    let mut change = [0.0f32; 3];
    for a in 0..3 {
        change[a] = now[a]
            .par_chunks_mut(slice)
            .zip(value[a].par_chunks(slice))
            .map(|(now, old)| {
                let mut most = 0.0f32;
                for (n, &o) in now.iter_mut().zip(old) {
                    if n.is_nan() {
                        *n = o;
                    }
                    most = most.max((*n - o).abs());
                }
                most
            })
            .reduce(|| 0.0, f32::max);
    }
    marks.mark("map: both copies");
    // each volume is filled on its own, so each has its own count of passes
    let mut left = [50; 3];
    let mut first = true;
    while left.iter().any(|&n| n > 0) {
        for a in 0..3 {
            if left[a] == 0 {
                continue;
            }
            let moved = pass(&now[a], &mut value[a], &control, img, region, first);
            std::mem::swap(&mut now[a], &mut value[a]);
            if first {
                // the first means outside the region are undone with this pass
                copy_outside(&now[a], &mut value[a], img, region);
            }
            left[a] = if moved.max(change[a]) < 1.0 {
                0
            } else {
                left[a] - 1
            };
            change[a] = 0.0;
        }
        region = widened(region, 1, img);
        first = false;
    }
    marks.mark(&format!("map: the passes, {left:?} left"));
    now
}

/// First and last voxels on each axis.
type Region = [[usize; 2]; 3];

fn widened(r: Region, by: usize, img: [usize; 3]) -> Region {
    [0, 1, 2].map(|a| [r[a][0].saturating_sub(by), (r[a][1] + by).min(img[a] - 1)])
}

/// The box of the controls.
fn bounds(control: &[u8], img: [usize; 3]) -> Option<Region> {
    let [w, h, _] = img;
    let boxes: Vec<Option<Region>> = control
        .par_chunks(w * h)
        .enumerate()
        .map(|(z, s)| {
            let mut r: Option<Region> = None;
            for (y, row) in s.chunks_exact(w).enumerate() {
                let Some(a) = row.iter().position(|&c| c != 0) else {
                    continue;
                };
                let b = row.iter().rposition(|&c| c != 0).unwrap_or(a);
                let r = r.get_or_insert([[a, b], [y, y], [z, z]]);
                r[0] = [r[0][0].min(a), r[0][1].max(b)];
                r[1][1] = y;
            }
            r
        })
        .collect();
    boxes
        .into_iter()
        .flatten()
        .reduce(|a, b| [0, 1, 2].map(|k| [a[k][0].min(b[k][0]), a[k][1].max(b[k][1])]))
}

/// The nodes spread over the image: the controls' cells, 0 elsewhere.
fn spread(m: &Nodes<'_>, img: [usize; 3]) -> Vec<Cell> {
    let [w, h, d] = img;
    let [nx, ny, nz] = m.dims;
    let at = |i: usize, j: usize, k: usize| (i * ny + j) * nz + k;
    let tiny = f64::from(f32::EPSILON);
    // the nodes in FreeSurfer's order (z outermost), by the slice below them
    // a place before the first voxel counts as the first, one past the last as the last; but a place
    // whose nearest voxel is just past the last one is in no volume, and its node is left out
    let low = |v: f64, n: usize| match v {
        v if v < 0.0 => 0.0,
        v if v >= n as f64 => (n - 1) as f64,
        v => v,
    };
    let lost = |v: f64, n: usize| v >= n as f64 - 0.5 && v < n as f64;
    let lists: Vec<Vec<Vec<u32>>> = (0..nz)
        .into_par_iter()
        .map(|k| {
            let mut by = vec![Vec::new(); d];
            for j in 0..ny {
                for i in 0..nx {
                    let n = at(i, j, k);
                    let (p, o) = (m.pos[n], m.orig[n]);
                    if p.iter().chain(&o).all(|v| v.abs() < tiny) {
                        continue; // no valid place
                    }
                    if lost(p[0], w) || lost(p[1], h) || lost(p[2], d) {
                        continue;
                    }
                    by[low(p[2], d) as usize].push(((k * ny + j) * nx + i) as u32);
                }
            }
            by
        })
        .collect();
    let mut cells = vec![[0.0f32; 4]; w * h * d];
    cells
        .par_chunks_mut(w * h)
        .enumerate()
        .for_each(|(s, sum)| {
            // the nodes whose lower corner lies in this slice, and those of the slice before
            // (their upper corner), in the nodes' order: list by list of `lists`
            for of_k in &lists {
                let here = &of_k[s];
                let before: &[u32] = if s > 0 { &of_k[s - 1] } else { &[] };
                let (mut a, mut b) = (0, 0);
                while a < here.len() || b < before.len() {
                    let upper = a == here.len() || (b < before.len() && before[b] < here[a]);
                    let id = if upper {
                        b += 1;
                        before[b - 1]
                    } else {
                        a += 1;
                        here[a - 1]
                    } as usize;
                    let (i, j, k) = (id % nx, (id / nx) % ny, id / (nx * ny));
                    let p = m.pos[at(i, j, k)];
                    let (x, y, z) = (low(p[0], w), low(p[1], h), low(p[2], d));
                    let (x0, y0) = (x as usize, y as usize);
                    let (x1, y1) = ((x0 + 1).min(w - 1), (y0 + 1).min(h - 1));
                    let (dx, dy) = (x - x0 as f64, y - y0 as f64);
                    let dz = z - (z as usize) as f64;
                    // (at the last slice both corners are this one)
                    let wz = match (upper, s == d - 1) {
                        (true, _) => [dz, 0.0],
                        (false, true) => [1.0 - dz, dz],
                        (false, false) => [1.0 - dz, 0.0],
                    };
                    let v = [i as f64, j as f64, k as f64, 1.0];
                    for (xx, wx) in [(x0, 1.0 - dx), (x1, dx)] {
                        for (yy, wy) in [(y0, 1.0 - dy), (y1, dy)] {
                            let to = &mut sum[xx + w * yy];
                            for wz in wz {
                                let weight = wx * wy * wz;
                                if weight == 0.0 {
                                    continue;
                                }
                                for c in 0..4 {
                                    to[c] = (f64::from(to[c]) + weight * v[c]) as f32;
                                }
                            }
                        }
                    }
                }
            }
            for s in sum {
                let n = s[3];
                *s = if n > 0.0 && f64::from(n) >= 0.1 {
                    [s[0] / n, s[1] / n, s[2] / n, 1.0]
                } else {
                    [0.0; 4]
                };
            }
        });
    cells
}

/// The voxels asked for of a row (their places in it): the sum over what is within `reach` of each,
/// slice by slice, row by row, from the left, each addition rounded; places held inside the volume.
struct Sums<'a> {
    cells: &'a [Cell],
    img: [usize; 3],
    /// The row's y and z.
    at: [usize; 2],
    asked: &'a [u32],
    reach: usize,
    out: &'a mut Vec<Cell>,
}

impl Kernel for Sums<'_> {
    type Out = ();
    #[inline(always)]
    fn run<const BYTES: usize>(self) {
        match self.reach {
            1 => self.of::<3>(),
            _ => self.of::<5>(),
        }
    }
}

impl Sums<'_> {
    #[inline(always)]
    fn of<const WIDE: usize>(self) {
        let [w, h, d] = self.img;
        let reach = WIDE / 2;
        let held = |v: usize, k: usize, n: usize| (v + k).saturating_sub(reach).min(n - 1);
        let rows: [[&[Cell]; WIDE]; WIDE] = std::array::from_fn(|dz| {
            std::array::from_fn(|dy| {
                let o = w * (held(self.at[0], dy, h) + h * held(self.at[1], dz, d));
                &self.cells[o..o + w]
            })
        });
        // (the additions of one voxel wait for each other: four voxels side by side do not)
        const AT_ONCE: usize = 4;
        let inside = |x: u32| x as usize >= reach && x as usize + reach < w;
        let mut asked = self.asked;
        while let Some((&x, rest)) = asked.split_first() {
            if let Some(four) = asked.first_chunk::<AT_ONCE>()
                && four.iter().all(|&x| inside(x))
            {
                let mut s = [[0.0f32; 4]; AT_ONCE];
                for r in rows.iter().flatten() {
                    let near = four.map(|x| &r[x as usize - reach..x as usize - reach + WIDE]);
                    for k in 0..WIDE {
                        for (s, near) in s.iter_mut().zip(near) {
                            for a in 0..4 {
                                s[a] += near[k][a];
                            }
                        }
                    }
                }
                self.out.extend_from_slice(&s);
                asked = &asked[AT_ONCE..];
                continue;
            }
            let mut s = [0.0f32; 4];
            for r in rows.iter().flatten() {
                for k in 0..WIDE {
                    let c = &r[held(x as usize, k, w)];
                    for a in 0..4 {
                        s[a] += c[a];
                    }
                }
            }
            self.out.push(s);
            asked = rest;
        }
    }
}

/// The volumes a filling starts from: a control's value, for another voxel of the region the mean of
/// the controls within two voxels of it, NaN where there is none.
fn near_means(cells: &[Cell], control: &[u8], img: [usize; 3], region: Region) -> Three {
    /// The rows of a strip, which is taken through all slices before the next one.
    const ROWS: usize = 32;
    let [w, h, _] = img;
    let slice = w * h;
    let mut out: Three = std::array::from_fn(|_| vec![0.0f32; cells.len()]);
    let [ox, oy, oz] = &mut out;
    let mut parts: Vec<_> = ox
        .chunks_mut(slice)
        .zip(oy.chunks_mut(slice))
        .zip(oz.chunks_mut(slice))
        .enumerate()
        .flat_map(|(z, ((ox, oy), oz))| {
            ox.chunks_mut(w * ROWS)
                .zip(oy.chunks_mut(w * ROWS))
                .zip(oz.chunks_mut(w * ROWS))
                .enumerate()
                .map(move |(strip, ((ox, oy), oz))| (strip, z, [ox, oy, oz]))
        })
        .collect();
    parts.sort_by_key(|p| (p.0, p.1));
    let bits: Vec<u64> = control.par_chunks(w).flat_map_iter(row_bits).collect();
    parts.into_par_iter().for_each(|(strip, z, out)| {
        let (mut asked, mut sums) = (Vec::new(), Vec::new());
        let mut near = vec![0u64; w.div_ceil(64)];
        for row in 0..out[0].len() / w {
            let y = strip * ROWS + row;
            let first = w * (h * z + y);
            let held = &control[first..first + w];
            let own = &cells[first..first + w];
            asked.clear();
            sums.clear();
            bits_around(&bits, img, [y, z], 2, &mut near);
            for (x, (c, &h)) in own.iter().zip(held).enumerate() {
                let v = if h != 0 { *c } else { [f32::NAN; 4] };
                for a in 0..3 {
                    out[a][w * row + x] = v[a];
                }
                if h == 0
                    && [x, y, z]
                        .iter()
                        .zip(region)
                        .all(|(&v, r)| r[0] <= v && v <= r[1])
                {
                    asked.push(x as u32);
                }
            }
            wide::run(Sums {
                cells,
                img,
                at: [y, z],
                asked: &asked,
                reach: 2,
                out: &mut sums,
            });
            for (&x, s) in asked.iter().zip(&sums) {
                for a in 0..3 {
                    // (NaN where no control is near)
                    out[a][w * row + x as usize] = s[a] / s[3];
                }
            }
        }
    });
    out
}

/// The voxels that are no controls filled outward: each layer the voxels beside what is filled, each
/// the mean of the filled ones around it. Which they are is found from one bit a voxel, only around the
/// rows that the layer before has filled something in.
fn layers(cells: &mut [Cell], control: &[u8], img: [usize; 3]) {
    let [w, h, d] = img;
    let words = w.div_ceil(64);
    // the voxels filled, those of the last layer, those of the next; the rows that hold some of them
    let mut filled: Vec<u64> = control.par_chunks(w).flat_map_iter(row_bits).collect();
    let mut last = filled.clone();
    let mut next = vec![0u64; filled.len()];
    let mut rows: Vec<u32> = (0..(h * d) as u32).collect();
    let mut noted = vec![false; h * d];
    // a row's bits past its end count as filled
    if w % 64 != 0 {
        for row in filled.chunks_exact_mut(words) {
            row[words - 1] |= u64::MAX << (w % 64);
        }
    }
    loop {
        let mut beside: Vec<u32> = Vec::new();
        for &r in &rows {
            let (y, z) = (r as usize % h, r as usize / h);
            let own = &last[words * r as usize..][..words];
            if own.iter().all(|&b| b == 0) {
                continue;
            }
            for zz in z.saturating_sub(1)..=(z + 1).min(d - 1) {
                for yy in y.saturating_sub(1)..=(y + 1).min(h - 1) {
                    let q = zz * h + yy;
                    let mut any = 0;
                    for k in 0..words {
                        let left = if k > 0 { own[k - 1] >> 63 } else { 0 };
                        let right = own.get(k + 1).map_or(0, |b| b << 63);
                        let near = own[k] | own[k] << 1 | own[k] >> 1 | left | right;
                        let new = near & !filled[words * q + k];
                        next[words * q + k] |= new;
                        any |= new;
                    }
                    if any != 0 && !noted[q] {
                        noted[q] = true;
                        beside.push(q as u32);
                    }
                }
            }
        }
        if beside.is_empty() {
            return;
        }
        beside.sort_unstable();
        // the layer's means, from what was filled before it
        let made: Vec<(Vec<u32>, Vec<Cell>)> = beside
            .par_chunks(64)
            .map(|rows| {
                let (mut asked, mut sums, mut places) = (Vec::new(), Vec::new(), Vec::new());
                for &r in rows {
                    let r = r as usize;
                    asked.clear();
                    for (k, &bits) in next[words * r..][..words].iter().enumerate() {
                        let mut bits = bits;
                        while bits != 0 {
                            asked.push(64 * k as u32 + bits.trailing_zeros());
                            bits &= bits - 1;
                        }
                    }
                    wide::run(Sums {
                        cells,
                        img,
                        at: [r % h, r / h],
                        asked: &asked,
                        reach: 1,
                        out: &mut sums,
                    });
                    places.extend(asked.iter().map(|x| (w * r) as u32 + x));
                }
                for s in &mut sums {
                    let n = s[3];
                    *s = [s[0] / n, s[1] / n, s[2] / n, 1.0];
                }
                (places, sums)
            })
            .collect();
        for (places, sums) in made {
            for (o, s) in places.into_iter().zip(sums) {
                cells[o as usize] = s;
            }
        }
        for &r in &rows {
            last[words * r as usize..][..words].fill(0);
        }
        for &r in &beside {
            noted[r as usize] = false;
            for k in words * r as usize..words * (r as usize + 1) {
                last[k] = next[k];
                filled[k] |= next[k];
                next[k] = 0;
            }
        }
        rows = beside;
    }
}

/// The voxels of a row (its y and z) within `reach` of one whose bit is set.
fn bits_around(bits: &[u64], img: [usize; 3], at: [usize; 2], reach: usize, near: &mut [u64]) {
    let [_, h, d] = img;
    let words = near.len();
    near.fill(0);
    for z in at[1].saturating_sub(reach)..=(at[1] + reach).min(d - 1) {
        for y in at[0].saturating_sub(reach)..=(at[0] + reach).min(h - 1) {
            for (n, &b) in near.iter_mut().zip(&bits[words * (h * z + y)..]) {
                *n |= b;
            }
        }
    }
    for _ in 0..reach {
        let mut before = 0;
        for k in 0..words {
            let own = near[k];
            let after = near.get(k + 1).map_or(0, |b| b << 63);
            near[k] = own | own << 1 | own >> 1 | before >> 63 | after;
            before = own;
        }
    }
}

/// A row's voxels as bits.
fn row_bits(row: &[u8]) -> impl Iterator<Item = u64> + '_ {
    row.chunks(64).map(|c| {
        (0..)
            .zip(c)
            .fold(0, |b, (k, &v)| b | u64::from(v != 0) << k)
    })
}

/// One pass of the soap bubble: the voxels of the region that are no controls take the mean of the
/// 27 of `now` around them, in `next`; the largest change, against what `next` held in the first
/// pass, against `now` later. (Outside the region, and at the controls, both hold the same.)
fn pass(
    now: &[f32],
    next: &mut [f32],
    control: &[u8],
    img: [usize; 3],
    region: Region,
    first: bool,
) -> f32 {
    let [w, h, d] = img;
    next.par_chunks_mut(w * h)
        .enumerate()
        .skip(region[2][0])
        .take(region[2][1] + 1 - region[2][0])
        .map(|(z, next)| {
            let zs = [z.saturating_sub(1), z, (z + 1).min(d - 1)];
            let mut most = 0.0f32;
            for y in region[1][0]..=region[1][1] {
                let ys = [y.saturating_sub(1), y, (y + 1).min(h - 1)];
                most = most.max(wide::run(Pass {
                    rows: std::array::from_fn(|s| &now[w * (h * zs[s / 3] + ys[s % 3])..][..w]),
                    control: &control[w * (h * z + y)..][..w],
                    next: &mut next[w * y..][..w],
                    across: region[0],
                    first,
                }));
            }
            most
        })
        .reduce(|| 0.0, f32::max)
}

/// A row of a pass.
struct Pass<'a> {
    /// The nine rows around it, slice by slice; the fifth is its own.
    rows: [&'a [f32]; 9],
    control: &'a [u8],
    next: &'a mut [f32],
    /// Its first and last voxel in the region.
    across: [usize; 2],
    first: bool,
}

impl Kernel for Pass<'_> {
    type Out = f32;
    #[inline(always)]
    fn run<const BYTES: usize>(self) -> f32 {
        let n = self.next.len();
        let [from, to] = self.across;
        let mut most = [0.0f32; LANES];
        // the voxels taken together: those whose neighbours are all in the row, when they are enough
        let (low, high) = (from.max(1), (to + 1).min(n - 1));
        let together = if low + LANES <= high { low..high } else { 0..0 };
        for x in (from..=to).filter(|x| !together.contains(x)) {
            let mut s = 0.0f32;
            for r in self.rows {
                for q in [x.saturating_sub(1), x, (x + 1).min(n - 1)] {
                    s += r[q];
                }
            }
            if self.control[x] == 0 {
                let old = if self.first {
                    self.next[x]
                } else {
                    self.rows[4][x]
                };
                let new = s / 27.0;
                self.next[x] = new;
                most[0] = most[0].max((new - old).abs());
            }
        }
        let mut done = together.start;
        while done < together.end {
            // the last ones begin earlier, over some that are done: those keep what they have
            let x = done.min(together.end - LANES);
            let again = done - x;
            let mut s = [0.0f32; LANES];
            for r in self.rows {
                let r = &r[x - 1..x + LANES + 1];
                for d in 0..3 {
                    let r: &[f32] = &r[d..d + LANES];
                    for l in 0..LANES {
                        s[l] += r[l];
                    }
                }
            }
            let own = &self.rows[4][x..x + LANES];
            let held = &self.control[x..x + LANES];
            let next = &mut self.next[x..x + LANES];
            for l in 0..LANES {
                let old = if self.first { next[l] } else { own[l] };
                let keeps = (held[l] != 0) | (l < again);
                let new = if keeps { next[l] } else { s[l] / 27.0 };
                next[l] = new;
                let change = if keeps { 0.0 } else { (new - old).abs() };
                most[l] = if change > most[l] { change } else { most[l] };
            }
            done = x + LANES;
        }
        most.into_iter().fold(0.0, f32::max)
    }
}

/// `to` made `from` outside the region.
fn copy_outside(from: &[f32], to: &mut [f32], img: [usize; 3], region: Region) {
    let [w, h, _] = img;
    to.par_chunks_mut(w * h)
        .zip(from.par_chunks(w * h))
        .enumerate()
        .for_each(|(z, (to, from))| {
            for y in 0..h {
                let (to, from) = (&mut to[w * y..][..w], &from[w * y..][..w]);
                if (region[1][0]..=region[1][1]).contains(&y)
                    && (region[2][0]..=region[2][1]).contains(&z)
                {
                    let [a, b] = region[0];
                    to[..a].copy_from_slice(&from[..a]);
                    to[b + 1..].copy_from_slice(&from[b + 1..]);
                } else {
                    to.copy_from_slice(from);
                }
            }
        });
}
