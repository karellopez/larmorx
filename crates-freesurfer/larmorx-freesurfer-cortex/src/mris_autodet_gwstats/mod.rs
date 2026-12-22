// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mris_autodet_gwstats` (queue item 3.5-06, track F): FreeSurfer 8.2.0's
//! `mris_make_surfaces/mris_autodet_gwstats.cpp`, which measures the gray and white matter's
//! intensities at a surface and writes the limits `mris_place_surface` places the white and pial
//! surfaces with (recon-all: `mris_autodet_gwstats --o ../surf/autodet.gw.stats.lh.dat --i
//! brain.finalsurfs.mgz --wm wm.mgz --surf ../surf/lh.orig.premesh`, and the same with `rh`).
//!
//! - [`main`] holds the program (`main`, `parse_commandline`, `check_options`, `print_usage`) and
//!   its entry point [`main::run`];
//! - the statistics are the crate's [`crate::autodet`] (`AutoDetGWStats`,
//!   `MRIScomputeClassModes`).

pub mod main;
