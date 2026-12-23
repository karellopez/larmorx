// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mris_curvature_stats` (queue item 3.5-18, track F): FreeSurfer 8.2.0's
//! `mris_curvature_stats/mris_curvature_stats.cpp`, which reports the mean, the extremes, the
//! surface integrals and a histogram of a surface's curvature files and of its own principal
//! curvatures and functions of them, and writes those (recon-all: `mris_curvature_stats -m
//! --writeCurvatureFiles -G -o ../stats/lh.curv.stats -F smoothwm <subject> lh curv sulc`, and the
//! same with `rh`).
//!
//! - [`main`] holds the program (`main`, the output files) and its entry point [`main::run`];
//! - [`options`] the command line (`get_option`, `print_help`);
//! - [`stats`] one map's statistics (`MRIS_curvatureStats_analyze` and what it calls);
//! - [`filters`] the label's and the filters' excluded vertices.
//! - The curvatures themselves (`MRIScomputeSecondFundamentalForm`, its discrete form,
//!   `MRISuse...Curvature`) are fs.surf's.

pub mod filters;
pub mod main;
pub mod options;
pub mod stats;
