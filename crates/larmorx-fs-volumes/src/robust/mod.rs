// SPDX-License-Identifier: Apache-2.0
//! The robust registration of two images (`specs/freesurfer-robust.md`): what `mri_robust_register` and
//! `mri_robust_template` share.
//!
//! The method is Reuter, Rosas and Fischl's (NeuroImage 53:1181-1196, 2010): both images are brought into
//! the space half-way between them, a linear system says which small transform (and which ratio of their
//! intensities) would bring them closer, and Tukey's biweight leaves out the voxels that differ for other
//! reasons; from a coarse level of an image pyramid to the images themselves.
//!
//! [`matrices`] and [`models`] hold the transforms, [`moments`] the first guess, [`images`] what is done with
//! whole images, [`step`] one step with its system ([`solver`], [`select`]), [`registration`] the levels
//! and the iterations, [`powell`] the registrations by other measures.

pub mod debug;
pub mod entropy;
pub mod images;
pub mod matrices;
pub mod models;
pub mod moments;
pub mod powell;
pub mod registration;
pub mod select;
pub mod solver;
pub mod step;
pub mod trial;
pub mod words;

use larmorx_core::math::Libm;

/// The exponentials, logarithms, powers, sines and cosines of both modes: the C library's that FreeSurfer was
/// built with. A registration is a search that ends elsewhere for one last bit, so with other functions the
/// default would never be FreeSurfer's result.
pub fn functions() -> Libm {
    Libm::of(true, false)
}
