// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mris_sphere` (queue item 3.4-17, wave 3.4, track D's relay 72): FreeSurfer 8.2.0's
//! `mris_sphere/mris_sphere.cpp`, which maps a surface onto a sphere with the least metric
//! distortion (fs.deform's `MRISquickSphere` with `-q`, `MRISunfold` otherwise).

pub mod main;
