// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The atlas's part of `mri_watershed` (`mri_watershed/mri_watershed.cpp`): the three prior maps
//! `main` makes from the GCA's priors (1218-1250), `MRI_weight_atlas` (1553-1666),
//! `AnalyzeCerebellum` (3134-3197), `FindSeedPrior` (3206-3355) and `DistanceToSeeds`
//! (3105-3119), with the voxel-to-prior transform of `include/affine.hpp`
//! (`Freesurfer::AffineMatrix<float>`, `AffineVector<float>`: the official x86-64 build's
//! `FAST_GCAsourceVoxelToPrior` branch).
//!
//! The transform is the GCA's prior RAS-to-voxel matrix times its Talairach volume's
//! voxel-to-RAS matrix times the LTA's (voxel-to-voxel) matrix, multiplied in `float` with SSE as
//! `affine.hpp` does (`(A B) C`, column by column; [`affine_mm`]); a voxel `(x, y, z)` maps to the
//! prior voxel `floor(T (x, y, z, 1))`, each coordinate `(int) floorf` (FS-17 beyond `int`).

use std::io::Write;

use larmorx_core::defects::FS_1651;
use larmorx_freesurfer_core::affine::{
    AffineMatrix, AffineVector, affine_mm, affine_mv, float_to_int,
};
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::Fatal;
use larmorx_freesurfer_gca::gca::Gca;
use larmorx_freesurfer_gca::transform::{Transform, Xform};
use larmorx_freesurfer_mri::mri::{MRI_FLOAT, Mri};
use larmorx_freesurfer_mri::voxel::{mri_get_vox_val, uchar_voxel_value};
use larmorx_freesurfer_volume::cma::{is_brain, is_cerebellar_gm, is_cerebellar_wm};

use super::types::{MriVariables, StripParms};
use super::vox::{fidx, idx};

/// `IS_CER(lab)`: cerebellar white or grey matter.
fn is_cer(l: u16) -> bool {
    is_cerebellar_wm(i32::from(l)) || is_cerebellar_gm(i32::from(l))
}

/// The three prior maps of `main` (`mri_atlas_brain`, `mri_atlas_cerebellum`,
/// `mri_atlas_cerebellumgw`): `float` volumes of the prior grid's size, each voxel the sum (in
/// `float`, label by label) of the priors of the brain's labels, of the cerebellar white matter's
/// (only where the voxel's first label is cerebellar white matter) and of the cerebellum's.
pub fn make_atlas_maps(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    gca: &Gca,
) -> Result<[Mri; 3], Fatal> {
    let (w, h, d) = (gca.prior_width, gca.prior_height, gca.prior_depth);
    let alloc = |g: &mut Globals, out: &mut dyn Write, err: &mut dyn Write| {
        larmorx_freesurfer_mri::mri::mri_alloc(g, out, err, w, h, d, MRI_FLOAT)
    };
    let mut brain = alloc(g, out, err)?;
    let mut cer = alloc(g, out, err)?;
    let mut cergw = alloc(g, out, err)?;
    for z in 0..d {
        for y in 0..h {
            for x in 0..w {
                let mut value_brain = 0.0f32;
                let mut value_cer = 0.0f32;
                let mut value_cergw = 0.0f32;
                if let Some(gcap) = gca.prior(x, y, z) {
                    let first = gcap.labels.first().copied().unwrap_or(0);
                    for k in 0..gcap.nlabels.max(0) as usize {
                        let label = gcap.labels.get(k).copied().unwrap_or(0);
                        let prior = gcap.priors.get(k).copied().unwrap_or(0.0);
                        value_brain += (is_brain(i32::from(label)) as i32 as f32) * prior;
                        value_cer += ((is_cerebellar_wm(i32::from(first)) as i32
                            * is_cerebellar_wm(i32::from(label)) as i32)
                            as f32)
                            * prior;
                        value_cergw += (is_cer(label) as i32 as f32) * prior;
                    }
                }
                let o = fidx(&brain, x, y, z);
                put_f32(&mut brain, o, value_brain);
                put_f32(&mut cer, o, value_cer);
                put_f32(&mut cergw, o, value_cergw);
            }
        }
    }
    Ok([brain, cer, cergw])
}

/// Stores `v` in the `float` voxel at element `o`.
fn put_f32(m: &mut Mri, o: usize, v: f32) {
    let c = m.chunk.as_mut().expect("voxels");
    c[4 * o..4 * o + 4].copy_from_slice(&v.to_le_bytes());
}

/// The `float` voxel at element `o`.
pub fn get_f32(m: &Mri, o: usize) -> f32 {
    let c = m.chunk.as_ref().expect("voxels");
    f32::from_le_bytes(c[4 * o..4 * o + 4].try_into().expect("four bytes"))
}

/// `myTrans` (`A * B * C`): the voxel-to-prior transform of the atlas's functions.
pub fn prior_transform(err: &mut dyn Write, parms: &StripParms) -> Result<AffineMatrix, Fatal> {
    let gca = parms.gca.as_ref().expect("the atlas is read");
    let a = gca
        .prior_r_to_i
        .expect("GCAsetup computes the prior RAS-to-voxel matrix");
    let b = gca
        .mri_tal
        .as_ref()
        .and_then(|t| t.vg.i_to_r)
        .expect("GCAsetup caches the Talairach grid's voxel-to-RAS matrix");
    let mut c = AffineMatrix::default();
    if let Some(Transform {
        xform: Xform::Lta(lta),
        ..
    }) = parms.transform.as_ref()
        && let Some(m) = lta.xforms.first().and_then(|x| x.m_l.as_ref())
    {
        // `AffineMatrix<float>::Set(const MATRIX*)`: `mat[i + 4 j] = data[j + 4 i]`, no size check
        let data = m.data();
        for i in 0..4 {
            for j in 0..4 {
                c.mat[i + 4 * j] = data.get(j + 4 * i).copied().unwrap_or(0.0);
            }
        }
    }
    let _ = err;
    Ok(affine_mm(&affine_mm(&a, &b), &c))
}

/// `rv.Set(x, y, z); rp = myTrans * rv; rp.GetFloor(xp, yp, zp)`.
#[inline]
pub fn to_prior(g: &mut Globals, t: &AffineMatrix, x: i32, y: i32, z: i32) -> (i32, i32, i32) {
    let rp = affine_mv(
        t,
        &AffineVector {
            vec: [x as f32, y as f32, z as f32, 1.0],
        },
    );
    let f = |g: &mut Globals, v: f32| {
        let fl = v.floor();
        if fl.is_finite() && fl > -2147483649.0 && fl < 2147483648.0 {
            fl as i32
        } else {
            float_to_int(g, f64::from(fl), "AffineVector<float>::GetFloor")
        }
    };
    (f(g, rp.vec[0]), f(g, rp.vec[1]), f(g, rp.vec[2]))
}

/// The prior map's value at `(xp, yp, zp)` (`MRIgetVoxVal`), read directly inside the map.
fn map_value(
    g: &mut Globals,
    err: &mut dyn Write,
    m: &Mri,
    xp: i32,
    yp: i32,
    zp: i32,
) -> Result<f32, Fatal> {
    if xp < m.vg.width && yp < m.vg.height && zp < m.vg.depth {
        return Ok(get_f32(m, fidx(m, xp, yp, zp)));
    }
    // beyond the map's grid (a prior grid under 128): FreeSurfer's read, as MRIgetVoxVal does it
    mri_get_vox_val(g, err, m, xp, yp, zp, 0, 0)
}

/// `MRI_weight_atlas(mri_with_skull, transform, parms)`: each voxel times `lambda + (1 - lambda)
/// p` (in `float`), `p` the brain prior at its prior voxel (clamped to the prior grid), 0 where
/// that voxel is on the grid's low faces or at 128 or beyond; stored as `MRIsetVoxVal` stores
/// (`uchar`: clamped to [0, 255], `nint`).
pub fn mri_weight_atlas(
    g: &mut Globals,
    err: &mut dyn Write,
    mri: &mut Mri,
    parms: &StripParms,
) -> Result<(), Fatal> {
    let t = prior_transform(err, parms)?;
    let gca = parms.gca.as_ref().expect("the atlas is read");
    let brain = parms.mri_atlas_brain.as_ref().expect("the maps are made");
    let lambda = parms.preweight;
    let (pw, ph, pd) = (gca.prior_width, gca.prior_height, gca.prior_depth);
    for z in 0..mri.vg.depth {
        for y in 0..mri.vg.height {
            for x in 0..mri.vg.width {
                let (mut xp, mut yp, mut zp) = to_prior(g, &t, x, y, z);
                if xp < 0 {
                    xp = 0;
                } else if xp >= pw {
                    xp = pw - 1;
                }
                if yp < 0 {
                    yp = 0;
                } else if yp >= ph {
                    yp = ph - 1;
                }
                if zp < 0 {
                    zp = 0;
                } else if zp >= pd {
                    zp = pd - 1;
                }
                let o = idx(mri, x, y, z);
                let val_buff = mri.chunk.as_ref().expect("voxels")[o] as f32;
                let value = if xp > 0 && yp > 0 && zp > 0 && xp < 128 && yp < 128 && zp < 128 {
                    let p = map_value(g, err, brain, xp, yp, zp)?;
                    val_buff * (lambda + (1.0 - lambda) * p)
                } else {
                    0.0
                };
                let b = uchar_voxel_value(g, value);
                mri.chunk.as_mut().expect("voxels")[o] = b;
            }
        }
    }
    Ok(())
}

/// `DistanceToSeeds(i, j, k, seeds, n)`: the least distance (in `double`) to the first `n` seeds,
/// 1000 with none.
pub fn distance_to_seeds(i: i32, j: i32, k: i32, seeds: &[[i32; 3]], n: usize) -> f64 {
    let mut res = 1000.0f64;
    for s in &seeds[..n] {
        let dx = f64::from(i - s[0]);
        let dy = f64::from(j - s[1]);
        let dz = f64::from(k - s[2]);
        res = res.min((dx * dx + dy * dy + dz * dz).sqrt());
    }
    res
}

/// `AnalyzeCerebellum(parms, MRI_var, mean, var)`: the mean and standard deviation (in `float`)
/// of the source's voxels whose prior voxel has a cerebellar white matter prior above 0 (NaN when
/// there is none: `0/0`).
pub fn analyze_cerebellum(
    g: &mut Globals,
    err: &mut dyn Write,
    parms: &StripParms,
    v: &MriVariables,
) -> Result<(f32, f32), Fatal> {
    let t = prior_transform(err, parms)?;
    let cer = parms
        .mri_atlas_cerebellum
        .as_ref()
        .expect("the maps are made");
    let src = v.src();
    let chunk = src.chunk.as_ref().expect("voxels");
    let mut mean = 0.0f32;
    let mut var = 0.0f32;
    let mut count = 0i32;
    for k in 2..v.depth - 2 {
        for j in 2..v.height - 2 {
            for i in 2..v.width - 2 {
                let vox = chunk[idx(src, i, j, k)] as f32;
                let (xp, yp, zp) = to_prior(g, &t, i, j, k);
                if xp > 0
                    && yp > 0
                    && zp > 0
                    && xp < 128
                    && yp < 128
                    && zp < 128
                    && map_value(g, err, cer, xp, yp, zp)? > 0.0
                {
                    mean += vox;
                    var += vox * vox;
                    count += 1;
                }
            }
        }
    }
    mean /= count as f32;
    var = (var / count as f32 - mean * mean).sqrt();
    Ok((mean, var))
}

/// The number of seeds `FindSeedPrior` looks for (`number_seed`).
const NUMBER_SEED: usize = 20;

/// `FindSeedPrior(parms, MRI_var)`: two seeds in the cerebellum (voxels within half a standard
/// deviation of the cerebellum's mean whose cerebellar prior is above 0.9, more than 10 voxels
/// apart), then up to 20 in all in the white matter (values in `[WM_MIN, WM_MAX]` whose brain
/// prior is above 0.995, more than 40 voxels from every seed), added to the seed points.
pub fn find_seed_prior(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    parms: &mut StripParms,
    v: &MriVariables,
) -> Result<(), Fatal> {
    let (mean_cer, var_cer) = analyze_cerebellum(g, err, parms, v)?;
    let _ = write!(out, "\n      Looking for seedpoints ");
    let t = prior_transform(err, parms)?;
    let cer = parms
        .mri_atlas_cerebellum
        .as_ref()
        .expect("the maps are made");
    let brain = parms.mri_atlas_brain.as_ref().expect("the maps are made");
    let src = v.src();
    let chunk = src.chunk.as_ref().expect("voxels");
    let mut seeds = [[0i32; 3]; 50];
    let mut n = 0usize;
    // the bounds of the cerebellum's test, in `float` and then compared in `double`
    let hi = f64::from(mean_cer + var_cer / 2.0);
    let lo = f64::from(mean_cer - var_cer / 2.0);
    for k in 2..v.depth - 2 {
        for j in 2..v.height - 2 {
            for i in 2..v.width - 2 {
                if n < 2 {
                    let vox = f64::from(chunk[idx(src, i, j, k)]);
                    let (xp, yp, zp) = to_prior(g, &t, i, j, k);
                    if xp > 0
                        && yp > 0
                        && zp > 0
                        && xp < 128
                        && yp < 128
                        && zp < 128
                        && distance_to_seeds(i, j, k, &seeds, n) > 10.0
                        && vox < hi
                        && vox > lo
                        && f64::from(map_value(g, err, cer, xp, yp, zp)?) > 0.9
                    {
                        seeds[n] = [i, j, k];
                        n += 1;
                    }
                }
            }
        }
    }
    let _ = write!(out, "\n        {n} found in the cerebellum ");
    let cbm = n;
    for k in 2..v.depth - 2 {
        for j in 2..v.height - 2 {
            for i in 2..v.width - 2 {
                if n < NUMBER_SEED {
                    let vox = f64::from(chunk[idx(src, i, j, k)]);
                    if vox >= f64::from(v.wm_min)
                        && vox <= f64::from(v.wm_max)
                        && distance_to_seeds(i, j, k, &seeds, n) > 40.0
                    {
                        let (xp, yp, zp) = to_prior(g, &t, i, j, k);
                        if xp > 0
                            && yp > 0
                            && zp > 0
                            && xp < 128
                            && yp < 128
                            && zp < 128
                            && f64::from(map_value(g, err, brain, xp, yp, zp)?) > 0.995
                        {
                            seeds[n] = [i, j, k];
                            n += 1;
                        }
                    }
                }
            }
        }
    }
    let _ = write!(out, "\n        {} found in the rest of the brain ", n - cbm);
    for s in &seeds[..n] {
        let at = parms.nb_seed_points as usize;
        if at >= 30 {
            g.notices.add(
                &FS_1651,
                "mri_watershed: more than 30 seed points with the atlas's: FreeSurfer writes the \
                 last ones past its table",
            );
        }
        let c = parms.seed_mut(at);
        c[0] = s[0];
        c[1] = s[1];
        c[2] = s[2];
        parms.nb_seed_points += 1;
    }
    Ok(())
}
