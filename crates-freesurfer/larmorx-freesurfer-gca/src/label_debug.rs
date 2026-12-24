// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! What `mri_ca_label` says of one voxel (`-debug_voxel`): `dump_gcan` and `GCAdump`
//! (`utils/gca.cpp` 707-771 and 10184-10220 of FreeSurfer 8.2.0), the lines of `GCAlabel`; its atlas
//! histogram (`BUILD_GCA_HISTO`, `GCAhisto`, 11943-11962) and the two-tissue labelling
//! (`USE_PARTIAL_VOLUME_STUFF`, `compute_partial_volume_log_posterior`, 18628-18665). Queue item
//! 3.6-10, track A's relay 80.

use larmorx_core::defects::{FS_1801, FS_1802};
use larmorx_freesurfer_core::cstd::format_double;
use larmorx_freesurfer_core::log::Fatal;
use larmorx_freesurfer_core::matrix::Matrix;
use larmorx_freesurfer_core::matrix_ops::matrix_print;
use larmorx_freesurfer_core::sse;
use larmorx_freesurfer_volume::cma::Unknown;

use crate::covar::load_covariance_matrix;
use crate::gca::{Gca, GcaNode, GcaPrior, VERY_UNLIKELY, get_prior};
use crate::gcalabel::{Io, Labeler, NBR_OFFSETS, fzero};
use crate::gcam::cma_label_to_name;

/// C's `printf` of one number with `fmt`.
fn cf(fmt: &str, x: f64) -> String {
    format_double(fmt, x).unwrap_or_default()
}

/// `MatrixPrint(stdout, m)`.
pub(crate) fn print_matrix(io: &mut Io, m: &Matrix) {
    let mut o = Vec::new();
    matrix_print(io.g, Some(&mut o), io.out, io.err, Some(m), 5);
    let _ = io.out.write_all(&o);
    // MatrixPrint flushes the stream
    let _ = io.out.flush();
}

/// How many labels the nodes of an atlas have: `GCAhisto(gca, 100, &counts)`, a node without labels
/// or with only `Unknown` left out; `(labels, nodes)` for each count from 1 to the largest below 100.
pub fn gca_histo(gca: &Gca) -> Vec<(usize, i32)> {
    let mut counts = vec![0i32; 100];
    for n in &gca.nodes {
        let nl = n.nlabels.max(0) as usize;
        let unknown = n.labels.first().is_some_and(|&l| i32::from(l) == Unknown);
        if nl == 0 || (nl == 1 && unknown) {
            continue;
        }
        if let Some(c) = counts.get_mut(nl) {
            *c += 1;
        }
    }
    let last = (1..100).rev().find(|&i| counts[i] > 0).unwrap_or(0);
    (1..=last).map(|i| (i, counts[i])).collect()
}

impl Labeler<'_> {
    /// `dump_gcan(gca, gcan, stdout, verbose, gcap)`: the node's classes whose label the prior point
    /// has: label, prior, training count, means and covariance, and with `verbose` the labels seen
    /// at each neighbour.
    ///
    /// FS-1801: `verbose` reads the neighbour statistics of an atlas without them (a null pointer).
    fn dump_node(
        &self,
        io: &mut Io,
        node: &GcaNode,
        verbose: bool,
        gcap: &GcaPrior,
    ) -> Result<(), Fatal> {
        let ni = self.gca.ninputs;
        let _ = writeln!(
            io.out,
            "node labels at this point --------------------------------------"
        );
        let has = |l: u16| {
            gcap.labels
                .iter()
                .take(gcap.nlabels.max(0) as usize)
                .any(|&p| p == l)
        };
        let nl = node.nlabels.max(0) as usize;
        for (n, (&l, gc)) in node.labels.iter().zip(node.gcs.iter()).enumerate().take(nl) {
            let label = i32::from(l);
            let prior = f64::from(get_prior(gcap, label));
            if !has(l) || fzero(prior) {
                continue;
            }
            let _ = write!(
                io.out,
                "{n}: label {} ({label}), prior {}, ntr {}, means ",
                cma_label_to_name(label),
                cf("%2.3f", prior),
                gc.ntraining
            );
            for &m in gc.means.iter() {
                let _ = write!(io.out, "{} ", cf("%2.1f", f64::from(m)));
            }
            let _ = writeln!(io.out, ", cov:");
            let Some(cov) = load_covariance_matrix(io.g, io.out, io.err, &gc.covars, ni)? else {
                continue;
            };
            print_matrix(io, &cov);
            if !verbose {
                continue;
            }
            for i in 1..=ni {
                for j in 1..=ni {
                    let _ = write!(io.out, "{}\t", cf("%2.1f", f64::from(cov.relt(i, j))));
                }
                let _ = writeln!(io.out);
            }
            let Some(nbrs) = &gc.nbrs else {
                io.g.notices.add(
                    &FS_1801,
                    "dump_gcan: an atlas without neighbour statistics: none printed",
                );
                if io.g.notices.reproduce() {
                    // the lines since the last flush are lost with the program
                    return Err(Fatal::Exit(139));
                }
                continue;
            };
            for (i, (dx, dy, dz)) in NBR_OFFSETS.into_iter().enumerate() {
                let (ls, ps) = nbrs.of(i);
                let _ = writeln!(io.out, "\tnbr {i} ({dx},{dy},{dz}): {} labels", ls.len());
                for (&l, &p) in ls.iter().zip(ps) {
                    let _ = writeln!(
                        io.out,
                        "\t\tlabel {}, prior {}",
                        cma_label_to_name(i32::from(l)),
                        cf("%2.3f", f64::from(p))
                    );
                }
                let _ = io.out.flush();
            }
        }
        let _ = writeln!(
            io.out,
            "----------------------------------------------------------------"
        );
        Ok(())
    }

    /// [`Self::dump_node`] of voxel `v`.
    pub(crate) fn dump_voxel(&self, io: &mut Io, v: usize, verbose: bool) -> Result<(), Fatal> {
        match (
            self.map.gcap(self.gca, v),
            self.gca.nodes.get(self.map.node_index(v)),
        ) {
            (Some(gcap), Some(node)) => self.dump_node(io, node, verbose, gcap),
            _ => Ok(()),
        }
    }

    /// `GCAdump(gca, mri_inputs, x, y, z, transform, stdout, 0)` of the voxel asked for
    /// (`-debug_voxel`): its node and prior point and [`Self::dump_node`].
    pub fn dump(&self, io: &mut Io) -> Result<(), Fatal> {
        let Some(v) = self.debug_voxel() else {
            return Ok(());
        };
        if self.map.gcap(self.gca, v).is_none() {
            let _ = write!(io.out, "\nGCAdump: prior point is outside.\n");
            return Ok(());
        }
        let [x, y, z] = self.ext().xyz(v);
        let [xn, yn, zn] = self.node_place(v);
        let p = self.map.prior_index(v);
        let (ph, pd) = (
            self.gca.prior_height.max(1) as usize,
            self.gca.prior_depth.max(1) as usize,
        );
        let _ = write!(
            io.out,
            "\nGCA node at voxel ({x}, {y}, {z}) --> node ({xn}, {yn}, {zn}), prior ({}, {}, {})\n",
            p / (ph * pd),
            p / pd % ph,
            p % pd
        );
        self.dump_voxel(io, v, false)
    }

    /// The voxel to report on, when it lies in the volume.
    pub fn debug_voxel(&self) -> Option<usize> {
        let (g, e) = (self.map.ggca, self.ext());
        ((0..e.w).contains(&g.x) && (0..e.h).contains(&g.y) && (0..e.d).contains(&g.z))
            .then(|| e.at(g.x, g.y, g.z))
    }

    /// `GCAlabel`'s lines about the voxel to report on.
    pub(crate) fn report_labelled(
        &self,
        io: &mut Io,
        v: usize,
        label: i32,
        max_p: f32,
    ) -> Result<(), Fatal> {
        let [x, y, z] = self.ext().xyz(v);
        let _ = write!(io.out, "({x}, {y}, {z}): inputs=");
        for &x in self.vals.at(v) {
            let _ = write!(io.out, "{} ", cf("%2.1f", f64::from(x)));
        }
        let [xn, yn, zn] = self.node_place(v);
        let _ = write!(
            io.out,
            "\nMAP (no MRF) label {} ({label}), log(p)={}, node ({xn}, {yn}, {zn})\n",
            cma_label_to_name(label),
            cf("%2.2e", f64::from(max_p))
        );
        self.dump_voxel(io, v, true)
    }

    /// `compute_partial_volume_log_posterior(gca, gcan, gcap, vals, l1, l2)`: the log of the
    /// density of the first input's value averaged over mixtures of the two labels' classes (101
    /// shares, 0.01 apart; the means and variances mixed, the priors' powers); `None` when the
    /// node has not both classes.
    fn mixed_log_posterior(
        &self,
        gcap: &GcaPrior,
        node: &GcaNode,
        val: f32,
        l1: i32,
        l2: i32,
    ) -> Option<f64> {
        let last = |labels: &[u16], nl: i32, l: i32| {
            let nl = (nl.max(0) as usize).min(labels.len());
            labels[..nl].iter().rposition(|&x| i32::from(x) == l)
        };
        let (g1, g2) = (
            &node.gcs[last(&node.labels, node.nlabels, l1)?],
            &node.gcs[last(&node.labels, node.nlabels, l2)?],
        );
        let prior = |l: i32| {
            last(&gcap.labels, i32::from(gcap.nlabels), l)
                .map_or(0.0, |n| f64::from(gcap.priors[n]))
        };
        let (p1, p2) = (prior(l1), prior(l2));
        let mix = |a: f64, x: f32, y: f32| {
            sse::add64(
                sse::mul64(a, f64::from(x)),
                sse::mul64(sse::sub64(1.0, a), f64::from(y)),
            )
        };
        let mut p = 0.0f64;
        let mut a = 0.0f64;
        while a <= 1.0 {
            let u = mix(a, g1.means[0], g2.means[0]);
            let v = mix(a, g1.covars[0], g2.covars[0]);
            let d = sse::sub64(u, f64::from(val));
            let dist = sse::div64(sse::mul64(d, d), v);
            let q = sse::mul64(
                sse::div64(1.0, sse::sqrt64(v)),
                self.libm.exp(sse::mul64(-0.5, dist)),
            );
            let q = sse::mul64(q, self.libm.pow(p1, a));
            let q = sse::mul64(q, self.libm.pow(p2, sse::sub64(1.0, a)));
            p = sse::add64(p, sse::mul64(q, 0.01));
            a = sse::add64(a, 0.01);
        }
        Some(self.libm.log(p))
    }

    /// `GCAlabel`'s choice with `USE_PARTIAL_VOLUME_STUFF` set: where the most likely mixture of two
    /// of the point's labels is likelier than `label` (`max_p`) and has not `label`, the likelier
    /// of the two.
    ///
    /// FS-1802: a pair of which the node lacks a class counts as nearly certain (its log is taken as
    /// 1e-10, the program's smallest probability): it wins, and its class is read through a null
    /// pointer. By default such a pair is left out.
    pub(crate) fn partial_volume_label(
        &self,
        io: &mut Io,
        v: usize,
        label: i32,
        max_p: f32,
    ) -> Result<i32, Fatal> {
        let (Some(gcap), Some(node)) = (
            self.map.gcap(self.gca, v),
            self.gca.nodes.get(self.map.node_index(v)),
        ) else {
            return Ok(label);
        };
        let nl = (gcap.nlabels.max(0) as usize)
            .min(gcap.labels.len())
            .min(gcap.priors.len());
        let val = self.vals.at(v)[0];
        let mut best = (-10000.0f64, 0, 0);
        for n in 0..nl {
            for n1 in n + 1..nl {
                let (l1, l2) = (i32::from(gcap.labels[n]), i32::from(gcap.labels[n1]));
                let p = match self.mixed_log_posterior(gcap, node, val, l1, l2) {
                    Some(p) => p as f32,
                    None => {
                        io.g.notices.add(
                            &FS_1802,
                            "GCAlabel (USE_PARTIAL_VOLUME_STUFF): a pair of labels of which the node lacks a class",
                        );
                        if !io.g.notices.reproduce() {
                            continue;
                        }
                        VERY_UNLIKELY
                    }
                };
                if f64::from(p) > best.0 {
                    best = (f64::from(p), n, n1);
                }
            }
        }
        let (p, n1, n2) = best;
        if nl == 0 || n1 == n2 || p <= f64::from(max_p) || p.is_nan() {
            return Ok(label);
        }
        let pair = [n1, n2].map(|n| i32::from(gcap.labels[n]));
        if pair.contains(&label) {
            return Ok(label);
        }
        let mut lp = [0.0f64; 2];
        for (k, n) in [n1, n2].into_iter().enumerate() {
            let Some(c) = self.find_class(self.map.node_index(v), pair[k]) else {
                return Err(Fatal::Exit(139));
            };
            let d = self.log_density(io, &c, self.vals.at(v))?;
            lp[k] = sse::add64(d, f64::from(self.libm.logf(gcap.priors[n])));
        }
        let new = if lp[0] > lp[1] { pair[0] } else { pair[1] };
        if self.debug_voxel() == Some(v) {
            let [x, y, z] = self.ext().xyz(v);
            let _ = writeln!(
                io.out,
                "label @ {x}, {y}, {z}: partial volume from {} to {}",
                cma_label_to_name(label),
                cma_label_to_name(new)
            );
        }
        Ok(new)
    }
}
