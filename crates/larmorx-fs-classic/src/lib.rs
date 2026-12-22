// SPDX-License-Identifier: Apache-2.0
//! Clean rooms of programs of FreeSurfer 8.2.0's classic recon-all stream.
//!
//! - [`talairach`]: `talairach_avi` and the programs it runs, the registration of a head to MNI305
//!   space (`specs/freesurfer-talairach.md`, written from black-box runs and public documents
//!   only), judged on its transform against FreeSurfer's (the spec's §6).
#![forbid(unsafe_code)]
// The grids are walked by their indices as the spec states them.
#![allow(clippy::needless_range_loop)]

mod mgh;
pub mod talairach;
