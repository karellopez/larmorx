// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! A surface's values as a volume (fs.surf, track C relay 67, for `mri_label2label --srcmask`,
//! queue item 3.4-29): FreeSurfer 8.2.0's `utils/mrisurf_mri.cpp` `MRISloadSurfVals` (line 4760),
//! for a caller that gives the template surface (the form `mri_label2label` uses; the form that
//! reads `?h.white` itself waits for its first caller).
//!
//! D13 (larmorx_core::defects): FS-1495 (no format given: FreeSurfer compares a null format and
//! crashes), FS-1496 (a curvature file is looked for under `(null)/`), FS-1497 (a paint file that
//! cannot be read leaves the vertices' values as they were).

use std::path::Path;

use larmorx_core::defects::{FS_1495, FS_1496, FS_1497};
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::{Fatal, NO_ERROR};
use larmorx_freesurfer_core::ret::Ret;
use larmorx_freesurfer_io::identify::{MRI_VOLUME_TYPE_UNKNOWN, string_to_type};
use larmorx_freesurfer_io::mriio::mri_read_type;
use larmorx_freesurfer_mri::mri::Mri;
use larmorx_freesurfer_volume::voxops::mri_reshape;

use crate::aaa::SurfGlobals;
use crate::coords::Io;
use crate::curvfile::read_curvature_file;
use crate::mris::Mris;
use crate::readwrite::RIGHT_HEMISPHERE;
use crate::sfile::LEFT_HEMISPHERE;
use crate::surfmri::copy_mris;
use crate::valfile::read_values;

/// What [`load_surf_vals`] ended with.
pub enum SurfVals {
    /// The values: one voxel per vertex (`nvertices x 1 x 1 x frames`).
    Vals(Mri),
    /// `NULL` (its message printed).
    Null,
    /// FS-1495, `reproduce`: FreeSurfer crashes on the null format (status 139).
    Crash,
}

/// `MRISloadSurfVals(srcvalfile, typestring, Surf, NULL, NULL, subjectsdir)` with a template
/// surface: `Loading surface source data <file> as <type>` (standard output; `(null)` for no
/// type), then by the type: `curv`, the surface's curvature file `<subjectsdir>/<subject>/surf/
/// <hemi>.<file>` (the surface's subject name and hemisphere; `ERROR: reading curvature` and
/// `NULL` when it cannot be read) as the vertices' `curv`; `paint` or `w`, the values file read
/// into the vertices' `val` (`MRISreadValues`); any other, a volume of that format (`string_to_type`;
/// `ERROR: typestring <t> unrecognized`, `ERROR: could not read <file> as type <n>`) reshaped to
/// one row (`Reshaping <rows x slices>`), whose columns must be the surface's vertices (`ERROR:
/// dimension inconsistency in source data` with both counts, `NULL`). Then `Done Loading <file>`.
/// The messages on standard output. FS-1495, FS-1496, FS-1497.
#[allow(clippy::too_many_arguments)]
pub fn load_surf_vals(
    g: &mut Globals,
    sg: &mut SurfGlobals,
    io: &mut Io,
    dir: Option<&Path>,
    srcvalfile: &str,
    typestring: Option<&str>,
    surf: &mut Mris,
    subjectsdir: Option<&str>,
) -> Result<SurfVals, Fatal> {
    let subject = String::from_utf8_lossy(&c_str(surf.subject_name.as_bytes())).into_owned();
    let hemi = if surf.hemisphere == LEFT_HEMISPHERE {
        Some("lh")
    } else if surf.hemisphere == RIGHT_HEMISPHERE {
        Some("rh")
    } else {
        None
    };
    let _ = writeln!(
        io.out,
        "Loading surface source data {srcvalfile} as {}",
        typestring.unwrap_or("(null)")
    );
    let typestring = match typestring {
        Some(t) => t,
        None => {
            g.notices.add(
                &FS_1495,
                format!(
                    "{srcvalfile}: surface values without a format: FreeSurfer crashes (status 139)"
                ),
            );
            if g.notices.reproduce() {
                return Ok(SurfVals::Crash);
            }
            ""
        }
    };
    let vals = if typestring == "curv" {
        let sd = match subjectsdir {
            Some(s) => s.to_owned(),
            None => {
                g.notices.add(
                    &FS_1496,
                    format!(
                        "{srcvalfile}: a curvature file of the surface's subject: FreeSurfer looks for it under (null)/"
                    ),
                );
                match io.env.get("SUBJECTS_DIR") {
                    Some(v) if !g.notices.reproduce() => v.to_string_lossy().into_owned(),
                    _ => "(null)".to_owned(),
                }
            }
        };
        let fname = format!(
            "{sd}/{subject}/surf/{}.{srcvalfile}",
            hemi.unwrap_or("(null)")
        );
        let _ = writeln!(io.out, "Reading curvature file {fname}");
        if read_curvature_file(g, sg, io, dir, surf, &fname, None, None)? != NO_ERROR {
            let _ = writeln!(io.out, "ERROR: reading curvature");
            return Ok(SurfVals::Null);
        }
        match copy_mris(g, io, None, surf, 0, "curv")? {
            Ret::New(m) => m,
            _ => {
                let _ = writeln!(io.out, "ERROR: converting surface curv to MRI");
                return Ok(SurfVals::Null);
            }
        }
    } else if typestring == "paint" || typestring == "w" {
        if read_values(g, sg, io, dir, surf, srcvalfile)? != NO_ERROR {
            g.notices.add(
                &FS_1497,
                format!(
                    "{srcvalfile}: a values file that cannot be read: FreeSurfer goes on with the vertices' values as they were"
                ),
            );
            if !g.notices.reproduce() {
                let _ = writeln!(io.out, "ERROR: could not read {srcvalfile}");
                return Ok(SurfVals::Null);
            }
        }
        match copy_mris(g, io, None, surf, 0, "val")? {
            Ret::New(m) => m,
            _ => {
                let _ = writeln!(io.err, "ERROR loading source values from {srcvalfile}");
                return Ok(SurfVals::Null);
            }
        }
    } else {
        // FS-1495's correction: no format given, the format the file's name says
        let srctype = if typestring.is_empty() {
            MRI_VOLUME_TYPE_UNKNOWN
        } else {
            let t = string_to_type(g, typestring);
            if t == MRI_VOLUME_TYPE_UNKNOWN {
                let _ = writeln!(io.out, "ERROR: typestring {typestring} unrecognized");
                return Ok(SurfVals::Null);
            }
            t
        };
        let Some(mut vals) = mri_read_type(g, io.out, io.err, io.env, dir, srcvalfile, srctype)?
        else {
            let _ = writeln!(
                io.out,
                "ERROR: could not read {srcvalfile} as type {srctype}"
            );
            return Ok(SurfVals::Null);
        };
        if vals.height != 1 || vals.depth != 1 {
            let reshapefactor = vals.height.wrapping_mul(vals.depth);
            let _ = writeln!(io.out, "Reshaping {reshapefactor}");
            let shape = [
                reshapefactor.wrapping_mul(vals.width),
                1,
                1,
                vals.nframes,
            ];
            // FreeSurfer goes on with what mri_reshape returns (NULL only for a count that cannot
            // change, which a reshape to one row never asks)
            match mri_reshape(g, io.out, io.err, &mut vals, shape)? {
                Some(m) => vals = m,
                None => return Ok(SurfVals::Null),
            }
        }
        if vals.width != surf.nvertices {
            let _ = writeln!(io.out, "ERROR: dimension inconsistency in source data");
            let _ = writeln!(
                io.out,
                "       Number of surface vertices = {}",
                surf.nvertices
            );
            let _ = writeln!(io.out, "       Number of value vertices = {}", vals.width);
            return Ok(SurfVals::Null);
        }
        vals
    };
    let _ = writeln!(io.out, "Done Loading {srcvalfile}");
    Ok(SurfVals::Vals(vals))
}

fn c_str(s: &[u8]) -> Vec<u8> {
    match s.iter().position(|&b| b == 0) {
        Some(n) => s[..n].to_vec(),
        None => s.to_vec(),
    }
}
