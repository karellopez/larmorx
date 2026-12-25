// SPDX-License-Identifier: Apache-2.0
//! The geometric mean of linear maps (`specs/mri_robust_template.md` §4.4): the exponential of the mean of
//! their logarithms, both by Higham's methods (Functions of Matrices, SIAM 2008, algorithms 9.5, 9.6,
//! 10.20 and 11.9; SIAM J. Matrix Anal. Appl. 26:1179-1193, 2005).

use larmorx_core::cplx::{C64, cabs, clog, csqrt, cxx_div, cxx_mul};
use larmorx_core::defects::{FS_1099, FS_1100, FS_1311, FS_1312};
use larmorx_core::lapack_ztrsen::ztrsen_nv;
use larmorx_core::vnl_eigen::symmetric_eigensystem;
use larmorx_core::vnl_matrix::{VnlCMatrix, VnlMatrix};
use larmorx_core::vnl_svd::vnl_svd_full;
use larmorx_core::vnl_svd_complex::{VnlCSvd, vnl_svd_complex};
use larmorx_fs_core::{Process, Stop};

use crate::robust::matrices::{complain, end, schur, short};

type C = VnlCMatrix;

/// `exp(sum(log(m)) / n)`.
pub(super) fn geometric_mean(p: &mut Process, all: &[VnlMatrix]) -> Result<VnlMatrix, Stop> {
    let n = all[0].rows;
    let mut sum = VnlMatrix::zeros(n, n);
    for m in all {
        let one = logarithm(p, m)?;
        sum.data
            .iter_mut()
            .zip(&one.data)
            .for_each(|(a, b)| *a += b);
    }
    let by = 1.0 / all.len() as f64;
    sum.data.iter_mut().for_each(|v| *v *= by);
    p.note(&FS_1311, "the method's own numbers");
    exponential(p, &sum)
}

/// `sum(a b)` from 0 for some places between.
fn between(a: &C, b: &C, i: usize, j: usize, k: std::ops::Range<usize>) -> C64 {
    k.fold(C64::ZERO, |sum, k| sum.add(cxx_mul(a.at(i, k), b.at(k, j))))
}

fn part(m: &C, rows: std::ops::Range<usize>, cols: std::ops::Range<usize>) -> C {
    let mut to = C::zeros(rows.len(), cols.len());
    for (i, r) in rows.enumerate() {
        for (j, c) in cols.clone().enumerate() {
            *to.at_mut(i, j) = m.at(r, c);
        }
    }
    to
}

fn stored(to: &mut C, from: &C, [r, c]: [usize; 2]) {
    for i in 0..from.rows {
        for j in 0..from.cols {
            *to.at_mut(r + i, c + j) = from.at(i, j);
        }
    }
}

fn joined(a: &C, b: &C, of: impl Fn(C64, C64) -> C64) -> C {
    let mut to = C::zeros(a.rows, a.cols);
    for i in 0..a.rows {
        for j in 0..a.cols {
            *to.at_mut(i, j) = of(a.at(i, j), b.at(i, j));
        }
    }
    to
}

/// The groups of eigenvalues that lie close together: each one's number, from 0.
fn groups(t: &C) -> Vec<usize> {
    const NEAR: f64 = 0.1;
    let n = t.rows;
    let mut of: Vec<Option<usize>> = vec![None; n];
    let mut count = 0;
    for i in 0..n {
        if of[i].is_none() {
            of[i] = Some(count);
            count += 1;
        }
        for j in i + 1..n {
            if of[i] == of[j] || cabs(t.at(i, i).sub(t.at(j, j))) > NEAR {
                continue;
            }
            match (of[i], of[j]) {
                (Some(a), Some(b)) => {
                    let (low, high) = (a.min(b), a.max(b));
                    for v in of.iter_mut().flatten() {
                        if *v == high {
                            *v = low;
                        } else if *v > high {
                            *v -= 1;
                        }
                    }
                    count -= 1;
                }
                (a, _) => of[j] = a,
            }
        }
    }
    of.into_iter().flatten().collect()
}

/// The Schur form with each group's eigenvalues side by side, and the groups' extents.
fn ordered(u: &mut C, t: &mut C) -> Vec<std::ops::Range<usize>> {
    let n = t.rows;
    let mut of = groups(t);
    let count = of.iter().max().map_or(0, |m| m + 1);
    // (by the mean of their places)
    let mean = |g: usize| {
        let places: Vec<usize> = (0..n).filter(|&i| of[i] == g).collect();
        places.iter().sum::<usize>() as f64 / places.len() as f64
    };
    let mut order: Vec<(f64, usize)> = (0..count).map(|g| (mean(g), g)).collect();
    order.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    let columns = |m: &C| {
        let mut to = vec![C64::ZERO; n * n];
        for i in 0..n {
            for j in 0..n {
                to[i + n * j] = m.at(i, j);
            }
        }
        to
    };
    let (mut a, mut q) = (columns(t), columns(u));
    for &(_, g) in order.iter().rev() {
        let size = of.iter().filter(|&&v| v == g).count();
        if of[..size].iter().all(|&v| v == g) {
            continue;
        }
        let select: Vec<i32> = of.iter().map(|&v| i32::from(v == g)).collect();
        ztrsen_nv(n, &select, &mut a, &mut q);
        let rest: Vec<usize> = of.iter().copied().filter(|&v| v != g).collect();
        of = [vec![g; size], rest].concat();
    }
    for i in 0..n {
        for j in 0..n {
            *t.at_mut(i, j) = a[i + n * j];
            *u.at_mut(i, j) = q[i + n * j];
        }
    }
    let mut to = Vec::new();
    let mut start = 0;
    for i in 1..=n {
        if i == n || of[i] != of[i - 1] {
            to.push(start..i);
            start = i;
        }
    }
    to
}

/// VNL's decomposition of a complex system.
fn decomposed(p: &mut Process, m: &C) -> Result<VnlCSvd, Stop> {
    match vnl_svd_complex(m) {
        Ok(s) if !s.never_returns => Ok(s),
        _ => Err(end(p, "MatrixLog: a system without a solution")),
    }
}

/// `MatrixLog(A)`: the principal logarithm.
fn logarithm(p: &mut Process, a: &VnlMatrix) -> Result<VnlMatrix, Stop> {
    let n = a.rows;
    let reproduce = p.mode().reproduce();
    let (mut u, mut t) = schur(p, a)?;
    for i in 0..n {
        let v = t.at(i, i);
        if v.re <= 0.0 && v.im.abs() < 1e-9 {
            complain(p, "MatrixLog Error: ");
            complain(p, " Principal matrix logarithm is not defined for A with ");
            complain(p, "          nonpositive real eigenvalues. ");
            p.note(
                &FS_1099,
                if reproduce {
                    "a logarithm all the same"
                } else {
                    "an error"
                },
            );
            if !reproduce {
                return Err(Stop::Exit(1));
            }
        }
    }
    let blocks = ordered(&mut u, &mut t);
    let mut f = C::zeros(n, n);
    for b in &blocks {
        let one = triangular(p, &part(&t, b.clone(), b.clone()))?;
        stored(&mut f, &one, [b.start, b.start]);
    }
    for (j, cols) in blocks.iter().enumerate().skip(1) {
        for (i, rows) in blocks[..j].iter().enumerate().rev() {
            if rows.len() == 1 && cols.len() == 1 {
                let (r, c) = (rows.start, cols.start);
                let near = r + 1..c;
                let first = cxx_mul(t.at(r, c), f.at(r, r).sub(f.at(c, c)));
                let sum = first
                    .add(between(&f, &t, r, c, near.clone()))
                    .sub(between(&t, &f, r, c, near));
                *f.at_mut(r, c) = cxx_div(sum, t.at(r, r).sub(t.at(c, c)));
                continue;
            }
            // T_ii X + X N = the rest, a column after the other
            let block = |m: &C, a: usize, b: usize| part(m, blocks[a].clone(), blocks[b].clone());
            let mut right = joined(
                &block(&f, i, i).mul(&block(&t, i, j)),
                &block(&t, i, j).mul(&block(&f, j, j)),
                C64::sub,
            );
            for k in i + 1..j {
                right = joined(&right, &block(&f, i, k).mul(&block(&t, k, j)), C64::add);
                right = joined(&right, &block(&t, i, k).mul(&block(&f, k, j)), C64::sub);
            }
            let (left, back) = (block(&t, i, i), block(&t, j, j));
            let mut x = C::zeros(rows.len(), cols.len());
            for c in 0..cols.len() {
                // (FreeSurfer leaves the last column that is known out of the product)
                let mut known = c;
                if c > 0 {
                    p.note(
                        &FS_1100,
                        if reproduce {
                            "FreeSurfer's equations"
                        } else {
                            "the method's"
                        },
                    );
                    known = if reproduce { c - 1 } else { c };
                }
                let one: Vec<C64> = (0..rows.len())
                    .map(|r| {
                        let sum = (0..known).fold(C64::ZERO, |sum, k| {
                            sum.add(cxx_mul(x.at(r, k), back.at(k, c).neg()))
                        });
                        right.at(r, c).sub(sum)
                    })
                    .collect();
                let mut m = left.clone();
                for r in 0..rows.len() {
                    *m.at_mut(r, r) = m.at(r, r).add(back.at(c, c).neg());
                }
                let found = decomposed(p, &m)?.solve_vector(&one);
                (0..rows.len()).for_each(|r| *x.at_mut(r, c) = found[r]);
            }
            stored(&mut f, &x, [rows.start, cols.start]);
        }
    }
    let whole = u.mul(&f).mul(&u.conjugate_transpose());
    let (imaginary, size) = (whole.imag().operator_one_norm(), whole.operator_one_norm());
    if imaginary > 10.0 * n as f64 * f64::EPSILON * size {
        let far = imaginary > f64::EPSILON.sqrt() * size;
        p.note(
            &FS_1312,
            if reproduce || far {
                "an error"
            } else {
                "the real part"
            },
        );
        if reproduce || far {
            return Err(too_imaginary(p, a, [&u, &t, &whole], imaginary)?);
        }
    }
    Ok(whole.real())
}

/// The end of a logarithm that is not real.
fn too_imaginary(
    p: &mut Process,
    a: &VnlMatrix,
    [u, t, whole]: [&C; 3],
    imaginary: f64,
) -> Result<Stop, Stop> {
    let long = |v: f64| crate::text::doubles("%.16g", &[v]);
    let mut text = Vec::new();
    text.extend(b" MatrixLog Error: \n");
    text.extend(
        format!(
            "  Result too imaginary to ignore! ( {} )\n",
            short(imaginary)
        )
        .bytes(),
    );
    text.extend(b" A = ");
    for row in a.data.chunks(a.cols) {
        row.iter()
            .for_each(|&v| text.extend([&long(v)[..], b" "].concat()));
        text.push(b'\n');
    }
    text.push(b'\n');
    let complex = |m: &C, name: &str, text: &mut Vec<u8>| {
        text.extend(name.bytes());
        for i in 0..m.rows {
            for j in 0..m.cols {
                let v = m.at(i, j);
                text.extend([b"(", &long(v.re)[..], b",", &long(v.im), b") "].concat());
            }
            text.push(b'\n');
        }
        text.push(b'\n');
    };
    complex(t, " T = ", &mut text);
    complex(u, " U = ", &mut text);
    let back = u
        .mul(t)
        .mul(&u.conjugate_transpose())
        .real()
        .sub(a)
        .fro_norm();
    text.extend([b" fro( real(U * T * U^*) - A) = ", &long(back)[..], b"\n\n"].concat());
    complex(whole, " log(A) = ", &mut text);
    let again = exponential(p, &whole.real())?.sub(a).fro_norm();
    text.extend(
        [
            b" fro( exp(real(log(A))) - A)  = ",
            &long(again)[..],
            b"\n\n",
        ]
        .concat(),
    );
    p.put_err(&text);
    Ok(Stop::Exit(1))
}

/// The logarithm of a triangular matrix by square roots until it is near the identity.
fn triangular(p: &mut Process, t: &C) -> Result<C, Stop> {
    let n = t.rows;
    let mut t = t.clone();
    if n == 1 {
        *t.at_mut(0, 0) = clog(t.at(0, 0));
        return Ok(t);
    }
    let less_one = |t: &C| {
        let mut x = t.clone();
        (0..n).for_each(|i| *x.at_mut(i, i) = x.at(i, i).sub(C64::ONE));
        x
    };
    let size = |x: &C| {
        let mut sum = 0f64;
        for v in &x.data {
            let v = cabs(*v);
            sum += v * v;
        }
        sum.sqrt()
    };
    let mut roots = 0;
    while size(&less_one(&t)) > 0.25 {
        roots += 1;
        if roots == 99 {
            let what = "MatrixLog_isst:tooManyIterations Too many square roots.";
            return Err(end(p, what));
        }
        let mut r = C::zeros(n, n);
        for j in 0..n {
            *r.at_mut(j, j) = csqrt(t.at(j, j));
            for i in (0..j).rev() {
                let sum = between(&r, &r, i, j, i + 1..j);
                *r.at_mut(i, j) = cxx_div(t.at(i, j).sub(sum), r.at(i, i).add(r.at(j, j)));
            }
        }
        t = r;
    }
    let mut to = near_identity(p, &less_one(&t))?;
    let by = 2f64.powi(roots);
    to.data
        .iter_mut()
        .for_each(|v| *v = C64::new(by * v.re, by * v.im));
    Ok(to)
}

/// `log(I + X)`: Gauss and Legendre's eight nodes on the logarithm's integral.
fn near_identity(p: &mut Process, x: &C) -> Result<C, Stop> {
    const NODES: usize = 8;
    let mut a = vec![0f64; NODES * NODES];
    for i in 1..NODES {
        let v = i as f64;
        let beside = v / (4.0 * v * v - 1.0).sqrt();
        a[(i - 1) * NODES + i] = beside;
        a[i * NODES + i - 1] = beside;
    }
    let e = symmetric_eigensystem(&a, NODES);
    let n = x.rows;
    let turned = x.transpose();
    let mut sum = C::zeros(n, n);
    for j in 0..NODES {
        let node = (e.values[j] + 1.0) / 2.0;
        let first = e.vectors[j];
        let weight = 2.0 * first * first / 2.0;
        let mut m = C::zeros(n, n);
        for r in 0..n {
            for c in 0..n {
                let v = turned.at(r, c);
                let one = if r == c { C64::ONE } else { C64::ZERO };
                *m.at_mut(r, c) = one.add(C64::new(node * v.re, node * v.im));
            }
        }
        let y = decomposed(p, &m)?.solve_matrix(&turned);
        sum = joined(&sum, &y, |a, b| {
            a.add(C64::new(weight * b.re, weight * b.im))
        });
    }
    Ok(sum.transpose())
}

/// The numerators of Pade's approximants of the exponential, and how large a matrix each one serves.
const PADE: [(usize, f64, &[f64]); 5] = [
    (3, 1.495585217958292e-2, &[120.0, 60.0, 12.0, 1.0]),
    (
        5,
        2.539398330063230e-1,
        &[30240.0, 15120.0, 3360.0, 420.0, 30.0, 1.0],
    ),
    (
        7,
        9.504178996162932e-1,
        &[
            17297280.0, 8648640.0, 1995840.0, 277200.0, 25200.0, 1512.0, 56.0, 1.0,
        ],
    ),
    (
        9,
        2.097847961257068,
        &[
            17643225600.0,
            8821612800.0,
            2075673600.0,
            302702400.0,
            30270240.0,
            2162160.0,
            110880.0,
            3960.0,
            90.0,
            1.0,
        ],
    ),
    (
        13,
        5.371920351148152,
        &[
            64764752532480000.0,
            32382376266240000.0,
            7771770303897600.0,
            1187353796428800.0,
            129060195264000.0,
            10559470521600.0,
            670442572800.0,
            33522128640.0,
            1323241920.0,
            40840800.0,
            960960.0,
            16380.0,
            182.0,
            1.0,
        ],
    ),
];

fn added(to: &mut VnlMatrix, by: f64, m: &VnlMatrix) {
    to.data
        .iter_mut()
        .zip(&m.data)
        .for_each(|(a, b)| *a += by * b);
}

/// `MatrixExp(A)`.
fn exponential(p: &mut Process, a: &VnlMatrix) -> Result<VnlMatrix, Stop> {
    let size = a.operator_one_norm();
    let last = PADE[4];
    if size <= last.1 {
        let found = PADE.iter().find(|(_, limit, _)| size <= *limit);
        return pade(p, a, found.unwrap_or(&last));
    }
    // (the exponent of the ratio, one less where it is a power of 2)
    let ratio = size / last.1;
    let mut squares = 0;
    while 2f64.powi(squares) < ratio {
        squares += 1;
    }
    let mut small = a.clone();
    let by = 2f64.powi(-squares);
    small.data.iter_mut().for_each(|v| *v *= by);
    let mut to = pade(p, &small, &last)?;
    for _ in 0..squares {
        to = to.mul(&to);
    }
    Ok(to)
}

/// `(V - U)^-1 (U + V)` of one approximant.
fn pade(p: &mut Process, a: &VnlMatrix, by: &(usize, f64, &[f64])) -> Result<VnlMatrix, Stop> {
    let &(degree, _, c) = by;
    let n = a.rows;
    let one = VnlMatrix::identity(n);
    let a2 = a.mul(a);
    let (u, v) = if degree < 13 {
        let mut powers = vec![one];
        for k in 0..degree / 2 {
            powers.push(powers[k].mul(&a2));
        }
        let mut odd = VnlMatrix::zeros(n, n);
        let mut even = VnlMatrix::zeros(n, n);
        for j in (1..=degree).rev().step_by(2) {
            added(&mut odd, c[j], &powers[(j - 1) / 2]);
        }
        for j in (0..degree).rev().step_by(2) {
            added(&mut even, c[j], &powers[j / 2]);
        }
        (a.mul(&odd), even)
    } else {
        let a4 = a2.mul(&a2);
        let a6 = a2.mul(&a4);
        let of = |terms: [(f64, &VnlMatrix); 3]| {
            let mut to = terms[0].1.clone();
            to.data.iter_mut().for_each(|v| *v *= terms[0].0);
            added(&mut to, terms[1].0, terms[1].1);
            added(&mut to, terms[2].0, terms[2].1);
            to
        };
        let rest = |mut m: VnlMatrix, from: [f64; 4]| {
            for (by, power) in from.into_iter().zip([&a6, &a4, &a2, &one]) {
                added(&mut m, by, power);
            }
            m
        };
        let odd = a6.mul(&of([(c[13], &a6), (c[11], &a4), (c[9], &a2)]));
        let odd = rest(odd, [c[7], c[5], c[3], c[1]]);
        let even = a6.mul(&of([(c[12], &a6), (c[10], &a4), (c[8], &a2)]));
        (a.mul(&odd), rest(even, [c[6], c[4], c[2], c[0]]))
    };
    let mut left = u.clone();
    left.data
        .iter_mut()
        .zip(&v.data)
        .for_each(|(u, v)| *u = -*u + v);
    let mut right = u;
    right
        .data
        .iter_mut()
        .zip(&v.data)
        .for_each(|(u, v)| *u += v);
    let s = vnl_svd_full(&left.data, n, n);
    if s.never_returns() {
        return Err(end(p, "MatrixExp: a system without a solution"));
    }
    // V (W^-1 (U^T B))
    let mut to = VnlMatrix::zeros(n, n);
    for c in 0..n {
        let turned: Vec<f64> = (0..n)
            .map(|k| {
                let sum = (0..n).fold(0.0, |sum, r| sum + s.u[r + n * k] * right.at(r, c));
                if s.w[k] == 0.0 {
                    0.0
                } else {
                    sum * (1.0 / s.w[k])
                }
            })
            .collect();
        for r in 0..n {
            *to.at_mut(r, c) = (0..n).fold(0.0, |sum, k| sum + s.v[r + n * k] * turned[k]);
        }
    }
    Ok(to)
}

#[cfg(test)]
mod tests {
    use super::*;
    use larmorx_core::defects::UpstreamDefects;
    use larmorx_fs_core::Environment;

    fn close(a: &VnlMatrix, b: &VnlMatrix, limit: f64) {
        let far = a.sub(b).fro_norm();
        assert!(far < limit, "{far} {a:?} {b:?}");
    }

    fn of(v: [f64; 9]) -> VnlMatrix {
        VnlMatrix {
            rows: 3,
            cols: 3,
            data: v.to_vec(),
        }
    }

    #[test]
    fn logarithm_and_exponential_undo_each_other() {
        let out = || Box::new(Vec::new());
        let p = &mut Process::new(Environment::default(), UpstreamDefects::Fix, out(), out());
        let all = [
            of([1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0]),
            of([1.02, 0.05, -0.01, -0.04, 0.97, 0.03, 0.02, -0.02, 1.01]),
            of([2.5, 0.3, 0.1, 0.0, 0.9, 0.2, 0.1, 0.0, 0.4]),
            of([0.36, 0.48, -0.8, -0.8, 0.6, 0.0, 0.48, 0.64, 0.6]),
            // two groups, one of two eigenvalues
            of([3.0, 1.0, 0.5, 0.0, 1.0, 0.7, 0.0, 0.0, 1.02]),
            of([1.0, 0.7, 0.4, 0.0, 1.02, 1.3, 0.0, 0.0, 4.0]),
        ];
        for m in &all {
            let log = logarithm(p, m).expect("a logarithm");
            close(&exponential(p, &log).expect("an exponential"), m, 1e-12);
        }
        // a rotation's logarithm holds its axis times its angle
        let (s, c) = (0.3f64.sin(), 0.3f64.cos());
        let turn = of([c, -s, 0.0, s, c, 0.0, 0.0, 0.0, 1.0]);
        let log = logarithm(p, &turn).expect("a logarithm");
        close(
            &log,
            &of([0.0, -0.3, 0.0, 0.3, 0.0, 0.0, 0.0, 0.0, 0.0]),
            1e-14,
        );
        // and the mean of it and nothing is half of it
        let half = geometric_mean(p, &[all[0].clone(), turn]).expect("a mean");
        let (s, c) = (0.15f64.sin(), 0.15f64.cos());
        close(&half, &of([c, -s, 0.0, s, c, 0.0, 0.0, 0.0, 1.0]), 1e-14);
        // a large one is squared
        let big = of([7.0, 1.0, 0.0, 0.0, 6.5, 2.0, 0.3, 0.0, 6.0]);
        let e = exponential(p, &big).expect("an exponential");
        close(&logarithm(p, &e).expect("a logarithm"), &big, 1e-9);
    }
}
