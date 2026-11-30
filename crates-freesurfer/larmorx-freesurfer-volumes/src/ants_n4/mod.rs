// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `AntsN4BiasFieldCorrectionFs` (queue item 3.2-18, wave 3.2's track C): FreeSurfer 8.2.0's
//! `AntsN4BiasFieldCorrectionFs/AntsN4BiasFieldCorrectionFs.cpp`, the N4 intensity correction
//! `mri_nu_correct.mni --ants-n4` runs (recon-all's `nu.mgz`), on ITK 4.13.2's filters as
//! larmorx's main package ports them (`larmorx_image`: the shrink, N4, the B-spline evaluation;
//! their 4.13.2 and 5.4.5 arithmetic is the same, `docs/findings/freesurfer-ants-n4.md`) and the
//! volume functions of `larmorx-freesurfer-volume`.
//!
//! - [`itk`]: the ITK side of the program (`toITKImage`, the shrink, N4, the full-resolution
//!   field, `Exp` and `Divide`, `loadITKImage`) and the exceptions ITK throws on the way.
//! - [`main`]: the program itself (`main`), its entry point [`main::run`].

pub mod itk;
pub mod main;
