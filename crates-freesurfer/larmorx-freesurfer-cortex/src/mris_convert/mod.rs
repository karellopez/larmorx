// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mris_convert` (queue item 3.5-22, track F): FreeSurfer 8.2.0's `mris_convert/mris_convert.cpp`, a
//! surface, its overlays, labels and annotations written in another format or space (`vertexvol`,
//! in recon-all: `mris_convert --volume <subject> <hemi> <output>`; fMRIPrep: a surface or an overlay
//! as GIFTI).
//!
//! - [`main`] holds the program (`main` and the converters) and its entry point [`main::run`];
//! - [`options`] the command line (`get_option`, `check_options`, the help);
//! - [`direct`] the options that do their work at once and end the program (`--volume`, `--area`, ...).
//! - The overlays read and written together, the finer surface and the moves between spaces are
//!   fs.surf's `overlay` and `upsample`.

pub mod direct;
pub mod main;
pub mod options;
