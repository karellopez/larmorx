// SPDX-License-Identifier: Apache-2.0 AND BSD-3-Clause
//! The files of an image in the form asked for (`-e`, `-z`, `--big-endian`): NIfTI, NRRD, FreeSurfer's
//! MGH, JNIfTI as text and in binary form (`nii_saveNII`, `nii_saveForeign`, `nii_dicom_batch.cpp`).
//!
//! Voxels go into the file by pieces, turned into the other byte order or compressed on their way:
//! no second image in memory.

mod jnifti;
mod mgh;
mod nrrd;

use std::borrow::Cow;
use std::fs::File;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use larmorx_core::miniz::deflate::Deflater;
use larmorx_core::parallel::resolve_threads;
use larmorx_core::zlib::{adler32, crc32};

use super::Options;
use super::output::with;
use crate::{DicomHeader, NiftiHeader, nifti};

/// The kind of image files (`-e`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Format {
    /// `.nii` (`n`, the default).
    #[default]
    Nifti,
    /// `.nrrd`, or `.nhdr` with `.raw.gz` (`y`).
    Nrrd,
    /// FreeSurfer's `.mgh`, `.mgz` (`o`).
    Mgh,
    /// JNIfTI, a JSON text: `.jnii` (`j`).
    Jnifti,
    /// The same in binary form: `.bnii` (`b`).
    Bjnifti,
}

impl Format {
    /// The endings of its files, uncompressed and compressed.
    pub fn endings(self) -> [&'static str; 2] {
        match self {
            Format::Nifti => [".nii", ".nii.gz"],
            Format::Nrrd => [".nrrd", ".nhdr"],
            Format::Mgh => [".mgh", ".mgz"],
            Format::Jnifti => [".jnii"; 2],
            Format::Bjnifti => [".bnii"; 2],
        }
    }

    /// What is said of voxels the format does not hold.
    pub(super) fn refuses(self, datatype: i16) -> Option<String> {
        let held = [nifti::UINT8, nifti::INT16, nifti::INT32, nifti::FLOAT32];
        (self == Format::Mgh && !held.contains(&datatype))
            .then(|| format!("MGH format does not support NIfTI datatype {datatype}\n"))
    }
}

/// An image on its way into its files.
#[derive(Clone, Debug)]
pub struct Picture<'a> {
    pub header: &'a NiftiHeader,
    /// In the order NIfTI wants, the lowest byte of a number first.
    pub voxels: Cow<'a, [u8]>,
    /// The first file's header.
    pub dicom: &'a DicomHeader,
    /// Each volume's b-value and direction in the image's axes, for the formats that hold them.
    pub directions: &'a [[f32; 4]],
    pub options: &'a Options,
}

impl Picture<'_> {
    fn fix(&self) -> bool {
        self.options.prefs.defects.fix()
    }

    /// The voxels, their numbers turned round where a file wants the highest byte first.
    fn voxels(&self, turned: bool) -> Part<'_> {
        let size = self.header.voxel_bytes();
        Part {
            bytes: &self.voxels,
            how: if turned && matches!(size, 2 | 4 | 8) {
                How::Turned(size)
            } else {
                How::Same
            },
        }
    }
}

/// How bytes go into a file.
#[derive(Clone, Copy, Debug)]
enum How {
    Same,
    /// Every number of so many bytes with its last byte first.
    Turned(usize),
    /// One colour of three.
    Colour(usize),
}

/// Bytes on their way into a file.
#[derive(Clone, Copy, Debug)]
struct Part<'a> {
    bytes: &'a [u8],
    how: How,
}

impl<'a> From<&'a [u8]> for Part<'a> {
    fn from(bytes: &'a [u8]) -> Part<'a> {
        let how = How::Same;
        Part { bytes, how }
    }
}

/// Hands on the bytes of all parts, piece by piece.
fn pieces(parts: &[Part], mut take: impl FnMut(&[u8]) -> io::Result<()>) -> io::Result<()> {
    const PIECE: usize = 3 << 19; // whole numbers, whole colours
    let mut own = Vec::new();
    for part in parts {
        for piece in part.bytes.chunks(PIECE) {
            own.clear();
            match part.how {
                How::Same => {
                    take(piece)?;
                    continue;
                }
                How::Turned(size) => {
                    own.extend_from_slice(piece);
                    crate::voxels::swap(&mut own, size);
                }
                How::Colour(k) => own.extend(piece.iter().skip(k).step_by(3)),
            }
            take(&own)?;
        }
    }
    Ok(())
}

/// miniz's compressor on the threads of a conversion; its bytes do not depend on them.
fn deflater(level: u32, options: &Options) -> Deflater {
    Deflater::new(level).on_threads(resolve_threads(options.n_threads))
}

/// A gzip file (RFC 1952) as the original's own compressor writes it (`writeNiiGz`): miniz's bytes, no
/// name, no time. The compressed bytes go to the file as they are made, not into memory first.
/// `counted`: bytes that count for the check sum and are not in the file.
fn gzip(
    file: &mut impl Write,
    parts: &[Part],
    counted: &[u8],
    level: u32,
    options: &Options,
) -> io::Result<()> {
    let mut out = vec![0x1f, 0x8b, 8, 0, 0, 0, 0, 0, 0, 0xff];
    // (The original takes 10 for 9 and what is above for its default.)
    let level = if level > 10 { 6 } else { level.min(9) };
    let mut deflater = deflater(level, options);
    let (mut sum, mut size) = (0, 0u64);
    pieces(parts, |piece| {
        sum = crc32(sum, Some(piece));
        size += piece.len() as u64;
        deflater.compress(piece, &mut out);
        file.write_all(&out)?;
        out.clear();
        Ok(())
    })?;
    if !counted.is_empty() {
        sum = crc32(sum, Some(counted));
    }
    deflater.finish(&mut out);
    // (The size modulo 2^32, as gzip wants it.)
    for tail in [sum as u32, size as u32] {
        out.extend(tail.to_le_bytes());
    }
    file.write_all(&out)
}

/// A zlib stream (RFC 1950) with miniz's bytes; gives its length.
fn zlib(file: &mut impl Write, parts: &[Part], level: u32, options: &Options) -> io::Result<u64> {
    let mut out = vec![0x78, 1];
    let mut deflater = deflater(level.min(10), options);
    let (mut sum, mut size) = (1, 0);
    pieces(parts, |piece| {
        sum = adler32(sum, Some(piece));
        deflater.compress(piece, &mut out);
        size += out.len() as u64;
        file.write_all(&out)?;
        out.clear();
        Ok(())
    })?;
    deflater.finish(&mut out);
    out.extend((sum as u32).to_be_bytes());
    file.write_all(&out)?;
    Ok(size + out.len() as u64)
}

/// A file of these parts, compressed or not.
fn store(path: &Path, parts: &[Part], level: Option<u32>, options: &Options) -> io::Result<()> {
    let mut file = File::create(path)?;
    match level {
        Some(level) => gzip(&mut file, parts, &[], level, options),
        None => pieces(parts, |piece| file.write_all(piece)),
    }
}

pub(super) use nrrd::frame_holds;

/// Writes an image's files at `path`; gives the image's own.
pub(super) fn write(path: &Path, image: &Picture) -> io::Result<PathBuf> {
    let options = image.options;
    let at = with(
        path,
        options.format.endings()[usize::from(options.gzip.is_some())],
    );
    match options.format {
        Format::Nifti => {
            let turned = options.big_endian;
            let header = if turned {
                image.header.to_big_endian()
            } else {
                image.header.to_bytes()
            };
            let parts = [header[..].into(), [0; 4][..].into(), image.voxels(turned)];
            store(&at, &parts, options.gzip, options)?;
        }
        Format::Nrrd => nrrd::write(path, &at, image)?,
        Format::Mgh => mgh::write(&at, image)?,
        Format::Jnifti => jnifti::write_text(&at, image)?,
        Format::Bjnifti => jnifti::write_binary(&at, image)?,
    }
    Ok(at)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parts_of_a_file() {
        let bytes: Vec<u8> = (0..12).collect();
        let of = |how| {
            let mut out = Vec::new();
            let part = Part { bytes: &bytes, how };
            pieces(&[part, bytes[..2].into()], |p| {
                out.extend_from_slice(p);
                Ok(())
            })
            .unwrap();
            out
        };
        assert_eq!(of(How::Same)[10..], [10, 11, 0, 1]);
        assert_eq!(of(How::Turned(4))[..5], [3, 2, 1, 0, 7]);
        assert_eq!(of(How::Colour(1)), [1, 4, 7, 10, 0, 1]);
    }

    #[test]
    fn a_zlib_stream() {
        let data = vec![7u8; 70_000];
        let mut out = Vec::new();
        let size = zlib(&mut out, &[data[..].into()], 6, &Options::default()).unwrap();
        assert_eq!(size, out.len() as u64);
        let mut inflate = larmorx_core::zlib::Inflate::init().unwrap();
        let mut back = vec![0; 80_000];
        let (status, _, n) = inflate.inflate(&out, &mut back, 4);
        assert_eq!((status, &back[..n]), (1, &data[..]));
    }
}
