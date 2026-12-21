// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The registration's diagnostic snapshots (`mri_ca_register -W <n>`, track A's relay 75): from
//! gcamorph.cpp `write_snapshot` (5070-5232) and `GCAMbuildMostLikelyVolume` (7308-7400).
//!
//! The image views (`MRIwriteImageViews`, `utils/mrimorph.cpp`) live in the atlas crate, above
//! this one: the program hands them in with the folder the files go to ([`DiagWrite`], held in
//! the parameters).

use std::io::Write;
use std::path::{Path, PathBuf};

use larmorx_core::defects::{FS_1363, FS_1422};
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::{self, ERROR_BADPARM, Fatal};
use larmorx_freesurfer_core::ret::Ret;
use larmorx_freesurfer_core::run::Environment;
use larmorx_freesurfer_core::utils::nint;
use larmorx_freesurfer_io::mriio::mri_write;
use larmorx_freesurfer_mri::mri::{
    MGZ_INTENT_UNKNOWN, MRI_FLOAT, MRI_SHORT, MRI_UCHAR, MRI_USHRT, Mri, use_vol_geom_to_mri,
};
use larmorx_freesurfer_mri::voxel::mri_set_vox_val;

use crate::gca::{Gca, gca_voxel_to_prior, voxel_to_prior_matrix};
use crate::gcam::{GCAM_POSITION_INVALID, Gcam, gcam_morph_field_from_atlas};
use crate::gcam_init::gc_of;
use crate::gcam_parms::GcamParms;
use crate::morph::gcam_morph_to_atlas;

/// A crash of the original, as the port's programs give it (128 + `SIGSEGV`).
const SEGFAULT: i32 = 139;

/// `MRIwriteImageViews(mri, base_name, target_size)` in the folder given: the atlas crate's.
pub type ViewsFn = fn(
    &mut Globals,
    &mut dyn Write,
    &mut dyn Write,
    Option<&Path>,
    &Mri,
    &str,
    i32,
) -> Result<i32, Fatal>;

/// What the snapshots of `DIAG_WRITE` need beyond the registration's parameters: the run's folder
/// (the files' relative names resolve there) and the image views' writer.
#[derive(Clone, Debug)]
pub struct DiagWrite {
    pub dir: Option<PathBuf>,
    pub views: ViewsFn,
}

impl PartialEq for DiagWrite {
    /// Two are equal when they write into the same folder (the writer is the program's one).
    fn eq(&self, o: &Self) -> bool {
        self.dir == o.dir
    }
}

/// The end of a path that needs code not ported yet: FreeSurfer's context and "not ported yet".
fn not_ported(g: &mut Globals, err: &mut dyn Write, func: &str, what: &str) -> Result<(), Fatal> {
    let msg = format!("{func}: {what} is not ported yet (larmorx)");
    log::error_exit(g, err, ERROR_BADPARM, &msg)
}

/// `GCAMbuildMostLikelyVolume(gcam, mri)` with the atlas `gca` (the morph's `gca`): `mri` (whose
/// extent must be the atlas's: `GCAMbuildMostLikelyVolume called with mri dimension being
/// different from M3D.`, the program ends) given the atlas's geometry (`useVolGeomToMRI`), then
/// each voxel (z slowest) whose prior point lies on the prior grid (`GCAvoxelToPrior`) and whose
/// node there is not position-invalid takes the node's class's means (0 without a class), one
/// per input frame: `nint` into bytes, shorts and unsigned shorts (C's narrowing), the `float`
/// itself into floats; another type is not supported (`GCAMbuildMostLikelyVolume: unsupported
/// image type <t>`, the volume left as it is). Voxels whose prior point falls outside the morph's
/// grid (a morph not on the prior grid: FreeSurfer reads past its nodes) are left as they are.
/// FS-1363: a volume of fewer frames than the inputs gets only its own frames (FreeSurfer writes
/// past them and crashes; reproduce: the crash, before any voxel).
pub fn gcam_build_most_likely_volume(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    gcam: &Gcam,
    gca: &Gca,
    mri: &mut Mri,
) -> Result<(), Fatal> {
    if mri.vg.width != gcam.atlas.width
        || mri.vg.height != gcam.atlas.height
        || mri.vg.depth != gcam.atlas.depth
    {
        log::error_exit(
            g,
            err,
            ERROR_BADPARM,
            "GCAMbuildMostLikelyVolume called with mri dimension being different from M3D.\n",
        )?;
    }
    let atlas = gcam.atlas.clone();
    use_vol_geom_to_mri(g, out, err, &atlas, &mut mri.vg)?;
    if !matches!(mri.mtype, MRI_SHORT | MRI_USHRT | MRI_UCHAR | MRI_FLOAT) {
        let msg = format!(
            "GCAMbuildMostLikelyVolume: unsupported image type {}",
            mri.mtype
        );
        log::error_printf(g, err, log::ERROR_UNSUPPORTED, &msg);
        return Ok(());
    }
    // FS-1363: a target of fewer frames than the inputs (main's float volume of one frame)
    let nframes = if gcam.ninputs > mri.nframes {
        g.notices.add(
            &FS_1363,
            format!(
                "-W: the most likely volume has {} frame(s) for {} inputs: FreeSurfer writes the others past it and crashes; larmorx writes the first {}",
                mri.nframes, gcam.ninputs, mri.nframes
            ),
        );
        if g.notices.reproduce() {
            return Err(Fatal::Exit(SEGFAULT));
        }
        mri.nframes
    } else {
        gcam.ninputs
    };
    let m = voxel_to_prior_matrix(gca, mri);
    let (w, h, d) = (mri.vg.width, mri.vg.height, mri.vg.depth);
    for z in 0..d {
        for y in 0..h {
            for x in 0..w {
                let (code, p) = gca_voxel_to_prior(g, gca, &m, [x, y, z]);
                if code != 0 {
                    continue;
                }
                if p[0] >= gcam.width || p[1] >= gcam.height || p[2] >= gcam.depth {
                    continue;
                }
                let n = gcam.node(p[0], p[1], p[2]);
                if n.invalid == GCAM_POSITION_INVALID {
                    continue;
                }
                for f in 0..nframes {
                    let val = match n.gc {
                        Some(r) => gc_of(gca, r).means.get(f as usize).copied().unwrap_or(0.0),
                        None => 0.0,
                    };
                    let v = match mri.mtype {
                        MRI_FLOAT => val,
                        MRI_UCHAR => f32::from(nint(g, f64::from(val)) as u8),
                        MRI_SHORT => f32::from(nint(g, f64::from(val)) as i16),
                        _ => f32::from(nint(g, f64::from(val)) as u16),
                    };
                    mri_set_vox_val(g, err, mri, x, y, z, f, v, 0)?;
                }
            }
        }
    }
    Ok(())
}

/// `write_snapshot(gcam, mri, parms, iter)`: the image (`parms->mri`, here `mri`) morphed to the
/// atlas (`GCAMmorphToAtlas` with the parameters' sample type; with `diag_morph_from_atlas` the
/// field `diag_volume` from the atlas, `GCAMmorphFieldFromAtlas`) written as
/// `<base>_<iter, 4 digits>.mgz` (`.mgh` with `DONT_COMPRESS`; `writing snapshot to <name>`); with
/// `GCAM_WRITE_MEAN` the trilinear morph (or the means' field) as `..._intensity.mgz` too; the
/// image views of the last one (`<view>_<base>_<iter>.tif`) unless morphing from the atlas without
/// `diag_write_snapshots`; the label samples of `GCAM_WRITE_SAMPLES` and `GCAM_WRITE_LABELS`
/// ([`write_label_samples`], relay 78).
#[allow(clippy::too_many_arguments)]
pub fn write_snapshot(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    env: &Environment,
    gcam: &mut Gcam,
    gca: &Gca,
    mri: &Mri,
    parms: &GcamParms,
    iter: i32,
) -> Result<(), Fatal> {
    let Some(diag) = parms.diag.clone() else {
        return not_ported(
            g,
            err,
            "write_snapshot",
            "a snapshot without the program's views",
        );
    };
    let dir = diag.dir.as_deref();
    if parms.diag_morph_from_atlas != 0 && parms.diag_mode_filter != 0 {
        not_ported(
            g,
            err,
            "write_snapshot",
            "GCAMmorphFieldFromAtlas's mode filter",
        )?;
    }
    let morph = |g: &mut Globals,
                 out: &mut dyn Write,
                 err: &mut dyn Write,
                 gcam: &mut Gcam,
                 which: i32,
                 sample_type: i32|
     -> Result<Option<Mri>, Fatal> {
        if parms.diag_morph_from_atlas != 0 {
            gcam_morph_field_from_atlas(g, out, err, env, dir, gcam, Some(gca), mri, which)
        } else {
            Ok(
                match gcam_morph_to_atlas(g, out, err, env, mri, gcam, None, -1, sample_type)? {
                    Ret::New(m) => Some(m),
                    Ret::Given | Ret::Null => None,
                },
            )
        }
    };
    let base_name = format!("{}_{:04}", parms.base_name, iter);
    let ext = if env.get("DONT_COMPRESS").is_some() {
        ".mgh"
    } else {
        ".mgz"
    };
    let mut morphed = morph(g, out, err, gcam, parms.diag_volume, parms.diag_sample_type)?;
    let fname = format!("{base_name}{ext}");
    let _ = writeln!(out, "writing snapshot to {fname}");
    if let Some(m) = morphed.as_mut() {
        mri_write(g, out, err, env, dir, m, &fname, None, MGZ_INTENT_UNKNOWN)?;
    }
    if env.get("GCAM_WRITE_MEAN").is_some() {
        morphed = morph(
            g,
            out,
            err,
            gcam,
            crate::gcam::GCAM_MEANS,
            larmorx_freesurfer_volume::sample::SAMPLE_TRILINEAR,
        )?;
        let fname = format!("{base_name}_intensity{ext}");
        let _ = writeln!(out, "writing snapshot to {fname}");
        if let Some(m) = morphed.as_mut() {
            mri_write(g, out, err, env, dir, m, &fname, None, MGZ_INTENT_UNKNOWN)?;
        }
    }
    if (parms.diag_morph_from_atlas == 0 || parms.diag_write_snapshots != 0)
        && let Some(m) = morphed.as_ref()
    {
        let size = g.image_size;
        (diag.views)(g, out, err, dir, m, &base_name, size)?;
    }
    let (samples, labels) = (
        env.get("GCAM_WRITE_SAMPLES").is_some(),
        env.get("GCAM_WRITE_LABELS").is_some(),
    );
    if samples || labels {
        write_label_samples(
            g, out, err, env, dir, gcam, mri, parms, iter, samples, labels,
        )?;
    }
    Ok(())
}

/// The snapshot's label samples (relay 78; gcamorph.cpp 5173-5230, FreeSurfer builds the volume at
/// every snapshot and writes it only with `GCAM_WRITE_SAMPLES` or `GCAM_WRITE_LABELS`): a clone of
/// the input (`MRIclone`: its type, frames and header, zeros) holding, at the voxel of each node's
/// rounded position (`nint`, through the index tables; invalid nodes skipped), the node's label as
/// a byte (`MRIvox`); with `GCAM_WRITE_SAMPLES` `writing samples to <base>_fsamples_<iter, 4
/// digits>.mgz....` and the volume written; with `GCAM_WRITE_LABELS` the volume cleared, then for
/// each valid node that ignores the likelihood (`GCAM_IGNORE_LIKELIHOOD` or
/// `GCAM_NEVER_USE_LIKELIHOOD`) the 3 x 3 x 3 voxels around it set to its label (`mriFillRegion`,
/// `MRIsetVoxVal`), `writing label samples to <base>_labels_<iter>.mgz....` and the volume
/// written. FS-1422: `MRIvox` writes a byte into the row of a volume whose voxels are not bytes
/// (byte `x` of row `(y, z)`): with an input of another type the label lands inside another voxel's
/// value; `reproduce` writes that byte, by default the label is the voxel's value.
#[allow(clippy::too_many_arguments)]
fn write_label_samples(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    env: &Environment,
    dir: Option<&Path>,
    gcam: &Gcam,
    mri: &Mri,
    parms: &GcamParms,
    iter: i32,
    samples: bool,
    labels: bool,
) -> Result<(), Fatal> {
    use crate::gcam_energy::{GCAM_IGNORE_LIKELIHOOD, GCAM_NEVER_USE_LIKELIHOOD};
    use larmorx_freesurfer_mri::mri::mri_sizeof;
    use larmorx_freesurfer_volume::arith::{mri_clear, mri_clone};
    let Ret::New(mut s) = mri_clone(g, out, err, mri, None)? else {
        unreachable!("MRIclone without a destination gives a new volume")
    };
    let (xt, yt, zt) = (
        s.xi.clone().expect("index tables"),
        s.yi.clone().expect("index tables"),
        s.zi.clone().expect("index tables"),
    );
    let byte = s.mtype == MRI_UCHAR;
    let size = mri_sizeof(s.mtype);
    let (vpr, vps) = (s.vox_per_row, s.vox_per_slice);
    let voxel = |g: &mut Globals, n: &crate::gcam::GcamNode| {
        let xv = Mri::index(&xt, nint(g, n.x));
        let yv = Mri::index(&yt, nint(g, n.y));
        let zv = Mri::index(&zt, nint(g, n.z));
        (xv, yv, zv)
    };
    let mut noted = false;
    for x in 0..gcam.width {
        for y in 0..gcam.height {
            for z in 0..gcam.depth {
                let n = gcam.node(x, y, z);
                if n.invalid == GCAM_POSITION_INVALID {
                    continue;
                }
                let (xv, yv, zv) = voxel(g, n);
                if byte || g.notices.reproduce() {
                    if !byte && !noted {
                        noted = true;
                        g.notices.add(
                            &FS_1422,
                            "write_snapshot: the label samples of an input whose voxels are not bytes: FreeSurfer writes each label as a byte inside the row's values".to_string(),
                        );
                    }
                    // `MRIvox(mri, x, y, z)`: byte x of row (y, z) of frame 0
                    let row = (zv as u64 * vps + yv as u64 * vpr) as usize * size;
                    s.chunk.as_mut().expect("voxels")[row + xv as usize] = n.label as u8;
                } else {
                    if !noted {
                        noted = true;
                        g.notices.add(
                            &FS_1422,
                            "write_snapshot: the label samples of an input whose voxels are not bytes: the labels as the voxels' values (FreeSurfer writes each as a byte inside the row's values)".to_string(),
                        );
                    }
                    mri_set_vox_val(g, err, &mut s, xv, yv, zv, 0, n.label as f32, 0)?;
                }
            }
        }
    }
    if samples {
        let fname = format!("{}_fsamples_{:04}.mgz", parms.base_name, iter);
        let _ = writeln!(out, "writing samples to {fname}....");
        mri_write(
            g,
            out,
            err,
            env,
            dir,
            &mut s,
            &fname,
            None,
            MGZ_INTENT_UNKNOWN,
        )?;
    }
    if labels {
        mri_clear(g, err, &mut s)?;
        for x in 0..gcam.width {
            for y in 0..gcam.height {
                for z in 0..gcam.depth {
                    let n = gcam.node(x, y, z);
                    if n.invalid == GCAM_POSITION_INVALID {
                        continue;
                    }
                    let (xv, yv, zv) = voxel(g, n);
                    if n.status & (GCAM_IGNORE_LIKELIHOOD | GCAM_NEVER_USE_LIKELIHOOD) != 0 {
                        crate::samples::mri_fill_region(
                            g,
                            err,
                            &mut s,
                            xv,
                            yv,
                            zv,
                            0,
                            n.label as f32,
                            1,
                        )?;
                    }
                }
            }
        }
        let fname = format!("{}_labels_{:04}.mgz", parms.base_name, iter);
        let _ = writeln!(out, "writing label samples to {fname}....");
        mri_write(
            g,
            out,
            err,
            env,
            dir,
            &mut s,
            &fname,
            None,
            MGZ_INTENT_UNKNOWN,
        )?;
    }
    Ok(())
}

/// A diagnostic target volume and its views: `name`'s image views (`<view>_<name>.tif`) and
/// `writing target volume to <file>...` with the volume written as `file` (both in the run's
/// folder, [`DiagWrite`]). With several frames the last one alone first (`<who>: extracting
/// <n>th frame`, `MRIcopyFrame`).
#[allow(clippy::too_many_arguments)]
pub fn write_target(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    env: &Environment,
    diag: &DiagWrite,
    mut mri: Mri,
    who: Option<&str>,
    name: &str,
    file: &str,
) -> Result<(), Fatal> {
    if let Some(who) = who
        && mri.nframes > 1
    {
        let _ = writeln!(out, "{who}: extracting {}th frame", mri.nframes - 1);
        let last = mri.nframes - 1;
        mri = larmorx_freesurfer_volume::arith::mri_copy_frame(
            g,
            out,
            err,
            larmorx_freesurfer_volume::arith::Pair::New(&mri),
            last,
            0,
        )?
        .into_new()
        .expect("a new frame");
    }
    let dir = diag.dir.as_deref();
    let size = g.image_size;
    (diag.views)(g, out, err, dir, &mri, name, size)?;
    let _ = writeln!(out, "writing target volume to {file}...");
    mri_write(
        g,
        out,
        err,
        env,
        dir,
        &mut mri,
        file,
        None,
        MGZ_INTENT_UNKNOWN,
    )?;
    Ok(())
}

/// `GCAMregister_pctLoop_saveBefore(gcam, mri, parms, level)` (`-W` with relabelling, at each
/// level but the first): morphing from the atlas, the input's views and volume as
/// `<base>_target` (`.mgz`); else a clone of the input holding the most likely atlas volume
/// ([`gcam_build_most_likely_volume`]: the input's extent must be the atlas's) as
/// `<base>_target<level>` (`gcamorph: extracting ...` for several frames).
#[allow(clippy::too_many_arguments)]
pub fn pct_loop_save_before(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    env: &Environment,
    gcam: &Gcam,
    gca: &Gca,
    mri: &Mri,
    parms: &GcamParms,
    level: i32,
) -> Result<(), Fatal> {
    let Some(diag) = parms.diag.clone() else {
        return not_ported(
            g,
            err,
            "GCAMregister_pctLoop_saveBefore",
            "a target volume without the program's views",
        );
    };
    let base = &parms.base_name;
    if parms.diag_morph_from_atlas != 0 {
        let m = larmorx_freesurfer_mri::copy::mri_copy(g, out, err, mri, None)?
            .into_new()
            .expect("a copy");
        let (name, file) = (format!("{base}_target"), format!("{base}_target.mgz"));
        return write_target(g, out, err, env, &diag, m, None, &name, &file);
    }
    let mut m = larmorx_freesurfer_volume::arith::mri_clone(g, out, err, mri, None)?
        .into_new()
        .expect("a clone");
    gcam_build_most_likely_volume(g, out, err, gcam, gca, &mut m)?;
    let (name, file) = (
        format!("{base}_target{level}"),
        format!("{base}_target{level}.mgz"),
    );
    write_target(g, out, err, env, &diag, m, Some("gcamorph"), &name, &file)
}

/// The gradient files of `-write_grad` (and of `DIAG_WRITE` with `DIAG_VERBOSE`): `writing
/// gradients to ...<prefix>d[xyz]<tag>_<i, 4 digits>.mgz`, then the morph's x, y and z gradients
/// (`GCAMwriteMRI`) as `<prefix>dx<tag>_<i>.mgz` and so on, in the run's folder. `gcamComputeGradient`
/// writes them before the smoothing (`<base>_` and `b`) and after it (`<base>_`, no tag),
/// `GCAMcomputeVentricleExpansionGradient` with no prefix and no tag.
#[allow(clippy::too_many_arguments)]
pub fn write_gradient_files(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    env: &Environment,
    gcam: &Gcam,
    parms: &GcamParms,
    prefix: &str,
    tag: &str,
    i: i32,
) -> Result<(), Fatal> {
    let Some(diag) = parms.diag.clone() else {
        return not_ported(
            g,
            err,
            "gcamComputeGradient",
            "gradient files without the program's folder",
        );
    };
    let dir = diag.dir.as_deref();
    let _ = writeln!(
        out,
        "writing gradients to ...{prefix}d[xyz]{tag}_{i:04}.mgz"
    );
    for (axis, which) in [
        ("x", crate::gcam::GCAM_X_GRAD),
        ("y", crate::gcam::GCAM_Y_GRAD),
        ("z", crate::gcam::GCAM_Z_GRAD),
    ] {
        let mut m = crate::gcam::gcam_write_mri(g, out, err, gcam, which)?;
        let name = format!("{prefix}d{axis}{tag}_{i:04}.mgz");
        mri_write(
            g,
            out,
            err,
            env,
            dir,
            &mut m,
            &name,
            None,
            MGZ_INTENT_UNKNOWN,
        )?;
    }
    Ok(())
}

/// `gcamComputeGradient`'s y gradient files (`-W` with `GCAM_YGRAD`, `GCAM_YGRAD_AFTER`): the y
/// gradient morphed from the atlas onto the image's grid (`GCAMmorphFieldFromAtlas`, which
/// rebuilds the morph's inverse) as `<base>_ygrad_<when>_<i, 4 digits>.mgz` (`writing <what> to
/// <name>...`).
#[allow(clippy::too_many_arguments)]
pub fn write_ygrad(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    env: &Environment,
    gcam: &mut Gcam,
    gca: &Gca,
    mri: &Mri,
    parms: &GcamParms,
    when: &str,
    what: &str,
    i: i32,
) -> Result<(), Fatal> {
    let Some(diag) = parms.diag.clone() else {
        return not_ported(
            g,
            err,
            "gcamComputeGradient",
            "gradient files without the program's folder",
        );
    };
    let dir = diag.dir.as_deref();
    let m = gcam_morph_field_from_atlas(
        g,
        out,
        err,
        env,
        dir,
        gcam,
        Some(gca),
        mri,
        crate::gcam::GCAM_Y_GRAD,
    )?;
    let name = format!("{}_ygrad_{when}_{i:04}.mgz", parms.base_name);
    let _ = writeln!(out, "writing {what} to {name}...");
    if let Some(mut m) = m {
        mri_write(
            g,
            out,
            err,
            env,
            dir,
            &mut m,
            &name,
            None,
            MGZ_INTENT_UNKNOWN,
        )?;
    }
    Ok(())
}
