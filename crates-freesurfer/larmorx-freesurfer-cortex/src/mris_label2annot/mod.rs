// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mris_label2annot` (queue item 3.5-21, track F): FreeSurfer 8.2.0's
//! `mris_label2annot/mris_label2annot.cpp`, a set of surface labels made into an annotation
//! (recon-all: `mris_label2annot --s <subject> --hemi lh --ctab <table> --l lh.BA1_exvivo.label ...
//! --a BA_exvivo --maxstatwinner --noverbose`).
//!
//! - [`main`] holds the program (`main`, `dump_options`, `label2annotationV2`,
//!   `dilate_label_into_unknown`) and its entry point [`main::run`];
//! - [`options`] the command line (`parse_commandline`, `check_options`, the usage and help).
//! - `label2annotation`, the older function no call reaches, is not translated.

pub mod main;
pub mod options;
