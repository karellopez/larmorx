// SPDX-License-Identifier: Apache-2.0
//! What `mri_binarize` does to the voxels (`specs/mri_binarize.md` §3).

use std::collections::HashSet;
use std::sync::atomic::{AtomicI32, Ordering};

use larmorx_core::defects::FS_53;
use larmorx_fs_core::mri::{Mri, types};
use larmorx_fs_core::{Process, Stop};

use super::options::Options;
use crate::voxels::{PIECE, Reading, frame, store};

/// The volumes a voxel's new value comes from.
pub struct Volumes<'a> {
    pub input: &'a Mri,
    pub mask: Option<&'a Mri>,
    pub merge: Option<&'a Mri>,
}

/// Whether `v` is not below `least`: a NaN is not, either way.
#[inline]
fn not_below(v: f64, least: f64) -> bool {
    (v >= least) | v.is_nan() | least.is_nan()
}

/// The test of a value: a list of whole numbers, or a range.
enum Test {
    /// The small ones as a table, the others as a set.
    Labels(Vec<bool>, HashSet<i32>),
    Range(f64, f64),
}

impl Test {
    fn of(o: &Options) -> Test {
        if !o.matching {
            let bound = |v: Option<f64>, none: f64| v.unwrap_or(none);
            return Test::Range(bound(o.min, f64::NEG_INFINITY), bound(o.max, f64::INFINITY));
        }
        let mut table = vec![false; 1 << 16];
        let mut others = HashSet::new();
        for &n in &o.matches {
            match table.get_mut(n as usize) {
                Some(on) if n >= 0 => *on = true,
                _ => _ = others.insert(n),
            }
        }
        Test::Labels(table, others)
    }

    /// Which of a row's values pass.
    fn row(&self, values: &[f32], on: &mut [bool]) {
        match self {
            Test::Range(min, max) => {
                for (on, &v) in on.iter_mut().zip(values) {
                    let v = f64::from(v);
                    *on = not_below(v, *min) & not_below(*max, v);
                }
            }
            Test::Labels(table, others) => {
                for (on, &v) in on.iter_mut().zip(values) {
                    let n = v as i32;
                    // a label is the number itself, or as good as 0
                    let whole = n as f32 == v || (n == 0 && v.abs() < 2.0 * f32::MIN_POSITIVE);
                    let known = match table.get(n as usize) {
                        Some(&on) if n >= 0 => on,
                        _ => others.contains(&n),
                    };
                    *on = whole && known && v.abs() < 2_147_483_648.0;
                }
            }
        }
    }
}

/// §3.10: frame `f` of the input as the values in and out of the range, in frame `to` of the
/// output: how many are in it.
pub fn binarize(
    p: &mut Process,
    o: &Options,
    volumes: &Volumes,
    f: i32,
    out: &mut Mri,
    to: i32,
    threads: usize,
) -> Result<i32, Stop> {
    let g = &volumes.input.geom;
    let [w, h, d] = [g.width, g.height, g.depth].map(|n| n.max(0) as usize);
    let input = Reading::of(p, volumes.input, f)?;
    let mask = match volumes.mask {
        Some(m) => Some(Reading::of(p, m, 0)?),
        None => None,
    };
    let merge = match volumes.merge {
        Some(m) if f >= m.nframes => {
            p.note(
                &FS_53,
                "a merge volume of fewer frames: --binvalnot's value",
            );
            None
        }
        Some(m) => Some(Reading::of(p, m, f)?),
        None => None,
    };
    let test = Test::of(o);
    let (inside, outside) = (o.inside as f32, o.outside as f32);
    let count = AtomicI32::new(0);
    let work = || (vec![0f32; w], vec![false; w]);
    store(p, out, to, (threads, w * h), work, |(row, on), k, plane| {
        let z = k / (w * h);
        let mut found = 0;
        for (y, new) in plane.chunks_exact_mut(w).enumerate() {
            let at = k + y * w;
            match &merge {
                Some(merge) => merge.read(at, new),
                None => new.fill(outside),
            }
            let end = |i: usize, n: usize| i == 0 || i == n - 1;
            if (o.zero_edges || o.zero_slice_edges) && end(z, d) || o.zero_edges && end(y, h) {
                continue;
            }
            input.read(at, row);
            test.row(row, on);
            if let Some(mask) = &mask {
                mask.read(at, row);
                for (on, &m) in on.iter_mut().zip(&*row) {
                    *on &= not_below(f64::from(m), o.mask_threshold);
                }
            }
            if o.zero_edges {
                (on[0], on[w - 1]) = (false, false);
            }
            for (new, &on) in new.iter_mut().zip(&*on) {
                *new = if on { inside } else { *new };
                found += i32::from(on);
            }
        }
        count.fetch_add(found, Ordering::Relaxed);
    })?;
    Ok(count.into_inner())
}

/// §3.4: the frames' sum in the first one.
pub fn sum_frames(p: &mut Process, m: &mut Mri, threads: usize) -> Result<(), Stop> {
    let mut sum = vec![0f64; m.vox_per_vol as usize];
    for f in 0..m.nframes {
        for (s, v) in sum.iter_mut().zip(frame(p, m, f, threads)?) {
            *s += f64::from(v);
        }
    }
    store(
        p,
        m,
        0,
        (threads, PIECE),
        || (),
        |(), k, to| {
            for (to, &s) in to.iter_mut().zip(&sum[k..]) {
                *to = s as f32;
            }
        },
    )
}

/// Every voxel of every frame changed.
pub fn each_voxel(
    p: &mut Process,
    m: &mut Mri,
    threads: usize,
    new: impl Fn(f32) -> f32 + Sync,
) -> Result<(), Stop> {
    for f in 0..m.nframes {
        let from = frame(p, m, f, threads)?;
        store(
            p,
            m,
            f,
            (threads, PIECE),
            || (),
            |(), k, to| {
                for (to, &v) in to.iter_mut().zip(&from[k..]) {
                    *to = new(v);
                }
            },
        )?;
    }
    Ok(())
}

/// §3.6: the mean, the standard deviation and the largest value of every voxel. The sums are taken in
/// FreeSurfer's order, which only bytes do not need: theirs are exact.
pub fn statistics(p: &mut Process, m: &Mri) -> Result<[f64; 3], Stop> {
    let g = &m.geom;
    let [w, h, d] = [g.width, g.height, g.depth].map(|n| n.max(0) as usize);
    let mut frames = Vec::new();
    for f in 0..m.nframes {
        frames.push(frame(p, m, f, 1)?);
    }
    let (mut sum, mut squares, mut max) = (0.0, 0.0, -1_000_000.0);
    let mut add = |v: f32| {
        let v = f64::from(v);
        sum += v;
        squares += v * v;
        max = if v > max { v } else { max };
    };
    if m.kind == types::UCHAR {
        frames.iter().flatten().for_each(|&v| add(v));
    } else {
        for x in 0..w {
            for y in 0..h {
                for z in 0..d {
                    let k = x + w * (y + h * z);
                    frames.iter().for_each(|frame| add(frame[k]));
                }
            }
        }
    }
    let n = (w * h * d) as f64 * f64::from(m.nframes);
    let mean = sum / n;
    Ok([mean, (squares / n - mean * mean).sqrt(), max])
}

/// §3.11: every voxel of a value given another, pair after pair.
pub fn replace_each(
    p: &mut Process,
    m: &mut Mri,
    pairs: &[(i32, i32)],
    threads: usize,
) -> Result<(), Stop> {
    // (a later pair meets an earlier one's number, not what the voxel's type makes of it)
    let pairs: Vec<(f32, f32)> = pairs.iter().map(|&(a, b)| (a as f32, b as f32)).collect();
    each_voxel(p, m, threads, |v| {
        let mut v = v;
        for &(from, to) in &pairs {
            v = if v == from { to } else { v };
        }
        v
    })
}

/// §3.12: the voxels of some values given the nearest other value of their window.
pub fn replace_nearest(
    p: &mut Process,
    o: &Options,
    m: &Mri,
    mask: Option<&Mri>,
    out: &mut Mri,
    first: i32,
) -> Result<(), Stop> {
    let g = m.geom.clone();
    let [w, h, d] = [g.width, g.height, g.depth];
    let mask = match mask {
        Some(m) => Some(Reading::of(p, m, 0)?),
        None => None,
    };
    let source = |v: f32| {
        let n = v as i32;
        o.replace_nearest.iter().find(|r| r.0 == n).map(|r| r.1)
    };
    for to in 0..out.nframes {
        let from = frame(p, m, to + if o.replace_only { 0 } else { first }, 1)?;
        let at = |x: i32, y: i32, z: i32| (x + w * (y + h * z)) as usize;
        for k in 0..from.len() {
            let Some(window) = source(from[k]) else {
                continue;
            };
            if mask
                .as_ref()
                .is_some_and(|m| f64::from(m.at(k)) <= o.mask_threshold)
            {
                continue;
            }
            let [x, y, z] = [k as i32 % w, k as i32 / w % h, k as i32 / w / h];
            let half = (window - 1) / 2;
            // (values go through an `int`)
            let (mut best, mut value) = (100_000f32, from[k] as i32);
            for dz in -half..=half {
                for dy in -half..=half {
                    for dx in -half..=half {
                        let [i, j, l] = [x + dx, y + dy, z + dz];
                        let holds = |i: i32, n: i32| (0..n).contains(&i);
                        if !(holds(i, w) && holds(j, h) && holds(l, d)) {
                            continue;
                        }
                        let v = from[at(i, j, l)];
                        if source(v).is_some() {
                            continue;
                        }
                        let far = ((dx * dx) as f32 + (dy * dy) as f32 + (dz * dz) as f32).sqrt();
                        if far < best {
                            (best, value) = (far, v as i32);
                        }
                    }
                }
            }
            p.mri_set_vox_val(out, x, y, z, to, value as f32, 0)?;
        }
    }
    Ok(())
}

/// §3.15: the voxels of the first frame that have a value.
pub fn count(p: &mut Process, m: &Mri, value: i32, threads: usize) -> Result<i32, Stop> {
    let from = Reading::of(p, m, 0)?;
    let count = m.vox_per_vol as usize;
    let value = f64::from(value);
    let piece = |k: usize| {
        let mut values = [0f32; PIECE];
        let values = &mut values[..PIECE.min(count - k)];
        from.read(k, values);
        let near = values
            .iter()
            .filter(|&&v| (f64::from(v) - value).abs() < 0.000_01);
        near.count() as i32
    };
    let starts = (0..count).step_by(PIECE);
    if threads > 1 {
        use rayon::prelude::*;
        let starts: Vec<usize> = starts.collect();
        let sum = larmorx_core::parallel::with_threads(threads, || {
            starts.par_iter().map(|&k| piece(k)).sum()
        });
        if let Ok(sum) = sum {
            return Ok(sum);
        }
        return Ok(starts.into_iter().map(piece).sum());
    }
    Ok(starts.map(piece).sum())
}
