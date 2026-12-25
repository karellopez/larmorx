// SPDX-License-Identifier: Apache-2.0
//! The geometric mean of matrices.

use larmorx_core::vnl_matrix::VnlMatrix;
use larmorx_fs_core::{Process, Stop};

pub(super) fn geometric_mean(p: &mut Process, _all: &[VnlMatrix]) -> Result<VnlMatrix, Stop> {
    Err(crate::robust::matrices::end(
        p,
        "mri_robust_template: --affine without --fixtp is not there yet",
    ))
}
