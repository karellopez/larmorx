// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! Writing an atlas: `GCAwrite` (`utils/gca.cpp` 2070-2213 of FreeSurfer 8.2.0; track C's relay 59,
//! for `mri_em_register -exvivo`).
//!
//! The file is big-endian, compressed when its name contains `.gcz`: the version (5, labels as
//! `int`s), the prior and node spacings, the prior and node grids' extents, the number of inputs and
//! the flags; each node (x-major) with its label count, its training count and each class's label,
//! means and covariance's upper triangle, then, unless the atlas has no neighbour statistics
//! (`GCA_NO_MRF`), the six neighbours' label lists with their priors; each prior point with its label
//! count, its training count and its labels and priors; the tagged section: the atlas's type (a FLASH
//! atlas's TR, flip angle and TE of each input after it), the colour table when the atlas holds one,
//! and the template's direction cosines, centre, extent and voxel sizes.

use std::io::Write;
use std::path::Path;

use larmorx_freesurfer_core::diag::{DIAG_SHOW, verbose_on};
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::{self, ERROR_BADPARM, NO_ERROR};
use larmorx_freesurfer_core::utils;
use larmorx_freesurfer_io::colortab_bin::znz_ctab_write_into_binary;
use larmorx_freesurfer_io::fio::{znz_write_float, znz_write_int};
use larmorx_io::znz::ZnzFile;

use crate::gca::{
    FILE_TAG, GCA_FLASH, GCA_INT_VERSION, GCA_NO_MRF, GIBBS_NEIGHBORS, Gca, TAG_GCA_COLORTABLE,
    TAG_GCA_DIRCOS, TAG_GCA_TYPE, TAG_PARAMETERS,
};

/// `GCAwrite(gca, fname)` in the folder `dir` (the program's working folder): the atlas as the
/// module's header describes it; `NO_ERROR`, or `ERROR_BADPARM` after `GCAwrite(<fname>): could not
/// open file` when the file cannot be made (`errno` cleared first).
pub fn gca_write(
    g: &mut Globals,
    out: &mut dyn Write,
    err: &mut dyn Write,
    dir: Option<&Path>,
    gca: &Gca,
    fname: &str,
) -> i32 {
    let gzipped = fname.contains(".gcz");
    let path = utils::resolve(dir, fname);
    let Some(mut fp) = ZnzFile::open(path.as_os_str().as_encoded_bytes(), b"wb", gzipped) else {
        g.errno = 0;
        log::error_printf(
            g,
            err,
            ERROR_BADPARM,
            &format!("GCAwrite({fname}): could not open file"),
        );
        return ERROR_BADPARM;
    };
    let f = &mut fp;
    let ni = gca.ninputs.max(0) as usize;
    znz_write_float(f, GCA_INT_VERSION as f32);
    znz_write_float(f, gca.prior_spacing);
    znz_write_float(f, gca.node_spacing);
    for v in [
        gca.prior_width,
        gca.prior_height,
        gca.prior_depth,
        gca.node_width,
        gca.node_height,
        gca.node_depth,
        gca.ninputs,
        gca.flags,
    ] {
        znz_write_int(f, v);
    }
    let mrf = gca.flags & GCA_NO_MRF == 0;
    for x in 0..gca.node_width {
        for y in 0..gca.node_height {
            for z in 0..gca.node_depth {
                let gcan = gca.node(x, y, z);
                znz_write_int(f, gcan.nlabels);
                znz_write_int(f, gcan.total_training);
                for n in 0..gcan.nlabels.max(0) as usize {
                    let gc = &gcan.gcs[n];
                    znz_write_int(f, i32::from(gcan.labels[n]));
                    for r in 0..ni {
                        znz_write_float(f, gc.means[r]);
                    }
                    // the upper triangle, row by row
                    for &c in gc.covars.iter().take(ni * (ni + 1) / 2) {
                        znz_write_float(f, c);
                    }
                    if !mrf {
                        continue;
                    }
                    // an atlas read with its neighbour statistics keeps them (`GCAfreeGibbs` sets
                    // `GCA_NO_MRF` when it drops them)
                    let nb = gc.nbrs.as_deref();
                    for i in 0..GIBBS_NEIGHBORS {
                        let count = nb.map_or(0, |b| b.nlabels[i]);
                        znz_write_int(f, i32::from(count));
                        if let Some(b) = nb {
                            let (labels, priors) = b.of(i);
                            for (j, &l) in labels.iter().enumerate() {
                                znz_write_int(f, i32::from(l));
                                znz_write_float(f, priors[j]);
                            }
                        }
                    }
                }
            }
        }
    }
    for x in 0..gca.prior_width {
        for y in 0..gca.prior_height {
            for z in 0..gca.prior_depth {
                let Some(gcap) = gca.prior(x, y, z) else {
                    continue;
                };
                znz_write_int(f, i32::from(gcap.nlabels));
                znz_write_int(f, gcap.total_training);
                for n in 0..gcap.nlabels.max(0) as usize {
                    znz_write_int(f, i32::from(gcap.labels[n]));
                    znz_write_float(f, gcap.priors[n]);
                }
            }
        }
    }
    // the tagged section: the type always
    znz_write_int(f, FILE_TAG);
    znz_write_int(f, TAG_GCA_TYPE);
    znz_write_int(f, 1);
    znz_write_int(f, gca.gtype);
    if gca.gtype == GCA_FLASH {
        znz_write_int(f, TAG_PARAMETERS);
        // three parameters per input
        znz_write_int(f, 3);
        for n in 0..ni {
            znz_write_float(f, gca.trs.get(n).copied().unwrap_or(0.0) as f32);
            znz_write_float(f, gca.fas.get(n).copied().unwrap_or(0.0) as f32);
            znz_write_float(f, gca.tes.get(n).copied().unwrap_or(0.0) as f32);
        }
    }
    if let Some(ct) = gca.ct.as_ref() {
        if g.gdiag & DIAG_SHOW != 0 && verbose_on(g) {
            let _ = writeln!(out, "writing colortable into GCA file...");
        }
        znz_write_int(f, TAG_GCA_COLORTABLE);
        znz_ctab_write_into_binary(g, out, err, Some(ct), Some(f));
    }
    znz_write_int(f, TAG_GCA_DIRCOS);
    for v in [
        gca.x_r, gca.x_a, gca.x_s, gca.y_r, gca.y_a, gca.y_s, gca.z_r, gca.z_a, gca.z_s, gca.c_r,
        gca.c_a, gca.c_s,
    ] {
        znz_write_float(f, v);
    }
    znz_write_int(f, gca.width);
    znz_write_int(f, gca.height);
    znz_write_int(f, gca.depth);
    znz_write_float(f, gca.xsize);
    znz_write_float(f, gca.ysize);
    znz_write_float(f, gca.zsize);
    fp.close();
    NO_ERROR
}
