// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mris_remesh` (queue item 3.4-32, track C): FreeSurfer 8.2.0's `mris_remesh/mris_remesh.cpp`
//! with its `Remesher` (`mris_remesh/remesher.cpp`, `remesher.h`), which remeshes a surface to
//! more even triangles (recon-all: `mris_remesh --remesh --iters 3 --input ?h.orig.premesh
//! --output ?h.orig`), to a vertex count, an edge length or an average face area.
//!
//! - [`main`] holds the program (`main`, `Remesher::toSurface`) and its entry point [`main::run`];
//! - [`remesher`] holds the remesher.
//!
//! The rest is fs.surf's (`MRISread`, `MRIScomputeMetricProperties`, `MRISalloc`,
//! `mrisAttachFaceToVertices`, `mrisCompleteTopology`, `MRIScopyMetadata`, the quality statistics,
//! `MRISwrite`) and fs.deform's (`MRISremoveIntersections`).

pub mod main;
pub mod remesher;
