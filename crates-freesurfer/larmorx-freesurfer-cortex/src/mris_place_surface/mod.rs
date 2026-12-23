// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mris_place_surface` (queue items 3.5-07 to 3.5-11, track D): FreeSurfer 8.2.0's
//! `mris_make_surfaces/mris_place_surface.cpp`, which places the white and pial surfaces on the
//! intensity's gradients (recon-all's `white.preaparc`, `white` and `pial.T1`) and computes the
//! curvature, area and thickness maps of the placed surfaces (`--curv-map`, `--area-map`,
//! `--thickness`).
//!
//! - [`main`]: the program from the surface's reading to its writing and the entry point
//!   [`main::run`];
//! - [`options`]: the options, their values and `check_options`;
//! - [`modes`]: the three modes that compute one map and end;
//! - [`preproc`]: the intensity volume's preprocessing (the clipped white matter, the bright
//!   voxels masked, `--restore-255`, `--fill-lat-vents`);
//! - [`rip`]: `RIP_MNGR`, the vertices that must not move, and the medial wall pinned to the white
//!   surface;
//! - [`stats`]: `AutoDetGWStats`' reader and its detection from a subject;
//! - [`targets`]: the targets on a distance map (`--cover-seg`, `--cbv-zero`);
//! - [`multimodal`]: the pial targets on a T2 or FLAIR volume (`--mmvol`);
//! - [`refine`]: the pial targets on several volumes (`--mm-refine`).
//!
//! The target intensities are fs.deform's (`larmorx_freesurfer_deform::border`), the midline's
//! freeze fs.surf's (`larmorx_freesurfer_surf::ripmidline`).

pub mod main;
pub mod mmrange;
pub mod modes;
pub mod multimodal;
pub mod options;
pub mod preproc;
pub mod refine;
pub mod rip;
pub mod stats;
pub mod targets;
