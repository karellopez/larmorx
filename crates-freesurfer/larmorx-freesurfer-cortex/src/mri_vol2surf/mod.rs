// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mri_vol2surf` (queue item 3.5-04; `mri_vol2surf/mri_vol2surf.cpp`): a volume's values at a surface's
//! vertices, or at another subject's or an icosahedron's: recon-all's `pctsurfcon` and `label-cortex`
//! run it, fMRIPrep's `SampleToSurface` too.
//!
//! - `options`: the command line, its defaults and checks, the description of the run;
//! - `main`: the run: the volume, its registration, the sampling along the normals, the mapping to the
//!   target, the smoothing, the mask, the output;
//! - `optimal`: `--projopt`: the grey matter's intensity by least squares from volume fractions;
//! - `alone`: the options that are programs of their own (`--v2slabel`, `--profile`, `--vol2surf`,
//!   `--norm-pointset`, `--closest-vertex`), run as soon as they are read.

pub mod alone;
pub mod main;
pub mod optimal;
pub mod options;
