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
use larmorx_freesurfer_io::fio::znzwrite_bytes;
use larmorx_io::znz::ZnzFile;

use crate::gca::{
    FILE_TAG, GCA_FLASH, GCA_INT_VERSION, GCA_NO_MRF, GIBBS_NEIGHBORS, Gca, TAG_GCA_COLORTABLE,
    TAG_GCA_DIRCOS, TAG_GCA_TYPE, TAG_PARAMETERS,
};

/// The numbers written, gathered before they reach the file (FreeSurfer's C library gathers them too).
struct Sink<'a> {
    f: &'a mut ZnzFile,
    b: Vec<u8>,
    room: usize,
}

impl Sink<'_> {
    fn bytes(&mut self, v: [u8; 4]) {
        self.b.extend_from_slice(&v);
        if self.b.len() >= self.room {
            self.flush();
        }
    }

    /// `znzwriteInt`.
    fn int(&mut self, v: i32) {
        self.bytes(v.to_be_bytes());
    }

    /// `znzwriteFloat`.
    fn float(&mut self, v: f32) {
        self.bytes(v.to_be_bytes());
    }

    fn flush(&mut self) {
        if !self.b.is_empty() {
            znzwrite_bytes(self.f, &self.b);
            self.b.clear();
        }
    }
}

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
    let mut sink = Sink {
        f: &mut fp,
        b: Vec::new(),
        // a compressed file's bytes keep FreeSurfer's writes one by one
        room: if gzipped { 0 } else { 1 << 16 },
    };
    let f = &mut sink;
    let ni = gca.ninputs.max(0) as usize;
    f.float(GCA_INT_VERSION as f32);
    f.float(gca.prior_spacing);
    f.float(gca.node_spacing);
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
        f.int(v);
    }
    let mrf = gca.flags & GCA_NO_MRF == 0;
    for x in 0..gca.node_width {
        for y in 0..gca.node_height {
            for z in 0..gca.node_depth {
                let gcan = gca.node(x, y, z);
                f.int(gcan.nlabels);
                f.int(gcan.total_training);
                for n in 0..gcan.nlabels.max(0) as usize {
                    let gc = &gcan.gcs[n];
                    f.int(i32::from(gcan.labels[n]));
                    for r in 0..ni {
                        f.float(gc.means[r]);
                    }
                    // the upper triangle, row by row
                    for &c in gc.covars.iter().take(ni * (ni + 1) / 2) {
                        f.float(c);
                    }
                    if !mrf {
                        continue;
                    }
                    // an atlas read with its neighbour statistics keeps them (`GCAfreeGibbs` sets
                    // `GCA_NO_MRF` when it drops them)
                    let nb = gc.nbrs.as_deref();
                    for i in 0..GIBBS_NEIGHBORS {
                        let count = nb.map_or(0, |b| b.nlabels[i]);
                        f.int(i32::from(count));
                        if let Some(b) = nb {
                            let (labels, priors) = b.of(i);
                            for (j, &l) in labels.iter().enumerate() {
                                f.int(i32::from(l));
                                f.float(priors[j]);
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
                f.int(i32::from(gcap.nlabels));
                f.int(gcap.total_training);
                for n in 0..gcap.nlabels.max(0) as usize {
                    f.int(i32::from(gcap.labels[n]));
                    f.float(gcap.priors[n]);
                }
            }
        }
    }
    // the tagged section: the type always
    f.int(FILE_TAG);
    f.int(TAG_GCA_TYPE);
    f.int(1);
    f.int(gca.gtype);
    if gca.gtype == GCA_FLASH {
        f.int(TAG_PARAMETERS);
        // three parameters per input
        f.int(3);
        for n in 0..ni {
            f.float(gca.trs.get(n).copied().unwrap_or(0.0) as f32);
            f.float(gca.fas.get(n).copied().unwrap_or(0.0) as f32);
            f.float(gca.tes.get(n).copied().unwrap_or(0.0) as f32);
        }
    }
    if let Some(ct) = gca.ct.as_ref() {
        if g.gdiag & DIAG_SHOW != 0 && verbose_on(g) {
            let _ = writeln!(out, "writing colortable into GCA file...");
        }
        f.int(TAG_GCA_COLORTABLE);
        f.flush();
        znz_ctab_write_into_binary(g, out, err, Some(ct), Some(f.f));
    }
    f.int(TAG_GCA_DIRCOS);
    for v in [
        gca.x_r, gca.x_a, gca.x_s, gca.y_r, gca.y_a, gca.y_s, gca.z_r, gca.z_a, gca.z_s, gca.c_r,
        gca.c_a, gca.c_s,
    ] {
        f.float(v);
    }
    f.int(gca.width);
    f.int(gca.height);
    f.int(gca.depth);
    f.float(gca.xsize);
    f.float(gca.ysize);
    f.float(gca.zsize);
    sink.flush();
    fp.close();
    NO_ERROR
}
