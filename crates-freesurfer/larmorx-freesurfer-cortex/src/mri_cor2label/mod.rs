// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mri_cor2label` (queue item 3.5-05, track F): FreeSurfer 8.2.0's
//! `mri_cor2label/mri_cor2label.cpp`, the voxels of a volume, or the vertices of a surface overlay,
//! of one value or above a threshold made into a label (`label-cortex`, in recon-all:
//! `mri_cor2label --i <mask> --l <label> --surf-path <white surface> --id 1 --thresh 0.5`).
//!
//! - [`main`] holds the program (`main`, `GetOptThresh`) and its entry point [`main::run`];
//! - [`options`] the command line (`parse_commandline`, `check_options`, the usage and help).

pub mod main;
pub mod options;
