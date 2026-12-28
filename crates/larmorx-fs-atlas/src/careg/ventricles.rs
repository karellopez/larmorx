// SPDX-License-Identifier: Apache-2.0
//! `-bigventricles` (§4.14): before registration 1 the ventricles alone are registered, three times: where they are is
//! estimated from the atlas, grown into what is as dark, and the nodes at the atlas's ventricles are drawn outwards
//! over it.
//!
//! **What is this program's own.** What the three calls share is made once: the image's way back to the atlas, each
//! voxel's most probable class, the two histograms and the distances from the atlas's ventricles. The growth looks at
//! the neighbours of what has just joined, not at the whole image, and asks one volume per width whether everything
//! within it is dark.

use larmorx_core::defects::{FS_20, FS_2198};
use larmorx_fs_core::Process;
use larmorx_fs_core::maths::Returned;
use larmorx_fs_core::mri::types;
use larmorx_fs_core::mri::volume::Mri;
use larmorx_fs_core::volume::{Dst, VolOut};
use rayon::prelude::*;

use super::forms::Forms;
use crate::ca::map;
use crate::careg::start::percent;
use crate::descent::{RegSettings, blur_input};
use crate::em::affine::single;
use crate::em::cli::{Rows, f};
use crate::em::program::{End, file_name, line};
use crate::gca::{Atlas, c_int};
use crate::image::Image;
use crate::program::Run;
use crate::reg::{D3, P3, Reg, Weights};
use crate::renorm;

/// The labels whose nodes are drawn, and those that have an estimate of their own.
const VENTRICLES: [u16; 6] = [4, 43, 5, 44, 14, 15];
const ESTIMATED: [u16; 4] = [4, 43, 5, 44];
const LATERAL: [u16; 2] = [4, 43];
const CAUDATES: [u16; 2] = [11, 50];

/// The registration's own settings.
const TIMES: usize = 3;
const TOL: f64 = 0.01;
const AVERAGES: i32 = 16384;
const L_LIKELIHOOD: f64 = 0.05;
/// The half widths the two growths start from.
const REACH: [usize; 2] = [3, 4];
static SEARCHED: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
/// The share of a histogram's peak its fit goes down to.
const SHARE: f64 = 0.1;
/// The size FreeSurfer asks its last histogram for when no voxel is left.
const NO_VOXELS: i32 = -19999;

/// A label's mean and standard deviation, as the message tells them.
#[derive(Clone, Copy, Debug)]
struct Spread {
    mean: f64,
    sd: f64,
}

/// The mean over two sides of their classes' means, and the root of that of their variances.
fn spread(p: &mut Process, atlas: &Atlas, weights: &[f32], sides: [u16; 2]) -> Spread {
    let (n, own) = (atlas.ninputs, atlas.variance_of(0));
    let whole_row = n > 1 && p.mode().reproduce();
    if n > 1 {
        p.note(
            &FS_2198,
            "-bigventricles: a label's deviation from its first input's variance alone",
        );
    }
    let width = if whole_row { n } else { 1 };
    let one = |label: u16| {
        let mut s = [0.0f64; 3];
        for (c, &w) in weights.iter().enumerate() {
            if atlas.class_label[c] == label {
                let row = &atlas.class_cov[c * atlas.ncov() + own..][..width];
                s[0] += f64::from(w * atlas.class_mean[c * n]);
                s[1] += row.iter().map(|&v| f64::from(w * v)).sum::<f64>();
                s[2] += f64::from(w);
            }
        }
        let by = if s[2].abs() < f64::from(f32::EPSILON) {
            1.0
        } else {
            s[2]
        };
        [s[0] / by, s[1] / by]
    };
    let [a, b] = sides.map(one);
    Spread {
        mean: (a[0] + b[0]) / 2.0,
        sd: ((a[1] + b[1]) / 2.0).sqrt(),
    }
}

/// The way from the image to the prior grid.
enum Way {
    /// The affine's map, which FreeSurfer keeps from the morph's making on (FS-1482, §4.9 "The map").
    Affine { affine: Rows, spacing: f32 },
    /// The inverse of an earlier morph: the three coordinates of every voxel.
    Morph(Box<[Image; 3]>),
}

impl Way {
    fn new(run: &Run<'_>, reg: &Reg<'_>, atlas: &Atlas) -> Way {
        if !run.given {
            return Way::Affine {
                affine: *run.affine,
                spacing: atlas.prior_spacing,
            };
        }
        let nodes = map::Nodes {
            pos: &reg.pos,
            orig: &reg.orig,
            dims: reg.dims,
        };
        let (dims, sizes) = (reg.image.dims, reg.image.sizes);
        let index = map::indices(&nodes, dims);
        Way::Morph(Box::new(index.map(|v| Image::new(dims, sizes, v))))
    }

    /// Where the voxel `o` = `v` lies.
    fn voxel(&self, o: usize, v: [usize; 3]) -> [f32; 3] {
        match self {
            Way::Affine { affine, spacing } => {
                single::place(affine, v.map(|v| v as f32)).map(|v| v / spacing)
            }
            Way::Morph(index) => [0, 1, 2].map(|a| index[a].data[o]),
        }
    }

    /// Where any place of the image lies.
    fn place(&self, at: P3) -> [f32; 3] {
        match self {
            Way::Affine { affine, spacing } => {
                single::place(affine, at.map(|v| v as f32)).map(|v| v / spacing)
            }
            Way::Morph(index) => [0, 1, 2].map(|a| index[a].sample(at) as f32),
        }
    }
}

/// Where the image's voxels lie in the atlas: the prior point ([`renorm::NONE`] outside its grid) and the point of the
/// classes' grid (held inside it).
struct Back {
    way: Way,
    prior: Vec<u32>,
    node: Vec<u32>,
}

/// The nearest whole number, halves up.
fn nearest(v: f32) -> f64 {
    (f64::from(v) + 0.5).floor()
}

impl Back {
    fn new(run: &Run<'_>, reg: &Reg<'_>, atlas: &Atlas) -> Back {
        let share = f64::from(atlas.prior_spacing) / f64::from(atlas.node_spacing);
        let (grid, [w, h, _]) = (atlas.prior_dims, reg.image.dims);
        let way = Way::new(run, reg, atlas);
        let (prior, node) = (0..reg.image.data.len())
            .into_par_iter()
            .with_min_len(4096)
            .map(|o| {
                let q = way.voxel(o, [o % w, o / w % h, o / (w * h)]).map(nearest);
                let prior = if (0..3).all(|a| q[a] >= 0.0 && q[a] < grid[a] as f64) {
                    atlas.prior_index(q[0] as usize, q[1] as usize, q[2] as usize) as u32
                } else {
                    renorm::NONE
                };
                // (the point that holds the voxel's own prior point)
                let k: [usize; 3] = std::array::from_fn(|a| {
                    ((q[a] * share).floor().max(0.0) as usize).min(atlas.node_dims[a] - 1)
                });
                (prior, atlas.node_index(k[0], k[1], k[2]) as u32)
            })
            .unzip();
        Back { way, prior, node }
    }

    /// The prior point nearest to a place of the image.
    fn point(&self, atlas: &Atlas, at: P3) -> usize {
        let q = self.way.place(at).map(nearest);
        let k: [usize; 3] =
            std::array::from_fn(|a| (q[a].max(0.0) as usize).min(atlas.prior_dims[a] - 1));
        atlas.prior_index(k[0], k[1], k[2])
    }
}

/// What the three calls share.
struct Shared<'a> {
    atlas: &'a Atlas,
    forms: Forms,
    back: Back,
    ventricle: Spread,
    caudate: Spread,
    /// The ventricles' distances' slopes at the nodes.
    outwards: Vec<D3>,
    /// The threshold from the atlas, the one from the image itself, and the lines that tell them.
    first: f32,
    threshold: f32,
    told: Vec<String>,
    errno: i32,
}

fn number(v: f64) -> String {
    f("%2.1f", v)
}

impl<'a> Shared<'a> {
    fn new(
        p: &mut Process,
        run: &Run<'_>,
        reg: &Reg<'_>,
        atlas: &'a Atlas,
    ) -> Result<Shared<'a>, End> {
        let weights = renorm::class_priors(atlas);
        let ventricle = spread(p, atlas, &weights, LATERAL);
        let caudate = spread(p, atlas, &weights, CAUDATES);
        let first = ((ventricle.mean + caudate.mean) / 2.0) as f32;
        let mut s = Shared {
            atlas,
            forms: Forms::new(atlas),
            back: Back::new(run, reg, atlas),
            ventricle,
            caudate,
            outwards: outwards(p, reg, atlas)?,
            threshold: first,
            first,
            told: vec![format!(
                "using threshold {} from atlas ventricle ({} +- {}) and caudate ({} +- {}) distributions for initial ventricular estimate",
                number(f64::from(first)),
                number(ventricle.mean),
                number(ventricle.sd),
                number(caudate.mean),
                number(caudate.sd)
            )],
            errno: 0,
        };
        p.errno = 0;
        s.refine(p, reg)?;
        s.errno = std::mem::take(&mut p.errno);
        Ok(s)
    }

    /// Every input's value at voxel `o`.
    fn values(reg: &Reg<'_>, o: usize, out: &mut Vec<f64>) {
        out.clear();
        out.push(f64::from(reg.image.data[o]));
        out.extend(reg.more.iter().map(|m| f64::from(m.data[o])));
    }

    /// The threshold from the image itself (A.3's histograms, A.4).
    fn refine(&mut self, p: &mut Process, reg: &Reg<'_>) -> Result<(), End> {
        let image = &reg.image.data;
        let most = image.par_iter().copied().reduce(|| f32::MIN, f32::max);
        let bins = c_int(f64::from(most).ceil());
        // each voxel's class of largest density, where it is one of the two
        let atlas = self.atlas;
        let of = |o: usize, v: &mut Vec<f64>| -> Option<usize> {
            let n = self.back.node[o] as usize;
            let classes = atlas.class_start[n] as usize..atlas.class_start[n + 1] as usize;
            let asked = |l: u16| VENTRICLES.contains(&l) || CAUDATES.contains(&l);
            if !classes.clone().any(|c| asked(atlas.class_label[c])) {
                return None;
            }
            Self::values(reg, o, v);
            let mut best = (-1.0f32, 0u16);
            for c in classes {
                let d = self.forms.density(c, v) as f32;
                if d > best.0 {
                    best = (d, atlas.class_label[c]);
                }
            }
            if VENTRICLES.contains(&best.1) {
                Some(0)
            } else {
                CAUDATES.contains(&best.1).then_some(1)
            }
        };
        let found: Vec<(u32, u8)> = (0..image.len())
            .into_par_iter()
            .with_min_len(4096)
            .map_init(Vec::new, |v, o| of(o, v).map(|k| (o as u32, k as u8)))
            .flatten_iter()
            .collect();
        if found.iter().any(|&(o, _)| image[o as usize].fract() == 0.0) {
            p.note(
            &FS_20,
            "-bigventricles: the voxels whose value is a bin's own count in the ventricles' and the caudates' histograms (in FreeSurfer's they do not: those of a whole-numbered image stay empty)",
        );
        }
        let mut fits = [Spread { mean: 0.0, sd: 0.0 }; 2];
        for (k, fit) in fits.iter_mut().enumerate() {
            let Returned::New(mut h) = p.histo_init(None, bins, 0.0, f64::from(bins - 1))? else {
                continue;
            };
            for &(o, _) in found.iter().filter(|q| usize::from(q.1) == k) {
                p.histo_add_sample(&mut h, image[o as usize], 0.0, 0.0);
            }
            let r = p.histo_robust_gaussian_fit(&mut h, SHARE)?;
            *fit = Spread {
                mean: r.offset.unwrap_or(0.0),
                sd: r.sigma.unwrap_or(0.0),
            };
        }
        let [v, c] = fits;
        let new = if c.mean < v.mean + 2.0 * v.sd {
            let c = self.caudate;
            let new = (v.mean + 3.0 * v.sd).min((3.0 * v.mean + 2.0 * c.mean) / 5.0);
            self.told.push(format!(
                "caudate distribution could not be robustly estimated - using atlas caudate ({}) and ventricle density ({} + 2*{}) to set threshold {}",
                number(c.mean),
                number(v.mean),
                number(v.sd),
                number(new)
            ));
            new
        } else {
            let new = (c.sd * v.mean + v.sd * c.mean) / (c.sd + v.sd);
            self.told.push(format!(
                "using robust Gaussian fitting - new thresh at {} (V: {} +- {}, C: {} +- {}, )",
                number(new),
                number(v.mean),
                number(v.sd),
                number(c.mean),
                number(c.sd)
            ));
            new
        };
        let most = f64::from(self.first) + 4.0 * self.ventricle.sd;
        self.threshold = if new < most {
            new as f32
        } else {
            self.told
                .push(format!("reducing threshold to {}", number(most)));
            most as f32
        };
        Ok(())
    }

    /// The prior points where the atlas has a ventricle (A.2).
    fn estimate(&self, p: &mut Process, reg: &Reg<'_>) -> Result<Vec<bool>, End> {
        let [_, ny, nz] = reg.dims;
        let atlas = self.atlas;
        let most_likely = |i: usize, v: &mut Vec<f64>| -> Option<u16> {
            if !VENTRICLES.contains(&reg.label[i]) || !reg.counts(i) {
                return None;
            }
            reg.values(reg.pos[i], v);
            if v[0] as f32 > self.first {
                return None;
            }
            let at: [usize; 3] = std::array::from_fn(|a| {
                (reg.pos[i][a] as i64).clamp(0, reg.image.dims[a] as i64 - 1) as usize
            });
            let o = (at[2] * reg.image.dims[1] + at[1]) * reg.image.dims[0] + at[0];
            let node = self.back.node[o] as usize;
            let grid = [
                node / (atlas.node_dims[1] * atlas.node_dims[2]),
                (node / atlas.node_dims[2]) % atlas.node_dims[1],
                node % atlas.node_dims[2],
            ];
            // the node's own labels, each with its prior where the node lies now: the own point until the nodes move
            let there = self.back.point(atlas, reg.pos[i]);
            let listed = atlas.prior_start[there] as usize..atlas.prior_start[there + 1] as usize;
            let absent = (0.01 / f64::from(atlas.prior_total[there].max(1))) as f32;
            let mut best = (-1.0f32, 0u16);
            for e in atlas.prior_start[i] as usize..atlas.prior_start[i + 1] as usize {
                let label = atlas.prior_label[e];
                let q = match listed.clone().find(|&e| atlas.prior_label[e] == label) {
                    // (one that is not listed there counts so much whatever the image's value is)
                    None => absent,
                    Some(e) => {
                        // (a class that no training subject had there is none)
                        let class = crate::model::trained_class(atlas, node, label)
                            .or_else(|| crate::model::nearest_class(atlas, grid, label));
                        let d = class.map_or(0.0, |c| self.forms.density(c, v) as f32);
                        atlas.prior_value[e] * d
                    }
                };
                if q > best.0 {
                    best = (q, label);
                }
            }
            Some(best.1)
        };
        let labels: Vec<u16> = (0..reg.pos.len())
            .into_par_iter()
            .with_min_len(1024)
            .map_init(Vec::new, |v, i| most_likely(i, v).unwrap_or(0))
            .collect();
        let mut out = vec![false; labels.len()];
        for label in ESTIMATED {
            // (the segments are found in the grid's own order: x fastest)
            let is = |[x, y, z]: [usize; 3]| labels[(x * ny + y) * nz + z] == label;
            let m = on_the_grid(p, reg.dims, is)?;
            let found = p.mri_segment(&m, 1.0, 1.0)?;
            let k = found.max_segment();
            let Some(piece) = usize::try_from(k)
                .ok()
                .filter(|&k| k < found.nsegments.max(0) as usize)
            else {
                let text = "MRIsegmentFill: invalid segment #0";
                p.error_printf(larmorx_fs_core::process::codes::BAD_PARM, text.as_bytes());
                continue;
            };
            for v in &found.segments[piece].voxels {
                let [x, y, z] = v.map(|c| c as usize);
                out[(x * ny + y) * nz + z] = true;
            }
        }
        Ok(out)
    }

    /// The ventricles in the image (A): grown from the estimate into what is dark; written as `v.mgz`.
    fn ventricles(&self, p: &mut Process, run: &Run<'_>, reg: &Reg<'_>) -> Result<Vec<u8>, End> {
        line(p, &self.told[0]);
        let estimate = self.estimate(p, reg)?;
        // (the fits' error number, which later messages of the library tell, stands from here on in FreeSurfer's)
        p.errno = self.errno;
        for text in &self.told[1..] {
            line(p, text);
        }
        let (image, dims) = (&reg.image.data, reg.image.dims);
        let is = |o: usize| {
            let q = self.back.prior[o];
            q != renorm::NONE && estimate[q as usize] && image[o] <= self.first
        };
        let first: Vec<bool> = (0..image.len())
            .into_par_iter()
            .with_min_len(4096)
            .map(is)
            .collect();
        // eroded once
        let mut held: Vec<u8> = spread_out(
            &first.iter().map(|&v| u8::from(!v)).collect::<Vec<_>>(),
            dims,
            1,
        );
        held.par_iter_mut()
            .with_min_len(4096)
            .for_each(|v| *v = 1 - *v);
        drop(first);
        let limit = c_int(f64::from(self.threshold));
        let bright: Vec<u8> = image
            .par_iter()
            .with_min_len(4096)
            .map(|&v| u8::from(c_int(f64::from(v)) >= limit))
            .collect();
        for reach in REACH {
            grow(p, &mut held, &bright, dims, reach);
            self.write(p, run, &held)?;
        }
        if held.par_iter().all(|&v| v == 0) {
            p.histo_alloc(NO_VOXELS)?;
        }
        Ok(held)
    }

    fn write(&self, p: &mut Process, run: &Run<'_>, held: &[u8]) -> Result<(), End> {
        let g = &run.volume.geom;
        // (in the image's own type)
        let kind = run.volume.kind;
        let mut m = p.mri_alloc_sequence(g.width, g.height, g.depth, kind, 1)?;
        p.mri_copy_header(run.volume, Some(&mut m))?;
        m.nframes = 1;
        m.voxels = Some(match kind {
            types::FLOAT => held
                .iter()
                .flat_map(|&v| f32::from(v).to_le_bytes())
                .collect(),
            types::INT => held
                .iter()
                .flat_map(|&v| i32::from(v).to_le_bytes())
                .collect(),
            types::SHORT | types::USHRT => held
                .iter()
                .flat_map(|&v| u16::from(v).to_le_bytes())
                .collect(),
            _ => held.to_vec(),
        });
        p.mri_write(&mut m, &file_name(b"v.mgz", &run.opts.place), 0)?;
        Ok(())
    }
}

/// A volume of bytes on the nodes' grid: 1 where `is` holds.
fn on_the_grid(
    p: &mut Process,
    dims: [usize; 3],
    is: impl Fn([usize; 3]) -> bool,
) -> Result<Mri, End> {
    let [nx, ny, nz] = dims;
    let mut m = p.mri_alloc_sequence(nx as i32, ny as i32, nz as i32, types::UCHAR, 1)?;
    let mut data = Vec::with_capacity(nx * ny * nz);
    for z in 0..nz {
        for y in 0..ny {
            data.extend((0..nx).map(|x| u8::from(is([x, y, z]))));
        }
    }
    m.voxels = Some(data);
    Ok(m)
}

/// The slope at every node of the distance from the atlas's ventricles, which it falls into.
fn outwards(p: &mut Process, reg: &Reg<'_>, atlas: &Atlas) -> Result<Vec<D3>, End> {
    let [nx, ny, nz] = reg.dims;
    let node = |[x, y, z]: [usize; 3]| (x * ny + y) * nz + z;
    let mut m = on_the_grid(p, reg.dims, |q| VENTRICLES.contains(&reg.label[node(q)]))?;
    let size = |a: usize| atlas.geometry.sizes[a] * atlas.prior_spacing;
    (m.geom.xsize, m.geom.ysize, m.geom.zsize) = (size(0), size(1), size(2));
    let mut out = vec![[0.0f32; 3]; reg.pos.len()];
    let VolOut::New(mut far) = p.mri_distance_transform(&mut m, Dst::New, 1, -1.0, 1, None)? else {
        return Ok(out);
    };
    let Some(slopes) = p.mri_sobel(&mut far, None, None, rayon::current_num_threads())? else {
        return Ok(out);
    };
    let data = slopes.voxels.unwrap_or_default();
    let values = data.as_chunks::<4>().0;
    let n = nx * ny * nz;
    for z in 0..nz {
        for y in 0..ny {
            for x in 0..nx {
                let o = (z * ny + y) * nx + x;
                out[node([x, y, z])] =
                    std::array::from_fn(|a| f32::from_le_bytes(values[a * n + o]));
            }
        }
    }
    Ok(out)
}

/// 1 where a voxel within `reach` along each axis is (the image's edge repeated).
fn spread_out(is: &[u8], [w, h, d]: [usize; 3], reach: usize) -> Vec<u8> {
    let slice = w * h;
    // along x and y within a slice, then along z
    let mut flat = vec![0u8; is.len()];
    flat.par_chunks_mut(slice)
        .zip(is.par_chunks(slice))
        .for_each_init(
            || vec![0u8; slice],
            |rows, (out, is)| {
                for (row, is) in rows.chunks_mut(w).zip(is.chunks(w)) {
                    row.copy_from_slice(is);
                    for k in 1..=reach.min(w - 1) {
                        row[k..].iter_mut().zip(is).for_each(|(a, b)| *a |= b);
                        row.iter_mut().zip(&is[k..]).for_each(|(a, b)| *a |= b);
                    }
                }
                for (y, out) in out.chunks_mut(w).enumerate() {
                    for q in y.saturating_sub(reach)..(y + reach + 1).min(h) {
                        let row = &rows[q * w..(q + 1) * w];
                        out.iter_mut().zip(row).for_each(|(a, b)| *a |= b);
                    }
                }
            },
        );
    let mut out = vec![0u8; is.len()];
    out.par_chunks_mut(slice).enumerate().for_each(|(z, out)| {
        for q in z.saturating_sub(reach)..(z + reach + 1).min(d) {
            let from = &flat[q * slice..(q + 1) * slice];
            out.iter_mut().zip(from).for_each(|(a, b)| *a |= b);
        }
    });
    out
}

/// Voxels beside `held` join it where nothing within reach is `bright`: at the widest reach pass after pass until none
/// joins, then once at each narrower width.
fn grow(p: &mut Process, held: &mut [u8], bright: &[u8], dims: [usize; 3], reach: usize) {
    let [w, h, d] = dims;
    let mut all: Vec<u32> = (0..held.len() as u32)
        .into_par_iter()
        .with_min_len(4096)
        .filter(|&o| held[o as usize] != 0)
        .collect();
    let mut asked = vec![0u8; held.len()];
    let mut number = 0;
    let mut near = (usize::MAX, Vec::new());
    let mut pass = |held: &mut [u8], all: &mut Vec<u32>, from: usize, reach: usize, mark: u8| {
        if near.0 != reach {
            near = (reach, spread_out(bright, dims, reach));
        }
        let had = all.len();
        for k in from..had {
            let o = all[k] as usize;
            let [x, y, z] = [o % w, o / w % h, o / (w * h)];
            for qz in z.saturating_sub(1)..(z + 2).min(d) {
                for qy in y.saturating_sub(1)..(y + 2).min(h) {
                    for qx in x.saturating_sub(1)..(x + 2).min(w) {
                        let q = (qz * h + qy) * w + qx;
                        if held[q] == 0 && asked[q] != mark {
                            asked[q] = mark;
                            if near.1[q] == 0 {
                                all.push(q as u32);
                            }
                        }
                    }
                }
            }
        }
        for &o in &all[had..] {
            held[o as usize] = 1;
        }
        line(
            p,
            format!("pass {number} complete, {} added", all.len() - had),
        );
        number += 1;
        had
    };
    // (what was turned away at this width once is turned away again: only the new ones' neighbours are asked)
    let mut from = 0;
    loop {
        from = pass(held, &mut all, from, reach, 1);
        if from == all.len() {
            break;
        }
    }
    for (mark, width) in (2..).zip((1..=2 * reach).rev()) {
        pass(held, &mut all, 0, (width - 1) / 2, mark);
    }
}

/// The three registrations of the ventricles.
pub(crate) fn register(
    p: &mut Process,
    run: &Run<'_>,
    reg: &mut Reg<'_>,
    atlas: &Atlas,
    s: &RegSettings,
) -> Result<(), End> {
    line(p, "registering ventricular system...");
    let shared = Shared::new(p, run, reg, atlas)?;
    let mut dt = s.dt;
    let every_size = std::mem::replace(&mut reg.every_size, true);
    for _ in 0..TIMES {
        let held = shared.ventricles(p, run, reg)?;
        let held = Image::new(
            reg.image.dims,
            reg.image.sizes,
            held.iter().map(|&v| f32::from(v)).collect(),
        );
        reg.labels_of_the_atlas(p);
        line(p, "pass 1 of ventricular alignment");
        dt = descend(p, reg, &shared, &held, s, dt);
        line(p, "ventricular registration complete");
    }
    reg.every_size = every_size;
    line(
        p,
        "!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!! resetting metric properties !!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!",
    );
    reg.reset_metric();
    Ok(())
}

/// One registration of the ventricles that are `held` in the image, from the base step `dt`: the size of its last
/// step.
fn descend(
    p: &mut Process,
    reg: &mut Reg<'_>,
    shared: &Shared<'_>,
    held: &Image,
    s: &RegSettings,
    mut dt: f64,
) -> f64 {
    let image = reg.image;
    if s.sigma > 0.0 {
        let mut kept = std::mem::take(&mut reg.blurs);
        reg.blurred = blur_input(p, image, s.sigma, s.input_kind, &mut kept);
        reg.blurs = kept;
    }
    reg.clear_label_nodes();
    reg.label_energy = 0.0;
    let bright = (shared.ventricle.mean + 2.0 * shared.ventricle.sd) as f32;
    let base = dt;
    let rms_at = |reg: &mut Reg<'_>, w: &Weights| {
        let pos = std::mem::take(&mut reg.pos);
        let e = reg.energy(&pos, w);
        reg.pos = pos;
        reg.rms(&e)
    };
    let mut averages = AVERAGES;
    let mut last: Vec<D3> = vec![[0.0; 3]; reg.pos.len()];
    let mut pulled = last.clone();
    let mut saved = Vec::new();
    let weights = |l_smoothness: f64| Weights {
        l_ll: L_LIKELIHOOD,
        l_jacobian: s.l_jacobian,
        l_smoothness,
        l_label: 0.0,
        exp_k: s.exp_k,
        max_grad: s.max_grad,
        extra: s.extra,
    };
    // (measured with the whole weight of the smoothness)
    let start = rms_at(reg, &weights(1.0));
    let mut last_rms;
    loop {
        let factor = f64::from(averages).sqrt() + 1.0;
        let w = weights(1.0 / factor);
        last_rms = rms_at(reg, &w);
        let mut fixed = false;
        loop {
            (pulled.par_iter_mut().zip(&reg.pos))
                .zip(&reg.label)
                .zip(&shared.outwards)
                .with_min_len(4096)
                .for_each(|(((pull, &at), label), out)| {
                    *pull = if held.sample(at) <= 0.0 {
                        [0.0; 3]
                    } else if !ESTIMATED.contains(label) {
                        *out
                    } else if image.sample(at) as f32 > bright {
                        out.map(|v| -v)
                    } else {
                        [0.0; 3]
                    };
                });
            reg.pulled = std::mem::take(&mut pulled);
            // (the grid's faces keep their own direction: at these averages its corners weigh most)
            // (the terms recon-all gives no weight count in the energy alone)
            let to = Weights {
                extra: Default::default(),
                ..w
            };
            let g = reg.gradient_inside(&to, averages);
            pulled = std::mem::take(&mut reg.pulled);
            let centre = factor * base;
            let mut size = centre;
            if !fixed {
                size = reg.searched_step(&g, &w, centre, averages, 0, None).0;
                // (a diagnostic: LARMORX_CAREG_VENT_SIZE=<step>:<size>,...: that searched step's size given)
                if let Some(v) = crate::diag::text("LARMORX_CAREG_VENT_SIZE") {
                    let n = SEARCHED.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    for w in v.split(',') {
                        if let Some((k, q)) = w.split_once(':')
                            && k.parse() == Ok(n)
                        {
                            size = q.parse().unwrap_or(size);
                        }
                    }
                }
                if size < f64::from(f32::EPSILON) {
                    (size, fixed) = (centre, true);
                }
            }
            saved.clone_from(&reg.pos);
            reg.pos
                .par_iter_mut()
                .zip(last.par_iter_mut())
                .zip(&g)
                .with_min_len(4096)
                .for_each(|((at, d), g)| {
                    *d = g.map(|v| size as f32 * v);
                    *at = crate::reg::along(*at, *d, 1.0);
                });
            reg.recycle(g);
            if !reg.unfold(p, s.spacing) && !reg.fold_descent(p, &w, s.fold_dt, &mut last) {
                line(
                    p,
                    "---------- unfolding failed - restoring original position --------------------",
                );
                reg.pos.clone_from(&saved);
            }
            dt = size;
            let rms = rms_at(reg, &w);
            let c = percent(last_rms, rms);
            if crate::diag::on("LARMORX_CAREG_TRACE") {
                eprintln!(
                    "trace ventricles averages {averages} size {size:.9e} fixed {fixed} rms {last_rms:.12} to {rms:.12} change {c:.6e}"
                );
            }
            if c < 0.0 {
                line(
                    p,
                    format!("rms increased (dt={}) - undoing step...", f("%2.4f", size)),
                );
                reg.pos.clone_from(&saved);
                last_rms = rms_at(reg, &w);
                break;
            }
            last_rms = rms;
            if c.is_nan() || c <= TOL {
                break;
            }
        }
        if averages <= s.min_averages {
            break;
        }
        averages /= 4;
    }
    line(
        p,
        format!(
            "end_rms {}, pct change = {}%",
            f("%2.3f", last_rms),
            f("%2.1f", 100.0 * (start - last_rms) / (start + last_rms))
        ),
    );
    dt
}
