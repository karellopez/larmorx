// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mris_expand` (queue item 3.5-24, track G): a surface expanded outwards by a distance or by a share
//! of the cortical thickness, smooth and through none of its own faces (sMRIPrep's midthickness surface:
//! `mris_expand -thickness lh.white 0.5 lh.midthickness`).

pub mod main;
