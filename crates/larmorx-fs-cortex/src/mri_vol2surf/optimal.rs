// SPDX-License-Identifier: Apache-2.0
//! `--projopt` (spec §4): the grey matter's own value at every vertex, from the parts of grey matter, white matter and fluid in the
//! voxels around it.

use larmorx_fs_core::mri::Mri;
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::Surface;
use larmorx_fs_surf::shape::Four;

use super::sample::Rows;

/// One frame of values.
#[allow(clippy::too_many_arguments)]
pub(crate) fn values(
    p: &mut Process,
    _stem: &[u8],
    _volume: &Mri,
    _surface: &Surface,
    _normal: &[Four],
    _thickness: &[f32],
    _m: &Rows,
) -> Result<Mri, Stop> {
    p.put_err(b"larmorx does not fit --projopt yet\n");
    Err(Stop::Exit(1))
}
