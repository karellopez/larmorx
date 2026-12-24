// SPDX-License-Identifier: Apache-2.0
//! The linear system of a step, solved by conjugate gradients (Hestenes and Stiefel 1952) with
//! each vertex's own 2 by 2 block as the preconditioner, stopped early (a step need not be exact:
//! Dembo, Eisenstat and Steihaug 1982).

use rayon::prelude::*;

use crate::energy::System;
use crate::{PIECE, fill, sum};

type V2 = [f64; 2];

/// What [`Solver::solve`] did.
#[derive(Clone, Copy, Debug)]
pub struct Solved {
    pub iterations: usize,
    /// The residual's size over the right-hand side's.
    pub residual: f64,
}

/// The vectors conjugate gradients needs, kept from one step to the next.
#[derive(Default)]
pub struct Solver {
    /// The step: each vertex's two numbers along its frame.
    pub step: Vec<V2>,
    r: Vec<V2>,
    p: Vec<V2>,
    ap: Vec<V2>,
    inverse: Vec<[f64; 3]>,
}

impl Solver {
    /// Solves `(matrix + damping times its diagonal) step = -slope` until the residual is
    /// `tolerance` of the right-hand side or `most` iterations are done.
    pub fn solve(
        &mut self,
        system: &System,
        ring: &[[u32; 6]],
        damping: f64,
        tolerance: f64,
        most: usize,
    ) -> Solved {
        let n = system.own.len();
        let more = 1.0 + damping;
        self.inverse.resize(n, [0.0; 3]);
        fill(&mut self.inverse, |i| {
            let [a, b, _, c] = system.own[i];
            let (a, c) = (a * more, c * more);
            let d = a * c - b * b;
            if d > 0.0 {
                [c / d, -b / d, a / d]
            } else {
                [0.0; 3]
            }
        });
        let inverse = &self.inverse;
        let precondition = |i: usize, r: V2| {
            let [a, b, c] = inverse[i];
            [a * r[0] + b * r[1], b * r[0] + c * r[1]]
        };
        self.step.clear();
        self.step.resize(n, [0.0; 2]);
        self.r.resize(n, [0.0; 2]);
        self.p.resize(n, [0.0; 2]);
        self.ap.resize(n, [0.0; 2]);
        fill(&mut self.r, |i| [-system.slope[i][0], -system.slope[i][1]]);
        fill(&mut self.p, |i| precondition(i, self.r[i]));
        let [start, mut rz] = sum(n, |i| {
            let (r, p) = (self.r[i], self.p[i]);
            [r[0] * r[0] + r[1] * r[1], r[0] * p[0] + r[1] * p[1]]
        });
        let mut left = start;
        let mut iterations = 0;
        while iterations < most && left > tolerance * tolerance * start && rz > 0.0 {
            let p = &self.p;
            // the matrix times p, and p times that, piece by piece
            let pap: Vec<f64> = self
                .ap
                .par_chunks_mut(PIECE)
                .enumerate()
                .map(|(piece, ap)| {
                    let mut s = 0.0;
                    for (k, out) in ap.iter_mut().enumerate() {
                        let i = piece * PIECE + k;
                        let [a, b, c, d] = system.own[i];
                        let v = p[i];
                        let mut x = more * a * v[0] + b * v[1];
                        let mut y = c * v[0] + more * d * v[1];
                        for (m, &j) in system.off[i].iter().zip(&ring[i]) {
                            let v = p[j as usize];
                            x += m[0] * v[0] + m[1] * v[1];
                            y += m[2] * v[0] + m[3] * v[1];
                        }
                        *out = [x, y];
                        s += v[0] * x + v[1] * y;
                    }
                    s
                })
                .collect();
            let pap: f64 = pap.iter().sum();
            if pap <= 0.0 {
                break;
            }
            let alpha = rz / pap;
            let (ap, inverse) = (&self.ap, &self.inverse);
            let sums: Vec<[f64; 2]> = self
                .step
                .par_chunks_mut(PIECE)
                .zip(self.r.par_chunks_mut(PIECE))
                .enumerate()
                .map(|(piece, (step, r))| {
                    let mut s = [0.0; 2];
                    for k in 0..step.len() {
                        let i = piece * PIECE + k;
                        step[k][0] += alpha * p[i][0];
                        step[k][1] += alpha * p[i][1];
                        r[k][0] -= alpha * ap[i][0];
                        r[k][1] -= alpha * ap[i][1];
                        let [a, b, c] = inverse[i];
                        let v = r[k];
                        let z = [a * v[0] + b * v[1], b * v[0] + c * v[1]];
                        s[0] += v[0] * v[0] + v[1] * v[1];
                        s[1] += v[0] * z[0] + v[1] * z[1];
                    }
                    s
                })
                .collect();
            let (mut rr, mut next) = (0.0, 0.0);
            for s in sums {
                rr += s[0];
                next += s[1];
            }
            left = rr;
            let beta = next / rz;
            rz = next;
            let r = &self.r;
            self.p
                .par_chunks_mut(PIECE)
                .enumerate()
                .for_each(|(piece, p)| {
                    for (k, p) in p.iter_mut().enumerate() {
                        let i = piece * PIECE + k;
                        let [a, b, c] = inverse[i];
                        let v = r[i];
                        p[0] = a * v[0] + b * v[1] + beta * p[0];
                        p[1] = b * v[0] + c * v[1] + beta * p[1];
                    }
                });
            iterations += 1;
        }
        Solved {
            iterations,
            residual: (left / start.max(1e-300)).sqrt(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::icosphere::Icosphere;

    /// A system on a mesh, its rows heavier than their neighbours': the solution it was made from
    /// comes back.
    #[test]
    fn a_system_is_solved() {
        let ico = Icosphere::new(3);
        let level = &ico.levels[3];
        let n = level.vertices;
        let truth: Vec<V2> = (0..n)
            .map(|i| [(i % 7) as f64 - 3.0, ((i * i) % 5) as f64 - 2.0])
            .collect();
        let mut system = System {
            own: vec![[4.0, 0.5, 0.5, 3.0]; n],
            off: vec![[[0.0; 4]; 6]; n],
            slope: vec![[0.0; 2]; n],
            frames: Vec::new(),
        };
        for i in 0..n {
            for k in 0..6 {
                if level.ring[i][k] as usize != i {
                    system.off[i][k] = [-0.3, 0.1, 0.1, -0.25];
                }
            }
        }
        for i in 0..n {
            let [a, b, c, d] = system.own[i];
            let v = truth[i];
            let mut s = [a * v[0] + b * v[1], c * v[0] + d * v[1]];
            for (m, &j) in system.off[i].iter().zip(&level.ring[i]) {
                let v = truth[j as usize];
                s[0] += m[0] * v[0] + m[1] * v[1];
                s[1] += m[2] * v[0] + m[3] * v[1];
            }
            system.slope[i] = [-s[0], -s[1]];
        }
        let mut solver = Solver::default();
        let done = solver.solve(&system, &level.ring, 0.0, 1e-10, 500);
        assert!(done.residual <= 1e-10 && done.iterations < 200, "{done:?}");
        for (a, b) in solver.step.iter().zip(&truth) {
            assert!((a[0] - b[0]).abs() < 1e-7 && (a[1] - b[1]).abs() < 1e-7);
        }
        // stopped early, it has at least begun
        let early = solver.solve(&system, &level.ring, 0.0, 0.1, 500);
        assert!(early.residual <= 0.1 && early.iterations < done.iterations);
    }
}
