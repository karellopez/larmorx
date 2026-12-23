// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mri_brainvol_stats` (queue item 3.5-03, track F): FreeSurfer 8.2.0's
//! `mri_brainvol_stats/mri_brainvol_stats.cpp`, which counts a subject's brain volumes and keeps
//! them in `stats/brainvol.stats` (recon-all: `mri_brainvol_stats --subject <subject>`).
//!
//! - [`main`] holds the program and its entry point [`main::run`]; the statistics are fs.surf's
//!   (`larmorx_freesurfer_surf::brainvol`), the file fs.volume's (`cma`).

pub mod main;
