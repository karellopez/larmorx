// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! larmorx-freesurfer-volume: `fs.volume` (3.1-35 to 3.1-41) and `fs.bspline` (wave 3.2) of
//! FreeSurfer 8.2.0's replica (docs/freesurfer/waves.md section 4): the `MRI` structure, voxels and
//! frames, conforming, regions, voxel lists, resampling, transforms (LTA, `.xfm`, FSL matrices),
//! the Talairach helpers, warp fields and CMA labels (`fs.volume`); EPFL's B-splines as Reuter's
//! `mriBSpline.cpp` writes them, crediting EPFL (`fs.bspline`).
//!
//! Translated from FreeSurfer's source under FreeSurfer's licence (`crates-freesurfer/LICENSE`);
//! larmorx (Apache-2.0) never links this crate: it runs the `larmorx-freesurfer` program as a
//! separate process (`docs/licensing.md`). `PROVENANCE.md` lists what each item translates.
#![forbid(unsafe_code)]

pub mod arith;
pub mod aseg2vol;
pub mod brightwm;
pub mod bspline;
mod bytes;
pub mod cma;
pub mod combine;
pub mod conform;
pub mod conformed;
pub mod coords;
pub mod deriv;
pub mod frames;
pub mod growlabel;
pub mod image;
pub mod interpolate_into;
pub mod io_frames;
pub mod label_coords;
pub mod labels;
pub mod linederiv;
pub mod ltaapply;
pub mod ltaconv;
pub mod ltaops;
pub mod ltaread;
pub mod ltawrite;
pub mod morph;
pub mod morph3d;
pub mod mri2ops;
pub mod mrihisto;
pub mod mriprob;
pub mod mriset;
pub mod mritransform;
pub mod mrivoxel;
pub mod order;
pub mod orient;
pub mod pca;
pub mod points;
pub mod region;
pub mod resample;
pub mod resize;
pub mod rotate;
pub mod rotmat;
mod rows;
pub mod sample;
pub mod segs;
pub mod seq;
pub mod skull;
pub mod stats;
pub mod synth;
pub mod talairachex;
pub mod topo;
pub mod vgeom;
pub mod vol2vol;
pub mod voxlist;
pub mod voxops;
pub mod xform;
