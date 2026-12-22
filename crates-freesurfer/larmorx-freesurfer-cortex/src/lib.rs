// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! larmorx-freesurfer-cortex: wave 3.5's programs of FreeSurfer 8.2.0's replica
//! (docs/freesurfer/waves.md section 4): placement, registration, parcellation and statistics
//! (`mris_place_surface`, `mris_register`, `mris_ca_label`, `mris_anatomical_stats`, ...),
//! fMRIPrep's surface programs and `bbregister` with `mri_segreg`.
//!
//! Translated from FreeSurfer's source under FreeSurfer's licence (`crates-freesurfer/LICENSE`);
//! larmorx (Apache-2.0) never links this crate: it runs the `larmorx-freesurfer` program as a
//! separate process (`docs/licensing.md`). Its programs so far: `mris_autodet_gwstats` (queue item
//! 3.5-06), `mris_curvature` (3.5-12), `mris_jacobian` (3.5-15), `mrisp_paint` (3.5-16),
//! `mris_ca_label` (3.5-17), `mris_volmask` (3.5-19), `mri_surf2surf` (3.5-23);
//! `PROVENANCE.md` lists what each item translates (`docs/freesurfer/queue.md`).
//!
//! [`PROGRAMS`] lists the programs of this crate that `larmorx-freesurfer` runs (one line each).
#![forbid(unsafe_code)]

use larmorx_freesurfer_core::run::Program;

pub mod autodet;
pub mod mri_surf2surf;
pub mod mris_autodet_gwstats;
pub mod mris_ca_label;
pub mod mris_curvature;
pub mod mris_jacobian;
pub mod mris_volmask;
pub mod mrisp_paint;
pub mod program;
pub mod stdout;

/// The programs of this crate, by their original names.
pub const PROGRAMS: &[Program] = &[
    Program {
        name: mris_autodet_gwstats::main::NAME,
        run: mris_autodet_gwstats::main::run,
    },
    Program {
        name: mris_curvature::main::NAME,
        run: mris_curvature::main::run,
    },
    Program {
        name: mris_jacobian::main::NAME,
        run: mris_jacobian::main::run,
    },
    Program {
        name: mrisp_paint::main::NAME,
        run: mrisp_paint::main::run,
    },
    Program {
        name: mris_ca_label::main::NAME,
        run: mris_ca_label::main::run,
    },
    Program {
        name: mris_volmask::main::NAME,
        run: mris_volmask::main::run,
    },
    Program {
        name: mri_surf2surf::main::NAME,
        run: mri_surf2surf::main::run,
    },
];
