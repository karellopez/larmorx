// SPDX-License-Identifier: Apache-2.0
//! The structures of the renormalisation under a linear transform (`-align` with an affine;
//! `specs/freesurfer-mri-ca-register.md` §4.9a): each structure of the atlas, with a rim of what lies
//! around it, is first moved onto the image by an affine and a contrast of its own (S. Periaswamy and
//! H. Farid, 2003), and the voxels it then covers give its histogram.
//!
//! **What is kept from round to round.** The least squares' 13 x 13 matrix depends on the structure alone,
//! not on where it stands, so it is summed and inverted once a structure; a round samples the image at the
//! structure's voxels (on every thread) and sums the 13 numbers of the right side (in the voxels' order,
//! in single precision, as FreeSurfer does). The volumes are kept only where structures can be.

use larmorx_fs_core::maths::Returned;
use larmorx_fs_core::maths::matrix::{MATRIX_REAL, Matrix};
use larmorx_fs_core::{Process, Stop};
use rayon::prelude::*;

use super::ventricles::Shapes;
use crate::em::affine::single;
use crate::em::cli::Rows;
use crate::em::cli::f as number;
use crate::gca::Atlas;
use crate::image::Image;
use crate::names::label_name;
use crate::renorm::{ALIGN, Bins, Find, NONE, Scales, Stores, is_border};

/// No label at a prior point.
const NO_LABEL: u16 = u16::MAX;
/// How far a structure's rim and its erosions reach.
const MARGIN: usize = 7;
const ROUNDS: usize = 30;

/// A prior point's most probable label.
#[derive(Clone, Copy)]
struct Most {
    label: u16,
    prior: f32,
    /// The mean of its class at the point's node as the image's type stores it (NaN without one).
    mean: f32,
}

/// A box of the image's voxels.
#[derive(Clone, Copy, Debug)]
struct Region {
    lo: [usize; 3],
    n: [usize; 3],
}

impl Region {
    fn len(&self) -> usize {
        self.n[0] * self.n[1] * self.n[2]
    }

    /// A voxel's place in the box.
    fn at(&self, o: usize) -> [usize; 3] {
        let [w, h, _] = self.n;
        [o % w, o / w % h, o / (w * h)]
    }

    /// The same voxel's place in the image.
    fn whole(&self, o: usize, dims: [usize; 3]) -> usize {
        let q = self.at(o);
        let [x, y, z] = [0, 1, 2].map(|a| q[a] + self.lo[a]);
        (z * dims[1] + y) * dims[0] + x
    }

    /// The least and the largest place that `keep` holds for, `by` wider on each side.
    fn around(dims: [usize; 3], by: usize, keep: impl Fn(usize) -> bool + Sync) -> Option<Region> {
        let [w, h, d] = dims;
        let both = |a: Option<[[usize; 3]; 2]>, b: Option<[[usize; 3]; 2]>| match (a, b) {
            (Some(a), Some(b)) => Some([
                [0, 1, 2].map(|k| a[0][k].min(b[0][k])),
                [0, 1, 2].map(|k| a[1][k].max(b[1][k])),
            ]),
            (a, b) => a.or(b),
        };
        let found = (0..d)
            .into_par_iter()
            .map(|z| {
                let mut out: Option<[[usize; 3]; 2]> = None;
                for y in 0..h {
                    let row = (z * h + y) * w;
                    let Some(first) = (0..w).find(|&x| keep(row + x)) else {
                        continue;
                    };
                    let last = (0..w).rev().find(|&x| keep(row + x)).unwrap_or(first);
                    out = both(out, Some([[first, y, z], [last, y, z]]));
                }
                out
            })
            .reduce(|| None, both)?;
        let lo = found[0].map(|v| v.saturating_sub(by));
        let hi = [0, 1, 2].map(|a| (found[1][a] + by).min(dims[a] - 1));
        Some(Region {
            lo,
            n: [0, 1, 2].map(|a| hi[a] - lo[a] + 1),
        })
    }
}

/// The structures of one pass over the labels.
pub struct Moved<'a> {
    image: &'a Image,
    stores: Stores,
    bins: Bins,
    /// The image's largest value.
    largest: f32,
    most: Vec<Most>,
    /// The voxels around every structure, and each one's prior point.
    region: Region,
    point: Vec<u32>,
    /// The structure in hand, and its voxels' labels: a voxel that no rule reaches keeps what an earlier
    /// structure left there.
    values: Vec<f32>,
    labels: Vec<u16>,
    /// The image's voxels to themselves, with the last bits of its geometry's product.
    start: Matrix,
    /// The expanded ventricles' own start (`-bigventricles`).
    pub ventricles: Option<Shapes<'a>>,
}

impl<'a> Moved<'a> {
    pub fn new(
        atlas: &Atlas,
        image: &'a Image,
        point: &[u32],
        stores: Stores,
        start: Option<Matrix>,
    ) -> Moved<'a> {
        let [_, py, pz] = atlas.prior_dims;
        let most: Vec<Most> = (0..atlas.priors())
            .into_par_iter()
            .with_min_len(4096)
            .map(|p| {
                let listed = atlas.prior_start[p] as usize..atlas.prior_start[p + 1] as usize;
                let mut best = Most {
                    label: NO_LABEL,
                    prior: f32::NEG_INFINITY,
                    mean: f32::NAN,
                };
                for e in listed {
                    if atlas.prior_value[e] >= best.prior {
                        best.prior = atlas.prior_value[e];
                        best.label = atlas.prior_label[e];
                    }
                }
                let n = atlas.node_index(
                    atlas.node_of_prior(p / (py * pz), 0),
                    atlas.node_of_prior(p / pz % py, 1),
                    atlas.node_of_prior(p % pz, 2),
                );
                // (of several classes of the unknown label, after `-lh` and the like, the last)
                let classes = atlas.class_start[n] as usize..atlas.class_start[n + 1] as usize;
                if let Some(c) = classes.rev().find(|&c| atlas.class_label[c] == best.label) {
                    best.mean = stores.stored(atlas.class_mean[c * atlas.ninputs]) as f32;
                }
                best
            })
            .collect();
        let aligned = |o: usize| {
            point[o] != NONE && ALIGN.contains(&i32::from(most[point[o] as usize].label))
        };
        let region = Region::around(image.dims, MARGIN, aligned).unwrap_or(Region {
            lo: [0; 3],
            n: [0; 3],
        });
        let of_region = (0..region.len())
            .into_par_iter()
            .with_min_len(4096)
            .map(|o| point[region.whole(o, image.dims)])
            .collect();
        let largest = image
            .data
            .par_chunks(4096)
            .map(|c| c.iter().fold(f32::NEG_INFINITY, |a, &v| a.max(v)))
            .reduce(|| f32::NEG_INFINITY, f32::max);
        Moved {
            image,
            stores,
            bins: Bins::new(&image.data, stores),
            largest,
            most,
            region,
            point: of_region,
            values: vec![0.0; region.len()],
            labels: vec![0; region.len()],
            start: start.unwrap_or_else(|| matrix(&single::IDENTITY)),
            ventricles: None,
        }
    }

    /// The structure of `label` in `values` (and its voxels' labels), with what lies within `context`
    /// voxels of it.
    fn build(
        &self,
        label: u16,
        context: usize,
        values: &mut [f32],
        mut labels: Option<&mut [u16]>,
    ) {
        let own = |o: usize| (self.point[o] != NONE).then(|| self.most[self.point[o] as usize]);
        values
            .par_iter_mut()
            .enumerate()
            .with_min_len(4096)
            .for_each(|(o, v)| match own(o) {
                None => *v = 0.0,
                Some(m) if m.label == NO_LABEL => {}
                Some(m) if m.label != label => *v = 0.0,
                Some(m) if m.mean.is_nan() => {}
                Some(m) => *v = m.mean,
            });
        if let Some(labels) = &mut labels {
            labels
                .par_iter_mut()
                .enumerate()
                .with_min_len(4096)
                .for_each(|(o, l)| {
                    if let Some(m) = own(o)
                        && m.label != NO_LABEL
                        && (m.label != label || !m.mean.is_nan())
                    {
                        *l = if m.label == label { label } else { 0 };
                    }
                });
        }
        if context == 0 {
            return;
        }
        let near = near(values, self.region.n, context);
        let rim: Vec<(usize, Most)> = near
            .par_iter()
            .enumerate()
            .with_min_len(4096)
            .filter_map(|(o, &near)| {
                let m = own(o).filter(|_| near && values[o] == 0.0)?;
                (m.label != NO_LABEL && m.prior >= 0.25 && !m.mean.is_nan()).then_some((o, m))
            })
            .collect();
        for (o, m) in rim {
            values[o] = m.mean;
            if let Some(labels) = &mut labels {
                labels[o] = m.label;
            }
        }
    }

    /// The value `v` as the image's type holds it.
    fn stored(&self, v: f64) -> f32 {
        self.stores.stored(v as f32) as f32
    }

    /// `q` sampled in the image (trilinear), 0 outside it, as a volume of its type holds it.
    fn sampled(&self, q: [f32; 3]) -> f32 {
        let dims = self.image.dims;
        if (0..3).any(|a| !(q[a] >= 0.0 && q[a] < dims[a] as f32 - 1.0)) {
            return 0.0;
        }
        let data = &self.image.data;
        let at = |x: usize, y: usize, z: usize| data[(z * dims[1] + y) * dims[0] + x];
        self.stored(trilinear(q.map(f64::from), dims, at))
    }

    /// The affine that moves `values` onto the image (the search of §4.9a), from `self.start`.
    fn search(&self, p: &mut Process, values: &[f32], from: &Matrix) -> Result<Matrix, Stop> {
        let [w, h, d] = self.region.n;
        let get = |x: i64, y: i64, z: i64| -> f32 {
            // (past the volume's faces FreeSurfer reads other memory: 0)
            if x < 0 || y < 0 || z < 0 || x >= w as i64 || y >= h as i64 || z >= d as i64 {
                return 0.0;
            }
            values[(z as usize * h + y as usize) * w + x as usize]
        };
        let voxels: Vec<([f32; 3], [f64; 13])> = (0..d)
            .into_par_iter()
            .flat_map_iter(|z| {
                (0..w * h).filter_map(move |o| {
                    let v = values[z * w * h + o];
                    if !(v >= 1.0 && v <= self.largest + 1.0) {
                        return None;
                    }
                    let (x, y, z) = ((o % w) as i64, (o / w) as i64, z as i64);
                    // (in single precision: an image of real numbers shows it)
                    let slope = [
                        (get(x + 1, y, z) - get(x - 1, y, z)) / 2.0,
                        (get(x, y + 1, z) - get(x, y - 1, z)) / 2.0,
                        (get(x, y, z + 1) - get(x, y, z - 1)) / 2.0,
                    ];
                    let at = [
                        x as usize + self.region.lo[0],
                        y as usize + self.region.lo[1],
                        z as usize + self.region.lo[2],
                    ];
                    let q = at.map(|v| v as f64);
                    let mut k = [0.0; 13];
                    for a in 0..3 {
                        for b in 0..3 {
                            k[3 * a + b] = q[b] * f64::from(slope[a]);
                        }
                        k[9 + a] = f64::from(slope[a]);
                    }
                    k[12] = -f64::from(v);
                    Some((at.map(|v| v as f32), k))
                })
            })
            .collect();
        let count = voxels.len() as f32;
        // (sums in single precision, in the voxels' order)
        let mut sums = [[0.0f32; 13]; 13];
        for (_, k) in &voxels {
            for (row, &a) in sums.iter_mut().zip(k) {
                for (s, &b) in row.iter_mut().zip(k) {
                    *s = (f64::from(*s) + a * b) as f32;
                }
            }
        }
        let mut whole = Matrix::zeros(13, 13, MATRIX_REAL);
        for (r, row) in sums.iter().enumerate() {
            for (c, s) in row.iter().enumerate() {
                whole.set(r as i32 + 1, c as i32 + 1, s / count);
            }
        }
        let inverse = made(p.matrix_inverse(Some(&whole), None)?);
        let mut m = from.clone();
        for _ in 0..ROUNDS {
            let l = rows(&m);
            let seen: Vec<f32> = voxels
                .par_iter()
                .with_min_len(1024)
                .map(|(at, _)| self.sampled(single::place(&l, *at)))
                .collect();
            let mut right = [0.0f32; 13];
            for ((at, k), &j) in voxels.iter().zip(&seen) {
                let q = at.map(f64::from);
                let (s, j) = (-k[12], f64::from(j));
                let r = (((s - j) - s) + q[0] * k[9]) + q[1] * k[10] + q[2] * k[11];
                for (sum, &k) in right.iter_mut().zip(k) {
                    *sum = (f64::from(*sum) + k * r) as f32;
                }
            }
            let mut u = [0.0f32; 13];
            if let Some(inverse) = &inverse {
                let mut b = Matrix::zeros(13, 1, MATRIX_REAL);
                for (k, s) in right.iter().enumerate() {
                    b.set(k as i32 + 1, 1, s / count);
                }
                if let Some(x) = made(p.matrix_multiply(Some(inverse), Some(&b), None)?) {
                    for (k, u) in u.iter_mut().enumerate() {
                        *u = x.at(k as i32 + 1, 1);
                    }
                }
            } else {
                for k in [0, 4, 8, 12] {
                    u[k] = 1.0;
                }
            }
            let step: Rows = [
                [u[0], u[1], u[2], u[9]],
                [u[3], u[4], u[5], u[10]],
                [u[6], u[7], u[8], u[11]],
                [0.0, 0.0, 0.0, 1.0],
            ];
            if let Some(next) = made(p.matrix_multiply(Some(&m), Some(&matrix(&step)), None)?) {
                m = next;
            }
            let q = single::place(&step, [128.0; 3]);
            let far: f64 = q.iter().map(|&v| (f64::from(v) - 128.0).powi(2)).sum();
            if far < 0.01 {
                let text = format!(
                    "final contrast scaling = {}\n",
                    number("%2.2f", f64::from(u[12]))
                );
                p.put_out(text.as_bytes());
                break;
            }
        }
        Ok(m)
    }

    /// The voxels of the image that `values` covers once moved by `m`: their histogram.
    fn covered(
        &self,
        p: &mut Process,
        values: &[f32],
        m: &Matrix,
    ) -> Result<(Vec<f32>, usize), Stop> {
        let mut out = (vec![0.0; 256], 0);
        let Some(inverse) = made(p.matrix_inverse(Some(m), None)?) else {
            return Ok(out);
        };
        let (inverse, dims) = (rows(&inverse), self.image.dims);
        let Region { lo, n } = self.region;
        // where the structure can come to lie: its box's corners moved
        let Some(own) = Region::around(n, 1, |o| values[o] != 0.0) else {
            return Ok(out);
        };
        let forth = rows(m);
        let (mut from, mut to) = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
        for k in 0..8usize {
            let corner = [0, 1, 2].map(|a| {
                let far = if k >> a & 1 == 1 { own.n[a] - 1 } else { 0 };
                (lo[a] + own.lo[a] + far) as f32
            });
            let q = single::place(&forth, corner);
            for a in 0..3 {
                from[a] = from[a].min(q[a]);
                to[a] = to[a].max(q[a]);
            }
        }
        let whole = !(0..3).all(|a| from[a].is_finite() && to[a].is_finite());
        let first = [0, 1, 2].map(|a| {
            if whole {
                0
            } else {
                (from[a] - 2.0).max(0.0) as usize
            }
        });
        let last = [0, 1, 2].map(|a| {
            let end = if whole { f32::MAX } else { to[a] + 3.0 };
            (end.max(0.0) as usize).min(dims[a])
        });
        let at = |x: usize, y: usize, z: usize| {
            let q = [x, y, z];
            if (0..3).any(|a| q[a] < lo[a] || q[a] >= lo[a] + n[a]) {
                return 0.0;
            }
            values[((z - lo[2]) * n[1] + y - lo[1]) * n[0] + x - lo[0]]
        };
        let data = &self.image.data;
        let counts = (first[2]..last[2].max(first[2]))
            .into_par_iter()
            .map(|z| {
                let mut counts = [0u32; 256];
                for y in first[1]..last[1] {
                    for x in first[0]..last[0] {
                        let o = (z * dims[1] + y) * dims[0] + x;
                        if data[o] == 0.0 {
                            continue;
                        }
                        let q = single::place(&inverse, [x, y, z].map(|v| v as f32));
                        if !inside(q, dims) {
                            continue;
                        }
                        let v = self.stored(trilinear(q.map(f64::from), dims, at));
                        if v >= 1.0 && !is_border(data, dims, o) {
                            counts[self.bins.of(data[o])] += 1;
                        }
                    }
                }
                counts
            })
            .reduce(
                || [0u32; 256],
                |mut a, b| {
                    for (a, b) in a.iter_mut().zip(b) {
                        *a += b;
                    }
                    a
                },
            );
        for (c, n) in out.0.iter_mut().zip(counts) {
            *c = n as f32;
            out.1 += n as usize;
        }
        Ok(out)
    }

    /// Everything of §4.9a for one label.
    fn structure(
        &mut self,
        p: &mut Process,
        label: u16,
        sc: &Scales,
    ) -> Result<(Vec<f32>, usize), Stop> {
        let context = match label {
            17 | 53 | 18 | 54 | 11 | 50 | 12 | 51 | 13 | 52 => 3,
            3 | 42 => 0,
            2 | 41 => 5,
            _ => 2,
        };
        let n = self.region.n;
        let mut values = std::mem::take(&mut self.values);
        let mut labels = std::mem::take(&mut self.labels);
        self.build(label, context, &mut values, Some(&mut labels));
        // the structures that have their scale already have the image's intensities
        values
            .par_iter_mut()
            .zip(&labels)
            .with_min_len(4096)
            .for_each(|(v, &l)| {
                let l = usize::from(l);
                if sc.computed.get(l) == Some(&true) {
                    *v = self.stored(f64::from(*v) * sc.scale[l]);
                }
            });
        let hippocampus = matches!(label, 17 | 53);
        let white = matches!(label, 2 | 41);
        let mut taken = Vec::new();
        if hippocampus {
            for (o, (v, l)) in values.iter_mut().zip(&labels).enumerate() {
                if matches!(l, 4 | 43 | 5 | 44) {
                    *v = 0.0;
                    taken.push(o);
                }
            }
        }
        if white {
            // the white matter made thinner under its rim
            let mut inner = vec![0.0; values.len()];
            self.build(label, 2, &mut inner, None);
            let bytes = self.stores == Stores::Bytes;
            let rim: Vec<f32> = (values.iter().zip(&inner))
                .map(|(a, b)| {
                    let q = a - b;
                    if bytes && q < 0.0 { q + 256.0 } else { q }
                })
                .collect();
            for _ in 0..6 {
                inner = eroded(&inner, n);
            }
            for ((v, t), q) in values.iter_mut().zip(&inner).zip(&rim) {
                *v = self.stored(f64::from(t + q));
            }
        }
        let name = label_name(i32::from(label));
        p.put_out(format!("aligning {name}\n").as_bytes());
        let start = self.start.clone();
        let mut m = match label {
            3 | 42 => start.clone(),
            4 | 43 if let Some(shapes) = &self.ventricles => {
                let mut whole = vec![0.0; self.image.data.len()];
                for (o, &v) in values.iter().enumerate() {
                    whole[self.region.whole(o, self.image.dims)] = v;
                }
                let own = shapes.start(p, label, &whole, self.image, &rows(&start))?;
                self.search(p, &values, &matrix(&own))?
            }
            _ => self.search(p, &values, &start)?,
        };
        let mut size = p.matrix_determinant(&m);
        if matches!(label, 4 | 43) && size > 4.0 && size < 8.0 {
            size = 1.0;
        }
        let size = f64::from(size);
        p.put_out(format!("det = {}, M=\n", number("%2.3f", size)).as_bytes());
        p.matrix_print(Some(false), Some(&m), 5);
        if !(0.25..=4.0).contains(&size) && !size.is_nan() {
            let text = format!(
                "invalid transform detected (det={}) \n",
                number("%2.4f", size)
            );
            p.put_out(text.as_bytes());
            m = start;
        }
        if white {
            self.build(label, 0, &mut values, None);
        }
        for o in taken {
            values[o] = 128.0;
        }
        for _ in 0..if white { 2 } else { context + 1 } {
            values = eroded(&values, n);
        }
        let out = self.covered(p, &values, &m);
        (self.values, self.labels) = (values, labels);
        out
    }
}

impl Find for Moved<'_> {
    fn bin(&self) -> f64 {
        self.bins.size
    }

    fn least_share(&self) -> f64 {
        0.03
    }

    fn least_overlap(&self) -> Option<f64> {
        Some(0.001)
    }

    fn counts(&mut self, p: &mut Process, k: usize, sc: &Scales) -> Result<(Vec<f32>, usize), i32> {
        self.structure(p, ALIGN[k] as u16, sc).map_err(Stop::status)
    }
}

pub(crate) fn made(r: Returned<Matrix>) -> Option<Matrix> {
    match r {
        Returned::New(m) => Some(m),
        _ => None,
    }
}

pub(crate) fn rows(m: &Matrix) -> Rows {
    [1, 2, 3, 4].map(|r| [1, 2, 3, 4].map(|c| m.at(r, c)))
}

pub(crate) fn matrix(m: &Rows) -> Matrix {
    let mut out = Matrix::zeros(4, 4, MATRIX_REAL);
    for (r, row) in m.iter().enumerate() {
        for (c, &v) in row.iter().enumerate() {
            out.set(r as i32 + 1, c as i32 + 1, v);
        }
    }
    out
}

/// Whether a point counts as in the volume: between its first and last voxels, or nearest to one of them.
fn inside(q: [f32; 3], dims: [usize; 3]) -> bool {
    let between = |v: f32, n: usize| v >= 0.0 && v <= (n - 1) as f32;
    (0..3).all(|a| between(q[a], dims[a]))
        || (0..3).all(|a| between(q[a].round_ties_even(), dims[a]))
}

/// A volume sampled between its voxels, held inside it.
#[inline]
fn trilinear(q: [f64; 3], dims: [usize; 3], at: impl Fn(usize, usize, usize) -> f32) -> f64 {
    let (mut lo, mut hi, mut near) = ([0usize; 3], [0usize; 3], [[0.0f64; 2]; 3]);
    for a in 0..3 {
        let c = q[a].clamp(0.0, (dims[a] - 1) as f64);
        lo[a] = c as usize;
        hi[a] = (lo[a] + 1).min(dims[a] - 1);
        let part = c - lo[a] as f64;
        near[a] = [1.0 - part, part];
    }
    let mut sum = 0.0;
    for (x, wx) in [lo[0], hi[0]].into_iter().zip(near[0]) {
        for (y, wy) in [lo[1], hi[1]].into_iter().zip(near[1]) {
            for (z, wz) in [lo[2], hi[2]].into_iter().zip(near[2]) {
                sum += wx * wy * wz * f64::from(at(x, y, z));
            }
        }
    }
    sum
}

/// The voxels with a value above 0 within `by` voxels on every axis.
fn near(values: &[f32], [w, h, d]: [usize; 3], by: usize) -> Vec<bool> {
    let mut is: Vec<bool> = values.par_iter().map(|&v| v > 0.0).collect();
    // along each axis in turn
    let along = |line: &mut [bool], copy: &mut Vec<bool>| {
        copy.clear();
        copy.extend_from_slice(line);
        for (i, out) in line.iter_mut().enumerate() {
            let last = (i + by + 1).min(copy.len());
            *out = copy[i.saturating_sub(by)..last].contains(&true);
        }
    };
    is.par_chunks_mut((w * h).max(1)).for_each(|slice| {
        let mut copy = Vec::new();
        for row in slice.chunks_exact_mut(w) {
            along(row, &mut copy);
        }
        let mut line = vec![false; h];
        for x in 0..w {
            for y in 0..h {
                line[y] = slice[y * w + x];
            }
            along(&mut line, &mut copy);
            for y in 0..h {
                slice[y * w + x] = line[y];
            }
        }
    });
    (0..w * h * d)
        .into_par_iter()
        .with_min_len(4096)
        .map(|o| {
            let (z, i) = (o / (w * h), o % (w * h));
            (z.saturating_sub(by)..(z + by + 1).min(d)).any(|z| is[z * w * h + i])
        })
        .collect()
}

/// The least of the 27 values around each voxel, held inside the volume.
fn eroded(values: &[f32], [w, h, d]: [usize; 3]) -> Vec<f32> {
    let wh = w * h;
    let least = |a: f32, b: f32| if b < a { b } else { a };
    let mut flat = vec![0.0f32; values.len()];
    flat.par_chunks_mut(wh.max(1))
        .zip(values.par_chunks(wh.max(1)))
        .for_each_init(
            || vec![0.0f32; wh],
            |runs, (flat, s)| {
                for (r, s) in runs.chunks_exact_mut(w).zip(s.chunks_exact(w)) {
                    for x in 0..w {
                        r[x] = least(least(s[x], s[x.saturating_sub(1)]), s[(x + 1).min(w - 1)]);
                    }
                }
                for y in 0..h {
                    let row = |y: usize| &runs[w * y..][..w];
                    let (up, own, down) =
                        (row(y.saturating_sub(1)), row(y), row((y + 1).min(h - 1)));
                    for (x, f) in flat[w * y..][..w].iter_mut().enumerate() {
                        *f = least(least(own[x], up[x]), down[x]);
                    }
                }
            },
        );
    let mut out = vec![0.0f32; values.len()];
    out.par_chunks_mut(wh.max(1))
        .enumerate()
        .for_each(|(z, out)| {
            let slice = |z: usize| &flat[wh * z..][..wh];
            let (before, own, after) = (
                slice(z.saturating_sub(1)),
                slice(z),
                slice((z + 1).min(d - 1)),
            );
            for (o, out) in out.iter_mut().enumerate() {
                *out = least(least(own[o], before[o]), after[o]);
            }
        });
    out
}
