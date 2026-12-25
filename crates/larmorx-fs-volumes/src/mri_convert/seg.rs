// SPDX-License-Identifier: Apache-2.0
//! A segmentation's labels eroded and dilated (`MRIerodeSegmentation`, `MRIdilateSegmentation`,
//! `specs/freesurfer-volume.md` §50), slices side by side.

use larmorx_fs_core::mri::Mri;
use larmorx_fs_core::sse::widen;
use larmorx_fs_core::volume::Dst;
use larmorx_fs_core::{Process, Stop};
use rayon::prelude::*;

use super::input::made;
use crate::segmentation::parallel;
use crate::voxels::{self, Values};

/// The labels of a plain volume of one frame; none for another volume, and for numbers whose labels
/// need the library.
fn labels(p: &mut Process, m: &Mri, threads: usize) -> Result<Option<Vec<i32>>, Stop> {
    let size = [m.geom.width, m.geom.height, m.geom.depth];
    if m.nframes != 1 || Values::of(m).is_none() || size.iter().any(|&n| n < 1) {
        return Ok(None);
    }
    let values = voxels::frame(p, m, 0, threads)?;
    let whole = |v: &f32| v.abs() < 16_777_216.0;
    Ok(values
        .iter()
        .fold(true, |all, v| all & whole(v))
        .then(|| values.iter().map(|&v| v as i32).collect()))
}

/// A voxel and its six neighbours in a row of labels: the ones that lie outside are left out.
struct Around<'a> {
    old: &'a [i32],
    size: [usize; 3],
}

impl Around<'_> {
    /// The neighbours in FreeSurfer's order: the columns', the rows', the slices'.
    #[inline(always)]
    fn of(&self, at: [usize; 3]) -> [Option<i32>; 6] {
        let [w, h, _] = self.size;
        let place = (at[2] * h + at[1]) * w + at[0];
        let step = [1, w, w * h];
        std::array::from_fn(|i| {
            let k = i / 2;
            if i % 2 == 0 {
                (at[k] > 0).then(|| self.old[place - step[k]])
            } else {
                (at[k] + 1 < self.size[k]).then(|| self.old[place + step[k]])
            }
        })
    }
}

/// `n` times: 0 where a neighbour has another label, and on the volume's faces.
pub(super) fn erode(p: &mut Process, m: &mut Mri, n: i32, threads: usize) -> Result<(), Stop> {
    let mut old = labels(p, m, threads)?;
    if n < 1 {
        old = None;
    }
    let Some(mut old) = old else {
        let v = p.mri_erode_segmentation(m, Dst::New, n, 0)?;
        return made(p, m, v, "--erode-seg");
    };
    let size = [m.geom.width, m.geom.height, m.geom.depth].map(|n| n as usize);
    let [w, h, d] = size;
    let mut new = vec![0i32; old.len()];
    for _ in 0..n {
        parallel(threads, || {
            new.par_chunks_mut(w * h).enumerate().for_each(|(z, out)| {
                out.fill(0);
                if z == 0 || z + 1 == d {
                    return;
                }
                for y in 1..h.max(2) - 1 {
                    let row = |y: usize, z: usize| &old[(z * h + y) * w..][..w];
                    let own = row(y, z);
                    let beside = [row(y - 1, z), row(y + 1, z), row(y, z - 1), row(y, z + 1)];
                    let out = &mut out[y * w..][..w];
                    for x in 1..w.max(2) - 1 {
                        let v = own[x];
                        let same = beside.iter().fold(true, |all, r| all & (r[x] == v));
                        let same = same & (own[x - 1] == v) & (own[x + 1] == v);
                        out[x] = if same { v } else { 0 };
                    }
                }
            });
        });
        std::mem::swap(&mut old, &mut new);
    }
    voxels::change(p, m, 0, threads, |k, values| {
        let of = values.iter_mut().zip(&old[k..]);
        of.for_each(|(v, label)| *v = *label as f32);
    })
}

/// `n` times: the label most of its neighbours have for a voxel without one, inside the mask.
pub(super) fn dilate(
    p: &mut Process,
    m: &mut Mri,
    n: i32,
    mask: Option<&Mri>,
    threads: usize,
) -> Result<(), Stop> {
    let extent = |m: &Mri| [m.geom.width, m.geom.height, m.geom.depth];
    let known = mask.is_none_or(|mask| {
        extent(mask) == extent(m) && mask.nframes >= 1 && Values::of(mask).is_some()
    });
    let mut old = labels(p, m, threads)?;
    if n < 1 || !known {
        old = None;
    }
    let Some(mut old) = old else {
        let (v, _) = p.mri_dilate_segmentation(m, Dst::New, n, mask, 0, 0.5)?;
        return made(p, m, v, "--dil-seg");
    };
    let free: Option<Vec<bool>> = match mask {
        Some(mask) => {
            let values = voxels::frame(p, mask, 0, threads)?;
            // (what is not below a half: a NaN too)
            let below = |v: &f32| widen(*v) < 0.5;
            Some(values.iter().map(|v| !below(v)).collect())
        }
        None => None,
    };
    let around = |old: &[i32], place: usize| -> Option<i32> {
        let size = extent(m).map(|n| n as usize);
        let [w, h, _] = size;
        let at = [place % w, place / w % h, place / w / h];
        let near = Around { old, size }.of(at);
        let found = near.map(|v| v.unwrap_or(0));
        let mut best = (0, 0);
        for (i, &label) in found.iter().enumerate() {
            if label == 0 || found[..i].contains(&label) {
                continue;
            }
            let count = found.iter().filter(|&&v| v == label).count();
            if count > best.0 || count == best.0 && label < best.1 {
                best = (count, label);
            }
        }
        (best.0 > 0).then_some(best.1)
    };
    let mut changed: Vec<(usize, i32)> = Vec::new();
    for _ in 0..n {
        let mut now = Vec::new();
        parallel(threads, || {
            let pieces = old.par_chunks(1 << 14).enumerate();
            now = pieces
                .flat_map_iter(|(k, piece)| {
                    let (old, free, start) = (&old, &free, k << 14);
                    let empty = (start..).zip(piece).filter(|(_, v)| **v == 0);
                    let inside = empty.filter(move |(i, _)| free.as_ref().is_none_or(|f| f[*i]));
                    inside.filter_map(move |(i, _)| Some((i, around(old, i)?)))
                })
                .collect();
        });
        for &(i, label) in &now {
            old[i] = label;
        }
        changed.append(&mut now);
    }
    let [w, h, _] = extent(m).map(|n| n as usize);
    for (i, label) in changed {
        let [x, y, z] = [i % w, i / w % h, i / w / h].map(|v| v as i32);
        p.mri_set_vox_val(m, x, y, z, 0, label as f32, 0)?;
    }
    Ok(())
}
