// SPDX-License-Identifier: Apache-2.0
//! The input's intensities put on the atlas's scale (`specs/freesurfer-mri-em-register.md` §4.3):
//! one number, the atlas's white matter mode over the input's white matter peak in a box around a
//! hemisphere's middle.

use larmorx_core::defects::FS_1385;
use larmorx_fs_core::maths::histo::Histogram;
use larmorx_fs_core::maths::{Output, Returned};
use larmorx_fs_core::mri::types;
use larmorx_fs_core::mri::volume::{Mri, Region};
use larmorx_fs_core::process::codes;
use larmorx_fs_core::{Process, Stop};
use rayon::prelude::*;

use super::cli::f;
use super::head::Head;
use super::model;
use crate::gca::Atlas;
use crate::names::label_name;

fn line(p: &mut Process, text: &str) {
    p.put_out(text.as_bytes());
    p.put_out(b"\n");
}

/// The input's scale (§4.3 items 1 to 6), one for each of its frames, its lines printed; the exit
/// status when there is no white matter peak. (`masked`: `mri_em_register` says so of the mask it makes.)
pub fn scale(
    p: &mut Process,
    atlas: &Atlas,
    likely: &[u32],
    input: &Mri,
    masked: bool,
) -> Result<Result<Vec<f32>, i32>, Stop> {
    let mut marks = super::program::Marks::new();
    // 1. the atlas's modes (the right hemisphere's labels for an atlas without the left)
    let left = atlas.flags & 0x20 == 0;
    let (white, gray) = if left { (2u16, 3u16) } else { (41, 42) };
    let n = atlas.ninputs;
    let mut whites = Vec::with_capacity(n);
    let (mut most, mut like) = (f32::NEG_INFINITY, 0);
    for r in 0..n {
        let (mean, w) = model::mean_and_mode_of(atlas, white, r);
        let mean = if left {
            mean
        } else {
            p.note(
                &FS_1385,
                "the right hemisphere's white matter mean printed (FreeSurfer's was never set)",
            );
            if p.mode().reproduce() { 0.0 } else { mean }
        };
        line(
            p,
            &format!(
                "resetting wm mean[{r}]: {} --> {}",
                f("%2.0f", mean),
                f("%2.0f", f64::from(w))
            ),
        );
        let (_, g) = model::mean_and_mode_of(atlas, gray, r);
        let shown = f("%2.0f", f64::from(g));
        line(p, &format!("resetting gm mean[{r}]: {shown} --> {shown}"));
        if (w - g) as f32 > most {
            (most, like) = ((w - g) as f32, r);
        }
        whites.push(w);
    }
    line(
        p,
        &format!("input volume #{} is the most T1-like", like + 1),
    );
    let parts = if n > 1 { split(p, input)? } else { Vec::new() };
    let part = |r: usize| if n > 1 { &parts[r] } else { input };
    marks.mark("  modes");
    // 2. the real-data threshold, from the smoothed input's histogram
    let extent = [input.geom.width, input.geom.height, input.geom.depth].map(|v| v.max(0) as usize);
    let smooth = smoothed(part(like), extent);
    let (lo, hi) = smooth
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
    let bins = p.nint(f64::from(hi - lo + 1.0));
    let mut h = match p.histo_init(None, bins, f64::from(lo), f64::from(hi))? {
        Returned::New(h) => h,
        _ => Histogram::new(bins),
    };
    count(&mut h, &smooth, lo);
    p.histo_clear_zero_bin(&mut h);
    let s = smooth_histogram(p, &mut h)?;
    let first = p.histo_find_first_peak(&s, 5, 0.1);
    let mut end = p.histo_find_end_of_peak(&s, first, 0.25);
    if end - first > 40 {
        end = p.histo_find_next_valley(&s, first);
        if end - first > 40 {
            end = first + 39;
        }
    }
    let threshold = s.bin(end).min(hi / 4.0);
    line(
        p,
        &format!(
            "using real data threshold={}",
            f("%2.1f", f64::from(threshold))
        ),
    );
    marks.mark("  histogram");
    // 3. the head's box, and the white matter's around a hemisphere's middle
    let head = Head {
        values: &smooth,
        extent,
        outside: input.outside_val as f32,
    }
    .find(threshold as i32, &mut |t| line(p, &t));
    let Some(head) = head else {
        p.errno = 0;
        p.error_printf(
            codes::BAD_PARM,
            b"MRIfindApproximateSkullBoundingBox failed: check input volume",
        );
        return Ok(Err(larmorx_fs_core::messages::exit_status(codes::BAD_PARM)));
    };
    let (first, last) = (head.first, head.last());
    line(
        p,
        &format!(
            "skull bounding box = ({}, {}, {}) --> ({}, {}, {})",
            first[0], first[1], first[2], last[0], last[1], last[2]
        ),
    );
    line(p, "finding center of left hemi white matter");
    let [n2, n41] = model::count_labels(atlas, likely, [2, 41]);
    let left_only = n2 > 2 * n41;
    let centre = [
        first[0]
            + if left_only {
                2 * head.extent[0] / 3
            } else {
                head.extent[0] / 3
            },
        first[1] + head.extent[1] / 3,
        first[2] + head.extent[2] / 2,
    ];
    line(
        p,
        &format!(
            "using ({}, {}, {}) as brain centroid of {}...",
            centre[0],
            centre[1],
            centre[2],
            label_name(if left_only { 2 } else { 41 })
        ),
    );
    let mut b = Region {
        dx: head.extent[0] / 4,
        dy: head.extent[1] / 4,
        dz: head.extent[2] / 4,
        ..Region::default()
    };
    (b.x, b.y, b.z) = (
        centre[0] - b.dx / 2,
        centre[1] - b.dy / 2,
        centre[2] - b.dz / 2,
    );
    // 4. the white matter's peak in the box, where the smoothed input reaches the threshold
    let mut scales = Vec::with_capacity(n);
    for (r, &w) in whites.iter().enumerate() {
        if masked {
            line(p, "MRImask(): AllowDiffGeom = 1");
        }
        line(
            p,
            &format!(
                "mean wm in atlas = {}, using box ({},{},{}) --> ({}, {},{}) to find MRI wm",
                f("%2.0f", f64::from(w)),
                b.x,
                b.y,
                b.z,
                b.x + b.dx - 1,
                b.y + b.dy - 1,
                b.z + b.dz - 1
            ),
        );
        let own = part(r);
        let inside = box_of(p, own, &smooth, threshold, &b)?;
        // (a box without two values: the error, and no input is scaled; the C library's last failure is a
        // density that became 0)
        p.errno = 34;
        let Returned::New(mut h) = p.mri_histogram_region(&inside, 0, None, &b)? else {
            return Ok(Ok(Vec::new()));
        };
        drop(inside);
        if n == 1 {
            for i in 0..h.nbins {
                if h.bin(i) <= threshold {
                    h.set_count(i, 0.0);
                }
            }
        }
        p.histo_clear_zero_bin(&mut h);
        if conformed(own) {
            p.histo_clear_bins(&mut h, Output::First, 0, 50)?;
            p.histo_clear_bins(&mut h, Output::First, 241, 255)?;
        }
        // (another input than the T1-like one: its highest peak; of several, once smoothed, the T1-like
        // one's too: observed)
        let find = |p: &mut Process, h: &Histogram, size: i32| {
            if r == like && (n == 1 || size == 14) {
                p.histo_find_last_peak(h, size, 0.15)
            } else {
                p.histo_find_highest_peak_in_region(h, 1, h.nbins)
            }
        };
        let peak = find(p, &h, 14);
        let shown = value_at(p, &h, peak, "WARNING");
        line(
            p,
            &format!("before smoothing, mri peak at {}", shown as i32),
        );
        let mut s = smooth_histogram(p, &mut h)?;
        let peak = find(p, &s, 7);
        let mut peak = value_at(p, &s, peak, "WARNING2");
        marks.mark("  peak");
        // 5. the fit's check
        let mut widest = 10.0;
        if let Some(v) = p
            .env
            .get("FS_HISTO_STD_THRESH")
            .map(larmorx_fs_core::clib::atof)
        {
            let given = f("%2.1f", v);
            line(
                p,
                &format!(
                    "FS_HISTO_STD_THRESH found in the environment resetting from 10 to {given}"
                ),
            );
            widest = v;
        }
        let fit = p.histo_robust_gaussian_fit(&mut s, 0.3)?;
        let (m, d) = (fit.offset.unwrap_or(0.0), fit.sigma.unwrap_or(0.0));
        line(
            p,
            &format!(
                "robust fit to distribution - {} +- {}",
                f("%2.0f", m),
                f("%2.1f", d)
            ),
        );
        let g = &own.geom;
        if g.xsize < 0.9 && g.ysize < 0.9 && g.zsize < 0.9 {
            widest *= 2.0;
        }
        if d > widest * m / f64::from(w) {
            line(p, "distribution too broad for accurate scaling - disabling");
            // (the bin nearest to the atlas's mode: an input that is darker, or of real numbers, still changes)
            let own = p.histo_find_bin(&s, w as f32);
            peak = value_at(p, &s, own, "WARNING2");
        }
        // 6. the scale
        if peak == 0.0 {
            line(
                p,
                "after smoothing, mri peak at 0, scaling input intensities by inf",
            );
            // (the C library's last failure: a density of the fit that became 0)
            p.errno = 34;
            p.error_printf(
                codes::BAD_PARM,
                b"GCAhistoScaleImageIntensities: could not find wm peak",
            );
            return Ok(Err(larmorx_fs_core::messages::exit_status(codes::BAD_PARM)));
        }
        let scale = w as f32 / peak;
        line(
            p,
            &format!(
                "after smoothing, mri peak at {}, scaling input intensities by {}",
                peak as i32,
                f("%2.3f", f64::from(scale))
            ),
        );
        scales.push(scale);
    }
    for (r, &scale) in scales.iter().enumerate() {
        line(
            p,
            &format!("scaling channel {r} by {}", f("%g", f64::from(scale))),
        );
    }
    Ok(Ok(scales))
}

/// A peak's bin value; 0 after the warning for a bin outside the histogram.
fn value_at(p: &mut Process, h: &Histogram, peak: i32, what: &str) -> f32 {
    if peak < 0 || peak >= h.nbins {
        line(
            p,
            &format!(
                "{what}: gca.c::GCAhistoScaleImageIntensities: h_mri->nbins={}, mri_peak={peak}",
                h.nbins
            ),
        );
        return 0.0;
    }
    // (a whole number, cut: observed with real values)
    h.bin(peak).trunc()
}

/// The histogram smoothed with a sigma of 2.
fn smooth_histogram(p: &mut Process, h: &mut Histogram) -> Result<Histogram, Stop> {
    Ok(match p.histo_smooth(h, Output::New, 2.0)? {
        Returned::New(s) => s,
        _ => h.clone(),
    })
}

/// Whether the volume is 256 voxels of 1 mm on every axis.
fn conformed(m: &Mri) -> bool {
    let g = &m.geom;
    [g.width, g.height, g.depth] == [256; 3]
        && [g.xsize, g.ysize, g.zsize].iter().all(|&s| s == 1.0)
}

/// Every value counted in the bin nearest to it (`nint((v - lo) / size)`, inside the histogram).
fn count(h: &mut Histogram, values: &[f32], lo: f32) {
    let (size, n) = (h.bin_size, h.nbins.max(1) as usize);
    let counts = values
        .par_chunks(1 << 18)
        .map(|part| {
            let mut c = vec![0u32; n];
            // (more than half of a head's volume is its smallest value)
            let mut least = 0;
            for &v in part {
                if v == lo {
                    least += 1;
                } else {
                    let q = (v - lo) / size;
                    c[((f64::from(q) + 0.5) as usize).min(n - 1)] += 1;
                }
            }
            c[0] += least;
            c
        })
        .reduce(
            || vec![0u32; n],
            |mut a, b| {
                a.iter_mut().zip(b).for_each(|(x, y)| *x += y);
                a
            },
        );
    for (b, &c) in counts.iter().enumerate() {
        // FreeSurfer counts by adding 1 in single precision, which stops at 2^24
        h.set_count(b as i32, c.min(1 << 24) as f32);
    }
}

/// One voxel's value as `f32`, from the bytes of a volume of any whole or real type.
fn voxel(bytes: &[u8], kind: i32, i: usize) -> f32 {
    let four = |i: usize| [bytes[i], bytes[i + 1], bytes[i + 2], bytes[i + 3]];
    match kind {
        types::UCHAR => f32::from(bytes[i]),
        types::SHORT => f32::from(i16::from_le_bytes([bytes[2 * i], bytes[2 * i + 1]])),
        types::USHRT => f32::from(u16::from_le_bytes([bytes[2 * i], bytes[2 * i + 1]])),
        types::INT => i32::from_le_bytes(four(4 * i)) as f32,
        _ => f32::from_le_bytes(four(4 * i)),
    }
}

/// Each frame of the volume as `f32` values.
pub fn frames(m: &Mri) -> Vec<Vec<f32>> {
    (0..m.nframes.max(1) as usize)
        .map(|k| frame_values(m, k))
        .collect()
}

/// A volume's frames as volumes of their own.
pub fn split(p: &mut Process, m: &Mri) -> Result<Vec<Mri>, Stop> {
    let g = &m.geom;
    let bytes = m.voxels.as_deref().unwrap_or(&[]);
    let one = bytes.len() / m.nframes.max(1) as usize;
    (0..m.nframes.max(1) as usize)
        .map(|k| {
            let mut out = p.mri_alloc_header(g.width, g.height, g.depth, m.kind, 1)?;
            out.geom = m.geom.clone();
            out.outside_val = m.outside_val;
            out.voxels = Some(bytes[k * one..(k + 1) * one].to_vec());
            Ok(out)
        })
        .collect()
}

/// A value added to a volume's bytes in its type: whole numbers rounded, a byte cut to 0..255.
pub fn store(to: &mut Vec<u8>, v: f32, kind: i32) {
    match kind {
        types::UCHAR => to.push(v.round().clamp(0.0, 255.0) as u8),
        types::SHORT => to.extend_from_slice(&(v.round() as i16).to_le_bytes()),
        types::USHRT => to.extend_from_slice(&(v.round() as u16).to_le_bytes()),
        types::INT => to.extend_from_slice(&(v.round() as i32).to_le_bytes()),
        _ => to.extend_from_slice(&v.to_le_bytes()),
    }
}

/// The volume's first frame as `f32` values.
pub fn values(m: &Mri) -> Vec<f32> {
    frame_values(m, 0)
}

/// One frame of the volume as `f32` values.
pub fn frame_values(m: &Mri, frame: usize) -> Vec<f32> {
    let n = (m.geom.width.max(0) as usize)
        * (m.geom.height.max(0) as usize)
        * (m.geom.depth.max(0) as usize);
    let bytes = m.voxels.as_deref().unwrap_or(&[]);
    let first = frame * n;
    let mut out = vec![0f32; n];
    out.par_chunks_mut(1 << 16).enumerate().for_each(|(k, o)| {
        for (i, v) in o.iter_mut().enumerate() {
            *v = voxel(bytes, m.kind, first + (k << 16) + i);
        }
    });
    out
}

/// The input smoothed by a mean of 5 voxels on every axis (`specs/freesurfer-filter.md` §11).
fn smoothed(m: &Mri, [w, h, d]: [usize; 3]) -> Vec<f32> {
    let plane = w * h;
    let mut out = vec![0f32; plane * d];
    if out.is_empty() {
        return out;
    }
    // how many voxels of a line its window holds at each place
    let held = |n: usize| -> Vec<u32> {
        (0..n)
            .map(|i| ((i + 3).min(n) - i.saturating_sub(2)) as u32)
            .collect()
    };
    let (cx, cy, cz) = (held(w), held(h), held(d));
    if m.kind == types::UCHAR {
        // whole numbers: a slice's sums along x and y once each, then five slices added
        let bytes = m.voxels.as_deref().unwrap_or(&[]);
        let mut slices = vec![0u16; plane * d];
        slices.par_chunks_mut(plane).enumerate().for_each_init(
            || vec![0u16; plane],
            |lines, (z, sums)| {
                let slice = &bytes[z * plane..(z + 1) * plane];
                for (row, out) in slice.chunks(w).zip(lines.chunks_mut(w)) {
                    out.fill(0);
                    for k in 0..5usize {
                        // the voxel k - 2 places away, where the line has one
                        let (from, to) = (k.saturating_sub(2), 2usize.saturating_sub(k));
                        if from >= w || to >= w {
                            continue;
                        }
                        let n = w - from.max(to);
                        for (o, &v) in out[to..to + n].iter_mut().zip(&row[from..from + n]) {
                            *o += u16::from(v);
                        }
                    }
                }
                for (y, out) in sums.chunks_mut(w).enumerate() {
                    for yy in y.saturating_sub(2)..(y + 3).min(h) {
                        for (o, &v) in out.iter_mut().zip(&lines[yy * w..(yy + 1) * w]) {
                            *o += v;
                        }
                    }
                }
            },
        );
        out.par_chunks_mut(plane).enumerate().for_each_init(
            || vec![0u16; w],
            |row, (z, out)| {
                for (y, out) in out.chunks_mut(w).enumerate() {
                    row.fill(0);
                    for zz in z.saturating_sub(2)..(z + 3).min(d) {
                        let at = zz * plane + y * w;
                        for (o, &v) in row.iter_mut().zip(&slices[at..at + w]) {
                            *o += v;
                        }
                    }
                    let n = cy[y] * cz[z];
                    for ((o, &v), &c) in out.iter_mut().zip(row.iter()).zip(&cx) {
                        *o = f32::from(v) / (n * c) as f32;
                    }
                }
            },
        );
        return out;
    }
    let v = values(m);
    out.par_chunks_mut(plane).enumerate().for_each(|(z, out)| {
        for (i, o) in out.iter_mut().enumerate() {
            let (x, y) = (i % w, i / w);
            let mut sum = 0f32;
            for zz in z.saturating_sub(2)..(z + 3).min(d) {
                for yy in y.saturating_sub(2)..(y + 3).min(h) {
                    let at = (zz * h + yy) * w;
                    for &t in &v[at + x.saturating_sub(2)..at + (x + 3).min(w)] {
                        sum += t;
                    }
                }
            }
            *o = sum / (cx[x] * cy[y] * cz[z]) as f32;
        }
    });
    out
}

/// The box around the voxels above `least` (`specs/freesurfer-mri.md` §17): its corner plus half its
/// extent, in whole numbers: the centre the output's file gives (§3.5).
pub fn middle(m: &Mri, least: u8) -> Option<[f32; 3]> {
    let [w, h, d] = [m.geom.width, m.geom.height, m.geom.depth].map(|v| v.max(0) as usize);
    if m.kind != types::UCHAR || w * h * d == 0 {
        return None;
    }
    let bytes = &m.voxels.as_deref()?[..w * h * d];
    let none = [(usize::MAX, 0usize); 3];
    let join = |a: [(usize, usize); 3], b: [(usize, usize); 3]| {
        [0, 1, 2].map(|i| (a[i].0.min(b[i].0), a[i].1.max(b[i].1)))
    };
    let found = bytes
        .par_chunks(w * h)
        .enumerate()
        .map(|(z, slice)| {
            let mut b = none;
            for (y, row) in slice.chunks(w).enumerate() {
                if row.iter().fold(0u8, |a, &v| a.max(v)) <= least {
                    continue;
                }
                let first = row.iter().position(|&v| v > least).unwrap_or(0);
                let last = row.iter().rposition(|&v| v > least).unwrap_or(0);
                b = join(b, [(first, last), (y, y), (z, z)]);
            }
            b
        })
        .reduce(|| none, join);
    if found[0].0 == usize::MAX {
        return None;
    }
    Some(found.map(|(a, b)| (a + (b - a).div_ceil(2)) as f32))
}

/// The input's voxels in the box `b` where the smoothed input is at least `threshold`, 0 elsewhere,
/// in a volume of the input's extent and type.
fn box_of(
    p: &mut Process,
    m: &Mri,
    smooth: &[f32],
    threshold: f32,
    b: &Region,
) -> Result<Mri, Stop> {
    let g = &m.geom;
    let mut out = p.mri_alloc(g.width, g.height, g.depth, m.kind, 1, true)?;
    out.geom.fname.clone_from(&m.geom.fname);
    let size = m.bytes_per_vox as usize;
    let (Some(to), Some(from)) = (out.voxels.as_deref_mut(), m.voxels.as_deref()) else {
        return Ok(out);
    };
    let range = |o: i32, n: i32, e: i32| o.clamp(0, e) as usize..(o + n).clamp(0, e) as usize;
    for z in range(b.z, b.dz, g.depth) {
        for y in range(b.y, b.dy, g.height) {
            let row = (z * g.height as usize + y) * g.width as usize;
            for x in range(b.x, b.dx, g.width) {
                let i = row + x;
                if smooth[i] >= threshold {
                    to[i * size..(i + 1) * size].copy_from_slice(&from[i * size..(i + 1) * size]);
                }
            }
        }
    }
    Ok(out)
}

/// `-b`: the volume convolved with a Gaussian of `sigma` voxels, stored in its own type.
pub fn blur(m: &mut Mri, sigma: f64) {
    let extent = [m.geom.width, m.geom.height, m.geom.depth].map(|v| v.max(0) as usize);
    let mut v = frames(m).concat();
    crate::image::blur_in_type(&mut v, extent, m.nframes.max(1) as usize, sigma, m.kind);
    let bytes: Vec<u8> = match m.kind {
        types::UCHAR => v.iter().map(|&v| v as u8).collect(),
        types::SHORT => v.iter().flat_map(|&v| (v as i16).to_le_bytes()).collect(),
        types::USHRT => v.iter().flat_map(|&v| (v as u16).to_le_bytes()).collect(),
        types::INT => v.iter().flat_map(|&v| (v as i32).to_le_bytes()).collect(),
        types::FLOAT => v.iter().flat_map(|v| v.to_le_bytes()).collect(),
        _ => return,
    };
    m.voxels = Some(bytes);
}

/// Every voxel times `scale` in the volume's own type (§4.3 item 7): a byte's product cut to 0..255
/// and truncated, other whole numbers rounded.
pub fn multiply(m: &mut Mri, scales: &[f32]) {
    let (kind, frames) = (m.kind, m.nframes.max(1) as usize);
    let Some(v) = m.voxels.as_deref_mut() else {
        return;
    };
    let one = (v.len() / frames).max(1);
    for (v, &scale) in v.chunks_mut(one).zip(scales) {
        if scale != 1.0 {
            multiply_by(v, scale, kind);
        }
    }
}

fn multiply_by(v: &mut [u8], scale: f32, kind: i32) {
    match kind {
        types::UCHAR => {
            let table: Vec<u8> = (0..256)
                .map(|v| (v as f32 * scale).clamp(0.0, 255.0) as u8)
                .collect();
            v.par_chunks_mut(1 << 16)
                .for_each(|c| c.iter_mut().for_each(|v| *v = table[usize::from(*v)]));
        }
        types::SHORT => v.as_chunks_mut::<2>().0.iter_mut().for_each(|c| {
            *c = ((f32::from(i16::from_le_bytes(*c)) * scale).round() as i16).to_le_bytes();
        }),
        types::USHRT => v.as_chunks_mut::<2>().0.iter_mut().for_each(|c| {
            *c = ((f32::from(u16::from_le_bytes(*c)) * scale).round() as u16).to_le_bytes();
        }),
        types::INT => v.as_chunks_mut::<4>().0.iter_mut().for_each(|c| {
            *c = ((i32::from_le_bytes(*c) as f32 * scale).round() as i32).to_le_bytes();
        }),
        _ => v
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .for_each(|c| *c = (f32::from_le_bytes(*c) * scale).to_le_bytes()),
    }
}
