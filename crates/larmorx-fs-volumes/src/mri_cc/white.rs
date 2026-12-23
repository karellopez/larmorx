// SPDX-License-Identifier: Apache-2.0
//! The corpus callosum in the white matter alone (`specs/mri_cc.md` §3).

use larmorx_fs_core::{Process, Stop};

use super::Job;

/// The callosum by the white matter; whether something was not written.
pub fn run(p: &mut Process, _job: &mut Job) -> Result<bool, Stop> {
    p.put_err(b"larmorx does not find the callosum in the white matter (mri_cc -a 0) yet\n");
    Err(Stop::Exit(1))
}
