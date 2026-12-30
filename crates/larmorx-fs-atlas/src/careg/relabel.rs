// SPDX-License-Identifier: Apache-2.0
//! The nodes' labels (§4.3): the atlas's most probable ones, or with `-RELABEL_AVGS <n>`, at the levels of `n` averages
//! or fewer, those of the largest prior times the density of the image where the nodes lie (found by running
//! FreeSurfer's program: the morph's first level in a registration keeps the atlas's, unless `-RELABEL` is given).

use larmorx_fs_core::Process;
use rayon::prelude::*;

use crate::em::cli::f;
use crate::gca::Atlas;
use crate::model::{self, NO_CLASS};
use crate::reg::{Gaussians, Reg};

use super::forms::Forms;

/// The line that says how many nodes got another label.
pub(crate) fn told(p: &mut Process, changed: usize, nodes: usize) {
    p.flush();
    let share = f("%2.2f", 100.0 * changed as f64 / nodes.max(1) as f64);
    p.put_err(format!("label assignment complete, {changed} changed ({share}%)\n").as_bytes());
}

impl Reg<'_> {
    /// The atlas's own labels, with the line.
    pub(crate) fn labels_of_the_atlas(&mut self, p: &mut Process) {
        let mut changed = 0;
        if std::mem::take(&mut self.relabelled)
            && let Some(atlas) = self.atlas.take()
        {
            let (label, class) = model::labels_and_classes_of(&atlas, self.dims);
            changed = self.changed_to(&label);
            self.relabel(label, class, Gaussians::new(&atlas));
            self.atlas = Some(atlas);
        }
        told(p, changed, self.pos.len());
    }

    /// The labels that the image makes the most probable, with the line.
    pub(crate) fn labels_of_the_image(&mut self, p: &mut Process) {
        let Some(atlas) = self.atlas.take() else {
            return;
        };
        let (label, class) = self.likeliest(&atlas);
        let changed = self.changed_to(&label);
        self.relabelled = true;
        self.relabel(label, class, Gaussians::new(&atlas));
        self.atlas = Some(atlas);
        told(p, changed, self.pos.len());
    }

    fn changed_to(&self, label: &[u16]) -> usize {
        self.label.iter().zip(label).filter(|(a, b)| a != b).count()
    }

    fn likeliest(&self, atlas: &Atlas) -> (Vec<u16>, Vec<u32>) {
        let own;
        let forms = match &self.forms {
            Some(forms) => forms,
            None => {
                own = Forms::new(atlas);
                &own
            }
        };
        let [_, ny, nz] = self.dims;
        (0..self.pos.len())
            .into_par_iter()
            .with_min_len(1024)
            .map_init(Vec::new, |v, i| {
                let own = [i / (ny * nz), i / nz % ny, i % nz];
                if (0..3).any(|a| own[a] >= atlas.prior_dims[a]) {
                    return (0, NO_CLASS);
                }
                let point = atlas.prior_index(own[0], own[1], own[2]);
                let of = |a: usize| atlas.node_of_prior(own[a], a);
                let node = atlas.node_index(of(0), of(1), of(2));
                self.values_single(self.pos[i], v);
                let mut best: Option<(f64, u16, u32)> = None;
                for e in atlas.prior_start[point] as usize..atlas.prior_start[point + 1] as usize {
                    let label = atlas.prior_label[e];
                    let Some(c) = atlas.class_of(node, label) else {
                        continue;
                    };
                    let log = larmorx_core::math::log(f64::from(atlas.prior_value[e]))
                        - 0.5 * (forms.squared(c, v) + forms.logdet[c]);
                    if best.is_none_or(|b| log > b.0) {
                        best = Some((log, label, c as u32));
                    }
                }
                best.map_or((self.label[i], self.class[i]), |(_, l, c)| (l, c))
            })
            .unzip()
    }
}
