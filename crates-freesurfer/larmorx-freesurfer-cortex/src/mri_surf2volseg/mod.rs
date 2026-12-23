// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mri_surf2volseg` (queue item 3.5-02, track F): FreeSurfer 8.2.0's
//! `mri_aparc2aseg/mri_surf2volseg.cpp`, a segmentation's cortex and white matter labelled again
//! from the ribbon or from the surfaces' annotations (recon-all: `aseg.mgz` from
//! `aseg.presurf.hypos.mgz` and the ribbon; `aparc+aseg.mgz` and the other atlases' from
//! `aseg.mgz`; `wmparc.mgz` from `aparc+aseg.mgz`).
//!
//! - [`main`] holds the program (`main`, `LoadData`, `RelabelSegVol`) and its entry point
//!   [`main::run`];
//! - [`options`] the command line (`parse_commandline`, `check_options`, the help);
//! - [`relabel`] a voxel's new label (`RelabelSegVox`, `RelabelSegVoxWithRibbon`,
//!   `RelabelSegVoxWithSurf`, `GetClosestVertexNo`, `GetNearestVertexWithAnnot`).
//! - The constructor with a subject's paths (`SetSubjectPaths`), which no call reaches, is not
//!   translated.

pub mod main;
pub mod options;
pub mod relabel;
