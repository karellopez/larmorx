// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! larmorx-freesurfer-topology: wave 3.4's programs of FreeSurfer 8.2.0's replica
//! (docs/freesurfer/waves.md section 4): tessellation to the fixed, remeshed surface
//! (`mri_tessellate`, `mris_smooth`, `mris_inflate`, `mris_sphere`, `mris_fix_topology`,
//! `mris_remesh`, ..., `defect2seg`).
//!
//! Translated from FreeSurfer's source under FreeSurfer's licence (`crates-freesurfer/LICENSE`);
//! larmorx (Apache-2.0) never links this crate: it runs the `larmorx-freesurfer` program as a
//! separate process (`docs/licensing.md`). Its programs so far: `mri_tessellate` (queue item 3.4-13), `mris_extract_main_component`
//! (3.4-14), `mris_smooth` (3.4-15, track D), `mris_defects_pointset`
//! (3.4-30), `mri_label2label` (3.4-29), `defect2seg` (3.4-31), `mris_remove_intersection` (3.4-33), `mris_euler_number` (3.4-25), `mris_remesh` (3.4-32); `PROVENANCE.md` lists what each item translates (`docs/freesurfer/queue.md`).
//!
//! [`PROGRAMS`] lists the programs of this crate that `larmorx-freesurfer` runs (one line each).
#![forbid(unsafe_code)]

use larmorx_freesurfer_core::run::Program;

pub mod cstdout;
pub mod defect2seg;
pub mod mri_label2label;
pub mod mri_tessellate;
pub mod mris_defects_pointset;
pub mod mris_euler_number;
pub mod mris_extract_main_component;
pub mod mris_fix_topology;
pub mod mris_inflate;
pub mod mris_remesh;
pub mod mris_remove_intersection;
pub mod mris_smooth;
pub mod mris_sphere;
pub mod mris_topo_fixer;

/// The programs of this crate, by their original names.
pub const PROGRAMS: &[Program] = &[
    Program {
        name: mri_tessellate::main::NAME,
        run: mri_tessellate::main::run,
    },
    Program {
        name: mris_extract_main_component::main::NAME,
        run: mris_extract_main_component::main::run,
    },
    Program {
        name: mris_smooth::main::NAME,
        run: mris_smooth::main::run,
    },
    Program {
        name: mris_defects_pointset::main::NAME,
        run: mris_defects_pointset::main::run,
    },
    Program {
        name: mri_label2label::main::NAME,
        run: mri_label2label::main::run,
    },
    Program {
        name: defect2seg::main::NAME,
        run: defect2seg::main::run,
    },
    Program {
        name: mris_inflate::main::NAME,
        run: mris_inflate::main::run,
    },
    Program {
        name: mris_remove_intersection::main::NAME,
        run: mris_remove_intersection::main::run,
    },
    Program {
        name: mris_euler_number::main::NAME,
        run: mris_euler_number::main::run,
    },
    Program {
        name: mris_sphere::main::NAME,
        run: mris_sphere::main::run,
    },
    Program {
        name: mris_remesh::main::NAME,
        run: mris_remesh::main::run,
    },
    Program {
        name: mris_fix_topology::main::NAME,
        run: mris_fix_topology::main::run,
    },
    Program {
        name: mris_topo_fixer::main::NAME,
        run: mris_topo_fixer::main::run,
    },
];
