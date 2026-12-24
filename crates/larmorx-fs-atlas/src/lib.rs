// SPDX-License-Identifier: Apache-2.0
//! FreeSurfer 8.2.0's `mri_ca_register` (the nonlinear registration of a volume to a Gaussian
//! classifier atlas), a **program-level clean room** of `specs/freesurfer-mri-ca-register.md`:
//! written from one specification of the whole program, with its own design built for speed, and
//! judged on its outputs against FreeSurfer's own measured spread (the spec's §6), not call by call
//! (`docs/porting-guide.md`, "Program-level clean rooms for the heavy programs").
//!
//! - [`cli`]: the command line (§2): options, messages, statuses;
//! - [`mgh`], [`gca`], [`morph`]: the files (§3): the input volumes and the mask, the atlas, the
//!   morph and the label intensities written;
//! - [`model`]: the atlas's model before the registration and the initial morph's labels (§4.2,
//!   §4.3);
//! - [`program`]: the program's run and its messages in order (§5).
//!
//! [`em`] is a second program of the same kind on the same atlas, `mri_em_register` (the affine
//! registration that comes before), written from `specs/freesurfer-mri-em-register.md`.
//! [`canorm`] is a third, `mri_ca_normalize` (the head's intensities evened between the two registrations),
//! and [`ca`] a fourth, `mri_ca_label` (every voxel's structure after them).
//!
//! The defects of the spec's §8 are D13 switches ([`larmorx_core::defects`]).
#![forbid(unsafe_code)]
// The grids are walked by their indices as the spec states them (x, y, z; ranks; bins).
#![allow(clippy::needless_range_loop)]

mod barrier;
pub mod ca;
pub mod canorm;
pub mod cli;
pub mod descent;
pub mod diag;
pub mod em;
pub mod gca;
pub mod help;
pub mod image;
pub mod invert;
pub mod label;
mod lanes;
mod likelihood;
pub mod mgh;
pub mod model;
pub mod morph;
pub mod names;
pub mod options;
pub mod prof;
pub mod program;
pub mod reg;
pub mod renorm;
pub mod smooth;
pub mod t2mask;
mod unfold;

pub use program::{RunOptions, Stage, run};
