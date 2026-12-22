// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! The two ways `mris_place_surface` has to place a surface on a distance map instead of the
//! intensities: `--cover-seg` (`MRIScoverSeg`, `utils/mrisurf_mri.cpp` 9585-9636: the volume of
//! the target intensities becomes the signed distance to a segmentation's tissue) and
//! `--cbv-zero` (`mris_place_surface.cpp` 752-762 and `CBVplaceConst`, 2033-2079, with
//! `MRISsampleProfile`, `utils/mrisurf_mri.cpp` 7676-7731: the target value 0).


use larmorx_core::cfmt;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::Fatal;
use larmorx_freesurfer_core::matrix::{mul_rows4, rows4x4};
use larmorx_freesurfer_filter::fastmarch::{DTRANS_MODE_SIGNED, mri_distance_transform};
use larmorx_freesurfer_mri::mri::Mri;
use larmorx_freesurfer_surf::coords::Io;
use larmorx_freesurfer_surf::mris::Mris;
use larmorx_freesurfer_surf::par;
use larmorx_freesurfer_surf::ripmidline::{GRAY_CSF, GRAY_WHITE};
use larmorx_freesurfer_surf::sras::mris_make_ras2voxel_map;
use larmorx_freesurfer_surf::valmarks::set_vals;
use larmorx_freesurfer_volume::arith::{Pair, mri_binarize, mri_clone, mri_scalar_mul};
use larmorx_freesurfer_volume::cma::*;
use larmorx_freesurfer_volume::mriset::mri_copy_label;
use larmorx_freesurfer_volume::sample::{VolumeSampler, sample_volume};

/// `LEFT_HEMISPHERE` (`include/mrisurf.h`).
const LEFT_HEMISPHERE: i32 = 0;

fn g6(v: f64) -> String {
    cfmt::g(v, 6)
}

/// `MRIScoverSeg(mris, MRIclone(cbv, NULL), mri_cover_seg, surftype)`: the labels of the surface's
/// hemisphere inside the white surface (with the cortex for the pial one), the brain stem, the
/// third ventricle and the hypointensities collected; the signed distance to them up to 20 mm,
/// scaled to the intensities' range (100 for the white surface, 5 for the pial one, over the voxel
/// size); every target value 0.
pub fn cover_seg(
    g: &mut Globals,
    io: &mut Io,
    mris: &mut Mris,
    cbv: &Mri,
    seg: &Mri,
    surftype: i32,
) -> Result<Option<Mri>, Fatal> {
    let Some(mut bin) = mri_clone(g, io.out, io.err, cbv, None)?.into_new() else {
        return Ok(None);
    };
    let _ = writeln!(
        io.out,
        "MRIScoverSeg(): hemi={}, surftype={surftype}\n  Creating distance transform volume from segmentation",
        mris.hemisphere
    );
    let (labels, cortex) = if mris.hemisphere == LEFT_HEMISPHERE {
        (
            [
                Left_Cerebral_White_Matter,
                Left_Thalamus_Proper,
                Left_Caudate,
                Left_Pallidum,
                Left_Putamen,
                Left_VentralDC,
                Left_Lateral_Ventricle,
                Left_Lesion,
                Left_Accumbens_area,
                Left_WM_hypointensities,
                Left_non_WM_hypointensities,
                Left_vessel,
            ],
            Left_Cerebral_Cortex,
        )
    } else {
        (
            [
                Right_Cerebral_White_Matter,
                Right_Thalamus_Proper,
                Right_Caudate,
                Right_Pallidum,
                Right_Putamen,
                Right_Lateral_Ventricle,
                Right_Lesion,
                Right_Accumbens_area,
                Right_VentralDC,
                Right_WM_hypointensities,
                Right_non_WM_hypointensities,
                Right_vessel,
            ],
            Right_Cerebral_Cortex,
        )
    };
    let pial = (surftype == GRAY_CSF).then_some(cortex);
    for label in labels
        .into_iter()
        .chain(pial)
        .chain([Brain_Stem, Third_Ventricle, WM_hypointensities])
    {
        mri_copy_label(g, io.err, seg, &mut bin, label)?;
    }
    mri_binarize(g, io.out, io.err, Pair::Same(&mut bin), 1.0, 0.0, 1.0)?;
    let dist = mri_distance_transform(
        g,
        io.out,
        io.err,
        io.env,
        &bin,
        None,
        1,
        20.0,
        DTRANS_MODE_SIGNED,
        None,
    )?
    .into_new();
    let Some(mut dist) = dist else {
        return Ok(None);
    };
    if surftype == GRAY_WHITE {
        let s = (100.0 / f64::from(bin.xsize)) as f32;
        mri_scalar_mul(g, io.out, io.err, Pair::Same(&mut dist), s)?;
    }
    if surftype == GRAY_CSF {
        let s = 5.0 / bin.xsize;
        mri_scalar_mul(g, io.out, io.err, Pair::Same(&mut dist), s)?;
    }
    set_vals(mris, 0.0);
    Ok(Some(dist))
}

/// `--cbv-zero`'s targets: every vertex unripped, marked, with the value 0, and
/// `CBVplaceConst(vol, surf, -2, 5, -1, 0)`: the volume sampled along each normal from -2 to 5 mm
/// in steps of half a voxel, the first distance whose value is closest to 0 kept in `d` and the
/// target's position.
pub fn cbv_zero(
    g: &mut Globals,
    io: &mut Io,
    surf: &mut Mris,
    vol: &Mri,
) -> Result<(), Fatal> {
    let _ = io.out.write_all(b"Forcing CBV to be 0\n");
    let nv = usize::try_from(surf.nvertices).unwrap_or(0);
    for vno in 0..nv {
        let v = surf.vertex_mut(vno);
        (v.val, v.marked, v.ripflag) = (0.0, 1, 0);
    }
    let (dmin, dmax) = (-2.0f64, 5.0f64);
    let dstep = f64::from(vol.xsize) / 2.0;
    let _ = writeln!(
        io.out,
        "CBVplaceConst(): dmin {} dmax {} dstep {}",
        g6(dmin),
        g6(dmax),
        g6(dstep)
    );
    let map = mris_make_ras2voxel_map(g, io, vol, surf)?;
    let mut dists = Vec::new();
    let mut d = dmin;
    while d <= dmax {
        dists.push(d);
        d += dstep;
    }
    let _ = writeln!(
        io.out,
        "MRISsampleProfile(): {} {} {} -1 1 {}",
        g6(dmin),
        g6(dmax),
        g6(dstep),
        dists.len()
    );
    let rows = map.sras2vox.as_ref().and_then(rows4x4);
    let sampler = VolumeSampler::new(vol);
    // the first nearest sample's place (the profile keeps `float`s)
    let pick = |vals: &mut dyn FnMut(usize) -> Option<f32>| -> Option<usize> {
        let (mut best, mut nopt) = (10e10f64, 0usize);
        for n in 0..dists.len() {
            let e = (0.0 - f64::from(vals(n)?)).abs();
            if best > e {
                best = e;
                nopt = n;
            }
        }
        Some(nopt)
    };
    let point = |surf: &Mris, vno: usize, n: usize| -> Option<[f64; 3]> {
        let v = surf.vertex(vno);
        let at = |x: f32, nx: f32| (f64::from(x) + dists[n] * f64::from(nx)) as f32;
        let p = mul_rows4(
            rows.as_ref()?,
            [at(v.x, v.nx), at(v.y, v.ny), at(v.z, v.nz), 1.0],
        );
        Some([f64::from(p[0]), f64::from(p[1]), f64::from(p[2])])
    };
    let mut late = Vec::new();
    let value = |surf: &Mris, vno: usize| -> Option<usize> {
        let s = sampler.as_ref()?;
        pick(&mut |n| {
            let p = point(surf, vno, n)?;
            s.try_sample(vol, p[0], p[1], p[2], 0).map(|v| v as f32)
        })
    };
    let store = |surf: &mut Mris, vno: usize, nopt: usize| {
        let dopt = dmin + nopt as f64 * dstep;
        let v = surf.vertex_mut(vno);
        v.val = 0.0;
        v.d = dopt as f32;
        v.targx = (f64::from(v.x) + dopt * f64::from(v.nx)) as f32;
        v.targy = (f64::from(v.y) + dopt * f64::from(v.ny)) as f32;
        v.targz = (f64::from(v.z) + dopt * f64::from(v.nz)) as f32;
        v.marked = 1;
    };
    par::map_store(g.threads, nv, surf, value, |surf, vno, n| match n {
        Some(n) => store(surf, vno, n),
        None => late.push(vno),
    });
    for vno in late {
        let nopt = pick(&mut |n| {
            let p = point(surf, vno, n)?;
            let mut v = 0.0;
            sample_volume(g, io.err, vol, p[0], p[1], p[2], &mut v);
            Some(v as f32)
        });
        // (no matrix: the library's product has ended the program before)
        store(surf, vno, nopt.unwrap_or(0));
    }
    Ok(())
}
