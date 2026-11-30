// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `AntsDenoiseImageFs` (queue item 3.2-30, wave 3.2's track C): FreeSurfer 8.2.0's
//! `AntsDenoiseImageFs/AntsDenoiseImageFs.cpp`, the adaptive non-local means denoiser recon-all
//! runs on `brain.mgz` (`antsdn.brain.mgz`), on larmorx-image's port of the denoiser
//! (`larmorx_image::adaptive_denoising`, ITKAdaptiveDenoising's filter, which FreeSurfer's copy
//! computes the same way: `docs/findings/freesurfer-ants-denoise.md`).
//!
//! - [`main`]: the program itself (`main`), its entry point [`main::run`].

pub mod main;
