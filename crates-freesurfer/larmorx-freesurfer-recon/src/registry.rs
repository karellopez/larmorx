// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! Every program of the FreeSurfer replica, by its original name: the program crates' tables joined
//! in the waves' order. The program `larmorx-freesurfer` lists and runs them from here, and
//! `recon-all` runs its steps with them in its own process (larmorx's own plumbing, no FreeSurfer
//! source).

use larmorx_freesurfer_core::run::Program;

/// The program crates' tables, in the waves' order; this crate's last.
pub const TABLES: &[&[Program]] = &[
    larmorx_freesurfer_volumes::PROGRAMS,
    larmorx_freesurfer_atlas::PROGRAMS,
    larmorx_freesurfer_topology::PROGRAMS,
    larmorx_freesurfer_cortex::PROGRAMS,
    larmorx_freesurfer_classic::PROGRAMS,
    larmorx_freesurfer_networks::PROGRAMS,
    crate::PROGRAMS,
];

/// Every program, in the waves' order.
pub fn programs() -> Vec<Program> {
    TABLES.iter().flat_map(|t| t.iter().copied()).collect()
}

/// The program called `name`.
pub fn find(name: &str) -> Option<Program> {
    TABLES
        .iter()
        .flat_map(|t| t.iter())
        .find(|p| p.name == name)
        .copied()
}
