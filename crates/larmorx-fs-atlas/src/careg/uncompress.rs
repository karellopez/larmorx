// SPDX-License-Identifier: Apache-2.0
//! `-uncompress` (§4.12): before a descent, after each of its steps' moves and where it goes back to searched steps,
//! the squeezed nodes (a volume below the share `-rthresh` of its original) are relieved by a descent of its own on
//! the barrier alone.

use larmorx_fs_core::Process;
use rayon::prelude::*;

use crate::careg::terms::Extra;
use crate::descent::RegSettings;
use crate::em::cli::f;
use crate::em::program::line;
use crate::reg::{D3, Reg, Weights, along};

/// A relief makes at most so many rounds, and so many fixed ones before it searches again.
const ROUNDS: usize = 150;
const FIXED_ROUNDS: usize = 11;
/// So many small fixed rounds in a row, with no good round since the last switch, end it.
const SMALL_ROUNDS: usize = 3;

/// The longest of the directions; 1 where all are nothing.
fn longest(g: &[D3]) -> f64 {
    let square = |v: &D3| v.iter().map(|&c| f64::from(c) * f64::from(c)).sum::<f64>();
    let most = g
        .par_iter()
        .with_min_len(4096)
        .map(square)
        .reduce(|| 0.0, f64::max)
        .sqrt();
    if most < 1e-15 { 1.0 } else { most }
}

impl Reg<'_> {
    /// The squeezed nodes at the ratio `q`.
    pub(crate) fn squeezed(&self, q: f64) -> usize {
        let [_, ny, nz] = self.dims;
        (0..self.pos.len())
            .into_par_iter()
            .with_min_len(4096)
            .filter(|&i| {
                if !self.counts(i) {
                    return false;
                }
                let (a1, a2) = self.node_volumes(&self.pos, i / (ny * nz), (i / nz) % ny, i % nz);
                // (a comparison with NaN, a volume the node does not have, is false)
                let below = |a: f64, o: f64| {
                    let (a, o) = (a as f32, o as f32);
                    o >= 1e-15 && f64::from(a / o) < q
                };
                below(a1, self.a1o[i]) || below(a2, self.a2o[i])
            })
            .count()
    }

    /// The relief of the squeezed nodes, with its lines, where there are any: the folded nodes its last round found (also
    /// where that round was taken back for them), `None` where it did nothing. `g` and `last` become its last direction
    /// and its last move, as they stand in the nodes for what follows.
    pub(crate) fn relieve(
        &mut self,
        p: &mut Process,
        w: &Weights,
        s: &RegSettings,
        g: &mut Vec<D3>,
        last: &mut Vec<D3>,
    ) -> Option<usize> {
        let q = s.uncompress?;
        let mut count = self.squeezed(q);
        if count == 0 {
            return None;
        }
        let alone = Weights {
            l_ll: 0.0,
            l_jacobian: 1.0,
            l_smoothness: 0.0,
            l_label: 0.0,
            // (`-MAP` and `-LIKELIHOOD` keep their weights in the relief, `-DIST` and `-area` do not)
            extra: Extra {
                distance: 0.0,
                area: 0.0,
                ..w.extra
            },
            ..*w
        };
        let rms_at = |reg: &mut Self| {
            let pos = std::mem::take(&mut reg.pos);
            let e = reg.energy(&pos, &alone);
            reg.pos = pos;
            (reg.rms(&e), e.negative)
        };
        let (mut rms, negative) = rms_at(self);
        // (a round that folds nodes where none was is taken back under the rule that allows none)
        let no_folds = negative == 0 && s.noneg == 1;
        line(
            p,
            format!(
                " starting rms={}, compressed={count}, removing compressions in lattice....",
                f("%2.5f", rms)
            ),
        );
        let found = self.search_from;
        last.resize(self.pos.len(), [0.0; 3]);
        let (mut searched, mut fixed, mut small, mut good) = (true, 0, 0, false);
        let mut found_folded = negative;
        for round in 1..=ROUNDS {
            self.mending = true;
            let now = self.gradient(&alone, 0);
            self.mending = false;
            self.recycle(std::mem::replace(g, now));
            let dt = if searched {
                let centre = (0.1 * s.voxel).min(0.01 * s.voxel / longest(g));
                self.searched_step(g, &alone, centre, 0, s.noneg, None).0
            } else {
                (0.1 * s.voxel).max(1e-6)
            };
            let kept = if searched { 0.0 } else { s.momentum as f32 };
            self.pos
                .par_iter_mut()
                .zip(last.par_iter_mut())
                .zip(&g[..])
                .with_min_len(4096)
                .for_each(|((at, d), g)| {
                    let step = g.map(|v| dt as f32 * v);
                    *d = std::array::from_fn(|a| match searched {
                        true => step[a],
                        false => step[a] + kept * d[a],
                    });
                    *at = along(*at, *d, 1.0);
                });
            let mut now = self.squeezed(q);
            let (mut new_rms, folded) = rms_at(self);
            found_folded = folded;
            if no_folds && folded > 0 {
                self.pos
                    .par_iter_mut()
                    .zip(last.par_iter_mut())
                    .with_min_len(4096)
                    .for_each(|(at, d)| {
                        *at = along(*at, *d, -1.0);
                        *d = [0.0; 3];
                    });
                (now, new_rms) = (count, rms);
            }
            let fewer = count as i64 - now as i64;
            line(
                p,
                format!(
                    "  iter {round}, {} dt={}: new compressed {now}, old_compressed {count}, delta {fewer}, rms={}",
                    if searched { "O" } else { "F" },
                    f("%2.6f", dt),
                    f("%2.5f", new_rms)
                ),
            );
            let change = 100.0 * (rms - new_rms) / rms;
            (count, rms) = (now, new_rms);
            if count == 0 {
                break;
            }
            let was_fixed = !searched;
            fixed += usize::from(was_fixed);
            let mut ends = false;
            if change < s.tol && fewer <= 0 {
                if !was_fixed {
                    line(p, "switching integration type to fixed");
                    // (whether a round was good is asked since the last change to searched steps)
                    (searched, fixed) = (false, 0);
                } else {
                    // (the third small round in a row, and every one after it, goes back to searched steps)
                    small += 1;
                    if small >= SMALL_ROUNDS {
                        ends = !good;
                        line(p, "switching integration type to optimal");
                        (searched, good) = (true, false);
                    }
                }
            } else {
                (good, small) = (true, 0);
            }
            if was_fixed && fixed >= FIXED_ROUNDS {
                line(p, "switching integration type to optimal");
                (searched, good, fixed) = (true, false, 0);
            }
            if ends {
                break;
            }
        }
        self.search_from = found;
        Some(found_folded)
    }
}
