// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! Neighbourhoods and labels of a volume (`utils/mri.cpp`, 3.1-37's piece b):
//! `MRIsmoothParcellation`, `MRIeraseBorderPlanes`, `MRImaxInNbhd`, `MRIcountNonzeroInNbhd`,
//! `MRIareNonzeroInNbhd`, `MRIfindNearestNonzeroLocation`, the label means
//! (`MRImeanInLabelMultispectral`, `MRImeanInLabel`, `MRImeanAndStdInLabel`,
//! `MRImeanInLabelInRegion`, `MRImaxInLabelInRegion`), `MRImakePositive`,
//! `MRImarkLabelBorderVoxels`, `MRIcomputeLabelNbhd`, `MRIlabelsInNbhd`, `MRIlabelsInPlanarNbhd`,
//! `MRIlabelBoundingBox`, `MRIcountThreshInNbhd`, `MRIfillBox`, `MRImaskZero`,
//! `MRIclipBrightWM` and `MRIvoxelsInLabelWithPartialVolumeEffects`.
//!
//! A neighbourhood `-whalf..=whalf` around a voxel goes through the volume's boundary index tables
//! (`mri->xi[x + k]`: the coordinate clamped to the volume); an index more than `MAX_INDEX` outside
//! reads past the tables (FS-323, an error). A voxel value converted to an integer label with
//! `(int)` truncates; beyond the `int` range and NaN FS-12's rule (x86-64's -2147483648 with
//! `reproduce`, clamped by default).
//!
//! Defects (`larmorx_core::defects`; the findings in `docs/findings/freesurfer-volume.md` §12):
//! - **FS-467** (memory): the parcellation smoothing counts each neighbour's label in an array
//!   indexed by the label: a negative label counts outside it; both modes count it in a bin of its
//!   own, noted.
//! - **FS-468**: the clipping of bright white matter stores each voxel through a byte (`BUFTYPE`):
//!   a value outside [0, 255] or NaN converts as x86-64 converts it (the low byte of the 32-bit
//!   truncation; -2147483648 for NaN and beyond the `int` range) with `reproduce`, clamped (NaN 0)
//!   by default.
//! - **FS-469** (memory), **FS-470** (crash), **FS-471** (crash): the partial-volume count of a
//!   label; see [`mri_voxels_in_label_with_partial_volume_effects`].

use std::collections::{BTreeMap, HashMap};
use std::io::Write;

use larmorx_core::defects::{FS_12, FS_467, FS_468, FS_469, FS_470, FS_471};
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::{
    self, ERROR_BADPARM, ERROR_NOMEMORY, ERROR_UNSUPPORTED, Fatal, NO_ERROR,
};
use larmorx_freesurfer_core::matrix::{MATRIX_REAL, Matrix, matrix_alloc};
use larmorx_freesurfer_core::ret::Ret;
use larmorx_freesurfer_core::sse::{add, add64, div, div64, mul, mul64, sqrt64, sub, sub64};
use larmorx_freesurfer_core::utils::nint;
use larmorx_freesurfer_mri::copy::mri_copy;
use larmorx_freesurfer_mri::mri::{
    MAX_INDEX, MRI_FLOAT, MRI_INT, MRI_SHORT, MRI_UCHAR, Mri, MriRegion,
};
use larmorx_freesurfer_mri::voxel::{mri_get_vox_val, mri_set_vox_val};

use crate::arith::{Pair, mri_clone, mri_val_range};
use crate::coords::{MRI_CORONAL, MRI_SAGITTAL};
use crate::deriv::{Axis, index};
use crate::resize::MRI_HORIZONTAL;
use crate::rows::{self, Num, need_voxels};

/// `WM_MIN_VAL` (`include/mri.h`).
pub const WM_MIN_VAL: i32 = 5;
/// `DEFAULT_DESIRED_WHITE_MATTER_VALUE` (`include/mrinorm.h`).
pub const DEFAULT_DESIRED_WHITE_MATTER_VALUE: i32 = 110;

/// `(int) x` of a voxel value (C's truncation); FS-12 beyond the `int` range and for NaN.
pub(crate) fn int_of(g: &mut Globals, what: &str, x: f64) -> i32 {
    if x.is_nan() || x >= 2147483648.0 || x <= -2147483649.0 {
        g.notices
            .add(&FS_12, format!("{what}: a value of {x} converted to int"));
        if g.notices.reproduce() {
            return i32::MIN;
        }
        return if x.is_nan() {
            0
        } else if x > 0.0 {
            i32::MAX
        } else {
            i32::MIN
        };
    }
    // inside the range: the conversion truncates (no library call for `trunc`: relay 61)
    x as i32
}

/// `MRIsmoothParcellation(mri, count)`: only for shorts (else the error `MRIsmoothParcellation():
/// only supported for shorts data`, `ERROR_UNSUPPORTED`, and `NULL`); a copy of the volume
/// (`MRIcopy`) in which every voxel not on the border takes, of its 26 neighbours' labels (frame
/// 0, the voxel itself not counted), the last in the order (x + 1, y + 1, z + 1), (x + 1, y + 1,
/// z), ..., (x - 1, y - 1, z - 1) that at least `count` of them carry; FS-467 for a negative label.
pub fn mri_smooth_parcellation(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    mri: &Mri,
    count: i32,
) -> Result<Option<Mri>, Fatal> {
    const WHAT: &str = "MRIsmoothParcellation";
    if mri.mtype != MRI_SHORT {
        log::error_printf(
            g,
            err,
            ERROR_UNSUPPORTED,
            "MRIsmoothParcellation(): only supported for shorts data",
        );
        return Ok(None);
    }
    let Some(mut mri2) = mri_copy(g, out, err, mri, None)?.into_new() else {
        log::error_printf(
            g,
            err,
            ERROR_NOMEMORY,
            "MRIsmoothParcellation(): error copying structre",
        );
        return Ok(None);
    };
    let (w, h, d) = (mri.vg.width, mri.vg.height, mri.vg.depth);
    if w > 2 && h > 2 && d > 2 {
        need_voxels(g, err, WHAT, mri)?;
    }
    let s = |g: &mut Globals, x: i32, y: i32, z: i32| match rows::read(
        g,
        WHAT,
        mri,
        i64::from(z),
        i64::from(y),
        i64::from(x),
        MRI_SHORT,
    ) {
        Num::I(v) => v as i16,
        Num::F(_) => 0,
    };
    let order: [(i32, i32, i32); 26] = {
        let mut v = [(0, 0, 0); 26];
        let mut n = 0;
        for di in [1, 0, -1] {
            for dj in [1, 0, -1] {
                for dk in [1, 0, -1] {
                    if (di, dj, dk) != (0, 0, 0) {
                        v[n] = (di, dj, dk);
                        n += 1;
                    }
                }
            }
        }
        v
    };
    for i in 1..w - 1 {
        for j in 1..h - 1 {
            for k in 1..d - 1 {
                let mut vals = [0i16; 26];
                for (c, &(di, dj, dk)) in order.iter().enumerate() {
                    vals[c] = s(g, i + di, j + dj, k + dk);
                }
                let mut counts: HashMap<i16, i32> = HashMap::new();
                for &v in &vals {
                    *counts.entry(v).or_insert(0) += 1;
                }
                if vals.iter().any(|&v| v < 0) {
                    g.notices.add(
                        &FS_467,
                        "the parcellation smoothing counts a negative label outside its array (counted in a bin of its own here)",
                    );
                }
                for &v in &vals {
                    if counts[&v] >= count {
                        rows::write(
                            g,
                            WHAT,
                            &mut mri2,
                            i64::from(k),
                            i64::from(j),
                            i64::from(i),
                            MRI_SHORT,
                            Num::I(i64::from(v)),
                        );
                    }
                }
            }
        }
    }
    Ok(Some(mri2))
}

/// `MRIeraseBorderPlanes(mri, border_size)`: every frame's voxels within `border_size` of each face
/// set to 0 (`MRIsetVoxVal`: the z faces, then x, then y); `NO_ERROR`.
pub fn mri_erase_border_planes(
    g: &mut Globals,
    err: &mut dyn Write,
    mri: &mut Mri,
    border: i32,
) -> Result<i32, Fatal> {
    let (w, h, d, nf) = (mri.vg.width, mri.vg.height, mri.vg.depth, mri.nframes);
    for f in 0..nf {
        for x in 0..w {
            for y in 0..h {
                for i in 0..border {
                    mri_set_vox_val(g, err, mri, x, y, i, f, 0.0, 0)?;
                    mri_set_vox_val(g, err, mri, x, y, d - i - 1, f, 0.0, 0)?;
                }
            }
        }
    }
    for f in 0..nf {
        for y in 0..h {
            for z in 0..d {
                for i in 0..border {
                    mri_set_vox_val(g, err, mri, i, y, z, f, 0.0, 0)?;
                    mri_set_vox_val(g, err, mri, w - i - 1, y, z, f, 0.0, 0)?;
                }
            }
        }
    }
    for f in 0..nf {
        for x in 0..w {
            for z in 0..d {
                for i in 0..border {
                    mri_set_vox_val(g, err, mri, x, i, z, f, 0.0, 0)?;
                    mri_set_vox_val(g, err, mri, x, h - i - 1, z, f, 0.0, 0)?;
                }
            }
        }
    }
    Ok(NO_ERROR)
}

/// A window's visitor: `true` stops the walk.
type Visit<'a> = dyn FnMut(&mut Globals, &mut dyn Write, i32, i32, i32) -> Result<bool, Fatal> + 'a;

/// Visits the window `-whalf..=whalf` around `(x, y, z)`, z outermost, then y, then x, each
/// coordinate through its index table; stops when `f` returns `true`.
#[allow(clippy::too_many_arguments)]
fn window(
    g: &mut Globals,
    err: &mut dyn Write,
    what: &str,
    mri: &Mri,
    whalf: i32,
    (x, y, z): (i32, i32, i32),
    f: &mut Visit,
) -> Result<(), Fatal> {
    for zk in -whalf..=whalf {
        let zi = index(g, err, what, mri, Axis::Z, z + zk)?;
        for yk in -whalf..=whalf {
            let yi = index(g, err, what, mri, Axis::Y, y + yk)?;
            for xk in -whalf..=whalf {
                let xi = index(g, err, what, mri, Axis::X, x + xk)?;
                if f(g, err, xi, yi, zi)? {
                    return Ok(());
                }
            }
        }
    }
    Ok(())
}

/// `MRImaxInNbhd(mri, wsize, x, y, z, frame)`: the largest voxel of the frame in the window of
/// half-width `(wsize - 1) / 2` (from -1e10, `double`; NaNs passed over), as `(int)` (FS-12 for
/// -1e10, an empty window).
#[allow(clippy::too_many_arguments)]
pub fn mri_max_in_nbhd(
    g: &mut Globals,
    err: &mut dyn Write,
    mri: &Mri,
    wsize: i32,
    x: i32,
    y: i32,
    z: i32,
    frame: i32,
) -> Result<i32, Fatal> {
    const WHAT: &str = "MRImaxInNbhd";
    let mut max_val = -1e10f64;
    window(
        g,
        err,
        WHAT,
        mri,
        (wsize - 1) / 2,
        (x, y, z),
        &mut |g, err, xi, yi, zi| {
            let v = f64::from(mri_get_vox_val(g, err, mri, xi, yi, zi, frame, 0)?);
            if v > max_val {
                max_val = v;
            }
            Ok(false)
        },
    )?;
    Ok(int_of(g, WHAT, max_val))
}

/// `MRIcountNonzeroInNbhd(mri, wsize, x, y, z)`: how many voxels of frame 0 in the window of
/// half-width `(wsize - 1) / 2` are above 0.
pub fn mri_count_nonzero_in_nbhd(
    g: &mut Globals,
    err: &mut dyn Write,
    mri: &Mri,
    wsize: i32,
    x: i32,
    y: i32,
    z: i32,
) -> Result<i32, Fatal> {
    mri_count_thresh_in_nbhd_as(g, err, "MRIcountNonzeroInNbhd", mri, wsize, (x, y, z), 0.0)
}

/// `MRIcountThreshInNbhd(mri, wsize, x, y, z, thresh)`: how many voxels of frame 0 in the window
/// of half-width `(wsize - 1) / 2` are above `thresh`.
#[allow(clippy::too_many_arguments)]
pub fn mri_count_thresh_in_nbhd(
    g: &mut Globals,
    err: &mut dyn Write,
    mri: &Mri,
    wsize: i32,
    x: i32,
    y: i32,
    z: i32,
    thresh: f32,
) -> Result<i32, Fatal> {
    mri_count_thresh_in_nbhd_as(
        g,
        err,
        "MRIcountThreshInNbhd",
        mri,
        wsize,
        (x, y, z),
        thresh,
    )
}

fn mri_count_thresh_in_nbhd_as(
    g: &mut Globals,
    err: &mut dyn Write,
    what: &str,
    mri: &Mri,
    wsize: i32,
    at: (i32, i32, i32),
    thresh: f32,
) -> Result<i32, Fatal> {
    let mut total = 0;
    window(
        g,
        err,
        what,
        mri,
        (wsize - 1) / 2,
        at,
        &mut |g, err, xi, yi, zi| {
            if mri_get_vox_val(g, err, mri, xi, yi, zi, 0, 0)? > thresh {
                total += 1;
            }
            Ok(false)
        },
    )?;
    Ok(total)
}

/// `MRIareNonzeroInNbhd(mri, wsize, x, y, z)`: 1 when a voxel of frame 0 in the window of
/// half-width `(wsize - 1) / 2` is above 0 (the window stops there), else 0.
pub fn mri_are_nonzero_in_nbhd(
    g: &mut Globals,
    err: &mut dyn Write,
    mri: &Mri,
    wsize: i32,
    x: i32,
    y: i32,
    z: i32,
) -> Result<i32, Fatal> {
    let mut found = 0;
    window(
        g,
        err,
        "MRIareNonzeroInNbhd",
        mri,
        (wsize - 1) / 2,
        (x, y, z),
        &mut |g, err, xi, yi, zi| {
            let hit = mri_get_vox_val(g, err, mri, xi, yi, zi, 0, 0)? > 0.0;
            if hit {
                found = 1;
            }
            Ok(hit)
        },
    )?;
    Ok(found)
}

/// `MRIfindNearestNonzeroLocation(mri, wsize, xr, yr, zr, &xv, &yv, &zv)`: the byte voxel
/// (`MRIvox`, frame 0) at `nint` of the point when above 0 (as a `float`); otherwise, of the
/// window's voxels above 0, the value of the first nearest to the point (`float` offsets
/// `index - coordinate`, `dist = sqrt(dx dx + dy dy + dz dz)` in `float`, below 100000), its place
/// into `place` when given; 0 when there is none.
#[allow(clippy::too_many_arguments)]
pub fn mri_find_nearest_nonzero_location(
    g: &mut Globals,
    err: &mut dyn Write,
    mri: &Mri,
    wsize: i32,
    xr: f64,
    yr: f64,
    zr: f64,
    mut place: Option<&mut (i32, i32, i32)>,
) -> Result<f32, Fatal> {
    const WHAT: &str = "MRIfindNearestNonzeroLocation";
    let (x, y, z) = (nint(g, xr), nint(g, yr), nint(g, zr));
    need_voxels(g, err, WHAT, mri)?;
    let vox = |g: &mut Globals, x: i32, y: i32, z: i32| {
        rows::read(
            g,
            WHAT,
            mri,
            i64::from(z),
            i64::from(y),
            i64::from(x),
            MRI_UCHAR,
        )
        .f()
    };
    let v0 = vox(g, x, y, z);
    if v0 > 0.0 {
        return Ok(v0);
    }
    let (mut min_dist, mut min_val) = (100000.0f32, 0.0f32);
    let whalf = (wsize - 1) / 2;
    for zk in -whalf..=whalf {
        let zi = index(g, err, WHAT, mri, Axis::Z, z + zk)?;
        let dz = sub64(f64::from(zi), zr) as f32;
        for yk in -whalf..=whalf {
            let yi = index(g, err, WHAT, mri, Axis::Y, y + yk)?;
            let dy = sub64(f64::from(yi), yr) as f32;
            for xk in -whalf..=whalf {
                let xi = index(g, err, WHAT, mri, Axis::X, x + xk)?;
                let dx = sub64(f64::from(xi), xr) as f32;
                let v = vox(g, xi, yi, zi);
                if v > 0.0 {
                    let s = add(add(mul(dx, dx), mul(dy, dy)), mul(dz, dz));
                    let dist = sqrt64(f64::from(s)) as f32;
                    if dist < min_dist {
                        if let Some(p) = place.as_deref_mut() {
                            *p = (xi, yi, zi);
                        }
                        min_dist = dist;
                        min_val = v;
                    }
                }
            }
        }
    }
    Ok(min_val)
}

/// The label of a voxel of frame 0 as the label means read it: `nint(MRIgetVoxVal(...))`.
fn label_at(
    g: &mut Globals,
    err: &mut dyn Write,
    labels: &Mri,
    x: i32,
    y: i32,
    z: i32,
) -> Result<i32, Fatal> {
    let v = mri_get_vox_val(g, err, labels, x, y, z, 0, 0)?;
    Ok(nint(g, f64::from(v)))
}

/// `MRImeanInLabelMultispectral(src, labeled, label)`: a vector of the source's frames, each the
/// mean (in `double`, rounded to `float`) of the frame's voxels whose label (`nint` of the labelled
/// volume's frame 0, at the source's places, x outermost) is `label`; 0 when there is none.
pub fn mri_mean_in_label_multispectral(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    src: &Mri,
    labeled: &Mri,
    label: i32,
) -> Result<Option<Matrix>, Fatal> {
    let Some(mut v) = matrix_alloc(g, out, err, src.nframes, 1, MATRIX_REAL)? else {
        return Ok(None);
    };
    for f in 0..src.nframes {
        let (mut nvox, mut mean) = (0i32, 0.0f64);
        for x in 0..src.vg.width {
            for y in 0..src.vg.height {
                for z in 0..src.vg.depth {
                    if label_at(g, err, labeled, x, y, z)? == label {
                        let val = mri_get_vox_val(g, err, src, x, y, z, f, 0)?;
                        // the value just read is the first operand (its NaN kept: FreeSurfer's order)
                        mean = add64(f64::from(val), mean);
                        nvox += 1;
                    }
                }
            }
        }
        if nvox == 0 {
            nvox = 1;
        }
        v.set_relt(f + 1, 1, div64(mean, f64::from(nvox)) as f32);
    }
    Ok(Some(v))
}

/// The voxels of a label in a box (`None`: the whole source): the sum of their values and of
/// their `float` squares in `double`, their count, their largest value (from 0, `double`).
struct InLabel {
    mean: f64,
    var: f64,
    nvox: i32,
    max: f64,
}

#[allow(clippy::too_many_arguments)]
fn in_label(
    g: &mut Globals,
    err: &mut dyn Write,
    src: &Mri,
    labeled: &Mri,
    label: i32,
    region: Option<(i32, i32, i32, i32)>,
) -> Result<InLabel, Fatal> {
    let mut r = InLabel {
        mean: 0.0,
        var: 0.0,
        nvox: 0,
        max: 0.0,
    };
    let (w, h, d) = (src.vg.width, src.vg.height, src.vg.depth);
    let range = |c: i32, n: i32| match region {
        Some((.., whalf)) => (c - whalf, c + whalf, n),
        None => (0, n - 1, n),
    };
    let (x0, y0, z0) = region.map_or((0, 0, 0), |(x, y, z, _)| (x, y, z));
    let (xa, xb, _) = range(x0, w);
    let (ya, yb, _) = range(y0, h);
    let (za, zb, _) = range(z0, d);
    for x in xa..=xb {
        if x < 0 || x >= w {
            continue;
        }
        for y in ya..=yb {
            if y < 0 || y >= h {
                continue;
            }
            for z in za..=zb {
                if z < 0 || z >= d {
                    continue;
                }
                if label_at(g, err, labeled, x, y, z)? == label {
                    let val = mri_get_vox_val(g, err, src, x, y, z, 0, 0)?;
                    // the value just read is the first operand (its NaN kept: FreeSurfer's order)
                    r.mean = add64(f64::from(val), r.mean);
                    r.var = add64(f64::from(mul(val, val)), r.var);
                    if f64::from(val) > r.max {
                        r.max = f64::from(val);
                    }
                    r.nvox += 1;
                }
            }
        }
    }
    if r.nvox == 0 {
        r.nvox = 1;
    }
    Ok(r)
}

/// `MRImeanInLabel(src, labeled, label)`: the mean (`double`) of frame 0's voxels whose label
/// (`nint` of the labelled volume) is `label` (x outermost); 0 when there is none.
pub fn mri_mean_in_label(
    g: &mut Globals,
    err: &mut dyn Write,
    src: &Mri,
    labeled: &Mri,
    label: i32,
) -> Result<f64, Fatal> {
    let r = in_label(g, err, src, labeled, label, None)?;
    Ok(div64(r.mean, f64::from(r.nvox)))
}

/// `MRImeanAndStdInLabel(src, labeled, label, &std)`: [`mri_mean_in_label`] and, when asked,
/// `sqrt(sum_sq / n - mean mean)` (the squares in `float`, summed in `double`).
pub fn mri_mean_and_std_in_label(
    g: &mut Globals,
    err: &mut dyn Write,
    src: &Mri,
    labeled: &Mri,
    label: i32,
    pstd: Option<&mut f64>,
) -> Result<f64, Fatal> {
    let r = in_label(g, err, src, labeled, label, None)?;
    let n = f64::from(r.nvox);
    let mean = div64(r.mean, n);
    if let Some(p) = pstd {
        *p = sqrt64(sub64(div64(r.var, n), mul64(mean, mean)));
    }
    Ok(mean)
}

/// `MRImeanInLabelInRegion(src, labeled, label, x0, y0, z0, whalf, &sigma)`: as
/// [`mri_mean_and_std_in_label`] over the box of half-width `whalf` around `(x0, y0, z0)` (its
/// voxels inside the source).
#[allow(clippy::too_many_arguments)]
pub fn mri_mean_in_label_in_region(
    g: &mut Globals,
    err: &mut dyn Write,
    src: &Mri,
    labeled: &Mri,
    label: i32,
    x0: i32,
    y0: i32,
    z0: i32,
    whalf: i32,
    psigma: Option<&mut f64>,
) -> Result<f64, Fatal> {
    let r = in_label(g, err, src, labeled, label, Some((x0, y0, z0, whalf)))?;
    let n = f64::from(r.nvox);
    let mean = div64(r.mean, n);
    if let Some(p) = psigma {
        *p = sqrt64(sub64(div64(r.var, n), mul64(mean, mean)));
    }
    Ok(mean)
}

/// `MRImaxInLabelInRegion(src, labeled, label, x0, y0, z0, whalf)`: the largest voxel of the label
/// in the box (from 0: a label whose voxels are all negative gives 0).
#[allow(clippy::too_many_arguments)]
pub fn mri_max_in_label_in_region(
    g: &mut Globals,
    err: &mut dyn Write,
    src: &Mri,
    labeled: &Mri,
    label: i32,
    x0: i32,
    y0: i32,
    z0: i32,
    whalf: i32,
) -> Result<f64, Fatal> {
    Ok(in_label(g, err, src, labeled, label, Some((x0, y0, z0, whalf)))?.max)
}

/// `MRImakePositive(src, dst)`: a copy of the source (`MRIcopy`, into `dst` when given); when its
/// smallest voxel (`MRIvalRange`) is negative, every voxel of every frame minus that minimum
/// (`float`), stored with `MRIsetVoxVal`.
pub fn mri_make_positive(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    src: &Mri,
    dst: Option<&mut Mri>,
) -> Result<Ret<Mri>, Fatal> {
    let (_, fmin, _) = mri_val_range(g, err, src)?;
    let mut fresh = None;
    let d: &mut Mri = match dst {
        Some(d) => {
            if mri_copy(g, out, err, src, Some(&mut *d))?.is_null() {
                return Ok(Ret::Null);
            }
            d
        }
        None => match mri_copy(g, out, err, src, None)? {
            Ret::New(m) => fresh.insert(m),
            _ => return Ok(Ret::Null),
        },
    };
    if fmin < 0.0 {
        for f in 0..d.nframes {
            for x in 0..d.vg.width {
                for y in 0..d.vg.height {
                    for z in 0..d.vg.depth {
                        let val = sub(mri_get_vox_val(g, err, src, x, y, z, f, 0)?, fmin);
                        mri_set_vox_val(g, err, d, x, y, z, f, val, 0)?;
                    }
                }
            }
        }
    }
    Ok(match fresh {
        Some(m) => Ret::New(m),
        None => Ret::Given,
    })
}

/// `MRImarkLabelBorderVoxels(src, dst, label, mark, six_connected)`: `mark` (frame 0, with
/// `MRIsetVoxVal`) at each voxel whose label (`(int)` of frame 0) is `label` and one of its 26
/// neighbours' (6 when `six_connected`; through the index tables) is not, or the other way round;
/// the destination a clone of the source when none is given (`MRIclone`).
#[allow(clippy::too_many_arguments)]
pub fn mri_mark_label_border_voxels(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    src: &Mri,
    dst: Option<&mut Mri>,
    label: i32,
    mark: i32,
    six_connected: bool,
) -> Result<Ret<Mri>, Fatal> {
    const WHAT: &str = "MRImarkLabelBorderVoxels";
    let mut fresh = None;
    let d: &mut Mri = match dst {
        Some(d) => d,
        None => match mri_clone(g, out, err, src, None)? {
            Ret::New(m) => fresh.insert(m),
            _ => return Ok(Ret::Null),
        },
    };
    for x in 0..src.vg.width {
        for y in 0..src.vg.height {
            for z in 0..src.vg.depth {
                let v = mri_get_vox_val(g, err, src, x, y, z, 0, 0)?;
                let this_label = int_of(g, WHAT, f64::from(v));
                let mut border = false;
                'x: for xk in -1..=1 {
                    let xi = index(g, err, WHAT, src, Axis::X, x + xk)?;
                    for yk in -1..=1 {
                        let yi = index(g, err, WHAT, src, Axis::Y, y + yk)?;
                        for zk in -1i32..=1 {
                            if six_connected && xk.abs() + yk.abs() + zk.abs() != 1 {
                                continue;
                            }
                            let zi = index(g, err, WHAT, src, Axis::Z, z + zk)?;
                            let v = mri_get_vox_val(g, err, src, xi, yi, zi, 0, 0)?;
                            let that_label = int_of(g, WHAT, f64::from(v));
                            if (this_label == label) != (that_label == label) {
                                border = true;
                                break 'x;
                            }
                        }
                    }
                }
                if border {
                    mri_set_vox_val(g, err, d, x, y, z, 0, mark as f32, 0)?;
                }
            }
        }
    }
    Ok(match fresh {
        Some(m) => Ret::New(m),
        None => Ret::Given,
    })
}

/// `MRIcomputeLabelNbhd(labels, vals, x, y, z, counts, means, whalf, max_labels)`: `counts` (and
/// `means`) zeroed, then over the window of half-width `whalf` (x outermost, through the index
/// tables) each label (`(int)` of frame 0) in `[0, max_labels)` counted and, with `vals`, its value
/// (frame 0) added to its mean in `float`; then each counted label's mean divided by its count.
/// `max_labels` is `counts.len()`; `vals` comes with the means it fills. `NO_ERROR`.
#[allow(clippy::too_many_arguments)]
pub fn mri_compute_label_nbhd(
    g: &mut Globals,
    err: &mut dyn Write,
    labels: &Mri,
    mut vals: Option<(&Mri, &mut [f32])>,
    x: i32,
    y: i32,
    z: i32,
    counts: &mut [i32],
    whalf: i32,
) -> Result<i32, Fatal> {
    const WHAT: &str = "MRIcomputeLabelNbhd";
    let max_labels = counts.len();
    counts.fill(0);
    if let Some((_, means)) = vals.as_mut() {
        let n = max_labels.min(means.len());
        means[..n].fill(0.0);
    }
    for xk in -whalf..=whalf {
        let xi = index(g, err, WHAT, labels, Axis::X, x + xk)?;
        for yk in -whalf..=whalf {
            let yi = index(g, err, WHAT, labels, Axis::Y, y + yk)?;
            for zk in -whalf..=whalf {
                let zi = index(g, err, WHAT, labels, Axis::Z, z + zk)?;
                let v = mri_get_vox_val(g, err, labels, xi, yi, zi, 0, 0)?;
                let label = int_of(g, WHAT, f64::from(v));
                if label < 0 || label as usize >= max_labels {
                    continue;
                }
                counts[label as usize] += 1;
                if let Some((m, means)) = vals.as_mut() {
                    let val = mri_get_vox_val(g, err, m, xi, yi, zi, 0, 0)?;
                    // the value just read is the first operand (its NaN kept: FreeSurfer's order)
                    means[label as usize] = add(val, means[label as usize]);
                }
            }
        }
    }
    if let Some((_, means)) = vals.as_mut() {
        for (l, &c) in counts.iter().enumerate() {
            if c > 0 {
                means[l] = div(means[l], c as f32);
            }
        }
    }
    Ok(NO_ERROR)
}

/// One window of `MRIcomputeLabelNbhd` kept sparse: the labels in `[0, max_labels)` it meets
/// (and `extra`, a label outside that range whose mean the caller needs: FS-469), in ascending
/// order, each with its count and its values' `float` sum in window order (`vals`). The same reads
/// as [`mri_compute_label_nbhd`] (and the extra label's values), without tables of `max_labels`.
#[allow(clippy::too_many_arguments)]
fn label_window(
    g: &mut Globals,
    err: &mut dyn Write,
    labels: &Mri,
    vals: Option<&Mri>,
    (x, y, z): (i32, i32, i32),
    whalf: i32,
    max_labels: i32,
    extra: Option<i32>,
    tables: Option<&mut WindowTables>,
) -> Result<BTreeMap<i32, (i32, f32)>, Fatal> {
    const WHAT: &str = "MRIcomputeLabelNbhd";
    if let Some(t) = tables
        && let Some(win) = t.window(labels, vals, (x, y, z), whalf, max_labels, extra)
    {
        return Ok(win);
    }
    let mut win: BTreeMap<i32, (i32, f32)> = BTreeMap::new();
    for xk in -whalf..=whalf {
        let xi = index(g, err, WHAT, labels, Axis::X, x + xk)?;
        for yk in -whalf..=whalf {
            let yi = index(g, err, WHAT, labels, Axis::Y, y + yk)?;
            for zk in -whalf..=whalf {
                let zi = index(g, err, WHAT, labels, Axis::Z, z + zk)?;
                let v = mri_get_vox_val(g, err, labels, xi, yi, zi, 0, 0)?;
                let label = int_of(g, WHAT, f64::from(v));
                if (label < 0 || label >= max_labels) && extra != Some(label) {
                    continue;
                }
                let e = win.entry(label).or_insert((0, 0.0));
                e.0 += 1;
                if let Some(m) = vals {
                    let val = mri_get_vox_val(g, err, m, xi, yi, zi, 0, 0)?;
                    e.1 = add(val, e.1);
                }
            }
        }
    }
    Ok(win)
}

/// Dense tables for [`label_window`] (relay 61 of track C): each label's count and `float` sum by
/// label, the labels a window met, and the extra label's (FS-469) apart. A window's voxels read
/// straight from the buffers where [`label_window`]'s calls could note nothing; its result the same
/// map, its sums in the same window order.
struct WindowTables {
    count: Vec<i32>,
    sum: Vec<f32>,
    touched: Vec<i32>,
}

impl WindowTables {
    /// Tables of `max_labels` entries, for 1 to 2^22 labels (`None` beyond: the map alone).
    fn new(max_labels: i32) -> Option<WindowTables> {
        (1..=1 << 22).contains(&max_labels).then(|| WindowTables {
            count: vec![0; max_labels as usize],
            sum: vec![0.0; max_labels as usize],
            touched: Vec::new(),
        })
    }

    /// [`label_window`]'s map from the buffers: `labels` (and `vals`, of the same extent) laid out
    /// as `MRIalloc` makes them ([`rows::plain_elems`]: `MRIgetVoxVal`'s values), each axis's
    /// window inside its index table (the clamped indices `index` gives, with no notice), every
    /// label a whole `int` (no `FS-12` notice). `None`, nothing changed, otherwise.
    fn window(
        &mut self,
        labels: &Mri,
        vals: Option<&Mri>,
        (x, y, z): (i32, i32, i32),
        whalf: i32,
        max_labels: i32,
        extra: Option<i32>,
    ) -> Option<BTreeMap<i32, (i32, f32)>> {
        if max_labels as usize != self.count.len() || whalf < 0 {
            return None;
        }
        let (ld, _) = rows::plain_elems(labels)?;
        let lty = labels.mtype;
        let (w, h, d) = (labels.vg.width, labels.vg.height, labels.vg.depth);
        let vd = match vals {
            Some(m) if (m.vg.width, m.vg.height, m.vg.depth) == (w, h, d) => {
                Some((rows::plain_elems(m)?.0, m.mtype))
            }
            Some(_) => return None,
            None => None,
        };
        let axis = |t: &Option<Vec<i32>>, n: i32, c: i32| -> Option<Vec<usize>> {
            let t = t.as_deref().unwrap_or(&[]);
            (c - whalf..=c + whalf)
                .map(|i| {
                    let k = i64::from(i) + i64::from(MAX_INDEX);
                    let ok = k >= 0
                        && k < t.len() as i64
                        && i64::from(i) < i64::from(n) + i64::from(MAX_INDEX);
                    if !ok {
                        return None;
                    }
                    let v = Mri::index(t, i);
                    (0..n).contains(&v).then_some(v as usize)
                })
                .collect()
        };
        let xs = axis(&labels.xi, w, x)?;
        let ys = axis(&labels.yi, h, y)?;
        let zs = axis(&labels.zi, d, z)?;
        let (wu, hu) = (w as usize, h as usize);
        let mut extra_slot = (0i32, 0.0f32);
        let mut whole = true;
        'all: for &xi in &xs {
            for &yi in &ys {
                for &zi in &zs {
                    let li = xi + wu * (yi + hu * zi);
                    let v = f64::from(rows::elem_f32(ld, li, lty));
                    if v.is_nan() || v >= 2147483648.0 || v <= -2147483649.0 {
                        whole = false;
                        break 'all;
                    }
                    let label = v.trunc() as i32;
                    let slot = if (0..max_labels).contains(&label) {
                        let l = label as usize;
                        if self.count[l] == 0 {
                            self.touched.push(label);
                        }
                        self.count[l] += 1;
                        &mut self.sum[l]
                    } else if extra == Some(label) {
                        extra_slot.0 += 1;
                        &mut extra_slot.1
                    } else {
                        continue;
                    };
                    if let Some((vdata, vty)) = vd {
                        // the value just read is the first operand (its NaN kept)
                        *slot = add(rows::elem_f32(vdata, li, vty), *slot);
                    }
                }
            }
        }
        let mut win = BTreeMap::new();
        for &l in &self.touched {
            let l = l as usize;
            if whole {
                win.insert(l as i32, (self.count[l], self.sum[l]));
            }
            self.count[l] = 0;
            self.sum[l] = 0.0;
        }
        self.touched.clear();
        if !whole {
            return None;
        }
        if let Some(e) = extra
            && extra_slot.0 > 0
        {
            win.insert(e, extra_slot);
        }
        Some(win)
    }
}

/// A label's mean in a window of [`label_window`] (`MRIcomputeLabelNbhd`'s `label_means`: the
/// sum divided by the count in `float`, 0 for a label the window does not hold).
fn window_mean(win: &BTreeMap<i32, (i32, f32)>, label: i32) -> f32 {
    match win.get(&label) {
        Some(&(c, s)) if c > 0 => div(s, c as f32),
        _ => 0.0,
    }
}

#[cfg(test)]
thread_local! {
    /// The tests' switch to the voxel loops alone (no prescan, no window tables).
    static SLOW: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Whether the tests asked for the voxel loops alone.
fn slow() -> bool {
    #[cfg(test)]
    if SLOW.with(|c| c.get()) {
        return true;
    }
    false
}

/// [`counted_voxels`] unless the tests asked for the voxel loops alone.
fn prescan(mri: &Mri, border: &Mri, segborder: bool, label: i32) -> Option<LoopOrder> {
    if slow() {
        return None;
    }
    counted_voxels(mri, border, segborder, label)
}

/// The voxels of `mri` whose label is `label` or that lie on the border (`border`'s frame 0 not 0;
/// with `segborder`, a voxel of another label only where one of `border`'s later frames holds
/// `label`), x outermost, then y, then z: the voxels
/// [`mri_voxels_in_label_with_partial_volume_effects`]' loop does not pass over, found straight
/// from the buffers in their order (relay 61 of track C) where both volumes are laid out as
/// `MRIalloc` makes them ([`rows::plain_elems`]), of one extent, and every value of `mri` and of
/// `border`'s frame 0 is a whole `int` (no `FS-12` notice): there the loop's reads of the voxels
/// it passes over note nothing. `None` otherwise (the loop then visits every voxel).
fn counted_voxels(mri: &Mri, border: &Mri, segborder: bool, label: i32) -> Option<LoopOrder> {
    let (bd, _) = rows::plain_elems(border)?;
    let (w, h, d) = (mri.vg.width, mri.vg.height, mri.vg.depth);
    if (border.vg.width, border.vg.height, border.vg.depth) != (w, h, d) {
        return None;
    }
    let bty = border.mtype;
    let nvox = border.vox_per_vol as usize;
    let frames = if segborder {
        border.nframes.max(1) as usize
    } else {
        1
    };
    let target = label as f32;
    in_loop_order(mri, |l, i| {
        let b = whole(rows::elem_f32(bd, i, bty))?;
        Some(
            l == label
                || (b != 0
                    && (!segborder
                        || (1..frames).any(|f| rows::elem_f32(bd, i + f * nvox, bty) == target))),
        )
    })
}

/// [`in_loop_order`] unless the tests asked for the voxel loops alone.
pub(crate) fn in_loop_order_unless_slow(
    seg: &Mri,
    keep: impl FnMut(i32, usize) -> Option<bool>,
) -> Option<LoopOrder> {
    if slow() {
        return None;
    }
    in_loop_order(seg, keep)
}

/// `(int)` of a voxel's value where it converts with no notice (`int_of`'s range).
fn whole(v: f32) -> Option<i32> {
    let x = f64::from(v);
    (!(x.is_nan() || x >= 2147483648.0 || x <= -2147483649.0)).then_some(x as i32)
}

/// The voxels of a segmentation's frame 0 that `keep(label, index)` keeps, in the order of loops
/// over x (outermost), then y, then z, found from its buffer in memory order (relay 61 of track
/// C): a segmentation laid out as `MRIalloc` makes it ([`rows::plain_elems`]) of fewer than 2^32
/// voxels, each a whole `int` (no `FS-12` notice) and `keep` answering for each; `None`
/// otherwise. The places are kept in 32 bits and sorted.
pub(crate) fn in_loop_order(
    seg: &Mri,
    mut keep: impl FnMut(i32, usize) -> Option<bool>,
) -> Option<LoopOrder> {
    let (sd, _) = rows::plain_elems(seg)?;
    let sty = seg.mtype;
    let (wu, hu, du) = (
        seg.vg.width as usize,
        seg.vg.height as usize,
        seg.vg.depth as usize,
    );
    u32::try_from(wu.checked_mul(hu)?.checked_mul(du)?).ok()?;
    let mut keys: Vec<u32> = Vec::new();
    for z in 0..du {
        for y in 0..hu {
            let row = wu * (y + hu * z);
            for x in 0..wu {
                let l = whole(rows::elem_f32(sd, row + x, sty))?;
                if keep(l, row + x)? {
                    keys.push(((x * hu + y) * du + z) as u32);
                }
            }
        }
    }
    keys.sort_unstable();
    Some(LoopOrder {
        keys: keys.into_iter(),
        hu: hu as u32,
        du: du as u32,
    })
}

/// The voxels [`in_loop_order`] found: `(x, y, z)` from each sorted place `(x h + y) d + z`.
pub(crate) struct LoopOrder {
    keys: std::vec::IntoIter<u32>,
    hu: u32,
    du: u32,
}

impl Iterator for LoopOrder {
    type Item = (i32, i32, i32);

    fn next(&mut self) -> Option<(i32, i32, i32)> {
        let k = self.keys.next()?;
        let (hu, du) = (self.hu, self.du);
        Some(((k / du / hu) as i32, (k / du % hu) as i32, (k % du) as i32))
    }
}

/// Linux's default stack (8 MiB): FreeSurfer's three tables of `maxlabels` entries (4 bytes each)
/// beyond it crash the program (FS-471).
const STACK_BYTES: i64 = 8 << 20;

/// `MRIvoxelsInLabelWithPartialVolumeEffects(mri, mri_vals, label, mri_mixing_coef,
/// mri_nbr_labels, maxlabels, segborder)`: the volume (`float`) of `label` in the segmentation
/// `mri` (frame 0, `(int)` labels), its border voxels weighted by their intensities in `vals`.
///
/// - `label >= maxlabels`: `ERROR: MRIvoxelsInLabelWithPartialVolumeEffects()` and ` label <l>
///   exceeds maximum label number <m>` on standard output, -100000.
/// - The border: `segborder` (frame 0 non-zero on a border, later frames the neighbours'
///   labels), or [`mri_mark_label_border_voxels`] of `label` (mark 1, 6 face neighbours).
/// - Each voxel (x outermost, then y, z) whose label is `label` or that lies on the border
///   counts; with `segborder`, a border voxel of another label only when one of its later frames
///   holds `label` (as a `float`). A counted voxel not on the border adds the voxel volume
///   (`xsize * ysize * zsize` in `float`). A border voxel: the labels' counts in its 3 x 3 x 3
///   window and their counts and mean intensities in its 15 x 15 x 15 window
///   ([`mri_compute_label_nbhd`], whalf 1 then 7); of the labels in `[0, maxlabels)` but its own
///   that the small window holds, in ascending order, the first of the largest wide count whose
///   mean lies strictly on the other side of the voxel's intensity from its own label's mean
///   (`(mean - val) * (own mean - val) < 0` in `float`) is the neighbour label. Neither the
///   voxel's label nor the neighbour's `label`: skipped. No neighbour label: the voxel volume
///   added, and with `mri_nbr_labels` the first label of the largest wide count (but its own) of
///   the small window written there (-1 for none) and 1 into `mri_mixing_coef` when given. Else
///   `pv = (val - nbr mean) / (own mean - nbr mean)` (`float`), at most 1, a negative one
///   skipped, `1 - pv` for a voxel of another label; `vox_vol * pv` added (`float`), `pv`
///   written into `mri_mixing_coef`, and into `mri_nbr_labels` the voxel's label when it is not
///   `label`, else the neighbour label. Writes go through `MRIsetVoxVal` (frame 0).
/// - FS-469: a border voxel's own label outside `[0, maxlabels)`: both modes use that label's
///   mean in its wide window (FreeSurfer reads memory), noted. FS-470: no `vals` at a border voxel
///   it weighs: an error (FreeSurfer crashes). FS-471: a negative `maxlabels` at the first counted
///   voxel on the border, or at the first counted voxel from -4 down: an error (FreeSurfer
///   crashes); with -1 to -3 a voxel off the border counts as usual (FreeSurfer finishes); tables
///   beyond the stack: counted all the same, noted.
///
/// FreeSurfer writes the border volume to `b.mgz` when `Gdiag` has `DIAG_WRITE` and verbose
/// output is on: a diagnostic this port does not write.
#[allow(clippy::too_many_arguments)]
pub fn mri_voxels_in_label_with_partial_volume_effects(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    mri: &Mri,
    vals: Option<&Mri>,
    label: i32,
    mut mixing: Option<&mut Mri>,
    mut nbr_labels: Option<&mut Mri>,
    maxlabels: i32,
    segborder: Option<&Mri>,
) -> Result<f32, Fatal> {
    const WHAT: &str = "MRIvoxelsInLabelWithPartialVolumeEffects";
    if label >= maxlabels {
        let _ = write!(
            out,
            "ERROR: MRIvoxelsInLabelWithPartialVolumeEffects()\n label {label} exceeds maximum label number {maxlabels}\n"
        );
        return Ok(-100000.0);
    }
    let vox_vol = mul(mul(mri.vg.xsize, mri.vg.ysize), mri.vg.zsize);
    let marked;
    let border_vol: &Mri = match segborder {
        Some(b) => b,
        None => {
            marked =
                mri_mark_label_border_voxels(g, out, err, mri, None, label, 1, true)?.unwrap_new();
            &marked
        }
    };
    let mut volume = 0.0f32;
    let mut stack_noted = false;
    let mut tables = WindowTables::new(maxlabels).filter(|_| !slow());
    // the voxels the loop does not pass over, in its order, found in the buffers' order (relay
    // 61 of track C); every voxel otherwise
    let order: Box<dyn Iterator<Item = (i32, i32, i32)>> =
        match prescan(mri, border_vol, segborder.is_some(), label) {
            Some(v) => Box::new(v),
            None => {
                let (w, h, d) = (mri.vg.width, mri.vg.height, mri.vg.depth);
                Box::new(
                    (0..w).flat_map(move |x| {
                        (0..h).flat_map(move |y| (0..d).map(move |z| (x, y, z)))
                    }),
                )
            }
        };
    for (x, y, z) in order {
        let v = mri_get_vox_val(g, err, mri, x, y, z, 0, 0)?;
        let vox_label = int_of(g, WHAT, f64::from(v));
        let b = mri_get_vox_val(g, err, border_vol, x, y, z, 0, 0)?;
        let border = int_of(g, WHAT, f64::from(b));
        if vox_label != label && border == 0 {
            continue;
        }
        if let Some(sb) = segborder
            && vox_label != label
            && border != 0
        {
            let mut ok = false;
            for f in 1..sb.nframes {
                if mri_get_vox_val(g, err, sb, x, y, z, f, 0)? == label as f32 {
                    ok = true;
                    break;
                }
            }
            if !ok {
                continue;
            }
        }
        // FreeSurfer's three tables of `maxlabels` entries on the stack, every voxel here:
        // a negative number ends the program at a voxel on the border (the neighbourhoods
        // clear the tables) and, from -4 down, at any voxel (the stack itself); -1 to -3
        // leave a voxel off the border counted as usual
        if maxlabels < 0 && (border != 0 || maxlabels <= -4) {
            g.notices.add(
                &FS_471,
                format!("{WHAT} sets aside tables of {maxlabels} labels (FreeSurfer ends here)"),
            );
            log::error_exit(
                g,
                err,
                ERROR_BADPARM,
                &format!(
                    "{WHAT}(): a negative maximum label number {maxlabels} (FreeSurfer crashes here)\n"
                ),
            )?;
            return Ok(volume);
        }
        if !stack_noted && 12 * i64::from(maxlabels) > STACK_BYTES {
            stack_noted = true;
            g.notices.add(
                        &FS_471,
                        format!(
                            "{WHAT} sets aside three tables of {maxlabels} labels on the stack, past Linux's default 8 MiB (FreeSurfer ends here); counted all the same"
                        ),
                    );
        }
        if border == 0 {
            volume = add(volume, vox_vol);
            continue;
        }
        let at = (x, y, z);
        let near = label_window(g, err, mri, vals, at, 1, maxlabels, None, tables.as_mut())?;
        let outside = vox_label < 0 || vox_label >= maxlabels;
        let wide = label_window(
            g,
            err,
            mri,
            vals,
            at,
            7,
            maxlabels,
            outside.then_some(vox_label),
            tables.as_mut(),
        )?;
        let Some(vm) = vals else {
            g.notices.add(
                        &FS_470,
                        format!("{WHAT} weighs a border voxel without an intensity volume (FreeSurfer ends here)"),
                    );
            log::error_exit(
                g,
                err,
                ERROR_BADPARM,
                &format!(
                    "{WHAT}(): no intensity volume for the border voxel ({x}, {y}, {z}) (FreeSurfer crashes here)\n"
                ),
            )?;
            return Ok(volume);
        };
        let val = mri_get_vox_val(g, err, vm, x, y, z, 0, 0)?;
        if outside {
            g.notices.add(
                        &FS_469,
                        format!(
                            "{WHAT}: the border voxel ({x}, {y}, {z}) of label {vox_label} (limit {maxlabels}) takes its label's mean in its window"
                        ),
                    );
        }
        let mean_label = window_mean(&wide, vox_label);
        let wide_count = |l: i32| wide.get(&l).map_or(0, |e| e.0);
        let mut nbr_label = -1;
        let mut max_count = 0;
        for &t in near.keys() {
            if t == vox_label {
                continue;
            }
            let c = wide_count(t);
            if c > max_count && mul(sub(window_mean(&wide, t), val), sub(mean_label, val)) < 0.0 {
                max_count = c;
                nbr_label = t;
            }
        }
        if vox_label != label && nbr_label != label {
            continue;
        }
        if max_count == 0 {
            volume = add(volume, vox_vol);
            if let Some(nl) = nbr_labels.as_deref_mut() {
                for &t in near.keys() {
                    if t == vox_label {
                        continue;
                    }
                    let c = wide_count(t);
                    if c > max_count {
                        max_count = c;
                        nbr_label = t;
                    }
                }
                mri_set_vox_val(g, err, nl, x, y, z, 0, nbr_label as f32, 0)?;
                if let Some(mx) = mixing.as_deref_mut() {
                    mri_set_vox_val(g, err, mx, x, y, z, 0, 1.0, 0)?;
                }
            }
        } else {
            let mean_nbr = window_mean(&wide, nbr_label);
            let mut pv = div(sub(val, mean_nbr), sub(mean_label, mean_nbr));
            if pv > 1.0 {
                pv = 1.0;
            }
            if pv < 0.0 {
                continue;
            }
            if vox_label != label {
                pv = sub(1.0, pv);
            }
            volume = add(mul(vox_vol, pv), volume);
            if let Some(mx) = mixing.as_deref_mut() {
                mri_set_vox_val(g, err, mx, x, y, z, 0, pv, 0)?;
            }
            if let Some(nl) = nbr_labels.as_deref_mut() {
                let l = if vox_label != label {
                    vox_label
                } else {
                    nbr_label
                };
                mri_set_vox_val(g, err, nl, x, y, z, 0, l as f32, 0)?;
            }
        }
    }
    Ok(volume)
}

/// `MRIlabelsInNbhd(mri, x, y, z, whalf, label)`: how many voxels of the window (z outermost,
/// through the index tables) carry `label` (`nint` of frame 0).
#[allow(clippy::too_many_arguments)]
pub fn mri_labels_in_nbhd(
    g: &mut Globals,
    err: &mut dyn Write,
    mri: &Mri,
    x: i32,
    y: i32,
    z: i32,
    whalf: i32,
    label: i32,
) -> Result<i32, Fatal> {
    let mut one = [0i32];
    if labels_in_nbhd_inside(mri, x, y, z, whalf, &[label], &mut one).is_some() {
        return Ok(one[0]);
    }
    let mut count = 0;
    window(
        g,
        err,
        "MRIlabelsInNbhd",
        mri,
        whalf,
        (x, y, z),
        &mut |g, err, xi, yi, zi| {
            if label_at(g, err, mri, xi, yi, zi)? == label {
                count += 1;
            }
            Ok(false)
        },
    )?;
    Ok(count)
}

/// Frame 0 of a byte, `int` or `float` volume read straight from its buffer as whole labels
/// (relay 66 of track C, for `MRIScortexLabel`'s windows and bounding boxes): the voxel at `x + y
/// vox_per_row + z vox_per_slice`, the place [`larmorx_freesurfer_mri::voxel::FrameReader`] and
/// `MRIgetVoxVal` read. A value within 2^24 of 0 gives its label as `nint` (`round`) or `(int)`
/// of its `float` would; [`IntFrame::get`] gives `None` beyond (or for a NaN), where the general
/// path's conversions and notices are needed.
struct IntFrame<'a> {
    data: &'a [u8],
    float: bool,
    size: usize,
    vpr: usize,
    vps: usize,
}

impl<'a> IntFrame<'a> {
    fn of(mri: &'a Mri) -> Option<IntFrame<'a>> {
        let size = match mri.mtype {
            MRI_UCHAR => 1usize,
            MRI_INT | MRI_FLOAT => 4,
            _ => return None,
        };
        mri.frame_reader(0)?;
        let (w, h, d) = (mri.vg.width, mri.vg.height, mri.vg.depth);
        if w < 1 || h < 1 || d < 1 {
            return None;
        }
        let vpr = usize::try_from(mri.vox_per_row).ok()?;
        let vps = usize::try_from(mri.vox_per_slice).ok()?;
        let last = (w as usize - 1)
            .checked_add((h as usize - 1).checked_mul(vpr)?)?
            .checked_add((d as usize - 1).checked_mul(vps)?)?;
        let end = last.checked_add(1)?.checked_mul(size)?;
        let data = mri.chunk.as_deref()?;
        if end > data.len() || end as u64 > mri.bytes_total {
            return None;
        }
        Some(IntFrame {
            data,
            float: mri.mtype == MRI_FLOAT,
            size,
            vpr,
            vps,
        })
    }

    /// The label at `(x, y, z)` (within the extent): `nint` (`round`) or `(int)` of the voxel's
    /// `float`; `None` beyond 2^24 or for a NaN.
    #[inline]
    fn get(&self, x: i32, y: i32, z: i32, round: bool) -> Option<i32> {
        let o = (x as usize + y as usize * self.vpr + z as usize * self.vps) * self.size;
        if self.float {
            let f = f32::from_le_bytes(self.data[o..o + 4].try_into().expect("4 bytes"));
            if f.is_nan() || f.abs() > 16_777_216.0 {
                return None;
            }
            let d = f64::from(f);
            return Some(if !round {
                d as i32
            } else if d < 0.0 {
                (d - 0.5) as i32
            } else {
                (d + 0.5) as i32
            });
        }
        let v = if self.size == 1 {
            i32::from(self.data[o])
        } else {
            i32::from_le_bytes(self.data[o..o + 4].try_into().expect("4 bytes"))
        };
        (-(1 << 24)..=(1 << 24)).contains(&v).then_some(v)
    }
}

/// The window's extent along one axis when it lies inside the volume and the index table is the
/// identity there.
fn inside_axis(c: i32, whalf: i32, n: i32, t: &Option<Vec<i32>>) -> Option<(i32, i32)> {
    let (lo, hi) = (c.checked_sub(whalf)?, c.checked_add(whalf)?);
    if whalf < 0 || lo < 0 || hi >= n {
        return None;
    }
    let t = t.as_deref()?;
    for i in lo..=hi {
        if t.get(usize::try_from(i.checked_add(MAX_INDEX)?).ok()?) != Some(&i) {
            return None;
        }
    }
    Some((lo, hi))
}

/// [`mri_labels_in_nbhd`] of each of `labels` for a window inside a byte or `int` volume, in one
/// pass ([`IntFrame`]); `None` where the general path is needed.
#[allow(clippy::too_many_arguments)]
fn labels_in_nbhd_inside(
    mri: &Mri,
    x: i32,
    y: i32,
    z: i32,
    whalf: i32,
    labels: &[i32],
    counts: &mut [i32],
) -> Option<()> {
    let (x0, x1) = inside_axis(x, whalf, mri.vg.width, &mri.xi)?;
    let (y0, y1) = inside_axis(y, whalf, mri.vg.height, &mri.yi)?;
    let (z0, z1) = inside_axis(z, whalf, mri.vg.depth, &mri.zi)?;
    let f = IntFrame::of(mri)?;
    counts.iter_mut().for_each(|c| *c = 0);
    for zi in z0..=z1 {
        for yi in y0..=y1 {
            for xi in x0..=x1 {
                let v = f.get(xi, yi, zi, true)?;
                for (k, &l) in labels.iter().enumerate() {
                    if v == l {
                        counts[k] += 1;
                    }
                }
            }
        }
    }
    Some(())
}

/// `MRIlabelsInNbhd(mri, x, y, z, whalf, label)` of each of `labels`, as separate calls in that
/// order would give them (one pass over a window inside a byte or `int` volume; relay 66 of
/// track C).
#[allow(clippy::too_many_arguments)]
pub fn mri_labels_in_nbhd_each(
    g: &mut Globals,
    err: &mut dyn Write,
    mri: &Mri,
    x: i32,
    y: i32,
    z: i32,
    whalf: i32,
    labels: &[i32],
) -> Result<Vec<i32>, Fatal> {
    let mut counts = vec![0i32; labels.len()];
    if labels_in_nbhd_inside(mri, x, y, z, whalf, labels, &mut counts).is_some() {
        return Ok(counts);
    }
    for (k, &l) in labels.iter().enumerate() {
        counts[k] = mri_labels_in_nbhd(g, err, mri, x, y, z, whalf, l)?;
    }
    Ok(counts)
}

/// `MRIlabelsInPlanarNbhd(mri, x, y, z, whalf, label, which)`: as [`mri_labels_in_nbhd`] in the
/// plane through the voxel: horizontal (x and z through the tables, y as given), sagittal (y and
/// z), coronal (x and y); another plane gives the error `MRIlabelsInPlanarNbhd: which=<w> not
/// supported yet` (`ERROR_UNSUPPORTED`) and 0.
#[allow(clippy::too_many_arguments)]
pub fn mri_labels_in_planar_nbhd(
    g: &mut Globals,
    err: &mut dyn Write,
    mri: &Mri,
    x: i32,
    y: i32,
    z: i32,
    whalf: i32,
    label: i32,
    which: i32,
) -> Result<i32, Fatal> {
    const WHAT: &str = "MRIlabelsInPlanarNbhd";
    let mut count = 0;
    let (outer, inner) = match which {
        MRI_HORIZONTAL => (Axis::Z, Axis::X),
        MRI_SAGITTAL => (Axis::Z, Axis::Y),
        MRI_CORONAL => (Axis::X, Axis::Y),
        _ => {
            log::error_printf(
                g,
                err,
                ERROR_UNSUPPORTED,
                &format!("MRIlabelsInPlanarNbhd: which={which} not supported yet"),
            );
            return Ok(0);
        }
    };
    let at = |a: Axis| match a {
        Axis::X => x,
        Axis::Y => y,
        Axis::Z => z,
    };
    for ok in -whalf..=whalf {
        let o = index(g, err, WHAT, mri, outer, at(outer) + ok)?;
        for ik in -whalf..=whalf {
            let i = index(g, err, WHAT, mri, inner, at(inner) + ik)?;
            let p = match which {
                MRI_HORIZONTAL => (i, y, o),
                MRI_SAGITTAL => (x, i, o),
                _ => (o, i, z),
            };
            if label_at(g, err, mri, p.0, p.1, p.2)? == label {
                count += 1;
            }
        }
    }
    Ok(count)
}

/// `MRIlabelBoundingBox(mri, label, region)`: the smallest box holding the voxels whose label
/// (`(int)` of frame 0) is `label`; none: the start at the volume's extent and the extents `-1 -
/// extent + 1` (32-bit). `NO_ERROR`.
pub fn mri_label_bounding_box(
    g: &mut Globals,
    err: &mut dyn Write,
    mri: &Mri,
    label: i32,
    region: &mut MriRegion,
) -> Result<i32, Fatal> {
    region.x = mri.vg.width;
    region.y = mri.vg.height;
    region.z = mri.vg.depth;
    if label_bounding_box_plain(mri, label, region).is_some() {
        return Ok(NO_ERROR);
    }
    region.x = mri.vg.width;
    region.y = mri.vg.height;
    region.z = mri.vg.depth;
    let (mut x1, mut y1, mut z1) = (-1, -1, -1);
    for x in 0..mri.vg.width {
        for y in 0..mri.vg.height {
            for z in 0..mri.vg.depth {
                let v = mri_get_vox_val(g, err, mri, x, y, z, 0, 0)?;
                if int_of(g, "MRIlabelBoundingBox", f64::from(v)) == label {
                    region.x = region.x.min(x);
                    region.y = region.y.min(y);
                    region.z = region.z.min(z);
                    x1 = x1.max(x);
                    y1 = y1.max(y);
                    z1 = z1.max(z);
                }
            }
        }
    }
    region.dx = x1.wrapping_sub(region.x).wrapping_add(1);
    region.dy = y1.wrapping_sub(region.y).wrapping_add(1);
    region.dz = z1.wrapping_sub(region.z).wrapping_add(1);
    Ok(NO_ERROR)
}

/// [`mri_label_bounding_box`] of a byte or `int` volume in memory order ([`IntFrame`]; the box
/// does not depend on the order); `None`, with `region` to be set again, where the general path
/// is needed (another type, or a value beyond 2^24).
fn label_bounding_box_plain(mri: &Mri, label: i32, region: &mut MriRegion) -> Option<()> {
    let f = IntFrame::of(mri)?;
    let (mut x1, mut y1, mut z1) = (-1, -1, -1);
    for z in 0..mri.vg.depth {
        for y in 0..mri.vg.height {
            for x in 0..mri.vg.width {
                if f.get(x, y, z, false)? == label {
                    region.x = region.x.min(x);
                    region.y = region.y.min(y);
                    region.z = region.z.min(z);
                    x1 = x1.max(x);
                    y1 = y1.max(y);
                    z1 = z1.max(z);
                }
            }
        }
    }
    region.dx = x1.wrapping_sub(region.x).wrapping_add(1);
    region.dy = y1.wrapping_sub(region.y).wrapping_add(1);
    region.dz = z1.wrapping_sub(region.z).wrapping_add(1);
    Some(())
}

/// `MRIfillBox(mri, box, fillval)`: frame 0's voxels of the box (cut to the volume; its end
/// `start + extent - 1` in 32-bit arithmetic) set to `fillval` (`MRIsetVoxVal`); `NO_ERROR`.
pub fn mri_fill_box(
    g: &mut Globals,
    err: &mut dyn Write,
    mri: &mut Mri,
    b: &MriRegion,
    fillval: f32,
) -> Result<i32, Fatal> {
    let end = |s: i32, d: i32| s.wrapping_add(d).wrapping_sub(1);
    let (xmin, xmax) = (b.x.max(0), (mri.vg.width - 1).min(end(b.x, b.dx)));
    let (ymin, ymax) = (b.y.max(0), (mri.vg.height - 1).min(end(b.y, b.dy)));
    let (zmin, zmax) = (b.z.max(0), (mri.vg.depth - 1).min(end(b.z, b.dz)));
    for x in xmin..=xmax {
        for y in ymin..=ymax {
            for z in zmin..=zmax {
                mri_set_vox_val(g, err, mri, x, y, z, 0, fillval, 0)?;
            }
        }
    }
    Ok(NO_ERROR)
}

/// `MRImaskZero(src, mask, dst)`: frame 0 of the destination (a clone of the source when none is
/// given) is the source's voxel where the mask's (frame 0) is above 0, else 0, over the source's
/// extent (`MRIgetVoxVal`, `MRIsetVoxVal`).
pub fn mri_mask_zero(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    p: Pair,
    mask: &Mri,
) -> Result<Ret<Mri>, Fatal> {
    /// The loop; `src` `None`: the destination is the source.
    fn run(
        g: &mut Globals,
        err: &mut dyn Write,
        src: Option<&Mri>,
        dst: &mut Mri,
        mask: &Mri,
    ) -> Result<(), Fatal> {
        let s = src.unwrap_or(dst);
        let (w, h, d) = (s.vg.width, s.vg.height, s.vg.depth);
        for x in 0..w {
            for y in 0..h {
                for z in 0..d {
                    let v = if mri_get_vox_val(g, err, mask, x, y, z, 0, 0)? > 0.0 {
                        mri_get_vox_val(g, err, src.unwrap_or(dst), x, y, z, 0, 0)?
                    } else {
                        0.0
                    };
                    mri_set_vox_val(g, err, dst, x, y, z, 0, v, 0)?;
                }
            }
        }
        Ok(())
    }
    match p {
        Pair::New(s) => match mri_clone(g, out, err, s, None)? {
            Ret::New(mut m) => {
                run(g, err, Some(s), &mut m, mask)?;
                Ok(Ret::New(m))
            }
            _ => Ok(Ret::Null),
        },
        Pair::Given(s, d) => {
            run(g, err, Some(s), d, mask)?;
            Ok(Ret::Given)
        }
        Pair::Same(d) => {
            run(g, err, None, d, mask)?;
            Ok(Ret::Given)
        }
    }
}

/// `(BUFTYPE)` of a voxel value: x86-64's low byte of the 32-bit truncation with `reproduce`
/// (-2147483648 for NaN and beyond `int`), clamped to [0, 255] (NaN 0) by default (FS-468).
fn to_buftype(g: &mut Globals, v: f32) -> u8 {
    let d = f64::from(v);
    if !d.is_nan() && (0.0..256.0).contains(&d) {
        return d as u8;
    }
    let x86 = if d.is_nan() || !(-2147483649.0..2147483648.0).contains(&d) {
        i32::MIN as u8
    } else {
        (d.trunc() as i32) as u8
    };
    let clamped = if d.is_nan() || d < 0.0 { 0 } else { 255 };
    if x86 != clamped {
        g.notices.add(
            &FS_468,
            format!("MRIclipBrightWM stores a value of {d} through a byte"),
        );
    }
    if g.notices.reproduce() { x86 } else { clamped }
}

/// `MRIclipBrightWM(T1, wm)`: each voxel of the T1 volume's frame 0 (its extent; `MRIgetVoxVal`,
/// stored as a byte, FS-468, then back with `MRIsetVoxVal`), lowered to 110 where the white-matter
/// volume's byte (`MRIvox`, row by row) is at least 5 and the value above 110; then
/// `MRIclipBrightWM(): nthresh=<n>, wmmin=5, clip=110 ` on standard output. `NO_ERROR`.
pub fn mri_clip_bright_wm(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    t1: &mut Mri,
    wm: &Mri,
) -> Result<i32, Fatal> {
    const WHAT: &str = "MRIclipBrightWM";
    let (w, h, d) = (t1.vg.width, t1.vg.height, t1.vg.depth);
    let mut n = 0;
    for z in 0..d {
        for y in 0..h {
            need_voxels(g, err, WHAT, wm)?;
            rows::touch(g, WHAT, wm, i64::from(z), i64::from(y));
            for x in 0..w {
                let v = mri_get_vox_val(g, err, t1, x, y, z, 0, 0)?;
                let mut val = to_buftype(g, v);
                let wmv = match rows::read(
                    g,
                    WHAT,
                    wm,
                    i64::from(z),
                    i64::from(y),
                    i64::from(x),
                    MRI_UCHAR,
                ) {
                    Num::I(b) => b,
                    Num::F(_) => 0,
                };
                if wmv >= i64::from(WM_MIN_VAL)
                    && i32::from(val) > DEFAULT_DESIRED_WHITE_MATTER_VALUE
                {
                    n += 1;
                    val = DEFAULT_DESIRED_WHITE_MATTER_VALUE as u8;
                }
                mri_set_vox_val(g, err, t1, x, y, z, 0, f32::from(val), 0)?;
            }
        }
    }
    let _ = writeln!(
        out,
        "MRIclipBrightWM(): nthresh={n}, wmmin={WM_MIN_VAL}, clip={DEFAULT_DESIRED_WHITE_MATTER_VALUE} "
    );
    Ok(NO_ERROR)
}

#[cfg(test)]
mod tests {
    use super::*;
    use larmorx_core::defects::UpstreamDefects;
    use larmorx_freesurfer_mri::mri::{MRI_FLOAT, mri_alloc_sequence};

    /// [`WindowTables`] give [`label_window`]'s maps, notices and messages: label volumes of
    /// bytes, shorts and `float`s (fractions, negative labels, labels past the limit, the extra
    /// label, and in some volumes NaNs, built from their bits, and values beyond the `int` range:
    /// the voxel loop then), intensity volumes and none, windows of half-widths 1 and 7 inside,
    /// across the edges and centred outside the volume, both modes, the tables reused from window
    /// to window (relay 61).
    #[test]
    fn the_window_tables_give_the_maps() {
        let mut seed = 0x6c77_696eu64;
        let mut next = move || {
            seed = seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            seed >> 33
        };
        let (mut cases, mut fast) = (0, 0);
        for mode in [UpstreamDefects::Fix, UpstreamDefects::Reproduce] {
            for (ty, odd) in [
                (MRI_UCHAR, false),
                (MRI_SHORT, false),
                (MRI_FLOAT, false),
                (MRI_FLOAT, true),
            ] {
                let mut g = Globals::new(mode);
                let (mut o, mut e) = (Vec::new(), Vec::new());
                let (w, h, d) = (17, 16, 15);
                let mut lab = mri_alloc_sequence(&mut g, &mut o, &mut e, w, h, d, ty, 1).unwrap();
                let mut val =
                    mri_alloc_sequence(&mut g, &mut o, &mut e, w, h, d, MRI_FLOAT, 1).unwrap();
                let n = (w * h * d) as usize;
                for i in 0..n {
                    let r = next();
                    let l = (r % 9) as i32 - 1 + if r % 13 == 0 { 40 } else { 0 };
                    let c = lab.chunk.as_mut().unwrap();
                    match ty {
                        MRI_UCHAR => c[i] = l.max(0) as u8,
                        MRI_SHORT => c[2 * i..2 * i + 2].copy_from_slice(&(l as i16).to_le_bytes()),
                        _ => {
                            let f = if odd && r % 97 == 0 {
                                f32::from_bits(0x7fc0_0000 | (r as u32 & 0xff))
                            } else if odd && r % 89 == 0 {
                                3.0e9
                            } else {
                                l as f32 + (r % 4) as f32 * 0.25
                            };
                            c[4 * i..4 * i + 4].copy_from_slice(&f.to_le_bytes());
                        }
                    }
                    let v = (next() % 100_000) as f32 / 7.0;
                    val.chunk.as_mut().unwrap()[4 * i..4 * i + 4].copy_from_slice(&v.to_le_bytes());
                }
                let mut tables = WindowTables::new(8);
                for k in 0..120 {
                    let at = (
                        (next() % 23) as i32 - 3,
                        (next() % 22) as i32 - 3,
                        (next() % 21) as i32 - 3,
                    );
                    let whalf = if k % 3 == 0 { 1 } else { 7 };
                    let extra = if k % 4 == 0 {
                        Some(40 + (k % 9) - 1)
                    } else {
                        None
                    };
                    let vals = if k % 5 == 0 { None } else { Some(&val) };
                    let run = |t: Option<&mut WindowTables>| {
                        let mut g = Globals::new(mode);
                        let mut e = Vec::new();
                        let r = label_window(&mut g, &mut e, &lab, vals, at, whalf, 8, extra, t);
                        let r = r.ok().map(|m| {
                            m.into_iter()
                                .map(|(l, (c, s))| (l, c, s.to_bits()))
                                .collect::<Vec<_>>()
                        });
                        (r, e, g.notices.as_slice().to_vec())
                    };
                    let slow = run(None);
                    let quick = run(tables.as_mut());
                    assert_eq!(
                        slow, quick,
                        "{mode:?}, type {ty}, odd {odd}, case {k}: {at:?}"
                    );
                    cases += 1;
                    if let Some(t) = tables.as_mut() {
                        fast += usize::from(t.window(&lab, vals, at, whalf, 8, extra).is_some());
                    }
                }
            }
        }
        assert_eq!(cases, 960);
        assert!(fast > 300, "{fast} windows from the tables");
    }

    /// The prescan ([`counted_voxels`]) and the window tables give the voxel loops' volume, mixing
    /// coefficients, neighbour labels, messages and notices: segmentations of bytes, shorts and
    /// `float`s (in some a NaN or a label beyond the `int` range: the loops then), each label with
    /// and without a given border volume (frames of neighbour labels), labels past the limit
    /// (FS-469), both modes (relay 61).
    #[test]
    fn the_prescan_gives_the_loops_volume() {
        let mut seed = 0x7076_6f6cu64;
        let mut next = move || {
            seed = seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            seed >> 33
        };
        let (w, h, d) = (10, 9, 8);
        let n = (w * h * d) as usize;
        let mut cases = 0;
        for mode in [UpstreamDefects::Fix, UpstreamDefects::Reproduce] {
            for (ty, odd) in [
                (MRI_UCHAR, false),
                (MRI_SHORT, false),
                (MRI_FLOAT, false),
                (MRI_FLOAT, true),
            ] {
                let mut g = Globals::new(mode);
                let (mut o, mut e) = (Vec::new(), Vec::new());
                let mut seg = mri_alloc_sequence(&mut g, &mut o, &mut e, w, h, d, ty, 1).unwrap();
                let mut val =
                    mri_alloc_sequence(&mut g, &mut o, &mut e, w, h, d, MRI_FLOAT, 1).unwrap();
                let mut sb =
                    mri_alloc_sequence(&mut g, &mut o, &mut e, w, h, d, MRI_UCHAR, 3).unwrap();
                for i in 0..n {
                    // blobs of labels 1 to 4 (a few 7s: past the limit of 6)
                    let (x, y, z) = (
                        i % w as usize,
                        i / w as usize % h as usize,
                        i / (w * h) as usize,
                    );
                    let mut l = 1 + (x / 5 + y / 4 + z / 5) % 4;
                    if next() % 41 == 0 {
                        l = 7;
                    }
                    let c = seg.chunk.as_mut().unwrap();
                    match ty {
                        MRI_UCHAR => c[i] = l as u8,
                        MRI_SHORT => c[2 * i..2 * i + 2].copy_from_slice(&(l as i16).to_le_bytes()),
                        _ => {
                            let f = if odd && i == n / 2 {
                                f32::from_bits(0x7fc0_0007)
                            } else {
                                l as f32
                            };
                            c[4 * i..4 * i + 4].copy_from_slice(&f.to_le_bytes());
                        }
                    }
                    let v = 40.0 * l as f32 + (next() % 300) as f32 / 10.0;
                    val.chunk.as_mut().unwrap()[4 * i..4 * i + 4].copy_from_slice(&v.to_le_bytes());
                    let b = sb.chunk.as_mut().unwrap();
                    b[i] = u8::from(next() % 5 == 0);
                    b[n + i] = (next() % 5) as u8;
                    b[2 * n + i] = (next() % 5) as u8;
                }
                for label in [2, 7] {
                    for given in [false, true] {
                        let run = |slow: bool| {
                            SLOW.with(|c| c.set(slow));
                            let mut g = Globals::new(mode);
                            let (mut o, mut e) = (Vec::new(), Vec::new());
                            let mut mix =
                                mri_alloc_sequence(&mut g, &mut o, &mut e, w, h, d, MRI_FLOAT, 1)
                                    .unwrap();
                            let mut nbr =
                                mri_alloc_sequence(&mut g, &mut o, &mut e, w, h, d, MRI_FLOAT, 1)
                                    .unwrap();
                            let r = mri_voxels_in_label_with_partial_volume_effects(
                                &mut g,
                                &mut o,
                                &mut e,
                                &seg,
                                Some(&val),
                                label,
                                Some(&mut mix),
                                Some(&mut nbr),
                                if label == 7 { 8 } else { 6 },
                                given.then_some(&sb),
                            );
                            SLOW.with(|c| c.set(false));
                            (
                                r.ok().map(f32::to_bits),
                                mix.chunk,
                                nbr.chunk,
                                o,
                                e,
                                g.notices.as_slice().to_vec(),
                            )
                        };
                        assert_eq!(
                            run(true),
                            run(false),
                            "{mode:?}, type {ty}, odd {odd}, label {label}, given {given}"
                        );
                        cases += 1;
                        // MRIsegStats's scan of the same segmentation (relay 61)
                        let stats = |slow: bool| {
                            SLOW.with(|c| c.set(slow));
                            let mut g = Globals::new(mode);
                            let mut e = Vec::new();
                            let r =
                                crate::segs::mri_seg_stats(&mut g, &mut e, &seg, label, &val, 0);
                            SLOW.with(|c| c.set(false));
                            (format!("{:?}", r.ok()), e, g.notices.as_slice().to_vec())
                        };
                        assert_eq!(
                            stats(true),
                            stats(false),
                            "{mode:?}, type {ty}, odd {odd}, label {label}: MRIsegStats"
                        );
                    }
                }
            }
        }
        assert_eq!(cases, 32);
    }
}
