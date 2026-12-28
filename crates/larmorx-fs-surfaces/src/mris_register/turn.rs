// SPDX-License-Identifier: Apache-2.0
//! The first rotation (`specs/mris_register.md` §4c): the angles that bring the whole sphere's folds nearest to the average ones, looked for
//! on a grid, coarse first, then finer around the best.

use std::cmp::Ordering;
use std::collections::HashMap;
use std::time::Instant;

use larmorx_core::defects::{FS_1583, FS_1769};
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::map::Target;
use larmorx_fs_surf::shape::Shape;

use super::held::Labels;
use super::told;
use crate::mris_inflate::text;
use crate::mris_sphere::literal::Unfolding;

/// The grid of angles.
struct Grid {
    /// The places, a power of two: the first is the lowest angle, the highest is none of them.
    n: i32,
    step: f32,
}

impl Grid {
    fn new(least: f32, largest: f32) -> Grid {
        let mut n = 1;
        while n < 1 << 20 && largest / n as f32 > least {
            n *= 2;
        }
        Grid {
            n,
            step: largest / n as f32,
        }
    }

    fn angle(&self, i: i32) -> f32 {
        (i - self.n / 2) as f32 * self.step
    }
}

/// The angles about z, y and x that make the sum of the differences least, and that sum.
pub(super) fn find(
    p: &mut Process,
    s: &Shape,
    target: &Target,
    own: &[f32],
    [least, largest]: [f32; 2],
    angles: i32,
    labels: &Labels,
) -> Result<([f32; 3], f64), Stop> {
    let radians = |a: f32| (f64::from(a) * std::f64::consts::PI / 180.0) as f32;
    let grid = Grid::new(radians(least), radians(largest));
    // (the vertices there are, on the sphere, in the file's order)
    let mut at = Vec::with_capacity(s.vertices());
    let mut there = Vec::with_capacity(s.vertices());
    for v in s.in_file_order().filter(|&v| !s.is_ripped(v)) {
        let [x, y, z, _] = s.at[v];
        let by = (100.0 / f64::from((x * x + y * y + z * z).sqrt())) as f32;
        at.push([x * by, y * by, z * by]);
        there.push(own[v]);
    }
    let mut stride = (grid.n + angles - 1) / angles.max(1) - 1;
    if stride < 1 {
        p.note(
            &FS_1583,
            "a step of 1 across the grid of angles (FreeSurfer's search never ends)",
        );
        stride = 1;
    }
    let mut known: HashMap<[i32; 3], f64> = HashMap::new();
    let mut best = [grid.n / 2; 3];
    let mut lowest: Option<f64> = None;
    loop {
        let centre = best;
        let line = |k: usize| -> Vec<i32> {
            (0..=angles)
                .map(|j| centre[k] + stride * (j - angles / 2))
                .filter(|i| (0..grid.n).contains(i))
                .collect()
        };
        let mut moved = false;
        for &g in &line(2) {
            for &b in &line(1) {
                let new: Vec<i32> = line(0)
                    .into_iter()
                    .filter(|&a| !known.contains_key(&[a, b, g]))
                    .collect();
                let turns: Vec<f32> = new.iter().map(|&a| grid.angle(a)).collect();
                let about = [grid.angle(b), grid.angle(g)];
                let mut sums = target.turned_errors(p, &at, &there, about, &turns, s.threads);
                if labels.any() {
                    let more = labels.errors_turned(p, s, about, &turns)?;
                    sums.iter_mut()
                        .zip(more)
                        .for_each(|(sum, more)| *sum += more);
                }
                for (&a, e) in new.iter().zip(sums) {
                    known.insert([a, b, g], e);
                    let here = [a, b, g];
                    let near = (0..3).all(|k| (here[k] - best[k]).abs() <= stride * angles / 3);
                    let better = match lowest {
                        None => near,
                        // (no number is as good as any)
                        Some(l) if near => l.partial_cmp(&e) != Some(Ordering::Less),
                        Some(l) => l > e,
                    };
                    if better {
                        (best, lowest, moved) = (here, Some(e), true);
                    }
                }
            }
        }
        if !moved {
            if stride == 1 {
                break;
            }
            stride /= 2;
        }
    }
    Ok((best.map(|i| grid.angle(i)), lowest.unwrap_or(-1.0)))
}

/// The angles from `from` on, `step` apart, up to `to`.
fn line(from: f64, to: f64, step: f64) -> Vec<f64> {
    let mut line = Vec::new();
    let mut a = from;
    while a <= to {
        line.push(a);
        a += step;
    }
    line
}

/// The surface turned by the best of all angles between `-d` and `d` about z, y and x, for `d` the largest angle, its half and so on to the
/// least, each time only when that makes the error of the several fields less; how often it was turned.
pub(super) fn by_halves(
    p: &mut Process,
    u: &mut Unfolding,
    [least, largest]: [f32; 2],
    angles: i32,
) -> Result<i32, Stop> {
    // (the largest angle is a float: whether the last of a row of angles is looked at hangs on its last bit)
    let radians = |a: f32| f64::from((f64::from(a) * std::f64::consts::PI / 180.0) as f32);
    let error = |p: &mut Process, u: &Unfolding| -> Result<f64, Stop> {
        let s = &u.run.shape;
        let f = u.run.fitting.as_ref().expect("the fields");
        Ok(f.error_of_parts(p, s))
    };
    let mut turned = 0;
    let mut d = radians(largest);
    while d >= radians(least) {
        let at = u.run.shape.at.clone();
        let mut best = ([0f32; 3], error(p, u)?);
        told::begins(p, d, best.1);
        let line = line(-d, d, 2.0 * d / f64::from(angles));
        let line: Vec<f32> = line.into_iter().map(|a| a as f32).collect();
        for &a in &line {
            for &b in &line {
                told::looks(p, [a, b, -d as f32], best.0, best.1);
                for &g in &line {
                    u.run.shape.rotate(p, a, b, g);
                    let e = error(p, u)?;
                    u.run.shape.at.clone_from(&at);
                    if e < best.1 {
                        best = ([a, b, g], e);
                    }
                }
            }
        }
        if best.0 != [0.0; 3] {
            let [a, b, g] = best.0;
            u.run.shape.rotate(p, a, b, g);
            told::turned(p, u, best.0, best.1);
            turned += 1;
        }
        d /= 2.0;
    }
    Ok(turned)
}

/// The older search for the first rotation (`FREESURFER_MRISrigidBodyAlignGlobal_useOld`, `specs/mris_register.md` §4c): around the best
/// angles so far, by the largest angle, its half and so on to the least. The angles about z, y and x and their error.
pub(super) fn older(
    p: &mut Process,
    u: &mut Unfolding,
    [least, largest]: [f32; 2],
    angles: i32,
    began: Instant,
) -> Result<([f64; 3], f64), Stop> {
    // (the largest angle is a float: whether the last of a row of angles is looked at hangs on its last bit)
    let radians = |a: f32| f64::from((f64::from(a) * std::f64::consts::PI / 180.0) as f32);
    p.note(
        &FS_1769,
        "the grid's centre added twice, as FreeSurfer's older search does",
    );
    let mut best = ([0f64; 3], f64::INFINITY);
    let at = u.run.shape.at.clone();
    let mut d = radians(largest);
    while d >= radians(least) {
        let step = 2.0 * d / f64::from(angles);
        let centre = best.0;
        let around = |k: usize| line(centre[k] - d, centre[k] + d, step);
        for &g in &around(2) {
            for &b in &around(1) {
                for &a in &around(0) {
                    let by = [centre[0] + a, centre[1] + b, centre[2] + g];
                    let turn = by.map(|a| a as f32);
                    u.run.shape.rotate(p, turn[0], turn[1], turn[2]);
                    let s = &u.run.shape;
                    let f = u.run.fitting.as_ref().expect("a target");
                    let e = u.run.labels.error(p, s)? + f.target.sizes(p, s, &f.own);
                    u.run.shape.at.clone_from(&at);
                    if e < best.1 {
                        best = (by, e);
                    }
                }
            }
        }
        u.run.done += 1;
        let [a, b, g] = best.0.map(|a| text("%2.2f", degrees(a)));
        let line = format!(
            "  d={} min @ ({a}, {b}, {g}) sse = {}, elapsed since starting={} min\n",
            text("%4.2f", degrees(d)),
            text("%2.1f", best.1),
            text("%6.4f", began.elapsed().as_secs_f64() / 60.0)
        );
        p.put_out(line.as_bytes());
        let done = u.run.done;
        u.run.snapshot(p, done)?;
        d /= 2.0;
    }
    Ok(best)
}

/// Radians as degrees, kept as a float.
pub(super) fn degrees(a: f64) -> f64 {
    f64::from((a * 180.0 / std::f64::consts::PI) as f32)
}
