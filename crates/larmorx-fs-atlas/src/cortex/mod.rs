// SPDX-License-Identifier: Apache-2.0
//! FreeSurfer 8.2.0's `mris_ca_label` (the regions of a cortical surface from a surface atlas), a program-level clean
//! room of `specs/mris_ca_label.md`: recon-all runs it six times a head (three atlases, two hemispheres).
//!
//! - [`cli`]: the command line (§1);
//! - [`gcs`]: the atlas's file, its covariances made usable (§2);
//! - [`nodes`]: the atlas's spheres and the nearest of their vertices (§3.4);
//! - [`bend`]: the surface's mean curvature and principal directions (§3.2);
//! - [`files`]: curvature and annotation files;
//! - [`work`]: the likelihoods and the steps that use them (§4 to §7);
//! - [`program`]: the run and its messages in order.

pub mod bend;
pub mod cli;
pub mod files;
pub mod gcs;
pub mod nodes;
pub mod program;
pub mod work;

pub use program::{Options, run};
