// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! An error of the caller's own in the deformation's sum (relay 79 of track C, for `mris_register
//! -L`): FreeSurfer's `gMRISexternalSSE`, a function the program hangs in the library, which
//! `MRIScomputeSSE` (`utils/mrisurf_sseTerms.cpp` lines 2968-2976) adds first and the rigid searches
//! add to each rotation's error. No other caller sets one.

use std::fmt;

use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::Fatal;
use larmorx_freesurfer_surf::coords::Io;
use larmorx_freesurfer_surf::mris::Mris;

use crate::parms::IntegrationParms;

/// The caller's function: the surface and `l_external` in, the error out.
type Error = dyn FnMut(&mut Globals, &mut Io, &Mris, f32) -> Result<f64, Fatal>;

/// `gMRISexternalSSE`.
pub struct ExternalSse(pub Box<Error>);

impl fmt::Debug for ExternalSse {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("ExternalSse")
    }
}

/// The caller's error of the surface as it stands; 0 without one.
pub fn external_sse(
    g: &mut Globals,
    io: &mut Io,
    mris: &Mris,
    parms: &mut IntegrationParms,
) -> Result<f64, Fatal> {
    let l_external = parms.l_external;
    match parms.external_sse.as_mut() {
        None => Ok(0.0),
        Some(f) => (f.0)(g, io, mris, l_external),
    }
}
