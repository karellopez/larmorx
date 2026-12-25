// SPDX-License-Identifier: Apache-2.0
//! The template's voxels out of the inputs' (`specs/mri_robust_template.md` §4.6).

use larmorx_core::defects::FS_1095;
use larmorx_fs_core::mri::{Mri, types};
use larmorx_fs_core::{Process, Stop};

use crate::robust::matrices::{complain, end, say};
use crate::robust::solver::location;
use crate::voxels::{Reading, Values, encode, like, store};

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
    let mut from = Vec::with_capacity(images.len());
    for m in images {
        from.push(Reading::of(p, m, 0)?);
    }
    let n = images.len();
    let kind = to.kind;
    let rows = |rows: &mut Vec<Vec<f32>>, k: usize, count: usize| {
        rows.resize(n, Vec::new());
        for (row, from) in rows.iter_mut().zip(&from) {
            row.resize(count, 0.0);
            from.read(k, row);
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
        _ => {
            p.note(&FS_1095, "an error");
            let what = "mri_robust_template: --average 3 is not there yet";
            return Err(end(p, what));
        }
    }
    Ok(to)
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
