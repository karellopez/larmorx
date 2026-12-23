// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The atlas renormalized by structure alignment with a morph as the transform, from
//! `utils/gca.cpp` of FreeSurfer 8.2.0 (track A's relay 69; wave 3.3, for `mri_ca_register
//! -align-after`, recon-all's call; `mri_ca_label` calls the same function with its morph):
//! `GCAmapRenormalizeWithAlignment` (14552), `GCAcomputeRenormalizationWithAlignment`
//! (15145-16273) with its tables (`align_labels`, `gm_labels`, `wm_labels`, `csf_labels`,
//! `lh_labels`, `rh_labels`, `mtl_labels`, 14467-14682; `set_equilavent_classes`, 19108),
//! `MRImarkPossibleBorders` (14684), the morph's half of `GCAbuildMostLikelyVolumeForStructure`
//! (18783) and `gcaGetLabelHistogram` (18993, [`gca_get_label_histogram`]).
//!
//! With a morph FreeSurfer aligns nothing: for each structure of `align_labels` it builds the
//! atlas's most likely volume of that structure through the morph's inverse (the image voxel to
//! the atlas's prior through `TransformSample`, the prior's most likely label, the node's class
//! mean of that label), erodes it, and histograms the image's voxels under it (borders between
//! tissues left out); the histogram is fitted linearly to the atlas's histogram of the label; the
//! fits, checked and combined by tissue class, rescale every class of the atlas
//! ([`gca_apply_renormalization`]), and are written to `<base>.label_intensities.txt`.
//!
//! The same values, computed faster (speed only):
//! - the image voxel's prior is the same for every structure: it is computed once (on the run's
//!   threads, each with a copy of the globals; a part that meets a notice or a message is computed
//!   again on this thread), and each structure keeps the voxels whose most likely label it is;
//! - FreeSurfer's structure volume holds the structure's voxels and zeros elsewhere (a voxel it
//!   does not write, a prior without labels or a node without the label's class, is 0: every
//!   other structure's pass sets it to 0, and the first volume is a fresh one), so the erosions,
//!   the threshold and the histogram run on the structure's bounding box with one voxel of zeros
//!   around it (clipped to the image), which gives the same voxels;
//! - `MRIsegment` of each structure volume (its result is discarded) is skipped (it can only end
//!   the program for a volume of more than 32,768 voxels along an axis: that check is kept);
//! - the atlas's histogram of every label is gathered in one pass over the nodes, each label's
//!   counts added in FreeSurfer's order (a pass that meets a notice or a message falls back to
//!   one pass per label, as FreeSurfer).
//!
//! Defects: FS-1412 (an image type `MRIvalRangeFrame` does not read leaves the range unset),
//! FS-1413 (`FS_USE_HISTO_COMBOS` reads the bin before a histogram's first when it has no peak),
//! FS-1414 to FS-1416 (the `norm_offset.plt` file of `DIAG_VERBOSE`), FS-279 (every input fitted
//! against the atlas's histograms of the first input's means: corrected, each input against its own
//! channel's; FS-1417 until 2026-12-15).

// FreeSurfer's index loops kept as written (several arrays indexed together)
#![allow(clippy::needless_range_loop)]
// FreeSurfer's label names
#![allow(non_upper_case_globals)]

use std::io::Write;
use std::path::Path;

use larmorx_core::defects::{FS_279, FS_1412, FS_1413, FS_1414, FS_1415, FS_1416};
use larmorx_freesurfer_core::cscan::{Reader, Scanf};
use larmorx_freesurfer_core::diag::{BUILD_ROOT, DIAG_WRITE, verbose_on};
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::histo::{
    Histogram, histo_add_into_second, histo_alloc, histo_clear_bins_in_place, histo_clear_in_place,
    histo_fill_holes, histo_find_highest_peak_in_region, histo_find_linear_fit,
    histo_linear_scale_in_place, histo_make_pdf_in_place, histo_plot, histo_thresh_sum,
};
use larmorx_freesurfer_core::log::{self, ERROR_BADPARM, ERROR_NOFILE, Fatal, NO_ERROR};
use larmorx_freesurfer_core::matrix::Matrix;
use larmorx_freesurfer_core::matrix_ops::fzero;
use larmorx_freesurfer_core::run::Environment;
use larmorx_freesurfer_core::sse;
use larmorx_freesurfer_core::team;
use larmorx_freesurfer_core::utils::{nint, resolve};
use larmorx_freesurfer_mri::lta::{Lta, lta_alloc};
use larmorx_freesurfer_mri::mri::{MRI_FLOAT, MRI_SHORT, MRI_UCHAR, Mri, mri_alloc_sequence};
use larmorx_freesurfer_mri::voxel::{mri_get_vox_val, mri_set_vox_val};
use larmorx_freesurfer_volume::arith::{Pair, mri_binarize, mri_val_range_frame};
use larmorx_freesurfer_volume::cma::{
    Brain_Stem, CSF, Fifth_Ventricle, Fourth_Ventricle, Left_Accumbens_area, Left_Amygdala,
    Left_Caudate, Left_Cerebellum_Cortex, Left_Cerebellum_White_Matter, Left_Cerebral_Cortex,
    Left_Cerebral_White_Matter, Left_Hippocampus, Left_Inf_Lat_Vent, Left_Lateral_Ventricle,
    Left_Pallidum, Left_Putamen, Left_Thalamus, Left_VentralDC, MAX_CMA_LABELS,
    Right_Accumbens_area, Right_Amygdala, Right_Caudate, Right_Cerebellum_Cortex,
    Right_Cerebellum_White_Matter, Right_Cerebral_Cortex, Right_Cerebral_White_Matter,
    Right_Hippocampus, Right_Inf_Lat_Vent, Right_Lateral_Ventricle, Right_Pallidum, Right_Putamen,
    Right_Thalamus, Right_VentralDC, Third_Ventricle, is_csf, is_gm, is_lat_vent,
};
use larmorx_freesurfer_volume::mriset::mri_erode;
use larmorx_freesurfer_volume::sample::sample_volume_frame;

use crate::covar::node_index;
use crate::gca::{Gca, gca_prior_to_node, gca_template_point_to_prior};
use crate::gcam::{Gcam, cma_label_to_name};
use crate::histoscale::{gca_apply_renormalization, gca_check, gca_get_label_histogram};
use crate::renorm_linear::{LinearState, linear_structure};
use crate::samples::{VoxelReader, get_node_prior, template_to_prior_matrix};
use crate::transform::{Transform, transform_sample_gcam};

/// `align_labels`: the structures whose intensities are estimated, in FreeSurfer's order.
pub const ALIGN_LABELS: [i32; 27] = [
    Left_Lateral_Ventricle,
    Right_Lateral_Ventricle,
    Right_Pallidum,
    Left_Pallidum,
    Right_Hippocampus,
    Left_Hippocampus,
    Right_Cerebral_White_Matter,
    Left_Cerebral_White_Matter,
    Left_Cerebral_Cortex,
    Right_Cerebral_Cortex,
    Right_Caudate,
    Left_Caudate,
    Left_Cerebellum_Cortex,
    Right_Cerebellum_Cortex,
    Left_Cerebellum_White_Matter,
    Right_Cerebellum_White_Matter,
    Left_Amygdala,
    Right_Amygdala,
    Left_Thalamus,
    Right_Thalamus,
    Left_Putamen,
    Right_Putamen,
    Brain_Stem,
    Right_VentralDC,
    Left_VentralDC,
    Third_Ventricle,
    Fourth_Ventricle,
];

/// `gm_labels`: the grey matter whose fits make the mean grey-matter fit.
const GM_LABELS: [i32; 6] = [
    Left_Hippocampus,
    Right_Hippocampus,
    Left_Amygdala,
    Right_Amygdala,
    Left_Cerebral_Cortex,
    Right_Cerebral_Cortex,
];
/// `wm_labels`.
const WM_LABELS: [i32; 2] = [Left_Cerebral_White_Matter, Right_Cerebral_White_Matter];
/// `csf_labels`.
const CSF_LABELS: [i32; 4] = [
    Left_Lateral_Ventricle,
    Right_Lateral_Ventricle,
    Third_Ventricle,
    Fourth_Ventricle,
];
/// `lh_labels` and `rh_labels`: a structure estimated on one side only gives the other its fit.
const LH_LABELS: [i32; 12] = [
    Left_Lateral_Ventricle,
    Left_Cerebral_White_Matter,
    Left_Hippocampus,
    Left_Cerebral_Cortex,
    Left_Caudate,
    Left_Cerebellum_Cortex,
    Left_Cerebellum_White_Matter,
    Left_Amygdala,
    Left_Thalamus,
    Left_Putamen,
    Left_Pallidum,
    Left_VentralDC,
];
const RH_LABELS: [i32; 12] = [
    Right_Lateral_Ventricle,
    Right_Cerebral_White_Matter,
    Right_Hippocampus,
    Right_Cerebral_Cortex,
    Right_Caudate,
    Right_Cerebellum_Cortex,
    Right_Cerebellum_White_Matter,
    Right_Amygdala,
    Right_Thalamus,
    Right_Putamen,
    Right_Pallidum,
    Right_VentralDC,
];
/// `mtl_labels` (`FS_USE_HISTO_COMBOS`).
const MTL_LABELS: [i32; 4] = [
    Left_Amygdala,
    Right_Amygdala,
    Left_Hippocampus,
    Right_Hippocampus,
];

/// `set_equilavent_classes`: each label's tissue class (1 CSF, 2 white matter, 3 grey matter, 0
/// none); a label not listed is its own number (a class only for labels 1 to 3).
pub fn equivalent_classes() -> Vec<i32> {
    let mut e: Vec<i32> = (0..MAX_CMA_LABELS).collect();
    let first: [i32; 40] = [
        0, 1, 2, 3, 1, 1, 0, 2, 3, 3, 3, 3, 3, 3, 1, 1, 2, 3, 3, 0, 0, 0, 0, 0, 1, 0, 3, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    ];
    e[..40].copy_from_slice(&first);
    // 40 to 71 as the left side's
    let from: [usize; 32] = [
        1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 17, 18, 19, 20, 25, 26, 27, 28, 29, 30, 31, 32,
        33, 34, 35, 36, 37, 38, 39,
    ];
    for (i, &f) in from.iter().enumerate() {
        e[40 + i] = e[f];
    }
    e[72] = 1;
    e[73] = 0;
    e[74] = e[73];
    e[75] = 1;
    e[76] = e[75];
    e[77] = 2;
    e[78] = 2;
    e[79] = e[78];
    e[80] = 2;
    e[81] = 2;
    e[82] = e[81];
    e[83] = 0;
    e[84] = e[83];
    e[186] = 2;
    e[187] = e[186];
    e
}

/// `MRImarkPossibleBorders(mri, NULL, border_thresh)`: whether each voxel of frame 0 differs by at
/// least `border_thresh` from one of its six neighbours (clamped to the volume), in `x + width
/// (y + height z)` order.
pub fn mark_possible_borders(
    g: &mut Globals,
    err: &mut dyn Write,
    mri: &Mri,
    border_thresh: f32,
) -> Result<Vec<bool>, Fatal> {
    let (w, h, d) = (
        mri.vg.width.max(0),
        mri.vg.height.max(0),
        mri.vg.depth.max(0),
    );
    let n = w as usize * h as usize * d as usize;
    let mut out = vec![false; n];
    let reader = VoxelReader::new(mri);
    let mut get = |g: &mut Globals, x: i32, y: i32, z: i32| -> Result<f32, Fatal> {
        match reader {
            Some(r) => Ok(r.at(x, y, z, 0)),
            None => mri_get_vox_val(g, err, mri, x, y, z, 0, 0),
        }
    };
    let clamp = |v: i32, m: i32| v.clamp(0, m - 1);
    // the six neighbours in FreeSurfer's order (x - 1, then y - 1, z - 1, z + 1, y + 1, x + 1)
    const NBRS: [(i32, i32, i32); 6] = [
        (-1, 0, 0),
        (0, -1, 0),
        (0, 0, -1),
        (0, 0, 1),
        (0, 1, 0),
        (1, 0, 0),
    ];
    for x in 0..w {
        for y in 0..h {
            for z in 0..d {
                let val0 = get(g, x, y, z)?;
                for (xk, yk, zk) in NBRS {
                    let val = get(g, clamp(x + xk, w), clamp(y + yk, h), clamp(z + zk, d))?;
                    if sse::sub(val, val0).abs() >= border_thresh {
                        out[x as usize + w as usize * (y as usize + h as usize * z as usize)] =
                            true;
                        break;
                    }
                }
            }
        }
    }
    Ok(out)
}

/// A voxel of a structure's most likely volume: its place and the node class whose means it
/// takes (`gca.nodes[node].gcs[k]`).
#[derive(Clone, Copy, Debug)]
struct RegionVoxel {
    x: i32,
    y: i32,
    z: i32,
    node: u32,
    k: u32,
}

/// What the voxels' pass reads.
struct VoxCtx<'a> {
    gca: &'a Gca,
    gcam: &'a Gcam,
    tal: larmorx_freesurfer_core::affine::AffineMatrix,
    /// `ALIGN_LABELS`' index of each label (-1: not aligned)
    slot: Vec<i8>,
    extent: (i32, i32, i32),
}

/// For the slices `z0..z1`, each voxel whose prior (through the morph, `GCAsourceVoxelToPrior`)
/// lies inside the prior grid, has labels, and whose most likely label (the last of the highest
/// priors) is a structure of `ALIGN_LABELS` with a class at the prior's node: the voxel and that
/// class, in the structure's list, in FreeSurfer's order (z, then y, then x).
fn region_voxels(
    g: &mut Globals,
    err: &mut dyn Write,
    cx: &VoxCtx<'_>,
    z0: i32,
    z1: i32,
    lists: &mut [Vec<RegionVoxel>],
) -> Result<(), Fatal> {
    let (w, h, _) = cx.extent;
    for z in z0..z1 {
        for y in 0..h {
            for x in 0..w {
                let (_, t) = transform_sample_gcam(g, err, cx.gcam, x as f32, y as f32, z as f32)?;
                let (code, p) = gca_template_point_to_prior(g, cx.gca, &cx.tal, t);
                if code != NO_ERROR {
                    continue;
                }
                let Some(gcap) = cx.gca.prior(p[0], p[1], p[2]) else {
                    continue;
                };
                if gcap.nlabels <= 0 {
                    continue;
                }
                let nl = (gcap.nlabels as usize)
                    .min(gcap.labels.len())
                    .min(gcap.priors.len());
                if nl == 0 {
                    continue;
                }
                let mut max_prior = gcap.priors[0];
                let mut max_label = gcap.labels[0];
                for n in 1..nl {
                    if gcap.priors[n] >= max_prior {
                        max_prior = gcap.priors[n];
                        max_label = gcap.labels[n];
                    }
                }
                let s = cx.slot.get(usize::from(max_label)).copied().unwrap_or(-1);
                if s < 0 {
                    continue;
                }
                let nn = gca_prior_to_node(g, cx.gca, p);
                let Some(ni) = node_index(cx.gca, nn[0], nn[1], nn[2]) else {
                    continue;
                };
                let gcan = &cx.gca.nodes[ni];
                let nl = (gcan.nlabels.max(0) as usize)
                    .min(gcan.labels.len())
                    .min(gcan.gcs.len());
                let mut k = None;
                for n in 0..nl {
                    if gcan.labels[n] == max_label {
                        k = Some(n);
                    }
                }
                let Some(k) = k else {
                    continue;
                };
                lists[s as usize].push(RegionVoxel {
                    x,
                    y,
                    z,
                    node: ni as u32,
                    k: k as u32,
                });
            }
        }
    }
    Ok(())
}

/// Every structure's voxels ([`region_voxels`] over the image), on the run's threads.
fn structure_voxels(
    g: &mut Globals,
    err: &mut dyn Write,
    gca: &Gca,
    mri: &Mri,
    gcam: &Gcam,
) -> Result<Vec<Vec<RegionVoxel>>, Fatal> {
    let mut slot = vec![-1i8; usize::from(u16::MAX) + 1];
    for (j, &l) in ALIGN_LABELS.iter().enumerate() {
        slot[l as usize] = j as i8;
    }
    let extent = (
        mri.vg.width.max(0),
        mri.vg.height.max(0),
        mri.vg.depth.max(0),
    );
    let cx = VoxCtx {
        gca,
        gcam,
        tal: template_to_prior_matrix(gca),
        slot,
        extent,
    };
    let depth = extent.2;
    let mut lists: Vec<Vec<RegionVoxel>> = vec![Vec::new(); ALIGN_LABELS.len()];
    let nt = i32::try_from(g.threads).unwrap_or(1).clamp(1, depth.max(1));
    if nt <= 1 {
        region_voxels(g, err, &cx, 0, depth, &mut lists)?;
        return Ok(lists);
    }
    let per = (depth + nt - 1) / nt;
    let chunks: Vec<(i32, i32)> = (0..nt)
        .map(|k| (k * per, ((k + 1) * per).min(depth)))
        .filter(|&(a, b)| a < b)
        .collect();
    let jobs: Vec<_> = chunks.iter().map(|&(z0, z1)| (g.clone(), z0, z1)).collect();
    let cx = &cx;
    let parts: Vec<Option<Vec<Vec<RegionVoxel>>>> =
        team::map(nt as usize, jobs, |(mut tg, z0, z1)| {
            let before = tg.notices.clone();
            let errno = tg.errno;
            let mut e = Vec::new();
            let mut part = vec![Vec::new(); ALIGN_LABELS.len()];
            region_voxels(&mut tg, &mut e, cx, z0, z1, &mut part).ok()?;
            (e.is_empty() && tg.notices == before && tg.errno == errno).then_some(part)
        });
    for (&(z0, z1), part) in chunks.iter().zip(parts) {
        match part {
            Some(part) => {
                for (l, p) in lists.iter_mut().zip(part) {
                    l.extend(p);
                }
            }
            // this part on this thread (its notices and messages in FreeSurfer's order)
            None => region_voxels(g, err, cx, z0, z1, &mut lists)?,
        }
    }
    Ok(lists)
}

/// The voxel of `m` at whole coordinates as `MRIsampleVolumeFrame` gives it (straight from the
/// buffer for the types whose value is a `float` exactly).
#[allow(clippy::too_many_arguments)]
fn whole_sample(
    g: &mut Globals,
    err: &mut dyn Write,
    m: &Mri,
    reader: Option<&VoxelReader<'_>>,
    x: i32,
    y: i32,
    z: i32,
    frame: i32,
) -> f64 {
    if let Some(r) = reader
        && frame >= 0
        && frame < r.nframes()
        && matches!(m.mtype, MRI_UCHAR | MRI_SHORT | MRI_FLOAT)
    {
        return f64::from(r.at(x, y, z, frame));
    }
    let mut v = 0.0f64;
    sample_volume_frame(
        g,
        err,
        m,
        f64::from(x),
        f64::from(y),
        f64::from(z),
        frame,
        &mut v,
    );
    v
}

/// The histogram of one structure (the morph's branch of the structure loop): the structure's
/// most likely volume (`GCAbuildMostLikelyVolumeForStructure` with no border; the white matter's
/// eroded once in place), eroded (`MRIerode`), thresholded at 1 to 0 and 128 (`MRIbinarize`); each
/// image voxel under it of `frame` that is not 0 (`FZERO`) nor a possible border counted in
/// `h_mri`'s bin `nint((val - fmin) / bin_size)` (clamped to its bins). The voxels counted.
#[allow(clippy::too_many_arguments)]
fn structure_histogram(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    gca: &Gca,
    mri: &Mri,
    frame: i32,
    region: &[RegionVoxel],
    white: bool,
    borders: &[bool],
    h_mri: &mut Histogram,
    fmin: f32,
    eroded: Option<(&Environment, Option<&Path>, &str)>,
) -> Result<i32, Fatal> {
    let (w, h, d) = (mri.vg.width, mri.vg.height, mri.vg.depth);
    if w > 32768 || h > 32768 || d > 32768 {
        // MRIsegment's check of the structure volume (the same extent)
        larmorx_freesurfer_filter::segment::mri_segment(g, out, err, mri, 1.0, 255.0)?;
    }
    if region.is_empty() {
        if let Some((env, dir, name)) = eroded {
            write_eroded(g, out, err, env, dir, name, mri, None, [0; 3])?;
        }
        return Ok(0);
    }
    let (mut lo, mut hi) = ([i32::MAX; 3], [i32::MIN; 3]);
    for v in region {
        for (a, c) in [v.x, v.y, v.z].into_iter().enumerate() {
            lo[a] = lo[a].min(c);
            hi[a] = hi[a].max(c);
        }
    }
    let ext = [w, h, d];
    for a in 0..3 {
        lo[a] = (lo[a] - 1).max(0);
        hi[a] = (hi[a] + 1).min(ext[a] - 1);
    }
    let (sw, sh, sd) = (hi[0] - lo[0] + 1, hi[1] - lo[1] + 1, hi[2] - lo[2] + 1);
    let mut seg = mri_alloc_sequence(g, out, err, sw, sh, sd, mri.mtype, mri.nframes)?;
    let ninputs = gca.ninputs.max(0);
    for v in region {
        let gc = &gca.nodes[v.node as usize].gcs[v.k as usize];
        for r in 0..ninputs {
            let mean = gc.means.get(r as usize).copied().unwrap_or(0.0);
            mri_set_vox_val(
                g,
                err,
                &mut seg,
                v.x - lo[0],
                v.y - lo[1],
                v.z - lo[2],
                r,
                mean,
                0,
            )?;
        }
    }
    if white {
        // wm so big it's hard to localize with a linear xform
        mri_erode(g, out, err, Pair::Same(&mut seg))?;
    }
    let mut aligned = mri_erode(g, out, err, Pair::New(&seg))?.unwrap_new();
    drop(seg);
    mri_binarize(g, out, err, Pair::Same(&mut aligned), 1.0, 0.0, 128.0)?;
    if let Some((env, dir, name)) = eroded {
        write_eroded(g, out, err, env, dir, name, mri, Some(&aligned), lo)?;
    }
    let ra = VoxelReader::new(&aligned);
    let rm = VoxelReader::new(mri);
    let nbins = h_mri.nbins;
    let mut num = 0i32;
    for x in lo[0]..=hi[0] {
        for y in lo[1]..=hi[1] {
            for z in lo[2]..=hi[2] {
                let val = whole_sample(
                    g,
                    err,
                    &aligned,
                    ra.as_ref(),
                    x - lo[0],
                    y - lo[1],
                    z - lo[2],
                    frame,
                );
                if val.abs() < 1e-15 {
                    // not in this structure
                    continue;
                }
                let val = whole_sample(g, err, mri, rm.as_ref(), x, y, z, frame);
                if fzero(val) {
                    // skull stripped
                    continue;
                }
                if borders[x as usize + w as usize * (y as usize + h as usize * z as usize)] {
                    // avoid border voxels - matches erosion
                    continue;
                }
                let mut bin = nint(
                    g,
                    sse::div64(sse::sub64(val, f64::from(fmin)), f64::from(h_mri.bin_size)),
                );
                if bin >= nbins {
                    bin = nbins - 1;
                } else if bin < 0 {
                    bin = 0;
                }
                let b = bin as usize;
                h_mri.counts[b] = sse::add(h_mri.counts[b], 1.0);
                num += 1;
            }
        }
    }
    Ok(num)
}

/// `DIAG_WRITE`'s `<base>_label<l>_eroded.mgz` (relay 75): FreeSurfer's eroded, thresholded
/// structure volume, a clone of the image (its header, type and frames) zero outside the
/// structure's box `aligned` (placed at `lo`; the box is the volume's own computation, cropped:
/// outside it every voxel is 0 in FreeSurfer's too).
#[allow(clippy::too_many_arguments)]
fn write_eroded(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    env: &Environment,
    dir: Option<&Path>,
    name: &str,
    mri: &Mri,
    aligned: Option<&Mri>,
    lo: [i32; 3],
) -> Result<(), Fatal> {
    let mut full = larmorx_freesurfer_volume::arith::mri_clone(g, out, err, mri, None)?
        .into_new()
        .expect("a clone");
    if let Some(a) = aligned {
        for f in 0..a.nframes {
            for z in 0..a.vg.depth {
                for y in 0..a.vg.height {
                    for x in 0..a.vg.width {
                        let v = mri_get_vox_val(g, err, a, x, y, z, f, 0)?;
                        if v != 0.0 {
                            mri_set_vox_val(
                                g,
                                err,
                                &mut full,
                                x + lo[0],
                                y + lo[1],
                                z + lo[2],
                                f,
                                v,
                                0,
                            )?;
                        }
                    }
                }
            }
        }
    }
    larmorx_freesurfer_io::mriio::mri_write(g, out, err, env, dir, &mut full, name, None, -1)?;
    Ok(())
}

/// The classes' mean an input's atlas histograms are built from (FS-279): the input's own by
/// default, the first under `reproduce` (FreeSurfer's `gcaGetLabelHistogram(gca, l, 0, ..)` for
/// every input); the first for an input the atlas has no channel of (the program then stops).
fn atlas_frame(g: &Globals, gca: &Gca, frame: i32) -> usize {
    if frame > 0 && !g.notices.reproduce() && frame < gca.ninputs {
        frame as usize
    } else {
        0
    }
}

/// The atlas's histogram of each label (`gcaGetLabelHistogram(gca, label, frame, ..)`: FreeSurfer's
/// frame 0 for every input, FS-279; the input's own frame by default):
/// gathered in one pass over the nodes when that pass meets no notice and no message, each
/// label's counts added in the order of FreeSurfer's pass for that label; otherwise one pass per
/// label, as FreeSurfer.
struct LabelHistograms {
    counts: Option<std::collections::HashMap<i32, Vec<f32>>>,
    /// the classes' mean used (FreeSurfer: 0 for every input, FS-279)
    frame: usize,
}

impl LabelHistograms {
    fn new(g: &mut Globals, gca: &Gca, frame: usize) -> LabelHistograms {
        let mut tg = g.clone();
        let before = tg.notices.clone();
        let errno = tg.errno;
        let mut map: std::collections::HashMap<i32, Vec<f32>> = std::collections::HashMap::new();
        for zn in 0..gca.node_depth {
            for yn in 0..gca.node_height {
                for xn in 0..gca.node_width {
                    let gcan = gca.node(xn, yn, zn);
                    let nl = (gcan.nlabels.max(0) as usize).min(gcan.labels.len());
                    for n in 0..nl {
                        let label = i32::from(gcan.labels[n]);
                        let gc = &gcan.gcs[n];
                        let prior = get_node_prior(&mut tg, gca, label, xn, yn, zn);
                        if prior != 0.0 {
                            let mut b = nint(&mut tg, f64::from(gc.means[frame]));
                            b = b.clamp(0, 255);
                            let c = map.entry(label).or_insert_with(|| vec![0.0; 256]);
                            c[b as usize] = sse::add(c[b as usize], prior);
                        }
                    }
                }
            }
        }
        let clean = tg.notices == before && tg.errno == errno;
        LabelHistograms {
            counts: clean.then_some(map),
            frame,
        }
    }

    /// Whether the label has no class with a prior in the atlas (its histogram is all 0: no
    /// peak).
    fn absent(&self, label: i32) -> bool {
        self.counts
            .as_ref()
            .is_some_and(|m| !m.contains_key(&label))
    }

    fn get(
        &self,
        g: &mut Globals,
        err: &mut dyn Write,
        gca: &Gca,
        label: i32,
    ) -> Result<Histogram, Fatal> {
        let Some(m) = &self.counts else {
            return gca_get_label_histogram(g, err, gca, label, self.frame);
        };
        let mut h = histo_alloc(g, err, 256)?;
        for b in 0..h.nbins.max(0) as usize {
            h.bins[b] = b as f32;
        }
        if let Some(c) = m.get(&label) {
            h.counts[..256].copy_from_slice(c);
        }
        Ok(h)
    }
}

/// The range of `lower_thresh`, `upper_thresh` FreeSurfer accepts for a structure's fitted peak.
fn thresholds(l: i32) -> (f32, f32) {
    match l {
        Brain_Stem | Left_VentralDC | Right_VentralDC => (80.0, 110.0),
        Left_Caudate | Right_Caudate => (50.0, 100.0),
        Left_Cerebral_Cortex | Right_Cerebral_Cortex => (40.0, 95.0),
        Left_Pallidum | Right_Pallidum => (75.0, 135.0),
        Left_Thalamus | Right_Thalamus => (75.0, 120.0),
        Left_Hippocampus | Right_Hippocampus | Left_Amygdala | Right_Amygdala => (50.0, 90.0),
        Left_Cerebral_White_Matter | Right_Cerebral_White_Matter => (90.0, 130.0),
        Left_Putamen | Right_Putamen => (60.0, 107.0),
        Left_Lateral_Ventricle
        | Right_Lateral_Ventricle
        | Third_Ventricle
        | Fourth_Ventricle
        | CSF => (0.0, 55.0),
        Left_Inf_Lat_Vent | Right_Inf_Lat_Vent => (0.0, 65.0),
        _ => (0.0, 256.0),
    }
}

/// C's `printf` of one number with `fmt`.
fn cf(fmt: &str, x: f64) -> String {
    larmorx_freesurfer_core::cstd::format_double(fmt, x).unwrap_or_default()
}

/// `h->bins[b]`, FS-1413's read before the first bin (`b` -1, a histogram without a peak) giving
/// 0 with its notice.
fn bin_value(g: &mut Globals, h: &Histogram, b: i32, what: &str) -> f32 {
    if b < 0 || b as usize >= h.bins.len() {
        g.notices.add(
            &FS_1413,
            format!("GCAcomputeRenormalizationWithAlignment (FS_USE_HISTO_COMBOS): the {what} histogram has no peak; FreeSurfer reads the memory before its first bin, larmorx reads 0"),
        );
        return 0.0;
    }
    h.bins[b as usize]
}

/// The per-run state of the scales.
struct Fits {
    scales: Vec<f32>,
    offsets: Vec<f32>,
    peaks: Vec<f32>,
    computed: Vec<i32>,
}

/// What `GCAcomputeRenormalizationWithAlignment` maps the image's voxels through.
pub enum Alignment<'a> {
    /// A morph (inverted): nothing is aligned (`mri_ca_register -align-after`, `mri_ca_label`).
    Morph(&'a Gcam),
    /// A linear transform (`mri_ca_register -align`): each structure aligned to the image.
    Linear(&'a mut Transform),
    /// The same with enlarged ventricles handled (`handle_expanded_ventricles`, `mri_ca_label
    /// -bigventricles`): the lateral ventricles' alignment starts from a search of its own.
    LinearVentricles(&'a mut Transform),
}

impl Alignment<'_> {
    /// The same transform, for one more call.
    pub fn reborrow(&mut self) -> Alignment<'_> {
        match self {
            Alignment::Morph(m) => Alignment::Morph(m),
            Alignment::Linear(t) => Alignment::Linear(t),
            Alignment::LinearVentricles(t) => Alignment::LinearVentricles(t),
        }
    }
}

/// The fits FreeSurfer copies to its caller (`plabel_scales`, `plabel_offsets`, `plabel_peaks`,
/// `plabel_computed`): the last input's.
#[derive(Clone, Debug)]
pub struct Renormalization {
    pub scales: Vec<f32>,
    pub offsets: Vec<f32>,
    pub peaks: Vec<f32>,
    pub computed: Vec<i32>,
}

/// `GCAmapRenormalizeWithAlignment(gca, mri, transform, logfp, base_name, NULL, 0)` with a morph
/// transform (`gcam`, inverted: its inverse index volumes), as `mri_ca_register -align-after` and
/// `mri_ca_label` call it: for each frame of `mri`, the structures' fits (standard output: the
/// atlas's and the image's peaks, each fit or why it is rejected), the fits completed by side and
/// tissue class, the atlas's classes rescaled ([`gca_apply_renormalization`], `ggca_label`
/// FreeSurfer's `Ggca_label`), and with a base name the file `<base>.label_intensities.txt` in
/// `dir` (`<label> <name> <scale %2.2f> <offset %2.1f> <peak %2.0f>` for each label with a fit;
/// `ERROR_NOFILE` when it cannot be opened; `EXIT_AFTER_INT` set: the program ends there, status
/// 0). `NO_ERROR`.
/// With `DIAG_WRITE` each structure's eroded volume and histograms are written.
#[allow(clippy::too_many_arguments)]
pub fn gca_map_renormalize_with_alignment(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    env: &Environment,
    dir: Option<&Path>,
    gca: &mut Gca,
    mri: &Mri,
    gcam: &Gcam,
    logfp: Option<&mut dyn Write>,
    base_name: Option<&str>,
    ggca_label: i32,
) -> Result<i32, Fatal> {
    gca_compute_renormalization_with_alignment(
        g,
        out,
        err,
        env,
        dir,
        gca,
        mri,
        Alignment::Morph(gcam),
        None,
        logfp,
        base_name,
        ggca_label,
    )?;
    Ok(NO_ERROR)
}

/// `GCAcomputeRenormalizationWithAlignment(gca, mri, transform, logfp, base_name, plta, 0, ...)`:
/// as [`gca_map_renormalize_with_alignment`], through a morph or a linear transform
/// ([`Alignment`]). With a linear transform each structure is aligned to the image first
/// ([`crate::renorm_linear::linear_structure`]; peaks below 0.03 and histogram overlaps up to 0.001
/// rejected, against 0.01 and none with a morph). `plta`: FreeSurfer's `plta` when the caller gives
/// one: the array of transforms already found (a structure's transform looked up by its label);
/// a structure's transform is then kept for the array (the cerebral cortex takes its side's white
/// matter's), a fit counts as one that initialises the morph (computed 2) when its structure's
/// alignment was valid, and at the end the kept transforms of those fits replace the array
/// (`LTAalloc` on the image, each with its label; none: the array kept) and `<n> transforms
/// computed` is printed. Returns the last input's fits.
#[allow(clippy::too_many_arguments)]
pub fn gca_compute_renormalization_with_alignment(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    env: &Environment,
    dir: Option<&Path>,
    gca: &mut Gca,
    mri: &Mri,
    how: Alignment,
    plta: Option<&mut Option<Lta>>,
    mut logfp: Option<&mut dyn Write>,
    base_name: Option<&str>,
    ggca_label: i32,
) -> Result<Renormalization, Fatal> {
    let ventricles = matches!(how, Alignment::LinearVentricles(_));
    let (gcam, mut transform) = match how {
        Alignment::Morph(m) => (Some(m), None),
        Alignment::Linear(t) | Alignment::LinearVentricles(t) => (None, Some(t)),
    };
    let linear = gcam.is_none();
    let mut lin = LinearState::new();
    lin.expanded_ventricles = ventricles;
    // DIAG_WRITE's files (relay 75): each structure's eroded volume and histograms, named after
    // the base name (`(null)` without one, as glibc prints it)
    let diag_base = (g.gdiag & DIAG_WRITE != 0).then(|| base_name.unwrap_or("(null)").to_string());
    // a morph: trust the registration more
    let (peak_threshold, overlap_threshold) = if linear {
        (0.03f32, 0.001f32)
    } else {
        (0.01f32, -1.0f32)
    };
    let nl = MAX_CMA_LABELS as usize;
    let mut f = Fits {
        scales: vec![0.0; nl],
        offsets: vec![0.0; nl],
        peaks: vec![0.0; nl],
        computed: vec![0; nl],
    };
    let equiv_class = equivalent_classes();
    let _ = writeln!(out, "renormalizing by structure alignment....");
    let borders = mark_possible_borders(g, err, mri, 15.0)?;
    let mut regions: Option<Vec<Vec<RegionVoxel>>> = None;
    for frame in 0..mri.nframes.max(0) {
        for l in 0..nl {
            f.scales[l] = 1.0;
            f.offsets[l] = 0.0;
            f.computed[l] = 0;
            // not estimated yet
            lin.m_by_label[l] = None;
        }
        let _ = writeln!(out, "renormalizing input #{frame}");
        // FS-279 (FS-1417 until 2026-12-15, retired as the same case): FreeSurfer builds every
        // input's atlas histograms from the classes' first means (`gcaGetLabelHistogram(gca, label,
        // 0, ..)`); corrected by default (rule A): each input against its own channel's means;
        // `reproduce`: the first channel's
        let hframe = atlas_frame(g, gca, frame);
        if frame > 0 && frame < gca.ninputs {
            g.notices.add(
                &FS_279,
                if g.notices.reproduce() {
                    "GCAcomputeRenormalizationWithAlignment: an input after the first fitted against the atlas's histograms of the first input's means (FreeSurfer's)"
                } else {
                    "GCAcomputeRenormalizationWithAlignment: each input after the first fitted against the atlas's histograms of its own channel's means (FreeSurfer: the first input's)"
                },
            );
        }
        let (fmin, fmax) = value_range(g, err, mri, frame)?;
        let nbins = 256i32;
        let mut h_mri = histo_alloc(g, err, nbins)?;
        let mut h_mtl = histo_alloc(g, err, nbins)?;
        let mut h_caudate = histo_alloc(g, err, nbins)?;
        let hists = LabelHistograms::new(g, gca, hframe);
        for (j, &l) in ALIGN_LABELS.iter().enumerate() {
            // the linear branch: the structure aligned (its moved volume and its transform)
            let mut m_l: Option<Matrix> = None;
            let mut aligned: Option<Mri> = None;
            if let Some(tr) = transform.as_deref_mut() {
                let lta = plta.as_deref().and_then(|p| p.as_ref());
                let (a, m) = linear_structure(
                    g,
                    out,
                    err,
                    env,
                    dir,
                    gca,
                    mri,
                    frame,
                    l,
                    tr,
                    &mut lin,
                    &f.computed,
                    &f.scales,
                    &f.offsets,
                    lta,
                    diag_base.as_deref(),
                )?;
                (aligned, m_l) = (Some(a), Some(m));
            } else {
                if mri.nframes != gca.ninputs {
                    log::error_exit(
                        g,
                        err,
                        ERROR_BADPARM,
                        &format!(
                            "GCAbuildMostLikelyVolume: mri->frames ({}) does not match gca->ninputs ({})",
                            mri.nframes, gca.ninputs
                        ),
                    )?;
                }
                if regions.is_none() {
                    let m = gcam.expect("the morph's branch");
                    regions = Some(structure_voxels(g, err, gca, mri, m)?);
                }
            }
            histo_clear_in_place(&mut h_mri);
            h_mri.bin_size = (f64::from(sse::sub(fmax, fmin)) / 255.0) as f32;
            if h_mri.bin_size < 1.0 && (mri.mtype == MRI_UCHAR || mri.mtype == MRI_SHORT) {
                h_mri.bin_size = 1.0;
            }
            for i in 0..nbins as usize {
                h_mri.bins[i] = sse::mul((i + 1) as f32, h_mri.bin_size);
            }
            let white = l == Left_Cerebral_White_Matter || l == Right_Cerebral_White_Matter;
            let eroded_name = diag_base
                .as_ref()
                .map(|b| format!("{b}_label{l}_eroded.mgz"));
            let num = match aligned {
                Some(a) => linear_histogram(
                    g,
                    out,
                    err,
                    mri,
                    frame,
                    a,
                    &borders,
                    &mut h_mri,
                    fmin,
                    eroded_name.as_deref().map(|n| (env, dir, n)),
                )?,
                None => structure_histogram(
                    g,
                    out,
                    err,
                    gca,
                    mri,
                    frame,
                    &regions.as_ref().expect("computed above")[j],
                    white,
                    &borders,
                    &mut h_mri,
                    fmin,
                    eroded_name.as_deref().map(|n| (env, dir, n)),
                )?,
            };
            let mut h_gca = hists.get(g, err, gca, l)?;
            let gca_peak = histo_find_highest_peak_in_region(&h_gca, 0, h_gca.nbins);
            histo_make_pdf_in_place(&mut h_gca);
            if gca_peak < 0 {
                continue;
            }
            if gca_peak >= h_gca.nbins {
                let _ = writeln!(
                    err,
                    "ERROR: GCAmapRenormalizeWithAlignment: gca peak(={gca_peak}) >= h_gca->nbins(={})",
                    h_gca.nbins
                );
                let _ = out.flush();
                return Err(Fatal::Exit(1));
            }
            let gp = gca_peak as usize;
            let _ = writeln!(
                out,
                "gca peak = {} ({})",
                cf("%2.5f", f64::from(h_gca.counts[gp])),
                cf("%2.0f", f64::from(h_gca.bins[gp]))
            );
            let li = l as usize;
            f.peaks[li] = h_gca.bins[gp];
            let (lower_thresh, upper_thresh) = thresholds(l);
            histo_clear_bins_in_place(&mut h_mri, 0, (lower_thresh - 1.0) as i32);
            histo_clear_bins_in_place(&mut h_mri, (upper_thresh + 1.0) as i32, 255);
            let mri_peak = histo_find_highest_peak_in_region(&h_mri, 0, h_mri.nbins);
            histo_fill_holes(g, &mut h_mri);
            if l == Left_Caudate || l == Right_Caudate {
                unit_bins(&mut h_caudate, nbins);
                histo_add_into_second(g, &h_mri, &mut h_caudate);
            }
            if l == Left_Hippocampus
                || l == Right_Hippocampus
                || l == Left_Amygdala
                || l == Right_Amygdala
            {
                unit_bins(&mut h_mtl, nbins);
                histo_add_into_second(g, &h_mri, &mut h_mtl);
            }
            histo_make_pdf_in_place(&mut h_mri);
            if mri_peak >= 0 {
                let mp = mri_peak as usize;
                let _ = writeln!(
                    out,
                    "mri peak = {} ({})",
                    cf("%2.5f", f64::from(h_mri.counts[mp])),
                    cf("%2.0f", f64::from(h_mri.bins[mp]))
                );
            }
            if is_csf(l) && mri_peak >= 0 && h_mri.bins[mri_peak as usize] > 55.0 {
                let _ = writeln!(
                    out,
                    "CSF peak too bright - rejecting (label #{l}), h_mri->bins[{mri_peak}]={}",
                    cf("%.6f", f64::from(h_mri.bins[mri_peak as usize]))
                );
                continue;
            }
            if mri_peak < 0 || h_mri.counts[mri_peak as usize] < peak_threshold || num <= 50 {
                // not enough to reliably estimate density
                if mri_peak < 0 || h_mri.counts[mri_peak as usize] < peak_threshold {
                    let c = if mri_peak < 0 {
                        0.0
                    } else {
                        f64::from(h_mri.counts[mri_peak as usize])
                    };
                    let _ = writeln!(
                        out,
                        "uniform distribution in MR -rejecting arbitrary fit (label #{l}), peak_threshold={}, h_mri->counts[{mri_peak}]={}",
                        cf("%.6f", f64::from(peak_threshold)),
                        cf("%.6f", c)
                    );
                }
                continue;
            }
            if let Some(m) = m_l.take()
                && plta.is_some()
                && !is_gm(l)
            {
                // store it for assembling an LTA later (GM will be copied from WM later)
                lin.m_by_label[li] = Some(m);
            }
            let mp = mri_peak as usize;
            if let Some(b) = diag_base.as_ref() {
                histo_plot(&h_mri, dir, &format!("{b}_label{l}_mri.plt"));
                histo_plot(&h_gca, dir, &format!("{b}_label{l}_gca.plt"));
            }
            let overlap = histo_thresh_sum(g, &h_mri, &h_gca, 0.025);
            if is_lat_vent(l) || overlap > overlap_threshold {
                let (_, a, b) = histo_find_linear_fit(g, &h_gca, &h_mri, 0.025, 4.0, 0.0, 0.0);
                f.scales[li] = a;
                f.offsets[li] = b;
                let val = f64::from(sse::add(sse::mul(h_gca.bins[gp], a), b));
                let (lo, hi) = (f64::from(lower_thresh), f64::from(upper_thresh));
                if (val < lo || val > hi)
                    || (h_mri.bins[mp] < lower_thresh || h_mri.bins[mp] > upper_thresh)
                {
                    let _ = writeln!(
                        out,
                        "{}: unreasonable value ({}/{}), not in range [{}, {}] - rejecting",
                        cma_label_to_name(l),
                        cf("%2.1f", val),
                        cf("%2.1f", f64::from(h_mri.bins[mp])),
                        cf("%2.0f", lo),
                        cf("%2.0f", hi)
                    );
                    f.scales[li] = 1.0;
                    f.offsets[li] = 1.0;
                    continue;
                }
                // only allow certain labels to be used for initializing the 3d morph
                // (which is what happens when computed[l] = 2)
                f.computed[li] = if lin.det > 0.0 { 2 } else { 1 };
                let _ = writeln!(
                    out,
                    "{} ({l}): linear fit = {} x + {} ({num} voxels, overlap={})",
                    cma_label_to_name(l),
                    cf("%2.2f", f64::from(f.scales[li])),
                    cf("%2.1f", f64::from(f.offsets[li])),
                    cf("%2.3f", f64::from(overlap))
                );
                if is_lat_vent(l) {
                    if f64::from(f.scales[li]) < 0.4 {
                        f.scales[li] = 0.4f64 as f32;
                    } else if f64::from(f.scales[li]) > 1.5 {
                        f.scales[li] = 1.5;
                    }
                }
                let s = f64::from(f.scales[li]);
                if (s < 0.67 || s > 1.5) && !is_lat_vent(l) {
                    // scaling is unreliable, ignore it
                    f.computed[li] = 0;
                    lin.m_by_label[li] = None;
                }
                f.peaks[li] = sse::add(sse::mul(f.peaks[li], f.scales[li]), f.offsets[li]);
                let line = format!(
                    "{} ({l}): linear fit = {} x + {} ({num} voxels, peak = {}), gca={}",
                    cma_label_to_name(l),
                    cf("%2.2f", f64::from(f.scales[li])),
                    cf("%2.1f", f64::from(f.offsets[li])),
                    cf("%2.0f", val),
                    cf("%2.1f", f64::from(f.peaks[li]))
                );
                if let Some(fp) = logfp.as_deref_mut() {
                    let _ = writeln!(fp, "{line}");
                    let _ = fp.flush();
                }
                let _ = writeln!(out, "{line}");
                histo_linear_scale_in_place(&mut h_gca, f.scales[li], f.offsets[li]);
                if let Some(b) = diag_base.as_ref() {
                    histo_plot(&h_gca, dir, &format!("{b}_label{l}_gca_scaled.plt"));
                }
            } else {
                let _ = writeln!(
                    out,
                    "overlap = {}, overlap_threshold = {}",
                    cf("%g", f64::from(overlap)),
                    cf("%g", f64::from(overlap_threshold))
                );
                let _ = writeln!(
                    out,
                    "insufficient overlap {} in histograms - rejecting",
                    cf("%2.4f", f64::from(overlap))
                );
            }
            if l > 100 {
                break;
            }
        }
        if env.get("FS_USE_HISTO_COMBOS").is_some() {
            histo_make_pdf_in_place(&mut h_caudate);
            let mri_peak = histo_find_highest_peak_in_region(&h_caudate, 0, h_caudate.nbins);
            for l in [Left_Caudate, Right_Caudate] {
                histo_combo_fit(
                    g,
                    out,
                    err,
                    gca,
                    &hists,
                    &h_caudate,
                    mri_peak,
                    l,
                    (50.0, 100.0),
                    &mut f,
                    &mut logfp,
                )?;
            }
            histo_make_pdf_in_place(&mut h_mtl);
            let mri_peak = histo_find_highest_peak_in_region(&h_mtl, 0, h_mtl.nbins);
            for l in MTL_LABELS {
                histo_combo_fit(
                    g,
                    out,
                    err,
                    gca,
                    &hists,
                    &h_mtl,
                    mri_peak,
                    l,
                    (50.0, 90.0),
                    &mut f,
                    &mut logfp,
                )?;
            }
        }
        // make sure non-computed labels don't scale
        for l in 0..nl {
            if f.computed[l] != 0 {
                continue;
            }
            f.scales[l] = 1.0;
            f.offsets[l] = 0.0;
            if hists.absent(l as i32) {
                // an all-zero histogram: no peak
                continue;
            }
            let mut h_gca = hists.get(g, err, gca, l as i32)?;
            let gca_peak = histo_find_highest_peak_in_region(&h_gca, 0, h_gca.nbins);
            histo_make_pdf_in_place(&mut h_gca);
            if gca_peak < 0 {
                continue;
            }
            let gp = gca_peak as usize;
            let _ = writeln!(
                out,
                "gca peak {} = {} ({})",
                cma_label_to_name(l as i32),
                cf("%2.5f", f64::from(h_gca.counts[gp])),
                cf("%2.0f", f64::from(h_gca.bins[gp]))
            );
            f.peaks[l] = h_gca.bins[gp];
        }
        if verbose_on(g) {
            read_norm_offsets(g, out, err, dir, &mut f)?;
        }
        let _ = writeln!(out, "not using caudate to estimate GM means");
        for k in 0..LH_LABELS.len() {
            let (lhl, rhl) = (LH_LABELS[k] as usize, RH_LABELS[k] as usize);
            let (from, to) = if f.computed[lhl] != 0 && f.computed[rhl] == 0 {
                (lhl, rhl)
            } else if f.computed[rhl] != 0 && f.computed[lhl] == 0 {
                (rhl, lhl)
            } else {
                continue;
            };
            f.scales[to] = f.scales[from];
            f.offsets[to] = f.offsets[from];
            f.peaks[to] = f.peaks[from];
            f.computed[to] = 1;
            let _ = writeln!(
                out,
                "setting label {} based on {} = {} x + {}: {}",
                cma_label_to_name(to as i32),
                cma_label_to_name(from as i32),
                cf("%2.2f", f64::from(f.scales[to])),
                cf("%2.0f", f64::from(f.offsets[to])),
                cf("%2.0f", f64::from(f.peaks[to]))
            );
        }
        let (mean_gm_scale, mean_gm_offset) = class_mean(&f, &GM_LABELS);
        let (mean_wm_scale, mean_wm_offset) = class_mean(&f, &WM_LABELS);
        let (mean_csf_scale, mean_csf_offset) = class_mean(&f, &CSF_LABELS);
        for (what, s, o) in [
            ("gm", mean_gm_scale, mean_gm_offset),
            ("wm", mean_wm_scale, mean_wm_offset),
            ("csf", mean_csf_scale, mean_csf_offset),
        ] {
            let _ = writeln!(
                out,
                "estimating mean {what} scale to be {} x + {}",
                cf("%2.2f", f64::from(s)),
                cf("%2.1f", f64::from(o))
            );
        }
        let set = |f: &mut Fits, l: i32, s: f32, o: f32| {
            let l = l as usize;
            f.scales[l] = s;
            f.offsets[l] = o;
            f.computed[l] = 1;
            f.peaks[l] = sse::add(sse::mul(f.peaks[l], f.scales[l]), f.offsets[l]);
        };
        // assume that cortical gm goes as wm
        if f.computed[Left_Cerebral_Cortex as usize] == 0
            && f.computed[Left_Cerebral_White_Matter as usize] != 0
        {
            if let Some(m) = lin.m_by_label[Left_Cerebral_White_Matter as usize].clone() {
                lin.m_by_label[Left_Cerebral_Cortex as usize] = Some(m);
            }
            set(&mut f, Left_Cerebral_Cortex, mean_gm_scale, mean_gm_offset);
        }
        if f.computed[Left_Cerebellum_Cortex as usize] == 0 {
            set(
                &mut f,
                Left_Cerebellum_Cortex,
                mean_gm_scale,
                mean_gm_offset,
            );
            let _ = writeln!(
                out,
                "setting left cbm cortex = {} x + {}",
                cf("%2.2f", f64::from(mean_gm_scale)),
                cf("%2.2f", f64::from(mean_gm_offset))
            );
        }
        if f.computed[Right_Cerebellum_Cortex as usize] == 0 {
            set(
                &mut f,
                Right_Cerebellum_Cortex,
                mean_gm_scale,
                mean_gm_offset,
            );
            let _ = writeln!(
                out,
                "setting right cbm cortex = {} x + {}",
                cf("%2.2f", f64::from(mean_gm_scale)),
                cf("%2.2f", f64::from(mean_gm_offset))
            );
        }
        if f.computed[Right_Cerebral_Cortex as usize] == 0
            && f.computed[Right_Cerebral_White_Matter as usize] != 0
        {
            if let Some(m) = lin.m_by_label[Right_Cerebral_White_Matter as usize].clone() {
                lin.m_by_label[Right_Cerebral_Cortex as usize] = Some(m);
            }
            set(&mut f, Right_Cerebral_Cortex, mean_gm_scale, mean_gm_offset);
        }
        // lock some labels scaling to others that have been estimated
        for (src, dst) in [
            (Left_Caudate, Left_Accumbens_area),
            (Right_Caudate, Right_Accumbens_area),
        ] {
            if f.computed[src as usize] != 0 {
                let (s, o) = (f.scales[src as usize], f.offsets[src as usize]);
                set(&mut f, dst, s, o);
            }
        }
        for (src, dst) in [
            (Left_Hippocampus, Left_Inf_Lat_Vent),
            (Right_Hippocampus, Right_Inf_Lat_Vent),
        ] {
            if f.computed[dst as usize] == 0 && f.computed[src as usize] != 0 {
                let (s, o) = (f.scales[src as usize], f.offsets[src as usize]);
                set(&mut f, dst, s, o);
            }
        }
        set(&mut f, CSF, mean_csf_scale, mean_csf_offset);
        set(&mut f, Fifth_Ventricle, mean_csf_scale, mean_csf_offset);
        // set the scale and offset for the rest
        for l in 0..nl {
            if f.computed[l] > 0 {
                continue;
            }
            let class = equiv_class[l];
            if class == 1 {
                (f.scales[l], f.offsets[l], f.computed[l]) = (mean_csf_scale, mean_csf_offset, 1);
            } else if class == 2 {
                (f.scales[l], f.offsets[l], f.computed[l]) = (mean_wm_scale, mean_wm_offset, 1);
            } else if class == 3 {
                (f.scales[l], f.offsets[l], f.computed[l]) = (mean_gm_scale, mean_gm_offset, 1);
            }
            f.peaks[l] = sse::add(sse::mul(f.peaks[l], f.scales[l]), f.offsets[l]);
        }
        // make sure labels are self-consistent
        let (lwm, rwm) = (
            Left_Cerebral_White_Matter as usize,
            Right_Cerebral_White_Matter as usize,
        );
        for l in [Left_Putamen, Left_Pallidum, Right_Putamen, Right_Pallidum] {
            let li = l as usize;
            let frac = if l == Left_Pallidum || l == Right_Pallidum {
                0.97f64
            } else {
                0.9f64
            };
            let p = f64::from(f.peaks[li]);
            if p >= frac * f64::from(f.peaks[lwm]) || p >= frac * f64::from(f.peaks[rwm]) {
                // don't let pallidum or putamen be as bright as wm
                let peak = frac * f64::from(sse::add(f.peaks[lwm], f.peaks[rwm])) / 2.0;
                let scale = peak / p;
                let _ = writeln!(
                    out,
                    "{} too bright - rescaling by {} (from {}) to {} (was {})",
                    cma_label_to_name(l),
                    cf("%2.3f", scale),
                    cf("%2.3f", f64::from(f.scales[li])),
                    cf("%2.1f", peak),
                    cf("%2.1f", p)
                );
                f.scales[li] = (f64::from(f.scales[li]) * scale) as f32;
                f.peaks[li] = peak as f32;
            }
        }
        if let Some(fp) = logfp.as_deref_mut() {
            for l in 0..nl {
                if f.computed[l] != 0 {
                    let _ = writeln!(
                        fp,
                        "label {}: scaling by {}  + {} to {}",
                        cma_label_to_name(l as i32),
                        cf("%2.2f", f64::from(f.scales[l])),
                        cf("%2.1f", f64::from(f.offsets[l])),
                        cf("%2.0f", f64::from(f.peaks[l]))
                    );
                }
            }
            let _ = fp.flush();
        }
        if verbose_on(g) {
            write_norm_offsets(g, out, err, dir, &f)?;
        }
        if let Some(base) = base_name {
            write_label_intensities(g, out, err, env, dir, base, &f, "intensity scales")?;
        }
        gca_check(g, err, gca);
        gca_apply_renormalization(
            g,
            out,
            err,
            gca,
            &f.scales,
            &f.offsets,
            frame as usize,
            ggca_label,
        );
    }
    if let Some(p) = plta {
        // return linear transform array to caller
        let kept: Vec<i32> = (0..nl)
            .filter(|&l| lin.m_by_label[l].is_some() && f.computed[l] == 2)
            .map(|l| l as i32)
            .collect();
        if !kept.is_empty() {
            // should always be true
            let mut lta = lta_alloc(g, out, err, kept.len() as i32, Some(mri))?;
            for (i, &l) in kept.iter().enumerate() {
                lta.xforms[i].m_l = lin.m_by_label[l as usize].take();
                lta.xforms[i].label = l;
            }
            *p = Some(lta);
        }
        let _ = writeln!(out, "{} transforms computed", kept.len());
    }
    Ok(Renormalization {
        scales: f.scales,
        offsets: f.offsets,
        peaks: f.peaks,
        computed: f.computed,
    })
}

/// `GCAseqRenormalizeWithAlignment(gca, mri, transform, logfp, base_name, plta, 0, old...)`
/// (`mri_ca_register -secondpassrenorm`, and `-align-after` after `-align`): the renormalization
/// computed again on the atlas as the previous one left it
/// ([`gca_compute_renormalization_with_alignment`]), its fits merged into the previous ones `old`
/// (a label fitted by both: the offset `new scale x old offset + new offset` and the scale the
/// product, in `float`; fitted only now: the new fit; the peak and the computed flag the new ones);
/// the log gets ` Labels after sequential adjustment:` and `label <name>: scaling by <%2.2f>  +
/// <%2.1f> to <%2.0f>` for each fitted label; `DIAG_VERBOSE`: `norm_offset.plt` of the merged fits;
/// with a base name `saving sequentially combined intensity scales to <base>.label_intensities.txt`
/// and the file of the merged fits (`EXIT_AFTER_INT`: the program ends there, status 0).
#[allow(clippy::too_many_arguments)]
pub fn gca_seq_renormalize_with_alignment(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    env: &Environment,
    dir: Option<&Path>,
    gca: &mut Gca,
    mri: &Mri,
    how: Alignment,
    plta: Option<&mut Option<Lta>>,
    mut logfp: Option<&mut dyn Write>,
    base_name: Option<&str>,
    ggca_label: i32,
    old: &mut Renormalization,
) -> Result<i32, Fatal> {
    let p = gca_compute_renormalization_with_alignment(
        g,
        out,
        err,
        env,
        dir,
        gca,
        mri,
        how,
        plta,
        logfp.as_deref_mut().map(|f| f as &mut dyn Write),
        base_name,
        ggca_label,
    )?;
    // merge plabel with old_label results
    for l in 0..old.computed.len().min(p.computed.len()) {
        if p.computed[l] == 0 {
            // not computed in this call: the old fit kept
            continue;
        }
        if old.computed[l] != 0 {
            old.offsets[l] = sse::add(sse::mul(p.scales[l], old.offsets[l]), p.offsets[l]);
            old.scales[l] = sse::mul(old.scales[l], p.scales[l]);
        } else {
            old.offsets[l] = p.offsets[l];
            old.scales[l] = p.scales[l];
        }
        old.peaks[l] = p.peaks[l];
        old.computed[l] = p.computed[l];
    }
    let merged = Fits {
        scales: old.scales.clone(),
        offsets: old.offsets.clone(),
        peaks: old.peaks.clone(),
        computed: old.computed.clone(),
    };
    if let Some(fp) = logfp {
        let _ = writeln!(fp, " Labels after sequential adjustment:");
        for l in 0..merged.computed.len() {
            if merged.computed[l] != 0 {
                let _ = writeln!(
                    fp,
                    "label {}: scaling by {}  + {} to {}",
                    cma_label_to_name(l as i32),
                    cf("%2.2f", f64::from(merged.scales[l])),
                    cf("%2.1f", f64::from(merged.offsets[l])),
                    cf("%2.0f", f64::from(merged.peaks[l]))
                );
            }
        }
        let _ = fp.flush();
    }
    if verbose_on(g) {
        write_norm_offsets(g, out, err, dir, &merged)?;
    }
    if let Some(base) = base_name {
        write_label_intensities(
            g,
            out,
            err,
            env,
            dir,
            base,
            &merged,
            "sequentially combined intensity scales",
        )?;
    }
    Ok(NO_ERROR)
}

/// The linear branch's histogram of one structure: its moved volume `aligned` thresholded at 1 to 0
/// and 128 (`MRIbinarize`; `DIAG_WRITE`: written as `eroded`), then each voxel (x outermost) under
/// it whose image value in `frame` is not 0 (`FZERO`) and that is not a possible border counted in
/// `h_mri`'s bin `nint((val - fmin) / bin_size)` (clamped to its bins). The voxels counted.
#[allow(clippy::too_many_arguments)]
fn linear_histogram(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    mri: &Mri,
    frame: i32,
    mut aligned: Mri,
    borders: &[bool],
    h_mri: &mut Histogram,
    fmin: f32,
    eroded: Option<(&Environment, Option<&Path>, &str)>,
) -> Result<i32, Fatal> {
    mri_binarize(g, out, err, Pair::Same(&mut aligned), 1.0, 0.0, 128.0)?;
    if let Some((env, dir, name)) = eroded {
        larmorx_freesurfer_io::mriio::mri_write(
            g,
            out,
            err,
            env,
            dir,
            &mut aligned,
            name,
            None,
            -1,
        )?;
    }
    let (w, h) = (mri.vg.width, mri.vg.height);
    let ra = VoxelReader::new(&aligned);
    let rm = VoxelReader::new(mri);
    let nbins = h_mri.nbins;
    let mut num = 0i32;
    for x in 0..aligned.vg.width {
        for y in 0..aligned.vg.height {
            for z in 0..aligned.vg.depth {
                let val = whole_sample(g, err, &aligned, ra.as_ref(), x, y, z, frame);
                if val.abs() < 1e-15 {
                    // not in this structure
                    continue;
                }
                let val = whole_sample(g, err, mri, rm.as_ref(), x, y, z, frame);
                if fzero(val) {
                    // skull stripped
                    continue;
                }
                if borders[x as usize + w as usize * (y as usize + h as usize * z as usize)] {
                    // avoid border voxels - matches erosion
                    continue;
                }
                let mut bin = nint(
                    g,
                    sse::div64(sse::sub64(val, f64::from(fmin)), f64::from(h_mri.bin_size)),
                );
                if bin >= nbins {
                    bin = nbins - 1;
                } else if bin < 0 {
                    bin = 0;
                }
                let b = bin as usize;
                h_mri.counts[b] = sse::add(h_mri.counts[b], 1.0);
                num += 1;
            }
        }
    }
    Ok(num)
}

/// A histogram's bins as `bin_size` 1, `min` 0, `max` 255 set them for the caudate and the medial
/// temporal lobe (`bins[i] = i + 1`).
fn unit_bins(h: &mut Histogram, nbins: i32) {
    h.bin_size = 1.0;
    h.min = 0.0;
    h.max = 255.0;
    for i in 0..nbins as usize {
        h.bins[i] = sse::mul((i + 1) as f32, h.bin_size);
    }
}

/// The mean scale and offset of the labels of `labels` with a fit (`float` sums divided by their
/// count), 1 and 0 without one.
fn class_mean(f: &Fits, labels: &[i32]) -> (f32, f32) {
    let (mut s, mut o, mut num) = (0.0f32, 0.0f32, 0i32);
    for &l in labels {
        let l = l as usize;
        if f.computed[l] != 0 {
            s = sse::add(s, f.scales[l]);
            o = sse::add(o, f.offsets[l]);
            num += 1;
        }
    }
    if num == 0 {
        (1.0, 0.0)
    } else {
        (sse::div(s, num as f32), sse::div(o, num as f32))
    }
}

/// `MRIvalRangeFrame(mri, &fmin, &fmax, frame)`; FS-1412: for a type it does not read FreeSurfer
/// leaves the range unset (memory contents): by default the frame's range through
/// `MRIgetVoxVal`; `reproduce`: 0 and 0.
fn value_range(
    g: &mut Globals,
    err: &mut dyn Write,
    mri: &Mri,
    frame: i32,
) -> Result<(f32, f32), Fatal> {
    let (_, r) = mri_val_range_frame(g, err, mri, frame)?;
    if let Some(r) = r {
        return Ok(r);
    }
    g.notices.add(
        &FS_1412,
        format!("GCAcomputeRenormalizationWithAlignment: MRIvalRangeFrame does not read the image's type {}: FreeSurfer's range is memory contents", mri.mtype),
    );
    if g.notices.reproduce() {
        return Ok((0.0, 0.0));
    }
    let (mut lo, mut hi) = (f32::MAX, -f32::MAX);
    for z in 0..mri.vg.depth {
        for y in 0..mri.vg.height {
            for x in 0..mri.vg.width {
                let v = mri_get_vox_val(g, err, mri, x, y, z, frame, 0)?;
                if v < lo {
                    lo = v;
                }
                if v > hi {
                    hi = v;
                }
            }
        }
    }
    Ok((lo, hi))
}

/// The `FS_USE_HISTO_COMBOS` fit of one label against the caudate's or the medial temporal lobe's
/// combined histogram `h` (its peak `mri_peak`), accepted within `range`.
#[allow(clippy::too_many_arguments)]
fn histo_combo_fit(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    gca: &Gca,
    hists: &LabelHistograms,
    h: &Histogram,
    mri_peak: i32,
    l: i32,
    range: (f32, f32),
    f: &mut Fits,
    logfp: &mut Option<&mut dyn Write>,
) -> Result<(), Fatal> {
    let li = l as usize;
    let mut h_gca = hists.get(g, err, gca, l)?;
    let gca_peak = histo_find_highest_peak_in_region(&h_gca, 0, h_gca.nbins);
    histo_make_pdf_in_place(&mut h_gca);
    let gbin = bin_value(g, &h_gca, gca_peak, "atlas's");
    f.peaks[li] = gbin;
    let (_, a, b) = histo_find_linear_fit(g, &h_gca, h, 0.025, 4.0, 0.0, 0.0);
    f.scales[li] = a;
    f.offsets[li] = b;
    let val = f64::from(sse::add(sse::mul(gbin, a), b));
    let (lower_thresh, upper_thresh) = range;
    let mbin = bin_value(g, h, mri_peak, "image's combined");
    if (val < f64::from(lower_thresh) || val > f64::from(upper_thresh))
        || (mbin < lower_thresh || mbin > upper_thresh)
    {
        let _ = writeln!(
            out,
            "{}: unreasonable value ({}/{}), not in range [{}, {}] - rejecting",
            cma_label_to_name(l),
            cf("%2.1f", val),
            cf("%2.1f", f64::from(mbin)),
            cf("%2.0f", f64::from(lower_thresh)),
            cf("%2.0f", f64::from(upper_thresh))
        );
        f.scales[li] = 1.0;
        f.offsets[li] = 1.0;
        return Ok(());
    }
    f.peaks[li] = sse::add(sse::mul(f.peaks[li], f.scales[li]), f.offsets[li]);
    let line = format!(
        "{} ({l}): linear fit = {} x + {} (peak = {}), gca={}",
        cma_label_to_name(l),
        cf("%2.2f", f64::from(f.scales[li])),
        cf("%2.1f", f64::from(f.offsets[li])),
        cf("%2.0f", val),
        cf("%2.1f", f64::from(f.peaks[li]))
    );
    if let Some(fp) = logfp.as_deref_mut() {
        let _ = writeln!(fp, "{line}");
        let _ = fp.flush();
    }
    let _ = writeln!(out, "{line}");
    f.computed[li] = 1;
    Ok(())
}

/// `DIAG_VERBOSE`: the fits read from `norm_offset.plt` in `dir` when it opens (`%d %f %f` per
/// label: scale, offset, a fit; the next label after the one read). FreeSurfer's loop reads until
/// `fscanf` fails and then ends the program (`<gca.cpp>:15916 Did not fscanf 3 items`, status 1)
/// unless a label reaches the last one: FS-1415, by default the reading stops at the end of the
/// file (a line that cannot be read before it still ends the program); FS-1414: a label outside
/// the table writes outside FreeSurfer's arrays: a clear error, status 1, in both modes.
fn read_norm_offsets(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    dir: Option<&Path>,
    f: &mut Fits,
) -> Result<(), Fatal> {
    let Ok(text) = std::fs::read(resolve(dir, "norm_offset.plt")) else {
        return Ok(());
    };
    let mut cur = std::io::Cursor::new(&text[..]);
    let mut rd = Reader(&mut cur);
    let nl = MAX_CMA_LABELS;
    let mut l = 0i32;
    while l < nl {
        let (lab, scale, offset, n) = {
            let mut sc = Scanf::new(&mut rd);
            let mut errno = g.errno;
            let lab = sc.d(&mut errno, true);
            sc.text(&mut errno, b" ");
            let scale = if lab.is_some() {
                sc.f(&mut errno, true)
            } else {
                None
            };
            sc.text(&mut errno, b" ");
            let offset = if scale.is_some() {
                sc.f(&mut errno, true)
            } else {
                None
            };
            let n = sc.finish(&mut errno);
            g.errno = errno;
            (lab, scale, offset, n)
        };
        let (Some(lab), Some(scale), Some(offset)) = (lab, scale, offset) else {
            if n < 0 {
                // the end of the file
                g.notices.add(
                    &FS_1415,
                    "GCAcomputeRenormalizationWithAlignment (DIAG_VERBOSE): norm_offset.plt ends before the last label; FreeSurfer then ends the program (status 1)",
                );
                if !g.notices.reproduce() {
                    return Ok(());
                }
            }
            return did_not_fscanf(out, err);
        };
        if lab < 0 || lab >= nl {
            g.notices.add(
                &FS_1414,
                format!("GCAcomputeRenormalizationWithAlignment (DIAG_VERBOSE): norm_offset.plt names label {lab}, outside FreeSurfer's tables (it writes outside them)"),
            );
            let _ = out.flush();
            let _ = writeln!(
                err,
                "{}: norm_offset.plt names label {lab}, outside the label table",
                g.progname
            );
            return Err(Fatal::Exit(1));
        }
        let li = lab as usize;
        f.scales[li] = scale;
        f.offsets[li] = offset;
        f.computed[li] = 1;
        l = lab + 1;
    }
    Ok(())
}

/// `<gca.cpp>:15916 Did not fscanf 3 items` and `exit(1)`.
fn did_not_fscanf(out: &mut dyn Write, err: &mut dyn Write) -> Result<(), Fatal> {
    let _ = out.flush();
    let _ = writeln!(
        err,
        "{BUILD_ROOT}/utils/gca.cpp:15916 Did not fscanf 3 items"
    );
    Err(Fatal::Exit(1))
}

/// `DIAG_VERBOSE`: `norm_offset.plt` in `dir` written (`%d %f %f` for each label with a fit).
/// FS-1416: a file that cannot be opened: FreeSurfer writes through a null stream and crashes
/// (`reproduce`, status 139); by default a clear error, status 1.
fn write_norm_offsets(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    dir: Option<&Path>,
    f: &Fits,
) -> Result<(), Fatal> {
    let file = match std::fs::File::create(resolve(dir, "norm_offset.plt")) {
        Ok(file) => file,
        Err(_) => {
            g.notices.add(
                &FS_1416,
                "GCAcomputeRenormalizationWithAlignment (DIAG_VERBOSE): norm_offset.plt cannot be opened for writing: FreeSurfer writes through a null stream and crashes",
            );
            let _ = out.flush();
            if g.notices.reproduce() {
                return Err(Fatal::Exit(139));
            }
            let _ = writeln!(
                err,
                "{}: could not open norm_offset.plt for writing",
                g.progname
            );
            return Err(Fatal::Exit(1));
        }
    };
    let mut fp = std::io::BufWriter::new(file);
    for l in 0..f.computed.len() {
        if f.computed[l] != 0 {
            let _ = writeln!(
                fp,
                "{l} {} {}",
                cf("%f", f64::from(f.scales[l])),
                cf("%f", f64::from(f.offsets[l]))
            );
        }
    }
    let _ = fp.flush();
    Ok(())
}

/// `<base>.label_intensities.txt` in `dir` (`saving <what> to <name>` on standard output):
/// `<label> <name> <scale %2.2f> <offset %2.1f> <peak %2.0f>` for each label with a fit;
/// `ERROR_NOFILE` when it cannot be opened; `EXIT_AFTER_INT` set: the program ends, status 0.
#[allow(clippy::too_many_arguments)]
fn write_label_intensities(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    env: &Environment,
    dir: Option<&Path>,
    base: &str,
    f: &Fits,
    what: &str,
) -> Result<(), Fatal> {
    let fname = format!("{base}.label_intensities.txt");
    let _ = writeln!(out, "saving {what} to {fname}");
    let file = match std::fs::File::create(resolve(dir, &fname)) {
        Ok(file) => file,
        Err(e) => {
            g.errno = log::errno_of(&e).unwrap_or(2);
            let p = g.progname.clone();
            let _ = out.flush();
            log::error_exit(
                g,
                err,
                ERROR_NOFILE,
                &format!("{p}: could not open intensity tracking file {fname}"),
            )?;
            return Err(Fatal::Exit(ERROR_NOFILE));
        }
    };
    let mut fp = std::io::BufWriter::new(file);
    for l in 0..f.computed.len() {
        if f.computed[l] != 0 {
            let _ = writeln!(
                fp,
                "{l} {} {} {} {}",
                cma_label_to_name(l as i32),
                cf("%2.2f", f64::from(f.scales[l])),
                cf("%2.1f", f64::from(f.offsets[l])),
                cf("%2.0f", f64::from(f.peaks[l]))
            );
        }
    }
    let _ = fp.flush();
    drop(fp);
    if env.get("EXIT_AFTER_INT").is_some() {
        let _ = out.flush();
        return Err(Fatal::Exit(0));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::flash::gca_alloc;
    use crate::gca::Gc1d;
    use larmorx_core::defects::UpstreamDefects;

    /// FS-279 on a two-channel atlas (every class of label 2 with means 100 and 50, every prior
    /// point label 2): the second input's atlas histogram peaks at 50 by default (its own
    /// channel's means) and at 100 under `reproduce` (FreeSurfer's first-channel means); the first
    /// input's at 100 in both modes.
    #[test]
    fn fs279_each_input_against_its_own_channel() {
        for (mode, second) in [
            (UpstreamDefects::Fix, 50),
            (UpstreamDefects::Reproduce, 100),
        ] {
            let mut g = Globals::new(mode);
            let (mut out, mut err) = (Vec::new(), Vec::new());
            let mut gca =
                gca_alloc(&mut g, &mut out, &mut err, 2, 2.0, 4.0, [8, 8, 8]).expect("the atlas");
            for n in &mut gca.nodes {
                n.labels = vec![2u16].into();
                n.gcs = vec![Gc1d {
                    means: vec![100.0, 50.0].into(),
                    covars: vec![4.0, 0.0, 4.0].into(),
                    ..Gc1d::default()
                }]
                .into();
                n.nlabels = 1;
                n.max_labels = 1;
            }
            for p in &mut gca.priors {
                p.labels = vec![2u16].into();
                p.priors = vec![1.0f32].into();
                p.nlabels = 1;
                p.max_labels = 1;
            }
            for (frame, want) in [(0, 100usize), (1, second)] {
                let hframe = atlas_frame(&g, &gca, frame);
                let hists = LabelHistograms::new(&mut g, &gca, hframe);
                let h = hists.get(&mut g, &mut err, &gca, 2).expect("a histogram");
                let full: Vec<usize> = (0..256).filter(|&b| h.counts[b] != 0.0).collect();
                assert_eq!(full, vec![want], "{mode:?} input {frame}");
            }
        }
    }
}
