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
//! without classes given the unknown label), FS-1390 and FS-1391 (`-example`'s segmentation),
//! FS-1392 and FS-1393 (`-insert`). Also `GCArenormalizeToExample` and `GCAinsertLabels`.

// FreeSurfer's index loops kept as written (several arrays indexed together)
#![allow(clippy::needless_range_loop)]

use std::io::Write;

use larmorx_core::defects::{FS_1377, FS_1378, FS_1379, FS_1390, FS_1391, FS_1392, FS_1393};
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

/// `GCArenormalizeToExample(gca, mri_seg, mri_T1)`: each label's intensity in an example (its
/// mode, `MRIhistogramLabel` of 256 bins, for more than 20 voxels; its mean for 11 to 20; none
/// for fewer, nor for the unknown label), then `GCArenormalizeIntensities` of every label below
/// `MAX_CMA_LABEL`. A label above `MAX_CMA_LABEL` gives `GCArenormalizeToExample: bad label <l>`
/// (`ERROR_BADPARM`) and is skipped. FS-1390: FreeSurfer walks the segmentation's slices up to its
/// height, not its depth; by default its depth (`reproduce`: its height where that is the smaller,
/// as FreeSurfer reads then; a larger height reads slices it does not have, the depth used).
/// FS-1391: a negative label is counted before FreeSurfer's tables; here it is a bad label, in
/// both modes, noted.
#[allow(clippy::too_many_arguments)]
pub fn gca_renormalize_to_example(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    gca: &mut Gca,
    mri_seg: &larmorx_freesurfer_mri::mri::Mri,
    mri_t1: &larmorx_freesurfer_mri::mri::Mri,
    ggca_label: i32,
) -> Result<i32, Fatal> {
    use larmorx_freesurfer_core::histo::histo_find_highest_peak_in_region;
    use larmorx_freesurfer_core::log::ERROR_BADPARM;
    use larmorx_freesurfer_mri::voxel::mri_get_vox_val;
    use larmorx_freesurfer_volume::cma::MAX_CMA_LABEL;
    use larmorx_freesurfer_volume::mrihisto::mri_histogram_label;
    let n = MAX_CMA_LABEL as usize + 1;
    let labels: Vec<i32> = (0..n as i32).collect();
    let mut intensities = vec![0f32; n];
    let mut counts = vec![0i32; n];
    let (width, height) = (mri_seg.vg.width, mri_seg.vg.height);
    let mut depth = mri_seg.vg.depth;
    if height != depth {
        g.notices.add(
            &FS_1390,
            format!("GCArenormalizeToExample: a segmentation of {height} rows and {depth} slices: FreeSurfer reads {height} slices"),
        );
        if g.notices.reproduce() && height < depth {
            depth = height;
        }
    }
    for z in 0..depth {
        for y in 0..height {
            for x in 0..width {
                let v = mri_get_vox_val(g, err, mri_seg, x, y, z, 0, 0)?;
                let label = nint(g, f64::from(v));
                if !(0..=MAX_CMA_LABEL).contains(&label) {
                    if label < 0 {
                        g.notices.add(
                            &FS_1391,
                            format!("GCArenormalizeToExample: the label {label} is counted before FreeSurfer's tables; skipped as a bad label"),
                        );
                    }
                    log::error_printf(
                        g,
                        err,
                        ERROR_BADPARM,
                        &format!("GCArenormalizeToExample: bad label {label}"),
                    );
                    continue;
                }
                let t = mri_get_vox_val(g, err, mri_t1, x, y, z, 0, 0)?;
                intensities[label as usize] = sse::add(intensities[label as usize], t);
                counts[label as usize] += 1;
            }
        }
    }
    intensities[0] = 0.0;
    for label in 1..n {
        if counts[label] <= 10 {
            continue;
        }
        if counts[label] > 20 {
            let h = mri_histogram_label(g, err, mri_t1, mri_seg, label as i32, 256)?;
            let peak = histo_find_highest_peak_in_region(&h, 0, h.nbins);
            intensities[label] = if peak >= 0 {
                h.bins[peak as usize]
            } else {
                // a histogram without a count (no voxel of the label in the T1's range)
                g.notices.add(
                    &FS_1378,
                    "GCArenormalizeToExample: a label histogram without a count: FreeSurfer reads before its bins (0 with glibc's allocator)",
                );
                0.0
            };
        } else {
            intensities[label] = sse::div(intensities[label], counts[label] as f32);
        }
    }
    let m = MAX_CMA_LABEL as usize;
    gca_renormalize_intensities(
        g,
        out,
        err,
        gca,
        &labels[..m],
        &intensities[..m],
        ggca_label,
    )
}

/// `GCAinsertLabels(gca, mri, transform, ninsertions, labels, intensities, coords, whalf)`: for
/// each insertion (`inserting label <l> (<name>) at (<x>, <y>, <z>) with intensity = <i>`), every
/// voxel of the cube of half-width `whalf` around its point (clamped to the volume by its index
/// tables) maps to a node and a prior point; a node without the label gains a class of it (mean
/// the intensity, variance `MIN_VAR` (25), training count the node's, which doubles; the other
/// classes keep their means, covariances and training counts and lose their counts of prior-only
/// training and regularization; `inserting label <name> at node (<x>, <y>, <z>)`), a prior point
/// without it holds it alone with prior 1 (`inserting label <name> at prior (<x>, <y>, <z>)`).
/// FS-1392: a cube past the volume's index tables (500 voxels beyond its sides) reads past them;
/// here clamped, in both modes, noted. FS-1393: a node or prior point whose label list is full
/// (or empty) is written past its end; here the list grows, in both modes, noted. In an atlas with
/// neighbour statistics (`-exvivo` keeps them) the other classes keep theirs, and the new class's
/// six neighbours each list the node's labels and the new one, each with prior `1 / (count)`.
#[allow(clippy::too_many_arguments)]
pub fn gca_insert_labels(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    env: &larmorx_freesurfer_core::run::Environment,
    gca: &mut Gca,
    mri: &larmorx_freesurfer_mri::mri::Mri,
    transform: &mut crate::transform::Transform,
    insertions: &[[i32; 6]],
) -> Result<i32, Fatal> {
    use crate::gca::{GCA_NO_MRF, GIBBS_NEIGHBORS, Gc1d, Nbrs, gca_source_voxel_to_prior};
    use larmorx_freesurfer_mri::mri::MAX_INDEX;
    const MIN_VAR: f32 = 25.0;
    let mrf = gca.flags & GCA_NO_MRF == 0;
    let tal = crate::samples::template_to_prior_matrix(gca);
    let nu = gca.ninputs.max(0) as usize;
    let ncov = nu * (nu + 1) / 2;
    let index = |g: &mut Globals, v: i32, len: i32| -> i32 {
        if v < -MAX_INDEX || v >= len + MAX_INDEX {
            g.notices.add(
                &FS_1392,
                format!("GCAinsertLabels: the coordinate {v} lies past the index table of an axis of {len} voxels"),
            );
        }
        v.clamp(0, (len - 1).max(0))
    };
    for &[label, intensity, x, y, z, whalf] in insertions {
        let _ = writeln!(
            out,
            "inserting label {label} ({}) at ({x}, {y}, {z}) with intensity = {intensity}",
            cma_label_to_name(label)
        );
        for xk in -whalf..=whalf {
            for yk in -whalf..=whalf {
                for zk in -whalf..=whalf {
                    let xi = index(g, x + xk, mri.vg.width);
                    let yi = index(g, y + yk, mri.vg.height);
                    let zi = index(g, z + zk, mri.vg.depth);
                    let (_, p) = gca_source_voxel_to_prior(
                        g,
                        out,
                        err,
                        env,
                        gca,
                        &tal,
                        transform,
                        [xi, yi, zi],
                    )?;
                    let nd = gca_prior_to_node(g, gca, p);
                    if let Some(ni) = node_at(gca, nd[0], nd[1], nd[2]) {
                        let total_training = gca.nodes[ni].total_training;
                        let gcan = &mut gca.nodes[ni];
                        let nl = (gcan.nlabels.max(0) as usize).min(gcan.labels.len());
                        if !gcan.labels[..nl].iter().any(|&l| i32::from(l) == label) {
                            let _ = writeln!(
                                out,
                                "inserting label {} at node ({}, {}, {})",
                                cma_label_to_name(label),
                                nd[0],
                                nd[1],
                                nd[2]
                            );
                            let mut gcs: Vec<Gc1d> = Vec::with_capacity(nl + 1);
                            for old in gcan.gcs.iter().take(nl) {
                                gcs.push(Gc1d {
                                    means: old.means.clone(),
                                    covars: old.covars.clone(),
                                    nbrs: if mrf { old.nbrs.clone() } else { None },
                                    ntraining: old.ntraining,
                                    n_just_priors: 0,
                                    regularized: 0,
                                });
                            }
                            let mut means = vec![0f32; nu].into_boxed_slice();
                            let mut covars = vec![0f32; ncov].into_boxed_slice();
                            if let Some(m) = means.first_mut() {
                                *m = intensity as f32;
                            }
                            if let Some(c) = covars.first_mut() {
                                *c = MIN_VAR;
                            }
                            // any of the node's labels, or the new one, may neighbour it
                            let nbrs = mrf.then(|| {
                                let count = nl + 1;
                                let prior = (1.0f64 / count as f64) as f32;
                                let mut labels = Vec::with_capacity(GIBBS_NEIGHBORS * count);
                                for _ in 0..GIBBS_NEIGHBORS {
                                    labels.extend_from_slice(&gcan.labels[..nl]);
                                    labels.push(label as u16);
                                }
                                Box::new(Nbrs {
                                    nlabels: [count as i16; GIBBS_NEIGHBORS],
                                    label_priors: vec![prior; labels.len()].into_boxed_slice(),
                                    labels: labels.into_boxed_slice(),
                                })
                            });
                            gcs.push(Gc1d {
                                means,
                                covars,
                                nbrs,
                                ntraining: total_training,
                                n_just_priors: 0,
                                regularized: 0,
                            });
                            gcan.total_training = gcan.total_training.wrapping_mul(2);
                            gcan.gcs = gcs.into_boxed_slice();
                            if nl >= gcan.labels.len() {
                                g.notices.add(
                                    &FS_1393,
                                    format!("GCAinsertLabels: the label list of node ({}, {}, {}) is full: FreeSurfer writes past it", nd[0], nd[1], nd[2]),
                                );
                                let mut l = gcan.labels.to_vec();
                                l.resize(nl + 1, 0);
                                gcan.labels = l.into_boxed_slice();
                                gcan.max_labels = gcan.max_labels.max(nl as i32 + 1);
                            }
                            gcan.labels[nl] = label as u16;
                            gcan.nlabels = nl as i32 + 1;
                        }
                    }
                    let (code, pp) = gca_source_voxel_to_prior(
                        g,
                        out,
                        err,
                        env,
                        gca,
                        &tal,
                        transform,
                        [xi, yi, zi],
                    )?;
                    if code != NO_ERROR {
                        continue;
                    }
                    let Some(pi) = prior_at(gca, pp[0], pp[1], pp[2]) else {
                        continue;
                    };
                    let gcap = &mut gca.priors[pi];
                    let nl = (gcap.nlabels.max(0) as usize).min(gcap.labels.len());
                    if !gcap.labels[..nl].iter().any(|&l| i32::from(l) == label) {
                        let _ = writeln!(
                            out,
                            "inserting label {} at prior ({}, {}, {})",
                            cma_label_to_name(label),
                            pp[0],
                            pp[1],
                            pp[2]
                        );
                        if gcap.labels.is_empty() || gcap.priors.is_empty() {
                            g.notices.add(
                                &FS_1393,
                                format!("GCAinsertLabels: prior point ({}, {}, {}) holds no label list: FreeSurfer writes past it", pp[0], pp[1], pp[2]),
                            );
                            gcap.labels = vec![0u16].into_boxed_slice();
                            gcap.priors = vec![0f32].into_boxed_slice();
                            gcap.max_labels = gcap.max_labels.max(1);
                        }
                        gcap.nlabels = 1;
                        gcap.priors[0] = 1.0;
                        gcap.labels[0] = label as u16;
                    }
                }
            }
        }
    }
    Ok(NO_ERROR)
}
