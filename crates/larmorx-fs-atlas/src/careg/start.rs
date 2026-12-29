// SPDX-License-Identifier: Apache-2.0
//! `-align`'s new linear start (§4.13): the nodes are drawn to where their structures' affines put them, by affines of
//! all nodes together, a tenth of the way each, and by steps of the nodes on their own.
//!
//! FreeSurfer loses the places the nodes are drawn to after its first affine step (FS-2460), so that one step of a
//! tenth is all it makes; here they stay, unless `reproduce` asks for its way.

use larmorx_core::defects::FS_2460;
use larmorx_fs_core::Process;
use larmorx_fs_core::maths::Returned;
use larmorx_fs_core::maths::matrix::{MATRIX_REAL, Matrix};
use rayon::prelude::*;

use crate::careg::terms::Extra;
use crate::descent::RegSettings;
use crate::em::affine::{self, Mat, single};
use crate::em::cli::{Rows, f};
use crate::em::program::{End, line};
use crate::reg::{D3, P3, Reg, Weights, along};

/// How much of an affine's way the nodes go at once.
const SHARE: f32 = 0.1;
/// A linear step goes on while it gains more than this share of `-tol`.
const LINEAR_TOL: f64 = 0.1;
/// A direction whose share of the drawn nodes' spread is below this is left open by them.
const OPEN: f64 = 1e-11;

/// The place a node is drawn to; `NaN` where nothing draws it.
type Place = [f32; 3];
const NOWHERE: Place = [f32::NAN; 3];

fn single_place(p: &P3) -> Place {
    p.map(|v| v as f32)
}

fn wide_place(p: Place) -> P3 {
    p.map(f64::from)
}

/// The least-squares affine from the nodes that are drawn (`pos`) to their places: with `reproduce` by the
/// pseudo-inverse in single precision, as FreeSurfer takes it; else from the sums in double.
fn fit(p: &mut Process, pos: &[P3], to: &[Place]) -> Result<Rows, End> {
    if p.mode().reproduce() {
        let n = to.iter().filter(|t| !t[0].is_nan()).count() as i32;
        let mut u = Matrix::zeros(4, n, MATRIX_REAL);
        let mut v = Matrix::zeros(4, n, MATRIX_REAL);
        let drawn = pos.iter().zip(to).filter(|(_, t)| !t[0].is_nan());
        for (c, (at, t)) in (1..).zip(drawn) {
            for r in 0..3 {
                u.set(r + 1, c, at[r as usize] as f32);
                v.set(r + 1, c, t[r as usize]);
            }
            u.set(4, c, 1.0);
            v.set(4, c, 1.0);
        }
        let Returned::New(inverse) = p.matrix_svd_pseudo_inverse(&u, None)? else {
            return Ok(single::IDENTITY);
        };
        let Returned::New(m) = p.matrix_multiply(Some(&v), Some(&inverse), None)? else {
            return Ok(single::IDENTITY);
        };
        let row = |r: i32| std::array::from_fn(|c| m.at(r + 1, c as i32 + 1));
        return Ok([row(0), row(1), row(2), single::IDENTITY[3]]);
    }
    // the least change of the identity, `T = I + (V - U) U^+`: what the drawn nodes leave open (all of them in one
    // plane, say) stays as it is; the sums a chunk at a time, added in the chunks' order: one answer for any thread count
    let parts: Vec<[Mat; 2]> = pos
        .par_chunks(1 << 14)
        .zip(to.par_chunks(1 << 14))
        .map(|(pos, to)| {
            let mut s = [[[0.0f64; 4]; 4]; 2];
            for (at, t) in pos.iter().zip(to).filter(|(_, t)| !t[0].is_nan()) {
                let u = [at[0], at[1], at[2], 1.0];
                for r in 0..4 {
                    for c in 0..4 {
                        s[0][r][c] += u[r] * u[c];
                        if r < 3 {
                            s[1][r][c] += (f64::from(t[r]) - u[r]) * u[c];
                        }
                    }
                }
            }
            s
        })
        .collect();
    let mut s = [[[0.0f64; 4]; 4]; 2];
    for q in &parts {
        for (a, b) in s.as_flattened_mut().iter_mut().zip(q.as_flattened()) {
            for c in 0..4 {
                a[c] += b[c];
            }
        }
    }
    let (values, vectors) = larmorx_core::linalg::symmetric_eigen(&s[0]);
    let least = OPEN * values.iter().copied().fold(0.0, f64::max);
    let inverse: Mat = std::array::from_fn(|r| {
        std::array::from_fn(|c| {
            (0..4)
                .filter(|&k| values[k] > least)
                .map(|k| vectors[r][k] * vectors[c][k] / values[k])
                .sum()
        })
    });
    let change = affine::mul(&s[1], &inverse);
    Ok(std::array::from_fn(|r| {
        std::array::from_fn(|c| (f64::from(single::IDENTITY[r][c]) + change[r][c]) as f32)
    }))
}

/// `(1 - SHARE) I + SHARE t`.
fn part_of(t: &Rows) -> Rows {
    std::array::from_fn(|r| {
        std::array::from_fn(|c| (1.0 - SHARE) * single::IDENTITY[r][c] + SHARE * t[r][c])
    })
}

/// The change from `before` to `after` in percent, in single precision.
pub(crate) fn percent(before: f64, after: f64) -> f64 {
    let (a, b) = (before as f32, after as f32);
    f64::from(100.0 * (a - b) / a)
}

impl Reg<'_> {
    /// Every node where `t` puts it.
    fn all_by(&mut self, t: &Rows) {
        let by = |at: &mut P3| *at = wide_place(single::place(t, single_place(at)));
        self.pos.par_iter_mut().with_min_len(4096).for_each(by);
    }

    fn rms_now(&mut self, w: &Weights) -> (f64, usize) {
        let pos = std::mem::take(&mut self.pos);
        let e = self.energy(&pos, w);
        self.pos = pos;
        (self.rms(&e), e.negative)
    }
}

/// The start: each node is drawn to where the first of `structures` with its label puts it. `tag`, the affine the
/// morph's file keeps, follows the first run of linear steps.
pub(crate) fn draw(
    p: &mut Process,
    reg: &mut Reg<'_>,
    s: &RegSettings,
    structures: &[(u16, Rows)],
    tag: &mut Rows,
) -> Result<(), End> {
    let of = |label: u16| structures.iter().find(|q| q.0 == label).map(|q| &q.1);
    let mut to: Vec<Place> = (reg.pos.par_iter())
        .zip(&reg.label)
        .with_min_len(4096)
        .map(|(at, &label)| of(label).map_or(NOWHERE, |m| single::place(m, single_place(at))))
        .collect();
    if to.par_iter().all(|t| t[0].is_nan()) {
        return Ok(());
    }
    p.note(
        &FS_2460,
        "-align's new start keeps the places the nodes are drawn to (FreeSurfer loses them after the first of its steps)",
    );
    let forgets = p.mode().reproduce();
    reg.clear_label_nodes();
    reg.label_energy = 0.0;
    reg.reset_metric();
    let whole = Weights {
        l_ll: s.l_ll,
        l_jacobian: s.l_jacobian,
        l_smoothness: s.l_smoothness_base,
        l_label: s.l_label,
        exp_k: s.exp_k,
        max_grad: s.max_grad,
        extra: s.extra,
    };
    let together = Weights {
        l_smoothness: 0.0,
        // (the ways between the nodes are not counted here)
        extra: Extra {
            distance: 0.0,
            ..s.extra
        },
        ..whole
    };
    // the nodes' own steps: drawn, smooth and unfolded, whatever the image says
    let own = Weights {
        l_ll: 0.0,
        l_label: 0.0,
        extra: Extra::default(),
        ..whole
    };
    let invalid = (0..reg.pos.len())
        .filter(|&i| !reg.counts(i) || (reg.a1o[i].is_nan() && reg.a2o[i].is_nan()))
        .count();
    let (mut number, mut first) = (0, true);
    let mut averages = s.averages;
    for _ in 0..=s.levels {
        if averages < 1 {
            break;
        }
        loop {
            // the nodes together
            loop {
                let mut t = part_of(&fit(p, &reg.pos, &to)?);
                if let Some(d) = crate::diag::text("LARMORX_CAREG_LIN") {
                    let b: Vec<u8> = reg
                        .pos
                        .as_flattened()
                        .iter()
                        .flat_map(|v| v.to_le_bytes())
                        .collect();
                    std::fs::write(format!("{d}/o{number}"), b).unwrap();
                    let b: Vec<u8> = t
                        .as_flattened()
                        .iter()
                        .flat_map(|v| v.to_le_bytes())
                        .collect();
                    std::fs::write(format!("{d}/oT{number}"), b).unwrap();
                }
                let (before, _) = reg.rms_now(&together);
                reg.all_by(&t);
                let (mut rms, mut negative) = reg.rms_now(&together);
                let gain = percent(before, rms);
                // (no number is no gain either)
                if gain.is_nan() || gain <= 0.0 {
                    line(p, "rms increased - undoing step...");
                    // (undone by the inverse, as FreeSurfer does: the nodes come back but for a rounding, which its
                    // next steps multiply)
                    reg.all_by(&single::inverse(&t).unwrap_or(single::IDENTITY));
                    (rms, negative) = reg.rms_now(&whole);
                    t = single::IDENTITY;
                }
                line(
                    p,
                    format!(
                        "{number:04}: dt=0.000000, rms={} ({}%), neg={negative}, invalid={invalid}, LIN",
                        f("%2.3f", rms),
                        f("%2.3f", gain)
                    ),
                );
                number += 1;
                if first {
                    reg.start_here();
                    if forgets {
                        for (t, at) in to.iter_mut().zip(&reg.pos) {
                            if !t[0].is_nan() {
                                *t = single_place(at);
                            }
                        }
                    }
                    *tag = single::mul(&t, tag);
                    let det = larmorx_core::vnl_fixed::determinant::<f32>(tag.as_flattened(), 4);
                    line(
                        p,
                        format!(
                            "det of total affine transform updated to be {}",
                            f("%2.3f", f64::from(det))
                        ),
                    );
                }
                if gain.is_nan() || gain <= LINEAR_TOL * s.tol {
                    break;
                }
            }
            first = false;
            // each on its own
            let (before, _) = reg.rms_now(&whole);
            reg.drawn_to = std::mem::take(&mut to);
            let mut g = reg.gradient_inside(&own, averages);
            to = std::mem::take(&mut reg.drawn_to);
            let (dt, _) = reg.searched_step(&g, &whole, s.dt, s.averages, s.noneg, None);
            reg.pos
                .par_iter_mut()
                .zip(&g)
                .with_min_len(4096)
                .for_each(|(at, g)| *at = along(*at, *g, dt as f32));
            let mut last: Vec<D3> = Vec::new();
            reg.relieve(p, &whole, s, &mut g, &mut last);
            reg.recycle(g);
            let (after, _) = reg.rms_now(&whole);
            number += 1;
            let gain = percent(before, after);
            if gain.is_nan() || gain <= s.tol {
                break;
            }
        }
        averages /= 4;
    }
    Ok(())
}

#[cfg(test)]
mod tests50 {
    use super::*;
    #[test]
    fn t_of_the_author() {
        let s = std::env::var("LIN50").unwrap();
        let read = |n: String| -> Vec<f32> {
            std::fs::read(format!("{s}/{n}"))
                .unwrap()
                .chunks(4)
                .map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
                .collect()
        };
        for n in [0, 2, 4, 6] {
            let pos: Vec<P3> = read(format!("p{n}"))
                .chunks(3)
                .map(|c| [c[0], c[1], c[2]].map(f64::from))
                .collect();
            let to: Vec<Place> = read(format!("t{n}"))
                .chunks(3)
                .map(|c| [c[0], c[1], c[2]])
                .collect();
            let want = read(format!("T{n}"));
            let mut p = Process::silent(
                Default::default(),
                larmorx_core::defects::UpstreamDefects::Reproduce,
            );
            let t = part_of(&fit(&mut p, &pos, &to).ok().unwrap());
            let same = t
                .as_flattened()
                .iter()
                .zip(&want)
                .filter(|(a, b)| a == b)
                .count();
            println!(
                "{n}: {same} of 12\n {:?}\n {want:?}",
                &t.as_flattened()[..12]
            );
        }
    }
}
