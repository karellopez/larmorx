// SPDX-License-Identifier: Apache-2.0
//! A step by line minimization (`specs/mris_inflate.md` §4b: `-lm`).

use larmorx_fs_core::maths::matrix::{MATRIX_REAL, Matrix};
use larmorx_fs_core::sse;
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::shape::{Four, Shape};

use super::inflation::Inflation;
use super::options::text;

/// The longest move of a vertex, over which the longest step is measured, mm.
const REACH: f64 = (122f32 / 10.0) as f64;

impl Inflation {
    /// The energy of the surface moved `t` along the gradient; the positions are put back.
    pub fn energy_at(&mut self, p: &mut Process, gradient: &[Four], t: f64) -> Result<f64, Stop> {
        let kept = self.shape.at.clone();
        self.shape.place(moved(&self.shape, gradient, t));
        if self.project {
            self.shape.project_back_to_measure();
        }
        if self.only_distances_error(p) {
            self.shape.measure_for_look(p)?;
        } else {
            let distances = self.needs_distances();
            self.shape.measure_for_steps(p, distances)?;
        }
        let e = self.energy(p)?;
        self.shape.at = kept;
        Ok(e)
    }

    /// The vertices moved `t` along the gradient.
    pub fn step_along(&mut self, gradient: &[Four], t: f64) {
        let at = moved(&self.shape, gradient, t);
        self.shape.place(at);
    }

    /// One step of the length that gives the lowest energy of the few tried.
    pub fn line_step(&mut self, p: &mut Process, gradient: &[Four]) -> Result<f64, Stop> {
        let (mut most, mut sum, mut n) = (0f64, 0f64, 0i32);
        for v in self.shape.in_file_order() {
            if self.shape.is_ripped(v) {
                continue;
            }
            let d = &gradient[v];
            let q = f64::from(d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
            sum += q;
            n += 1;
            if q > most {
                most = q;
            }
        }
        if most.abs() < f64::from(f32::EPSILON) {
            return Ok(0.0);
        }
        let mean = sum / f64::from(n);
        let longest = if self.project {
            REACH / mean
        } else {
            100.0 * REACH / most
        };
        let shortest = 0.001 / mean;
        let here = match self.known {
            Some(e) => e,
            None => self.energy(p)?,
        };
        let (mut best, mut lowest) = (0.0, here);
        let mut t = shortest;
        while t < longest {
            let e = self.energy_at(p, gradient, t)?;
            if e <= lowest {
                (best, lowest) = (t, e);
            }
            t *= 10.0;
        }
        if best.abs() < f64::from(f32::EPSILON) {
            best = shortest / 10.0;
            lowest = self.energy_at(p, gradient, best)?;
        }
        let half = best / 2.0;
        let mut tried = vec![(best - half, 0.0), (best, lowest), (best + half, 0.0)];
        for k in [0, 2] {
            tried[k].1 = self.energy_at(p, gradient, tried[k].0)?;
        }
        let fit = lowest_of(p, &tried)?;
        // (without a parabola nobody asks whether staying is better)
        if fit.is_some() {
            tried.push((0.0, here));
        }
        if let Some((a, b)) = fit
            && a.is_finite()
            && a.abs() >= f32::EPSILON
        {
            let t = f64::from(sse::div32(-b, a));
            if t < 10.0 * best && t > best / 10.0 {
                let e = self.energy_at(p, gradient, t)?;
                tried.push((t, e));
            }
        }
        let mut chosen = tried[0];
        for &c in &tried[1..] {
            if c.1 < chosen.1 {
                chosen = c;
            }
        }
        let t = chosen.0;
        if self.careful {
            let said = self.shape.step_without_folding(gradient, t);
            for ((n, area), when) in said.into_iter().zip(["before", "after"]) {
                let area = text("%f", area);
                p.put_err(format!("{when} : neg = {n} - area = {area} \n").as_bytes());
            }
            return Ok(t);
        }
        let at = moved(&self.shape, gradient, t);
        self.shape.place(at);
        Ok(t)
    }
}

/// The parabola through the energies of three steps: its two first numbers.
pub(crate) fn lowest_of(p: &mut Process, tried: &[(f64, f64)]) -> Result<Option<(f32, f32)>, Stop> {
    let mut x = Matrix::zeros(3, 3, MATRIX_REAL);
    let mut y = Matrix::zeros(3, 1, MATRIX_REAL);
    for (i, &(t, e)) in tried.iter().enumerate() {
        let i = i as i32 + 1;
        x.set(i, 1, (t * t) as f32);
        x.set(i, 2, (2.0 * t) as f32);
        x.set(i, 3, 1.0);
        y.set(i, 1, e as f32);
    }
    let Some(across) = p.matrix_transpose(&x, None)?.new_object() else {
        return Ok(None);
    };
    let Some(both) = p
        .matrix_multiply(Some(&across), Some(&x), None)?
        .new_object()
    else {
        return Ok(None);
    };
    let Some(inverse) = p.matrix_inverse(Some(&both), None)?.new_object() else {
        p.put_err(b"singular matrix in quadratic form\n");
        return Ok(None);
    };
    let Some(right) = p
        .matrix_multiply(Some(&across), Some(&y), None)?
        .new_object()
    else {
        return Ok(None);
    };
    Ok(p.matrix_multiply(Some(&inverse), Some(&right), None)?
        .new_object()
        .map(|m| (m.at(1, 1), m.at(2, 1))))
}

/// (a ripped vertex stays)
fn moved(s: &Shape, gradient: &[Four], t: f64) -> Vec<Four> {
    (s.at.iter().zip(gradient).enumerate())
        .map(|(v, (p, d))| {
            if s.is_ripped(v) {
                return *p;
            }
            let to = |k: usize| (f64::from(p[k]) + t * f64::from(d[k])) as f32;
            [to(0), to(1), to(2), 0.0]
        })
        .collect()
}
