// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mri_ca_normalize` (FreeSurfer 8.2.0's `mri_ca_normalize/`, queue item 3.3-14; track D's
//! relay 62): recon-all's "CA Normalize", the intensity normalization of `nu.mgz` into `norm.mgz`
//! by control points in the atlas's white matter structures (`ctrl_pts.mgz`).
//!
//! [`main`] holds the program and its options, [`control`] the control points
//! (`find_control_points`, `discard_unlikely_control_points`, the control-point volume), [`seg`]
//! the segmentation-driven normalization (`-seg`, `-aseg`, `-long`).

pub mod control;
pub mod main;
pub mod seg;
