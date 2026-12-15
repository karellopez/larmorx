// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mri_tessellate` (queue item 3.4-13, wave 3.4's first program, track C): FreeSurfer 8.2.0's
//! `mri_tessellate/mri_tessellate.cpp`, which writes the surface of a label's voxels: a quadrangle
//! for every face where a voxel of the label meets one that is not (recon-all: the filled volume's
//! hemisphere label, `filled-pretess255.mgz 255 ../surf/lh.orig.nofix` and the same with 127).
//!
//! - [`main`]: the program (`main`, `get_option`, `read_images`, `remove_non_hippo_voxels`,
//!   `usage_exit`), its entry point [`main::run`];
//! - [`surface`]: `make_surface` (the corners and quadrangles, slice by slice) and
//!   `write_binary_surface` (the quadrangle file of floats with its tags).

pub mod main;
pub mod surface;
