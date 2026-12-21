// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The label term of `mri_ca_register`'s gradient (track A's relay 65; wave 3.3): from
//! gcamorph.cpp `gcamLabelTerm` (9038) with `gcamLabelTermMainLoop` (8762),
//! `remove_label_outliers` (8354), `gcamLabelTermCopyDeltas` (8560),
//! `gcamLabelTermPostAntConsistency` (8612), `gcamLabelTermFinalUpdate` (8711), `is_temporal_wm`
//! (9726), `GCAMresetLabelNodeStatus` (11470) and `GCAMremoveStatus` (11494).
//!
//! The term pulls white matter that lies under the hippocampus towards where the image says the
//! white matter is: for each such node, the distance (along the grid's `y`, in steps of 0.1 voxel)
//! to the nearest point classified as its own label, then a cleaning of outlying distances (their
//! neighbourhood's spread, then a "soap bubble" fill of the removed ones) and of nodes whose
//! medial and lateral (or anterior and posterior) neighbours disagree in sign, then the distances
//! (limited to 1) times `l_label` as the nodes' `dy`. Serial, as FreeSurfer runs it: each node's
//! step reads what the steps before it wrote.

use std::io::Write;

use larmorx_core::math::Libm;
use larmorx_freesurfer_core::cstd::fmt_f;
use larmorx_freesurfer_core::diag::{DIAG_SHOW, DIAG_VERBOSE, DIAG_WRITE, verbose_on};
use larmorx_freesurfer_core::globals::{Globals, gcam_call};
use larmorx_freesurfer_core::log::{self, ERROR_BADPARM, Fatal};
use larmorx_freesurfer_core::ret::Ret;
use larmorx_freesurfer_core::sse;
use larmorx_freesurfer_core::utils::nint;
use larmorx_freesurfer_io::mriio::mri_write;
use larmorx_freesurfer_mri::mri::{
    MAX_INDEX, MGZ_INTENT_UNKNOWN, MRI_FLOAT, Mri, SAMPLE_NEAREST, mri_alloc,
};
use larmorx_freesurfer_mri::voxel::mri_get_vox_val;
use larmorx_freesurfer_volume::cma::{
    Brain_Stem, Left_Cerebral_White_Matter, Left_Hippocampus, Left_VentralDC,
    Right_Cerebral_White_Matter, Right_VentralDC, is_csf, is_hippo, is_thalamus, is_wm,
};
use larmorx_freesurfer_volume::resize::mri_set_resolution;
use larmorx_freesurfer_volume::voxlist::{SortInto, VoxelList, vlst_sort};

use larmorx_core::defects::FS_1403;

use crate::gca::{Gca, GcaNode, gca_prior_to_node};
use crate::gcam::{GCAM_POSITION_INVALID, Gcam};
use crate::gcam_energy::{GCAM_IGNORE_LIKELIHOOD, GCAM_LABEL_NODE, GCAM_USE_LIKELIHOOD};
use crate::gcam_init::{gc_of, gca_find_prior_gc_ref};
use crate::gcam_parms::TwmVolume;
use crate::gcam_slabs::{parts, parts_mut};
use crate::morph::gcam_morph_to_atlas;
use crate::regional::{
    gca_build_regional_gcan, gca_compute_conditional_log_density, gca_max_likelihood_label,
};
use crate::samples::load_vals;

/// `GCAM_MANUAL_LABEL` (`include/gcamorph.h`).
pub const GCAM_MANUAL_LABEL: i32 = 0x0080;
/// `CONTROL_NONE`, `CONTROL_MARKED`, `CONTROL_TMP`, `CONTROL_NBR` (`include/mrinorm.h`).
const CONTROL_NONE: u8 = 0;
const CONTROL_MARKED: u8 = 1;
const CONTROL_TMP: u8 = 2;
const CONTROL_NBR: u8 = 3;
/// `MAX_MLE_DIST` (gcamorph.cpp 8553).
const MAX_MLE_DIST: f64 = 1.0;
/// `SAMPLE_DIST` (gcamorph.cpp's main loop).
const SAMPLE_DIST: f64 = 0.1;
/// `MAX_TEMPORAL_WM` (gcamorph.cpp 9724).
const MAX_TEMPORAL_WM: i32 = 3;

/// `FZERO(x)`: `|x| < FLT_EPSILON`.
fn fzero(x: f64) -> bool {
    x.abs() < f64::from(f32::EPSILON)
}

/// `DZERO(x)`: `|x| < 1e-15`.
fn dzero(x: f64) -> bool {
    x.abs() < 1e-15
}

/// `GCAMremoveStatus(gcam, status)`: the bits of `status` cleared at every node. `NO_ERROR`.
pub fn gcam_remove_status(gcam: &mut Gcam, status: i32) -> i32 {
    let keep = !status;
    for n in &mut gcam.nodes {
        n.status &= keep;
    }
    0
}

/// `GCAMresetLabelNodeStatus(gcam)`: `GCAM_LABEL_NODE`, then `GCAM_IGNORE_LIKELIHOOD`, removed.
pub fn gcam_reset_label_node_status(gcam: &mut Gcam) -> i32 {
    gcam_remove_status(gcam, GCAM_LABEL_NODE);
    gcam_remove_status(gcam, GCAM_IGNORE_LIKELIHOOD);
    0
}

/// [`gcam_reset_label_node_status`] in one pass over the nodes, on `threads` threads (relay 70;
/// speed only: both bits cleared at every node).
fn reset_label_node_status_threads(gcam: &mut Gcam, threads: usize) {
    let keep = !(GCAM_LABEL_NODE | GCAM_IGNORE_LIKELIHOOD);
    parts_mut(threads, &mut gcam.nodes, 1, |_, part| {
        for n in part {
            n.status &= keep;
        }
    });
}

/// A `float` volume on the morph's grid, its voxels as FreeSurfer stores them (`x` fastest).
struct Grid {
    w: usize,
    h: usize,
}

impl Grid {
    #[inline]
    fn at(&self, x: i32, y: i32, z: i32) -> usize {
        (z as usize * self.h + y as usize) * self.w + x as usize
    }
}

/// `m->xi[i]` (or `yi`, `zi`) of a volume with index tables, inside their margin.
#[inline]
fn tab(t: &[i32], i: i32) -> i32 {
    t[(i + MAX_INDEX) as usize]
}

fn fget(m: &Mri, i: usize) -> f32 {
    let c = m.chunk.as_ref().expect("a volume with voxels");
    f32::from_le_bytes([c[4 * i], c[4 * i + 1], c[4 * i + 2], c[4 * i + 3]])
}

fn fset(m: &mut Mri, i: usize, v: f32) {
    let c = m.chunk.as_mut().expect("a volume with voxels");
    c[4 * i..4 * i + 4].copy_from_slice(&v.to_le_bytes());
}

/// `is_temporal_wm(gcam, mri, gcan, xf, yf, zf, ninputs)`: counts the points 1 to 5 voxels above
/// (`yf - k`, stopping below 0) and then 1 to 5 below (stopping outside the volume or at the first
/// point that is neither) whose most likely label in `gcan` is white matter or thalamus; true when
/// the count is at most `MAX_TEMPORAL_WM` (3).
#[allow(clippy::too_many_arguments)]
fn is_temporal_wm(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    libm: &Libm,
    mri: &Mri,
    gcan: &GcaNode,
    ninputs: i32,
    xf: f32,
    yf: f32,
    zf: f32,
) -> Result<bool, Fatal> {
    let mut vals = vec![0.0f32; ninputs.max(1) as usize];
    let mut nwhite = 0;
    for yk in 1..2 * MAX_TEMPORAL_WM {
        let yi = sse::sub(yf, yk as f32);
        if yi < 0.0 {
            break;
        }
        load_vals(g, err, mri, xf, yi, zf, &mut vals, ninputs);
        let label = gca_max_likelihood_label(g, out, err, libm, gcan, &vals, ninputs)?;
        if is_wm(label) || is_thalamus(label) {
            nwhite += 1;
        }
    }
    let mut yk = -1;
    while yk > -2 * MAX_TEMPORAL_WM {
        let yi = sse::sub(yf, yk as f32);
        if yi < 0.0 || yi >= mri.vg.height as f32 {
            break;
        }
        load_vals(g, err, mri, xf, yi, zf, &mut vals, ninputs);
        let label = gca_max_likelihood_label(g, out, err, libm, gcan, &vals, ninputs)?;
        if is_wm(label) || is_thalamus(label) {
            nwhite += 1;
        } else {
            break;
        }
        yk -= 1;
    }
    Ok(nwhite <= MAX_TEMPORAL_WM)
}

/// `yk += SAMPLE_DIST` of a `float` `yk`: widened, the sum narrowed.
#[inline]
fn step(yk: f32) -> f32 {
    sse::add64(f64::from(yk), SAMPLE_DIST) as f32
}

/// `mri_twm && MRIgetVoxVal(mri_twm, nint(x), nint(yi), nint(z), 0) > 0` (relay 74): whether the
/// sample at the node's column and `yi` is a `-twm` control point. The node's `x` and `z` are not
/// checked against the volume (FreeSurfer's read; fs.mri's voxel read gives its value outside).
fn twm_at(
    g: &mut Globals,
    err: &mut dyn Write,
    twm: Option<&TwmVolume>,
    x: f64,
    yi: f32,
    z: f64,
) -> Result<bool, Fatal> {
    let Some(t) = twm else {
        return Ok(false);
    };
    let (c, r, s) = (nint(g, x), nint(g, f64::from(yi)), nint(g, z));
    Ok(mri_get_vox_val(g, err, &t.mri, c, r, s, 0, 0)? > 0.0)
}

/// `gcamLabelTermMainLoop(gcam, mri, mri_dist, l_label, label_dist, mri_twm)`: for each white matter
/// node (not position-invalid, not on the grid's first or last `y` row, its position not on the
/// image's first or last row) whose node above (`y - 1`) is hippocampus, and whose hemisphere's
/// white matter has a class at its prior point: the atlas's classes pooled over the 3 x 3 x 3
/// atlas nodes around it (ventral DC and brain stem classes brighter than 90 counted as white
/// matter), then the distance `min_dist` along `y` (from `-label_dist` to `label_dist` in steps of
/// 0.1) to the nearest point whose most likely label is the node's and that is temporal white
/// matter (`is_temporal_wm`); a run of more than 20 cerebrospinal fluid points above, or
/// ventricle above without white matter above, makes it untrusted (`label_dist + 1`); an
/// untrusted distance is replaced by the most likely white matter point within `label_dist / 3`,
/// a trusted one by the most likely within 1 of it (`GCAcomputeConditionalLogDensity` of the white
/// matter class). The distance goes into `mri_dist` and the node's `label_dist`; limited to 1, it
/// marks the node, the white matter node below and the hippocampus node above as label nodes
/// (ignoring the likelihood) and adds `l_label` times it to the two neighbours' `dy`. With `-twm`
/// (relay 74): a control point on the first scan ends it there (that distance, found); one in the
/// refining scan counts as the most likely point (log density 0); a distance found at a control
/// point is not limited to 1 and its label nodes are also marked manual (`GCAM_MANUAL_LABEL`).
#[allow(clippy::too_many_arguments)]
fn main_loop(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    libm: &Libm,
    gcam: &mut Gcam,
    gca: &Gca,
    mri: &Mri,
    dist: &mut Mri,
    l_label: f64,
    label_dist: f64,
    mri_twm: Option<&TwmVolume>,
) -> Result<(), Fatal> {
    if let Some(t) = mri_twm {
        // the control points' volume morphed to the atlas, written at every call (the loop below
        // reads the volume itself, at the nodes' positions)
        match gcam_morph_to_atlas(g, out, err, &t.env, &t.mri, gcam, None, -1, SAMPLE_NEAREST)? {
            Ret::New(mut m) => {
                mri_write(
                    g,
                    out,
                    err,
                    &t.env,
                    t.dir.as_deref(),
                    &mut m,
                    "twm.morphed.mgz",
                    None,
                    MGZ_INTENT_UNKNOWN,
                )?;
            }
            Ret::Given | Ret::Null => {}
        }
    }
    let (w, h, d) = (gcam.width, gcam.height, gcam.depth);
    let grid = Grid {
        w: w as usize,
        h: h as usize,
    };
    let ni = gcam.ninputs;
    let mut vals = vec![0.0f32; ni.max(1) as usize];
    let mheight = mri.vg.height;
    let (c3, c2) = (3.0 / SAMPLE_DIST, 2.0 / SAMPLE_DIST);
    // every node's GCAM_MANUAL_LABEL cleared and the nodes the loop works on (their tests read
    // labels and positions, which the loop does not change) found on the run's threads, one
    // column of x per unit; then the work on them in node order (relay 70; speed only)
    let du = d.max(0) as usize;
    let col = h.max(0) as usize * du;
    let cands: Vec<Vec<usize>> = if col == 0 {
        Vec::new()
    } else {
        parts_mut(g.threads, &mut gcam.nodes, col, |first, part| {
            let mut c = Vec::new();
            for k in 0..part.len() {
                part[k].status &= !GCAM_MANUAL_LABEL;
                let y = (((first + k) % col) / du) as i32;
                let n = &part[k];
                if n.invalid == GCAM_POSITION_INVALID || y == h - 1 || y == 0 {
                    continue;
                }
                if n.y == 0.0 || n.y == f64::from(mheight - 1) {
                    continue;
                }
                let label = n.label;
                if !is_hippo(label) && !is_wm(label) {
                    continue;
                }
                if !is_wm(label) {
                    continue;
                }
                // the nodes at y + 1 and y - 1, in the same column
                let (inf_label, sup_label) = (part[k + du].label, part[k - du].label);
                if !((is_hippo(label) && is_wm(inf_label)) || (is_wm(label) && is_hippo(sup_label)))
                {
                    continue;
                }
                c.push(first + k);
            }
            c
        })
    };
    for i in cands.into_iter().flatten() {
        let x = (i / col) as i32;
        let (y, z) = (((i % col) / du) as i32, ((i % col) % du) as i32);
        let n = &gcam.nodes[i];
        let label = n.label;
        let (inf_i, sup_i) = (gcam.idx(x, y + 1, z), gcam.idx(x, y - 1, z));
        let (nx, ny, nz) = (n.x, n.y, n.z);
        let (fx, fz) = (nx as f32, nz as f32);
        if is_hippo(label) {
            load_vals(
                g,
                err,
                mri,
                fx,
                sse::add64(ny, 1.0) as f32,
                fz,
                &mut vals,
                ni,
            );
        } else {
            load_vals(g, err, mri, fx, ny as f32, fz, &mut vals, ni);
        }
        let [xn, yn, zn] = gca_prior_to_node(g, gca, [x, y, z]);
        let wm_label = if (is_hippo(label) && label == Left_Hippocampus)
            || (is_wm(label) && label == Left_Cerebral_White_Matter)
        {
            Left_Cerebral_White_Matter
        } else {
            Right_Cerebral_White_Matter
        };
        let Some(wm_gc) = gca_find_prior_gc_ref(g, gca, x, y, z, wm_label) else {
            continue;
        };
        let wm_gc = gc_of(gca, wm_gc);
        let mut gcan = gca_build_regional_gcan(g, gca, xn, yn, zn, 3);
        let nl = (gcan.nlabels.max(0) as usize).min(gcan.labels.len());
        for k in 0..nl {
            let l = i32::from(gcan.labels[k]);
            if (l == Left_VentralDC || l == Right_VentralDC || l == Brain_Stem)
                && gcan.gcs[k].means[0] > 90.0
            {
                gcan.labels[k] = wm_label as u16;
            }
        }
        let mut ctrl_point_found = false;
        let mut min_dist = sse::add64(label_dist, 1.0) as f32;
        let (mut sup_ven, mut sup_wm) = (0i32, false);
        let mut yk = (-label_dist) as f32;
        while f64::from(yk) <= label_dist {
            let yi = sse::add64(ny, f64::from(yk)) as f32;
            if yi >= (mheight - 1) as f32 || yi <= 0.0 {
                break;
            }
            if twm_at(g, err, mri_twm, nx, yi, nz)? {
                // a control point of -twm: white matter found here
                min_dist = yk;
                ctrl_point_found = true;
                break;
            }
            load_vals(g, err, mri, fx, yi, fz, &mut vals, ni);
            let best = gca_max_likelihood_label(g, out, err, libm, &gcan, &vals, ni)?;
            if yk < 0.0 {
                if is_csf(best) {
                    sup_ven += 1;
                } else if f64::from(sup_ven) < c3 {
                    sup_ven = 0;
                }
            }
            if is_csf(best) && f64::from(sup_ven) > c2 && yk < 0.0 {
                min_dist = sse::add64(label_dist, 1.0) as f32;
            }
            if best != label {
                yk = step(yk);
                continue;
            }
            if yk < 0.0 && is_wm(best) {
                sup_wm = true;
            }
            if yk.abs() < min_dist.abs()
                && is_temporal_wm(g, out, err, libm, mri, &gcan, ni, fx, yi, fz)?
            {
                min_dist = yk;
            }
            yk = step(yk);
        }
        if sup_ven != 0 && !sup_wm {
            min_dist = sse::add64(label_dist, 1.0) as f32;
        }
        if f64::from(min_dist) > label_dist {
            // the white matter may be partial volumed: its most likely point nearby
            min_dist = 0.0;
            let mut max_log_p = -1e20f64;
            let lim = label_dist / 3.0;
            let mut yk = (-lim) as f32;
            while f64::from(yk) <= lim {
                let yi = sse::add64(ny, f64::from(yk)) as f32;
                if yi >= (mheight - 1) as f32 || yi <= 0.0 {
                    break;
                }
                load_vals(g, err, mri, fx, yi, fz, &mut vals, ni);
                let log_p =
                    gca_compute_conditional_log_density(g, out, err, libm, wm_gc, &vals, ni)?;
                if log_p > max_log_p {
                    max_log_p = log_p;
                    min_dist = yk;
                }
                yk = step(yk);
            }
        } else if !ctrl_point_found {
            let mut max_log_p = -1e20f64;
            let ykmin = f64::from(sse::sub(min_dist, 1.0));
            let ykmax = f64::from(sse::add(min_dist, 1.0));
            let mut yk = ykmin as f32;
            while f64::from(yk) <= ykmax {
                let yi = sse::add64(ny, f64::from(yk)) as f32;
                if yi >= (mheight - 1) as f32 || yi <= 0.0 {
                    break;
                }
                load_vals(g, err, mri, fx, yi, fz, &mut vals, ni);
                let mut log_p =
                    gca_compute_conditional_log_density(g, out, err, libm, wm_gc, &vals, ni)?;
                if twm_at(g, err, mri_twm, nx, yi, nz)? {
                    // a manually specified temporal lobe white matter point
                    ctrl_point_found = true;
                    log_p = 0.0;
                }
                if log_p > max_log_p {
                    max_log_p = log_p;
                    min_dist = yk;
                }
                yk = step(yk);
            }
        }
        gcam.nodes[i].label_dist = min_dist;
        fset(dist, grid.at(x, y, z), min_dist);
        if f64::from(min_dist.abs()) > MAX_MLE_DIST && !ctrl_point_found {
            let m = sse::mul(MAX_MLE_DIST as f32, min_dist);
            min_dist = sse::div64(f64::from(m), f64::from(min_dist.abs())) as f32;
        }
        let dy = f64::from(min_dist);
        let manual = if ctrl_point_found {
            GCAM_MANUAL_LABEL
        } else {
            0
        };
        if !fzero(dy) {
            gcam.nodes[i].status = GCAM_IGNORE_LIKELIHOOD | GCAM_LABEL_NODE | manual;
            let ld = gcam.nodes[i].label_dist;
            for (j, yy, want_wm) in [(inf_i, y + 1, true), (sup_i, y - 1, false)] {
                let nb = &mut gcam.nodes[j];
                let kind = if want_wm {
                    is_wm(nb.label)
                } else {
                    is_hippo(nb.label)
                };
                if kind && nb.status & GCAM_LABEL_NODE == 0 {
                    // FreeSurfer clears each node's GCAM_MANUAL_LABEL when its loop reaches it:
                    // the node below (y + 1) is reached later, so its manual mark is gone at the
                    // end; the node above was reached already and keeps it
                    let m = if want_wm { 0 } else { manual };
                    nb.status = GCAM_IGNORE_LIKELIHOOD | GCAM_LABEL_NODE | m;
                    nb.dy = sse::add64(f64::from(nb.dy), sse::mul64(l_label, dy)) as f32;
                    nb.label_dist = ld;
                    fset(dist, grid.at(x, yy, z), ld);
                    if x == g.gx && yy == g.gy && z == g.gz {
                        let _ = writeln!(
                            out,
                            "l_label: node({x},{yy},{z}): dy = {}",
                            fmt_f(f64::from(nb.dy), 2, 2)
                        );
                    }
                }
            }
        }
    }
    Ok(())
}

/// The node at `(x, y + dy, z)` for `remove_label_outliers`' neighbours above and below: `None`
/// past the grid, where FreeSurfer reads memory it does not own (FS-1403: no node there).
fn row_neighbour(g: &mut Globals, gcam: &Gcam, x: i32, y: i32, z: i32, dy: i32) -> Option<usize> {
    if (0..gcam.height).contains(&(y + dy)) {
        return Some(gcam.idx(x, y + dy, z));
    }
    g.notices.add(
        &FS_1403,
        format!(
            "mri_ca_register's label term at node ({x}, {y}, {z}) reads a node past the morph's grid"
        ),
    );
    None
}

/// `remove_label_outliers(gcam, mri_dist, whalf, thresh)`: up to 100 passes, each taking the 5 %
/// of voxels with the largest spread of non-zero distances in their `(2 whalf + 1)`-wide block
/// (`MRIstdNonzero` with the distances as the means, `VLSTcreate` of the spreads in [0.001, 1e10],
/// `VLSTsort`) and removing every label node there (not a manual one) that has a non-zero
/// neighbour within the block differing from it by more than `thresh`, of the other sign and
/// smaller: its distance and `dy` 0, and the same for the label nodes above and below it; until a
/// pass removes none. Then up to 100 passes of filling each label node that is no longer marked
/// with the mean of its 3 x 3 x 3 block's marked or filled distances, until no value changes by
/// 0.05 or more. The number removed in the last removing pass.
#[allow(clippy::too_many_arguments)]
/// `MRIstdNonzero(dist, NULL, dist, 2 whalf + 1)` followed by `VLSTcreate(std, 0.001, 1e10, NULL,
/// 0, 0)` on the label term's distance volume (`float`, one frame), as fs.filter's
/// `mri_std_nonzero` and fs.volume's `vlst_create` give them, computed only at the voxels whose
/// distance is not zero (`FZERO`: `|d| < FLT_EPSILON`): `MRIstdNonzero` leaves every other voxel
/// of its new volume at 0, which `VLSTcreate`'s range leaves out. Each standard deviation is the
/// window's (slices, then rows, then columns, inside the volume) nonzero voxels' `float` sum of
/// `(v - d)^2` (the square plus the sum), over their count, its square root in `double`; the list
/// holds the voxels whose value (as `double`) lies in `[0.001f, 1e10f]`, in the order slice, row,
/// column, its arrays `max(n, 1)` long. With `DIAG_SHOW` and `DIAG_VERBOSE` `allocating <n> voxel
/// indices...`, and `voxel (<x>, <y>, <z>) = <v> added to voxlist at <i>` for `Gx Gy Gz`, as
/// `VLSTcreate` prints them. Speed only (relay 70): the label term ran both over the whole volume
/// in each of its up to 100 passes.
fn label_std_list<'a>(g: &Globals, out: &mut dyn Write, dist: &Mri, whalf: i32) -> VoxelList<'a> {
    let fz = |f: f32| f.abs() < f32::EPSILON;
    let (w, h, d) = (
        dist.vg.width.max(0),
        dist.vg.height.max(0),
        dist.vg.depth.max(0),
    );
    let (wu, hu) = (w as usize, h as usize);
    let n = wu * hu * d as usize;
    let a: Vec<f32> = (0..n).map(|i| fget(dist, i)).collect();
    let (lo, hi) = (f64::from(0.001f32), f64::from(1e10f32));
    let mut found: Vec<(i32, i32, i32, f32)> = Vec::new();
    for (i, &m) in a.iter().enumerate() {
        if fz(m) {
            continue;
        }
        let (x, y, z) = (
            (i % wu) as i32,
            ((i / wu) % hu) as i32,
            (i / (wu * hu)) as i32,
        );
        let mut wcubed = 0.0f32;
        let mut variance = 0.0f32;
        for z0 in -whalf..=whalf {
            let zi = z + z0;
            if zi < 0 || zi >= d {
                continue;
            }
            for y0 in -whalf..=whalf {
                let yi = y + y0;
                if yi < 0 || yi >= h {
                    continue;
                }
                for x0 in -whalf..=whalf {
                    let xi = x + x0;
                    if xi < 0 || xi >= w {
                        continue;
                    }
                    let mut f = a[(zi as usize * hu + yi as usize) * wu + xi as usize];
                    if fz(f) {
                        continue;
                    }
                    wcubed += 1.0;
                    f = sse::sub(f, m);
                    variance = sse::add(sse::mul(f, f), variance);
                }
            }
        }
        let v = if wcubed == 0.0 {
            0.0
        } else {
            sse::sqrt64(f64::from(sse::div(variance, wcubed))) as f32
        };
        let val = f64::from(v);
        if val >= lo && val <= hi {
            found.push((x, y, z, v));
        }
    }
    let nvox = found.len();
    if g.gdiag & DIAG_SHOW != 0 && g.gdiag & DIAG_VERBOSE != 0 {
        let _ = writeln!(out, "allocating {nvox} voxel indices...");
    }
    let len = nvox.max(1);
    let mut vl = VoxelList {
        xi: vec![0; len],
        yi: vec![0; len],
        zi: vec![0; len],
        fi: vec![0; len],
        xd: vec![0.0; len],
        yd: vec![0.0; len],
        zd: vec![0.0; len],
        vsrc: vec![0.0; len],
        vdst: vec![0.0; len],
        nvox: nvox as i32,
        ..VoxelList::default()
    };
    for (i, &(x, y, z, v)) in found.iter().enumerate() {
        if x == g.gx && y == g.gy && z == g.gz {
            let _ = writeln!(
                out,
                "voxel ({x}, {y}, {z}) = {} added to voxlist at {i}",
                fmt_f(f64::from(v), 2, 1)
            );
        }
        vl.xi[i] = x;
        vl.yi[i] = y;
        vl.zi[i] = z;
        vl.vsrc[i] = v;
    }
    vl
}

fn remove_label_outliers(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    gcam: &mut Gcam,
    dist: &mut Mri,
    whalf: i32,
    thresh: f64,
) -> Result<i32, Fatal> {
    let (w, h, d) = (gcam.width, gcam.height, gcam.depth);
    let grid = Grid {
        w: w as usize,
        h: h as usize,
    };
    let nvox = grid.w * grid.h * d as usize;
    let mut ctrl = vec![CONTROL_NONE; nvox];
    // the label nodes found on the run's threads (relay 70; speed only)
    let (du, col) = (d.max(0) as usize, (h.max(0) * d.max(0)) as usize);
    if col > 0 {
        let marked = parts(g.threads, &gcam.nodes, col, |first, part| {
            part.iter()
                .enumerate()
                .filter(|(_, n)| n.status & GCAM_LABEL_NODE != 0)
                .map(|(k, _)| first + k)
                .collect::<Vec<usize>>()
        });
        for i in marked.into_iter().flatten() {
            let (x, r) = ((i / col) as i32, i % col);
            ctrl[grid.at(x, (r / du) as i32, (r % du) as i32)] = CONTROL_MARKED;
        }
    }
    let (xt, yt, zt) = (
        dist.xi.clone().unwrap_or_default(),
        dist.yi.clone().unwrap_or_default(),
        dist.zi.clone().unwrap_or_default(),
    );
    let mut nremoved = 0;
    for pass in 0..100 {
        // MRIstdNonzero(dist, NULL, dist, 2 whalf + 1), then VLSTcreate(std, 0.001, 1e10, ...):
        // computed where the distance is not zero only (relay 70; speed only, the same list)
        let mut vl = label_std_list(g, out, dist, whalf);
        vlst_sort(g, out, err, SortInto::Same(&mut vl))?;
        let examine = (f64::from(vl.nvox) * 0.05).ceil() as i32;
        nremoved = 0;
        for n in 0..examine.max(0) as usize {
            let (x, y, z) = (vl.xi[n], vl.yi[n], vl.zi[n]);
            let i = gcam.idx(x, y, z);
            let st = gcam.nodes[i].status;
            if st & GCAM_LABEL_NODE == 0 || st & GCAM_MANUAL_LABEL != 0 {
                continue;
            }
            let val0 = fget(dist, grid.at(x, y, z));
            let mut del = false;
            'block: for xo in -whalf..=whalf {
                let xv = tab(&xt, x + xo);
                for yo in -whalf..=whalf {
                    let yv = tab(&yt, y + yo);
                    for zo in -whalf..=whalf {
                        let zv = tab(&zt, z + zo);
                        let oval = fget(dist, grid.at(xv, yv, zv));
                        if !fzero(f64::from(oval)) {
                            let diff = sse::sub(oval, val0).abs();
                            if f64::from(diff) > thresh
                                && val0.abs() > oval.abs()
                                && sse::mul(val0, oval) < 0.0
                            {
                                del = true;
                                break 'block;
                            }
                        }
                    }
                }
            }
            if !del {
                continue;
            }
            nremoved += 1;
            fset(dist, grid.at(x, y, z), 0.0);
            ctrl[grid.at(x, y, z)] = CONTROL_NONE;
            gcam.nodes[i].dy = 0.0;
            for dy in [1, -1] {
                let Some(j) = row_neighbour(g, gcam, x, y, z, dy) else {
                    continue;
                };
                let s = gcam.nodes[j].status;
                if s & GCAM_LABEL_NODE != 0 && s & GCAM_MANUAL_LABEL == 0 {
                    nremoved += 1;
                    fset(dist, grid.at(x, y + dy, z), 0.0);
                    ctrl[grid.at(x, y + dy, z)] = CONTROL_NONE;
                    gcam.nodes[j].dy = 0.0;
                }
            }
        }
        if g.gdiag & DIAG_WRITE != 0 && verbose_on(g) {
            log::error_exit(
                g,
                err,
                ERROR_BADPARM,
                &format!(
                    "remove_label_outliers: writing dist_after{pass}.mgz is not ported yet (larmorx)"
                ),
            )?;
        }
        if nremoved == 0 {
            break;
        }
    }
    // the soap bubble: the label nodes no longer marked filled from their marked or filled block
    let todo: Vec<(i32, i32, i32)> = (0..w)
        .flat_map(|x| (0..h).flat_map(move |y| (0..d).map(move |z| (x, y, z))))
        .filter(|&(x, y, z)| {
            ctrl[grid.at(x, y, z)] != CONTROL_MARKED
                && gcam.node(x, y, z).status & GCAM_LABEL_NODE != 0
        })
        .collect();
    let mut tmp: Vec<f32> = (0..nvox).map(|i| fget(dist, i)).collect();
    for _ in 0..100 {
        let mut max_change = 0.0f64;
        let cur = tmp.clone();
        let mut ctrl_tmp = ctrl.clone();
        for &(x, y, z) in &todo {
            let (mut num, mut mean) = (0i32, 0.0f64);
            for xk in -1..=1 {
                let xi = tab(&xt, x + xk);
                for yk in -1..=1 {
                    let yi = tab(&yt, y + yk);
                    for zk in -1..=1 {
                        let zi = tab(&zt, z + zk);
                        let k = grid.at(xi, yi, zi);
                        if ctrl[k] == CONTROL_MARKED || ctrl[k] == CONTROL_NBR {
                            mean = sse::add64(mean, f64::from(cur[k]));
                            num += 1;
                        }
                    }
                }
            }
            if num > 0 {
                let k = grid.at(x, y, z);
                let val = cur[k];
                mean = sse::div64(mean, f64::from(num));
                let change = sse::sub64(f64::from(val), mean).abs();
                if change > max_change {
                    max_change = change;
                }
                tmp[k] = mean as f32;
                ctrl_tmp[k] = CONTROL_TMP;
                let i = gcam.idx(x, y, z);
                gcam.nodes[i].status = GCAM_IGNORE_LIKELIHOOD | GCAM_LABEL_NODE;
            }
        }
        ctrl = ctrl_tmp;
        for c in &mut ctrl {
            if *c == CONTROL_TMP {
                *c = CONTROL_NBR;
            }
        }
        if max_change < 0.05 {
            break;
        }
    }
    for (i, &v) in tmp.iter().enumerate() {
        fset(dist, i, v);
    }
    Ok(nremoved)
}

/// `gcamLabelTermCopyDeltas(gcam, mri_dist, l_label)`: each valid label node's `label_dist` its
/// distance, and `l_label` times the distance (limited to 1) added to its `dy`.
fn copy_deltas(gcam: &mut Gcam, dist: &Mri, l_label: f64, threads: usize) {
    let (w, h, d) = (gcam.width, gcam.height, gcam.depth);
    let grid = Grid {
        w: w as usize,
        h: h as usize,
    };
    let du = d.max(0) as usize;
    let col = h.max(0) as usize * du;
    if col == 0 {
        return;
    }
    // each node from its own voxel, the columns of x on the run's threads (relay 70; speed only)
    parts_mut(threads, &mut gcam.nodes, col, |first, part| {
        for (k, n) in part.iter_mut().enumerate() {
            if n.invalid != 0 || n.status & GCAM_LABEL_NODE == 0 {
                continue;
            }
            let (x, r) = (((first + k) / col) as i32, (first + k) % col);
            let (y, z) = ((r / du) as i32, (r % du) as i32);
            let mut dy = f64::from(fget(dist, grid.at(x, y, z)));
            n.label_dist = dy as f32;
            if dy.abs() > MAX_MLE_DIST {
                dy = sse::div64(sse::mul64(dy, MAX_MLE_DIST), dy.abs());
            }
            n.dy = sse::add64(f64::from(n.dy), sse::mul64(l_label, dy)) as f32;
        }
    });
}

/// `gcamLabelTermPostAntConsistency(gcam, mri_dist)`: from the last `x` to the first, each valid
/// label node (none when the morph's own status holds `GCAM_MANUAL_LABEL`) whose medial and
/// lateral neighbours are both label nodes with `dy` of one sign and its own of the other (or, past
/// that test, whose posterior and anterior ones are) loses its label status and distance. The
/// number removed.
fn post_ant_consistency(gcam: &mut Gcam, dist: &mut Mri, threads: usize) -> i32 {
    let (w, h, d) = (gcam.width, gcam.height, gcam.depth);
    let grid = Grid {
        w: w as usize,
        h: h as usize,
    };
    let du = d.max(0) as usize;
    let col = h.max(0) as usize * du;
    if col == 0 || gcam.status & GCAM_MANUAL_LABEL != 0 {
        return 0;
    }
    // the valid label nodes found on the run's threads (a node's own status changes only when the
    // loop reaches it), then the loop over them in its order: x from the last, y and z from the
    // first (relay 70; speed only)
    let all: Vec<usize> = parts(threads, &gcam.nodes, col, |first, part| {
        part.iter()
            .enumerate()
            .filter(|(_, n)| n.invalid == 0 && n.status & GCAM_LABEL_NODE != 0)
            .map(|(k, _)| first + k)
            .collect::<Vec<usize>>()
    })
    .concat();
    let mut nremoved = 0;
    let mut end = all.len();
    while end > 0 {
        let xc = all[end - 1] / col;
        let mut beg = end;
        while beg > 0 && all[beg - 1] / col == xc {
            beg -= 1;
        }
        for &i in &all[beg..end] {
            let x = xc as i32;
            let (y, z) = (((i % col) / du) as i32, ((i % col) % du) as i32);
            let n = &gcam.nodes[i];
            if n.invalid != 0 || n.status & GCAM_LABEL_NODE == 0 {
                continue;
            }
            let dy0 = n.dy;
            let mut pairs = Vec::with_capacity(2);
            if x < w - 1 && x > 0 {
                pairs.push((gcam.idx(x - 1, y, z), gcam.idx(x + 1, y, z)));
            }
            if z < d - 1 && z > 0 {
                pairs.push((gcam.idx(x, y, z + 1), gcam.idx(x, y, z - 1)));
            }
            for (a, b) in pairs {
                let (na, nb) = (&gcam.nodes[a], &gcam.nodes[b]);
                if na.status & GCAM_LABEL_NODE == 0 || nb.status & GCAM_LABEL_NODE == 0 {
                    break;
                }
                if sse::mul(na.dy, nb.dy) > 0.0 && sse::mul(na.dy, dy0) < 0.0 {
                    gcam.nodes[i].status = GCAM_USE_LIKELIHOOD;
                    fset(dist, grid.at(x, y, z), 0.0);
                    nremoved += 1;
                    break;
                }
            }
        }
        end = beg;
    }
    nremoved
}

/// `gcamLabelTermFinalUpdate(gcam, mri_dist, l_label)`: each valid label node's `dy` and
/// `label_dist` `l_label` times its distance. The number whose `|dy| / l_label` is at least 1.
fn final_update(gcam: &mut Gcam, dist: &Mri, l_label: f64, threads: usize) -> i32 {
    let (w, h, d) = (gcam.width, gcam.height, gcam.depth);
    let grid = Grid {
        w: w as usize,
        h: h as usize,
    };
    let du = d.max(0) as usize;
    let col = h.max(0) as usize * du;
    if col == 0 {
        return 0;
    }
    // each node from its own voxel, the columns of x on the run's threads, the counts added
    // (relay 70; speed only)
    parts_mut(threads, &mut gcam.nodes, col, |first, part| {
        let mut num = 0;
        for (k, n) in part.iter_mut().enumerate() {
            if n.invalid != 0 || n.status & GCAM_LABEL_NODE == 0 {
                continue;
            }
            let (x, r) = (((first + k) / col) as i32, (first + k) % col);
            let (y, z) = ((r / du) as i32, (r % du) as i32);
            n.dy = sse::mul64(l_label, f64::from(fget(dist, grid.at(x, y, z)))) as f32;
            if sse::div64(f64::from(n.dy.abs()), l_label) >= 1.0 {
                num += 1;
            }
            n.label_dist = n.dy;
        }
        num
    })
    .into_iter()
    .sum()
}

/// `gcamLabelTerm`: the work below with its call counted, as gcamorph.h's `gcamLabelTerm_nCalls` and
/// `gcamLabelTerm_tsec` count it (`mri_ca_register` prints them; relay 68 of track A).
#[allow(clippy::too_many_arguments)]
pub fn gcam_label_term(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    gcam: &mut Gcam,
    gca: &Gca,
    mri: &Mri,
    l_label: f64,
    label_dist: f64,
    mri_twm: Option<&TwmVolume>,
) -> Result<(), Fatal> {
    let calls_t = std::time::Instant::now();
    if dzero(l_label) {
        return gcam_label_term_work(g, out, err, gcam, gca, mri, l_label, label_dist, mri_twm);
    }
    gcam_label_term_work(g, out, err, gcam, gca, mri, l_label, label_dist, mri_twm)?;
    g.gcam_calls.add(gcam_call::LABEL_TERM, calls_t);
    Ok(())
}

/// `gcamLabelTerm(gcam, mri, l_label, label_dist, mri_twm)`: nothing when the coefficient is 0
/// (`DZERO`). A distance volume on the morph's grid (its voxel size the spacing), the nodes' label
/// status reset, [`main_loop`], [`remove_label_outliers`] (block 5, threshold 3; with
/// `DIAG_SHOW` and `DIAG_VERBOSE`, `<n> inconsistent label nodes removed...`), [`copy_deltas`],
/// [`post_ant_consistency`], [`final_update`] (with `DIAG_SHOW` and `DIAG_VERBOSE`, `\t<n> nodes
/// for which label term applies`). With a temporal white matter volume (`-twm`; relay 74) its
/// copy morphed to the atlas (`GCAMmorphToAtlas`, nearest neighbour) is written as
/// `twm.morphed.mgz` in the run's folder at every call, and [`main_loop`] takes its control
/// points as white matter found. `DIAG_WRITE`'s distance files end the program as not ported yet.
/// One input or more (the class densities through the atlas's covariances).
#[allow(clippy::too_many_arguments)]
fn gcam_label_term_work(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    gcam: &mut Gcam,
    gca: &Gca,
    mri: &Mri,
    l_label: f64,
    label_dist: f64,
    mri_twm: Option<&TwmVolume>,
) -> Result<(), Fatal> {
    if dzero(l_label) {
        return Ok(());
    }
    let mut dist = mri_alloc(g, out, err, gcam.width, gcam.height, gcam.depth, MRI_FLOAT)?;
    let sp = gcam.spacing as f32;
    mri_set_resolution(g, out, err, &mut dist, sp, sp, sp)?;
    reset_label_node_status_threads(gcam, g.threads);
    let libm = Libm::quiet(g.mode());
    main_loop(
        g, out, err, &libm, gcam, gca, mri, &mut dist, l_label, label_dist, mri_twm,
    )?;
    let write_diag = g.gdiag & DIAG_WRITE != 0 && verbose_on(g);
    if write_diag {
        log::error_exit(
            g,
            err,
            ERROR_BADPARM,
            "gcamLabelTerm: writing dist_before.mgz is not ported yet (larmorx)",
        )?;
    }
    let nremoved = remove_label_outliers(g, out, err, gcam, &mut dist, 2, 3.0)?;
    let show = g.gdiag & DIAG_SHOW != 0 && verbose_on(g);
    if show {
        let _ = writeln!(out, "{nremoved} inconsistent label nodes removed...");
    }
    copy_deltas(gcam, &dist, l_label, g.threads);
    post_ant_consistency(gcam, &mut dist, g.threads);
    let num = final_update(gcam, &dist, l_label, g.threads);
    if show {
        let _ = writeln!(out, "\t{num} nodes for which label term applies");
    }
    Ok(())
}
