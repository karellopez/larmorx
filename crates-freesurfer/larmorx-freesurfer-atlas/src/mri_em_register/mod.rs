// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mri_em_register` (FreeSurfer 8.2.0's `mri_em_register/`, queue items 3.3-11 to 3.3-13):
//! recon-all's "EM Registration", the linear registration of a head to an atlas
//! (`talairach.lta`, `talairach_with_skull.lta`) by maximizing the atlas's sample points' log
//! probability: a translation search, a nine-parameter search, then an EM alignment.
//!
//! [`main`] holds the program and its options, [`search`] the searches (`find_optimal_transform`,
//! `find_optimal_translation`, `find_optimal_linear_xform`, `register_mri`), [`emalign`] the EM
//! alignment (`MRIemAlign`).

pub mod emalign;
pub mod grid;
pub mod main;
pub mod search;
pub mod snap;
