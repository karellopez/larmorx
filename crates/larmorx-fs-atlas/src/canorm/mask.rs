// SPDX-License-Identifier: Apache-2.0
//! The brain mask (`specs/mri_ca_normalize.md` §3): its edited voxels taken off, closed, made wider, and the head
//! without what lies outside. A mask of bytes on the head's own grid is a bit a voxel, sixty-four at a time.

use larmorx_fs_core::Process;
use larmorx_fs_core::mri::geom::VolGeom;
use larmorx_fs_core::mri::types;
use larmorx_fs_core::mri::volume::Mri;
use larmorx_fs_core::volume::{Dst, VolOut};
use rayon::prelude::*;

use crate::em::program::{End, line};

/// What a mask does.
#[derive(Clone, Copy, Debug)]
pub struct Mask {
    /// Its voxels of 1 are part of it.
    pub keep_edits: bool,
    pub dilations: i32,
}

/// A grid's voxels, a bit each, every row in whole words.
struct Bits {
    dims: [usize; 3],
    words: usize,
    v: Vec<u64>,
}

impl Bits {
    fn of(bytes: &[u8], dims: [usize; 3], inside: impl Fn(u8) -> bool + Sync) -> Bits {
        let words = dims[0].div_ceil(64);
        let mut v = vec![0u64; words * dims[1] * dims[2]];
        v.par_chunks_mut(words)
            .zip(bytes.par_chunks(dims[0]))
            .with_min_len(1024)
            .for_each(|(out, row)| {
                for (word, part) in out.iter_mut().zip(row.chunks(64)) {
                    for (i, &b) in part.iter().enumerate() {
                        *word |= u64::from(inside(b)) << i;
                    }
                }
            });
        Bits { dims, words, v }
    }

    /// The last word's bits that are voxels.
    fn last(&self) -> u64 {
        match self.dims[0] % 64 {
            0 => u64::MAX,
            n => (1 << n) - 1,
        }
    }

    fn inverted(mut self) -> Bits {
        let last = self.last();
        for row in self.v.chunks_mut(self.words) {
            row.iter_mut().for_each(|v| *v = !*v);
            if let Some(v) = row.last_mut() {
                *v &= last;
            }
        }
        self
    }

    /// Every voxel with one of the 26 around it.
    fn wider(self) -> Bits {
        let ([_, h, d], words, last) = (self.dims, self.words, self.last());
        let mut out = vec![0u64; self.v.len()];
        out.par_chunks_mut(words * h)
            .enumerate()
            .for_each(|(z, out)| {
                let mut near = vec![0u64; words];
                for (y, out) in out.chunks_mut(words).enumerate() {
                    near.fill(0);
                    for z in z.saturating_sub(1)..(z + 2).min(d) {
                        for y in y.saturating_sub(1)..(y + 2).min(h) {
                            let row = &self.v[(z * h + y) * words..][..words];
                            near.iter_mut().zip(row).for_each(|(a, b)| *a |= b);
                        }
                    }
                    for (k, out) in out.iter_mut().enumerate() {
                        let left = if k > 0 { near[k - 1] >> 63 } else { 0 };
                        let right = near.get(k + 1).map_or(0, |v| v << 63);
                        *out = near[k] | near[k] << 1 | left | near[k] >> 1 | right;
                    }
                    if let Some(v) = out.last_mut() {
                        *v &= last;
                    }
                }
            });
        Bits { v: out, ..self }
    }

    /// Without the voxels beside one that is outside.
    fn narrower(self) -> Bits {
        self.inverted().wider().inverted()
    }
}

fn whole(v: VolOut, or: Mri) -> Mri {
    match v {
        VolOut::New(m) => m,
        _ => or,
    }
}

impl Mask {
    /// The head `m` with 0 outside the mask.
    pub fn applied(self, p: &mut Process, mut m: Mri, mut mask: Mri) -> Result<Mri, End> {
        let g = &m.geom;
        let dims = [g.width, g.height, g.depth].map(|v| v.max(0) as usize);
        let (mut own, mut other) = (VolGeom::default(), VolGeom::default());
        p.get_vol_geom(&m.geom, &mut own);
        p.get_vol_geom(&mask.geom, &mut other);
        let simple = mask.kind == types::UCHAR
            && mask.nframes == 1
            && dims.iter().all(|&n| n > 0)
            && p.vg_is_not_equal_thresh(&own, &other, 1e-4) == 0
            && p.gdiag == 0;
        let told = |p: &mut Process| {
            if self.dilations > 0 {
                line(p, format!("dilating mask {} times", self.dilations));
            }
        };
        if !simple {
            if !self.keep_edits {
                let v = p.mri_replace_values(&mut mask, Dst::Src, 1.0, 0.0)?;
                mask = whole(v, mask);
            }
            let v = p.mri_close(&mut mask, Dst::New)?;
            mask = whole(v, mask);
            told(p);
            for _ in 0..self.dilations {
                let v = p.mri_dilate(&mut mask, Dst::New)?;
                mask = whole(v, mask);
            }
            let v = p.mri_mask(&mut m, &mut mask, Dst::Src, 0, 0.0)?;
            return Ok(whole(v, m));
        }
        let least = if self.keep_edits { 1 } else { 2 };
        let bytes = mask.voxels.take().unwrap_or_default();
        let mut bits = Bits::of(&bytes, dims, |b| b >= least).wider().narrower();
        drop(bytes);
        told(p);
        for _ in 0..self.dilations {
            bits = bits.wider();
        }
        let size = m.bytes_per_vox as usize;
        if let Some(v) = m.voxels.as_deref_mut() {
            // (every frame)
            let volume = dims.iter().product::<usize>() * size;
            for frame in v.chunks_mut(volume) {
                frame
                    .par_chunks_mut(dims[0] * size)
                    .zip(bits.v.par_chunks(bits.words))
                    .with_min_len(1024)
                    .for_each(|(row, bits)| {
                        for (part, &inside) in row.chunks_mut(64 * size).zip(bits) {
                            if inside == 0 {
                                part.fill(0);
                            } else if inside != u64::MAX {
                                for (i, v) in part.chunks_mut(size).enumerate() {
                                    if inside >> i & 1 == 0 {
                                        v.fill(0);
                                    }
                                }
                            }
                        }
                    });
            }
        }
        Ok(m)
    }
}
