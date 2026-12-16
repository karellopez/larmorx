// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mris_extract_main_component` (queue item 3.4-14, track C): FreeSurfer 8.2.0's
//! `mri_mc/mris_extract_main_component.cpp`, which keeps a surface's largest connected component
//! (recon-all: `../surf/lh.orig.nofix ../surf/lh.orig.nofix` after `mri_tessellate`, and the same
//! with `rh.`).
//!
//! - [`main`]: the program (`main`, `usage_exit`), its entry point [`main::run`]; the component
//!   itself is fs.deform's `larmorx_freesurfer_deform::extract` (`MRISextractMainComponent`).

pub mod main;
