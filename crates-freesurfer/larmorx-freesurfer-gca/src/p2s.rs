// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The atlas's prior points to the image through a program's transform, a voxel-to-voxel linear
//! transform or a morph (track D's relay 64: `mri_ca_normalize` with a `.m3z`): FreeSurfer 8.2.0's
//! `GCApriorToSourceVoxelFloat` and `GCApriorToSourceVoxel` (`utils/gca.cpp` 1236-1460). A linear
//! transform maps a prior point by the prior-to-source matrix
//! ([`crate::samples::prior_to_source_matrix`]); a morph maps it to the atlas's template volume
//! (`GCApriorToVoxelReal(gca, gca->mri_tal__, ...)`: the prior-to-template matrix through
//! `TransformWithMatrix`), passes that point to `TransformSampleInverse` as `int`s (C's conversion,
//! truncation toward zero) and takes the position of the morph's node nearest to it (the point
//! divided by the spacing in `int`, clamped into the grid), the node's validity ignored
//! (`GCApriorToSourceVoxelFloat` drops `TransformSampleInverse`'s code); the code is then
//! `ERROR_BADPARM` when the position lies outside `[0, extent - 1]` on an axis (compared as
//! `float`), and the voxel each coordinate rounded with `nint`.

use std::io::Write;
use std::path::Path;

use larmorx_freesurfer_core::cstd::double_to_int_x86;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::{ERROR_BADPARM, Fatal, NO_ERROR};
use larmorx_freesurfer_core::matrix::Matrix;
use larmorx_freesurfer_core::run::Environment;
use larmorx_freesurfer_core::utils::nint;
use larmorx_freesurfer_mri::mri::Mri;

use crate::gcam::Gcam;
use crate::samples::{gca_prior_to_source_voxel, prior_to_source_voxel_float};
use crate::transform::{Transform, transform_sample_inverse};

/// How a transform maps the atlas's prior points to the image's voxels.
pub enum PriorToSource<'a> {
    /// A voxel-to-voxel linear transform: the prior-to-source matrix's rows.
    Rows([[f32; 4]; 4]),
    /// A morph, with the atlas's prior-to-template matrix (`p2t`).
    Morph { gcam: &'a Gcam, p2t: &'a Matrix },
}

impl PriorToSource<'_> {
    /// `GCApriorToSourceVoxelFloat(gca, mri, transform, xp, yp, zp, ...)`: the code and the point
    /// (a morph's code is always `NO_ERROR`).
    pub fn voxel_float(&self, mri: &Mri, p: [i32; 3]) -> (i32, [f32; 3]) {
        match self {
            PriorToSource::Rows(rows) => prior_to_source_voxel_float(rows, mri, p),
            PriorToSource::Morph { gcam, p2t } => (NO_ERROR, morph_point(gcam, p2t, p)),
        }
    }

    /// `GCApriorToSourceVoxel(gca, mri, transform, xp, yp, zp, ...)`: [`Self::voxel_float`], the
    /// code `ERROR_BADPARM` when the point lies outside the volume, each coordinate rounded with
    /// `nint`.
    pub fn voxel(&self, g: &mut Globals, mri: &Mri, p: [i32; 3]) -> (i32, [i32; 3]) {
        match self {
            PriorToSource::Rows(rows) => gca_prior_to_source_voxel(g, rows, mri, p),
            PriorToSource::Morph { gcam, p2t } => {
                let f = morph_point(gcam, p2t, p);
                let dims = [mri.vg.width, mri.vg.height, mri.vg.depth];
                let mut code = NO_ERROR;
                for k in 0..3 {
                    if f[k] < 0.0 || f[k] > (dims[k] - 1) as f32 {
                        code = ERROR_BADPARM;
                    }
                }
                let r = [
                    nint(g, f64::from(f[0])),
                    nint(g, f64::from(f[1])),
                    nint(g, f64::from(f[2])),
                ];
                (code, r)
            }
        }
    }
}

/// A prior point through a morph (see the module): its template voxel, as `int`s, to the nearest
/// node's position (`float`). The morph's spacing is not 0 and its grid not empty
/// ([`prior_to_source`] checked them).
fn morph_point(gcam: &Gcam, p2t: &Matrix, p: [i32; 3]) -> [f32; 3] {
    let t = larmorx_freesurfer_volume::talairachex::transform_with_matrix(
        p2t,
        f64::from(p[0]),
        f64::from(p[1]),
        f64::from(p[2]),
    );
    let sp = gcam.spacing;
    let dims = [gcam.width, gcam.height, gcam.depth];
    let mut n = [0i32; 3];
    for k in 0..3 {
        // `nint(xv / gcam->spacing)` of `int`s: the quotient itself
        let mut v = double_to_int_x86(t[k]).wrapping_div(sp);
        if v >= dims[k] {
            v = dims[k] - 1;
        }
        n[k] = v.max(0);
    }
    let node = gcam.node(n[0], n[1], n[2]);
    [node.x as f32, node.y as f32, node.z as f32]
}

/// What a function that maps prior points does first: `TransformInvert(transform, mri)` (a
/// linear transform's inverses filled; a morph's inverse index volumes made on `mri`'s grid when
/// it has none), then the mapping: for a voxel-to-voxel linear transform the prior-to-source
/// matrix's rows (`GCAgetPriorToSourceVoxelMatrix`; another linear type ends the program as
/// `GCApriorToSourceVoxelFloat` does, `GCApriorToSourceVoxelFloat: needs vox-to-vox transform`,
/// when `check_type`), for a morph the morph itself. `will_map`: whether the caller maps a point
/// at all; a morph of spacing 0 or without nodes then ends the program as its first
/// `TransformSampleInverse` would (FS-857, FS-861).
#[allow(clippy::too_many_arguments)]
pub fn prior_to_source<'a>(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    env: &Environment,
    dir: Option<&Path>,
    t: &'a mut Transform,
    mri: &Mri,
    p2t: &'a Matrix,
    check_type: bool,
    will_map: bool,
) -> Result<PriorToSource<'a>, Fatal> {
    crate::transform::transform_invert(g, out, err, env, dir, t, Some(mri))?;
    if t.ttype == larmorx_freesurfer_mri::lta::MORPH_3D_TYPE {
        let gm = t.gcam();
        if will_map && (gm.spacing == 0 || gm.width <= 0 || gm.height <= 0 || gm.depth <= 0) {
            transform_sample_inverse(g, out, err, env, t, 0, 0, 0)?;
        }
        let t: &'a Transform = t;
        return Ok(PriorToSource::Morph {
            gcam: t.gcam(),
            p2t,
        });
    }
    if check_type && t.ttype != larmorx_freesurfer_mri::lta::LINEAR_VOX_TO_VOX {
        larmorx_freesurfer_core::log::error_exit(
            g,
            err,
            ERROR_BADPARM,
            "GCApriorToSourceVoxelFloat: needs vox-to-vox transform",
        )?;
    }
    let inv = t.lta().inv_xforms[0].m_l.clone().expect("a filled inverse");
    let m = crate::samples::prior_to_source_matrix(g, out, err, &inv, p2t)?;
    Ok(PriorToSource::Rows(
        larmorx_freesurfer_core::matrix::rows4x4(&m).expect("a 4 x 4 real matrix"),
    ))
}

/// `GCAcomputeLogSampleProbability(gca, gcas, mri, transform, nsamples, clamp)` with the prior
/// points mapped by `map` (after its `TransformInvert`, [`prior_to_source`]; for a morph, the
/// path FreeSurfer takes there: `GCApriorToSourceVoxel`, its code ignored): each sample inside
/// the volume takes that voxel and the log of its density (`gcaComputeSampleLogDensity`, clamped
/// below at `-clamp`), one outside `-1000000`; each sample keeps its value in `float`; the mean
/// is `(float) total / nsamples`, the total the reproducible sum of FreeSurfer's 128 ranges in
/// order. The linear case of the programs is [`crate::samples::LogProbability::compute`]'s.
#[allow(clippy::too_many_arguments)]
pub fn gca_compute_log_sample_probability(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    libm: &larmorx_core::math::Libm,
    gca: &crate::gca::Gca,
    gcas: &mut [crate::samples::GcaSample],
    mri: &Mri,
    map: &PriorToSource,
    clamp: f64,
) -> Result<f32, Fatal> {
    use larmorx_freesurfer_core::sse;
    use larmorx_freesurfer_surf::mp::{romp_partials, romp_total};
    let n = gcas.len() as i32;
    let (w, h, d) = (mri.vg.width, mri.vg.height, mri.vg.depth);
    let mut vals = vec![0f32; gca.ninputs.max(1) as usize];
    let mut sums = Vec::new();
    for (lo, hi) in romp_partials(0, n) {
        let mut sum = 0.0f64;
        for s in &mut gcas[lo as usize..hi as usize] {
            let (_, [x, y, z]) = map.voxel(g, mri, [s.xp, s.yp, s.zp]);
            let lp = if x >= 0 && x < w && y >= 0 && y < h && z >= 0 && z < d {
                s.x = x;
                s.y = y;
                s.z = z;
                crate::samples::load_vals(
                    g,
                    err,
                    mri,
                    x as f32,
                    y as f32,
                    z as f32,
                    &mut vals,
                    gca.ninputs,
                );
                let lp = crate::samples::gca_compute_sample_log_density(
                    g,
                    out,
                    err,
                    libm,
                    s,
                    &vals,
                    gca.ninputs,
                )?;
                if lp < -clamp { -clamp } else { lp }
            } else {
                crate::samples::OUTSIDE_LOG_P
            };
            s.log_p = lp as f32;
            sum = sse::add64(sum, lp);
        }
        sums.push(sum);
    }
    Ok(sse::div(romp_total(0.0, &sums) as f32, n as f32))
}
