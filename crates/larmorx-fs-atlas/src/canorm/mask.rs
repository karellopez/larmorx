// SPDX-License-Identifier: Apache-2.0
//! The brain mask (`specs/mri_ca_normalize.md` §3): its edited voxels taken off, closed, made wider, and the head
//! without what lies outside; the inner voxels of a segmentation's structures (§2, §5). A mask is a bit a voxel,
//! sixty-four at a time.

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
#[derive(Clone, PartialEq, Eq)]
pub struct Bits {
    dims: [usize; 3],
    words: usize,
    v: Vec<u64>,
}

impl Bits {
    /// The voxels whose value (x fastest) `inside` says yes to.
    pub fn of<T: Copy + Sync>(
        values: &[T],
        dims: [usize; 3],
        inside: impl Fn(T) -> bool + Sync,
    ) -> Bits {
        let words = dims[0].div_ceil(64);
        let mut v = vec![0u64; words * dims[1] * dims[2]];
        v.par_chunks_mut(words)
            .zip(values.par_chunks(dims[0]))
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

    /// The voxels of either.
    pub fn joined(mut self, other: &Bits) -> Bits {
        self.v.iter_mut().zip(&other.v).for_each(|(a, b)| *a |= b);
        self
    }

    /// The voxels one after the other, x fastest.
    pub fn each(&self) -> Vec<bool> {
        let mut out = vec![false; self.dims.iter().product()];
        out.par_chunks_mut(self.dims[0].max(1))
            .zip(self.v.par_chunks(self.words.max(1)))
            .with_min_len(1024)
            .for_each(|(out, row)| {
                for (x, out) in out.iter_mut().enumerate() {
                    *out = row[x / 64] >> (x % 64) & 1 != 0;
                }
            });
        out
    }

    /// Without its outermost voxels, then as much wider: opened. FreeSurfer opens a mask in place (FS-338), and its
    /// widening writes only the box of what is left and a voxel around it: the second is the mask it has then.
    pub fn opened(&self) -> (Bits, Bits) {
        let left = self.clone().narrower();
        let [_, h, d] = self.dims;
        // the box of the voxels left: rows, slices, and the words' bits
        let (mut across, mut lines, mut slices) = (vec![0u64; self.words], h..0, d..0);
        for (r, row) in left.v.chunks(self.words.max(1)).enumerate() {
            if row.iter().any(|&v| v != 0) {
                across.iter_mut().zip(row).for_each(|(a, b)| *a |= b);
                let (y, z) = (r % h, r / h);
                lines = lines.start.min(y)..lines.end.max(y + 1);
                slices = slices.start.min(z)..slices.end.max(z + 1);
            }
        }
        let some = |x: usize| across[x / 64] >> (x % 64) & 1 != 0;
        let first = (0..self.dims[0]).find(|&x| some(x));
        let last = (0..self.dims[0]).rfind(|&x| some(x));
        let opened = left.wider();
        let mut kept = opened.clone();
        for (r, (out, own)) in kept
            .v
            .chunks_mut(self.words.max(1))
            .zip(self.v.chunks(self.words.max(1)))
            .enumerate()
        {
            let (y, z) = (r % h, r / h);
            let beside =
                |v: usize, of: &std::ops::Range<usize>| v + 1 >= of.start && v < of.end + 1;
            let (Some(first), Some(last)) = (first, last) else {
                out.copy_from_slice(own);
                continue;
            };
            if !beside(y, &lines) || !beside(z, &slices) {
                out.copy_from_slice(own);
                continue;
            }
            for x in (0..first.saturating_sub(1)).chain(last + 2..self.dims[0]) {
                out[x / 64] |= own[x / 64] & 1 << (x % 64);
            }
        }
        (opened, kept)
    }

    /// Every voxel with one of the 26 around it.
    pub fn wider(self) -> Bits {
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
    pub fn narrower(self) -> Bits {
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

#[cfg(test)]
mod tests {
    use larmorx_core::defects::UpstreamDefects;
    use larmorx_fs_core::Environment;

    use super::*;

    /// Balls and single voxels in a grid whose rows are longer than a word.
    fn blobs(dims: [usize; 3], seed: usize, few: bool) -> Vec<u8> {
        let [w, h, d] = dims;
        let mut out = vec![0u8; w * h * d];
        let mut z0 = 88_172_645_463_325_252u64 + seed as u64;
        let mut draw = |n: usize| {
            z0 ^= z0 << 13;
            z0 ^= z0 >> 7;
            z0 ^= z0 << 17;
            (z0 % n as u64) as usize
        };
        for k in 0..if few { 2 } else { 9 } {
            let c = [draw(w), draw(h), draw(d)];
            let r = if few || k > 4 { draw(2) } else { 2 + draw(5) };
            for (o, v) in out.iter_mut().enumerate() {
                let q = [o % w, o / w % h, o / w / h];
                let far: usize = (0..3).map(|a| q[a].abs_diff(c[a]).pow(2)).sum();
                if far <= r * r {
                    *v = 1 + (o % 3) as u8;
                }
            }
        }
        out
    }

    fn volume(p: &mut Process, dims: [usize; 3], v: &[u8]) -> Mri {
        let [w, h, d] = dims.map(|n| n as i32);
        let mut m = p.mri_alloc(w, h, d, types::UCHAR, 1, true).unwrap();
        m.voxels = Some(v.to_vec());
        m
    }

    /// The openings, FreeSurfer's in place among them, and the mask's steps, against the library's volumes.
    #[test]
    fn as_the_library_s_volumes() {
        let mut p = Process::silent(Environment::from_process(), UpstreamDefects::Reproduce);
        for (seed, dims) in [[70, 9, 12], [64, 14, 8], [31, 16, 15], [130, 6, 7]]
            .into_iter()
            .enumerate()
        {
            for few in [false, true] {
                let bytes = blobs(dims, seed, few);
                let on: Vec<u8> = bytes.iter().map(|&b| u8::from(b != 0)).collect();
                let mut m = volume(&mut p, dims, &on);
                let new = p.mri_open(&mut m, Dst::New).unwrap();
                let new = whole(new, m.clone());
                p.mri_open(&mut m, Dst::Src).unwrap();
                let (opened, kept) = Bits::of(&on, dims, |b| b != 0).opened();
                let voxels =
                    |m: &Mri| -> Vec<bool> { m.voxels.iter().flatten().map(|&v| v != 0).collect() };
                assert_eq!(opened.each(), voxels(&new), "{dims:?} {few}: opened");
                assert_eq!(kept.each(), voxels(&m), "{dims:?} {few}: in place");
                for keep_edits in [false, true] {
                    let how = Mask {
                        keep_edits,
                        dilations: seed as i32 % 3,
                    };
                    let image: Vec<u8> = (0..on.len()).map(|o| (o % 251) as u8 + 1).collect();
                    let (head, mask) = (volume(&mut p, dims, &image), volume(&mut p, dims, &bytes));
                    // (another number of the type makes the same mask the long way)
                    let mut wide = p.mri_change_type(&mask, types::INT, 0.0, 999.0, 1).unwrap();
                    let wide = wide.take().unwrap();
                    let fast = how.applied(&mut p, head.clone(), mask).ok().unwrap();
                    let slow = how.applied(&mut p, head, wide).ok().unwrap();
                    assert_eq!(
                        fast.voxels, slow.voxels,
                        "{dims:?} {few} {keep_edits}: masked"
                    );
                }
            }
        }
    }
}
