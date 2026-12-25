// SPDX-License-Identifier: Apache-2.0
//! How the surface bends at each vertex: its mean curvature and the first principal direction (the second fundamental
//! form, `specs/freesurfer-surfio.md` §103, its fit by least squares over the neighbours in use).
//!
//! A vertex depends on nothing another one computes, so they are made on every thread. The small matrices go through the
//! library's functions, whose last digits the curvature shows.

use larmorx_core::defects::UpstreamDefects;
use larmorx_fs_core::maths::Returned;
use larmorx_fs_core::maths::matrix::{MATRIX_REAL, Matrix};
use larmorx_fs_core::{Environment, Process, Stop};
use larmorx_fs_surf::shape::Shape;
use rayon::prelude::*;

/// A condition number from which a fit counts for nothing.
const ILL: f32 = 500_000.0;

/// What is known of a vertex.
#[derive(Clone, Copy, Debug, Default)]
pub struct Bend {
    /// The mean curvature.
    pub mean: f32,
    /// The principal directions.
    pub along: [[f32; 3]; 2],
}

fn made(r: Returned<Matrix>) -> Option<Matrix> {
    match r {
        Returned::New(m) => Some(m),
        _ => None,
    }
}

/// The surface's bends, with `hops` rings of neighbours in use.
pub fn bends(
    s: &Shape,
    hops: u8,
    env: &Environment,
    mode: UpstreamDefects,
) -> Result<Vec<Bend>, Stop> {
    let planes = s.tangent_planes();
    let mut out = vec![Bend::default(); s.vertices()];
    out.par_chunks_mut(1024)
        .enumerate()
        .try_for_each(|(k, out)| {
            let mut p = Process::silent(env.clone(), mode);
            for (i, b) in out.iter_mut().enumerate() {
                let v = 1024 * k + i;
                let [e1, e2] = planes[v].map(|e| [e[0], e[1], e[2]]);
                *b = bend(&mut p, s, v, hops, [e1, e2])?;
            }
            Ok(())
        })?;
    Ok(out)
}

fn bend(
    p: &mut Process,
    s: &Shape,
    v: usize,
    hops: u8,
    planes: [[f32; 3]; 2],
) -> Result<Bend, Stop> {
    let near = s.rings.within(v, hops);
    let mut out = Bend {
        mean: 0.0,
        along: planes,
    };
    if near.is_empty() {
        return Ok(out);
    }
    let [e1, e2] = planes;
    let n = s.normal[v];
    let at = s.at[v];
    let rows = near.len();
    let mut u = Matrix::zeros(rows as i32, 3, MATRIX_REAL);
    let mut z = Matrix::zeros(rows as i32, 1, MATRIX_REAL);
    let (mut least, mut most) = (10_000f32, -10_000f32);
    let mut threshold = 0.0;
    for _ in 0..102 {
        (least, most) = (10_000.0, -10_000.0);
        let mut r = 0;
        for &w in near {
            let q = s.at[w as usize];
            let y = [q[0] - at[0], q[1] - at[1], q[2] - at[2]];
            let a = f64::from((e1[0] * y[0] + e1[1] * y[1]) + e1[2] * y[2]);
            let b = f64::from((y[1] * e2[1] + y[0] * e2[0]) + y[2] * e2[2]);
            let row = r + 1;
            u.set(row, 1, (a * a) as f32);
            u.set(row, 2, ((a + a) * b) as f32);
            u.set(row, 3, (b * b) as f32);
            let high = (n[0] * y[0] + n[1] * y[1]) + n[2] * y[2];
            z.set(row, 1, high);
            let far = (b * b + a * a) as f32;
            if far >= f32::EPSILON && f64::from(far) > threshold {
                let k = high / far;
                if k > most {
                    most = k;
                }
                if k < least {
                    least = k;
                }
                r += 1;
            }
        }
        threshold *= 0.25;
        if r >= 4 {
            break;
        }
    }
    let Some(t) = made(p.matrix_transpose(&u, None)?) else {
        return Ok(out);
    };
    let Some(square) = made(p.matrix_multiply(Some(&t), Some(&u), None)?) else {
        return Ok(out);
    };
    let condition = p.matrix_condition_number(&square);
    let inverse = made(p.matrix_svd_inverse(&square, None)?);
    let (values, vectors) = match inverse {
        None => ([0f32; 2], [[1f32, 0.0], [0.0, 1.0]]),
        Some(inverse) => {
            let right = made(p.matrix_multiply(Some(&t), Some(&z), None)?);
            let c = made(p.matrix_multiply(Some(&inverse), right.as_ref(), None)?);
            let Some(c) = c else { return Ok(out) };
            if condition >= ILL {
                out.mean = ((f64::from(most) + f64::from(least)) * 0.5) as f32;
                return Ok(out);
            }
            let c = [c.at(1, 1), c.at(2, 1), c.at(3, 1)];
            let mut q = Matrix::zeros(2, 2, MATRIX_REAL);
            q.set(1, 1, c[0] + c[0]);
            q.set(1, 2, c[1] + c[1]);
            q.set(2, 1, c[1] + c[1]);
            q.set(2, 2, c[2] + c[2]);
            match p.matrix_eigen_system(&q, None)? {
                (Returned::New(m), Some(values)) if values.len() == 2 => (
                    [values[0], values[1]],
                    [[m.at(1, 1), m.at(1, 2)], [m.at(2, 1), m.at(2, 2)]],
                ),
                _ => {
                    let mut values = [0f32; 2];
                    p.matrix_svd_eigen_values(&q, &mut values);
                    out.mean = ((f64::from(values[0]) + f64::from(values[1])) * 0.5) as f32;
                    return Ok(out);
                }
            }
        }
    };
    out.mean = ((f64::from(values[0]) + f64::from(values[1])) * 0.5) as f32;
    let [[a11, a12], [a21, a22]] = vectors;
    out.along = [
        [
            e2[0] * a21 + e1[0] * a11,
            e1[1] * a11 + e2[1] * a21,
            a21 * e2[2] + a11 * e1[2],
        ],
        [
            e1[0] * a12 + e2[0] * a22,
            e1[1] * a12 + e2[1] * a22,
            a12 * e1[2] + a22 * e2[2],
        ],
    ];
    Ok(out)
}
