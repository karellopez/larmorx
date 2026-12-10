// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The atlas edits `mri_em_register`'s options make, from `utils/gca.cpp` of FreeSurfer 8.2.0
//! (track C's relay 58): a hemisphere or a label removed (`GCAremoveHemi`, `GCAremoveLabel`), a
//! label's or a tissue class's mode (`GCAlabelMode`, `GCAclassMode`), a class rescaled to white
//! matter (`GCArenormalizeClass`) and labels rescaled to given intensities
//! (`GCArenormalizeIntensities`).
//!
//! Defects (`larmorx_core::defects`; the mechanisms in `docs/findings/freesurfer-mri-em-register.md`):
//! FS-1377 (a mean outside the modes' 256 bins), FS-1378 (a mode of no class), FS-1379 (a node
//! without classes given the unknown label).

// FreeSurfer's index loops kept as written (several arrays indexed together)
#![allow(clippy::needless_range_loop)]

use std::io::Write;

use larmorx_core::defects::{FS_1377, FS_1378, FS_1379};
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::{self, ERROR_UNSUPPORTED, Fatal, NO_ERROR};
use larmorx_freesurfer_core::sse;
use larmorx_freesurfer_core::utils::nint;
use larmorx_freesurfer_volume::cma::{
    CSF_CLASS, GM_CLASS, Left_Lateral_Ventricle, Unknown, WM_CLASS, is_csf_class, is_fluid,
    is_gray_class, is_gray_matter, is_lh_class, is_rh_class, is_white_class, is_white_matter,
};

use crate::gca::{Gca, gca_prior_to_node};
use crate::gcam::cma_label_to_name;
use crate::histoscale::{GCA_NO_LH, GCA_NO_RH, gca_label_mean};
use crate::samples::{gca_find_gc, get_node_prior};

/// The bins of the modes' histogram (`HISTOalloc(256)`, `bins[b] = b`).
const MODE_BINS: usize = 256;

/// C's `printf` of one number with `fmt`.
fn cf(fmt: &str, x: f64) -> String {
    larmorx_freesurfer_core::cstd::format_double(fmt, x).unwrap_or_default()
}

/// The flat index of node `(x, y, z)` (inside the grid and the nodes read).
fn node_at(gca: &Gca, x: i32, y: i32, z: i32) -> Option<usize> {
    crate::covar::node_index(gca, x, y, z)
}

/// The flat index of prior point `(x, y, z)` (inside the grid and the priors read).
fn prior_at(gca: &Gca, x: i32, y: i32, z: i32) -> Option<usize> {
    if x < 0
        || y < 0
        || z < 0
        || x >= gca.prior_width
        || y >= gca.prior_height
        || z >= gca.prior_depth
    {
        return None;
    }
    let i = ((x as usize * gca.prior_height as usize) + y as usize) * gca.prior_depth as usize
        + z as usize;
    (i < gca.priors.len()).then_some(i)
}

/// `GCAremoveHemi(gca, lh)`: every class of the hemisphere (`IS_LH_CLASS`, or `IS_RH_CLASS`) at
/// every node becomes the unknown label with zero means; then every prior point whose most likely
/// label (the first of the largest priors; 0 when none is above 0) is of the hemisphere makes its
/// node and itself hold the unknown label alone (the node's first class's means zeroed), and every
/// other prior point's labels of the hemisphere become unknown; the atlas's flags gain `GCA_NO_LH`
/// (or `GCA_NO_RH`). FS-1379: a node holding no class has no room for the unknown label:
/// FreeSurfer writes through an empty class and crashes (`reproduce`: status 139); by default the
/// node stays without classes.
pub fn gca_remove_hemi(g: &mut Globals, gca: &mut Gca, lh: bool) -> Result<i32, Fatal> {
    let of_hemi = |l: i32| (lh && is_lh_class(l)) || (!lh && is_rh_class(l));
    let nu = gca.ninputs.max(0) as usize;
    for x in 0..gca.node_width {
        for y in 0..gca.node_height {
            for z in 0..gca.node_depth {
                let Some(i) = node_at(gca, x, y, z) else {
                    continue;
                };
                let gcan = &mut gca.nodes[i];
                let nl = (gcan.nlabels.max(0) as usize).min(gcan.labels.len());
                for n in 0..nl {
                    if of_hemi(i32::from(gcan.labels[n])) {
                        gcan.labels[n] = Unknown as u16;
                        for r in 0..nu {
                            gcan.gcs[n].means[r] = 0.0;
                        }
                    }
                }
            }
        }
    }
    for x in 0..gca.prior_width {
        for y in 0..gca.prior_height {
            for z in 0..gca.prior_depth {
                let Some(pi) = prior_at(gca, x, y, z) else {
                    continue;
                };
                let (mut max_prior, mut max_label) = (0.0f64, 0i32);
                {
                    let gcap = &gca.priors[pi];
                    let nl = (gcap.nlabels.max(0) as usize).min(gcap.labels.len());
                    for n in 0..nl {
                        if f64::from(gcap.priors[n]) > max_prior {
                            max_prior = f64::from(gcap.priors[n]);
                            max_label = i32::from(gcap.labels[n]);
                        }
                    }
                }
                if of_hemi(max_label) {
                    let nd = gca_prior_to_node(g, gca, [x, y, z]);
                    if let Some(ni) = node_at(gca, nd[0], nd[1], nd[2]) {
                        let gcan = &mut gca.nodes[ni];
                        if gcan.labels.is_empty() || gcan.gcs.is_empty() {
                            g.notices.add(
                                &FS_1379,
                                format!("GCAremoveHemi: node ({}, {}, {}) holds no class for the unknown label", nd[0], nd[1], nd[2]),
                            );
                            if g.notices.reproduce() {
                                return Err(Fatal::Exit(139));
                            }
                        } else {
                            gcan.nlabels = 1;
                            gcan.labels[0] = Unknown as u16;
                            for r in 0..nu {
                                gcan.gcs[0].means[r] = 0.0;
                            }
                        }
                    }
                    let gcap = &mut gca.priors[pi];
                    gcap.nlabels = 1;
                    if let Some(l) = gcap.labels.first_mut() {
                        *l = Unknown as u16;
                    }
                } else {
                    let gcap = &mut gca.priors[pi];
                    let nl = (gcap.nlabels.max(0) as usize).min(gcap.labels.len());
                    for n in 0..nl {
                        if of_hemi(i32::from(gcap.labels[n])) {
                            gcap.labels[n] = Unknown as u16;
                        }
                    }
                }
            }
        }
    }
    gca.flags |= if lh { GCA_NO_LH } else { GCA_NO_RH };
    Ok(NO_ERROR)
}

/// `GCAremoveLabel(gca, label)`: every class of `label` at every node becomes the unknown label
/// with zero means, and every prior point's `label` becomes unknown (its prior kept).
pub fn gca_remove_label(gca: &mut Gca, label: i32) -> i32 {
    let nu = gca.ninputs.max(0) as usize;
    for gcan in gca.nodes.iter_mut() {
        let nl = (gcan.nlabels.max(0) as usize).min(gcan.labels.len());
        for n in 0..nl {
            if i32::from(gcan.labels[n]) == label {
                gcan.labels[n] = Unknown as u16;
                for r in 0..nu {
                    gcan.gcs[n].means[r] = 0.0;
                }
            }
        }
    }
    for gcap in gca.priors.iter_mut() {
        let nl = (gcap.nlabels.max(0) as usize).min(gcap.labels.len());
        for n in 0..nl {
            if i32::from(gcap.labels[n]) == label {
                gcap.labels[n] = Unknown as u16;
            }
        }
    }
    NO_ERROR
}

/// The modes' histogram: 256 bins (`bins[b] = b`), each counted mean adding its prior to the bin
/// of its `nint`; the peak's bin value per input. FS-1377: a mean whose bin lies outside the 256
/// (FreeSurfer writes outside its histogram) is not counted, noted in both modes. FS-1378: with no
/// count above 0, FreeSurfer reads the value before the bins (what glibc's allocator keeps there
/// for an allocation of this size: 0); the mode is 0, noted in both modes.
struct ModeHisto {
    counts: Vec<f32>,
}

impl ModeHisto {
    fn new() -> ModeHisto {
        ModeHisto {
            counts: vec![0.0; MODE_BINS],
        }
    }

    fn add(&mut self, g: &mut Globals, what: &str, mean: f32, prior: f32) {
        let b = nint(g, f64::from(mean));
        if b < 0 || b as usize >= MODE_BINS {
            g.notices.add(
                &FS_1377,
                format!("{what}: a class mean of {mean} lies outside the mode's 256 bins (FreeSurfer writes outside its histogram); not counted"),
            );
            return;
        }
        self.counts[b as usize] = sse::add(self.counts[b as usize], prior);
    }

    fn mode(&self, g: &mut Globals, what: &str) -> f32 {
        let (mut mx, mut best) = (0.0f32, -1i32);
        for (b, &v) in self.counts.iter().enumerate() {
            if v > mx {
                best = b as i32;
                mx = v;
            }
        }
        if best < 0 {
            g.notices.add(
                &FS_1378,
                format!("{what}: no class counted, FreeSurfer reads before its histogram's bins (0 with glibc's allocator); the mode is 0"),
            );
            return 0.0;
        }
        best as f32
    }
}

/// `GCAlabelMode(gca, label, modes)`: the most likely mean (whole intensities 0 to 255) of
/// `label`'s classes over the node grid (z, then y, then x), each weighted by the label's prior at
/// the node's prior point; every input gets the same peak (FreeSurfer's loop over the inputs
/// counts each input's mean into one histogram).
pub fn gca_label_mode(g: &mut Globals, gca: &Gca, label: i32) -> Vec<f32> {
    let nu = gca.ninputs.max(0) as usize;
    let mut h = ModeHisto::new();
    for zn in 0..gca.node_depth {
        for yn in 0..gca.node_height {
            for xn in 0..gca.node_width {
                let gcan = gca.node(xn, yn, zn);
                let nl = (gcan.nlabels.max(0) as usize).min(gcan.labels.len());
                for n in 0..nl {
                    if i32::from(gcan.labels[n]) != label {
                        continue;
                    }
                    let gc = &gcan.gcs[n];
                    let prior = get_node_prior(g, gca, label, xn, yn, zn);
                    if prior != 0.0 {
                        for r in 0..nu {
                            h.add(g, "GCAlabelMode", gc.means[r], prior);
                        }
                    }
                }
            }
        }
    }
    let m = h.mode(g, "GCAlabelMode");
    vec![m; nu.max(1)]
}

/// `GCAclassMode(gca, classnum, modes)`: as [`gca_label_mode`] over the classes of the tissue
/// class (`WM_CLASS`: `IS_WHITE_CLASS`; `GM_CLASS`: `IS_GRAY_CLASS`; `CSF_CLASS`:
/// `IS_CSF_CLASS`; any other: every class), each the node's class of its label (`GCAfindGC`, the
/// first of that label) weighted by the label's prior.
pub fn gca_class_mode(g: &mut Globals, gca: &Gca, classnum: i32) -> Vec<f32> {
    let nu = gca.ninputs.max(0) as usize;
    let mut h = ModeHisto::new();
    for zn in 0..gca.node_depth {
        for yn in 0..gca.node_height {
            for xn in 0..gca.node_width {
                let gcan = gca.node(xn, yn, zn);
                let nl = (gcan.nlabels.max(0) as usize).min(gcan.labels.len());
                for n in 0..nl {
                    let label = i32::from(gcan.labels[n]);
                    let keep = match classnum {
                        WM_CLASS => is_white_class(label),
                        GM_CLASS => is_gray_class(label),
                        CSF_CLASS => is_csf_class(label),
                        _ => true,
                    };
                    if !keep {
                        continue;
                    }
                    let prior = get_node_prior(g, gca, label, xn, yn, zn);
                    let Some(gc) = gca_find_gc(gca, xn, yn, zn, label) else {
                        continue;
                    };
                    if prior != 0.0 {
                        for r in 0..nu {
                            h.add(g, "GCAclassMode", gc.means[r], prior);
                        }
                    }
                }
            }
        }
    }
    let m = h.mode(g, "GCAclassMode");
    vec![m; nu.max(1)]
}

/// `GCArenormalizeClass(gca, classnum, scale_to_wm)`: the class's means scaled so that the white
/// matter's mode over the class's mode becomes `scale_to_wm` (`scale = scale_to_wm * wm_mode /
/// class_mode` in `float`, printed), every input's mean of every class of the class's labels
/// (`CSF_CLASS`: `IS_FLUID`; `GM_CLASS`: `IS_GRAY_MATTER`; `WM_CLASS`: `IS_WHITE_MATTER`)
/// multiplied by it.
pub fn gca_renormalize_class(
    g: &mut Globals,
    out: &mut dyn Write,
    gca: &mut Gca,
    classnum: i32,
    scale_to_wm: f32,
) -> i32 {
    let wm_mode = gca_class_mode(g, gca, WM_CLASS)[0];
    let class_mode = gca_class_mode(g, gca, classnum)[0];
    let scale = sse::div(sse::mul(scale_to_wm, wm_mode), class_mode);
    let _ = writeln!(
        out,
        "current wm/csf ratio = {} ({}/{}), scaling by {}",
        cf("%2.2f", f64::from(sse::div(wm_mode, class_mode))),
        cf("%2.0f", f64::from(wm_mode)),
        cf("%2.0f", f64::from(class_mode)),
        cf("%2.3f", f64::from(scale))
    );
    let nu = gca.ninputs.max(0) as usize;
    for gcan in gca.nodes.iter_mut() {
        let nl = (gcan.nlabels.max(0) as usize).min(gcan.labels.len());
        for n in 0..nl {
            let l = i32::from(gcan.labels[n]);
            let same = match classnum {
                CSF_CLASS => is_fluid(l),
                GM_CLASS => is_gray_matter(l),
                WM_CLASS => is_white_matter(l),
                _ => false,
            };
            if same {
                for r in 0..nu {
                    gcan.gcs[n].means[r] = sse::mul(gcan.gcs[n].means[r], scale);
                }
            }
        }
    }
    NO_ERROR
}

/// `GCArenormalizeIntensities(gca, labels, intensities, num)`: one input only
/// (`GCArenormalizeIntensities: can only renormalize scalars`, `ERROR_UNSUPPORTED`); each label's
/// scale is its intensity over its mode (`GCAlabelMode`; the left lateral ventricle's mean when the
/// mode is not above 0; 1 when the intensity or that is not above 0), printed as `rescaling <name>
/// from <mode> --> <mode * scale>`; then every class (z, then y, then x) of a listed label (the
/// first entry of it) has its first mean scaled, or set to a third of the intensity where the
/// class is the unknown label with a mean below 1. `ggca_label`: `Ggca_label` (the debugging
/// voxel's diagnostic line).
pub fn gca_renormalize_intensities(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    gca: &mut Gca,
    labels: &[i32],
    intensities: &[f32],
    ggca_label: i32,
) -> Result<i32, Fatal> {
    if gca.ninputs > 1 {
        log::error_exit(
            g,
            err,
            ERROR_UNSUPPORTED,
            "GCArenormalizeIntensities: can only renormalize scalars",
        )?;
    }
    let num = labels.len().min(intensities.len());
    let mut scales = vec![0f32; num];
    for i in 0..num {
        if intensities[i] <= 0.0 {
            scales[i] = 1.0;
            continue;
        }
        let mut mode = gca_label_mode(g, gca, labels[i])[0];
        if mode <= 0.0 {
            mode = gca_label_mean(g, gca, Left_Lateral_Ventricle)[0];
        }
        if mode <= 0.0 {
            scales[i] = 1.0;
        } else {
            scales[i] = sse::div(intensities[i], mode);
            let _ = writeln!(
                out,
                "rescaling {} from {} --> {}",
                cma_label_to_name(labels[i]),
                cf("%2.0f", f64::from(mode)),
                cf("%2.0f", f64::from(sse::mul(mode, scales[i])))
            );
        }
    }
    for zn in 0..gca.node_depth {
        for yn in 0..gca.node_height {
            for xn in 0..gca.node_width {
                let Some(ni) = node_at(gca, xn, yn, zn) else {
                    continue;
                };
                let debug = xn == g.gx && yn == g.gy && zn == g.gz;
                let gcan = &mut gca.nodes[ni];
                let nl = (gcan.nlabels.max(0) as usize).min(gcan.labels.len());
                for n in 0..nl {
                    let label = i32::from(gcan.labels[n]);
                    let Some(i) = labels[..num].iter().position(|&l| l == label) else {
                        continue;
                    };
                    let gc = &mut gcan.gcs[n];
                    if gc.means[0] < 1.0 && gcan.labels[n] == 0 {
                        gc.means[0] = sse::div(intensities[i], 3.0);
                    } else {
                        // FreeSurfer's diagnostic compares the class at the table's index (labels[i])
                        if debug
                            && (ggca_label < 0
                                || gcan.labels.get(i).map(|&l| i32::from(l)) == Some(ggca_label))
                        {
                            let _ = writeln!(
                                out,
                                "scaling gc for {} at ({xn} {yn} {zn}) from {} --> {}",
                                cma_label_to_name(label),
                                cf("%2.1f", f64::from(gc.means[0])),
                                cf("%2.1f", f64::from(sse::mul(scales[i], gc.means[0])))
                            );
                        }
                        gc.means[0] = sse::mul(scales[i], gc.means[0]);
                    }
                }
            }
        }
    }
    Ok(NO_ERROR)
}
