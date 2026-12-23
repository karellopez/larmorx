// SPDX-License-Identifier: Apache-2.0
//! FreeSurfer 8.2.0's core services (`fs.core`), a clean room of `specs/freesurfer-core.md`.
//!
//! The services every FreeSurfer program shares: its process state (§1), messages and the end
//! of a program (§2, §3), the diagnostics read from the environment (§4, §5), byte order (§6),
//! the older programs' command-line helpers (§7), the seeded random numbers (§9), strings and
//! file names (§10), numbers and lists (§11), the fast arctangent (§12), version options and
//! stamps (§13), times and dates (§14), the environment record (§15), memory and usage reports
//! (§16), logic-problem reports (§17), temporary files (§18), threads, the reproducible sums, the
//! debugging stack and HIPS (§19).
//!
//! Also FreeSurfer's mathematics (`maths`, `specs/freesurfer-maths.md`) and its volume structure
//! (`mri`, `specs/freesurfer-mri.md`: the geometry, the volume and its voxels, the copies, the
//! tkregister and FSL matrices, the linear transform arrays) and its volume functions (`volume`,
//! `specs/freesurfer-volume.md` parts 1 to 6c: the volume-geometry text block, the voxel
//! arithmetic, coordinates and geometry, the samplers, the moves, the head's box, the reader of
//! linear transforms, the CMA labels and the segmentation functions, resolution, planes, fills,
//! resampling by whole factors and changes of type, the frame-range samplers, the trilinear kernel
//! and splatting, derivatives, gradients and neighbour counts, linear transforms of a volume,
//! resampling onto a template's grid and replacing a value), and its file helpers (`io`,
//! `specs/freesurfer-io.md` parts 1 to 15: C streams and znz files, the readers and writers of one
//! number, the file names and tests, the tab-separated tables, the byte swaps of a buffer and the
//! zeroed allocation; the tags, binary colour tables and `FStagsIO`; NumPy `.npy` volumes, two
//! GIFTI helpers and the diffusion files, names and gradient spaces; the volume format probe:
//! `mri_identify`, its format tests and the stem helpers, and the DICOM format probe; mosaics and
//! MATLAB's `.mat` files; MGH and MGZ volumes with their tags, a volume read by its name, `.xfm`
//! transforms and registration files; Bruker studies; 2-D images; volumes written by name, by type
//! and by frame, as MGH and MGZ; NIfTI files and pairs read and written), and its colour tables (`labels`,
//! the same spec's part 9: text tables, random colours, lookups, tissue-type schemas) and labels
//! (its parts 10 to 12: labels, control points, annotation tables, point sets), and its volume filters (`filter`,
//! `specs/freesurfer-filter.md` plans §41 to §44: convolutions and smoothing, window statistics, derivatives, distance
//! maps, classification, components, clusters and segments, the Voronoi diagram and the soap bubble, the intensity
//! normalisation, the planes of least variance).
//!
//! No global state: a program run owns one [`Process`], which holds what FreeSurfer keeps
//! process-wide (§1) and the environment table it reads (porting guide §9.1: the library never
//! reads the process environment). A call that ends the program in FreeSurfer returns
//! [`Stop`] instead, so the caller decides how to end it.
//!
//! The defects of the spec's §22 are D13 switches ([`larmorx_core::defects`]): the mode is the
//! process's ([`Process::mode`]); the notices of corrected or reproduced defects are collected in
//! [`Process::notices`].
#![forbid(unsafe_code)]

pub mod atan;
pub mod bspline;
pub mod clib;
pub mod cmdargs;
pub mod diag;
pub mod env;
pub mod files;
pub mod filter;
pub mod fsenv;
pub mod io;
pub mod labels;
pub mod logic;
pub mod maths;
pub mod messages;
pub mod mri;
pub mod numbers;
pub mod process;
pub mod random;
pub mod romp;
pub mod sse;
pub mod strings;
pub mod swap;
pub mod system;
pub mod temp;
pub mod timedate;
pub mod usage;
pub mod version;
pub mod volume;
pub mod xdbg;

pub use env::Environment;
pub use process::{Process, Stop};
