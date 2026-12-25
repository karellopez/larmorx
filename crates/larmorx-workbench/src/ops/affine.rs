// SPDX-License-Identifier: Apache-2.0
//! `-surface-apply-affine`: a surface moved by a matrix (`specs/wb-surface-apply-affine.md`).

use rayon::prelude::*;

use crate::matrix::{Matrix, inverse, of_rows, product};
use crate::numbers::Stream;
use crate::report::{Failure, Report};
use crate::surface::Surface;

/// Where a volume's voxels are: from their indices to millimetres, and to FLIRT's coordinates.
#[derive(Clone, Copy, Debug)]
pub struct Spaces {
    pub world: Matrix,
    pub flirt: Matrix,
}

/// The matrix in a text of three or four rows of four numbers; `name`: the file's.
pub fn parse(text: &[u8], name: &str, report: &mut Report) -> Result<Matrix, Failure> {
    let mut stream = Stream::new(text);
    let mut rows = [[0.0f32; 4]; 3];
    for v in rows.as_flattened_mut() {
        *v = stream
            .f32()
            .ok_or_else(|| Failure(format!("error while reading file '{name}'")))?;
    }
    // (a fourth row is read when it begins, and only looked at)
    if let Some(first) = stream.f32() {
        let last: [f32; 4] = std::array::from_fn(|i| {
            if i == 0 {
                first
            } else {
                stream.f32().unwrap_or(0.0)
            }
        });
        if last != [0.0, 0.0, 0.0, 1.0] {
            report.warn(format!(
                "fourth row of affine '{name}' is not equal to 0 0 0 1"
            ));
        }
    }
    Ok(of_rows(rows))
}

/// FLIRT's matrix from `source` to `target` as one from millimetres to millimetres.
pub fn of_flirt(flirt: &Matrix, source: &Spaces, target: &Spaces) -> Matrix {
    let mut m = product(&target.world, &inverse(&target.flirt));
    for next in [flirt, &source.flirt, &inverse(&source.world)] {
        m = product(&m, next);
    }
    m
}

/// Moves every vertex by `m`, from millimetres to millimetres.
pub fn apply(mut surface: Surface, m: &Matrix) -> Surface {
    let rows = [m[0], m[1], m[2]];
    surface.points.par_chunks_mut(1 << 14).for_each(|some| {
        for p in some {
            let q = *p;
            *p = rows.map(|r| r[0] * q[0] + r[1] * q[1] + r[2] * q[2] + r[3]);
        }
    });
    surface
}

#[cfg(test)]
mod tests {
    use super::*;
    use larmorx_core::defects::UpstreamDefects;

    #[test]
    fn matrices_in_texts() {
        let mut report = Report::new(UpstreamDefects::Fix);
        let m = parse(b"1 0 0 5\n0 1 0 6\n0 0 1 7\n0 0 0 1\n", "a", &mut report).unwrap();
        assert_eq!(m[1], [0.0, 1.0, 0.0, 6.0]);
        assert!(report.messages.is_empty());
        parse(b"1 0 0 5\n0 1 0 6\n0 0 1 7\n0 0 0 2\n", "a", &mut report).unwrap();
        assert_eq!(report.messages.len(), 1);
        assert!(parse(b"1 0 0 5\n0 1 0 6\n0 0 1", "a", &mut report).is_err());
        let g = Spaces {
            world: of_rows([
                [-2.0, 0.0, 0.0, 90.0],
                [0.0, 2.0, 0.0, -80.0],
                [0.0, 0.0, 2.0, -70.0],
            ]),
            flirt: of_rows([
                [2.0, 0.0, 0.0, 0.0],
                [0.0, 2.0, 0.0, 0.0],
                [0.0, 0.0, 2.0, 0.0],
            ]),
        };
        // a shift of FLIRT's first axis runs against the world's
        let shift = of_rows([
            [1.0, 0.0, 0.0, 3.0],
            [0.0, 1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
        ]);
        assert_eq!(of_flirt(&shift, &g, &g)[0], [1.0, 0.0, 0.0, -3.0]);
    }
}
