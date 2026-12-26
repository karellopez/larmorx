// SPDX-License-Identifier: Apache-2.0 AND BSD-3-Clause
//! From a folder of DICOM files to images: the files found ([`folder`]), those that belong together
//! ([`group`]), their order ([`order`]), the image they make ([`image`]), what its sidecar tells
//! ([`sidecar`]) and where it goes ([`Output`]). [`convert`] does it all.
//!
//! ```no_run
//! use larmorx_dcm2niix::series::{Folder, Memory, Options, convert};
//!
//! let options = Options {
//!     name: "%s_%p".into(),
//!     ..Options::default()
//! };
//! // Into files ...
//! let done = convert("dicom".as_ref(), &options, &mut Folder::new("nifti"));
//! assert_eq!(done.status, 0);
//! // ... or into memory.
//! let mut images = Memory::default();
//! convert("dicom".as_ref(), &options, &mut images);
//! for saved in &images.images {
//!     println!("{} {:?}", saved.name, saved.image.header.dim);
//! }
//! ```

mod arrange;
mod files;
mod finish;
mod folder;
mod foreign;
mod gradients;
mod group;
mod guess;
mod image;
pub(crate) mod letters;
mod name;
mod order;
mod ortho;
mod output;
mod person;
mod place;
mod progress;
mod protocol;
mod rename;
mod reshape;
mod sidecar;
mod times;

pub use files::{Format, Picture};
pub use folder::{Converted, FileOrder, convert, convert_files};
pub use gradients::Gradients;
pub use image::VolumeTimes;
pub use name::example;
pub use output::{Folder, Memory, Output, Refused, Saved, Series};
pub use person::{NAME_WITHOUT_DATE, personal};
pub(crate) use sidecar::VERSION;

use crate::{DicomHeader, Prefs};

/// Which 2D images of a series become one image whatever their echo, phase or coil (`-m`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Stack {
    /// None (`-m n`).
    Never,
    /// All (`-m y`).
    Always,
    /// Those of X-ray scanners (`-m 2`, the default).
    #[default]
    XRay,
}

/// What becomes of 16-bit values (`-l`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Range16 {
    /// They stay (`o`, the default).
    #[default]
    Kept,
    /// Stretched over the type's range, the slope smaller for it (`y`).
    Stretched,
    /// Unsigned ones that fit are told as signed (`n`).
    Signed,
}

/// What happens when an image's name is taken (`-w`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Conflict {
    /// Nothing is written (0).
    Skip,
    /// The old files go (1).
    Overwrite,
    /// The new image's name gets a letter (2, the default).
    #[default]
    AddLetter,
}

/// Which series are converted (`-n`).
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Which {
    #[default]
    All,
    /// None: their numbers are listed (`-n -1`).
    List,
    /// Those of these numbers: the checksum of the series' UID, with a decimal for the echo.
    These(Vec<f64>),
}

/// Only the search (`-q`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Search {
    /// The files are converted.
    #[default]
    No,
    /// They are counted (`y`).
    Count,
    /// They are named (`l`).
    List,
}

/// What is written beside an image, or instead of it (`-b`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Sidecar {
    /// Images only (`n`; the program writes sidecars unless told so).
    #[default]
    None,
    /// The images, each with its sidecar (`y`).
    Beside,
    /// The sidecars only (`o`).
    Only,
    /// Nothing: the files are read, for tests (`i`).
    Nothing,
}

impl Sidecar {
    fn written(self) -> bool {
        matches!(self, Sidecar::Beside | Sidecar::Only)
    }

    fn images(self) -> bool {
        matches!(self, Sidecar::None | Sidecar::Beside)
    }
}

/// How a folder is converted: the program's options by their meaning, with its defaults.
#[derive(Clone, Debug, PartialEq)]
pub struct Options {
    /// How a file is read; verbosity (`-v`); FreeSurfer's build; the defects.
    pub prefs: Prefs,
    /// Every folder is a series of its own (`-a y`).
    pub by_folder: bool,
    /// How deep folders are searched (`-d`).
    pub depth: u32,
    /// The images' names (`-f`): text with codes.
    pub name: String,
    /// Kept in every image (`-c`; a tabulator alone: no comment).
    pub comment: String,
    /// Derived images, localizers and single slices are left out (`-i y`).
    pub ignore_derived: bool,
    pub stack: Stack,
    /// Series that belong together though their numbers or coils differ (`-m o` turns it off).
    pub stack_varying: bool,
    /// The series' number stands for its UID (`-m 2` given; FreeSurfer).
    pub by_series_number: bool,
    pub which: Which,
    /// Philips' precise values rather than those shown (`-p`).
    pub philips_precise: bool,
    pub search: Search,
    /// Only the file named, not its folder (`-s y`).
    pub single_file: bool,
    pub range16: Range16,
    pub conflict: Conflict,
    /// 3D images are turned so that their axes run as the scanner's (`-x i` turns it off).
    pub turn_3d: bool,
    /// The neck is cut from 3D images (`-x y`).
    pub crop: bool,
    /// Rows from the back to the front (`-y`).
    pub turn_rows: bool,
    /// A file for each volume (`-z 3`).
    pub volumes_apart: bool,
    /// Endings that keep a series' images apart (`--terse` turns it off).
    pub name_endings: bool,
    /// The slice times of GE's images are compared with their own clock (`-j y`).
    pub compare_ge_times: bool,
    /// GE's gradient cycling (`--diffCyclingModeGE`; -1: as the files tell).
    pub diffusion_cycling: i32,
    /// `-bi`, `-bv`.
    pub bids_subject: String,
    pub bids_session: String,
    pub sidecar: Sidecar,
    /// The kind of the image files (`-e`).
    pub format: Format,
    /// Images compressed at this level, 1 (fast) to 9 (small; `-z y`, `-6`); `None`: as they are.
    pub gzip: Option<u32>,
    /// NIfTI files with the highest byte of a number first (`--big-endian y`).
    pub big_endian: bool,
    /// Sidecars without the person's name, number, dates, size (`-ba`).
    pub anonymous: bool,
    /// A text file with the person's name beside every image (`-t y`).
    pub text: bool,
    /// What FreeSurfer's build prints as its own place in the source.
    pub source_place: String,
    /// FreeSurfer's build tells how it turns the first six gradients (`DCM2NIIXFSWRAPPER_DEBUG=yes`).
    pub tell_gradients: bool,
    /// The files are copied under names of their own, none is converted (`-r y`).
    pub rename: bool,
    /// How far the conversion is, told in steps of 5 % (`--progress`: 1), with the time of each of its
    /// three stages (2).
    pub progress: u8,
    /// The threads that read files; 0: one for each processor.
    pub n_threads: usize,
}

impl Default for Options {
    fn default() -> Options {
        Options {
            prefs: Prefs::default(),
            by_folder: false,
            depth: 5,
            name: "%f_%p_%t_%s".into(),
            comment: String::new(),
            ignore_derived: false,
            stack: Stack::default(),
            stack_varying: true,
            by_series_number: false,
            which: Which::default(),
            philips_precise: true,
            search: Search::default(),
            single_file: false,
            range16: Range16::default(),
            conflict: Conflict::default(),
            turn_3d: true,
            crop: false,
            turn_rows: true,
            volumes_apart: false,
            name_endings: true,
            compare_ge_times: false,
            diffusion_cycling: -1,
            bids_subject: String::new(),
            bids_session: String::new(),
            sidecar: Sidecar::None,
            format: Format::Nifti,
            gzip: None,
            big_endian: false,
            anonymous: true,
            text: false,
            source_place: String::new(),
            tell_gradients: false,
            rename: false,
            progress: 0,
            n_threads: 1,
        }
    }
}

impl Options {
    /// Whether a series' files are looked at: FreeSurfer's build takes one series only.
    fn wants(&self, d: &DicomHeader) -> bool {
        match (&self.which, self.prefs.freesurfer) {
            (Which::These(numbers), true) => numbers
                .first()
                .is_some_and(|&n| same_number(n, f64::from(d.series_uid_crc))),
            _ => true,
        }
    }
}

fn same_number(a: f64, b: f64) -> bool {
    (a - b).abs() <= f64::EPSILON
}
