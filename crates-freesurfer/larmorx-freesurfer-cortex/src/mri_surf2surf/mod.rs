// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mri_surf2surf` (queue item 3.5-23): values, positions, normals, areas or annotations of a surface
//! taken to another surface by their registrations, smoothed, moved by a registration; the mapping
//! and the smoothing are fs.surf's `resample` and `surfsmooth`.

pub mod main;
pub mod options;
