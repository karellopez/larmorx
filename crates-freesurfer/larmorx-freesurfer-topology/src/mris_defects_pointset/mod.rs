// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mris_defects_pointset` (queue item 3.4-30, track C): FreeSurfer 8.2.0's
//! `mris_defects_pointset/mris_defects_pointset.cpp`, which writes the centroid of each
//! topological defect of a surface as a point set (recon-all, through `defect2seg --s <subject>
//! --cortex`: `-s surf/lh.orig.nofix -d surf/lh.defect_labels -o surf/lh.defects.pointset --label
//! label/lh.nofix.cortex.label`, and the same with `rh.`).
//!
//! - [`main`]: the program (`main` and its `sras2ras`), its entry point [`main::run`].

pub mod main;
