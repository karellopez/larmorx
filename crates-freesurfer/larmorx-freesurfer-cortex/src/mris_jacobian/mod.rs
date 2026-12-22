// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mris_jacobian` (queue item 3.5-15, track F): FreeSurfer 8.2.0's
//! `mris_jacobian/mris_jacobian.cpp`, which writes each vertex's area ratio between a surface and
//! its mapped positions as a curvature (recon-all: `mris_jacobian ../surf/lh.white.preaparc
//! ../surf/lh.sphere.reg ../surf/lh.jacobian_white`, and the same with `rh`).
//!
//! - [`main`] holds the program (`main`, `get_option`, `usage_exit`, `print_usage`,
//!   `print_help`, `print_version`, `compute_area_ratios`, `log_ratios`, `invert_ratios`) and its
//!   entry point [`main::run`].

pub mod main;
