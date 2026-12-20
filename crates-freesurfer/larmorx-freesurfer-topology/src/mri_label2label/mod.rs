// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mri_label2label` (queue item 3.4-29, track C): FreeSurfer 8.2.0's
//! `mri_label2label/mri_label2label.cpp`, which maps a label from one subject to another through
//! the surface registration or a volume transform (recon-all: the 72 `fsaverage` labels of each
//! subject, `--srcsubject fsaverage --srclabel <SD>/fsaverage/label/lh.BA1_exvivo.label
//! --trgsubject <subject> --trglabel ./lh.BA1_exvivo.label --hemi lh --regmethod surface`, and
//! `--label-cortex ../surf/lh.white.preaparc aseg.presurf.mgz 1 ../label/lh.cortex+hipamyg.label`;
//! `defect2seg`'s `--label-cortex <surf> <aseg> 0 <label>`).
//!
//! - [`options`]: the command line (`parse_commandline`, `check_options`, `dump_options`, the
//!   usage and help).
//! - [`main`]: the program (`main`, `AnnotFillHoles`, the stand-alone options), its entry point
//!   [`main::run`].

pub mod main;
pub mod options;
