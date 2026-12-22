// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! larmorx-freesurfer-classic: wave 3.6's programs of FreeSurfer 8.2.0's replica
//! (docs/freesurfer/waves.md section 4): the classic stream's own programs (`mri_watershed`,
//! `talairach_afd`, `mri_matrix_multiply`, `fs_temp_dir`, the scripts of the Talairach chain;
//! Washington University's 4dfp tools have a clean room only, in the main package).
//!
//! Translated from FreeSurfer's source under FreeSurfer's licence (`crates-freesurfer/LICENSE`);
//! larmorx (Apache-2.0) never links this crate: it runs the `larmorx-freesurfer` program as a
//! separate process (`docs/licensing.md`). `PROVENANCE.md` lists what each queue item
//! (`docs/freesurfer/queue.md`) translates.
//!
//! [`PROGRAMS`] lists the programs of this crate that `larmorx-freesurfer` runs (one line each).
#![forbid(unsafe_code)]

use larmorx_freesurfer_core::run::Program;

pub mod avi2talxfm;
pub mod extract_talairach_avi_qa;
pub mod fs_temp_dir;
pub mod mri_matrix_multiply;
pub mod mri_watershed;
pub mod small;
pub mod talairach_afd;

/// The programs of this crate, by their original names.
pub const PROGRAMS: &[Program] = &[
    Program {
        name: mri_watershed::main::NAME,
        run: mri_watershed::main::run,
    },
    Program {
        name: talairach_afd::main::NAME,
        run: talairach_afd::main::run,
    },
    Program {
        name: mri_matrix_multiply::main::NAME,
        run: mri_matrix_multiply::main::run,
    },
    Program {
        name: fs_temp_dir::main::NAME,
        run: fs_temp_dir::main::run,
    },
    Program {
        name: avi2talxfm::main::NAME,
        run: avi2talxfm::main::run,
    },
    Program {
        name: extract_talairach_avi_qa::main::NAME,
        run: extract_talairach_avi_qa::main::run,
    },
];
