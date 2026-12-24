// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! larmorx-freesurfer-recon: wave 3.7 of FreeSurfer 8.2.0's replica (docs/freesurfer/waves.md
//! section 4): `recon-all` (its steps, flags, checks, logs and the resume logic sMRIPrep uses) and
//! its helpers, which run the other crates' programs in-process.
//!
//! Translated from FreeSurfer's source under FreeSurfer's licence (`crates-freesurfer/LICENSE`);
//! larmorx (Apache-2.0) never links this crate: it runs the `larmorx-freesurfer` program as a
//! separate process (`docs/licensing.md`); `PROVENANCE.md` lists what each queue item translates.
//!
//! [`PROGRAMS`] lists the programs of this crate that `larmorx-freesurfer` runs (one line each).
#![forbid(unsafe_code)]

pub mod common;
pub mod csvprint;
pub mod fs_check_os;
pub mod fs_check_version;
pub mod fsr_checkxopts;
pub mod longitudinal;
pub mod mri_seg_diff;
pub mod rca_config;
pub mod rca_config2csh;
pub mod recon_all;
pub mod registry;
pub mod runner;
pub mod update_needed;
pub mod yaml;

use larmorx_freesurfer_core::run::Program;

/// The programs of this crate, by their original names.
pub const PROGRAMS: &[Program] = &[
    Program {
        name: mri_seg_diff::main::NAME,
        run: mri_seg_diff::run,
    },
    Program {
        name: rca_config::NAME,
        run: rca_config::run,
    },
    Program {
        name: rca_config2csh::NAME,
        run: rca_config2csh::run,
    },
    Program {
        name: fsr_checkxopts::NAME,
        run: fsr_checkxopts::run,
    },
    Program {
        name: update_needed::NAME,
        run: update_needed::run,
    },
    Program {
        name: fs_check_version::NAME,
        run: fs_check_version::run,
    },
    Program {
        name: fs_check_os::NAME,
        run: fs_check_os::run,
    },
    Program {
        name: csvprint::NAME,
        run: csvprint::run,
    },
    Program {
        name: longitudinal::rca_long_tp_init::NAME,
        run: longitudinal::rca_long_tp_init::run,
    },
    Program {
        name: longitudinal::rca_base_init::NAME,
        run: longitudinal::rca_base_init::run,
    },
    Program {
        name: longitudinal::longmc::NAME,
        run: longitudinal::longmc::run,
    },
    Program {
        name: longitudinal::mri_add_new_tp::NAME,
        run: longitudinal::mri_add_new_tp::run,
    },
    Program {
        name: longitudinal::make_upright::NAME,
        run: longitudinal::make_upright::run,
    },
    Program {
        name: longitudinal::fname2stem::NAME,
        run: longitudinal::fname2stem::run,
    },
    Program {
        name: recon_all::NAME,
        run: recon_all::run,
    },
];
