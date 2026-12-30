// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mri_ca_register`'s removal of folds (track A's relay 67; wave 3.3): from gcamorph.cpp
//! `GCAMremoveNegativeNodes` (9638), `GCAMwritePositionsToMRI` (15551, the call without a
//! volume), `GCAMreadPositionsFromMRI` (15179), `GCAMreplaceWarpAtInvalidNodes` (15962) and
//! `GCAMremoveSingularitiesAndReadWarpFromMRI` (16008).
//!
//! FreeSurfer also marks two image-sized byte volumes with the folded nodes' current and original
//! positions; they are only written with `DIAG_WRITE` and `DIAG_VERBOSE_ON` (`neg.mgz`,
//! `neg.orig.mgz`), so the port does not build them (that diagnostic is not ported yet).

use std::io::Write;

use larmorx_core::defects::{FS_1407, FS_2465};
use larmorx_freesurfer_core::cstd::fmt_f;
use larmorx_freesurfer_core::diag::{DIAG_SHOW, DIAG_WRITE, verbose_on};
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::{self, ERROR_BADPARM, Fatal};
use larmorx_freesurfer_core::ret::Ret;
use larmorx_freesurfer_core::run::Environment;
use larmorx_freesurfer_core::sse;
use larmorx_freesurfer_mri::copy::mri_copy;
use larmorx_freesurfer_mri::mri::{MRI_FLOAT, MRI_UCHAR, Mri, mri_alloc, mri_copy_header};
use larmorx_freesurfer_mri::voxel::{
    FrameReader, PlainVoxels, mri_get_vox_val, mri_set_vox_val, set_plain,
};
use larmorx_freesurfer_volume::arith::Pair;
use larmorx_freesurfer_volume::mriset::mri_dilate;
use larmorx_freesurfer_volume::mrivoxel::mri_voxel_mean;
use larmorx_freesurfer_volume::resize::mri_set_resolution;

use crate::gca::Gca;
use crate::gcam::{
    GCAM_NEG, Gcam, atlas_volume, gcam_compute_metric_properties, gcam_write_mri_into,
};
use crate::gcam_fots::gcam_find_optimal_time_step;
use crate::gcam_gradient::{gcam_compute_gradient, gcam_compute_rms};
use crate::gcam_parms::GcamParms;
use crate::gcam_slabs::parts_mut;
use crate::gcam_step::gcam_apply_gradient;

/// `MAX_NEG_ITER`: the Jacobian-only steps of [`gcam_remove_negative_nodes`] at most.
const MAX_NEG_ITER: i32 = 100;

/// The end of a path that needs code not ported yet: FreeSurfer's context and "not ported yet".
fn not_ported(g: &mut Globals, err: &mut dyn Write, func: &str, what: &str) -> Result<(), Fatal> {
    let msg = format!("{func}: {what} is not ported yet (larmorx)");
    log::error_exit(g, err, ERROR_BADPARM, &msg)
}

/// A new volume from a function that returns one.
fn fresh(r: Ret<Mri>) -> Option<Mri> {
    match r {
        Ret::New(m) => Some(m),
        _ => None,
    }
}

/// A float volume's voxels read straight from its buffer: the values `MRIgetVoxVal` gives inside
/// the volume (relay 67, speed only).
struct Floats<'a> {
    data: &'a [u8],
    strides: [usize; 4],
}

impl<'a> Floats<'a> {
    /// `None` unless `mri` is a float volume of at least `frames` frames whose every voxel inside
    /// its extent lies in its buffer.
    fn new(mri: &'a Mri, frames: i32) -> Option<Floats<'a>> {
        let data = mri.chunk.as_deref()?;
        let (w, h, d, nf) = (mri.vg.width, mri.vg.height, mri.vg.depth, mri.nframes);
        if mri.mtype != MRI_FLOAT || w < 1 || h < 1 || d < 1 || nf < frames.max(1) {
            return None;
        }
        let strides = [
            1usize,
            usize::try_from(mri.vox_per_row).ok()?,
            usize::try_from(mri.vox_per_slice).ok()?,
            usize::try_from(mri.vox_per_vol).ok()?,
        ];
        let last = [w, h, d, nf]
            .iter()
            .zip(strides)
            .try_fold(0usize, |a, (&n, st)| {
                a.checked_add((n as usize - 1).checked_mul(st)?)
            })?;
        let end = last.checked_add(1)?.checked_mul(4)?;
        (end as u64 <= mri.bytes_total && end <= data.len()).then_some(Floats { data, strides })
    }

    /// The voxel `(x, y, z)` of frame `f`, inside the extent.
    #[inline(always)]
    fn get(&self, x: i32, y: i32, z: i32, f: i32) -> f32 {
        let [_, r, s, v] = self.strides;
        let o = 4 * (x as usize + y as usize * r + z as usize * s + f as usize * v);
        f32::from_le_bytes([
            self.data[o],
            self.data[o + 1],
            self.data[o + 2],
            self.data[o + 3],
        ])
    }
}

/// `MRIgetVoxVal` of a volume's voxels through its frames' readers where it has them (the same
/// values inside the volume; relay 67, speed only), else [`mri_get_vox_val`].
struct Reader<'a> {
    mri: &'a Mri,
    frames: Vec<Option<FrameReader<'a>>>,
}

impl<'a> Reader<'a> {
    fn new(mri: &'a Mri) -> Reader<'a> {
        let frames = (0..mri.nframes.clamp(0, 3))
            .map(|f| mri.frame_reader(f))
            .collect();
        Reader { mri, frames }
    }

    #[inline]
    fn get(
        &self,
        g: &mut Globals,
        err: &mut dyn Write,
        x: i32,
        y: i32,
        z: i32,
        f: i32,
    ) -> Result<f32, Fatal> {
        if let Some(v) = self
            .frames
            .get(f as usize)
            .and_then(|r| r.as_ref())
            .and_then(|r| r.get(x, y, z))
        {
            return Ok(v);
        }
        mri_get_vox_val(g, err, self.mri, x, y, z, f, 0)
    }
}

/// `MRIsetVoxVal` (`mode` 0) of a plain volume in place ([`set_plain`]), else
/// [`mri_set_vox_val`] (relay 67, speed only).
#[allow(clippy::too_many_arguments)]
#[inline]
fn put(
    g: &mut Globals,
    err: &mut dyn Write,
    mri: &mut Mri,
    plain: Option<&PlainVoxels>,
    x: i32,
    y: i32,
    z: i32,
    f: i32,
    v: f32,
) -> Result<(), Fatal> {
    if let Some(p) = plain
        && set_plain(g, mri, p, x, y, z, f, v)
    {
        return Ok(());
    }
    mri_set_vox_val(g, err, mri, x, y, z, f, v, 0)?;
    Ok(())
}

/// `GCAMwritePositionsToMRI(gcam, NULL)`: a three-frame float volume of the morph's grid (the
/// atlas geometry, voxel sizes times the spacing) holding each node's current position (`x`, `y`,
/// `z`, each converted to `float`). At the node `(Gx, Gy, Gz)`, `voxel (<origx>, <origy>,
/// <origz>) --> (<x>, <y>, <z>)` (`%2.1f`) on standard output.
pub fn gcam_write_positions_to_mri(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    gcam: &Gcam,
) -> Result<Mri, Fatal> {
    let mut m = atlas_volume(g, out, err, gcam, 3)?;
    let plain = PlainVoxels::of(&m);
    for x in 0..m.vg.width {
        for y in 0..m.vg.height {
            for z in 0..m.vg.depth {
                let n = gcam.node(x, y, z);
                let (px, py, pz) = (n.x, n.y, n.z);
                put(g, err, &mut m, plain.as_ref(), x, y, z, 0, px as f32)?;
                put(g, err, &mut m, plain.as_ref(), x, y, z, 1, py as f32)?;
                put(g, err, &mut m, plain.as_ref(), x, y, z, 2, pz as f32)?;
                if x == g.gx && y == g.gy && z == g.gz {
                    let _ = writeln!(
                        out,
                        "voxel ({}, {}, {}) --> ({}, {}, {})",
                        fmt_f(n.origx, 2, 1),
                        fmt_f(n.origy, 2, 1),
                        fmt_f(n.origz, 2, 1),
                        fmt_f(px, 2, 1),
                        fmt_f(py, 2, 1),
                        fmt_f(pz, 2, 1)
                    );
                }
            }
        }
    }
    Ok(m)
}

/// `GCAMreadPositionsFromMRI(gcam, mri_pos)`: each node's current position from frames 0, 1 and
/// 2 of a volume of the morph's grid (`MRIgetVoxVal`, widened to `double`). A volume of another
/// extent (FreeSurfer samples it at the nodes' voxels) is not ported yet.
pub fn gcam_read_positions_from_mri(
    g: &mut Globals,
    err: &mut dyn Write,
    gcam: &mut Gcam,
    mri_pos: &Mri,
) -> Result<(), Fatal> {
    if (gcam.width, gcam.height, gcam.depth)
        != (mri_pos.vg.width, mri_pos.vg.height, mri_pos.vg.depth)
    {
        return not_ported(
            g,
            err,
            "GCAMreadPositionsFromMRI",
            "a position volume of another extent than the morph's",
        );
    }
    if let Some(fl) = Floats::new(mri_pos, 3) {
        // the columns of x on the run's threads, each node from its own voxel (relay 70; speed
        // only)
        let du = gcam.depth.max(0) as usize;
        let col = gcam.height.max(0) as usize * du;
        if col > 0 {
            let fl = &fl;
            parts_mut(g.threads, &mut gcam.nodes, col, |first, part| {
                for (k, n) in part.iter_mut().enumerate() {
                    let (x, r) = (((first + k) / col) as i32, (first + k) % col);
                    let (y, z) = ((r / du) as i32, (r % du) as i32);
                    n.x = f64::from(fl.get(x, y, z, 0));
                    n.y = f64::from(fl.get(x, y, z, 1));
                    n.z = f64::from(fl.get(x, y, z, 2));
                }
            });
        }
        return Ok(());
    }
    let rd = Reader::new(mri_pos);
    for x in 0..gcam.width {
        for y in 0..gcam.height {
            for z in 0..gcam.depth {
                let px = rd.get(g, err, x, y, z, 0)?;
                let py = rd.get(g, err, x, y, z, 1)?;
                let pz = rd.get(g, err, x, y, z, 2)?;
                let n = gcam.node_mut(x, y, z);
                n.x = f64::from(px);
                n.y = f64::from(py);
                n.z = f64::from(pz);
            }
        }
    }
    Ok(())
}

/// `GCAMreplaceWarpAtInvalidNodes(gcam, mri_warp, mri_warp_dst, mri_neg_atlas)`: a copy of the
/// warp (into `dst` when given, `MRIcopy`) in which each node that is invalid (area or position)
/// and lies in the dilated neighbourhood of the folds (`MRIdilate` of `mri_neg_atlas` above 0)
/// takes, per frame, the mean (in `double`, stored as `float`) of the warp over the valid nodes of
/// its 3 x 3 x 3 block cut to the grid; with no valid node there it keeps its value.
fn gcam_replace_warp_at_invalid_nodes(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    gcam: &Gcam,
    mri_warp: &Mri,
    dst: Option<Mri>,
    mri_neg_atlas: &Mri,
) -> Result<Mri, Fatal> {
    let Some(dilated) = fresh(mri_dilate(g, out, err, Pair::New(mri_neg_atlas))?) else {
        not_ported(
            g,
            err,
            "GCAMreplaceWarpAtInvalidNodes",
            "a failed MRIdilate",
        )?;
        unreachable!("not_ported ends the program");
    };
    let mut d = match dst {
        Some(mut d) => {
            mri_copy(g, out, err, mri_warp, Some(&mut d))?;
            d
        }
        None => match fresh(mri_copy(g, out, err, mri_warp, None)?) {
            Some(d) => d,
            None => {
                not_ported(g, err, "GCAMreplaceWarpAtInvalidNodes", "a failed MRIcopy")?;
                unreachable!("not_ported ends the program");
            }
        },
    };
    let (w, h, dp) = (mri_warp.vg.width, mri_warp.vg.height, mri_warp.vg.depth);
    let (rd_dilated, rd_warp, plain) = (
        Reader::new(&dilated),
        Reader::new(mri_warp),
        PlainVoxels::of(&d),
    );
    for x in 0..w {
        for y in 0..h {
            for z in 0..dp {
                if rd_dilated.get(g, err, x, y, z, 0)? <= 0.0 || gcam.node(x, y, z).invalid <= 0 {
                    continue;
                }
                let mut num = 0;
                let mut means = [0.0f64; 3];
                for xk in -1..=1 {
                    for yk in -1..=1 {
                        for zk in -1..=1 {
                            let (xi, yi, zi) = (x + xk, y + yk, z + zk);
                            if xi < 0 || yi < 0 || zi < 0 || xi >= w || yi >= h || zi >= dp {
                                continue;
                            }
                            if gcam.node(xi, yi, zi).invalid != 0 {
                                continue;
                            }
                            num += 1;
                            for (f, m) in means.iter_mut().enumerate() {
                                let v = rd_warp.get(g, err, xi, yi, zi, f as i32)?;
                                *m = sse::add64(*m, f64::from(v));
                            }
                        }
                    }
                }
                if num > 0 {
                    for (f, m) in means.iter().enumerate() {
                        let v = sse::div64(*m, f64::from(num)) as f32;
                        put(g, err, &mut d, plain.as_ref(), x, y, z, f as i32, v)?;
                    }
                }
            }
        }
    }
    Ok(d)
}

/// The folds' marks (`marks`) without those of the grid's six faces. FS-2465: a node there has no volume, but an
/// original one after an earlier morph (`-L`, `-X`), and FreeSurfer takes it for a fold in every round.
fn without_faces(
    g: &mut Globals,
    err: &mut dyn Write,
    gcam: &Gcam,
    marks: &mut Mri,
) -> Result<(), Fatal> {
    let (w, h, d) = (gcam.width, gcam.height, gcam.depth);
    let mut found = 0;
    for x in 0..w {
        for y in 0..h {
            let edge = x == 0 || y == 0 || x == w - 1 || y == h - 1;
            let step = if edge { 1 } else { (d - 1).max(1) as usize };
            for z in (0..d).step_by(step) {
                if mri_get_vox_val(g, err, marks, x, y, z, 0, 0)? > 0.0 {
                    found += 1;
                    if !g.notices.reproduce() {
                        mri_set_vox_val(g, err, marks, x, y, z, 0, 0.0, 0)?;
                    }
                }
            }
        }
    }
    if found > 0 {
        let how = if g.notices.reproduce() {
            "are taken for folds and drawn inwards, as in FreeSurfer"
        } else {
            "are left where they are (FreeSurfer takes them for folds and draws them inwards)"
        };
        g.notices.add(
            &FS_2465,
            format!(
                "the {found} nodes of the grid's faces, which have a volume in the earlier morph only, {how}"
            ),
        );
    }
    Ok(())
}

/// `GCAMremoveSingularitiesAndReadWarpFromMRI(gcam, mri_warp)`: the positions read from the warp
/// ([`gcam_read_positions_from_mri`]) and the metric properties computed; with folds left,
/// `iter 0, gcam->neg = <n>` on standard output, then rounds while folds remain (at most 1000
/// unless the last round removed some): the folded nodes written into a byte volume of the grid
/// (`GCAMwriteMRI(GCAM_NEG)`), dilated `nbhd` times (`nbhd` from the spacing minus 2, at least
/// 0); the invalid nodes near them given their valid neighbours' mean warp
/// ([`gcam_replace_warp_at_invalid_nodes`]); then each node in that neighbourhood, or with an
/// area below 0, takes the mean of the replaced warp over its 3 x 3 x 3 block cut to the grid
/// (`MRIvoxelMean`, per frame); the positions read back and the metric properties computed. With
/// `DIAG_SHOW`, `iter <i>, gcam->neg = <n>, nbhd=<b>` after each round. When five rounds in a row
/// bring the count no lower than the lowest so far, the neighbourhood grows by one (back to 1
/// past 15; `neg = <n>, increasing nbhd size to <b>` with `DIAG_SHOW`). At the end `after <i>
/// iterations, nbhd size=<b>, neg = <n>`.
pub fn gcam_remove_singularities_and_read_warp_from_mri(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    env: &Environment,
    gcam: &mut Gcam,
    mri_warp: &mut Mri,
) -> Result<(), Fatal> {
    const FUNC: &str = "GCAMremoveSingularitiesAndReadWarpFromMRI";
    let wsize = 3;
    gcam_read_positions_from_mri(g, err, gcam, mri_warp)?;
    gcam_compute_metric_properties(g, out, err, env, gcam)?;
    if gcam.neg == 0 {
        return Ok(());
    }
    let (w, h, d) = (mri_warp.vg.width, mri_warp.vg.height, mri_warp.vg.depth);
    let mut neg_atlas = mri_alloc(g, out, err, w, h, d, MRI_UCHAR)?;
    let s = gcam.spacing as f32;
    mri_set_resolution(
        g,
        out,
        err,
        &mut neg_atlas,
        sse::mul(gcam.atlas.xsize, s),
        sse::mul(gcam.atlas.ysize, s),
        sse::mul(gcam.atlas.zsize, s),
    )?;
    let max_iter = 1000;
    let max_noprogress = 5;
    let max_nbhd = 15.0f64;
    let mut iter = 0;
    let mut noprogress = 0;
    let mut min_neg = gcam.neg;
    let mut nbhd = (gcam.spacing - 2).max(0);
    let mut warp_tmp: Option<Mri> = None;
    let _ = writeln!(out, "iter {iter}, gcam->neg = {}", gcam.neg);
    loop {
        gcam_write_mri_into(g, err, gcam, &mut neg_atlas, GCAM_NEG)?;
        without_faces(g, err, gcam, &mut neg_atlas)?;
        for _ in 0..nbhd {
            mri_dilate(g, out, err, Pair::Same(&mut neg_atlas))?;
        }
        mri_copy_header(g, out, err, &neg_atlas, Some(mri_warp))?;
        let tmp = gcam_replace_warp_at_invalid_nodes(
            g,
            out,
            err,
            gcam,
            mri_warp,
            warp_tmp.take(),
            &neg_atlas,
        )?;
        mri_copy(g, out, err, &tmp, Some(mri_warp))?;
        let last_neg = gcam.neg;
        // FreeSurfer marks a node with an area below 0 in the byte volume (128) just before it
        // reads the node's mark: the mark is read only there (the next round writes every node's
        // again), so the port tests the area instead of storing it (relay 67, speed only)
        let rd_neg = Reader::new(&neg_atlas);
        let plain = PlainVoxels::of(mri_warp);
        for xp in 0..gcam.width {
            for yp in 0..gcam.height {
                for zp in 0..gcam.depth {
                    let n = gcam.node(xp, yp, zp);
                    let marked =
                        n.area1 < 0.0 || n.area2 < 0.0 || rd_neg.get(g, err, xp, yp, zp, 0)? > 0.0;
                    if marked {
                        for f in 0..3 {
                            let v = mri_voxel_mean(g, err, &tmp, xp, yp, zp, wsize, f)?;
                            put(g, err, mri_warp, plain.as_ref(), xp, yp, zp, f, v)?;
                        }
                    }
                }
            }
        }
        warp_tmp = Some(tmp);
        if g.gdiag & DIAG_WRITE != 0 && verbose_on(g) {
            not_ported(
                g,
                err,
                FUNC,
                "writing neg.mgz, neg.atlas.mgz and neg.orig.mgz",
            )?;
        }
        gcam_read_positions_from_mri(g, err, gcam, mri_warp)?;
        gcam_compute_metric_properties(g, out, err, env, gcam)?;
        if g.gdiag & DIAG_SHOW != 0 {
            let _ = writeln!(
                out,
                "iter {}, gcam->neg = {}, nbhd={nbhd}",
                iter + 1,
                gcam.neg
            );
        }
        if gcam.neg >= min_neg {
            let np = noprogress;
            noprogress += 1;
            if np >= max_noprogress {
                min_neg = gcam.neg + 1;
                nbhd += 1;
                if f64::from(nbhd) > max_nbhd {
                    nbhd = 1;
                }
                noprogress = 0;
                if g.gdiag & DIAG_SHOW != 0 {
                    let _ = writeln!(out, "neg = {}, increasing nbhd size to {nbhd}", gcam.neg);
                }
            }
        } else {
            noprogress = 0;
            min_neg = gcam.neg;
        }
        if gcam.neg <= 0 {
            break;
        }
        iter += 1;
        if !(iter < max_iter || gcam.neg < last_neg) {
            break;
        }
    }
    let _ = writeln!(
        out,
        "after {iter} iterations, nbhd size={nbhd}, neg = {}",
        gcam.neg
    );
    Ok(())
}

/// `GCAMremoveNegativeNodes(gcam, mri, parms)`: nothing without folds. Otherwise the positions
/// written to a volume ([`gcam_write_positions_to_mri`]) and the folds smoothed away from it
/// ([`gcam_remove_singularities_and_read_warp_from_mri`]). With folds still left, a descent on the
/// Jacobian term alone (every other weight 0, no averaging, `noneg` 0, time step 0.1, tolerance
/// 0.01): `starting rms=<r>, neg=<n>, removing folds in lattice....`, then steps (the gradient with
/// the input as its smoothed input, the time-step search, the step, the new RMS; the time step set
/// back to `orig_dt` after each) printing `iter <i>, dt=<dt>: new neg <n>, old_neg <o>, delta
/// <o - n>, rms=<r> (<pct>%)`, while folds remain, the RMS falls by more than the tolerance (in
/// percent) and fewer than 100 steps were taken. After more than ten steps in a row with one fold,
/// `neg @ (<x>, <y>, <z>): invalid = <i>, status = <s>, orig_area = <a0>, area = <a>` for the
/// last folded node found. The parameters are restored at the end. FS-1407: the time step set
/// back after each step is `orig_dt`, 0 in every registration of `mri_ca_register` but its last
/// (kept in both modes, with a notice).
#[allow(clippy::too_many_arguments)]
pub fn gcam_remove_negative_nodes(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    env: &Environment,
    gcam: &mut Gcam,
    gca: &Gca,
    mri: &Mri,
    parms: &mut GcamParms,
) -> Result<(), Fatal> {
    if gcam.neg <= 0 {
        return Ok(());
    }
    let saved = parms.clone();
    let orig_dt = parms.orig_dt;
    let mut warp = gcam_write_positions_to_mri(g, out, err, gcam)?;
    gcam_remove_singularities_and_read_warp_from_mri(g, out, err, env, gcam, &mut warp)?;
    drop(warp);
    if gcam.neg <= 0 {
        return Ok(());
    }
    parms.noneg = 0;
    parms.l_distance = 0.0;
    parms.l_log_likelihood = 0.0;
    parms.l_binary = 0.0;
    parms.l_multiscale = 0.0;
    parms.l_spring = 0.0;
    parms.l_area = 0.0;
    parms.l_elastic = 0.0;
    parms.l_smoothness = 0.0;
    parms.l_label = 0.0;
    parms.navgs = 0;
    parms.l_jacobian = 1.0;
    parms.dt = 0.1;
    parms.tol = 0.01;
    let mut rms = gcam_compute_rms(g, out, err, env, gcam, gca, mri, parms)?;
    let _ = writeln!(
        out,
        "starting rms={}, neg={}, removing folds in lattice....",
        fmt_f(rms, 2, 3),
        gcam.neg
    );
    let mut new_neg = gcam.neg;
    let (mut run, mut i) = (0, 0);
    loop {
        let old_neg = new_neg;
        gcam_compute_gradient(g, out, err, env, gcam, gca, mri, mri, parms)?;
        let min_dt = gcam_find_optimal_time_step(g, out, err, env, gcam, gca, parms, mri)?;
        parms.dt = min_dt;
        gcam_apply_gradient(g, out, gcam, parms);
        let last_rms = rms;
        rms = gcam_compute_rms(g, out, err, env, gcam, gca, mri, parms)?;
        // FS-1407: `orig_dt` is `parms->orig_dt`, 0 in every registration of mri_ca_register but
        // its last: the next step's search starts from 0 (kept in both modes)
        parms.dt = orig_dt;
        if orig_dt.abs() < 1e-15 {
            g.notices.add(
                &FS_1407,
                "the descent that removes the folds left after smoothing: its next step's time-step search starts from 0",
            );
        }
        new_neg = gcam.neg;
        let pct_change = sse::div64(sse::mul64(100.0, sse::sub64(last_rms, rms)), last_rms);
        i += 1;
        let _ = writeln!(
            out,
            "iter {i}, dt={}: new neg {new_neg}, old_neg {old_neg}, delta {}, rms={} ({}%)",
            fmt_f(min_dt, 2, 6),
            old_neg - new_neg,
            fmt_f(rms, 2, 3),
            fmt_f(pct_change, 2, 3)
        );
        if new_neg == 1 && old_neg == 1 {
            run += 1;
        } else {
            run = 0;
        }
        if run > 10 && new_neg == 1 && old_neg == 1 {
            let (x, y, z) = g.gcam_neg_node;
            let n = gcam.node(x, y, z);
            let _ = writeln!(
                out,
                "neg @ ({x}, {y}, {z}): invalid = {}, status = {}, orig_area = {}, area = {}",
                n.invalid,
                n.status,
                fmt_f(f64::from(n.orig_area), 0, 6),
                fmt_f(f64::from(n.area), 0, 6)
            );
        }
        if !(new_neg > 0 && pct_change > parms.tol && i < MAX_NEG_ITER) {
            break;
        }
    }
    *parms = saved;
    Ok(())
}
