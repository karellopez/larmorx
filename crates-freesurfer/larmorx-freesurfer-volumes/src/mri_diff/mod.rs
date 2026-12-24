// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mri_diff`: whether two volumes, or two morphs, differ, and how (queue item N-09;
//! `mri_diff/mri_diff.cpp`).

pub mod main;
pub mod morphs;
pub mod options;
pub mod voxels;
