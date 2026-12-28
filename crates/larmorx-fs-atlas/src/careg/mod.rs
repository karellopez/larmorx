// SPDX-License-Identifier: Apache-2.0
//! What the options of `mri_ca_register` add that recon-all's call does not use: each a file, called from
//! [`crate::program`] at the place FreeSurfer's lines show. Several of the methods are stated for the other
//! programs of this crate and taken from there; what no specification states yet was found by running
//! FreeSurfer's program on small made heads (`validation/investigations/freesurfer-cleanroom-careg/small.py`).

pub(crate) mod align;
pub(crate) mod atlas;
pub(crate) mod forms;
pub(crate) mod given;
pub(crate) mod inputs;
pub(crate) mod lobe;
pub(crate) mod relabel;
pub(crate) mod slopes;
pub(crate) mod start;
pub(crate) mod temporal;
pub(crate) mod terms;
mod uncompress;
pub(crate) mod ventricles;
