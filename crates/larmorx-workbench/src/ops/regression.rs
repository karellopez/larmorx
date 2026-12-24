// SPDX-License-Identifier: Apache-2.0
//! `-surface-affine-regression`: the affine between two surfaces of one mesh
//! (`specs/wb-surface-affine-regression.md`).

use larmorx_core::{cfmt, defects};
use rayon::prelude::*;

use crate::matrix::{Matrix, of_rows};
use crate::mesh::same_mesh;
use crate::report::{Failure, Report};
use crate::surface::Surface;

/// Points of a stretch that is summed by itself (so the sums do not depend on the threads).
const STRETCH: usize = 4096;

/// The normal equations: the sums of the products of (x, y, z, 1) of the source with themselves, then
/// with the target's x, y and z. Single-precision products, summed in double precision.
type Equations = [[f64; 7]; 4];

fn sums(source: &[[f32; 3]], target: &[[f32; 3]]) -> Equations {
    let mut s = [[0.0; 7]; 4];
    for (a, b) in source.iter().zip(target) {
        let left = [a[0], a[1], a[2], 1.0];
        let all = [a[0], a[1], a[2], 1.0, b[0], b[1], b[2]];
        for (row, l) in s.iter_mut().zip(left) {
            for (x, v) in row.iter_mut().zip(all) {
                *x += f64::from(l * v);
            }
        }
    }
    s
}

/// The right side of the equations when the left one is brought to ones on its diagonal, with the
/// largest of each column as the pivot; and the inverse of the left side beside it. A column without a
/// pivot is passed over: the next one's stands in its row then.
fn solved(e: &Equations) -> ([[f64; 3]; 4], [[f64; 4]; 4]) {
    let mut m: [[f64; 11]; 4] = std::array::from_fn(|r| {
        std::array::from_fn(|c| {
            if c < 7 {
                e[r][c]
            } else {
                f64::from(u8::from(c - 7 == r))
            }
        })
    });
    let mut at = 0;
    for c in 0..4 {
        let mut largest = (0.0, None);
        for (r, row) in m.iter().enumerate().skip(at) {
            if row[c].abs() > largest.0 {
                largest = (row[c].abs(), Some(r));
            }
        }
        let Some(p) = largest.1 else {
            continue;
        };
        m.swap(at, p);
        let d = m[at][c];
        m[at].iter_mut().for_each(|x| *x /= d);
        let row = m[at];
        for r in (0..4).filter(|&r| r != at) {
            let f = m[r][c];
            m[r].iter_mut().zip(row).for_each(|(x, y)| *x -= f * y);
        }
        at += 1;
    }
    (
        m.map(|r| [r[4], r[5], r[6]]),
        m.map(|r| [r[7], r[8], r[9], r[10]]),
    )
}

/// The affine that brings `source`'s vertices nearest to `target`'s (least squares).
pub fn regression(
    source: &Surface,
    target: &Surface,
    report: &mut Report,
) -> Result<Matrix, Failure> {
    if !same_mesh(source, target) {
        return Err(Failure::new(
            "input surfaces must have vertex correspondence",
        ));
    }
    let parts: Vec<Equations> = source
        .points
        .par_chunks(STRETCH)
        .zip(target.points.par_chunks(STRETCH))
        .map(|(a, b)| sums(a, b))
        .collect();
    let mut all = [[0.0; 7]; 4];
    for part in &parts {
        all.as_flattened_mut()
            .iter_mut()
            .zip(part.as_flattened())
            .for_each(|(a, b)| *a += b);
    }
    let (solution, inverse) = solved(&all);
    // (one over an element of the inverse's diagonal is what of a coordinate's sum of squares the
    // other coordinates and an offset do not explain)
    let open = (0..3).any(|k| {
        let rest = 1.0 / inverse[k][k];
        rest.is_nan() || rest <= 1e-9 * all[k][k]
    });
    if open || solution.as_flattened().iter().any(|v| !v.is_finite()) {
        report.defect(
            &defects::WB_17,
            "the source surface has no thickness, or vertices that are no numbers",
        );
        if report.fix() {
            return Err(Failure::new(
                "the source surface lies in a plane or has vertices that are no numbers: no affine can be computed from it",
            ));
        }
    }
    Ok(of_rows(std::array::from_fn(|r| {
        std::array::from_fn(|c| solution[c][r] as f32)
    })))
}

/// An affine as its file has it.
pub fn text(m: &Matrix) -> String {
    let mut out = String::new();
    for row in &m[..3] {
        let row: Vec<String> = row.iter().map(|&v| cfmt::f(f64::from(v), 10)).collect();
        out.push_str(&row.join("  "));
        out.push('\n');
    }
    out.push_str("0.0000000000  0.0000000000  0.0000000000  1.0000000000\n");
    out
}
