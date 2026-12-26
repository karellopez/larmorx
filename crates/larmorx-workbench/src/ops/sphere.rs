// SPDX-License-Identifier: Apache-2.0
//! `-surface-modify-sphere`: a sphere with another radius (`specs/wb-surface-modify-sphere.md`).

use crate::report::{Failure, Report};
use crate::surface::Surface;

/// Every vertex at `radius` from the origin in its own direction; `recentre`: the middle of the box
/// around the triangles' vertices goes to the origin first.
pub fn modify(
    mut sphere: Surface,
    radius: f32,
    recentre: bool,
    report: &mut Report,
) -> Result<Surface, Failure> {
    if recentre {
        let mut used = vec![false; sphere.points.len()];
        sphere
            .triangles
            .iter()
            .flatten()
            .for_each(|&v| used[v as usize] = true);
        let (mut low, mut high) = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
        for (p, _) in sphere.points.iter().zip(&used).filter(|(_, u)| **u) {
            for k in 0..3 {
                low[k] = if p[k] < low[k] { p[k] } else { low[k] };
                high[k] = if p[k] > high[k] { p[k] } else { high[k] };
            }
        }
        let middle: [f32; 3] = std::array::from_fn(|k| (low[k] + high[k]) / 2.0);
        for p in &mut sphere.points {
            (0..3).for_each(|k| p[k] -= middle[k]);
        }
    }
    let (mut nearest, mut farthest) = (f32::INFINITY, f32::NEG_INFINITY);
    let (mut origin, mut none) = (false, false);
    for p in &mut sphere.points {
        let length = (p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt();
        if p.iter().any(|v| v.is_nan()) {
            if !std::mem::replace(&mut none, true) {
                report.warn("found at least one NaN vertex, moved to +x position");
            }
            *p = [radius, 0.0, 0.0];
        } else if length == 0.0 {
            if !std::mem::replace(&mut origin, true) {
                report.warn("found at least one vertex at origin, moved to +x position");
            }
            *p = [radius, 0.0, 0.0];
        } else {
            nearest = nearest.min(length);
            farthest = farthest.max(length);
            let factor = radius / length;
            *p = p.map(|v| v * factor);
        }
    }
    if farthest < nearest {
        return Err(Failure::new(
            "all vertices were located at the origin, aborting",
        ));
    }
    if farthest > 1.05 * nearest {
        report.warn(if recentre {
            "input sphere is unusually irregular, inspect the input"
        } else {
            "input sphere is either unusually irregular or not centered, inspect the input"
        });
    }
    Ok(sphere)
}
