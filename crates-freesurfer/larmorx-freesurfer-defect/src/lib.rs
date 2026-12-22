// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! larmorx-freesurfer-defect: `fs.defect` (wave 3.4) of FreeSurfer 8.2.0's replica
//! (docs/freesurfer/waves.md section 4): the topology fixer's defect code.
//!
//! Translated from FreeSurfer's source under FreeSurfer's licence (`crates-freesurfer/LICENSE`);
//! larmorx (Apache-2.0) never links this crate: it runs the `larmorx-freesurfer` program as a
//! separate process (`docs/licensing.md`). Empty until its queue items bring the code
//! (`docs/freesurfer/queue.md`); `PROVENANCE.md` lists what each item translates.
#![forbid(unsafe_code)]

pub mod correct;
pub mod corrected;
pub mod divide;
pub mod dvs;
pub mod fitness;
pub mod greatarc;
pub mod greedy;
pub mod mapping;
pub mod optimal;
pub mod patch;
pub mod random;
pub mod retess;
pub mod save;
pub mod search;
pub mod segment;
pub mod segmentation;
pub mod somevertices;
pub mod stats;
pub mod tessellate;
pub mod topofit;
pub mod topofix;
pub mod types;
pub mod unlikelihood;
pub mod volume;
