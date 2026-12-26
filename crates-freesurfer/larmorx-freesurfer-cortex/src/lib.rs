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
//! 3.5-06), `mris_curvature` (3.5-12), `mris_register` (3.5-13 and 3.5-14, in part), `mris_jacobian`
//! (3.5-15), `mrisp_paint` (3.5-16), `mris_ca_label` (3.5-17), `mris_curvature_stats` (3.5-18),
//! `mris_volmask` (3.5-19), `mris_anatomical_stats` (3.5-20), `mri_surf2surf` (3.5-23),
//! `mri_segreg` (3.5-25), `bbregister` (3.5-34) with `fslregister` and `mni152reg`,
//! `mri_brainvol_stats` (3.5-03), `mri_relabel_hypointensities` (3.5-01), `mris_label2annot` (3.5-21),
//! `mri_surf2volseg` (3.5-02), `mri_cor2label` (3.5-05), `mris_convert` (3.5-22), `mris_place_surface`
//! (3.5-07 to 3.5-11, in part), `mri_vol2surf` (3.5-04), and the tcsh scripts of [`scripts`];
//! `mri_surf2volseg` (3.5-02), `mri_cor2label` (3.5-05), `mris_convert` (3.5-22), `mri_vol2surf`
//! (3.5-04), `mris_place_surface` (3.5-07 to 3.5-11, in part), and the tcsh scripts of [`scripts`];
//! `PROVENANCE.md` lists what each item translates
//! (3.5-07 to 3.5-11); `PROVENANCE.md` lists what each item translates
//! (`docs/freesurfer/queue.md`).
//!
//! [`PROGRAMS`] lists the programs of this crate that `larmorx-freesurfer` runs (one line each).
#![forbid(unsafe_code)]

use larmorx_freesurfer_core::run::Program;

pub mod autodet;
pub mod bbregister;
pub mod cmdline;
pub mod fslregister;
pub mod mni152reg;
pub mod mri_brainvol_stats;
pub mod mri_cor2label;
pub mod mri_relabel_hypointensities;
pub mod mri_segreg;
pub mod mri_surf2surf;
pub mod mri_surf2volseg;
pub mod mri_vol2surf;
pub mod mris_anatomical_stats;
pub mod mris_autodet_gwstats;
pub mod mris_ca_label;
pub mod mris_convert;
pub mod mris_curvature;
pub mod mris_curvature_stats;
pub mod mris_expand;
pub mod mris_jacobian;
pub mod mris_label2annot;
pub mod mris_place_surface;
pub mod mris_register;
pub mod mris_volmask;
pub mod mrisp_paint;
pub mod program;
pub mod scripts;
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
        name: mris_place_surface::main::NAME,
        run: mris_place_surface::main::run,
    },
    Program {
        name: mris_register::main::NAME,
        run: mris_register::main::run,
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
    Program {
        name: mri_segreg::main::NAME,
        run: mri_segreg::main::run,
    },
    Program {
        name: bbregister::main::NAME,
        run: bbregister::main::run,
    },
    Program {
        name: fslregister::main::NAME,
        run: fslregister::main::run,
    },
    Program {
        name: mni152reg::main::NAME,
        run: mni152reg::main::run,
    },
    Program {
        name: mris_expand::main::NAME,
        run: mris_expand::main::run,
    },
    Program {
        name: mris_curvature_stats::main::NAME,
        run: mris_curvature_stats::main::run,
    },
    Program {
        name: mris_anatomical_stats::main::NAME,
        run: mris_anatomical_stats::main::run,
    },
    Program {
        name: mri_brainvol_stats::main::NAME,
        run: mri_brainvol_stats::main::run,
    },
    Program {
        name: mri_relabel_hypointensities::main::NAME,
        run: mri_relabel_hypointensities::main::run,
    },
    Program {
        name: mris_label2annot::main::NAME,
        run: mris_label2annot::main::run,
    },
    Program {
        name: mri_surf2volseg::main::NAME,
        run: mri_surf2volseg::main::run,
    },
    Program {
        name: mri_cor2label::main::NAME,
        run: mri_cor2label::main::run,
    },
    Program {
        name: mris_convert::main::NAME,
        run: mris_convert::main::run,
    },
    Program {
        name: scripts::fsr_getxopts::NAME,
        run: scripts::fsr_getxopts::run,
    },
    Program {
        name: scripts::mri_mergelabels::NAME,
        run: scripts::mri_mergelabels::run,
    },
    Program {
        name: scripts::vertexvol::NAME,
        run: scripts::vertexvol::run,
    },
    Program {
        name: mri_vol2surf::main::NAME,
        run: mri_vol2surf::main::run,
    },
    Program {
        name: scripts::rca_surfreg::NAME,
        run: scripts::rca_surfreg::run,
    },
    Program {
        name: scripts::label_cortex::NAME,
        run: scripts::label_cortex::run,
    },
    Program {
        name: scripts::pctsurfcon::NAME,
        run: scripts::pctsurfcon::run,
    },
];
