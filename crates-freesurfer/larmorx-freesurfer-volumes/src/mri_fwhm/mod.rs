// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mri_fwhm` (`mri_fwhm/mri_fwhm.cpp`, relay 8 of track G; `bbregister --fwhm` starts it): the
//! smoothness of a time series or of a stack of volumes, and the smoothing by, or to, a given
//! width.
//!
//! - [`options`]: the command line, its checks, the usage, the report (`dump_options`).
//! - [`main`]: the program and `MRImaskedGaussianSmoothTo`'s search.

pub mod main;
pub mod options;
