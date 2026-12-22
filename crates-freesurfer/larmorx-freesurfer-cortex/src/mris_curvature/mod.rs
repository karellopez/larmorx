// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mris_curvature` (queue item 3.5-12, track F): FreeSurfer 8.2.0's
//! `mris_curvature/mris_curvature.cpp`, which computes a surface's curvatures and writes them
//! beside it (recon-all: `mris_curvature -w -seed 1234 lh.white.preaparc` and `mris_curvature
//! -seed 1234 -thresh .999 -n -a 5 -w -distances 10 10 lh.inflated`, and the same with `rh`).
//!
//! - [`main`] holds the program (`main`, `get_option`, `usage_exit`, `print_help`,
//!   `print_version`, the `-curvs` branch) and its entry point [`main::run`];
//! - [`neighbors`] holds `MRIScomputeNeighbors` (`-distance`), which only this program has.
//!
//! The curvatures are fs.surf's (`MRIScomputeSecondFundamentalFormThresholded`,
//! `MRISsampleAtEachDistance`, `MRIScomputeCurvatureIndices`, `MRIStotalVariation`, the
//! `MRISuse*` selections, `MRISaverageCurvatures`, `MRISnormalizeCurvature`,
//! `MRISwriteCurvature`).

pub mod main;
pub mod neighbors;
