// SPDX-License-Identifier: Apache-2.0
//! FreeSurfer 8.2.0's `mri_ca_label` (every voxel of a head given its structure's label from a
//! Gaussian classifier atlas), a **program-level clean room** of `specs/mri_ca_label.md`, whose
//! labels are FreeSurfer's voxel for voxel: written from one specification of the whole program with
//! its own design built for speed.
//!
//! - [`cli`], [`help`]: the command line (§2);
//! - [`aqueduct`]: `-sa-aqueduct` (§5.14);
//! - [`acquisition`]: `-histo-norm`, the atlas scaled by other subjects' histograms (§5.19);
//! - [`gaussian`]: `-gsmooth`, the atlas smoothed (§5.20);
//! - [`laplacian`]: `-f`, the input weighted by its second derivative (§5.2);
//! - [`map`]: where each voxel falls in the atlas (§4.1);
//! - [`model`], [`table`]: the atlas before the labelling (§4.2) and made ready for it;
//! - [`field`]: the posterior of a label among its neighbours, and the first labelling (§4.3, §4.4);
//! - [`unlikely`], [`edits`], [`gibbs`], [`pieces`]: the steps after it (§4.6 to §4.11);
//! - [`insert`]: labels from another segmentation, white matter beside the putamen (§5.11, §5.12);
//! - [`interior`]: cortex well inside a surface that is a hypointensity (`-surf`, §5.9);
//! - [`lobe`]: the temporal lobe's thin white matter by its own atlas (`-tl`, §5.5);
//! - [`more`]: what the rarer options add (§5);
//! - [`moved`]: the renormalisation's structures under a linear transform (§4.5's last sentence);
//! - [`order`]: the random orders of the visits (§4.12);
//! - [`ventricles`]: the expanded ventricles' own start before that (§5.18);
//! - [`several`]: an atlas of several inputs, and `-normpd` (§4.14, §5.3);
//! - [`sequence`]: the atlas scaled by the image's histograms (§5.17);
//! - [`wmsa`]: `-wmsa`, the hypointensities found once more (§5.9);
//! - [`program`]: the run and its messages in order (§6.1).
//!
//! The renormalisation (§4.5) is the registration's ([`crate::renorm`]).

pub mod acquisition;
pub mod aligned;
pub mod aqueduct;
pub mod cli;
pub mod edits;
pub mod field;
pub mod gaussian;
pub mod gibbs;
pub mod help;
pub mod insert;
pub mod interior;
pub mod laplacian;
pub mod lobe;
pub mod map;
pub mod model;
pub mod more;
pub mod moved;
pub mod order;
pub mod pieces;
pub mod program;
pub mod sequence;
pub mod several;
pub mod table;
pub mod unlikely;
pub mod ventricles;
pub mod wmsa;

pub use program::{Options, run};
