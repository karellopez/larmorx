// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mri_em_register -w`'s snapshots (track C's relay 59): `apply_transform`
//! (`mri_em_register.cpp` 195-214), the snapshot volumes, their image views and the samples written
//! beside them, and `writeSnapshot` (`utils/mrimorph.cpp` 1411-1458) for the EM alignment's steps.
//!
//! Every snapshot is written in the working folder under the output's base name: `<base>NNN.mgz`
//! (the input resampled into the atlas through the transform), its three views
//! `cor_<base>NNN.tif`, `sag_...`, `hor_...` (`IMAGE_SIZE` rows), and with some of them the
//! samples' labels, posteriors and means (`<base>NNN_fsamples.mgz`, `_pvals.mgz`, `_means.mgz`).
//!
//! Defect FS-1444 (`larmorx_core::defects`): FreeSurfer's `apply_transform` makes the program's
//! transform array hold the searches' working matrix, so with `-w` each pass keeps the EM
//! alignment's result that it otherwise discards (FS-1371).

use larmorx_core::math::Libm;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::Fatal;
use larmorx_freesurfer_core::matrix::Matrix;
use larmorx_freesurfer_core::ret::Ret;
use larmorx_freesurfer_gca::gca::{Gca, gca_copy_dc_to_mri};
use larmorx_freesurfer_gca::samples::GcaSample;
use larmorx_freesurfer_gca::samplesio::{
    gca_transform_and_write_sample_means, gca_transform_and_write_sample_pvals,
    gca_transform_and_write_samples,
};
use larmorx_freesurfer_gca::transform::{Transform, Xform};
use larmorx_freesurfer_mri::lta::{LINEAR_VOX_TO_VOX, Lta, lta_alloc, lta_copy};
use larmorx_freesurfer_mri::mri::{Mri, mri_alloc_sequence, mri_copy_header};
use larmorx_freesurfer_volume::arith::{Pair, mri_copy_frame, mri_extract};
use larmorx_freesurfer_volume::xform::mri_linear_transform;

use super::main::{Parms, Run};
use crate::views::mri_write_image_views;

/// `apply_transform(mri, gca, m_L)`: the input's first frame resampled through the voxel
/// transform `m_l` (`MRIlinearTransform`, trilinear) with the atlas's geometry
/// (`GCAcopyDCToMRI`); when the input's voxels are smaller than the atlas's on an axis, the
/// atlas's extent from the corner (`MRIextract`) with the atlas's geometry and voxel sizes.
pub fn apply_transform(
    g: &mut Globals,
    r: &mut Run,
    gca: &Gca,
    mri: &Mri,
    m_l: &Matrix,
) -> Result<Mri, Fatal> {
    // FreeSurfer sets the input's frame count to 1 around the resampling: its first frame alone
    let one;
    let src = if mri.nframes == 1 {
        mri
    } else {
        let mut c = mri_alloc_sequence(
            g,
            r.out,
            r.err,
            mri.vg.width,
            mri.vg.height,
            mri.vg.depth,
            mri.mtype,
            1,
        )?;
        mri_copy_header(g, r.out, r.err, mri, Some(&mut c))?;
        mri_copy_frame(g, r.out, r.err, Pair::Given(mri, &mut c), 0, 0)?;
        one = c;
        &one
    };
    let Ret::New(mut a) = mri_linear_transform(g, r.out, r.err, src, None, Some(m_l))? else {
        unreachable!("MRIlinearTransform without a destination makes one")
    };
    gca_copy_dc_to_mri(g, r.out, r.err, gca, &mut a)?;
    if mri.vg.xsize < gca.xsize || mri.vg.ysize < gca.ysize || mri.vg.zsize < gca.zsize {
        let Ret::New(mut t) = mri_extract(
            g, r.out, r.err, &mut a, None, 0, 0, 0, gca.width, gca.height, gca.depth,
        )?
        else {
            unreachable!("MRIextract without a destination makes one")
        };
        gca_copy_dc_to_mri(g, r.out, r.err, gca, &mut t)?;
        t.vg.xsize = gca.xsize;
        t.vg.ysize = gca.ysize;
        t.vg.zsize = gca.zsize;
        a = t;
    }
    Ok(a)
}

/// `MRIwriteImageViews(mri, name, IMAGE_SIZE)` in the working folder.
pub fn views(g: &mut Globals, r: &mut Run, mri: &Mri, name: &str) -> Result<(), Fatal> {
    let size = g.image_size;
    mri_write_image_views(g, r.out, r.err, r.dir, mri, name, size)?;
    Ok(())
}

/// The program's transform (`transform`, holding `parms.lta`) as the sample writers see it, its
/// matrix `m`: a copy of the transform array the program made (`TransformAlloc` of the input, or
/// `-t`'s), whose inverse the writer then fills; that inverse is kept as the array's
/// (`parms.inv`), as FreeSurfer's writers leave it in the program's transform.
fn writer_transform(
    g: &mut Globals,
    r: &mut Run,
    parms: &Parms,
    m: &Matrix,
) -> Result<Transform, Fatal> {
    let mut l = match parms.lta0.as_ref() {
        Some(l0) => match lta_copy(g, r.out, r.err, l0, None)? {
            Ret::New(l) => l,
            _ => unreachable!("LTAcopy without a destination makes one"),
        },
        None => {
            let mut l = lta_alloc(g, r.out, r.err, 1, None)?;
            l.ltype = LINEAR_VOX_TO_VOX;
            l
        }
    };
    l.xforms[0].m_l = Some(m.clone());
    Ok(Transform::new(LINEAR_VOX_TO_VOX, Xform::Lta(l)))
}

fn keep_inverse(parms: &mut Parms, t: Transform) {
    if let Xform::Lta(l) = t.xform {
        parms.inv = Some(l);
    }
}

/// What the snapshots share: the atlas, its prior-to-template matrix and the logarithm.
pub struct Snap<'a> {
    pub gca: &'a Gca,
    pub p2t: &'a Matrix,
    pub libm: &'a Libm,
}

impl Snap<'_> {
    /// `GCAtransformAndWriteSamples(gca, mri, gcas, nsamples, fname, transform)` with the
    /// program's transform at matrix `m`.
    #[allow(clippy::too_many_arguments)]
    pub fn fsamples(
        &self,
        g: &mut Globals,
        r: &mut Run,
        parms: &mut Parms,
        mri: &Mri,
        gcas: &mut [GcaSample],
        m: &Matrix,
        fname: &str,
    ) -> Result<(), Fatal> {
        let mut t = writer_transform(g, r, parms, m)?;
        gca_transform_and_write_samples(
            g, r.out, r.err, r.env, r.dir, self.gca, mri, gcas, fname, &mut t, self.p2t,
        )?;
        keep_inverse(parms, t);
        Ok(())
    }

    /// `GCAtransformAndWriteSamplePvals(gca, mri, gcas, nsamples, fname, transform)`.
    #[allow(clippy::too_many_arguments)]
    pub fn pvals(
        &self,
        g: &mut Globals,
        r: &mut Run,
        parms: &mut Parms,
        mri: &Mri,
        gcas: &mut [GcaSample],
        m: &Matrix,
        fname: &str,
    ) -> Result<(), Fatal> {
        let mut t = writer_transform(g, r, parms, m)?;
        gca_transform_and_write_sample_pvals(
            g, r.out, r.err, r.env, r.dir, self.libm, self.gca, mri, gcas, fname, &mut t, self.p2t,
        )?;
        keep_inverse(parms, t);
        Ok(())
    }

    /// `GCAtransformAndWriteSampleMeans(gca, mri, gcas, nsamples, fname, transform)`.
    #[allow(clippy::too_many_arguments)]
    pub fn means(
        &self,
        g: &mut Globals,
        r: &mut Run,
        parms: &mut Parms,
        mri: &Mri,
        gcas: &mut [GcaSample],
        m: &Matrix,
        fname: &str,
    ) -> Result<(), Fatal> {
        let mut t = writer_transform(g, r, parms, m)?;
        gca_transform_and_write_sample_means(
            g, r.out, r.err, r.env, r.dir, self.gca, mri, gcas, fname, &mut t, self.p2t,
        )?;
        keep_inverse(parms, t);
        Ok(())
    }

    /// The aligned input at `m` as `<base>NNN.mgz` (the volume, after `say` on standard output when
    /// given, flushed when `flush`) and its views `<base>NNN`, in the order FreeSurfer writes them
    /// (`views_first`).
    #[allow(clippy::too_many_arguments)]
    pub fn aligned(
        &self,
        g: &mut Globals,
        r: &mut Run,
        mri: &Mri,
        m: &Matrix,
        stem: &str,
        say: Option<&str>,
        flush: bool,
        views_first: bool,
    ) -> Result<(), Fatal> {
        use std::io::Write;
        let mut a = apply_transform(g, r, self.gca, mri, m)?;
        if views_first {
            views(g, r, &a, stem)?;
        }
        let fname = format!("{stem}.mgz");
        if let Some(fmt) = say {
            let _ = writeln!(r.out, "{}", fmt.replace("{}", &fname));
            if flush {
                let _ = r.out.flush();
            }
        }
        super::main::mri_write(g, r, &mut a, &fname)?;
        if !views_first {
            views(g, r, &a, stem)?;
        }
        Ok(())
    }
}

/// `%03d` of a snapshot's number.
pub fn d3(n: i32) -> String {
    if n < 0 {
        format!("-{:02}", -(n as i64))
    } else {
        format!("{n:03}")
    }
}

/// `%3.3d` of a snapshot's number (at least three digits after the sign).
pub fn d33(n: i32) -> String {
    if n < 0 {
        format!("-{:03}", -(n as i64))
    } else {
        format!("{n:03}")
    }
}

/// The transform array the writers copy (`lta_copy` of the program's).
pub fn copy_lta(g: &mut Globals, r: &mut Run, l: &Lta) -> Result<Lta, Fatal> {
    match lta_copy(g, r.out, r.err, l, None)? {
        Ret::New(c) => Ok(c),
        _ => unreachable!("LTAcopy without a destination makes one"),
    }
}
