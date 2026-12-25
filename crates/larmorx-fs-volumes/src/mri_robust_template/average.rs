// SPDX-License-Identifier: Apache-2.0
//! The template's voxels out of the inputs' (`specs/mri_robust_template.md` §4.6).

use larmorx_core::defects::{FS_1095, FS_1841};
use larmorx_fs_core::mri::{Mri, types};
use larmorx_fs_core::process::codes;
use larmorx_fs_core::{Process, Stop};

use crate::robust::matrices::{complain, end, say};
use crate::robust::select::deviation;
use crate::robust::solver::{RANK_DEFICIENT, location};
use crate::voxels::{Reading, Values, encode, in_pieces, like, store};

/// The voxels of a piece of the work.
const PIECE: usize = 1 << 12;

/// `averageSet`: the mean, the median or a robust mean of the images at every voxel.
pub(super) fn average(
    p: &mut Process,
    images: &[Mri],
    method: i32,
    saturation: f64,
    threads: usize,
) -> Result<Mri, Stop> {
    let how = match method {
        0 => "    using mean",
        1 => " using median ",
        2 => "    using tukey biweight",
        3 => "    using tukey biweight (alltoghether)",
        _ => {
            complain(p, &format!(" averageSet  method {method} unknown"));
            return Err(Stop::Exit(1));
        }
    };
    say(p, how);
    let mut to = like(p, &images[0], images[0].kind, 1)?;
    to.outside_val = images[0].outside_val;
    // (images on other grids, which only FreeSurfer averages: `--iscaleonly`, FS-1846)
    let extent = |m: &Mri| [m.geom.width, m.geom.height, m.geom.depth];
    let unlike = images.iter().any(|m| extent(m) != extent(&images[0]));
    if unlike && method == 0 {
        return begun_again(p, images);
    }
    let mut taken = Vec::new();
    for m in images.iter().filter(|m| extent(m) != extent(&images[0])) {
        taken.push(by_numbers(p, m, &images[0])?);
    }
    let mut others = taken.iter();
    let mut from = Vec::with_capacity(images.len());
    for m in images {
        let m = if extent(m) == extent(&images[0]) {
            m
        } else {
            others.next().unwrap_or(m)
        };
        from.push(Reading::of(p, m, 0)?);
    }
    let n = images.len();
    let kind = to.kind;
    let rows = |rows: &mut Vec<Vec<f32>>, k: usize, count: usize| {
        rows.resize(n, Vec::new());
        for (row, from) in rows.iter_mut().zip(&from) {
            row.resize(count, 0.0);
            if from.count() >= k + count {
                from.read(k, row);
            }
        }
    };
    match method {
        0 => {
            store(p, &mut to, 0, (threads, PIECE), Vec::new, |all, k, to| {
                rows(all, k, to.len());
                for (i, to) in to.iter_mut().enumerate() {
                    // (after each image the mean so far is a voxel of the volume)
                    let mut mean = 0f32;
                    for (j, row) in all.iter().enumerate() {
                        let j = j as f64;
                        let v = (f64::from(mean) * j + f64::from(row[i])) / (j + 1.0);
                        mean = as_voxel(kind, v as f32);
                    }
                    *to = mean;
                }
            })?;
            to.dof = images[0].dof + n as i32;
        }
        1 => store(p, &mut to, 0, (threads, PIECE), Vec::new, |all, k, to| {
            rows(all, k, to.len());
            medians(all, to);
        })?,
        2 => {
            let g = &to.geom;
            let (w, h) = (g.width as usize, g.height as usize);
            let mut one = Vec::with_capacity(n);
            for k in 0..to.vox_per_vol as usize {
                one.clear();
                one.extend(from.iter().map(|f| f.at(k)));
                let v = location(
                    p,
                    &mut one,
                    if saturation > 0.0 { saturation } else { 4.685 },
                );
                let [x, y, z] = [k % w, k / w % h, k / w / h].map(|n| n as i32);
                p.mri_set_vox_val(&mut to, x, y, z, 0, v, 0)?;
            }
        }
        _ if p.mode().reproduce() => {
            // (FreeSurfer's system holds zeros only, and so does its solution)
            let count = to.vox_per_vol;
            if count > 2048 {
                p.note(&FS_1095, "an error");
                let what = format!(
                    "mri_robust_template: --average 3 of {count} voxels (FreeSurfer's matrix fits in no memory)"
                );
                return Err(end(p, &what));
            }
            p.note(&FS_1841, "FreeSurfer's template of zeros");
            complain(p, &format!("{RANK_DEFICIENT}{count}"));
        }
        _ => {
            p.note(&FS_1841, "the robust mean of all voxels");
            together(p, &mut to, &from, saturation, threads)?;
        }
    }
    Ok(to)
}

/// FreeSurfer's running mean of images of several extents: at one that is not like the mean so far the mean is
/// lost, and begins again from 0 with the next image, as if it held all those before.
fn begun_again(p: &mut Process, images: &[Mri]) -> Result<Mri, Stop> {
    let extent = |m: &Mri| [m.geom.width, m.geom.height, m.geom.depth];
    let mut mean: Option<Mri> = None;
    for (j, m) in (0..).zip(images) {
        let mut to = match mean.take() {
            Some(to) if extent(&to) != extent(m) => {
                let what = b"MRIaverage: incompatible volume dimensions";
                p.error_printf(codes::UNSUPPORTED, what);
                continue;
            }
            Some(to) => to,
            None => like(p, m, m.kind, 1)?,
        };
        let [w, h, d] = extent(m);
        for z in 0..d {
            for y in 0..h {
                for x in 0..w {
                    let v = p.mri_get_vox_val(m, x, y, z, 0, 0)?;
                    let so_far = f64::from(p.mri_get_vox_val(&to, x, y, z, 0, 0)?);
                    let j = f64::from(j);
                    let v = ((so_far * j + f64::from(v)) / (j + 1.0)) as f32;
                    p.mri_set_vox_val(&mut to, x, y, z, 0, v, 0)?;
                }
            }
        }
        to.dof += 1;
        mean = Some(to);
    }
    let what =
        "mri_robust_template: the last input is not like the others (FreeSurfer crashes here)";
    match mean {
        Some(to) => Ok(to),
        None => Err(end(p, what)),
    }
}

/// The voxels of an image by their numbers as another image counts them (past its end FreeSurfer reads whatever
/// is there).
fn by_numbers(p: &mut Process, m: &Mri, first: &Mri) -> Result<Mri, Stop> {
    let mut to = like(p, first, m.kind, 1)?;
    let (g, own) = (&first.geom, &m.geom);
    let (w, h, d) = (own.width, own.height, own.depth);
    for z in 0..g.depth {
        for y in 0..g.height {
            for x in 0..g.width {
                let k = x + w * (y + h * z);
                if k < w * h * d {
                    let v = p.mri_get_vox_val(m, k % w, k / w % h, k / w / h, 0, 0)?;
                    p.mri_set_vox_val(&mut to, x, y, z, 0, v, 0)?;
                }
            }
        }
    }
    Ok(to)
}

/// One robust regression for every voxel of the template: the residuals of all voxels say together how large
/// an outlier's is.
fn together(
    p: &mut Process,
    to: &mut Mri,
    from: &[Reading],
    saturation: f64,
    threads: usize,
) -> Result<(), Stop> {
    let limit = if saturation > 0.0 { saturation } else { 4.685 };
    let (n, count) = (from.len(), to.vox_per_vol as usize);
    let mut values = vec![0f32; n * count];
    for (from, values) in from.iter().zip(values.chunks_exact_mut(count)) {
        in_pieces(threads, values, |k, piece| from.read(k, piece));
    }
    let mut residuals = values.clone();
    let mut best = vec![0f32; count];
    let mut last = f64::INFINITY;
    for _ in 0..20 {
        let sigma = f64::from(deviation(&residuals, 1.4826, threads));
        let weight = |r: f32| {
            let part = f64::from(r) / sigma / limit;
            let root = if part.abs() >= 1.0 {
                0.0
            } else {
                1.0 - part * part
            };
            if sigma < 2e-12 { 1.0 } else { root * root }
        };
        let mut next = best.clone();
        let (mut errors, mut weights) = (0f64, 0f64);
        for (k, next) in next.iter_mut().enumerate() {
            let (mut sum, mut all) = (0f64, 0f64);
            for i in 0..n {
                let w = weight(residuals[i * count + k]);
                sum += w * f64::from(values[i * count + k]);
                all += w;
            }
            // (a voxel whose every value is an outlier stays as it was)
            if all > 0.0 {
                *next = (sum / all) as f32;
            }
            for i in 0..n {
                let w = weight(residuals[i * count + k]);
                let r = f64::from(values[i * count + k] - *next);
                errors += r * r * w;
                weights += w;
            }
        }
        let error = errors / weights;
        if error > last {
            break;
        }
        best = next;
        for (r, v) in residuals
            .chunks_exact_mut(count)
            .zip(values.chunks_exact(count))
        {
            for ((r, v), b) in r.iter_mut().zip(v).zip(&best) {
                *r = v - b;
            }
        }
        if error >= last || error.is_nan() || error <= 2e-12 {
            break;
        }
        last = error;
    }
    store(
        p,
        to,
        0,
        (threads, PIECE),
        || (),
        |(), k, piece| {
            piece.copy_from_slice(&best[k..k + piece.len()]);
        },
    )
}

/// A number as a volume's voxel keeps it.
fn as_voxel(kind: i32, v: f32) -> f32 {
    if kind == types::FLOAT {
        return v;
    }
    let Some(bytes) = encode(kind, v) else {
        return v;
    };
    let mut to = [0f32];
    Values::from_bytes(kind, &bytes).read(0, &mut to);
    to[0]
}

/// The median of every place of some rows.
fn medians(rows: &[Vec<f32>], to: &mut [f32]) {
    let mean = |a: f32, b: f32| (0.5 * f64::from(a + b)) as f32;
    let less = |a: f32, b: f32| if b < a { b } else { a };
    let more = |a: f32, b: f32| if b > a { b } else { a };
    match rows {
        [a, b] => {
            for ((to, a), b) in to.iter_mut().zip(a).zip(b) {
                *to = mean(*a, *b);
            }
        }
        [a, b, c] => {
            for (((to, a), b), c) in to.iter_mut().zip(a).zip(b).zip(c) {
                *to = more(less(*a, *b), less(more(*a, *b), *c));
            }
        }
        _ => {
            let n = rows.len();
            let mut one = vec![0f32; n];
            for (i, to) in to.iter_mut().enumerate() {
                one.iter_mut().zip(rows).for_each(|(v, row)| *v = row[i]);
                one.sort_unstable_by(f32::total_cmp);
                *to = if n % 2 == 1 {
                    one[n / 2]
                } else {
                    mean(one[n / 2 - 1], one[n / 2])
                };
            }
        }
    }
}
