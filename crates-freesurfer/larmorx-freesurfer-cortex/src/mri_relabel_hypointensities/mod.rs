// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mri_relabel_hypointensities` (queue item 3.5-01, track F): FreeSurfer 8.2.0's
//! `mri_relabel_hypointensities/mri_relabel_hypointensities.cpp`, which gives the cortex voxels
//! inside the white surface the hypointensities' label (recon-all: `mri_relabel_hypointensities
//! aseg.presurf.mgz ../surf aseg.presurf.hypos.mgz`).
//!
//! - [`main`] holds the program (`main`, `get_option`, `print_usage`, `relabel_hypointensities`,
//!   `relabel_hypointensities_neighboring_gray`) and its entry point [`main::run`].

pub mod main;
