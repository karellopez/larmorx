// SPDX-License-Identifier: Apache-2.0
//! The registrations by Powell's method.

use larmorx_fs_core::mri::Mri;
use larmorx_fs_core::{Process, Stop};

use super::matrices::M4;
use super::registration::{Found, Options};

/// How two images are compared.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Measure {
    LeastSquares,
    Absolute,
    Biweight,
    Correlation,
    Local,
    Mutual,
    Normalized,
    Entropies,
    Ratio,
    Segments,
}

pub fn register(
    _p: &mut Process,
    _images: [&mut Mri; 2],
    _start: (&M4, f64),
    _measure: Measure,
    _o: &Options,
) -> Result<Found, Stop> {
    Err(Stop::Exit(1))
}
