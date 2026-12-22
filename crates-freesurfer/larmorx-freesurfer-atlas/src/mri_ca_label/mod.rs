// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mri_ca_label` (FreeSurfer 8.2.0's `mri_ca_label/`, queue items 3.6-07 to 3.6-10; track A, from
//! relay 79): recon-all's "CA Label", the subcortical labels of a head (`aseg.auto_noCCseg.mgz`)
//! from the atlas and the nonlinear morph.
//!
//! [`unlikely`] and [`edit`] hold the program's own steps on recon-all's call, [`insert`],
//! [`bigvent`], [`temporal`], [`wmsa`], [`ventfix`] and [`aqueduct`] its options' (relay 80); the labelling, its Markov field and the
//! topology rule are fs.gca's (`larmorx_freesurfer_gca::gcalabel`, `gibbs`, `label_topology`).

pub mod aqueduct;
pub mod bigvent;
pub mod edit;
pub mod insert;
pub mod main;
pub mod temporal;
pub mod unlikely;
pub mod ventfix;
pub mod wmsa;
