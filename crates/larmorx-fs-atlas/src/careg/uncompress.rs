// SPDX-License-Identifier: Apache-2.0
//! `-uncompress`: before a descent and after each of its steps, the nodes whose cells are pressed below a share of
//! their volume at the start (`-rthresh`, a tenth) are freed by a descent on the barrier alone, as the folds are
//! (§4.7's fold descent; found by running FreeSurfer's program).

use larmorx_fs_core::Process;
use rayon::prelude::*;

use crate::em::cli::f;
use crate::em::program::line;
use crate::reg::{D3, Reg, Weights, along};

impl Reg<'_> {
    /// The nodes that count, one of whose volumes is below `ratio` of its original.
    pub(crate) fn compressed(&self, ratio: f64) -> usize {
        let [_, ny, nz] = self.dims;
        (0..self.pos.len())
            .into_par_iter()
            .with_min_len(4096)
            .filter(|&i| {
                if !self.counts(i) {
                    return false;
                }
                let (a1, a2) = self.node_volumes(&self.pos, i / (ny * nz), (i / nz) % ny, i % nz);
                let below = |a: f64, o: f64| {
                    let (a, o) = (a as f32, o as f32);
                    o > 0.0 && f64::from(a / o) < ratio
                };
                below(a1, self.a1o[i]) || below(a2, self.a2o[i])
            })
            .count()
    }

    /// Frees the compressed nodes, with the program's lines; the last round's move goes into `last`.
    pub(crate) fn uncompress(
        &mut self,
        p: &mut Process,
        w: &Weights,
        ratio: f64,
        last: Option<&mut [D3]>,
    ) {
        let mut count = self.compressed(ratio);
        if count == 0 {
            return;
        }
        let alone = Weights {
            l_ll: 0.0,
            l_jacobian: 1.0,
            l_smoothness: 0.0,
            l_label: 0.0,
            ..*w
        };
        let rms_at = |reg: &mut Self| {
            let pos = std::mem::take(&mut reg.pos);
            let e = reg.energy(&pos, &alone);
            reg.pos = pos;
            reg.rms(&e)
        };
        let mut rms = rms_at(self);
        line(
            p,
            format!(
                " starting rms={}, compressed={count}, removing compressions in lattice....",
                f("%2.5f", rms)
            ),
        );
        let mut moved = Vec::new();
        for round in 1..=100 {
            let g = self.gradient(&alone, 0);
            let (dt, _) = self.searched_step(&g, &alone, 0.1, 0, 0, None);
            moved.resize(g.len(), [0.0; 3]);
            self.pos
                .par_iter_mut()
                .zip(moved.par_iter_mut())
                .zip(&g)
                .with_min_len(4096)
                .for_each(|((o, d), g)| {
                    *d = g.map(|v| dt as f32 * v);
                    *o = along(*o, *d, 1.0);
                });
            self.recycle(g);
            let (now, new_rms) = (self.compressed(ratio), rms_at(self));
            line(
                p,
                format!(
                    "  iter {round}, O dt={}: new compressed {now}, old_compressed {count}, delta {}, rms={}",
                    f("%2.6f", dt),
                    count as i64 - now as i64,
                    f("%2.5f", new_rms)
                ),
            );
            let change = 100.0 * (rms - new_rms) / rms;
            (count, rms) = (now, new_rms);
            if count == 0 || change <= 0.01 {
                break;
            }
        }
        if let Some(last) = last {
            last.copy_from_slice(&moved);
        }
    }
}
