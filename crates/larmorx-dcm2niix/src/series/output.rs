// SPDX-License-Identifier: Apache-2.0 AND BSD-3-Clause
//! Where images go: into files, or into memory.

use std::borrow::Cow;
use std::ffi::OsString;
use std::fs::File;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use larmorx_core::miniz::deflate::Deflater;
use larmorx_core::zlib::crc32;

use super::image::VolumeTimes;
use super::name::{file_free, make_folders, path_in};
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

    /// The same where nothing will be written.
    ///
    /// # Errors
    /// As [`Output::ready`].
    fn ready_to_read(&mut self, input: &Path, log: &mut Messages) -> Result<(), Refused> {
        self.ready(input, log)
    }

    /// The path (without extension) of the image named `name`; `None`: it is not to be written.
    fn place(&mut self, name: &str, conflict: Conflict, log: &mut Messages) -> Option<PathBuf>;

    /// An image, its voxels in the order NIfTI wants.
    fn image(&mut self, path: &Path, header: &NiftiHeader, voxels: Cow<'_, [u8]>)
    -> io::Result<()>;

    /// The gradients of the image at `path`.
    fn gradients(&mut self, path: &Path, gradients: &Gradients, separator: char) -> io::Result<()>;

    /// The sidecar of the image at `path`, a JSON text.
    fn sidecar(&mut self, _path: &Path, _text: &[u8]) -> io::Result<()> {
        Ok(())
    }

    /// The text file of `-t` of the image at `path`.
    fn text(&mut self, _path: &Path, _text: &[u8]) -> io::Result<()> {
        Ok(())
    }

    /// The files every BIDS dataset has, for the one in `folder` (names of `%h` and `%v`); those that
    /// are there stay.
    fn dataset(&mut self, _folder: &Path, _files: &[(&str, String)]) -> io::Result<()> {
        Ok(())
    }

    /// The series is done; `image`: as it is at the end, for FreeSurfer.
    fn series(&mut self, series: Series, image: Option<Image>);
}

/// `path` with `more` at its end.
pub(super) fn with(path: &Path, more: &str) -> PathBuf {
    let mut name = OsString::from(path);
    name.push(more);
    name.into()
}

/// NIfTI files (`.nii`, `.nii.gz`) with their gradient tables and sidecars, in a folder.
#[derive(Clone, Debug, Default)]
pub struct Folder {
    pub folder: PathBuf,
    /// Images compressed at this level, 1 (fast) to 9 (small; `-z i`, `-6`); `None`: as they are.
    pub gzip: Option<u32>,
    /// Every image written, in order.
    pub written: Vec<PathBuf>,
}

impl Folder {
    pub fn new(folder: impl Into<PathBuf>) -> Folder {
        Folder {
            folder: folder.into(),
            ..Folder::default()
        }
    }
}

/// A gzip file (RFC 1952) as the original's own compressor writes it (`writeNiiGz`): miniz's bytes, no
/// name, no time. The compressed bytes go to the file as they are made, not into memory first.
fn gzip(file: &mut impl Write, parts: &[&[u8]], level: u32) -> io::Result<()> {
    const PIECE: usize = 1 << 20;
    let mut out = vec![0x1f, 0x8b, 8, 0, 0, 0, 0, 0, 0, 0xff];
    let mut deflater = Deflater::new(level.min(9));
    let (mut sum, mut size) = (0, 0u64);
    for piece in parts.iter().flat_map(|part| part.chunks(PIECE)) {
        sum = crc32(sum, Some(piece));
        size += piece.len() as u64;
        deflater.compress(piece, &mut out);
        file.write_all(&out)?;
        out.clear();
    }
    deflater.finish(&mut out);
    // (The size modulo 2^32, as gzip wants it.)
    for tail in [sum as u32, size as u32] {
        out.extend(tail.to_le_bytes());
    }
    file.write_all(&out)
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
        self.ready_to_read(input, log)?;
        if !writable(&self.folder) {
            let shown = self.folder.as_os_str().as_encoded_bytes();
            log.error(text!["Unable to write to output folder: ", shown, "\n"]);
            return Err(Refused::ReadOnly);
        }
        Ok(())
    }

    fn ready_to_read(&mut self, input: &Path, log: &mut Messages) -> Result<(), Refused> {
        if self.folder.as_os_str().is_empty() {
            self.folder = input.into();
        }
        let shown = self.folder.as_os_str().as_encoded_bytes();
        if !self.folder.is_dir() {
            log.error(text!["Output folder invalid: ", shown, "\n"]);
            return Err(Refused::NoFolder);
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
        let parts = [&header.to_bytes()[..], &[0; 4], &voxels];
        let path = if let Some(level) = self.gzip {
            let path = with(path, ".nii.gz");
            gzip(&mut File::create(&path)?, &parts, level)?;
            path
        } else {
            let path = with(path, ".nii");
            let mut file = File::create(&path)?;
            parts.iter().try_for_each(|part| file.write_all(part))?;
            path
        };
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

    fn sidecar(&mut self, path: &Path, text: &[u8]) -> io::Result<()> {
        std::fs::write(with(path, ".json"), text)
    }

    fn text(&mut self, path: &Path, text: &[u8]) -> io::Result<()> {
        std::fs::write(with(path, ".txt"), text)
    }

    fn dataset(&mut self, folder: &Path, files: &[(&str, String)]) -> io::Result<()> {
        let folder = self.folder.join(folder);
        make_folders(&folder);
        for (name, text) in files {
            let path = folder.join(name);
            if !path.is_file() {
                std::fs::write(path, text)?;
            }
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
    /// The sidecars, each with the name of its image.
    pub sidecars: Vec<(String, Vec<u8>)>,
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

    fn sidecar(&mut self, path: &Path, text: &[u8]) -> io::Result<()> {
        let name = path.to_string_lossy().into_owned();
        self.sidecars.push((name, text.to_vec()));
        Ok(())
    }

    fn series(&mut self, series: Series, image: Option<Image>) {
        self.series.push((series, image));
    }
}
