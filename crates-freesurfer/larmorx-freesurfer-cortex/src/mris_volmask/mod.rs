// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mris_volmask` (queue item 3.5-19): the cortical ribbon's mask from the white and pial surfaces; the
//! distances and the inside test are fs.surf's `distfield` and `obbtree`, the edited aseg its `ribbonseg`.

pub mod main;
pub mod options;
pub mod signed;
