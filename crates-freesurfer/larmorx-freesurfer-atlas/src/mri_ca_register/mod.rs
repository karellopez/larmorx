// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mri_ca_register` (FreeSurfer 8.2.0's `mri_ca_register/`, queue items 3.3-15 to 3.3-19; track
//! A's relays 63 to 68): recon-all's "CA Reg", the nonlinear registration of a head to the
//! atlas (`transforms/talairach.m3z`): a GCA morph initialised from the atlas and the linear
//! transform, then the multiscale registrations of fs.gca (`GCAMregister`).
//!
//! [`main`] holds the program and its options; the registration itself is fs.gca's
//! (`larmorx_freesurfer_gca::gcam_register` and the modules it calls).

pub mod main;
