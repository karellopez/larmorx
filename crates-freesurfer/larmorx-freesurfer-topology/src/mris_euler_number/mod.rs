// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mris_euler_number` (queue item 3.4-25, track C): FreeSurfer 8.2.0's
//! `mris_euler_number/mris_euler_number.cpp`, which prints a surface's Euler number, its holes and
//! its total defect index (recon-all: `mris_euler_number ../surf/lh.orig.premesh` after
//! `mris_fix_topology`, and the same with `rh.`), with `-o` (the holes into a file) and `-p` (the
//! links that leave a vertex's tangent plane too steeply removed, the counts again and the patch
//! written beside the input).
//!
//! - [`main`] holds the program (`main`, `get_option`, `usage_exit`, `print_usage`, `print_help`,
//!   `print_version`) and its entry point [`main::run`];
//! - [`remove_defects`] holds `MRISremoveTopologicalDefects` (`utils/mrisurf_deform.cpp`), which
//!   only this program calls.
//!
//! The counts are fs.surf's `larmorx_freesurfer_surf::toprest` (`MRIScomputeEulerNumber`,
//! `MRIStopologicalDefectIndex`, `mrisRemoveLink`), the tangent planes its `props`
//! (`mrisComputeTangentPlanes`), the patch its `valfile` (`MRISwritePatch`).

pub mod main;
pub mod remove_defects;
