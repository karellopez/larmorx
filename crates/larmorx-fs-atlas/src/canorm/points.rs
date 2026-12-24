// SPDX-License-Identifier: Apache-2.0
//! The control points of a structure (`specs/mri_ca_normalize.md` §8), and which of them its
//! intensities make unlikely (§9).
//!
//! A sample of the atlas becomes a control point where the head is even around it. Whether a voxel is
//! even is asked for the 27 voxels around every sample, up to twelve times with a wider limit each
//! time; the smallest and the largest value around each voxel are therefore made once a pass for the
//! structure's whole box, a line of voxels at a time, and the class's deviation at each voxel once for
//! all passes. A voxel is even when the two are not further apart than the limit: no value can be
//! further from the voxel's own than they are from each other.

use larmorx_core::defects::{FS_1461, FS_1462, FS_1463, FS_1469, FS_1472};
use larmorx_core::math::Libm;
use larmorx_fs_core::Process;
use larmorx_fs_core::maths::histo::Histogram;
use larmorx_fs_core::maths::{Output, Returned};
use rayon::prelude::*;

use super::cli::WHITE;
use super::space::Space;
use crate::em::cli::f;
use crate::em::criteria::Gaussians;
use crate::em::program::{End, line};
use crate::em::samples::Samples;
use crate::gca::Atlas;
use crate::names::label_name;

/// The structures whose tissue is even and bright enough for control points, in their order.
pub const STRUCTURES: [u16; 5] = [2, 41, 7, 46, 16];
/// The fewest samples a region needs.
const ENOUGH: usize = 8;
/// A deviation this many times the class's own is the widest that is tried.
const WIDEST: f32 = 3.0;
/// The log probability of a sample outside the head.
const OUTSIDE: f64 = -1_000_000.0;

/// Control points: each one's label (0: not used), its voxel, its prior point and its means, `inputs`
/// a point.
#[derive(Clone, Debug, Default)]
pub struct Points {
    pub label: Vec<i32>,
    pub voxel: Vec<[i32; 3]>,
    pub point: Vec<[i32; 3]>,
    pub mean: Vec<f32>,
}

impl Points {
    pub fn len(&self) -> usize {
        self.label.len()
    }

    pub fn is_empty(&self) -> bool {
        self.label.is_empty()
    }

    pub fn append(&mut self, mut other: Points) {
        self.label.append(&mut other.label);
        self.voxel.append(&mut other.voxel);
        self.point.append(&mut other.point);
        self.mean.append(&mut other.mean);
    }

    /// Each point whose label has a class where the point lies takes that class's means.
    pub fn take_class_means(&mut self, atlas: &Atlas, space: &Space) {
        let n = atlas.ninputs;
        for (i, mean) in self.mean.chunks_mut(n).enumerate() {
            let node = space.node(self.point[i].map(|v| v as usize));
            if let Some(c) = u16::try_from(self.label[i])
                .ok()
                .and_then(|l| atlas.class_of(node, l))
            {
                mean.copy_from_slice(&atlas.class_mean[c * n..(c + 1) * n]);
            }
        }
    }
}

/// The head as a pass finds it.
pub struct Head {
    pub dims: [usize; 3],
    pub frames: Vec<Vec<f32>>,
    /// The smallest and the largest value of each frame.
    pub ranges: Vec<(f32, f32)>,
}

impl Head {
    pub fn new(dims: [usize; 3], frames: Vec<Vec<f32>>) -> Head {
        let mut head = Head {
            dims,
            ranges: vec![(0.0, 0.0); frames.len()],
            frames,
        };
        for r in 0..head.frames.len() {
            head.measure(r);
        }
        head
    }

    /// A frame's range, asked again.
    pub fn measure(&mut self, r: usize) {
        self.ranges[r] = self.frames[r]
            .par_chunks(1 << 16)
            .map(|c| {
                c.iter()
                    .fold((f32::INFINITY, f32::NEG_INFINITY), |(a, b), &v| {
                        (if v < a { v } else { a }, if v > b { v } else { b })
                    })
            })
            .reduce(
                || (f32::INFINITY, f32::NEG_INFINITY),
                |a, b| (a.0.min(b.0), a.1.max(b.1)),
            );
    }

    /// The range over every frame.
    fn range(&self) -> (f32, f32) {
        self.ranges
            .iter()
            .fold((f32::INFINITY, f32::NEG_INFINITY), |a, b| {
                (a.0.min(b.0), a.1.max(b.1))
            })
    }

    /// A voxel's place in a frame, where the head has it.
    #[inline(always)]
    pub fn offset(&self, v: [i32; 3]) -> Option<usize> {
        let [w, h, d] = self.dims;
        ((0..w as i32).contains(&v[0])
            && (0..h as i32).contains(&v[1])
            && (0..d as i32).contains(&v[2]))
        .then(|| (v[2] as usize * h + v[1] as usize) * w + v[0] as usize)
    }

    #[inline(always)]
    fn value(&self, r: usize, v: [i32; 3]) -> f32 {
        self.offset(v).map_or(0.0, |o| self.frames[r][o])
    }
}

/// A box of voxels, its end not included.
#[derive(Clone, Copy, Debug)]
struct Region {
    from: [usize; 3],
    size: [usize; 3],
}

impl Region {
    /// The voxels within `by` of those from `lo` to `hi`, inside the volume.
    fn around(lo: [i32; 3], hi: [i32; 3], by: i32, dims: [usize; 3]) -> Region {
        let from = [0, 1, 2].map(|a| (lo[a] - by).clamp(0, dims[a] as i32) as usize);
        let to = [0, 1, 2].map(|a| (hi[a] + by + 1).clamp(0, dims[a] as i32) as usize);
        Region {
            from,
            size: [0, 1, 2].map(|a| to[a].saturating_sub(from[a])),
        }
    }

    fn len(&self) -> usize {
        self.size.iter().product()
    }

    #[inline(always)]
    fn index(&self, v: [i32; 3]) -> Option<usize> {
        let u = [0, 1, 2].map(|a| (v[a] as usize).wrapping_sub(self.from[a]));
        (u[0] < self.size[0] && u[1] < self.size[1] && u[2] < self.size[2])
            .then(|| (u[2] * self.size[1] + u[1]) * self.size[0] + u[0])
    }
}

/// The smallest and the largest value of the 27 voxels around each one of a box, the volume's edge
/// standing for what lies past it.
fn around(head: &Head, r: usize, at: Region) -> (Vec<f32>, Vec<f32>) {
    let [w, h, d] = head.dims;
    let v = &head.frames[r];
    let [nx, ny, nz] = at.size;
    let mut out = (vec![0f32; at.len()], vec![0f32; at.len()]);
    if at.len() == 0 {
        return out;
    }
    let line = |out: &mut [f32], y: usize, z: usize, pick: fn(f32, f32) -> f32| {
        let row = &v[(z * h + y) * w..][..w];
        for (x, o) in out.iter_mut().enumerate() {
            let x = x + at.from[0];
            *o = pick(
                pick(row[x.saturating_sub(1)], row[x]),
                row[(x + 1).min(w - 1)],
            );
        }
    };
    let least = |a: f32, b: f32| if b < a { b } else { a };
    let most = |a: f32, b: f32| if b > a { b } else { a };
    out.0
        .par_chunks_mut(nx * ny)
        .zip(out.1.par_chunks_mut(nx * ny))
        .enumerate()
        .for_each(|(k, (lo, hi))| {
            let z = k + at.from[2];
            debug_assert!(k < nz);
            let mut one = vec![0f32; nx];
            for y in 0..ny {
                let (lo, hi) = (&mut lo[y * nx..][..nx], &mut hi[y * nx..][..nx]);
                lo.fill(f32::INFINITY);
                hi.fill(f32::NEG_INFINITY);
                let y = y + at.from[1];
                for z in [z.saturating_sub(1), z, (z + 1).min(d - 1)] {
                    for y in [y.saturating_sub(1), y, (y + 1).min(h - 1)] {
                        line(&mut one, y, z, least);
                        lo.iter_mut()
                            .zip(&one)
                            .for_each(|(o, &v)| *o = least(*o, v));
                        line(&mut one, y, z, most);
                        hi.iter_mut().zip(&one).for_each(|(o, &v)| *o = most(*o, v));
                    }
                }
            }
        });
    out
}

/// What a sample is worth as a control point before the head's values are asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Likely {
    /// Its label is not often enough there.
    No,
    /// It is, but not at every point beside it.
    Alone,
    Yes,
}

/// A structure's samples and what does not change from pass to pass.
pub struct Structure {
    pub label: u16,
    /// Its samples among every sample.
    samples: Vec<u32>,
    likely: Vec<Likely>,
    lo: [i32; 3],
    hi: [i32; 3],
    at: Region,
    /// Each input's class deviation at each voxel of `at` (NaN: no class).
    deviation: Vec<Vec<f32>>,
}

impl Shown {
    /// (A voxel in the slice after the last, where FreeSurfer's move puts one, lies in the second frame.)
    fn mark(&mut self, head: &Head, v: [i32; 3], code: f32) {
        let [x, y, z] = v;
        if let Some(o) = head.offset(v) {
            self.taken[o] = code;
        } else if let Some(o) = head.offset([x, y, z - head.dims[2] as i32]) {
            self.prior[o] = code;
        }
    }
}

impl Structure {
    pub fn is_empty(&self) -> bool {
        self.samples.is_empty()
    }
}

/// What `-fsamples` writes of a structure's search in a pass: which samples were taken, and the structure's prior at every voxel.
#[derive(Clone)]
pub struct Shown {
    pub taken: Vec<f32>,
    pub prior: Vec<f32>,
}

/// What a run knows when it looks for control points.
pub struct Finder<'a> {
    pub atlas: &'a Atlas,
    pub space: &'a Space,
    pub samples: &'a Samples,
    /// Each sample's voxel.
    pub voxel: &'a [[i32; 3]],
    /// The least prior of a sample.
    pub prior: f32,
    pub gauss: Option<Gaussians>,
    pub libm: Libm,
}

/// The variances' places in a class's covariances.
fn diagonal(n: usize) -> impl Iterator<Item = usize> {
    (0..n).scan(0, move |at, r| {
        let k = *at;
        *at += n - r;
        Some(k)
    })
}

impl Finder<'_> {
    /// A structure's samples.
    pub fn structure(&self, label: u16) -> Structure {
        let s = self.samples;
        let samples: Vec<u32> = (0..s.len() as u32)
            .filter(|&i| s.label[i as usize] == label)
            .collect();
        let (mut lo, mut hi) = ([1_000_000; 3], [-1; 3]);
        for &i in &samples {
            let v = self.voxel[i as usize];
            for a in 0..3 {
                (lo[a], hi[a]) = (lo[a].min(v[a]), hi[a].max(v[a]));
            }
        }
        let grid = self.atlas.prior_dims;
        // (the points within two voxels of the atlas: one on each side for recon-all's)
        let around = (4.0 / (2.0 * f64::from(self.atlas.prior_spacing))) as usize;
        let likely = samples
            .par_iter()
            .map(|&i| {
                let i = i as usize;
                if s.prior[i] < self.prior {
                    return Likely::No;
                }
                let p = [0, 1, 2].map(|a| usize::from(s.point[a][i]));
                let beside = [0, 1, 2]
                    .map(|a| p[a].saturating_sub(around)..(p[a] + around + 1).min(grid[a]));
                let mut least = f32::INFINITY;
                for x in beside[0].clone() {
                    for y in beside[1].clone() {
                        for z in beside[2].clone() {
                            let o = self.atlas.prior_index(x, y, z);
                            least = least.min(self.atlas.prior_weight(o, label));
                        }
                    }
                }
                if f64::from(least) >= 0.5 {
                    Likely::Yes
                } else {
                    Likely::Alone
                }
            })
            .collect();
        // (a sample moves by a voxel at a time: three more on every side are seldom left)
        let at = Region::around(lo, hi, 3, self.space.dims);
        let n = self.atlas.ninputs;
        let of_node: Vec<Vec<f32>> = diagonal(n)
            .map(|k| {
                (0..self.atlas.nodes())
                    .into_par_iter()
                    .with_min_len(4096)
                    .map(|node| match self.atlas.class_of(node, label) {
                        Some(c) => self.atlas.class_cov[c * self.atlas.ncov() + k],
                        None => f32::NAN,
                    })
                    .collect()
            })
            .collect();
        let mut deviation = vec![vec![0f32; at.len()]; n];
        if at.len() > 0 {
            let [nx, ny, _] = at.size;
            let mut parts: Vec<Vec<&mut [f32]>> = (0..at.size[2]).map(|_| Vec::new()).collect();
            for one in &mut deviation {
                for (k, slice) in one.chunks_mut(nx * ny).enumerate() {
                    parts[k].push(slice);
                }
            }
            parts.par_iter_mut().enumerate().for_each(|(k, slices)| {
                for y in 0..ny {
                    for x in 0..nx {
                        let v = [x + at.from[0], y + at.from[1], k + at.from[2]];
                        let node = self.space.node(self.space.near(v).point);
                        for (slice, of) in slices.iter_mut().zip(&of_node) {
                            slice[y * nx + x] = of[node];
                        }
                    }
                }
            });
        }
        Structure {
            label,
            samples,
            likely,
            lo,
            hi,
            at,
            deviation,
        }
    }

    /// The class's variance of input `r` at a voxel, where there is one.
    #[inline(always)]
    fn variance(&self, of: &Structure, r: usize, v: [i32; 3]) -> Option<f32> {
        let own = match of.at.index(v) {
            Some(o) => of.deviation[r][o],
            None => {
                let node = self
                    .space
                    .node(self.space.near(v.map(|v| v as usize)).point);
                let n = self.atlas.ninputs;
                let k = diagonal(n).nth(r).unwrap_or(0);
                self.atlas.class_of(node, of.label).map_or(f32::NAN, |c| {
                    self.atlas.class_cov[c * self.atlas.ncov() + k]
                })
            }
        };
        (!own.is_nan()).then_some(own)
    }

    /// The control points of a structure (§8), with its lines.
    pub fn find(
        &self,
        p: &mut Process,
        of: &Structure,
        head: &Head,
        regions: i32,
        mut shown: Option<&mut Shown>,
    ) -> Result<Points, End> {
        let name = label_name(i32::from(of.label));
        line(p, format!("finding control points in {name}...."));
        let count = of.samples.len();
        line(p, format!("found {count} control points for structure..."));
        if count == 0 {
            return Ok(Points::default());
        }
        let mut voxel: Vec<[i32; 3]> = of.samples.iter().map(|&i| self.voxel[i as usize]).collect();
        if let Some(shown) = &mut shown {
            for o in voxel.iter().filter_map(|&v| head.offset(v)) {
                shown.taken[o] = 1.0;
            }
        }
        let (lo, hi) = (of.lo, of.hi);
        line(
            p,
            format!(
                "bounding box ({}, {}, {}) --> ({}, {}, {})",
                lo[0], lo[1], lo[2], hi[0], hi[1], hi[2]
            ),
        );
        let n = regions;
        let region = |v: [i32; 3]| {
            let r = [0, 1, 2].map(|a| n * (v[a] - lo[a]) / (hi[a] - lo[a] + 1));
            ((0..3).all(|a| r[a] >= 0 && r[a] < n)).then(|| ((r[0] * n + r[1]) * n + r[2]) as usize)
        };
        let mut members = vec![Vec::new(); (n * n * n) as usize];
        for (k, &v) in voxel.iter().enumerate() {
            if of.likely[k] != Likely::No
                && let Some(r) = region(v)
            {
                members[r].push(k as u32);
            }
        }
        let (least, largest) = head.range();
        let bins = crate::gca::c_int(f64::from(largest - least + 1.0));
        let even = Even {
            finder: self,
            of,
            head,
            near: (0..head.frames.len())
                .map(|r| around(head, r, of.at))
                .collect(),
            limits: if head.frames.len() == 1 {
                (0.75 * 0.8 * WHITE, 1.25 * 1.2 * WHITE)
            } else {
                (0.8 * WHITE, 1.2 * WHITE)
            },
            astray: p.mode().reproduce(),
        };
        let mut found = Points::default();
        let mut means = vec![0f32; self.atlas.ninputs];
        for r in 0..members.len() {
            let mut own: Vec<(u32, [i32; 3])> = Vec::new();
            let mut wider = 1f32;
            let mut moved = Vec::new();
            loop {
                let tried: Vec<Tried> = members[r]
                    .par_iter()
                    .with_min_len(64)
                    .map(|&k| even.at(of.likely[k as usize], voxel[k as usize], wider))
                    .collect();
                own.clear();
                let mut left = Vec::new();
                for (&k, t) in members[r].iter().zip(&tried) {
                    let v = voxel[k as usize];
                    let code = match *t {
                        Tried::Not(code) => code,
                        Tried::At(to, astray) => {
                            if astray {
                                p.note(
                                    &FS_1461,
                                    "a control point moved to the even voxel found beside it",
                                );
                            }
                            voxel[k as usize] = to;
                            own.push((k, to));
                            if to != v && region(to) != Some(r) {
                                left.push(k);
                            }
                            5.0
                        }
                    };
                    if let Some(shown) = &mut shown {
                        shown.mark(head, voxel[k as usize], code);
                    }
                }
                if !left.is_empty() {
                    members[r].retain(|k| !left.contains(k));
                    moved.append(&mut left);
                }
                wider = (f64::from(wider) * 1.1) as f32;
                if own.len() >= ENOUGH
                    || wider.partial_cmp(&WIDEST) != Some(std::cmp::Ordering::Less)
                {
                    break;
                }
            }
            for k in moved {
                if let Some(to) = region(voxel[k as usize]) {
                    let at = members[to].partition_point(|&m| m < k);
                    members[to].insert(at, k);
                }
            }
            if own.len() < ENOUGH {
                continue;
            }
            self.peaks(p, head, bins, &mut own, &mut means)?;
            self.rank(p, of, head, own, &means, &mut found, shown.as_deref_mut());
        }
        if self.atlas.ninputs > 1 && !found.is_empty() {
            p.note(
                &FS_1472,
                "the class means of an atlas of several inputs (FreeSurfer copies past them)",
            );
        }
        found.take_class_means(self.atlas, self.space);
        Ok(found)
    }

    /// Each input's most frequent intensity among a region's samples; a sample whose value is 0 leaves it.
    fn peaks(
        &self,
        p: &mut Process,
        head: &Head,
        bins: i32,
        own: &mut Vec<(u32, [i32; 3])>,
        means: &mut [f32],
    ) -> Result<(), End> {
        for (r, mean) in means.iter_mut().enumerate() {
            own.retain(|&(_, v)| head.value(r, v).abs() >= f32::EPSILON);
            let at: Vec<i32> = own
                .iter()
                .map(|&(_, v)| crate::gca::c_int(f64::from(head.value(r, v))))
                .collect();
            let most = at.iter().copied().max().unwrap_or(0);
            let mut wide = bins;
            if most >= bins {
                p.note(
                    &FS_1462,
                    "a control point's intensity past the histogram's end counted",
                );
                if !p.mode().reproduce() {
                    wide = most + 1;
                }
            }
            let mut h = p.histo_alloc(wide)?;
            for b in at.into_iter().filter(|b| (0..wide).contains(b)) {
                h.set_count(b, h.count(b) + 1.0);
            }
            let smooth = smoothed(p, &mut h)?;
            let peak = p.histo_find_highest_peak_in_region(&smooth, 1, wide);
            if peak < 0 {
                p.note(&FS_1463, "a region of control points without a peak");
                break;
            }
            *mean = peak as f32;
        }
        Ok(())
    }

    /// A region's samples by how likely they are around its peak, those that belong to it as control points.
    #[allow(clippy::too_many_arguments)]
    fn rank(
        &self,
        p: &mut Process,
        of: &Structure,
        head: &Head,
        own: Vec<(u32, [i32; 3])>,
        means: &[f32],
        found: &mut Points,
        shown: Option<&mut Shown>,
    ) {
        let s = self.samples;
        let (mut label, mut score, mut voxel) = (Vec::new(), Vec::new(), Vec::new());
        for &(k, v) in &own {
            let i = of.samples[k as usize] as usize;
            let point = [0, 1, 2].map(|a| i32::from(s.point[a][i]));
            let at = self.space.nearest(point);
            // (the squared distance from the region's peak, and the covariance's determinant)
            let from = |v: [i32; 3]| match &self.gauss {
                Some(g) => (g.distance_from(i, means, |r| head.value(r, v)), g.det[i]),
                None => {
                    let d = head.value(0, v) - means[0];
                    (d * d / s.variance[i], s.variance[i])
                }
            };
            let one = match at {
                Some(v) => {
                    let (far, det) = from(v);
                    let density = -self.libm.log(f64::from(det).sqrt()) - 0.5 * f64::from(far)
                        + self.libm.log(f64::from(s.prior[i]));
                    if density < -6.0 { -6.0 } else { density }
                }
                None => OUTSIDE,
            };
            // (an outlier keeps its rank)
            let far = self
                .space
                .strictly(point)
                .is_some_and(|v| f64::from(from(v).0).sqrt() >= 3.0);
            label.push(if far { 0 } else { i32::from(of.label) });
            score.push(one);
            voxel.push(at.unwrap_or(v));
        }
        let mut order: Vec<usize> = (0..own.len()).collect();
        order.sort_by(|&a, &b| {
            score[a]
                .partial_cmp(&score[b])
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        order.reverse();
        let mut give = |i: usize| {
            let k = of.samples[own[i].0 as usize] as usize;
            found.label.push(label[i]);
            found.voxel.push(voxel[i]);
            found
                .point
                .push([0, 1, 2].map(|a| i32::from(s.point[a][k])));
            found.mean.extend_from_slice(means);
        };
        let mut used = 0;
        for &i in order.iter().filter(|&&i| label[i] != 0) {
            give(i);
            used += 1;
        }
        if let Some(shown) = shown {
            for (rank, &i) in order.iter().enumerate().filter(|&(_, &i)| label[i] == 0) {
                if voxel[i] != voxel[rank] {
                    p.note(&FS_1469, "an outlier marked at its own voxel");
                }
                let at = if p.mode().reproduce() { rank } else { i };
                shown.mark(head, voxel[at], 1.0);
            }
        }
        if used == 0
            && let Some(&i) = order.first()
        {
            let v = voxel[i];
            line(
                p,
                format!("forcing use of sample {i} @ ({}, {}, {})", v[0], v[1], v[2]),
            );
            give(i);
        }
    }

    /// `-fsamples`' volumes before a structure's search.
    pub fn shown(&self, label: u16) -> Shown {
        let [w, h, d] = self.space.dims;
        let mut prior = vec![0f32; w * h * d];
        prior
            .par_chunks_mut((w * h).max(1))
            .enumerate()
            .for_each(|(z, out)| {
                for (o, out) in out.iter_mut().enumerate() {
                    let near = self.space.near([o % w, o / w, z]);
                    *out = if near.outside {
                        1e-10
                    } else {
                        let [x, y, z] = near.point;
                        self.atlas
                            .prior_weight(self.atlas.prior_index(x, y, z), label)
                    };
                }
            });
        Shown {
            taken: vec![0.0; w * h * d],
            prior,
        }
    }
}

/// What a try came to: the code of a sample that is none, or the voxel of one that is (and whether
/// FreeSurfer's would be another).
enum Tried {
    Not(f32),
    At([i32; 3], bool),
}

/// The test whether the head is even around a voxel.
struct Even<'a> {
    finder: &'a Finder<'a>,
    of: &'a Structure,
    head: &'a Head,
    near: Vec<(Vec<f32>, Vec<f32>)>,
    /// The first input's intensities a sample may have.
    limits: (f64, f64),
    /// Whether a sample moves where FreeSurfer's does.
    astray: bool,
}

impl Even<'_> {
    fn at(&self, likely: Likely, v: [i32; 3], wider: f32) -> Tried {
        if likely != Likely::Yes {
            return Tried::Not(2.0);
        }
        let own = f64::from(self.head.value(0, v));
        if !(own >= self.limits.0 && own <= self.limits.1) {
            return Tried::Not(3.0);
        }
        if self.is(v, wider) {
            return Tried::At(v, false);
        }
        for dx in -1..=1 {
            for dy in -1..=1 {
                for dz in -1..=1 {
                    if self.is([v[0] + dx, v[1] + dy, v[2] + dz], wider) {
                        let by = if self.astray { dy } else { dz };
                        return Tried::At([v[0] + dx, v[1] + dy, v[2] + by], dy != dz);
                    }
                }
            }
        }
        Tried::Not(4.0)
    }

    /// Whether the values around a voxel lie within `wider` times its class's deviation.
    fn is(&self, v: [i32; 3], wider: f32) -> bool {
        let Some(o) = self.head.offset(v) else {
            return false;
        };
        (0..self.head.frames.len()).all(|r| {
            let Some(variance) = self.finder.variance(self.of, r, v) else {
                return false;
            };
            let own = f64::from(self.head.frames[r][o]);
            let mut deviation = f64::from(variance).sqrt();
            if deviation < 0.05 * own {
                deviation = 0.05 * own;
            }
            if deviation > 0.1 * own {
                deviation = 0.1 * own;
            }
            let (lo, hi) = match self.of.at.index(v) {
                Some(o) => (self.near[r].0[o], self.near[r].1[o]),
                None => {
                    let one = Region::around(v, v, 0, self.head.dims);
                    let (lo, hi) = around(self.head, r, one);
                    (lo[0], hi[0])
                }
            };
            f64::from(hi) - f64::from(lo) <= f64::from(wider) * deviation
        })
    }
}

/// A histogram smoothed with a deviation of two bins.
fn smoothed(p: &mut Process, h: &mut Histogram) -> Result<Histogram, End> {
    Ok(match p.histo_smooth(h, Output::New, 2.0)? {
        Returned::New(s) => s,
        _ => h.clone(),
    })
}

/// The points of a structure whose intensities lie outside its histogram's main peak get label 0 (§9).
pub fn discard_unlikely(
    p: &mut Process,
    points: &mut Points,
    label: u16,
    head: &Head,
    (least, most): (f64, f64),
) -> Result<(), End> {
    let count = points.len();
    if count == 0 {
        return Ok(());
    }
    let inputs = head.frames.len();
    let first: Vec<f64> = points
        .voxel
        .iter()
        .map(|&v| f64::from(head.value(0, v)))
        .collect();
    let likely = |i: usize| first[i] >= least && first[i] <= most;
    let mut deleted = 0;
    for r in 0..inputs {
        let (lo, hi) = head.ranges[r];
        let bins = p.nint(f64::from(hi - lo)) + 1;
        let mut h = match p.histo_init(None, bins, f64::from(lo), f64::from(hi))? {
            Returned::New(h) => h,
            _ => Histogram::new(bins),
        };
        let value: Vec<f32> = points.voxel.iter().map(|&v| head.value(r, v)).collect();
        for (i, &v) in value.iter().enumerate() {
            if r == 0 || likely(i) {
                let b = p.nint(f64::from(v - lo));
                if h.inside(b) {
                    h.set_count(b, h.count(b) + 1.0);
                }
            }
        }
        let mut h = smoothed(p, &mut h)?;
        let (mut start, mut end) = (0, 0);
        for turn in 1.. {
            let peak = if inputs == 1 {
                p.histo_find_last_peak(&h, 7, 0.15)
            } else {
                p.histo_find_highest_peak_in_region(&h, 0, h.nbins)
            };
            if peak < 0 {
                p.note(&FS_1463, "a histogram of control points without a peak");
            }
            end = p.histo_find_end_of_peak(&h, peak, 0.01);
            start = p.histo_find_start_of_peak(&h, peak, 0.01);
            let at = |b: i32| if h.inside(b) { h.bin(b) } else { 0.0 };
            let top = at(peak);
            let ratio = points
                .mean
                .iter()
                .skip(r)
                .step_by(inputs)
                .map(|&m| f64::from(top / m))
                .sum::<f64>()
                / count as f64;
            let (from, to) = (at(start) as i32, at(end) as i32);
            p.histo_clear_bins(&mut h, Output::First, from, to)?;
            if turn >= 7 || (0.5..=2.0).contains(&ratio) {
                break;
            }
        }
        let shown = |b: i32| f("%2.1f", f64::from(lo + b as f32));
        if f64::from(lo + start as f32) < least {
            start = (least - f64::from(lo)) as i32;
        }
        if f64::from(lo + end as f32) > most {
            end = (most - f64::from(lo)) as i32;
        }
        line(
            p,
            format!(
                "{}: limiting intensities to {} --> {}",
                label_name(i32::from(label)),
                shown(start),
                shown(end)
            ),
        );
        for (i, &v) in value.iter().enumerate() {
            let from = f64::from(v) - f64::from(lo);
            if from < f64::from(start) || from > f64::from(end) || (inputs > 1 && !likely(i)) {
                points.label[i] = 0;
                deleted += 1;
            }
        }
    }
    line(
        p,
        format!(
            "{deleted} of {count} ({}%) samples deleted",
            f("%2.1f", f64::from(100.0 * deleted as f32 / count as f32))
        ),
    );
    Ok(())
}
