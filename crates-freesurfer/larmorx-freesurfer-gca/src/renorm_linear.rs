// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The pieces of `GCAcomputeRenormalizationWithAlignment`'s linear branch (`mri_ca_register
//! -align`; track A's relay 76, wave 3.3), from FreeSurfer 8.2.0's `utils/gca.cpp`:
//! `GCAbuildMostLikelyVolumeForStructure` (18783-18991). The branch itself follows (relay 77).

use std::io::Write;

use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::{self, ERROR_BADPARM, Fatal, NO_ERROR};
use larmorx_freesurfer_core::run::Environment;
use larmorx_freesurfer_filter::segment::mri_segment;
use larmorx_freesurfer_mri::copy::mri_copy;
use larmorx_freesurfer_mri::mri::Mri;
use larmorx_freesurfer_mri::voxel::{mri_get_vox_val, mri_set_vox_val};
use larmorx_freesurfer_volume::labels::mri_are_nonzero_in_nbhd;

use crate::gca::{Gc1d, Gca, gca_prior_to_node, gca_source_voxel_to_prior};
use crate::samples::template_to_prior_matrix;
use crate::transform::Transform;

/// A voxel's most likely class: its prior point's label of largest prior (the last of equal
/// priors, compared in `double` from the first) and that label's class at the voxel's node (the
/// last with that label). `None` where the prior grid is left (`GCAsourceVoxelToPrior`'s
/// `ERROR_BADPARM`); `Some(None)` where the point has no labels; `Some(Some((label, prior,
/// None)))` where the node has no class of the label.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn most_likely_class<'a>(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    env: &Environment,
    gca: &'a Gca,
    tal: &larmorx_freesurfer_core::affine::AffineMatrix,
    transform: &mut Transform,
    v: [i32; 3],
) -> Result<Option<Option<(i32, f64, Option<&'a Gc1d>)>>, Fatal> {
    // GCAsourceVoxelToNode maps the voxel to its prior point too (the same computation): its
    // node is the clamped prior point's
    let (code, p) = gca_source_voxel_to_prior(g, out, err, env, gca, tal, transform, v)?;
    let n = gca_prior_to_node(g, gca, p);
    if code != NO_ERROR {
        return Ok(None);
    }
    let Some(gcap) = gca.prior(p[0], p[1], p[2]) else {
        return Ok(Some(None));
    };
    if gcap.nlabels <= 0 {
        return Ok(Some(None));
    }
    let mut max_prior = f64::from(gcap.priors[0]);
    let mut max_label = i32::from(gcap.labels[0]);
    for k in 1..gcap.nlabels as usize {
        if f64::from(gcap.priors[k]) >= max_prior {
            max_prior = f64::from(gcap.priors[k]);
            max_label = i32::from(gcap.labels[k]);
        }
    }
    let gcan = gca.node(n[0], n[1], n[2]);
    let nl = (gcan.nlabels.max(0) as usize)
        .min(gcan.labels.len())
        .min(gcan.gcs.len());
    let gc = gcan.labels[..nl]
        .iter()
        .zip(gcan.gcs[..nl].iter())
        .rev()
        .find(|(l, _)| i32::from(**l) == max_label)
        .map(|(_, gc)| gc);
    Ok(Some(Some((max_label, max_prior, gc))))
}

/// `GCAbuildMostLikelyVolumeForStructure(gca, mri, label, border, transform, mri_labels)` (`mri`
/// and the transform given, as every caller here gives them): the program ends when `mri`'s frame
/// count is not the atlas's input count (`GCAbuildMostLikelyVolume: mri->frames (<f>) does not
/// match gca->ninputs (<n>)`). Each voxel whose most likely class (through the transform) is
/// `label`'s takes that class's means (and `label` in `mri_labels`); a voxel of another most
/// likely label, or outside the prior grid, takes 0 (and 0 in `mri_labels` for another label);
/// a voxel whose point has no labels, or whose node has no class of the label, keeps what it
/// held. `MRIsegment(mri, 1, 255)` is run (its result unused: `GCAmostLikelyVolumeForStructure:
/// label <name> segmentation failed` where it fails). With `border` above 0, each voxel still 0 in
/// frame 0 with a nonzero voxel in its window of `2 border + 1` takes its own most likely class's
/// means (and its label in `mri_labels`) where that class exists with a prior of at least 0.25,
/// written into a copy then copied back.
#[allow(clippy::too_many_arguments)]
pub fn gca_build_most_likely_volume_for_structure(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    env: &Environment,
    gca: &Gca,
    mri: &mut Mri,
    label: i32,
    border: i32,
    transform: &mut Transform,
    mut mri_labels: Option<&mut Mri>,
) -> Result<(), Fatal> {
    if mri.nframes != gca.ninputs {
        let message = format!(
            "GCAbuildMostLikelyVolume: mri->frames ({}) does not match gca->ninputs ({})",
            mri.nframes, gca.ninputs
        );
        log::error_exit(g, err, ERROR_BADPARM, &message)?;
    }
    let tal = template_to_prior_matrix(gca);
    let (w, h, d) = (mri.vg.width, mri.vg.height, mri.vg.depth);
    for z in 0..d {
        for y in 0..h {
            for x in 0..w {
                let class = most_likely_class(g, out, err, env, gca, &tal, transform, [x, y, z])?;
                match class {
                    None => {
                        for r in 0..gca.ninputs {
                            mri_set_vox_val(g, err, mri, x, y, z, r, 0.0, 0)?;
                        }
                    }
                    Some(None) => {}
                    Some(Some((max_label, _, gc))) => {
                        if max_label != label {
                            if let Some(ml) = mri_labels.as_deref_mut() {
                                mri_set_vox_val(g, err, ml, x, y, z, 0, 0.0, 0)?;
                            }
                            for r in 0..gca.ninputs {
                                mri_set_vox_val(g, err, mri, x, y, z, r, 0.0, 0)?;
                            }
                            continue;
                        }
                        let Some(gc) = gc else {
                            continue;
                        };
                        if let Some(ml) = mri_labels.as_deref_mut() {
                            mri_set_vox_val(g, err, ml, x, y, z, 0, label as f32, 0)?;
                        }
                        for r in 0..gca.ninputs {
                            mri_set_vox_val(g, err, mri, x, y, z, r, gc.means[r as usize], 0)?;
                        }
                    }
                }
            }
        }
    }
    // FreeSurfer segments the volume and frees the segmentation unread
    let _ = mri_segment(g, out, err, mri, 1.0, 255.0)?;
    if border > 0 {
        let mut tmp = mri_copy(g, out, err, mri, None)?.unwrap_new();
        for z in 0..d {
            for y in 0..h {
                for x in 0..w {
                    if mri_get_vox_val(g, err, mri, x, y, z, 0, 0)? > 0.0 {
                        continue;
                    }
                    if mri_are_nonzero_in_nbhd(g, err, mri, 2 * border + 1, x, y, z)? == 0 {
                        continue;
                    }
                    let class =
                        most_likely_class(g, out, err, env, gca, &tal, transform, [x, y, z])?;
                    let Some(Some((max_label, max_prior, Some(gc)))) = class else {
                        continue;
                    };
                    if max_prior < 0.25 {
                        continue;
                    }
                    if let Some(ml) = mri_labels.as_deref_mut() {
                        mri_set_vox_val(g, err, ml, x, y, z, 0, max_label as f32, 0)?;
                    }
                    for r in 0..gca.ninputs {
                        mri_set_vox_val(g, err, &mut tmp, x, y, z, r, gc.means[r as usize], 0)?;
                    }
                }
            }
        }
        mri_copy(g, out, err, &tmp, Some(mri))?;
    }
    Ok(())
}
