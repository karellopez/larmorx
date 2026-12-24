// SPDX-License-Identifier: Apache-2.0 AND BSD-3-Clause
//! Where images go: into files, or into memory.

use std::borrow::Cow;
use std::ffi::OsString;
use std::fs::File;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use super::image::VolumeTimes;
use super::name::{file_free, path_in};
use super::{Conflict, Gradients};
use crate::message::{Messages, text};
use crate::{DicomHeader, Image, NiftiHeader};

/// An image that was made, for those who want more than its file.
#[derive(Clone, Debug)]
pub struct Series {
    /// The path of its files, without extension.
    pub path: PathBuf,
    /// The endings of its name that keep it apart from others of its series.
    pub endings: String,
    /// The file its numbers put first, as a place in the list of files.
    pub begins: usize,
    /// Its files in the image's order, as places in the list of files.
    pub files: Vec<usize>,
    /// The first file's header, with what the whole series told since.
    pub header: DicomHeader,
    pub times: VolumeTimes,
    pub gradients: Option<Gradients>,
}

/// Why nothing can be written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    NoFolder,
    ReadOnly,
}

/// Takes the images as they are made.
pub trait Output: Send {
    /// Before anything is read; `input`: the folder of the files.
    ///
    /// # Errors
    /// Where the images cannot be put, after it was said.
    fn ready(&mut self, _input: &Path, _log: &mut Messages) -> Result<(), Refused> {
        Ok(())
    }

    /// The path (without extension) of the image named `name`; `None`: it is not to be written.
    fn place(&mut self, name: &str, conflict: Conflict, log: &mut Messages) -> Option<PathBuf>;

    /// An image, its voxels in the order NIfTI wants.
    fn image(&mut self, path: &Path, header: &NiftiHeader, voxels: Cow<'_, [u8]>)
    -> io::Result<()>;

    /// The gradients of the image at `path`.
    fn gradients(&mut self, path: &Path, gradients: &Gradients, separator: char) -> io::Result<()>;

    /// The series is done; `image`: as it is at the end, for FreeSurfer.
    fn series(&mut self, series: Series, image: Option<Image>);
}

/// `path` with `more` at its end.
pub(super) fn with(path: &Path, more: &str) -> PathBuf {
    let mut name = OsString::from(path);
    name.push(more);
    name.into()
}

/// Uncompressed NIfTI files (`.nii`) with their gradient tables, in a folder.
#[derive(Clone, Debug, Default)]
pub struct Folder {
    pub folder: PathBuf,
    /// Every image written, in order.
    pub written: Vec<PathBuf>,
}

impl Folder {
    pub fn new(folder: impl Into<PathBuf>) -> Folder {
        Folder {
            folder: folder.into(),
            written: Vec::new(),
        }
    }
}

/// Whether files can be made in a folder: one is, and goes again.
fn writable(folder: &Path) -> bool {
    static PROBES: AtomicU64 = AtomicU64::new(0); // conversions side by side
    let n = PROBES.fetch_add(1, Ordering::Relaxed);
    let probe = folder.join(format!(".larmorx-{}-{n}", std::process::id()));
    let made = File::create_new(&probe).is_ok();
    if made {
        let _ = std::fs::remove_file(&probe);
    }
    made
}

impl Output for Folder {
    fn ready(&mut self, input: &Path, log: &mut Messages) -> Result<(), Refused> {
        if self.folder.as_os_str().is_empty() {
            self.folder = input.into();
        }
        let shown = self.folder.as_os_str().as_encoded_bytes();
        if !self.folder.is_dir() {
            log.error(text!["Output folder invalid: ", shown, "\n"]);
            return Err(Refused::NoFolder);
        }
        if !writable(&self.folder) {
            log.error(text!["Unable to write to output folder: ", shown, "\n"]);
            return Err(Refused::ReadOnly);
        }
        Ok(())
    }

    fn place(&mut self, name: &str, conflict: Conflict, log: &mut Messages) -> Option<PathBuf> {
        path_in(&self.folder, name, conflict, log)
    }

    fn image(
        &mut self,
        path: &Path,
        header: &NiftiHeader,
        voxels: Cow<'_, [u8]>,
    ) -> io::Result<()> {
        let path = with(path, ".nii");
        let mut file = File::create(&path)?;
        file.write_all(&header.to_bytes())?;
        file.write_all(&[0; 4])?;
        file.write_all(&voxels)?;
        self.written.push(path);
        Ok(())
    }

    fn gradients(&mut self, path: &Path, gradients: &Gradients, separator: char) -> io::Result<()> {
        std::fs::write(with(path, ".bval"), gradients.bval(separator))?;
        if let Some(text) = gradients.bvec(separator) {
            let kind = if gradients.from_matrix {
                ".mvec"
            } else {
                ".bvec"
            };
            std::fs::write(with(path, kind), text)?;
        }
        Ok(())
    }

    fn series(&mut self, _: Series, _: Option<Image>) {}
}

/// An image in memory.
#[derive(Clone, Debug)]
pub struct Saved {
    pub name: String,
    pub image: Image,
}

/// Images kept in memory.
#[derive(Clone, Debug, Default)]
pub struct Memory {
    pub images: Vec<Saved>,
    pub series: Vec<(Series, Option<Image>)>,
}

impl Output for Memory {
    fn place(&mut self, name: &str, conflict: Conflict, log: &mut Messages) -> Option<PathBuf> {
        let taken = |path: &Path| {
            let name = path.to_string_lossy();
            self.images.iter().any(|image| *image.name == *name)
        };
        let free = file_free(Path::new(name), conflict, &taken, log)?;
        let name = free.to_string_lossy();
        self.images.retain(|image| *image.name != *name);
        Some(free)
    }

    fn image(
        &mut self,
        path: &Path,
        header: &NiftiHeader,
        voxels: Cow<'_, [u8]>,
    ) -> io::Result<()> {
        self.images.push(Saved {
            name: path.to_string_lossy().into_owned(),
            image: Image {
                header: header.clone(),
                voxels: voxels.into_owned(),
            },
        });
        Ok(())
    }

    fn gradients(&mut self, _: &Path, _: &Gradients, _: char) -> io::Result<()> {
        Ok(())
    }

    fn series(&mut self, series: Series, image: Option<Image>) {
        self.series.push((series, image));
    }
}
