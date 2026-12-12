// SPDX-License-Identifier: Apache-2.0
//! The descent (spec §4.6), the searched step and the unfolding (§4.7), and one registration's
//! schedule of levels and blurs (§4.5).

use std::time::Instant;

use larmorx_fs_core::Process;
use larmorx_fs_core::clib::printf::sprintf_f64;
use rayon::prelude::*;

use crate::image::{Image, blur};
use crate::reg::{P3, Reg, Weights};

fn f(fmt: &str, v: f64) -> String {
    String::from_utf8_lossy(&sprintf_f64(fmt.as_bytes(), v)).into_owned()
}

fn line(p: &mut Process, text: impl AsRef<[u8]>) {
    p.put_out(text.as_ref());
    p.put_out(b"\n");
}

/// One registration's settings (§4.5's table).
#[derive(Clone, Copy, Debug)]
pub struct RegSettings {
    pub tol: f64,
    pub l_smoothness_base: f64,
    pub l_label: f64,
    pub l_ll: f64,
    pub l_jacobian: f64,
    pub exp_k: f64,
    /// The no-folds rule (registrations 1 and 2).
    pub no_folds: bool,
    pub averages: i32,
    pub levels: i32,
    pub niterations: i32,
    pub sigma: f64,
    pub dt: f64,
    pub momentum: f64,
    pub nsmall: i32,
    pub reset_averages: i32,
    pub min_averages: i32,
    pub label_dist: f64,
    /// 0 both, 1 fixed, 2 optimal.
    pub integration: i32,
    pub spacing: i32,
}

/// The weights of a level.
fn weights(s: &RegSettings, l_smoothness: f64) -> Weights {
    Weights {
        l_ll: s.l_ll,
        l_jacobian: s.l_jacobian,
        l_smoothness,
        l_label: s.l_label,
        exp_k: s.exp_k,
    }
}

impl Reg<'_> {
    /// The nodes left negative at positions `p` (§4.4.1).
    pub fn negative_nodes(&self, p: &[P3]) -> Vec<bool> {
        let [_, ny, nz] = self.dims;
        (0..p.len())
            .into_par_iter()
            .with_min_len(4096)
            .map(|i| {
                let (a1, a2) = self.node_volumes(p, i / (ny * nz), (i / nz) % ny, i % nz);
                (!a1.is_nan() && a1 <= 0.0 && self.a1o[i] > 0.0)
                    || (!a2.is_nan() && a2 <= 0.0 && self.a2o[i] > 0.0)
            })
            .collect()
    }

    /// The searched step (§4.7): candidates `b, 4b, 16b, ...` up to `B`, restarts, and the
    /// parabola's refinement; 0 when no candidate lowers the RMS.
    fn searched_step(
        &mut self,
        g: &[P3],
        w: &Weights,
        base: f64,
        no_folds: bool,
        scratch: &mut Vec<P3>,
    ) -> f64 {
        let pos = std::mem::take(&mut self.pos);
        self.pos = pos;
        let e0 = {
            let pos = self.pos.clone();
            self.energy(&pos, w)
        };
        let r0 = self.rms(&e0);
        let mut b = base / 2560.0;
        let mut big = base * 25600.0;
        let mut restarts = 0;
        let mut neg_restart = false;
        let (mut best_dt, mut best_r);
        loop {
            best_dt = 0.0;
            best_r = r0;
            let mut dt = b;
            let mut first = true;
            let mut restart_neg = false;
            while dt <= big {
                self.moved(g, dt, None, scratch);
                let e = self.energy(scratch, w);
                if no_folds && e.negative > 0 {
                    if first && !neg_restart {
                        neg_restart = true;
                        restart_neg = true;
                    }
                    break;
                }
                let r = self.rms(&e);
                if r < best_r {
                    best_r = r;
                    best_dt = dt;
                }
                if best_dt == big {
                    big *= 10.0;
                }
                dt *= 4.0;
                first = false;
            }
            if restart_neg {
                b /= 10.0;
                continue;
            }
            if best_dt == b && restarts < 10 {
                b /= 100.0;
                restarts += 1;
                continue;
            }
            break;
        }
        if best_dt > 0.0 {
            let star = best_dt;
            let mut pairs = vec![(star, best_r)];
            for k in [0.8, 0.6, 1.2, 1.4] {
                let t = k * star;
                self.moved(g, t, None, scratch);
                let e = self.energy(scratch, w);
                let r = self.rms(&e);
                pairs.push((t, r));
                if r < best_r && (!no_folds || e.negative == 0) {
                    best_r = r;
                    best_dt = t;
                }
            }
            if let Some(t) = parabola_minimum(&pairs) {
                self.moved(g, t, None, scratch);
                let e = self.energy(scratch, w);
                let r = self.rms(&e);
                if r < best_r && (!no_folds || e.negative == 0) {
                    best_dt = t;
                }
            }
        }
        best_dt
    }

    /// Local unfolding (§4.7): the negative nodes (dilated) take the mean of their 3 x 3 x 3
    /// neighbourhood until none is left. Returns whether none is left.
    fn unfold(&mut self, p: &mut Process, spacing: i32) -> bool {
        let mut neg = self.negative_nodes(&self.pos);
        let mut n = neg.iter().filter(|&&v| v).count();
        if n == 0 {
            return true;
        }
        line(p, format!("iter 0, gcam->neg = {n}"));
        let [nx, ny, nz] = self.dims;
        let mut rounds = 0usize;
        let mut nbhd = 0i32;
        let mut fewest = n;
        let mut stale = 0;
        let mut last = n;
        while n > 0 {
            let dil = (spacing - 2).max(0) + nbhd;
            let mut set = neg.clone();
            for _ in 0..dil {
                set = dilate(&set, self.dims);
            }
            let pos = &self.pos;
            let idx = |x: usize, y: usize, z: usize| (x * ny + y) * nz + z;
            let moves: Vec<(usize, P3)> = (0..pos.len())
                .into_par_iter()
                .with_min_len(4096)
                .filter(|&i| set[i])
                .map(|i| {
                    let (x, y, z) = (i / (ny * nz), (i / nz) % ny, i % nz);
                    let mut s = [0.0f64; 3];
                    let mut c = 0.0;
                    for dx in -1i64..=1 {
                        for dy in -1i64..=1 {
                            for dz in -1i64..=1 {
                                let q = idx(
                                    (x as i64 + dx).clamp(0, nx as i64 - 1) as usize,
                                    (y as i64 + dy).clamp(0, ny as i64 - 1) as usize,
                                    (z as i64 + dz).clamp(0, nz as i64 - 1) as usize,
                                );
                                for a in 0..3 {
                                    s[a] += pos[q][a];
                                }
                                c += 1.0;
                            }
                        }
                    }
                    (i, [s[0] / c, s[1] / c, s[2] / c])
                })
                .collect();
            for (i, v) in moves {
                self.pos[i] = v;
            }
            rounds += 1;
            neg = self.negative_nodes(&self.pos);
            n = neg.iter().filter(|&&v| v).count();
            if n < fewest {
                fewest = n;
                stale = 0;
            } else {
                stale += 1;
                if stale >= 5 {
                    nbhd += 1;
                    if nbhd > 15 {
                        nbhd = 1;
                    }
                    stale = 0;
                }
            }
            if rounds >= 1000 && n >= last {
                break;
            }
            last = n;
        }
        line(
            p,
            format!("after {rounds} iterations, nbhd size={nbhd}, neg = {n}"),
        );
        n == 0
    }

    /// One descent at a fixed blur and averages (§4.6).
    pub fn descent(&mut self, p: &mut Process, s: &RegSettings, w: &Weights, averages: i32) {
        self.label_node.iter_mut().for_each(|v| *v = false);
        self.label_energy = 0.0;
        self.label_dist = s.label_dist;
        let pos = self.pos.clone();
        let e = self.energy(&pos, w);
        let mut rms = self.rms(&e);
        line(p, format!("GCAMRegisterLevel(): init RMS {}", f("%g", rms)));
        let base = ((averages as f64).sqrt() + 1.0) * s.dt;
        let n = self.pos.len();
        let mut searched = s.integration != 1;
        let mut last_dt: Option<f64> = None;
        let mut mom: Vec<P3> = vec![[0.0; 3]; n];
        let mut have_mom = false;
        let mut small = 0;
        let mut end_mark = false;
        let mut good = false;
        let mut c_prev = 0.0f64;
        let mut allowance = s.nsmall;
        let mut tol = s.tol;
        let mut scratch: Vec<P3> = Vec::with_capacity(n);
        for _step in 0..s.niterations.max(0) {
            let g = self.gradient(w, averages);
            let saved = self.pos.clone();
            let (dt, use_mom) = if searched {
                let dt = self.searched_step(&g, w, base, s.no_folds, &mut scratch);
                last_dt = Some(dt);
                (dt, false)
            } else {
                let dt = last_dt.filter(|&d| d > 0.0).unwrap_or(base);
                (dt, have_mom)
            };
            self.moved(
                &g,
                dt,
                if use_mom { Some(&mom) } else { None },
                &mut scratch,
            );
            std::mem::swap(&mut self.pos, &mut scratch);
            if s.no_folds && self.negative_nodes(&self.pos).iter().any(|&v| v) {
                // retried without momentum, then halved up to 50 times
                let mut t = dt;
                let mut ok = false;
                for _ in 0..51 {
                    self.pos.clone_from(&saved);
                    self.moved(&g, t, None, &mut scratch);
                    if !self.negative_nodes(&scratch).iter().any(|&v| v) {
                        std::mem::swap(&mut self.pos, &mut scratch);
                        ok = true;
                        break;
                    }
                    t *= 0.5;
                }
                if !ok {
                    self.pos.clone_from(&saved);
                }
            }
            if !self.unfold(p, s.spacing) {
                line(
                    p,
                    "---------- unfolding failed - restoring original position --------------------",
                );
                self.pos.clone_from(&saved);
            }
            let pos = self.pos.clone();
            let e = self.energy(&pos, w);
            let new_rms = self.rms(&e);
            let c = 100.0 * (rms - new_rms) / rms;
            line(p, "");
            if c <= 0.0 {
                // undone; marks the descent as about to end
                self.pos.clone_from(&saved);
                end_mark = true;
                have_mom = false;
            } else {
                rms = new_rms;
                mom.par_iter_mut()
                    .enumerate()
                    .with_min_len(4096)
                    .for_each(|(i, m)| {
                        *m = [
                            self.pos[i][0] - saved[i][0],
                            self.pos[i][1] - saved[i][1],
                            self.pos[i][2] - saved[i][2],
                        ];
                    });
                have_mom = true;
            }
            let improving_more = c >= c_prev && c != 0.0;
            if c >= tol {
                good = true;
                end_mark = false;
                small = 0;
            } else if !improving_more {
                small += 1;
            }
            if small >= allowance || c <= 0.0 {
                if !good {
                    // without a good step since the last switch: a second such event (or a
                    // step undone, which marks the end itself) ends the descent
                    if end_mark {
                        break;
                    }
                    end_mark = true;
                }
                if s.integration != 0 {
                    if c <= 0.0 {
                        break;
                    }
                } else {
                    searched = !searched;
                    if searched {
                        allowance = s.nsmall;
                        tol = s.tol;
                    } else {
                        allowance = 2;
                        tol = s.tol / 2.0;
                    }
                }
                small = 0;
                have_mom = false;
                good = false;
            }
            c_prev = c;
        }
    }
}

/// The node set grown by one node in every direction (26 neighbours).
fn dilate(set: &[bool], dims: [usize; 3]) -> Vec<bool> {
    let [nx, ny, nz] = dims;
    let mut out = set.to_vec();
    for x in 0..nx {
        for y in 0..ny {
            for z in 0..nz {
                if !set[(x * ny + y) * nz + z] {
                    continue;
                }
                for dx in -1i64..=1 {
                    for dy in -1i64..=1 {
                        for dz in -1i64..=1 {
                            let (a, b, c) = (x as i64 + dx, y as i64 + dy, z as i64 + dz);
                            if a >= 0
                                && b >= 0
                                && c >= 0
                                && a < nx as i64
                                && b < ny as i64
                                && c < nz as i64
                            {
                                out[(a as usize * ny + b as usize) * nz + c as usize] = true;
                            }
                        }
                    }
                }
            }
        }
    }
    out
}

/// The least-squares parabola `r = alpha t^2 + 2 beta t + gamma` through the pairs: its
/// minimum `-beta / alpha` when `alpha` is finite and not 0.
fn parabola_minimum(pairs: &[(f64, f64)]) -> Option<f64> {
    // normal equations for [alpha, 2 beta, gamma]
    let mut m = [[0.0f64; 3]; 3];
    let mut v = [0.0f64; 3];
    for &(t, r) in pairs {
        let row = [t * t, t, 1.0];
        for i in 0..3 {
            for j in 0..3 {
                m[i][j] += row[i] * row[j];
            }
            v[i] += row[i] * r;
        }
    }
    let flat: Vec<f64> = m.iter().flatten().copied().collect();
    let (_, inv) = crate::model::det_inverse(&flat, 3);
    let inv = inv?;
    let sol: Vec<f64> = (0..3)
        .map(|i| (0..3).map(|j| inv[i * 3 + j] * v[j]).sum())
        .collect();
    let (alpha, beta) = (sol[0], sol[1] / 2.0);
    if !alpha.is_finite() || alpha == 0.0 {
        return None;
    }
    Some(-beta / alpha)
}

/// One registration (§4.5): levels of averages, two blurs each, a descent at each.
pub fn register(reg: &mut Reg, p: &mut Process, image: &Image, s: &RegSettings) {
    let t0 = Instant::now();
    line(p, "Starting GCAMregister()");
    p.flush();
    p.put_err(b"label assignment complete, 0 changed (0.00%)\n");
    line(p, format!("npasses = 1, nlevels = {}", s.levels));
    line(p, "#pass# 1 of 1 ************************");
    line(p, "enabling zero nodes");
    let mut a = s.averages;
    for level in (0..s.levels).rev() {
        if a == s.reset_averages {
            line(p, "resetting metric properties...");
            reg.reset_metric();
        }
        let l_s = s.l_smoothness_base / (a as f64 + 1.0);
        line(
            p,
            format!("setting smoothness cost coefficient to {}", f("%2.3f", l_s)),
        );
        let w = weights(s, l_s);
        let mut sigma = s.sigma;
        let mut sub = 0;
        let lt = Instant::now();
        loop {
            line(p, "");
            let tsec = if sub == 0 {
                0.0
            } else {
                lt.elapsed().as_secs_f64()
            };
            line(
                p,
                format!(
                    "#GCAMreg# pass 0 level1 {level} level2 {sub} tsec {} sigma {}",
                    f("%g", tsec),
                    f("%g", sigma)
                ),
            );
            let mut wl = format!("l_jacobian={} ", f("%2.2f", s.l_jacobian));
            if s.l_label != 0.0 {
                wl.push_str(&format!("l_label={} ", f("%2.2f", s.l_label)));
            }
            wl.push_str(&format!(
                "l_log_likelihood={} l_smoothness={} ",
                f("%2.2f", s.l_ll),
                f("%2.2f", l_s)
            ));
            line(p, wl);
            let kind = match s.integration {
                1 => 1,
                2 => 0,
                _ => 2,
            };
            line(
                p,
                format!(
                    "tol={}, dt={}, exp_k={}, momentum={}, levels={}, niter={}, lbl_dist={}, avgs={a}, sigma={},type={kind}, relabel=0, neg={}",
                    f("%2.2e", s.tol),
                    f("%2.2e", s.dt),
                    f("%2.1f", s.exp_k),
                    f("%2.2f", s.momentum),
                    s.levels,
                    s.niterations,
                    f("%2.2f", s.label_dist),
                    f("%2.1f", sigma),
                    if s.no_folds { "no" } else { "yes" }
                ),
            );
            line(p, "");
            line(
                p,
                format!(
                    "blurring input image with Gaussian with sigma={}...",
                    f("%2.3f", sigma)
                ),
            );
            reg.blurred = blur(image, sigma);
            reg.descent(p, s, &w, a);
            sigma /= 4.0;
            sub += 1;
            if sigma < 0.4 {
                break;
            }
        }
        if a < s.min_averages {
            break;
        }
        a /= 4;
    }
    line(
        p,
        format!(
            "GCAMregister done in {} min",
            f("%g", t0.elapsed().as_secs_f64() / 60.0)
        ),
    );
}
