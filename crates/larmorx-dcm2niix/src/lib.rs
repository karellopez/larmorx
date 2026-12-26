// SPDX-License-Identifier: Apache-2.0 AND BSD-3-Clause
//! DICOM to NIfTI: a port of dcm2niix v1.0.20241211 (Chris Rorden and others, BSD-3-Clause;
//! `NOTICE`, `PROVENANCE.md`), the version inside FreeSurfer 8.2.0, from its own release.
//!
//! [`series::convert`] makes a folder of files into images: found, grouped, put in order, stacked and
//! turned as dcm2niix does, with their gradients and BIDS sidecars, as NIfTI, NRRD, MGH or JNIfTI files or
//! in memory; [`cli`] is the program's own command line. For one file,
//! [`read_header`] gives everything dcm2niix keeps of a file's header
//! ([`DicomHeader`], with each field's DICOM element), what differs between the frames of a
//! multi-frame file ([`Volumes`]), what the program would print and the defects that mattered.
//! [`read_image`] gives its voxels and their NIfTI header: as they are stored, from run lengths or
//! from JPEG, a mosaic as its slices. Nothing is global: any number of files and folders can be read
//! side by side, each answer is its own.
//!
//! The crate's plan, in parts: `docs/dcm2niix.md`.

#![forbid(unsafe_code)]

pub mod cli;
pub mod code;
mod crc;
mod csa;
mod diffusion;
mod ecat;
mod header;
mod matrix;
mod message;
pub mod nifti;
mod orient;
mod par;
mod read;
pub mod series;
pub mod tags;
mod text;
mod voxels;

pub use code::{Compression, Manufacturer, Modality};
pub use crc::crc32;
pub use ecat::{EcatRead, read_ecat};
pub use header::{
    CsaHeader, DeidCode, DicomHeader, MAX_DEID_CODES, MAX_DIMENSIONS, MAX_EPI_3D, MAX_FRAMES,
    MAX_OVERLAYS, Volumes,
};
pub use message::{Messages, Stream};
pub use nifti::NiftiHeader;
pub use orient::{MOSAIC_NEGATIVE_DETERMINANT, complete_header, file_header};
pub use par::{Par, ParRead, read_par};
pub use read::{HeaderRead, Kind, Prefs, is_dicom, read_header};
pub use text::Text;
pub use voxels::{
    Image, ImageRead, flip_image_rows, flip_rows, flip_slices, image_bytes, read_image,
    read_image_into, to_triplets,
};
