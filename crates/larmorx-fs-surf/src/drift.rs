// SPDX-License-Identifier: Apache-2.0
//! How evenly neighbours have moved (`mris_register -lap`), and a movement that turns no face over (`-topology`), as
//! `specs/mris_register.md` §3c words them.

use crate::real::{Exact as E, Real, three};
use crate::shape::{Four, Shape};

fn less(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    std::array::from_fn(|k| E::sub(a[k], b[k]))
}

impl Shape {
    /// Numbers of the vertices averaged with their neighbours', `passes` times.
    pub fn average_numbers(&self, v: &mut [f32], passes: i32) {
        let mut all: Vec<Four> = v.iter().map(|&x| [x, 0.0, 0.0, 0.0]).collect();
        self.average_steps(&mut all, passes);
        for (x, q) in v.iter_mut().zip(all) {
            *x = q[0];
        }
    }

    /// How far each vertex is from where it was.
    fn moved_from(&self, from: &[Four]) -> Vec<[f32; 3]> {
        let pairs = self.at.iter().zip(from);
        pairs.map(|(q, was)| less(three(q), three(was))).collect()
    }

    /// The squared differences between every vertex's move and its neighbours', summed.
    pub fn drift_error(&self, from: &[Four]) -> f64 {
        let moves = self.moved_from(from);
        let scale = self.energy_scale();
        let mut sum = 0.0;
        for v in self.in_file_order() {
            if self.is_ripped(v) {
                continue;
            }
            let mut sum_here = 0.0;
            for &w in self.rings.within(v, self.rings.used(v)) {
                let [on, own] = [moves[w as usize], moves[v]].map(|m| m.map(E::wide));
                let square = std::array::from_fn::<f64, 3, _>(|k| {
                    let d = E::sub64(on[k], own[k]);
                    E::mul64(d, d)
                });
                let square = E::add64(E::add64(square[0], square[1]), square[2]);
                sum_here = E::add64(sum_here, E::mul64(scale, square));
            }
            sum = E::add64(sum, sum_here);
        }
        sum
    }

    /// The movement that evens them out, added to `steps`.
    pub fn pull_to_even_moves(&self, steps: &mut [Four], from: &[Four], weight: f64) {
        if weight.abs() < f64::from(f32::EPSILON) {
            return;
        }
        let moves = self.moved_from(from);
        for (v, step) in steps.iter_mut().enumerate() {
            if self.is_ripped(v) {
                continue;
            }
            let (mut sum, mut n) = ([0f32; 3], 0);
            for &w in self.rings.within(v, self.rings.used(v)) {
                if self.is_ripped(w as usize) {
                    continue;
                }
                let d = less(moves[w as usize], moves[v]);
                sum = std::array::from_fn(|k| E::add(sum[k], d[k]));
                n += 1;
            }
            if n == 0 {
                continue;
            }
            for k in 0..3 {
                let by = E::div64(E::mul64(weight, E::wide(sum[k])), f64::from(n));
                step[k] = E::add(step[k], E::narrow(by));
            }
        }
    }

    /// `MRISapplyTopologyPreservingGradient`'s place in a line minimization: each vertex in turn, from where those before it stand now,
    /// as far along its step as turns none of its faces over, on the sphere of 100 mm. The folded faces and their area, before and
    /// after.
    pub fn step_without_folding(&mut self, steps: &[Four], by: f64) -> [(i32, f64); 2] {
        let before = self.folded_now();
        const PARTS: [f32; 6] = [1.0, 0.8, 0.6, 0.4, 0.2, 0.0];
        let mesh = self.mesh.clone();
        for (v, own) in steps.iter().enumerate() {
            if self.is_ripped(v) {
                continue;
            }
            let from = onto(three(&self.at[v]));
            let step: [f32; 3] = std::array::from_fn(|k| E::narrow(E::mul64(E::wide(own[k]), by)));
            let to = |q: f32| onto(std::array::from_fn(|k| E::add(from[k], E::mul(q, step[k]))));
            let mut part = 0;
            for corner in mesh.corners().of(v) {
                let face = mesh.faces()[corner.face()];
                let place = corner.place();
                let area = |at: [f32; 3]| {
                    let mut c = face.map(|w| three(&self.at[w as usize]));
                    c[place] = at;
                    c.rotate_left(place);
                    signed_area(c)
                };
                if area(from) <= 0.0 {
                    continue;
                }
                while part + 1 < PARTS.len() && area(to(PARTS[part])) <= 0.0 {
                    part += 1;
                }
            }
            let there = to(PARTS[part]);
            self.at[v][..3].copy_from_slice(&there);
        }
        [before, self.folded_now()]
    }

    /// The faces turned over at the present places, and their area.
    fn folded_now(&self) -> (i32, f64) {
        let areas = self.mesh.faces().iter();
        let areas = areas.map(|f| signed_area(f.map(|w| three(&self.at[w as usize]))));
        areas
            .filter(|&a| a <= 0.0)
            .fold((0, 0.0), |(n, sum), a| (n + 1, E::add64(sum, E::wide(a))))
    }
}

/// A place moved along its ray onto the sphere of 100 mm. (FreeSurfer rounds it in some other way: its energies differ from ours by
/// 1e-7 of themselves after the first such step.)
fn onto(q: [f32; 3]) -> [f32; 3] {
    let c = q.map(E::wide);
    let far = E::sqrt64(E::add64(
        E::add64(E::mul64(c[0], c[0]), E::mul64(c[1], c[1])),
        E::mul64(c[2], c[2]),
    ));
    let d = if far.abs() < f64::from(f32::EPSILON) {
        0.0
    } else {
        E::sub64(1.0, E::div64(100.0, far))
    };
    c.map(|c| E::narrow(E::sub64(c, E::mul64(d, c))))
}

/// A triangle's area, negative where the origin lies on its outer side.
fn signed_area([a, b, c]: [[f32; 3]; 3]) -> f32 {
    let (u, v) = (less(b, a), less(c, a));
    let n = [
        E::sub(E::mul(u[1], v[2]), E::mul(u[2], v[1])),
        E::sub(E::mul(u[2], v[0]), E::mul(u[0], v[2])),
        E::sub(E::mul(u[0], v[1]), E::mul(u[1], v[0])),
    ];
    let dot = |a: [f32; 3], b: [f32; 3]| {
        E::add(
            E::add(E::mul(a[0], b[0]), E::mul(a[1], b[1])),
            E::mul(a[2], b[2]),
        )
    };
    let area = E::div(E::sqrt(dot(n, n)), 2.0);
    if dot(a, n) < 0.0 { -area } else { area }
}
