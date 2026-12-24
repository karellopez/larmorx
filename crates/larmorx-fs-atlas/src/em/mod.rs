// SPDX-License-Identifier: Apache-2.0
//! FreeSurfer 8.2.0's `mri_em_register` (the affine registration of a head to a Gaussian classifier
//! atlas), a **program-level clean room** of `specs/freesurfer-mri-em-register.md` (the options
//! recon-all does not use: `specs/mri_em_register.md`): written from the two specifications with its
//! own design built for speed, and judged on its transforms against FreeSurfer's own measured spread.
//!
//! - [`cli`], [`help`]: the command line (§2);
//! - [`model`], [`samples`]: the atlas before the search and its samples (§4.2, §4.4);
//! - [`intensity`], [`head`]: the input's intensities on the atlas's scale (§4.3);
//! - [`criterion`], [`search`]: the criterion and the search (§4.5, §4.6);
//! - [`align`]: the alignments that follow (§4.7);
//! - [`program`]: the run and its messages in order (§5).

pub mod affine;
pub mod align;
pub mod change;
pub mod cli;
pub mod criteria;
pub mod criterion;
pub mod exvivo;
pub mod files;
pub mod flash;
pub mod head;
pub mod help;
pub mod intensity;
pub mod model;
pub mod program;
pub mod samples;
pub mod search;
pub mod snapshots;

pub use program::{Options, run};
