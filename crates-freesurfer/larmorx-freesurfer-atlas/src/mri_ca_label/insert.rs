// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The options that put other labels into the labelled volume: `insert_wm_segmentation` (`-wm`,
//! `-fwm`), `gcaCheckForFCDs` (`-fcd`), `insert_wm_bet_putctx` (`-insert-wm-bet-putctx`),
//! `MRIinsertFromSeg` (`-insert-from-seg`, `-cblum-from-seg`): `mri_ca_label/mri_ca_label.cpp`
//! 2139-2245 and 5312-5529 of FreeSurfer 8.2.0 (queue item 3.6-08, track A's relay 80).
//!
//! `insert_wm_segmentation` works on the labels in memory ([`Labels`]); the others run on the
//! finished volume (the output's), after the colour table is set.

// FreeSurfer's names of the labels in patterns
#![allow(non_upper_case_globals)]

use std::path::Path;

use larmorx_core::defects::{FS_1426, FS_1427, FS_1428, FS_1429, FS_1437, FS_2199};
use larmorx_freesurfer_core::affine::float_to_int;
use larmorx_freesurfer_core::cstd::format_double;
use larmorx_freesurfer_core::log::{self, ERROR_BADPARM, Fatal};
use larmorx_freesurfer_core::sse;
use larmorx_freesurfer_gca::gcalabel::{Extent, Ggca, Io, Labeler, Labels};
use larmorx_freesurfer_gca::gcam::cma_label_to_name;
use larmorx_freesurfer_gca::histoscale::gca_label_mean;
use larmorx_freesurfer_io::pointset::PointSet;
use larmorx_freesurfer_mri::mri::{MRI_UCHAR, Mri};
use larmorx_freesurfer_mri::vol_geom::xfm_crs2xyz;
use larmorx_freesurfer_mri::voxel::{mri_get_vox_val, mri_set_vox_val};
use larmorx_freesurfer_volume::cma::{
    Left_Amygdala, Left_Cerebral_Cortex, Left_Cerebral_White_Matter, Left_Hippocampus,
    Left_Putamen, Left_WM_hypointensities, Left_non_WM_hypointensities, Right_Amygdala,
    Right_Cerebral_Cortex, Right_Cerebral_White_Matter, Right_Hippocampus,
    Right_WM_hypointensities, Right_non_WM_hypointensities, is_cortex, is_hypo, is_putamen, is_wm,
    non_WM_hypointensities,
};
use larmorx_freesurfer_volumes::mri_edit_wm_with_aseg::local::vox;

/// `WM_MIN_VAL` (mrisurf.h): the least value of white matter in a segmentation (`wm.mgz`).
const WM_MIN_VAL: i32 = 5;

/// C's `printf` of one number with `fmt`.
fn cf(fmt: &str, x: f64) -> String {
    format_double(fmt, x).unwrap_or_default()
}

/// The labels `-wm` may change (`cma_editable_labels`).
fn editable(label: i32) -> bool {
    matches!(
        label,
        Left_Hippocampus
            | Right_Hippocampus
            | Left_Cerebral_Cortex
            | Left_Cerebral_White_Matter
            | Right_Cerebral_Cortex
            | Right_Cerebral_White_Matter
            | Left_Amygdala
            | Right_Amygdala
    )
}

/// An error for a second volume of another size than the labels (FreeSurfer reads outside it).
fn same_extent(io: &mut Io, what: &str, e: Extent, other: Extent) -> Result<(), Fatal> {
    if e == other {
        return Ok(());
    }
    let _ = io.out.flush();
    log::error_exit(
        io.g,
        io.err,
        ERROR_BADPARM,
        &format!(
            "{}: the {what} is {} x {} x {} voxels, the labels are {} x {} x {} (FreeSurfer reads outside one of them)",
            super::main::NAME,
            other.w,
            other.h,
            other.d,
            e.w,
            e.h,
            e.d
        ),
    )
}

/// `insert_wm_segmentation(mri_labeled, mri_wm, CMA_PARCELLATION, fixed_flag, gca, transform)`: a
/// voxel of the white matter segmentation (a value from `WM_MIN_VAL` to 199) labelled cortex, white
/// matter, hippocampus or amygdala, whose prior point gives white matter 0.1 or more (its last
/// white matter label's), becomes white matter of the side with more white matter and cortex among
/// the 27 voxels around it (left where both are equal). Prints `<n> labels changed to wm`. The
/// voxels taken, when `fixed` (`-fwm`), keep their label in the Gibbs passes: returned.
///
/// FS-1426: FreeSurfer reads the segmentation through byte pointers whatever its type, so a
/// segmentation that is not a byte volume is read (and its fixed voxels marked) at other places.
/// The default reads the voxels' values.
pub fn insert_wm_segmentation(
    io: &mut Io,
    lab: &Labeler,
    labs: &mut Labels,
    wm: &Mri,
    fixed: bool,
) -> Result<Option<Vec<bool>>, Fatal> {
    let e = labs.ext;
    let ew = Extent::of(wm);
    if ew.w > e.w || ew.h > e.h || ew.d > e.d || fixed {
        same_extent(io, "white matter segmentation", e, ew)?;
    }
    let bytes = wm.mtype != MRI_UCHAR && {
        io.g.notices.add(
            &FS_1426,
            format!(
                "{}: a white matter segmentation of type {} (not bytes)",
                super::main::NAME,
                wm.mtype
            ),
        );
        io.g.notices.reproduce()
    };
    let mut marks = fixed.then(|| vec![false; e.n()]);
    let mut nchanged = 0;
    for z in 0..ew.d {
        for y in 0..ew.h {
            for x in 0..ew.w {
                let val = if bytes || wm.mtype == MRI_UCHAR {
                    i32::from(vox(io.g, wm, x, y, z))
                } else {
                    {
                        let f = mri_get_vox_val(io.g, io.err, wm, x, y, z, 0, 0)?;
                        whole(io, f)
                    }
                };
                if !(WM_MIN_VAL..200).contains(&val) {
                    continue;
                }
                let v = e.at(x, y, z);
                if !editable(labs.v[v]) {
                    continue;
                }
                let mut wm_prior = 0.0f64;
                if let Some(p) = lab.map.gcap(lab.gca, v) {
                    let nl = (p.nlabels.max(0) as usize)
                        .min(p.labels.len())
                        .min(p.priors.len());
                    for n in 0..nl {
                        let l = i32::from(p.labels[n]);
                        if l == Right_Cerebral_White_Matter || l == Left_Cerebral_White_Matter {
                            wm_prior = f64::from(p.priors[n]);
                        }
                    }
                }
                if wm_prior < 0.1 {
                    continue;
                }
                let lh = labs.count_nbhd(x, y, z, Left_Cerebral_White_Matter)
                    + labs.count_nbhd(x, y, z, Left_Cerebral_Cortex);
                let rh = labs.count_nbhd(x, y, z, Right_Cerebral_White_Matter)
                    + labs.count_nbhd(x, y, z, Right_Cerebral_Cortex);
                let label = if rh > lh {
                    Right_Cerebral_White_Matter
                } else {
                    Left_Cerebral_White_Matter
                };
                if label != labs.v[v] {
                    nchanged += 1;
                }
                labs.set(v, label);
                if let Some(m) = marks.as_mut() {
                    // byte x of the row: with FreeSurfer's pointers, a part of voxel x / size
                    let at = if bytes {
                        x / wm.bytes_per_vox.max(1) as i32
                    } else {
                        x
                    };
                    m[e.at(at, y, z)] = true;
                }
            }
        }
    }
    let _ = writeln!(io.out, "{nchanged} labels changed to wm");
    Ok(marks)
}

/// `(int)MRIgetVoxVal(..)`.
fn whole(io: &mut Io, f: f32) -> i32 {
    float_to_int(io.g, f64::from(f), super::main::NAME)
}

/// A labelled volume's first frame as `int`s (`(int)MRIgetVoxVal(..)`), x fastest.
pub fn whole_labels(io: &mut Io, m: &Mri) -> Result<Vec<i32>, Fatal> {
    let e = Extent::of(m);
    let rd = m.frame_reader(0);
    let mut v = Vec::with_capacity(e.n());
    for z in 0..e.d {
        for y in 0..e.h {
            for x in 0..e.w {
                let f = match rd.as_ref().and_then(|r| r.get(x, y, z)) {
                    Some(f) => f,
                    None => mri_get_vox_val(io.g, io.err, m, x, y, z, 0, 0)?,
                };
                v.push(whole(io, f));
            }
        }
    }
    Ok(v)
}

/// The label `gcaCheckForFCDs` gives a hypointensity. FreeSurfer's condition is a constant
/// (`Left_WM_hypointensities ? ..`): always the left side's (FS-1427); by default the label's own
/// side, and no side for a label without one.
fn non_wm(reproduce: bool, label: i32) -> i32 {
    match label {
        _ if reproduce => Left_non_WM_hypointensities,
        Left_WM_hypointensities | Left_non_WM_hypointensities => Left_non_WM_hypointensities,
        Right_WM_hypointensities | Right_non_WM_hypointensities => Right_non_WM_hypointensities,
        _ => non_WM_hypointensities,
    }
}

/// `gcaCheckForFCDs(mri, mri, gca, transform, mri_inputs)` (`-fcd`) on the labels `mri`: the
/// hypointensities become non-white-matter ones; a white matter voxel whose white matter prior is
/// above the cortex's and whose value (the first input's) lies 1.3 times nearer to the mean of the
/// cortex's class at its node than to the white matter's becomes a non-white-matter hypointensity
/// of its side; passes until none changes (each prints `iter 0: <n> changed`: FreeSurfer never
/// counts them). A class the node has not: the atlas's mean of the two sides' labels.
///
/// The factor 1.3 is FreeSurfer's for a voxel beside a hypointensity; elsewhere its variable is
/// never written, and the compiled program uses 1.3 there too (kept: rule C).
///
/// FS-1427: every hypointensity becomes the left side's. FS-1428: both the cortex's and the white
/// matter's class are looked up as the left cortex, on both sides, so the two distances are equal
/// wherever the node has it and nothing changes there.
pub fn gca_check_for_fcds(
    io: &mut Io,
    lab: &Labeler,
    mri: &mut Mri,
    ggca: Ggca,
) -> Result<(), Fatal> {
    let gca = lab.gca;
    if gca.ninputs > 2 {
        io.g.notices.add(
            &FS_2199,
            "mri_ca_label -fcd: the means of the first input (FreeSurfer writes the third's and the later ones' past its two tables)",
        );
    }
    let mut global = |a: i32, b: i32| {
        let (l, r) = (
            gca_label_mean(io.g, gca, a)[0],
            gca_label_mean(io.g, gca, b)[0],
        );
        sse::mul64(0.5, f64::from(sse::add(l, r))) as f32
    };
    let global_gm = global(Left_Cerebral_Cortex, Right_Cerebral_Cortex);
    let global_wm = global(Left_Cerebral_White_Matter, Right_Cerebral_White_Matter);
    let _ = writeln!(
        io.out,
        "checking for FCDS - global means: WM={}, GM={}",
        cf("%2.0f", f64::from(global_wm)),
        cf("%2.0f", f64::from(global_gm))
    );
    let e = Extent::of(mri);
    same_extent(io, "input", e, lab.map.ext)?;
    let reproduce = io.g.notices.reproduce();
    let mut labs = whole_labels(io, mri)?;
    let (mut sides, mut classes) = (false, false);
    loop {
        let mut nchanged = 0;
        for x in 0..e.w {
            for y in 0..e.h {
                for z in 0..e.d {
                    let v = e.at(x, y, z);
                    let label = labs[v];
                    let here = ggca.at(x, y, z);
                    if here {
                        let _ = writeln!(
                            io.out,
                            "label at ({x}, {y}, {z}) = {}",
                            cma_label_to_name(label)
                        );
                    }
                    let mut new = label;
                    if is_hypo(label) {
                        new = non_wm(reproduce, label);
                        sides |= non_wm(true, label) != non_wm(false, label);
                    } else if is_wm(label) {
                        let val = lab.vals.at(v)[0];
                        let left = label == Left_Cerebral_White_Matter;
                        let cortex = if left {
                            Left_Cerebral_Cortex
                        } else {
                            Right_Cerebral_Cortex
                        };
                        let (wm_prior, gm_prior) =
                            (lab.prior_of(v, label), lab.prior_of(v, cortex));
                        let dists = |gm: i32, wm: i32| {
                            let d = |l: i32, mean: f32| {
                                let m = lab.class_mean(v, l).unwrap_or(mean);
                                sse::sub(val, m).abs()
                            };
                            (d(gm, global_gm), d(wm, global_wm))
                        };
                        let theirs = dists(Left_Cerebral_Cortex, Left_Cerebral_Cortex);
                        let right = dists(cortex, label);
                        let closer =
                            |(gm, wm): (f32, f32)| wm_prior > gm_prior && sse::mul(1.3, gm) < wm;
                        classes |= closer(theirs) != closer(right);
                        let (gm_dist, wm_dist) = if reproduce { theirs } else { right };
                        if here {
                            let _ = writeln!(
                                io.out,
                                "{x}, {y}, {z}) = {}, WM dist = {}, prior = {}, GM: dist = {},  prior = {}, thresh {}",
                                cf("%2.0f", f64::from(val)),
                                cf("%2.1f", f64::from(wm_dist)),
                                cf("%2.2f", f64::from(wm_prior)),
                                cf("%2.1f", f64::from(gm_dist)),
                                cf("%2.2f", f64::from(gm_prior)),
                                cf("%2.1f", 1.3)
                            );
                        }
                        if closer((gm_dist, wm_dist)) {
                            if here {
                                let _ = writeln!(io.out, " CHANGING LABEL");
                            }
                            new = if left {
                                Left_non_WM_hypointensities
                            } else {
                                Right_non_WM_hypointensities
                            };
                        }
                    }
                    if new != label {
                        if here {
                            let _ = writeln!(
                                io.out,
                                "({x} {y} {z}): changing from {} to {}",
                                cma_label_to_name(label),
                                cma_label_to_name(new)
                            );
                        }
                        nchanged += 1;
                        mri_set_vox_val(io.g, io.err, mri, x, y, z, 0, new as f32, 0)?;
                        let kept = mri_get_vox_val(io.g, io.err, mri, x, y, z, 0, 0)?;
                        labs[v] = whole(io, kept);
                    }
                }
            }
        }
        let _ = writeln!(io.out, "iter 0: {nchanged} changed");
        if nchanged == 0 {
            break;
        }
    }
    if sides {
        io.g.notices.add(
            &FS_1427,
            format!(
                "{} -fcd: hypointensities of the right side or of none",
                super::main::NAME
            ),
        );
    }
    if classes {
        io.g.notices.add(
            &FS_1428,
            format!(
                "{} -fcd: white matter voxels nearer to the cortex's mean",
                super::main::NAME
            ),
        );
    }
    Ok(())
}

/// `insert_wm_bet_putctx(seg, topo, psfile, seg)`: a putamen voxel with a cerebral cortex voxel
/// among its neighbours (`topo` 1: faces, 2: edges too, 3: corners too) becomes the white matter of
/// its side. Prints `insert_wm_bet_putctx() topo=<n>` and `#INSERT_WM_BET_PUTCTX <n> putamen voxels
/// changed to WM`; with a file name but `nofile` the changed voxels' places (scanner coordinates) are
/// written there as a point set. `Gx`, `Gy`, `Gz` (`-debug_node`): the voxel to report.
///
/// FS-1437: the header copied onto its own volume frees the colour table before it is copied
/// (`CTABdeepCopy: ct was NULL`): the labels lose it.
pub fn insert_wm_bet_putctx(
    io: &mut Io,
    dir: Option<&Path>,
    seg: &mut Mri,
    topo: i32,
    psfile: Option<&str>,
) -> Result<(), Fatal> {
    let _ = writeln!(io.out, "insert_wm_bet_putctx() topo={topo}");
    let _ = io.out.flush();
    if seg.ct.is_some() {
        io.g.notices.add(
            &FS_1437,
            format!("{}: the labels' colour table", super::main::NAME),
        );
        if io.g.notices.reproduce() {
            log::error_printf(io.g, io.err, ERROR_BADPARM, "CTABdeepCopy: ct was NULL");
            seg.ct = None;
        }
    }
    let mut ps = match psfile {
        Some(f) if f != "nofile" => {
            let m = xfm_crs2xyz(io.g, io.out, io.err, &seg.vg, 0, false)?;
            Some((f, m, PointSet::default()))
        }
        _ => None,
    };
    let e = Extent::of(seg);
    let labs = whole_labels(io, seg)?;
    let gxyz = [io.g.gx, io.g.gy, io.g.gz];
    let mut nchanged = 0;
    for c in 0..e.w {
        for r in 0..e.h {
            for s in 0..e.d {
                let label = labs[e.at(c, r, s)];
                if !is_putamen(label) {
                    continue;
                }
                let mut hit = 0;
                for dc in -1i32..2 {
                    for dr in -1i32..2 {
                        for ds in -1i32..2 {
                            if dc.abs() + dr.abs() + ds.abs() > topo {
                                continue;
                            }
                            let (c1, r1, s1) = (c + dc, r + dr, s + ds);
                            let inside = (0..e.w).contains(&c1)
                                && (0..e.h).contains(&r1)
                                && (0..e.d).contains(&s1);
                            let adj = if inside {
                                // the voxels changed before this one were putamen, not cortex
                                labs[e.at(c1, r1, s1)]
                            } else {
                                let f = mri_get_vox_val(io.g, io.err, seg, c1, r1, s1, 0, 0)?;
                                whole(io, f)
                            };
                            if is_cortex(adj) {
                                hit += 1;
                                if [c, r, s] == gxyz {
                                    let _ = writeln!(
                                        io.out,
                                        "{c:3} {r:3} {s:3} {label} {hit}  {c1} {r1} {s1}"
                                    );
                                }
                            }
                        }
                    }
                }
                if hit == 0 {
                    continue;
                }
                let wm = if label == Left_Putamen {
                    Left_Cerebral_White_Matter
                } else {
                    Right_Cerebral_White_Matter
                };
                mri_set_vox_val(io.g, io.err, seg, c, r, s, 0, wm as f32, 0)?;
                nchanged += 1;
                if let Some((_, m, set)) = ps.as_mut() {
                    let at = [f64::from(c), f64::from(r), f64::from(s), 1.0];
                    // MatrixMultiplyD: each sum in double, kept as a float
                    let p = |i: i32| {
                        let mut t = 0.0f64;
                        for (k, x) in at.iter().enumerate() {
                            t = sse::add64(t, sse::mul64(f64::from(m.relt(i, k as i32 + 1)), *x));
                        }
                        f64::from(t as f32)
                    };
                    set.add_xyz(p(1), p(2), p(3), 0.0);
                }
            }
        }
    }
    if let Some((f, _, set)) = &ps {
        set.save(dir, f);
    }
    let _ = writeln!(
        io.out,
        "#INSERT_WM_BET_PUTCTX {nchanged} putamen voxels changed to WM"
    );
    let _ = io.out.flush();
    Ok(())
}

/// `MRIinsertFromSeg(mri_labeled, InsertFromSeg, indices, zero)`: where the two volumes differ and
/// either label is in `indices`, the voxel takes the other volume's label (0 for the label `zero`).
/// Prints `MRIinsertFromSeg() changed <n>`.
pub fn mri_insert_from_seg(
    io: &mut Io,
    labeled: &mut Mri,
    from: &Mri,
    indices: &[i32],
    zero: i32,
) -> Result<(), Fatal> {
    let e = Extent::of(labeled);
    let ef = Extent::of(from);
    if ef.w < e.w || ef.h < e.h || ef.d < e.d {
        io.g.notices.add(
            &FS_1429,
            format!(
                "{}: a segmentation to insert smaller than the labels",
                super::main::NAME
            ),
        );
        same_extent(io, "segmentation to insert", e, ef)?;
    }
    let mut nchanged = 0;
    let rl = whole_labels(io, labeled)?;
    let rf = whole_labels(io, from)?;
    for c in 0..e.w {
        for r in 0..e.h {
            for s in 0..e.d {
                let (i1, i2) = (rl[e.at(c, r, s)], rf[ef.at(c, r, s)]);
                if i1 == i2 || !(indices.contains(&i1) || indices.contains(&i2)) {
                    continue;
                }
                let new = if i2 == zero { 0 } else { i2 };
                mri_set_vox_val(io.g, io.err, labeled, c, r, s, 0, new as f32, 0)?;
                nchanged += 1;
            }
        }
    }
    let _ = writeln!(io.out, "MRIinsertFromSeg() changed {nchanged}");
    Ok(())
}
