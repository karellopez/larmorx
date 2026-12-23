// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mri_volsynth` (wave 3.5's track F; `fscalc` runs it for a first input that is a number):
//! FreeSurfer 8.2.0's `mri_volsynth/mri_volsynth.cpp`, a volume synthesized on a given grid: random
//! numbers of a distribution, a constant, a sphere, a box, a grid, voxel indices.
//!
//! - [`options`]: the command line (`parse_commandline`, `check_options`, `dump_options`).
//! - [`main`]: the program (`main`, `fMRIsqrt`, `fMRIhsynth`), its entry point [`main::run`].
//!
//! The volumes are fs.volume's `synth`, the Fourier smoothing fs.filter's `fft`; the random numbers
//! of `z`, `t`, `tr`, `F`, `Fr` and `chi2` come from larmorx's clean room of RANLUX389
//! (`larmorx_core::ranlux`), the others from POSIX's `drand48`.

pub mod main;
pub mod options;
