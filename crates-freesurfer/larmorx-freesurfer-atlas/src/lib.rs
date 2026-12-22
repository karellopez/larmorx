// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! larmorx-freesurfer-atlas: wave 3.3's programs and wave 3.6's `mri_ca_label` of FreeSurfer
//! 8.2.0's replica (docs/freesurfer/waves.md section 4): the atlas programs (`mri_em_register`,
//! `mri_ca_normalize`, `mri_ca_register`, `mri_ca_label`).
//!
//! Translated from FreeSurfer's source under FreeSurfer's licence (`crates-freesurfer/LICENSE`);
//! larmorx (Apache-2.0) never links this crate: it runs the `larmorx-freesurfer` program as a
//! separate process (`docs/licensing.md`). Its queue items (`docs/freesurfer/queue.md`) bring the
//! code: so far `mri_em_register` (3.3-11 to 3.3-13, track C's relay 57) and `mri_ca_normalize`
//! (3.3-14, track D's relay 62) `mri_ca_register`'s program (3.3-17, track A's relay 68) and `mri_ca_label` (3.6-07 to 3.6-10,
//! track A from relay 79); `PROVENANCE.md` lists what each item translates.
//!
//! [`PROGRAMS`] lists the programs of this crate that `larmorx-freesurfer` runs (one line each).
#![forbid(unsafe_code)]

use larmorx_freesurfer_core::run::Program;

pub mod mri_ca_label;
pub mod mri_ca_normalize;
pub mod mri_ca_register;
pub mod mri_em_register;
pub mod views;

/// The programs of this crate, by their original names.
pub const PROGRAMS: &[Program] = &[
    Program {
        name: mri_em_register::main::NAME,
        run: mri_em_register::main::run,
    },
    Program {
        name: mri_ca_normalize::main::NAME,
        run: mri_ca_normalize::main::run,
    },
    Program {
        name: mri_ca_register::main::NAME,
        run: mri_ca_register::main::run,
    },
    Program {
        name: mri_ca_label::main::NAME,
        run: mri_ca_label::main::run,
    },
];
