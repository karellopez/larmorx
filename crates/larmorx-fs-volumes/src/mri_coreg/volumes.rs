// SPDX-License-Identifier: Apache-2.0
//! The two volumes made ready (`specs/mri_coreg.md` §3, §5): masked, cut at a percentile, made bytes,
//! smoothed and dithered.

use larmorx_core::defects::FS_1320;
use larmorx_core::glibc_qsort::qsort;
use larmorx_fs_core::mri::{Mri, types};
use larmorx_fs_core::volume::Dst;
use larmorx_fs_core::{Process, Stop};
use rayon::prelude::*;

use super::dither::Stream;
use super::samples::Reference;
use super::{log, tell};
use crate::text::{doubles, floats};
use crate::voxels::{PIECE, Reading, Values, frame, in_pieces, like};

/// The voxels where the mask's value, cut to a whole number, is below 1: 0.
pub fn masked(p: &mut Process, m: &mut Mri, mask: &Mri, threads: usize) -> Result<(), Stop> {
    // (below 1 or no number at all, as C cuts it)
    let out = |v: f32| !(1.0..2_147_483_648.0).contains(&v);
    let size = |m: &Mri| [m.geom.width, m.geom.height, m.geom.depth];
    if size(m) == size(mask) && Values::of(m).is_some() {
        let from = Reading::of(p, mask, 0)?;
        let (count, bytes) = (m.vox_per_vol as usize, m.bytes_per_vox as usize);
        let voxels = m.voxels.as_deref_mut().unwrap_or_default();
        let mut pieces: Vec<&mut [u8]> =
            voxels[..count * bytes].chunks_mut(PIECE * bytes).collect();
        in_pieces(threads, &mut pieces, |first, pieces| {
            let mut values = [0f32; PIECE];
            for (k, piece) in (first..).zip(pieces) {
                let values = &mut values[..piece.len() / bytes];
                from.read(k * PIECE, values);
                for (voxel, &v) in piece.chunks_exact_mut(bytes).zip(values.iter()) {
                    if out(v) {
                        voxel.fill(0);
                    }
                }
            }
        });
        return Ok(());
    }
    let [w, h, d] = size(m);
    for z in 0..d {
        for y in 0..h {
            for x in 0..w {
                let v = p.mri_get_vox_val(mask, x, y, z, 0, 0)?;
                if out(v) {
                    p.mri_set_vox_val(m, x, y, z, 0, 0.0, 0)?;
                }
            }
        }
    }
    Ok(())
}

/// The place of a value in the order of the numbers, the zero below 0 before the other.
fn rank(v: f32) -> u32 {
    let b = v.to_bits();
    if b >> 31 == 1 { !b } else { b | 1 << 31 }
}

/// The values at some places of the sorted ones: only the values that share their first 16 bits with
/// one of them are sorted.
fn sorted_at(v: &[f32], places: [usize; 3], threads: usize) -> [f32; 3] {
    const GROUPS: usize = 1 << 16;
    let count = |piece: &[f32]| {
        let mut n = vec![0usize; GROUPS];
        piece.iter().for_each(|&v| n[rank(v) as usize >> 16] += 1);
        n
    };
    let piece = v.len().div_ceil(threads.max(1)).max(PIECE);
    let all = || {
        let parts: Vec<Vec<usize>> = v.par_chunks(piece).map(count).collect();
        let mut n = vec![0usize; GROUPS];
        for part in parts {
            n.iter_mut().zip(part).for_each(|(a, b)| *a += b);
        }
        n
    };
    let n = match threads {
        0 | 1 => count(v),
        _ => larmorx_core::parallel::with_threads(threads, all).unwrap_or_else(|_| count(v)),
    };
    let mut out = [0f32; 3];
    let mut held: Option<(usize, Vec<f32>)> = None;
    for (o, place) in out.iter_mut().zip(places) {
        let (mut group, mut before) = (0, 0);
        while before + n[group] <= place {
            before += n[group];
            group += 1;
        }
        if held.as_ref().is_none_or(|(g, _)| *g != group) {
            let mut same: Vec<f32> = v
                .iter()
                .copied()
                .filter(|&v| rank(v) as usize >> 16 == group)
                .collect();
            same.sort_unstable_by_key(|&v| rank(v));
            held = Some((group, same));
        }
        if let Some((_, same)) = &held {
            *o = same[place - before];
        }
    }
    out
}

/// The percentile where the values are cut.
fn percentile(p: &mut Process, v: &[f32], size: [usize; 3], percent: f64, threads: usize) -> f32 {
    let last = v.len() - 1;
    let n = (v.len() as f64 * percent / 100.0).round();
    // (a place that no array has: C's conversion gives the smallest `int`)
    let n = if n.abs() < 2_147_483_648.0 {
        n as i64
    } else {
        i64::from(i32::MIN)
    };
    if n < 0 || n > last as i64 {
        if tell(p, &FS_1320, "0", "the last value") {
            return 0.0;
        }
        return sorted_at(v, [last; 3], threads)[0];
    }
    let n = n as usize;
    let three = n > 0 && n < last;
    let places = if three { [n, n - 1, n + 1] } else { [n; 3] };
    let odd = v.iter().fold(false, |odd, v| odd | v.is_nan());
    let mut at = if odd {
        [0.0; 3]
    } else {
        sorted_at(v, places, threads)
    };
    if odd || at.contains(&0.0) && v.iter().any(|v| v.to_bits() == 1 << 31) {
        // (values that FreeSurfer's comparison takes for equal and are not: the C library's own order)
        let [w, h, d] = size;
        let mut all = Vec::with_capacity(v.len());
        for z in 0..d {
            for x in 0..w {
                all.extend((0..h).map(|y| v[(z * h + y) * w + x]));
            }
        }
        qsort(&mut all, |a, b| match (a < b, a > b) {
            (true, _) => -1,
            (_, true) => 1,
            _ => 0,
        });
        at = places.map(|k| all[k]);
    }
    if three {
        (f64::from(at[0] + at[1] + at[2]) / 3.0) as f32
    } else {
        at[0]
    }
}

/// The values cut at `most`, their range spread over 0 to 255, each a whole number.
fn to_bytes(p: &mut Process, v: &mut [f32], most: f32, threads: usize) {
    let (mut low, mut high) = (1e11f64, -1e11f64);
    for &v in v.iter() {
        let v = f64::from(v);
        low = if v < low { v } else { low };
        high = if v > high { v } else { high };
    }
    let most = f64::from(most);
    let high = if high > most { most } else { high };
    let of = |v: f32| {
        let v = f64::from(v);
        255.0 * (if v > most { most } else { v } - low) / (high - low)
    };
    let plain = v.iter().fold(true, |all, &v| {
        let v = of(v);
        all & (0.0..255.5).contains(&v)
    });
    if plain {
        in_pieces(threads, v, |_, v| {
            v.iter_mut().for_each(|v| *v = (of(*v) + 0.5) as i32 as f32);
        });
    } else {
        v.iter_mut()
            .for_each(|v| *v = f32::from(p.nint(of(*v)) as u8));
    }
}

/// How one of the two volumes is made ready.
pub struct Making {
    /// `mov` or `ref`.
    pub name: &'static str,
    pub percent: f64,
    pub smallest: i32,
    pub smooth: bool,
    pub threads: usize,
}

/// The bytes of a volume's first frame before the dither, smoothed.
pub fn made(p: &mut Process, m: &Mri, how: &Making) -> Result<Mri, Stop> {
    let size = [m.geom.width, m.geom.height, m.geom.depth].map(|n| n.max(0) as usize);
    let mut v = frame(p, m, 0, how.threads)?;
    let most = percentile(p, &v, size, how.percent, how.threads);
    p.put_out(&floats(&format!("{}sat = %6.4f\n", how.name), &[most]));
    to_bytes(p, &mut v, most, how.threads);
    let mut out = like(p, m, types::FLOAT, 1)?;
    let bytes = out.voxels.as_deref_mut().unwrap_or_default();
    for (to, v) in bytes.as_chunks_mut::<4>().0.iter_mut().zip(&v) {
        *to = v.to_le_bytes();
    }
    drop(v);
    let g = &m.geom;
    let wide = [g.xsize, g.ysize, g.zsize].map(|size| {
        let (sep, size) = (f64::from(how.smallest), f64::from(size));
        let more = sep * sep - size * size;
        let width = if more > 0.0 { 1.15 * more.sqrt() } else { 0.0 };
        width / log(p, 256.0).sqrt()
    });
    let line = format!("{} gstd %6.4f %6.4f %6.4f\n", how.name);
    p.put_out(&doubles(&line, &wide));
    if how.smooth && wide.iter().any(|&s| s > 0.0) {
        p.put_out(format!("Smoothing {}\n", how.name).as_bytes());
        p.mri_gaussian_smooth_ni(&mut out, wide, Dst::Src, how.threads)?;
    } else {
        p.put_out(format!("NOT Smoothing {}\n", how.name).as_bytes());
    }
    Ok(out)
}

/// A value kept within 0 and 255 and rounded.
#[inline]
fn byte(v: f32) -> u8 {
    let v = if v < 0.0 { 0.0 } else { v };
    let v = if v > 255.0 { 255.0 } else { v };
    (f64::from(v) + 0.5) as i32 as u8
}

fn values_of(m: &Mri) -> &[[u8; 4]] {
    m.voxels.as_deref().unwrap_or_default().as_chunks::<4>().0
}

/// The moving volume's bytes, columns fastest, with the values of another volume added.
pub fn moving_bytes(p: &mut Process, m: &Mri, dither: Option<&Mri>) -> Result<Vec<u8>, Stop> {
    let g = &m.geom;
    let mut out = Vec::with_capacity(values_of(m).len());
    if let Some(dither) = dither {
        let mut from = values_of(m).iter().map(|v| f32::from_le_bytes(*v));
        for z in 0..g.depth {
            for y in 0..g.height {
                for x in 0..g.width {
                    let more = p.mri_get_vox_val(dither, x, y, z, 0, 0)?;
                    out.push(byte(from.next().unwrap_or_default() + more));
                }
            }
        }
    } else {
        out.extend(values_of(m).iter().map(|v| byte(f32::from_le_bytes(*v))));
    }
    Ok(out)
}

/// The reference's bytes, columns fastest, with the numbers of the intensities' field added, which goes
/// over the voxels in the same order.
pub fn reference_bytes(m: &Mri, field: Option<&Stream>, threads: usize) -> Reference {
    let g = &m.geom;
    let from = values_of(m);
    let mut bytes = vec![0u8; from.len()];
    in_pieces(threads, &mut bytes, |k, to| {
        let mut more = [0f32; PIECE];
        if let Some(field) = field {
            field.at(k as u64).fill(&mut more[..to.len()]);
        }
        for ((o, v), more) in to.iter_mut().zip(&from[k..]).zip(&more) {
            *o = byte(f32::from_le_bytes(*v) + more);
        }
    });
    Reference {
        bytes,
        size: [g.width, g.height, g.depth].map(|n| n.max(0) as usize),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use larmorx_core::defects::UpstreamDefects;
    use larmorx_fs_core::Environment;

    #[test]
    fn the_percentile_needs_no_whole_sort() {
        let mut p = Process::silent(Environment::default(), UpstreamDefects::Fix);
        let mut z = 1u32;
        let v: Vec<f32> = (0..24_000)
            .map(|_| {
                z = z.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                (z >> 8) as f32 / 4096.0 - 1000.0
            })
            .collect();
        let mut all = v.clone();
        all.sort_by(f32::total_cmp);
        for percent in [0.0, 0.001, 50.0, 99.99, 99.995, 100.0, 120.0] {
            let n = ((24_000.0 * percent / 100.0f64).round() as usize).min(23_999);
            let right = if n == 0 || n == 23_999 {
                all[n]
            } else {
                (f64::from(all[n] + all[n - 1] + all[n + 1]) / 3.0) as f32
            };
            for threads in [1, 3] {
                let got = percentile(&mut p, &v, [20, 30, 40], percent, threads);
                assert_eq!(got, right, "{percent}");
            }
        }
        // (a zero below 0 beside the others: the order of the C library)
        let v = [0.0, -0.0, 0.0, -0.0, 1.0, 2.0f32];
        let got = percentile(&mut p, &v, [1, 1, 6], 34.0, 1);
        assert_eq!(got.to_bits(), 0);
    }
}
