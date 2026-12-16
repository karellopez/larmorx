// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mris_smooth` (queue item 3.4-15, wave 3.4, track D's relay 66): FreeSurfer 8.2.0's
//! `mris_smooth/mris_smooth.cpp`, which smooths a surface's tessellation and writes its mean
//! curvature and vertex areas (recon-all: `-nw -seed 1234 ../surf/lh.orig.nofix
//! ../surf/lh.smoothwm.nofix` and `-n 3 -nw -seed 1234 ../surf/lh.white.preaparc
//! ../surf/lh.smoothwm`, and the same for `rh`).
//!
//! - [`main`]: the program (`main`, `get_option`, `print_usage`, `print_help`, `print_version`),
//!   its entry point [`main::run`];
//! - [`curvature`]: the program's own functions on curvatures (`MRISfindCurvatureThreshold`,
//!   `MRIShistoThresholdGaussianCurvatureToMarked`, `MRISthresholdGaussianCurvatureToMarked`,
//!   `count_big_curvatures`), for its `-gt` and `-g` paths.

pub mod curvature;
pub mod main;
