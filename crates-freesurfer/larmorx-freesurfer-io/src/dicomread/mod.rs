// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `fs.dicomread` (queue items 3.7-14, 3.7-15 and 3.7-17): how FreeSurfer 8.2.0 reads DICOM
//! (`utils/DICOMRead.cpp`).
//!
//! Its programs read DICOM with dcm2niix by default (`UseDCM2NIIX`, 1 since 2023: [`niix`], on
//! larmorx's port of it). FreeSurfer's own loaders, on larmorx-io's reader of CTN's behaviour, are
//! what `mri_convert --no-dcm2niix` and a DICOM file read as an old Siemens `.ima` (`siemensRead`)
//! take:
//!
//! - [`object`]: the elements a loader asks a file for (`GetElementFromFile`, `GetString`, ...).
//! - [`ascii`]: the text protocol in a Siemens file (`SiemensAsciiTagEx`, `SiemensAsciiTag`).
//! - [`siemens`]: the Siemens series (`sdcmLoadVolume`).
//! - [`dwi`]: the diffusion weighting (`dcmGetDWIParams`).
//! - [`generic`]: any maker's series (`DICOMRead2`; `DICOMRead`, the oldest).

pub mod ascii;
pub mod dwi;
pub mod generic;
pub mod niix;
pub mod object;
pub mod siemens;

use larmorx_core::personal::PersonalDetails;
use larmorx_io::itk_image::identifies_person;

/// What stands in the place of a detail that was taken out.
const REMOVED: &str = "removed";

/// The text of the element (`group`,`element`), as `--personal-details` says ([`PersonalDetails`]): what
/// the one list of every program takes out ([`identifies_person`]) is not told.
fn detail(text: &[u8], (group, element): (u16, u16), details: PersonalDetails) -> Vec<u8> {
    let removes = details == PersonalDetails::Remove && identifies_person(group, element);
    if removes && !text.is_empty() {
        REMOVED.into()
    } else {
        text.to_vec()
    }
}
