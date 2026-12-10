// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The atlas's means taken from an image, as `mri_em_register -exvivo` does: `GCAupdateDistributions`
//! with `gcaMaxPriorLabel`, `GCAnodeToSourceVoxel`, `GCAnodeToSourceVoxelFloat` and
//! `GCAnodeToVoxelReal` (`utils/gca.cpp` of FreeSurfer 8.2.0, 22250-22292, 20095-20114, 1341-1418,
//! 946-967; track C's relay 59), for a voxel-to-voxel linear transform.
//!
//! Each label's new mean is the median of the image at the nodes whose source voxel's most likely
//! label (the prior point's largest prior) is that label; every class of that label at a node that
//! maps into the image takes it (`updating label <name> to use median <m>`).
//!
//! Defects (`larmorx_core::defects`; the mechanisms in `docs/findings/freesurfer-mri-em-register.md`):
//! FS-1442 (a source voxel whose prior point lies outside the prior grid: FreeSurfer crashes).

use std::io::Write;

use larmorx_core::defects::FS_1442;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::{ERROR_BADPARM, Fatal, NO_ERROR};
use larmorx_freesurfer_core::matrix::{Matrix, matrix_multiply};
use larmorx_freesurfer_core::utils::{median, nint};
use larmorx_freesurfer_mri::mri::Mri;
use larmorx_freesurfer_volume::cma::MAX_CMA_LABEL;
use larmorx_freesurfer_volume::talairachex::transform_with_matrix;

use crate::gca::{Gca, gca_template_point_to_prior, voxel_to_prior_matrix};
use crate::gcam::cma_label_to_name;
use crate::samples::{VoxelReader, load_vals};

/// FreeSurfer's exit status after a segmentation fault (as the shell reports it).
const SEGFAULT: i32 = 139;

/// `GCAnodeToVoxelReal(gca, gca->mri_tal__, ..)`'s matrix: the template volume's `r_to_i__` times
/// the node grid's `i_to_r` (`MatrixMultiply` into `gca->tmp__`).
pub fn node_to_template_matrix(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    gca: &Gca,
) -> Result<Matrix, Fatal> {
    let tal = gca.mri_tal.as_ref().expect("GCAsetup made it");
    let r_to_i = tal
        .vg
        .r_to_i
        .as_ref()
        .expect("the volume's cache is filled");
    let i_to_r = gca.node_i_to_r.as_ref().expect("GCAsetup made it");
    let m = matrix_multiply(g, out, err, Some(r_to_i), Some(i_to_r), None)?;
    Ok(m.into_new().expect("two 4 x 4 matrices"))
}

/// `GCAnodeToSourceVoxel(gca, mri, transform, xn, yn, zn, ..)` of a linear transform whose inverse
/// matrix (`lta->inv_xforms[0].m_L`) is `inv`: the node to the template (`n2t`,
/// [`node_to_template_matrix`]; `TransformWithMatrix`), to the image (`TransformWithMatrix` of
/// `inv`), checked against the image's extent in `double` and again after narrowing to `float`;
/// each coordinate then rounded with `nint`. The code is `ERROR_BADPARM` when either check fails.
pub fn gca_node_to_source_voxel(
    g: &mut Globals,
    n2t: &Matrix,
    inv: &Matrix,
    mri: &Mri,
    n: [i32; 3],
) -> (i32, [i32; 3]) {
    let t = transform_with_matrix(n2t, f64::from(n[0]), f64::from(n[1]), f64::from(n[2]));
    let c = transform_with_matrix(inv, t[0], t[1], t[2]);
    let (w, h, d) = (mri.vg.width, mri.vg.height, mri.vg.depth);
    let outside = |x: f64, y: f64, z: f64| {
        x < 0.0
            || y < 0.0
            || z < 0.0
            || x > f64::from(w - 1)
            || y > f64::from(h - 1)
            || z > f64::from(d - 1)
    };
    let f = [c[0] as f32, c[1] as f32, c[2] as f32];
    // the float check compares with the extent converted to float
    let outside_f = f[0] < 0.0
        || f[1] < 0.0
        || f[2] < 0.0
        || f[0] > (w - 1) as f32
        || f[1] > (h - 1) as f32
        || f[2] > (d - 1) as f32;
    let code = if outside(c[0], c[1], c[2]) || outside_f {
        ERROR_BADPARM
    } else {
        NO_ERROR
    };
    let v = [
        nint(g, f64::from(f[0])),
        nint(g, f64::from(f[1])),
        nint(g, f64::from(f[2])),
    ];
    (code, v)
}

/// `gcaMaxPriorLabel(gca, mri, transform, xv, yv, zv)` of a linear transform whose matrix is
/// `m_l`: the prior point of the source voxel (`getGCAP`: `GCAsourceVoxelToPrior`, `tal` the
/// template's map to the prior grid) and its label of largest prior (the first on ties; 0 for a
/// point without labels). `None` when the prior point lies outside the prior grid (FreeSurfer has
/// no prior there: FS-1442).
pub fn gca_max_prior_label(
    g: &mut Globals,
    gca: &Gca,
    tal: &larmorx_freesurfer_core::affine::AffineMatrix,
    m_l: &Matrix,
    v: [i32; 3],
) -> Option<i32> {
    let p = transform_with_matrix(m_l, f64::from(v[0]), f64::from(v[1]), f64::from(v[2]));
    let (code, pp) =
        gca_template_point_to_prior(g, gca, tal, [p[0] as f32, p[1] as f32, p[2] as f32]);
    if code != NO_ERROR {
        return None;
    }
    let gcap = gca.prior(pp[0], pp[1], pp[2])?;
    if gcap.nlabels <= 0 {
        return Some(0);
    }
    let mut maxp = gcap.priors[0];
    let mut max_label = i32::from(gcap.labels[0]);
    for n in 1..gcap.nlabels as usize {
        if gcap.priors[n] > maxp {
            maxp = gcap.priors[n];
            max_label = i32::from(gcap.labels[n]);
        }
    }
    Some(max_label)
}

/// `GCAupdateDistributions(gca, mri, transform)` of a voxel-to-voxel linear transform: `m_l` its
/// matrix, `inv` the inverse it holds (FreeSurfer's `inv_xforms[0].m_L`, which the caller chooses:
/// `mri_em_register`'s is stale, FS-1441). Each label from 0 to `MAX_CMA_LABEL` that is the most
/// likely label of at least one node's source voxel takes the median of the image's first input
/// at those voxels as the first mean of its classes at every node that maps into the image
/// (`updating label <name> to use median <m>` on standard output). A node's labels and the
/// image's values are found once (FreeSurfer finds them again for each label: the same values,
/// in the same order). A source voxel without a prior point (FS-1442): FreeSurfer crashes; larmorx
/// leaves that node out of every label (noted; reproduce: status 139).
#[allow(clippy::too_many_arguments)]
pub fn gca_update_distributions(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    gca: &mut Gca,
    mri: &Mri,
    m_l: &Matrix,
    inv: &Matrix,
) -> Result<i32, Fatal> {
    let n2t = node_to_template_matrix(g, out, err, gca)?;
    let tal = voxel_to_prior_matrix(gca, gca.mri_tal.as_ref().expect("GCAsetup made it"));
    let (nw, nh, nd) = (gca.node_width, gca.node_height, gca.node_depth);
    let reader = VoxelReader::new(mri);
    let ni = gca.ninputs.max(1) as usize;
    let mut vals = vec![0f32; ni];
    // each node: inside the image or not, its source voxel's most likely label and value
    let mut inside = Vec::with_capacity((nw.max(0) * nh.max(0) * nd.max(0)) as usize);
    let mut by_label: Vec<Vec<f32>> = vec![Vec::new(); MAX_CMA_LABEL as usize + 1];
    for x in 0..nw {
        for y in 0..nh {
            for z in 0..nd {
                let (code, v) = gca_node_to_source_voxel(g, &n2t, inv, mri, [x, y, z]);
                inside.push(code == NO_ERROR);
                if code != NO_ERROR {
                    continue;
                }
                let Some(label) = gca_max_prior_label(g, gca, &tal, m_l, v) else {
                    g.notices.add(
                        &FS_1442,
                        format!(
                            "GCAupdateDistributions: node ({x}, {y}, {z}) maps to voxel ({}, {}, {}), whose prior point lies outside the atlas (FreeSurfer crashes); left out",
                            v[0], v[1], v[2]
                        ),
                    );
                    if g.notices.reproduce() {
                        // a crash: what the program has not flushed is lost
                        return Err(Fatal::Exit(SEGFAULT));
                    }
                    continue;
                };
                if !(0..=MAX_CMA_LABEL).contains(&label) {
                    continue;
                }
                let val = match reader.as_ref() {
                    Some(rd) => rd.at(v[0], v[1], v[2], 0),
                    None => {
                        load_vals(
                            g,
                            err,
                            mri,
                            v[0] as f32,
                            v[1] as f32,
                            v[2] as f32,
                            &mut vals,
                            gca.ninputs,
                        );
                        vals[0]
                    }
                };
                by_label[label as usize].push(val);
            }
        }
    }
    for (label, all_vals) in by_label.iter_mut().enumerate() {
        if all_vals.is_empty() {
            continue;
        }
        let med = median(g, all_vals);
        let _ = writeln!(
            out,
            "updating label {} to use median {}",
            cma_label_to_name(label as i32),
            larmorx_freesurfer_core::cstd::fmt_f(f64::from(med), 0, 6)
        );
        let label = label as u16;
        let mut k = 0usize;
        for x in 0..nw {
            for y in 0..nh {
                for z in 0..nd {
                    let ins = inside[k];
                    k += 1;
                    if !ins {
                        continue;
                    }
                    let Some(ni) = crate::covar::node_index(gca, x, y, z) else {
                        continue;
                    };
                    let gcan = &mut gca.nodes[ni];
                    let nl = gcan.nlabels.max(0) as usize;
                    for n in 0..nl {
                        if gcan.labels[n] == label {
                            gcan.gcs[n].means[0] = med;
                        }
                    }
                }
            }
        }
    }
    Ok(NO_ERROR)
}
