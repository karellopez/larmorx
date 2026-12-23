// SPDX-License-Identifier: Apache-2.0 AND BSD-3-Clause
//! DICOM to NIfTI: a port of dcm2niix v1.0.20241211 (Chris Rorden and others, BSD-3-Clause;
//! `NOTICE`, `PROVENANCE.md`), the version inside FreeSurfer 8.2.0, from its own release.
//!
//! So far the header reader: [`read_header`] reads one file and gives everything dcm2niix keeps of
//! it ([`DicomHeader`], with each field's DICOM element), what differs between the frames of a
//! multi-frame file ([`Volumes`]), what the program would print and the defects that mattered.
//! Nothing is global: any number of files can be read side by side, each answer is its own.
//!
//! The crate's plan, in parts: `docs/dcm2niix.md`.

#![forbid(unsafe_code)]

pub mod code;
mod crc;
mod csa;
mod diffusion;
mod header;
mod message;
mod read;
pub mod tags;
mod text;

pub use code::{Compression, Manufacturer, Modality};
pub use crc::crc32;
pub use header::{
    CsaHeader, DeidCode, DicomHeader, MAX_DEID_CODES, MAX_DIMENSIONS, MAX_EPI_3D, MAX_FRAMES,
    MAX_OVERLAYS, Volumes,
};
pub use message::{Messages, Stream};
pub use read::{HeaderRead, Kind, Prefs, is_dicom, read_header};
pub use text::Text;
