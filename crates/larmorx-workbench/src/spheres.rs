// SPDX-License-Identifier: Apache-2.0
//! Spheres around the origin: whether a surface is one, and one brought to a radius of 100.

use rayon::prelude::*;

/// Why a surface is no sphere around the origin.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoSphere {
    /// A coordinate is no number.
    Nan,
    /// Its vertices are not equally far from the origin, to a thousandth.
    Uneven,
}

/// The radius spheres are brought to.
pub const RADIUS: f32 = 100.0;

/// Points of a stretch that is looked through by itself.
const STRETCH: usize = 1 << 14;

fn length(p: &[f32; 3]) -> f32 {
    (p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt()
}

/// Whether the points are those of a sphere around the origin.
pub fn check(points: &[[f32; 3]]) -> Result<(), NoSphere> {
    // (the least and the greatest distance, and whether every coordinate is a number)
    let (least, greatest, numbers) = points
        .par_chunks(STRETCH)
        .map(|some| {
            some.iter()
                .fold((f32::INFINITY, 0.0f32, true), |(low, high, numbers), p| {
                    let l = length(p);
                    (
                        low.min(l),
                        high.max(l),
                        numbers & p.iter().all(|v| !v.is_nan()),
                    )
                })
        })
        .reduce(
            || (f32::INFINITY, 0.0, true),
            |a, b| (a.0.min(b.0), a.1.max(b.1), a.2 & b.2),
        );
    if !numbers {
        Err(NoSphere::Nan)
    } else if least * 1.001 > greatest {
        Ok(())
    } else {
        Err(NoSphere::Uneven)
    }
}

/// The points at a distance of [`RADIUS`] from the origin, for the resampling commands: one factor for
/// all three coordinates.
pub fn scaled(points: &[[f32; 3]]) -> Vec<[f32; 3]> {
    let one = |p: &[f32; 3]| {
        let factor = RADIUS / length(p);
        p.map(|v| v * factor)
    };
    points.par_iter().with_min_len(STRETCH).map(one).collect()
}

/// The same for `-surface-sphere-project-unproject`: each coordinate by the length, then by the radius.
/// (The last bits decide which vertices count as standing on another: with the wrong one of the two a few
/// in a thousand of the official program's shares there come out otherwise, measured 2026-12-24.)
pub fn scaled_by_length(points: &[[f32; 3]]) -> Vec<[f32; 3]> {
    let one = |p: &[f32; 3]| {
        let l = length(p);
        p.map(|v| v / l * RADIUS)
    };
    points.par_iter().with_min_len(STRETCH).map(one).collect()
}
