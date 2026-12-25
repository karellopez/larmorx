// SPDX-License-Identifier: Apache-2.0
//! `mri_vol2vol`'s morphs: onto the atlas, back onto the image, and the mode filter of what they give
//! (`specs/mri_vol2vol.md` §10.2, §10.3).

use larmorx_core::defects::{FS_930, FS_931, FS_1191, FS_1192};
use larmorx_fs_core::io::transform::{Map, Transform};
use larmorx_fs_core::mri::{Mri, VolGeom, types};
use larmorx_fs_core::sse::widen;
use larmorx_fs_core::volume::VolOut;
use larmorx_fs_core::{Process, Stop};
use rayon::prelude::*;

use super::options::Options;
use super::registration::{subject_folder, times};
use super::{ABORTED, OVERFLOW, say, tell};
use crate::regrid::{self, Points};
use crate::voxels::{Reading, like};

/// FreeSurfer's room for the morph's name.
const NAME: usize = 1_000;

/// The input through the morph.
pub fn apply(
    p: &mut Process,
    o: &Options,
    input: &mut Mri,
    method: i32,
    threads: usize,
) -> Result<Mri, Stop> {
    say(p, "Reading gcam");
    let name = if o.morph_file_as_given {
        o.morph_file.clone()
    } else {
        let folder = subject_folder(p, o)?;
        [&folder[..], b"/mri/transforms/", &o.morph_file].concat()
    };
    if name.len() >= NAME && tell(p, &FS_1191, "FreeSurfer's end", "the whole name") {
        p.put_err(OVERFLOW);
        return Err(ABORTED);
    }
    let morph = p.gcam_read(&name)?.ok_or(Stop::Exit(1))?;
    let mut morph = Transform::of_morph(morph);
    let mut out = if o.inverse_morph {
        back(p, input, &mut morph, method, threads)?
    } else {
        say(p, "Applying morph to input");
        match p.transform_apply_type(&mut morph, input, None, method)? {
            VolOut::New(out) => out,
            _ => return Err(Stop::Exit(1)),
        }
    };
    drop(morph);
    if o.filter {
        say(p, "filtering labeled volume...");
        out = modes(p, out, threads)?;
    }
    Ok(out)
}

/// The input, an atlas's volume, on the image's grid.
fn back(
    p: &mut Process,
    input: &Mri,
    morph: &mut Transform,
    method: i32,
    threads: usize,
) -> Result<Mri, Stop> {
    let image = p.transform_src_geometry(morph)?;
    let new = |p: &mut Process, kind: i32, frames: i32| -> Result<Mri, Stop> {
        let mut m = p.mri_alloc_sequence(image.width, image.height, image.depth, kind, frames)?;
        p.use_vol_geom(&image, &mut m)?;
        Ok(m)
    };
    let grid = new(p, types::FLOAT, 1)?;
    p.transform_invert(morph, Some(&grid))?;
    drop(grid);
    // (the nodes that FreeSurfer moves here change nothing any more)
    say(p, "Applying reg to gcam");
    say(p, "Applying inverse morph to input");
    let mut out = new(p, input.kind, input.nframes)?;
    let Map::Morph(g) = &morph.map else {
        return Err(Stop::Exit(1));
    };
    let index = g.index().ok_or(Stop::Exit(1))?;
    let mut sampler = Sampler::default();
    let (itself, n) = coronal(p, input)?;
    let spacing = g.spacing as f32;
    let words = |k: usize| {
        let index = index[k].voxels.as_deref().unwrap_or_default();
        index.as_chunks::<4>().0
    };
    let points = Back {
        index: [words(0), words(1), words(2)],
        spacing,
        itself,
        n: n.map(|n| n as f32),
        size: [image.width as usize, image.height as usize],
    };
    if points.index[0].len() == out.vox_per_vol as usize
        && regrid::by_points(input, &mut out, &points, (method, true), threads)
    {
        return Ok(out);
    }
    let (w, h) = (image.width as usize, image.height as usize);
    for x in 0..image.width {
        for y in 0..image.height {
            for z in 0..image.depth {
                let k = (z as usize * h + y as usize) * w + x as usize;
                let to = points.at(k).map(widen);
                for f in 0..input.nframes {
                    let v = sampler.sample(p, input, to, f, method)?;
                    p.mri_set_vox_val(&mut out, x, y, z, f, v, 0)?;
                }
            }
        }
    }
    Ok(out)
}

/// `MRIsampleVolumeFrameType` with what FreeSurfer keeps from one sample to the next.
#[derive(Default)]
pub struct Sampler {
    last: Option<f64>,
}

impl Sampler {
    /// A frame's value at a point. A way of sampling that this function does not have gives none: 0 by
    /// default, the sample before it with `reproduce` (FS-930; none yet: FS-931).
    pub fn sample(
        &mut self,
        p: &mut Process,
        m: &Mri,
        [x, y, z]: [f64; 3],
        f: i32,
        method: i32,
    ) -> Result<f32, Stop> {
        let mut v = 0.0;
        if p.mri_sample_volume_frame_type(m, x, y, z, f, method, &mut v)? != 0 {
            v = 0.0;
            match self.last {
                None => {
                    tell(p, &FS_931, "0", "0");
                }
                Some(last) if tell(p, &FS_930, "the sample before", "0") => v = last,
                Some(_) => {}
            }
        } else {
            self.last = Some(v);
        }
        Ok(v as f32)
    }
}

/// The atlas's places of the image's voxels.
struct Back<'a> {
    /// The inverse's volumes: a voxel's place in the grid of nodes.
    index: [&'a [[u8; 4]]; 3],
    spacing: f32,
    itself: [[f32; 4]; 3],
    n: [f32; 3],
    size: [usize; 2],
}

impl Back<'_> {
    fn at(&self, k: usize) -> [f32; 3] {
        let at = self.index.map(|v| f32::from_le_bytes(v[k]) * self.spacing);
        [0, 1, 2].map(|k| {
            let [a, b, c, d] = self.itself[k];
            let v = ((a * at[0] + b * at[1]) + c * at[2]) + d;
            let v = if v < 0.0 { 0.0 } else { v };
            if v >= self.n[k] { self.n[k] - 1.0 } else { v }
        })
    }
}

impl Points for Back<'_> {
    fn row(&self, y: usize, z: usize, to: &mut [[f32; 3]]) {
        let [w, h] = self.size;
        let start = (z * h + y) * w;
        to.iter_mut()
            .enumerate()
            .for_each(|(x, to)| *to = self.at(start + x));
    }
}

/// The matrix between the voxels of the input's extent on FreeSurfer's own coronal grid and themselves:
/// the identity but for its rounding.
fn coronal(p: &mut Process, input: &Mri) -> Result<([[f32; 4]; 3], [i32; 3]), Stop> {
    let n = [input.geom.width, input.geom.height, input.geom.depth];
    let g = VolGeom {
        width: n[0],
        height: n[1],
        depth: n[2],
        ..larmorx_fs_core::mri::lta::init_vol_geom()
    };
    let to = p.vox2ras_scanner(&g, 0, false)?;
    let from = crate::transform::inverse(p, Some(&to))?;
    let m = times(p, from.as_ref(), Some(&to))?.ok_or(Stop::Exit(1))?;
    Ok(([1, 2, 3].map(|r| [1, 2, 3, 4].map(|c| m.at(r, c))), n))
}

/// Each voxel of frame 0 the value that most of the 27 around it have (§10.3); the other frames 0.
fn modes(p: &mut Process, m: Mri, threads: usize) -> Result<Mri, Stop> {
    let mut most = f32::NEG_INFINITY;
    for f in 0..m.nframes {
        let values = crate::voxels::frame(p, &m, f, threads)?;
        most = values.iter().fold(most, |a, &v| if v > a { v } else { a });
    }
    if widen(most).abs() < 1e-15 {
        return Ok(m);
    }
    let bins = widen(most).ceil();
    let reproduce = p.mode().reproduce();
    let (w, h, d) = (
        m.geom.width as usize,
        m.geom.height as usize,
        m.geom.depth as usize,
    );
    let mut values = vec![0f32; w * h * d];
    Reading::of(p, &m, 0)?.read(0, &mut values);
    let odd = values.iter().any(|v| v.is_nan() || *v < -0.5);
    if odd {
        tell(p, &FS_1192, "counts lost", "every value counted");
    }
    let round = |v: f32| -> i32 {
        let v = widen(v);
        (v.abs() + 0.5).floor().copysign(v) as i32
    };
    let bin: Vec<i32> = values.iter().map(|&v| round(v)).collect();
    let mode = |k: usize| -> f32 {
        let at = [k % w, k / w % h, k / w / h];
        let mut around = [0i32; 27];
        let mut i = 0;
        let near = |c: usize, n: usize| [c.saturating_sub(1), c, (c + 1).min(n - 1)];
        for z in near(at[2], d) {
            for y in near(at[1], h) {
                for x in near(at[0], w) {
                    around[i] = bin[(z * h + y) * w + x];
                    i += 1;
                }
            }
        }
        let own = values[k] as i32;
        if around.iter().all(|&v| v == own) {
            return own as f32;
        }
        let counts = |v: i32| -> usize {
            if reproduce && (v < 0 || f64::from(v) > bins) {
                return 0;
            }
            around.iter().filter(|&&a| a == v).count()
        };
        let (mut best, mut count) = (own, counts(own));
        let mut sorted = around;
        sorted.sort_unstable();
        for v in sorted.chunk_by(|a, b| a == b).map(|c| c[0]) {
            let n = counts(v);
            if n > count {
                (best, count) = (v, n);
            }
        }
        best as f32
    };
    let mut to = vec![0f32; values.len()];
    crate::segmentation::parallel(threads, || {
        to.par_iter_mut()
            .enumerate()
            .with_min_len(4096)
            .for_each(|(k, to)| *to = mode(k));
    });
    let mut out = like(p, &m, m.kind, m.nframes)?;
    crate::voxels::change(p, &mut out, 0, threads, |k, piece| {
        piece.copy_from_slice(&to[k..k + piece.len()]);
    })?;
    Ok(out)
}
