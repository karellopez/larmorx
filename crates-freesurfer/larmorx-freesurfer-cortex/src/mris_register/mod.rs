// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mris_register` (queue items 3.5-13 and 3.5-14, wave 3.5; relay 78 of track C): FreeSurfer
//! 8.2.0's `mris_register/mris_register.cpp`, which registers a subject's sphere to an average
//! subject's folding (fs.deform's `MRISregister`).

pub mod held;
pub mod main;
