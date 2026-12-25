// SPDX-License-Identifier: Apache-2.0
//! `--personal-details keep|remove`: whether the personal details of a DICOM file go into the
//! headers of the files an image is converted to (the user's decision of 2026-12-24).
//!
//! An image that ITK's programs (ANTs') read from a DICOM file carries the file's elements along,
//! and formats with room for them (NRRD, MetaImage, HDF5) get them: the patient's name, the dates
//! of the examination and the rest.
//!
//! - [`PersonalDetails::Keep`], the default: they are written, as the original programs write them.
//! - [`PersonalDetails::Remove`]: the elements that identify a person are left out. The list, one for
//!   every program, is in `larmorx_io::itk_image` (`identifies_person`, `gdcm/person.rs`).
//!
//! **This is no full anonymisation**: a face stays in the voxels, a name in a free text or in the
//! file's own name.
//!
//! It is larmorx's option before the family (`--personal-details`) and the environment variable
//! [`ENV`]. The programs that read DICOM files take it: the ANTs programs; `dcm2niix`, for which it
//! means that nothing on the list stands in what it prints and writes, and that a call which asks for it
//! in a name is refused; and FreeSurfer's exact replicas, whose readers print such elements and which
//! make dcm2niix's files.

use std::fmt;

/// The environment variable that `--personal-details` replaces.
pub const ENV: &str = "LARMORX_PERSONAL_DETAILS";

/// The values, as messages name them.
pub const VALUES: &str = "keep or remove";

/// What becomes of the elements that identify a person (the module's documentation).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum PersonalDetails {
    /// Written as the original programs write them (the default).
    #[default]
    Keep,
    /// Left out.
    Remove,
}

impl PersonalDetails {
    /// `keep` or `remove`.
    pub fn parse(name: &str) -> Option<PersonalDetails> {
        match name {
            "keep" => Some(PersonalDetails::Keep),
            "remove" => Some(PersonalDetails::Remove),
            _ => None,
        }
    }

    /// The name [`PersonalDetails::parse`] reads.
    pub fn name(self) -> &'static str {
        match self {
            PersonalDetails::Keep => "keep",
            PersonalDetails::Remove => "remove",
        }
    }

    /// The choice a value of [`ENV`] makes: [`PersonalDetails::Keep`] when unset or empty. A value
    /// that is neither is an error: a misspelt wish to remove must not keep.
    pub fn from_value(value: Option<&std::ffi::OsStr>) -> Result<PersonalDetails, String> {
        match value {
            Some(v) if !v.is_empty() => {
                v.to_str().and_then(PersonalDetails::parse).ok_or_else(|| {
                    format!(
                        "{ENV} must be 'keep' or 'remove', not '{}'",
                        v.to_string_lossy()
                    )
                })
            }
            _ => Ok(PersonalDetails::Keep),
        }
    }

    /// The choice of this process's environment.
    pub fn from_env() -> Result<PersonalDetails, String> {
        PersonalDetails::from_value(std::env::var_os(ENV).as_deref())
    }
}

impl fmt::Display for PersonalDetails {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::OsStr;

    #[test]
    fn details_stay_unless_asked() {
        assert_eq!(PersonalDetails::default(), PersonalDetails::Keep);
        for (value, expected) in [
            (None, PersonalDetails::Keep),
            (Some(""), PersonalDetails::Keep),
            (Some("keep"), PersonalDetails::Keep),
            (Some("remove"), PersonalDetails::Remove),
        ] {
            assert_eq!(
                PersonalDetails::from_value(value.map(OsStr::new)),
                Ok(expected)
            );
        }
        assert_eq!(
            PersonalDetails::from_value(Some(OsStr::new("Remove"))).unwrap_err(),
            "LARMORX_PERSONAL_DETAILS must be 'keep' or 'remove', not 'Remove'"
        );
    }
}
