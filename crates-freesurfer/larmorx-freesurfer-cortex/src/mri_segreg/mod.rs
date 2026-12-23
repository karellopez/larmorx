// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mri_segreg` (queue item 3.5-25): a volume registered to a subject's white surfaces by the contrast
//! across them (boundary-based registration; `bbregister`'s optimiser).

pub mod cost;
pub mod main;
pub mod options;
pub mod surfs;
