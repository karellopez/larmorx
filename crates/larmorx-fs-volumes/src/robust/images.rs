// SPDX-License-Identifier: Apache-2.0
//! What the registration does with whole images (`specs/freesurfer-robust.md` §2): scaling, halving,
//! the suspected background, the grid that covers an image, the map of an image onto a grid.

use larmorx_core::defects::{FS_12, FS_1848};
use larmorx_fs_core::maths::Returned;
use larmorx_fs_core::mri::{Mri, types};
use larmorx_fs_core::process::codes;
use larmorx_fs_core::volume::sample::sample_type;
use larmorx_fs_core::volume::{Dst, VolOut};
use larmorx_fs_core::{Process, Stop};
use rayon::prelude::*;

use super::matrices::{M4, to_matrix};
use crate::regrid;
use crate::voxels::Reading;

/// The weights of a halving's blur.
const HALVING: [f32; 5] = [0.0625, 0.25, 0.375, 0.25, 0.0625];

/// `MRIvalscale(m, m, s, b)`: `(v - b) s`, stored by its own rules for each type.
pub fn scale(p: &mut Process, m: &mut Mri, s: f64, b: f64, threads: usize) -> Result<(), Stop> {
    let kind = m.kind;
    let (size, count) = (m.bytes_per_vox as usize, m.vox_total as usize);
    let known = [types::FLOAT, types::SHORT, types::USHRT, types::UCHAR];
    let wide = kind == types::INT;
    if wide {
        let how = if p.mode().reproduce() {
            "not scaled"
        } else {
            "scaled"
        };
        p.note(&FS_1848, how);
    }
    if !known.contains(&kind) && !(wide && !p.mode().reproduce()) {
        p.error_printf(
            codes::UNSUPPORTED,
            format!("MRIvalScale: unsupported type {kind}").as_bytes(),
        );
        return Ok(());
    }
    let Some(bytes) = m
        .voxels
        .as_deref_mut()
        .and_then(|v| v.get_mut(..count * size))
    else {
        return Ok(());
    };
    let b0 = b;
    let value = |v: f32| (f64::from((f64::from(v) - b) as f32) * s) as f32;
    // `nint`; a number that no `int` holds
    let whole = |v: f32| {
        let v = f64::from(v);
        (v + 0.5f64.copysign(v)) as i32
    };
    let clip = |v: f32, low: f32, high: f32| {
        let v = if v < low { low } else { v };
        if v > high { high } else { v }
    };
    let odd = std::sync::atomic::AtomicBool::new(false);
    let note = |v: f32| {
        if v.is_nan() || v.abs() >= 2e9 {
            odd.store(true, std::sync::atomic::Ordering::Relaxed);
        }
    };
    let one = |piece: &mut [u8]| match kind {
        types::FLOAT => {
            for b in piece.as_chunks_mut::<4>().0 {
                *b = value(f32::from_le_bytes(*b)).to_le_bytes();
            }
        }
        types::SHORT => {
            for b in piece.as_chunks_mut::<2>().0 {
                let v = clip(value(f32::from(i16::from_le_bytes(*b))), -32768.0, 32767.0);
                note(v);
                *b = (whole(v) as i16).to_le_bytes();
            }
        }
        types::INT => {
            for b in piece.as_chunks_mut::<4>().0 {
                let v = (f64::from(i32::from_le_bytes(*b)) - b0) * s;
                *b = (v.round() as i32).to_le_bytes();
            }
        }
        types::USHRT => {
            for b in piece.as_chunks_mut::<2>().0 {
                let v = clip(value(f32::from(u16::from_le_bytes(*b))), 0.0, 65535.0);
                note(v);
                *b = (whole(v) as u16).to_le_bytes();
            }
        }
        _ => {
            for b in piece {
                let v = value(f32::from(*b));
                let v = if v > 255.0 { 255.0 } else { v };
                note(v);
                // (a number below 0 comes round from above)
                *b = whole(v) as u8;
            }
        }
    };
    crate::segmentation::parallel(threads, || {
        bytes.par_chunks_mut(1 << 16).for_each(one);
    });
    if odd.into_inner() {
        p.note(&FS_12, "a scaled voxel outside the range of integers");
    }
    Ok(())
}

/// ... into an image of its own: one of a type that is not scaled is an image of zeros (FS-1848).
pub fn scaled(p: &mut Process, m: &mut Mri, s: f64, threads: usize) -> Result<(), Stop> {
    scale(p, m, s, 0.0, threads)?;
    if m.kind == types::INT
        && p.mode().reproduce()
        && let Some(v) = m.voxels.as_deref_mut()
    {
        v.fill(0);
    }
    Ok(())
}

/// A volume of one row that holds a kernel.
fn kernel(p: &mut Process, taps: &[f32]) -> Result<Mri, Stop> {
    let mut k = p.mri_alloc(taps.len() as i32, 1, 1, types::FLOAT, 1, true)?;
    let bytes: Vec<u8> = taps.iter().flat_map(|v| v.to_le_bytes()).collect();
    if let Some(v) = k.voxels.as_deref_mut() {
        v[..bytes.len()].copy_from_slice(&bytes);
    }
    Ok(k)
}

/// The next level of a pyramid: blurred, then halved.
pub fn halved(p: &mut Process, m: &mut Mri, threads: usize) -> Result<Mri, Stop> {
    let mut smooth = blurred(p, m, threads)?;
    let mut half = crate::spline::halved(p, &mut smooth, threads)?;
    half.outside_val = m.outside_val;
    Ok(half)
}

/// An image under the pyramid's blur.
pub fn blurred(p: &mut Process, m: &mut Mri, threads: usize) -> Result<Mri, Stop> {
    let k = kernel(p, &HALVING)?;
    match p.mri_convolve_gaussian(m, Dst::New, &k, threads)? {
        VolOut::New(smooth) => Ok(smooth),
        _ => Err(Stop::Exit(1)),
    }
}

/// `subSample(m, NULL, true, 0)`: one voxel of every eight, drawn by FreeSurfer's fixed numbers.
pub fn subsampled(p: &mut Process, m: &Mri) -> Result<Mri, Stop> {
    let g = &m.geom;
    let half = [
        g.width / 2,
        g.height / 2,
        if g.depth == 1 { 1 } else { g.depth / 2 },
    ];
    let [w, h, d] = half;
    let mut to = p.mri_alloc_sequence(w, h, d, m.kind, m.nframes)?;
    p.mri_copy_header(m, Some(&mut to))?;
    let draws = if d > 1 { 3 } else { 2 };
    let mut k = 0;
    for z in 0..d {
        for y in 0..h {
            for x in 0..w {
                let next = |i: usize| super::step::drawn(k + i) as i32;
                let dz = if draws > 2 { next(2) } else { 0 };
                let (dx, dy) = (next(0), next(1));
                k = (k + draws) % 101;
                for f in 0..m.nframes {
                    let v = p.mri_get_vox_val(m, 2 * x + dx, 2 * y + dy, 2 * z + dz, f, 0)?;
                    p.mri_set_vox_val(&mut to, x, y, z, f, v, 0)?;
                }
            }
        }
    }
    let twice = |v: f32| v * 2.0;
    to.imnr0 = m.imnr0;
    to.imnr1 = m.imnr0 + d - 1;
    [to.geom.xsize, to.geom.ysize, to.geom.zsize] = [g.xsize, g.ysize, g.zsize].map(twice);
    (to.thick, to.ps) = (twice(m.thick), twice(m.ps));
    let middle = [g.width, g.height, g.depth].map(|n| f64::from((n / 2) as f32 + 0.5));
    let to_ras = p.extract_i_to_r(g)?;
    to.geom.c = [1, 2, 3].map(|r| {
        let row = [1, 2, 3, 4].map(|c| to_ras.at(r, c));
        let [x, y, z] = middle.map(|v| v as f32);
        0.0 + x * row[0] + y * row[1] + z * row[2] + row[3]
    });
    p.reinit_cache(&mut to.geom)?;
    Ok(to)
}

/// `getBackground(m)`: the darkest or the brightest value, whichever more voxels have.
pub fn background(p: &mut Process, m: &Mri, threads: usize) -> Result<f32, Stop> {
    let from = Reading::of(p, m, 0)?;
    let count = m.vox_per_vol as usize;
    let first = from.at(0);
    const PIECE: usize = 1 << 14;
    let pieces = count.div_ceil(PIECE);
    let read = |k: usize, to: &mut Vec<f32>| {
        to.resize(PIECE.min(count - k * PIECE), 0.0);
        from.read(k * PIECE, to);
    };
    Ok(crate::segmentation::parallel(threads, || {
        let ends = (0..pieces)
            .into_par_iter()
            .map_init(Vec::new, |row, k| {
                read(k, row);
                row.iter().fold((first, first), |(low, high), &v| {
                    let high = if v > high { v } else { high };
                    (if v < low { v } else { low }, high)
                })
            })
            .reduce(
                || (first, first),
                |a, b| {
                    let low = if b.0 < a.0 { b.0 } else { a.0 };
                    (low, if b.1 > a.1 { b.1 } else { a.1 })
                },
            );
        let (low, high) = ends;
        let near = (f64::from(high - low) / 255.0) as f32;
        let (dark, bright) = (0..pieces)
            .into_par_iter()
            .map_init(Vec::new, |row, k| {
                read(k, row);
                row.iter().fold((0usize, 0usize), |(d, b), &v| {
                    (
                        d + usize::from(v - low < near),
                        b + usize::from(high - v < near),
                    )
                })
            })
            .reduce(|| (0, 0), |a, b| (a.0 + b.0, a.1 + b.1));
        if dark > bright { low } else { high }
    }))
}

/// `findRightSize(m, size, false)`: the voxels of so many millimetres that cover an image.
pub fn covering(p: &mut Process, m: &Mri, size: f32) -> [i32; 3] {
    let g = &m.geom;
    let size = f64::from(size);
    let sides = [(g.xsize, g.width), (g.ysize, g.height), (g.zsize, g.depth)];
    let mut to = sides.map(|(side, n)| {
        let length = f64::from(side).abs() * f64::from(n);
        crate::input::to_int(p, (length / size - 0.0001).ceil())
    });
    if g.depth == 1 {
        to[2] = 1;
    }
    to
}

/// `MRIlinearTransform(m, .., by)` onto a grid of the extent of `grid`, in the image's type, with its
/// outside value; the memory of `into` is taken where it fits.
pub fn mapped(
    p: &mut Process,
    m: &mut Mri,
    grid: &Mri,
    by: &M4,
    into: Option<Mri>,
    threads: usize,
) -> Result<Mri, Stop> {
    let g = &grid.geom;
    let extent = [g.width, g.height, g.depth];
    let fits = |v: &Mri| {
        let g = &v.geom;
        v.kind == m.kind && [g.width, g.height, g.depth] == extent && v.nframes == m.nframes
    };
    let mut to = match into.filter(fits) {
        Some(to) => to,
        None => {
            let [w, h, d] = extent;
            let mut to = p.mri_alloc_sequence(w, h, d, m.kind, m.nframes)?;
            p.mri_copy_header(grid, Some(&mut to))?;
            to
        }
    };
    to.outside_val = m.outside_val;
    let by = to_matrix(by);
    regrid::moved(p, m, &mut to, Some(&by), sample_type::TRILINEAR, threads)?;
    Ok(to)
}

/// A volume's header alone.
pub fn kept_header(p: &mut Process, m: &Mri) -> Result<Mri, Stop> {
    match p.mri_copy_header(m, None)? {
        Returned::New(m) => Ok(m),
        _ => Err(Stop::Exit(1)),
    }
}
