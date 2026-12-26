// SPDX-License-Identifier: Apache-2.0
//! How the surface bends at each vertex: its mean curvature and the first principal direction (the second fundamental
//! form, `specs/freesurfer-surfio.md` §103, its fit by least squares over the neighbours in use).
//!
//! A vertex depends on nothing another one computes, so they are made on every thread. The curvature shows the last digits
//! of the small matrices' arithmetic, so it is the library's: one decomposition a vertex, whose values give the condition
//! number and the inverse; what is out of the ordinary (nothing to divide by, a number that is none) goes through the
//! library's own functions.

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
                *b = match quick(&mut p, s, v, hops, [e1, e2]) {
                    Some(b) => b,
                    None => bend(&mut p, s, v, hops, [e1, e2])?,
                };
            }
            Ok(())
        })?;
    Ok(out)
}

/// The most neighbours in use of a vertex that [`quick`] has room for.
const ROOM: usize = 64;

/// The fit's rows: the squares and products of the offsets in the tangent plane, the heights above it; and the least and
/// the largest curvature towards a neighbour.
struct Rows {
    u: [[f32; 3]; ROOM],
    z: [f32; ROOM],
    n: usize,
    range: [f32; 2],
}

fn rows(s: &Shape, v: usize, near: &[u32], [e1, e2]: [[f32; 3]; 2]) -> Rows {
    let mut out = Rows {
        u: [[0.0; 3]; ROOM],
        z: [0.0; ROOM],
        n: near.len(),
        range: [10_000.0, -10_000.0],
    };
    let (n, at) = (s.normal[v], s.at[v]);
    // (the threshold of the later passes is 0 as the first one's: they are the same)
    let mut r = 0;
    for &w in near {
        let q = s.at[w as usize];
        let y = [q[0] - at[0], q[1] - at[1], q[2] - at[2]];
        let a = f64::from((e1[0] * y[0] + e1[1] * y[1]) + e1[2] * y[2]);
        let b = f64::from((y[1] * e2[1] + y[0] * e2[0]) + y[2] * e2[2]);
        let high = (n[0] * y[0] + n[1] * y[1]) + n[2] * y[2];
        out.u[r] = [(a * a) as f32, ((a + a) * b) as f32, (b * b) as f32];
        out.z[r] = high;
        let far = (b * b + a * a) as f32;
        if far >= f32::EPSILON {
            let k = high / far;
            out.range = [
                if k < out.range[0] { k } else { out.range[0] },
                if k > out.range[1] { k } else { out.range[1] },
            ];
            r += 1;
        }
    }
    out
}

/// A row times a column, summed in single precision from 0.
fn times(a: [f32; 3], b: [f32; 3]) -> f32 {
    0.0 + a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// [`bend`] for a vertex with nothing out of the ordinary.
fn quick(p: &mut Process, s: &Shape, v: usize, hops: u8, planes: [[f32; 3]; 2]) -> Option<Bend> {
    let near = s.rings.within(v, hops);
    if near.is_empty() || near.len() > ROOM {
        return None;
    }
    let r = rows(s, v, near, planes);
    let (mut square, mut right) = ([[0f32; 3]; 3], [0f32; 3]);
    for (u, z) in r.u.iter().zip(&r.z).take(r.n) {
        for (i, row) in square.iter_mut().enumerate() {
            for (sum, u2) in row.iter_mut().zip(u) {
                *sum += u[i] * u2;
            }
            right[i] += u[i] * z;
        }
    }
    let mut m = Matrix::zeros(3, 3, MATRIX_REAL);
    for (i, row) in square.iter().enumerate() {
        for (j, &x) in row.iter().enumerate() {
            m.set(i as i32 + 1, j as i32 + 1, x);
        }
    }
    let ordinary = square
        .as_flattened()
        .iter()
        .all(|x| x.is_finite() && *x != 0.0);
    let d = ordinary.then(|| p.svd_core(&m)).flatten()?;
    let size = |k: usize| d.w[k].abs();
    let most = size(0).max(size(1)).max(size(2));
    let least = size(0).min(size(1)).min(size(2));
    if least < f32::EPSILON || most / least >= ILL {
        return None;
    }
    let threshold =
        (1e-4 * f64::from(d.w.iter().fold(0f32, |a, &w| if w > a { w } else { a }))) as f32;
    let over = [0, 1, 2].map(|k| {
        if d.w[k] < threshold {
            0.0
        } else {
            1.0 / d.w[k]
        }
    });
    // the inverse: V (W^-1 U')
    let inner = [0, 1, 2].map(|i| [0, 1, 2].map(|j| 0.0 + over[i] * d.u[3 * j + i]));
    let column = |j: usize| [inner[0][j], inner[1][j], inner[2][j]];
    let inverse = [0, 1, 2].map(|i| {
        let row = [d.v[3 * i], d.v[3 * i + 1], d.v[3 * i + 2]];
        [0, 1, 2].map(|j| times(row, column(j)))
    });
    let c = inverse.map(|row| times(row, right));
    let q = [c[0] + c[0], c[1] + c[1], c[1] + c[1], c[2] + c[2]];
    if !q.iter().all(|x| x.is_finite()) {
        return None;
    }
    let e = p.open_eigen_system(&q, 2);
    let (values, vectors) = (e.values?, e.vectors?);
    if e.status != 0 {
        return None;
    }
    // (the larger first)
    let [a, b] = if values[0].abs() < values[1].abs() {
        [1, 0]
    } else {
        [0, 1]
    };
    let mean = ((f64::from(values[a]) + f64::from(values[b])) * 0.5) as f32;
    let turn = [[vectors[a], vectors[b]], [vectors[2 + a], vectors[2 + b]]];
    Some(Bend {
        mean,
        along: turned(planes, turn),
    })
}

/// The tangents turned into the principal directions.
fn turned([e1, e2]: [[f32; 3]; 2], [[a11, a12], [a21, a22]]: [[f32; 2]; 2]) -> [[f32; 3]; 2] {
    [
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
    ]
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
    out.along = turned(planes, vectors);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use larmorx_fs_surf::mesh::Mesh;

    /// A grid's surface with bumps, its corners' vertices with few neighbours.
    fn bumpy(n: usize) -> Shape {
        let mut state = 7u32;
        let mut noise = || {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            f64::from(state >> 16) / 65536.0 - 0.5
        };
        let at = (0..n * n)
            .map(|k| {
                let (x, y) = ((k % n) as f64, (k / n) as f64);
                let z = 0.07 * (x - 4.0) * (y - 6.0) + noise();
                [
                    (x + 0.4 * noise()) as f32,
                    (y + 0.4 * noise()) as f32,
                    z as f32,
                    0.0,
                ]
            })
            .collect();
        let mut faces = Vec::new();
        for y in 0..n - 1 {
            for x in 0..n - 1 {
                let k = (y * n + x) as u32;
                let up = k + n as u32;
                faces.push([k, k + 1, up]);
                faces.push([k + 1, up + 1, up]);
            }
        }
        let mut s = Shape::new(std::sync::Arc::new(Mesh::new(n * n, faces)), at, 1);
        let mut p = Process::silent(Environment::default(), UpstreamDefects::Fix);
        s.measure(&mut p).expect("a surface");
        s
    }

    #[test]
    fn the_quick_way_gives_the_same_bits() {
        let s = bumpy(14);
        let mut p = Process::silent(Environment::default(), UpstreamDefects::Fix);
        let mut quickly = 0;
        for hops in 1..=3 {
            for (v, plane) in s.tangent_planes().into_iter().enumerate() {
                let slow = bend(&mut p, &s, v, hops, plane).expect("a bend");
                if let Some(q) = quick(&mut p, &s, v, hops, plane) {
                    quickly += 1;
                    assert_eq!(
                        q.mean.to_bits(),
                        slow.mean.to_bits(),
                        "vertex {v}, {hops} hops"
                    );
                    let bits = |b: &Bend| b.along.map(|e| e.map(f32::to_bits));
                    assert_eq!(bits(&q), bits(&slow), "vertex {v}, {hops} hops");
                }
            }
        }
        assert!(quickly > 500, "{quickly} of 588");
    }
}
