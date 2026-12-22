// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mrisp_paint` (queue item 3.5-16, track F): FreeSurfer 8.2.0's `mrisp_paint/mrisp_paint.cpp`,
//! which samples a map on the sphere (a registration template) at a surface's vertices and writes
//! the values as a curvature (recon-all: `mrisp_paint -a 5
//! $FREESURFER_HOME/average/lh.folding.atlas.acfb40.noaparc.i12.2016-08-02.tif#6 ../surf/lh.sphere.reg
//! ../surf/lh.avg_curv`, and the same with `rh`).
//!
//! - [`main`] holds the program (`main`, `get_option`, `usage_exit`, `print_usage`,
//!   `print_help`, `print_version`) and its entry point [`main::run`].
//! - The map and its sampling are fs.surf's (`larmorx_freesurfer_surf::mrisp`, `utils/mrisp.cpp`),
//!   the fields' names `larmorx_freesurfer_surf::field_code`.

pub mod main;
