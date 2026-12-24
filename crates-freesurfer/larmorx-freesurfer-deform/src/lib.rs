// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! larmorx-freesurfer-deform: `fs.deform` (wave 3.4) of FreeSurfer 8.2.0's replica
//! (docs/freesurfer/waves.md section 4): surface deformation: the time steps, the integration, the
//! gradients and the SSE terms.
//!
//! Translated from FreeSurfer's source under FreeSurfer's licence (`crates-freesurfer/LICENSE`);
//! larmorx (Apache-2.0) never links this crate: it runs the `larmorx-freesurfer` program as a
//! separate process (`docs/licensing.md`). `PROVENANCE.md` lists what each item translates; the
//! first pieces (queue item 3.4-06, `utils/mrisurf_deform.cpp`) were taken early in relay 44 of
//! track D: [`project`] (the projection of a surface back onto its kind, the flattening of a
//! patch) and [`intersect`] (`MRISremoveIntersections`); relay 48 added [`tess`] (the
//! tessellation of a volume, `utils/mrisurf_timeStep.cpp`, and `MRIvolTopoFix`, for
//! `mri_binarize`); relay 64 of track C added [`extract`] (a surface's main connected component,
//! for `mris_extract_main_component`); relay 66 of track D [`terms`] (`MRISmarkedSpringTerm`) and
//! [`timestep`] (`MRISmomentumTimeStep`), for `mris_smooth`'s `-g` path; relay 69 of track C
//! [`hinges`] (`MRISremoveHighAngleHinges`), for `mris_remove_intersection -remove-hah`; relay 72 of track D
//! [`areaterms`] (the area, nonlinear area and convexity terms) and [`integrate`]
//! (`MRISintegrate`, `mrisIntegrationEpoch`, `MRISquickSphere`), for `mris_sphere`; relay 73 of track
//! D [`expand`] (`MRISexpandSurface`, `mris_sphere -expand`'s path); relay 78 of track C [`corr`]
//! (the correlation with a template on the sphere), [`rigid`] (the best rotation onto it) and
//! [`register`] (`MRISregister`), for `mris_register`; relay 79 of track C [`fields`] (the
//! correlation of several fields), [`lap`], [`vsmooth`], [`keeparea`] and [`external`], for its
//! other options; relay 79 of track D [`position`] (`MRISpositionSurface`), [`placeterms`] (its forces),
//! [`asynch`] (its time step), [`layout`] and [`shape`], for `mris_place_surface`; relay 80 of track D
//! [`edgeterms`] (`utils/surfgrad.cpp`'s forces from the edges), [`tps`] (the points a user sets); relay 6 of track G [`thickness`]
//! (`MRISminimizeThicknessFunctional`; its search: `spherefaces`) and [`growth`] (`MRISexpandSurface` whole), for `mris_expand`.
#![forbid(unsafe_code)]

pub mod addface;
pub mod areaterms;
pub mod asynch;
pub mod averages;
pub mod border;
pub mod corr;
pub mod curv;
pub mod dxyz;
pub mod edgeterms;
pub mod expand;
pub mod external;
pub mod extract;
pub(crate) mod far;
pub mod fields;
pub mod growth;
pub mod hinges;
pub mod inflate;
pub mod integrate;
pub mod intersect;
pub mod keeparea;
pub mod lap;
pub mod layout;
pub mod linemin;
pub mod overlap;
pub mod parms;
pub mod placeterms;
pub mod position;
pub mod project;
pub mod register;
pub mod rigid;
pub mod ripremove;
pub mod shape;
pub mod shrink;
pub mod smooth_sphere;
mod spacing;
mod spherefaces;
pub mod sse;
pub mod terms;
pub mod tess;
pub mod thickness;
pub mod timestep;
pub mod tps;
pub mod trial;
pub mod vsmooth;
