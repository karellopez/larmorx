// SPDX-License-Identifier: Apache-2.0
//! FreeSurfer 8.2.0's `mri_ca_normalize` (a head's intensities normalised by a field through control
//! points that a Gaussian classifier atlas finds in its white matter), a **program-level clean room**
//! of `specs/mri_ca_normalize.md`, whose control points and volumes are FreeSurfer's bit for bit:
//! written from one specification of the whole program with its own design built for speed.
//!
//! - [`cli`], [`help`]: the command line (§1);
//! - [`mask`]: the head without what lies outside the brain (§3);
//! - [`space`]: where a voxel falls in the atlas and an atlas's point in the head (§6.1, §6.3);
//! - [`points`]: the control points of a structure, and which of them stay (§8, §9);
//! - [`field`], [`spread`], `layers`: the field through the control points, and the head times it (§5, §10);
//! - [`program`]: the run and its messages in order (§2 to §4, §7, §11).

pub mod cli;
pub mod field;
pub mod help;
mod layers;
pub mod mask;
pub mod points;
pub mod program;
pub mod space;
pub mod spread;

pub use program::{Options, run};
