// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mri_watershed` (`mri_watershed/mri_watershed.cpp`, queue items 3.6-02 to 3.6-06): the
//! classic stream's skull strip. The program ([`main`]), its state ([`types`]), the atlas's
//! functions ([`atlas`]), the watershed's first steps ([`presort`]) and the strip's driver
//! ([`strip`]); the template deformation ([`template`], with its loops in [`fit`], the tissues'
//! values in [`local`], the shape's check in [`validate`], the last fit in [`fine`], and what they
//! share in [`geom`]).

pub mod analyze;
pub mod atlas;
pub mod fine;
pub mod fit;
pub mod geom;
pub mod local;
pub mod main;
pub mod postanalyze;
pub mod presort;
pub mod strip;
pub mod template;
pub mod types;
pub mod validate;
pub mod vox;
