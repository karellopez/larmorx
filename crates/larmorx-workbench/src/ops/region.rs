// SPDX-License-Identifier: Apache-2.0
//! `-metric-fill-holes` and `-metric-remove-islands`: a region of a surface without its holes, or without
//! all but its largest part (`specs/wb-metric-fill-holes.md`, `specs/wb-metric-remove-islands.md`).

use larmorx_core::defects;
use rayon::prelude::*;

use crate::mesh::areas;
use crate::metric::{Column, Metric};
use crate::report::{Failure, Report};
use crate::surface::Surface;

/// The part of its own that a vertex which belongs to none has.
const NONE: u32 = u32::MAX;

/// Each column's region (where it is above 0) with its holes filled: 1 inside, 0 outside. What stays outside
/// is the largest part of what was; `given`: the vertices' areas, instead of the surface's own.
pub fn fill_holes(
    surface: &Surface,
    metric: Metric,
    given: Option<&Metric>,
    report: &mut Report,
) -> Result<Metric, Failure> {
    largest(surface, metric, given, false, report)
}

/// Each column's region (where it is above 0) without its islands: 1 in its largest part, 0 elsewhere.
pub fn remove_islands(
    surface: &Surface,
    metric: Metric,
    given: Option<&Metric>,
    report: &mut Report,
) -> Result<Metric, Failure> {
    largest(surface, metric, given, true, report)
}

/// The largest part of each column's region (`region`), or all but the largest part of what is outside.
fn largest(
    surface: &Surface,
    mut metric: Metric,
    given: Option<&Metric>,
    region: bool,
    report: &mut Report,
) -> Result<Metric, Failure> {
    let n = surface.points.len();
    if metric.vertices != n {
        return Err(Failure::new(
            "metric file has different number of nodes than the surface",
        ));
    }
    if given.is_some_and(|a| a.vertices != n) {
        return Err(Failure::new(
            "corrected vertex area metric file has different number of nodes than the surface",
        ));
    }
    let own;
    let area = match given.and_then(Metric::first) {
        Some(a) => a,
        None => {
            own = areas(surface);
            &own
        }
    };
    let fix = report.fix();
    let changed: usize = metric
        .columns
        .par_iter_mut()
        .map(|c| column(c, surface, area, region, fix))
        .collect::<Vec<bool>>()
        .into_iter()
        .filter(|&c| c)
        .count();
    if changed > 0 {
        report.defect(
            &defects::WB_20,
            format!("another part is the largest in {changed} columns"),
        );
    }
    metric.provenance = None;
    Ok(metric)
}

/// One column's answer in the place of its values; whether WB-20 changes it.
fn column(c: &mut Column, surface: &Surface, area: &[f32], region: bool, fix: bool) -> bool {
    let part = parts(
        &surface.triangles,
        |v| (c.values[v] > 0.0) == region,
        area.len(),
    );
    let mut sums = vec![0.0f64; area.len()];
    for (&p, &a) in part.iter().zip(area) {
        if p != NONE {
            sums[p as usize] += f64::from(a);
        }
    }
    // the parts in the order of their lowest vertices
    let mut all = part
        .iter()
        .enumerate()
        .filter(|&(v, &p)| v as u32 == p)
        .map(|(v, _)| (v as u32, sums[v]));
    let (mut exact, mut cut) = ((NONE, 0.0), (NONE, 0.0));
    if let Some(first) = all.next() {
        (exact, cut) = (first, first);
    }
    for (p, a) in all {
        if a > exact.1 {
            exact = (p, a);
        }
        // (WB-20: a whole number, or the least there is)
        let whole = if a.abs() < 2_147_483_648.0 {
            a.trunc()
        } else {
            -2_147_483_648.0
        };
        if whole > cut.1 {
            cut = (p, whole);
        }
    }
    let chosen = if fix { exact.0 } else { cut.0 };
    for (v, &p) in c.values.iter_mut().zip(&part) {
        let largest = p != NONE && p == chosen;
        *v = f32::from(u8::from(largest == region));
    }
    c.palette = None;
    exact.0 != cut.0
}

/// The connected part each vertex belongs to, as its lowest vertex; [`NONE`]: the vertex does not count.
fn parts(triangles: &[[i32; 3]], counts: impl Fn(usize) -> bool, vertices: usize) -> Vec<u32> {
    let mut up: Vec<u32> = (0..vertices)
        .map(|v| if counts(v) { v as u32 } else { NONE })
        .collect();
    for t in triangles {
        let [a, b, c] = t.map(|v| v as usize);
        join(&mut up, a, b);
        join(&mut up, b, c);
        join(&mut up, c, a);
    }
    // (every vertex points to a lower one, whose own part is known by then)
    for v in 0..vertices {
        if up[v] != NONE {
            up[v] = up[up[v] as usize];
        }
    }
    up
}

/// Makes one part of those of two vertices that an edge joins.
fn join(up: &mut [u32], a: usize, b: usize) {
    if up[a] == NONE || up[b] == NONE || up[a] == up[b] {
        return;
    }
    let mut lowest = |mut v: u32| {
        while up[v as usize] != v {
            up[v as usize] = up[up[v as usize] as usize];
            v = up[v as usize];
        }
        v
    };
    let (a, b) = (lowest(a as u32), lowest(b as u32));
    up[a.max(b) as usize] = a.min(b);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parts_are_found_and_named_by_their_lowest_vertex() {
        // a strip of eight triangles over ten vertices; vertices 4 and 5 cut it in two
        let strip: Vec<[i32; 3]> = (0..8).map(|i| [i, i + 1, i + 2]).collect();
        let part = parts(&strip, |v| v != 4 && v != 5, 10);
        assert_eq!(part, [0, 0, 0, 0, NONE, NONE, 6, 6, 6, 6]);
        let backwards: Vec<[i32; 3]> = strip.iter().rev().map(|t| [t[2], t[0], t[1]]).collect();
        assert_eq!(parts(&backwards, |v| v != 4 && v != 5, 10), part);
        assert_eq!(parts(&[], |_| true, 3), [0, 1, 2]);
    }
}
