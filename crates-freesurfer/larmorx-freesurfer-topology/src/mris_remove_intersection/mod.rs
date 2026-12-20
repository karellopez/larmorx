// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mris_remove_intersection` (queue item 3.4-33, track C): FreeSurfer 8.2.0's
//! `mris_fix_topology/mris_remove_intersection.cpp`, which removes a surface's self-intersections
//! by soap-bubble smoothing (recon-all: `../surf/lh.orig ../surf/lh.orig` after
//! `mris_fix_topology`, and the same with `rh.`), with three stand-alone options: `-map` (a map of
//! the intersecting vertices), `-notches` (`GetNotches`: the notches of a white surface as a point
//! set and a cluster volume) and `-remove-hah` (high-angle hinges smoothed away).
//!
//! - [`main`] holds the program (`main`, `get_option`, `usage_exit`, `print_usage`, `print_help`,
//!   `print_version`) and its entry point [`main::run`];
//! - [`notches`] holds `GetNotches`.
//!
//! The removal itself is fs.deform's `larmorx_freesurfer_deform::intersect`
//! (`MRISremoveIntersections`), the hinges' `larmorx_freesurfer_deform::hinges`
//! (`MRISremoveHighAngleHinges`).

pub mod main;
pub mod notches;
