// SPDX-License-Identifier: Apache-2.0
//! FreeSurfer 8.2.0's `talairach_avi`, the classic recon-all stream's Talairach registration: the
//! affine transform from a head's scanner coordinates to MNI305's, found by registering the
//! blurred head to the 711-2C atlas (`specs/freesurfer-talairach.md`).
//!
//! - [`register`]: the registration of one volume (the library's entry); [`blurred`]: the image it
//!   compares; [`voxel_map`]: the voxel map of a given transform;
//! - [`run`]: the program (its command line, files, messages and log);
//! - [`atlas`]: the atlases, fetched from FreeSurfer's distribution and checked;
//! - [`blur`], [`similarity`], [`search`]: the method's steps (§4.3, §4.5);
//! - [`mat`]: matrices and the registration's frame (§4.2).

pub mod atlas;
pub mod blur;
pub mod cli;
pub mod help;
pub mod mat;
mod program;
pub mod search;
pub mod similarity;
#[cfg(test)]
mod tests;

pub use program::{Outcome, RunOptions, blurred, register, run, to_fetch, voxel_map};
