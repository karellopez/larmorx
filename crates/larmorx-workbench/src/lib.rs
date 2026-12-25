// SPDX-License-Identifier: Apache-2.0
//! Connectome Workbench's surface commands, written anew (a clean room: `PROVENANCE.md`): the thirteen
//! commands of `wb_command` that fMRIPrep runs, in memory first and as a command line over that.
#![forbid(unsafe_code)]
// (`!(a < b)` is meant where a number may be NaN)
#![allow(clippy::neg_cmp_op_on_partial_ord)]

pub mod base64;
pub mod caret;
mod cells;
pub mod cli;
pub mod deflate;
pub mod geodesic;
pub mod gifti;
pub mod labels;
pub mod matrix;
pub mod mesh;
pub mod metadata;
pub mod metric;
pub mod nearest;
pub mod nifti;
pub mod nifti_out;
pub mod numbers;
pub mod ops;
pub mod palette;
mod queue;
pub mod report;
pub mod ribbon;
pub mod sample;
pub mod side;
pub mod spheres;
pub mod surface;
pub mod volume;
pub mod weights;
pub mod xml;
