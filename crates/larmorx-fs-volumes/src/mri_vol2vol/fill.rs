// SPDX-License-Identifier: Apache-2.0
//! The fills of `mri_vol2vol` (`MRIvol2VolFill`, `specs/freesurfer-volume.md` §59): every voxel of the
//! input, made finer by a factor, is added to the nearest voxel of the template's grid, and the sum divided
//! by the count of what came there.
//!
//! The order of the additions into a voxel is FreeSurfer's: by the input's columns, then rows, then slices.
//! The sums lie turned, so that a walk along the input's slices goes along the memory, and each thread adds
//! into its own part of the grid.

use larmorx_fs_core::maths::matrix::Matrix;
use larmorx_fs_core::mri::{Mri, types};
use larmorx_fs_core::volume::VolOut;
use larmorx_fs_core::volume::fill::FillOut;
use larmorx_fs_core::{Process, Stop};
use rayon::prelude::*;

use super::registration::times;
use crate::transform::inverse;
use crate::voxels::Values;

/// The columns of the input read at once.
const COLUMNS: usize = 16;

/// The fill of `template`'s grid with `input` by the registration `r`.
pub fn fill(
    p: &mut Process,
    input: &mut Mri,
    template: &Mri,
    r: &Matrix,
    (by, conserve): (i32, bool),
    threads: usize,
) -> Result<Mri, Stop> {
    let mut lta = p.transform_regdat2lta(template, input, Some(r))?;
    let g = &template.geom;
    let size = [g.width, g.height, g.depth];
    if size.iter().any(|&n| n < 1) {
        // (FreeSurfer has made the output already, and makes another: what is said of its size)
        let (kind, frames) = (template.kind, input.nframes);
        p.mri_alloc_sequence(g.width, g.height, g.depth, kind, frames)?;
    }
    let plain = |m: &Mri| {
        let finite = |v: &[f32]| v.iter().all(|v| v.is_finite());
        let mut all = true;
        if let Some(values) = Values::of(m) {
            values.pieces(0..values.count(), |piece| all &= finite(piece));
        }
        all && Values::of(m).is_some()
    };
    if p.gdiag_no > 0 || size.iter().any(|&n| n < 1) || !plain(input) {
        let made = p.mri_vol2vol_fill(input, None, &lta, by, i32::from(conserve), FillOut::New)?;
        let VolOut::New(out) = made else {
            return Err(Stop::Exit(1));
        };
        return Ok(out);
    }
    let mut matrix = if p.lta_mri_is_source(&lta, input)? != 0 {
        lta.xforms[0].m_l.clone()
    } else {
        p.lta_fill_inverse(&mut lta)?;
        lta.inv_xforms[0].m_l.clone()
    };
    let mut finer = None;
    if by > 0 {
        let made = p.mri_mask_and_upsample(input, None, by, 2, conserve)?;
        let (volume, step) = made.ok_or(Stop::Exit(1))?;
        let step = step.xforms.first().and_then(|t| t.m_l.as_ref());
        let back = inverse(p, step)?;
        matrix = times(p, matrix.as_ref(), back.as_ref())?;
        finer = Some(volume);
    }
    let matrix = matrix.ok_or(Stop::Exit(1))?;
    let rows = [1, 2, 3].map(|r| [1, 2, 3, 4].map(|c| matrix.at(r, c)));
    let from = finer.as_ref().unwrap_or(input);
    let sums = Sums::of(from, rows, size.map(|n| n as usize), !conserve, threads);
    drop(finer);
    let mut out = p.mri_from_vol_geom(&template.geom, types::FLOAT, input.nframes, false)?;
    p.copy_pulse_parameters(input, &mut out);
    sums.into_volume(p, &mut out, threads)?;
    Ok(out)
}

/// The sums on the grid, its axes in the order in which the input's columns, rows and slices run.
struct Sums {
    /// The grid's axis for each of the three places of the memory, the last one fastest.
    axes: [usize; 3],
    size: [usize; 3],
    frames: usize,
    /// A voxel's frames, one after the other.
    values: Vec<f32>,
    counts: Vec<u32>,
}

impl Sums {
    fn of(m: &Mri, rows: [[f32; 4]; 3], size: [usize; 3], count: bool, threads: usize) -> Sums {
        // (the axis that moves most along the slices is the fastest, then along the rows)
        let most = |c: usize, left: &[usize]| {
            let longer = |a: &&usize, b: &&usize| rows[**a][c].abs().total_cmp(&rows[**b][c].abs());
            *left.iter().max_by(longer).unwrap_or(&0)
        };
        let last = most(2, &[0, 1, 2]);
        let two: Vec<usize> = (0..3).filter(|&k| k != last).collect();
        let middle = most(1, &two);
        let first = 3 - last - middle;
        let axes = [first, middle, last];
        let frames = m.nframes.max(0) as usize;
        let n = size.iter().product::<usize>();
        let mut sums = Sums {
            axes,
            size,
            frames,
            values: vec![0.0; n * frames],
            counts: vec![0; if count { n } else { 0 }],
        };
        let plane = size[middle] * size[last];
        let share = size[first].div_ceil(threads.max(1));
        let values = sums.values.chunks_mut((share * plane * frames).max(1));
        let mut counts: Vec<&mut [u32]> = sums.counts.chunks_mut(share * plane).collect();
        counts.resize_with(size[first].div_ceil(share), Default::default);
        let parts: Vec<_> = values.zip(counts).enumerate().collect();
        let work = |(k, (values, counts)): (usize, (&mut [f32], &mut [u32]))| {
            let part = Part {
                from: k * share,
                to: ((k + 1) * share).min(size[first]),
                rows: axes.map(|k| rows[k]),
                size: axes.map(|k| size[k]),
                frames,
                values,
                counts,
            };
            part.add(m);
        };
        crate::segmentation::parallel(threads, || parts.into_par_iter().for_each(work));
        sums
    }

    /// The means, or the sums where nothing was counted, in the volume's order.
    fn into_volume(self, p: &mut Process, out: &mut Mri, threads: usize) -> Result<(), Stop> {
        let [w, h, _] = self.size;
        let mut step = [0usize; 3];
        step[self.axes[2]] = 1;
        step[self.axes[1]] = self.size[self.axes[2]];
        step[self.axes[0]] = self.size[self.axes[1]] * self.size[self.axes[2]];
        for f in 0..self.frames {
            crate::voxels::change(p, out, f as i32, threads, |k, values| {
                for (i, v) in values.iter_mut().enumerate() {
                    let k = k + i;
                    let at = k % w * step[0] + k / w % h * step[1] + k / w / h * step[2];
                    *v = self.values[at * self.frames + f];
                    if let Some(&n) = self.counts.get(at).filter(|n| **n > 0) {
                        *v = (f64::from(*v) / f64::from(n as f32)) as f32;
                    }
                }
            })?;
        }
        Ok(())
    }
}

/// The part of the grid that one thread fills, its three axes in the sums' order.
struct Part<'a> {
    from: usize,
    to: usize,
    rows: [[f32; 4]; 3],
    size: [usize; 3],
    frames: usize,
    values: &'a mut [f32],
    counts: &'a mut [u32],
}

/// `nint` of a place that is in `[0, n)`.
#[inline(always)]
fn nearest(v: f32, n: usize) -> Option<usize> {
    let v = f64::from(v);
    let near = (v + 0.5).floor().max(0.0);
    (v > -0.5 && near < n as f64).then_some(near as usize)
}

impl Part<'_> {
    fn add(self, m: &Mri) {
        let Some(all) = Values::of(m) else {
            return;
        };
        let g = &m.geom;
        let (w, h, d) = (g.width as usize, g.height as usize, g.depth as usize);
        let volume = w * h * d;
        let mut turned = vec![0f32; COLUMNS * h * d * self.frames];
        for start in (0..w).step_by(COLUMNS) {
            let columns = COLUMNS.min(w - start);
            let place = |k: usize, c: f32, r: f32, s: f32| {
                let [x, y, z, t] = self.rows[k];
                ((x * c + y * r) + z * s) + t
            };
            // (whether anything of these columns lies in this part: a place runs from corner to corner)
            let ends = |v: usize, n: usize| [v as f32, (v + n - 1) as f32];
            let mut low = f32::INFINITY;
            let mut high = f32::NEG_INFINITY;
            for c in ends(start, columns) {
                for r in ends(0, h) {
                    for s in ends(0, d) {
                        let v = place(0, c, r, s);
                        (low, high) = (low.min(v), high.max(v));
                    }
                }
            }
            if high < self.from as f32 - 1.0 || low > self.to as f32 {
                continue;
            }
            let mut line = [0f32; COLUMNS];
            for f in 0..self.frames {
                for s in 0..d {
                    for r in 0..h {
                        let line = &mut line[..columns];
                        all.read(f * volume + (s * h + r) * w + start, line);
                        for (c, v) in line.iter().enumerate() {
                            turned[((c * h + r) * d + s) * self.frames + f] = *v;
                        }
                    }
                }
            }
            for c in 0..columns {
                for r in 0..h {
                    let from = &turned[(c * h + r) * d * self.frames..][..d * self.frames];
                    let (c, r) = ((start + c) as f32, r as f32);
                    let bases = self.rows.map(|[x, y, _, _]| x * c + y * r);
                    let at = |k: usize, s: f32| {
                        let [_, _, z, t] = self.rows[k];
                        (bases[k] + z * s) + t
                    };
                    let (a, b) = (at(0, 0.0), at(0, (d - 1) as f32));
                    if a.max(b) < self.from as f32 - 1.0 || a.min(b) > self.to as f32 {
                        continue;
                    }
                    for (s, from) in from.chunks_exact(self.frames).enumerate() {
                        let s = s as f32;
                        let near = [0, 1, 2].map(|k| nearest(at(k, s), self.size[k]));
                        let [Some(x), Some(y), Some(z)] = near else {
                            continue;
                        };
                        if x < self.from || x >= self.to {
                            continue;
                        }
                        let k = ((x - self.from) * self.size[1] + y) * self.size[2] + z;
                        let to = &mut self.values[k * self.frames..][..self.frames];
                        for (to, v) in to.iter_mut().zip(from) {
                            *to = (f64::from(*to) + f64::from(*v)) as f32;
                        }
                        if let Some(n) = self.counts.get_mut(k) {
                            *n += 1;
                        }
                    }
                }
            }
        }
    }
}
