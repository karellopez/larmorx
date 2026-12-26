// SPDX-License-Identifier: Apache-2.0
//! Image files as ITK 5.4.5 reads and writes them, whatever their format: one door for every
//! ANTs program.
//!
//! ITK picks the reader of a file and the writer of a name by asking its registered image IOs in
//! turn ([`READERS`], the order of ANTs 2.6.5's build): each looks at the name's extension, the
//! file's first bytes, or both ([`reader_of`], [`writer_of`]). [`read_header`] is
//! `ImageIOBase::ReadImageInformation`, [`read`] adds `Read`, [`write`] is
//! `ImageFileWriter::Write` with compression on, as ANTs' `WriteImage` sets it. NIfTI has its own
//! module ([`crate::nifti::itk`]).
//!
//! Voxel values are held in the file's own component type ([`Samples`]), interleaved as in ITK's
//! buffer; [`Samples::into_voxels`] gives them one component after the other, as
//! [`crate::nifti::itk::ItkImage`] holds them.
//!
//! Ported from ITK v5.4.5 (Apache-2.0) and the libraries it bundles; see `PROVENANCE.md`.

use std::io::Write;
use std::path::{Path, PathBuf};

use larmorx_core::defects::{self, Notices};
use larmorx_core::personal::PersonalDetails;
use rayon::prelude::*;

use crate::dicom::cond::{errno_of, os_text};
use crate::nifti::itk::{Frames, GeometrySource, ItkGeometry, ItkImage, ItkMeta, ItkVoxels};

mod biorad;
mod bmp;
mod bruker;
mod dictionary;
mod gdcm;
mod ge;
mod gipl;
mod hdf5;
mod jpeg;
mod jpeg2000;
mod meta;
mod mgh;
mod minc;
mod mrc;
mod nrrd;
mod png;
mod stimulate;
mod stream;
mod tiff;
mod vtk;

#[cfg(test)]
mod tests;

pub use dictionary::{Dictionary, Value};
pub use gdcm::person::{identifies_person, identifying_elements};

/// An image format ITK has an image IO for, in ANTs 2.6.5's build.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Bmp,
    BioRad,
    Bruker,
    Gdcm,
    Ge4,
    Ge5,
    Gipl,
    Hdf5,
    Jpeg,
    Jpeg2000,
    Lsm,
    Mgh,
    Minc,
    Mrc,
    Meta,
    Nifti,
    Nrrd,
    Png,
    Stimulate,
    Tiff,
    Vtk,
}

/// The image IOs in the order ITK asks them (`itkImageIOFactoryRegisterManager.h` of ANTs'
/// build).
pub const READERS: [Format; 21] = [
    Format::Bmp,
    Format::BioRad,
    Format::Bruker,
    Format::Gdcm,
    Format::Ge4,
    Format::Ge5,
    Format::Gipl,
    Format::Hdf5,
    Format::Jpeg,
    Format::Jpeg2000,
    Format::Lsm,
    Format::Mgh,
    Format::Minc,
    Format::Mrc,
    Format::Meta,
    Format::Nifti,
    Format::Nrrd,
    Format::Png,
    Format::Stimulate,
    Format::Tiff,
    Format::Vtk,
];

impl Format {
    /// Whether files of this format hold the image's direction.
    fn holds_direction(self) -> bool {
        matches!(
            self,
            Format::Gdcm
                | Format::Hdf5
                | Format::Meta
                | Format::Mgh
                | Format::Minc
                | Format::Nifti
                | Format::Nrrd
        )
    }

    /// The name of ITK's class.
    pub fn class(self) -> &'static str {
        match self {
            Format::Bmp => "BMPImageIO",
            Format::BioRad => "BioRadImageIO",
            Format::Bruker => "Bruker2dseqImageIO",
            Format::Gdcm => "GDCMImageIO",
            Format::Ge4 => "GE4ImageIO",
            Format::Ge5 => "GE5ImageIO",
            Format::Gipl => "GiplImageIO",
            Format::Hdf5 => "HDF5ImageIO",
            Format::Jpeg => "JPEGImageIO",
            Format::Jpeg2000 => "JPEG2000ImageIO",
            Format::Lsm => "LSMImageIO",
            Format::Mgh => "MGHImageIO",
            Format::Minc => "MINCImageIO",
            Format::Mrc => "MRCImageIO",
            Format::Meta => "MetaImageIO",
            Format::Nifti => "NiftiImageIO",
            Format::Nrrd => "NrrdImageIO",
            Format::Png => "PNGImageIO",
            Format::Stimulate => "StimulateImageIO",
            Format::Tiff => "TIFFImageIO",
            Format::Vtk => "VTKImageIO",
        }
    }
}

/// Why an image was not read or not written.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum Error {
    /// ITK throws, with this description.
    #[error("{0}")]
    Itk(String),
    /// ITK does it and larmorx does not yet.
    #[error("{0}")]
    Unsupported(String),
}

pub(crate) type Result<T> = std::result::Result<T, Error>;

/// An exception of `format`'s image IO.
fn failed<T>(format: Format, message: impl std::fmt::Display) -> Result<T> {
    Err(Error::Itk(format!(
        "ITK ERROR: {}: {message}",
        format.class()
    )))
}

fn unsupported<T>(message: impl Into<String>) -> Result<T> {
    Err(Error::Unsupported(message.into()))
}

/// The type of a voxel's components (`IOComponentEnum`; `long` and `long long` are one here).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Component {
    U8,
    I8,
    U16,
    I16,
    U32,
    I32,
    U64,
    I64,
    F32,
    F64,
}

impl Component {
    /// Its size in bytes.
    pub fn size(self) -> usize {
        match self {
            Component::U8 | Component::I8 => 1,
            Component::U16 | Component::I16 => 2,
            Component::U32 | Component::I32 | Component::F32 => 4,
            Component::U64 | Component::I64 | Component::F64 => 8,
        }
    }

    /// `ConvertPixelBuffer::DefaultAlphaValue`: the largest value of an integer type, 1 for
    /// floating-point types.
    pub fn default_alpha(self) -> f64 {
        match self {
            Component::U8 => f64::from(u8::MAX),
            Component::I8 => f64::from(i8::MAX),
            Component::U16 => f64::from(u16::MAX),
            Component::I16 => f64::from(i16::MAX),
            Component::U32 => f64::from(u32::MAX),
            Component::I32 => f64::from(i32::MAX),
            Component::U64 => u64::MAX as f64,
            Component::I64 => i64::MAX as f64,
            Component::F32 | Component::F64 => 1.0,
        }
    }
}

/// What a voxel's components are (`IOPixelEnum`, those the image IOs tell apart).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pixel {
    Scalar,
    Rgb,
    Rgba,
    Point,
    Vector,
    CovariantVector,
    SymmetricTensor,
    DiffusionTensor,
    Complex,
    /// The channels of an `itk::VectorImage`.
    VariableLengthVector,
}

/// What an image IO knows of a file before its voxels are read.
#[derive(Clone, Debug, PartialEq)]
pub struct Header {
    pub format: Format,
    pub component: Component,
    pub pixel: Pixel,
    /// Components per voxel.
    pub components: usize,
    pub size: Vec<usize>,
    pub spacing: Vec<f64>,
    pub origin: Vec<f64>,
    /// The direction of each axis (a column of ITK's direction matrix).
    pub direction: Vec<Vec<f64>>,
    pub dictionary: Dictionary,
}

impl Header {
    /// `SetNumberOfDimensions`: spacing 1, origin 0, axis-aligned.
    fn new(format: Format, component: Component, size: Vec<usize>) -> Self {
        let n = size.len();
        let mut h = Header {
            format,
            component,
            pixel: Pixel::Scalar,
            components: 1,
            spacing: vec![1.0; n],
            origin: vec![0.0; n],
            direction: (0..n)
                .map(|i| (0..n).map(|j| f64::from(u8::from(i == j))).collect())
                .collect(),
            size,
            dictionary: Dictionary::new(),
        };
        h.dictionary.text("ITK_InputFilterName", format.class());
        h
    }

    pub fn voxels(&self) -> usize {
        self.size.iter().product()
    }

    /// The number of component values.
    pub fn values(&self) -> usize {
        self.voxels() * self.components
    }

    /// The geometry of the image `ImageFileReader` makes of the file.
    pub fn geometry(&self) -> ItkGeometry {
        self.raw_geometry().with_positive_spacing()
    }

    fn raw_geometry(&self) -> ItkGeometry {
        let n = self.size.len();
        ItkGeometry {
            ndim: n,
            size: self.size.clone(),
            spacing: self.spacing.clone(),
            origin: self.origin.clone(),
            direction: (0..n)
                .map(|i| {
                    (0..n)
                        .map(|j| self.direction[j].get(i).copied().unwrap_or(0.0))
                        .collect()
                })
                .collect(),
            source: GeometrySource::Default,
            flipped: Vec::new(),
        }
    }

    /// The image: the header and its voxels, as the NIfTI reader gives them.
    pub fn with_voxels(&self, samples: Samples) -> ItkImage {
        ItkImage {
            geometry: self.geometry(),
            voxels: samples.into_voxels(self.components),
            intent_code: match self.pixel {
                Pixel::Vector | Pixel::CovariantVector | Pixel::VariableLengthVector => {
                    crate::nifti::itk::INTENT_VECTOR
                }
                _ => 0,
            },
            meta: self.meta(),
            series: self.series(),
        }
    }

    /// For the volumes ITK gives as an image's components: the frames of an MGH file, `TR` (or 1) seconds apart, and
    /// the time points of a MINC file.
    pub fn series(&self) -> Option<Frames> {
        if self.components < 2 {
            return None;
        }
        if self.format == Format::Minc {
            return minc::frames(self);
        }
        if self.format != Format::Mgh {
            return None;
        }
        let tr = match self.dictionary.get("TR") {
            Some(Value::Float(tr)) if *tr > 0.0 && tr.is_finite() => f64::from(*tr) / 1000.0,
            _ => 1.0,
        };
        Some(Frames {
            step: tr,
            start: 0.0,
            defect: &defects::ITK_132,
            what: "frames",
        })
    }

    /// The dictionary, with the two entries the NIfTI writer reads apart.
    pub fn meta(&self) -> ItkMeta {
        ItkMeta::from_dictionary(self.dictionary.clone()).with_original(&self.raw_geometry())
    }
}

/// Component values in the type of their file.
#[derive(Clone, Debug, PartialEq)]
pub enum Samples {
    U8(Vec<u8>),
    I8(Vec<i8>),
    U16(Vec<u16>),
    I16(Vec<i16>),
    U32(Vec<u32>),
    I32(Vec<i32>),
    U64(Vec<u64>),
    I64(Vec<i64>),
    F32(Vec<f32>),
    F64(Vec<f64>),
}

/// A type ANTs' programs write voxels as.
pub trait Sample: bytemuck::Pod + Send + Sync {
    const COMPONENT: Component;

    /// The values' bytes, in the machine's order.
    fn bytes_of(values: &[Self]) -> &[u8] {
        bytemuck::cast_slice(values)
    }
}

macro_rules! sample {
    ($($t:ty, $c:ident);*) => {$(
        impl Sample for $t {
            const COMPONENT: Component = Component::$c;
        }
    )*};
}

sample!(u8, U8; i8, I8; u16, U16; i16, I16; u32, U32; i32, I32; f32, F32; f64, F64);

/// Planar components (one after the other) as ITK's buffer holds them, interleaved.
pub fn interleaved<T: Copy + Send + Sync>(planar: &[T], components: usize) -> Vec<T> {
    let n = planar.len().checked_div(components).unwrap_or(0);
    (0..n * components)
        .into_par_iter()
        .with_min_len(1 << 16)
        .map(|i| planar[(i % components) * n + i / components])
        .collect()
}

macro_rules! each {
    ($s:expr, $v:ident => $e:expr) => {
        match $s {
            Samples::U8($v) => $e,
            Samples::I8($v) => $e,
            Samples::U16($v) => $e,
            Samples::I16($v) => $e,
            Samples::U32($v) => $e,
            Samples::I32($v) => $e,
            Samples::U64($v) => $e,
            Samples::I64($v) => $e,
            Samples::F32($v) => $e,
            Samples::F64($v) => $e,
        }
    };
}

impl Samples {
    /// `count` zeros.
    pub fn zeros(component: Component, count: usize) -> Self {
        match component {
            Component::U8 => Samples::U8(vec![0; count]),
            Component::I8 => Samples::I8(vec![0; count]),
            Component::U16 => Samples::U16(vec![0; count]),
            Component::I16 => Samples::I16(vec![0; count]),
            Component::U32 => Samples::U32(vec![0; count]),
            Component::I32 => Samples::I32(vec![0; count]),
            Component::U64 => Samples::U64(vec![0; count]),
            Component::I64 => Samples::I64(vec![0; count]),
            Component::F32 => Samples::F32(vec![0.0; count]),
            Component::F64 => Samples::F64(vec![0.0; count]),
        }
    }

    /// Values from bytes in the machine's order; a short buffer leaves zeros at the end.
    pub fn from_bytes(component: Component, count: usize, bytes: &[u8]) -> Self {
        let mut s = Self::zeros(component, count);
        let out = s.bytes_mut();
        let k = out.len().min(bytes.len());
        out[..k].copy_from_slice(&bytes[..k]);
        s
    }

    pub fn len(&self) -> usize {
        each!(self, v => v.len())
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn component(&self) -> Component {
        match self {
            Samples::U8(_) => Component::U8,
            Samples::I8(_) => Component::I8,
            Samples::U16(_) => Component::U16,
            Samples::I16(_) => Component::I16,
            Samples::U32(_) => Component::U32,
            Samples::I32(_) => Component::I32,
            Samples::U64(_) => Component::U64,
            Samples::I64(_) => Component::I64,
            Samples::F32(_) => Component::F32,
            Samples::F64(_) => Component::F64,
        }
    }

    pub fn bytes(&self) -> &[u8] {
        each!(self, v => bytemuck::cast_slice(v))
    }

    pub fn bytes_mut(&mut self) -> &mut [u8] {
        each!(self, v => bytemuck::cast_slice_mut(v))
    }

    /// Reverses the bytes of every value.
    pub fn swap_bytes(&mut self) {
        let size = self.component().size();
        swap_elements(self.bytes_mut(), size);
    }

    /// The values as `ItkImage` holds them: one component after the other, in the narrowest
    /// floating-point type that holds them exactly.
    pub fn into_voxels(self, components: usize) -> ItkVoxels {
        fn planar<T: Copy + Send + Sync, U: Send + Sync + Copy + Default>(
            v: &[T],
            components: usize,
            f: impl Fn(T) -> U + Send + Sync,
        ) -> Vec<U> {
            if components <= 1 {
                return v.par_iter().with_min_len(1 << 16).map(|&x| f(x)).collect();
            }
            let n = v.len() / components;
            (0..components * n)
                .into_par_iter()
                .with_min_len(1 << 16)
                .map(|i| f(v[(i % n) * components + i / n]))
                .collect()
        }
        match self {
            Samples::F32(v) if components <= 1 => ItkVoxels::F32(v),
            Samples::F64(v) if components <= 1 => ItkVoxels::F64(v),
            Samples::U8(v) => ItkVoxels::F32(planar(&v, components, f32::from)),
            Samples::I8(v) => ItkVoxels::F32(planar(&v, components, f32::from)),
            Samples::U16(v) => ItkVoxels::F32(planar(&v, components, f32::from)),
            Samples::I16(v) => ItkVoxels::F32(planar(&v, components, f32::from)),
            Samples::F32(v) => ItkVoxels::F32(planar(&v, components, |x| x)),
            Samples::U32(v) => ItkVoxels::F64(planar(&v, components, f64::from)),
            Samples::I32(v) => ItkVoxels::F64(planar(&v, components, f64::from)),
            Samples::U64(v) => ItkVoxels::F64(planar(&v, components, |x| x as f64)),
            Samples::I64(v) => ItkVoxels::F64(planar(&v, components, |x| x as f64)),
            Samples::F64(v) => ItkVoxels::F64(planar(&v, components, |x| x)),
        }
    }
}

/// Reverses the bytes of every `size`-byte element.
fn swap_elements(bytes: &mut [u8], size: usize) {
    if size > 1 {
        bytes
            .par_chunks_mut(size << 16)
            .for_each(|b| b.chunks_exact_mut(size).for_each(<[u8]>::reverse));
    }
}

/// An image to write.
#[derive(Clone, Copy, Debug)]
pub struct Image<'a> {
    pub geometry: &'a ItkGeometry,
    pub meta: &'a ItkMeta,
    pub component: Component,
    pub pixel: Pixel,
    pub components: usize,
    /// The voxels' components, interleaved, in the machine's byte order.
    pub data: &'a [u8],
    /// `ImageFileWriter::SetUseCompression`.
    pub compress: bool,
    /// What becomes of the elements of a DICOM file in the dictionary that identify a person.
    pub personal_details: PersonalDetails,
}

impl Image<'_> {
    fn ndim(&self) -> usize {
        self.geometry.ndim
    }

    /// `GetDirection(axis)`.
    fn axis(&self, axis: usize) -> Vec<f64> {
        (0..self.ndim())
            .map(|i| self.geometry.direction[i][axis])
            .collect()
    }

    /// `GetOrigin`: the physical point of the first voxel.
    fn origin(&self) -> Vec<f64> {
        self.geometry.written_origin()
    }
}

/// `itksys::SystemTools::GetFilenameLastExtension`: from the last dot of the file's name, or
/// nothing.
fn last_extension(name: &str) -> &str {
    let file = name.rsplit(['/', '\\']).next().unwrap_or(name);
    file.rfind('.').map_or("", |i| &file[i..])
}

/// `HasSupportedExtension(name, extensions, ignoreCase)`.
fn has_extension(name: &str, extensions: &[&str], ignore_case: bool) -> bool {
    let ext = last_extension(name);
    !ext.is_empty()
        && extensions.iter().any(|e| {
            if ignore_case {
                e.eq_ignore_ascii_case(ext)
            } else {
                *e == ext
            }
        })
}

/// How many bytes of a file the readers look at to recognise it.
const HEAD: usize = 1 << 16;

/// The first image IO that recognises the existing file `path` (`CreateImageIO` in read mode).
pub fn reader_of(path: &Path) -> Option<Format> {
    let name = path.to_string_lossy();
    let head = head_of(path)?;
    READERS
        .into_iter()
        .find(|f| can_read(*f, path, &name, &head))
}

/// [`reader_of`] as a program reads the file.
///
/// **ITK-158.** ITK's reader of Bruker's `2dseq` takes any file beside a `visu_pars`, whatever it is. With `fix` a file
/// of another name keeps its own format.
pub fn format_of(path: &Path, notices: &mut Notices) -> Option<Format> {
    let found = reader_of(path);
    // Two readers are asked before Bruker's.
    if matches!(found, Some(Format::Bmp | Format::BioRad))
        || !path.is_file()
        || !bruker::takes(path)
    {
        return found;
    }
    let what = format!("'{}' lies beside a visu_pars file", path.display());
    if notices.reproduce() {
        notices.add(
            &defects::ITK_158,
            format!("{what}: read as Bruker's 2dseq, as ITK does"),
        );
        return Some(Format::Bruker);
    }
    notices.add(
        &defects::ITK_158,
        format!("{what}, and is read by its own format; ITK reads it as Bruker's 2dseq"),
    );
    found
}

fn head_of(path: &Path) -> Option<Vec<u8>> {
    use std::io::Read;
    let mut head = Vec::with_capacity(HEAD);
    std::fs::File::open(path)
        .ok()?
        .take(HEAD as u64)
        .read_to_end(&mut head)
        .ok()?;
    Some(head)
}

/// `CanReadFile`.
fn can_read(format: Format, path: &Path, name: &str, head: &[u8]) -> bool {
    match format {
        Format::BioRad => biorad::can_read(name, head),
        Format::Gdcm => gdcm::can_read(path, head),
        Format::Bmp => bmp::can_read(head),
        Format::Gipl => gipl::can_read(path, name),
        Format::Hdf5 => hdf5::can_read(path, head),
        Format::Jpeg => jpeg::can_read(path, name, head),
        Format::Png => png::can_read(head),
        Format::Meta => meta::can_read(name, head),
        Format::Mgh => mgh::has_name(name),
        Format::Mrc => mrc::can_read(name, head),
        Format::Nifti => crate::nifti::itk::is_itk_nifti_file(path),
        Format::Nrrd => nrrd::can_read(name, head),
        Format::Stimulate => stimulate::can_read(name, head),
        Format::Lsm | Format::Tiff => tiff::can_read(path, name, head, format),
        Format::Vtk => vtk::can_read(name, head),
        // Formats not read yet: recognised, so that a program can say which one it is.
        Format::Bruker => bruker::can_read(path),
        Format::Ge4 => ge::is_version4(head),
        Format::Ge5 => ge::is_version5(head, path.metadata().map_or(0, |m| m.len())),
        Format::Jpeg2000 => has_extension(name, &[".j2k", ".jp2", ".jpt"], true),
        Format::Minc => minc::can_read(name),
    }
}

/// The first image IO that writes files of this name (`CreateImageIO` in write mode).
pub fn writer_of(name: &str) -> Option<Format> {
    READERS.into_iter().find(|f| can_write(*f, name))
}

/// `CanWriteFile`: by the name alone.
fn can_write(format: Format, name: &str) -> bool {
    match format {
        Format::Bmp => has_extension(name, &[".bmp", ".BMP"], false),
        Format::BioRad => has_extension(name, &[".pic"], false),
        Format::Gdcm => has_extension(name, &[".dcm", ".DCM", ".dicom", ".DICOM"], false),
        Format::Hdf5 => has_extension(
            name,
            &[
                ".hdf", ".h4", ".hdf4", ".h5", ".hdf5", ".he4", ".he5", ".hd5",
            ],
            true,
        ),
        Format::Jpeg => has_extension(name, &jpeg::EXTENSIONS, false),
        Format::Jpeg2000 => has_extension(name, &[".j2k", ".jp2", ".jpt"], true),
        Format::Lsm => has_extension(name, &[".lsm"], true),
        Format::Minc => has_extension(name, &[".mnc", ".mnc2"], true),
        Format::Mrc => has_extension(name, &mrc::EXTENSIONS, true),
        Format::Meta => has_extension(name, &[".mha", ".mhd"], true),
        Format::Nifti => crate::nifti::itk::is_itk_nifti_name(Path::new(name)),
        Format::Nrrd => has_extension(name, &nrrd::EXTENSIONS, true),
        Format::Png => has_extension(name, &[".png", ".PNG"], false),
        Format::Stimulate => has_extension(name, &[".spr"], true),
        Format::Tiff => has_extension(name, &[".tif", ".TIF", ".tiff", ".TIFF"], false),
        Format::Vtk => has_extension(name, &[".vtk"], true),
        Format::Bruker | Format::Ge4 | Format::Ge5 => false,
        Format::Gipl => gipl::has_name(name),
        Format::Mgh => mgh::has_name(name),
    }
}

/// `ReadImageInformation` of the file `path`, which [`reader_of`] gave to `format`.
///
/// `notices` holds D13's mode, for the defects of the readers.
pub fn read_header(path: &Path, format: Format, notices: &mut Notices) -> Result<Header> {
    match format {
        Format::BioRad => biorad::read_header(path, notices),
        Format::Bmp => bmp::read_header(path, notices),
        Format::Bruker => bruker::read_header(path, notices),
        Format::Gdcm => gdcm::read_header(path, notices),
        Format::Ge4 | Format::Ge5 => ge::read_header(path, format),
        Format::Gipl => gipl::read_header(path),
        Format::Hdf5 => hdf5::read_header(path),
        Format::Jpeg => jpeg::read_header(path),
        Format::Jpeg2000 => jpeg2000::read_header(path, notices),
        Format::Png => png::read_header(path),
        Format::Meta => meta::read_header(path),
        Format::Mgh => mgh::read_header(path),
        Format::Minc => minc::read_header(path, notices),
        Format::Mrc => mrc::read_header(path),
        Format::Nrrd => nrrd::read_header(path),
        Format::Stimulate => stimulate::read_header(path, notices),
        Format::Lsm | Format::Tiff => tiff::read_header(path, format, notices),
        Format::Vtk => vtk::read_header(path, notices),
        _ => not_yet(format),
    }
}

/// `ReadImageInformation` and `Read`.
pub fn read(path: &Path, format: Format, notices: &mut Notices) -> Result<(Header, Samples)> {
    match format {
        Format::BioRad => biorad::read(path, notices),
        Format::Bmp => bmp::read(path, notices),
        Format::Bruker => bruker::read(path, notices),
        Format::Gdcm => gdcm::read(path, notices),
        Format::Ge4 | Format::Ge5 => ge::read(path, format),
        Format::Gipl => gipl::read(path, notices),
        Format::Hdf5 => hdf5::read(path),
        Format::Jpeg => jpeg::read(path, notices),
        Format::Jpeg2000 => jpeg2000::read(path, notices),
        Format::Png => png::read(path),
        Format::Meta => meta::read(path, notices),
        Format::Mgh => mgh::read(path, notices),
        Format::Minc => minc::read(path, notices),
        Format::Mrc => mrc::read(path, notices),
        Format::Nrrd => nrrd::read(path),
        Format::Stimulate => stimulate::read(path, notices),
        Format::Lsm | Format::Tiff => tiff::read(path, format, notices),
        Format::Vtk => vtk::read(path, notices),
        _ => not_yet(format),
    }
}

fn not_yet<T>(format: Format) -> Result<T> {
    unsupported(format!(
        "files of ITK's {} are not supported yet",
        format.class()
    ))
}

/// Writes `image` to `name` with `format`'s image IO ([`writer_of`]; not NIfTI's), compressed
/// where the format can be.
///
/// **ITK-135.** Most formats have no place for the direction, and ITK's writers say nothing when
/// one is lost: kept, with a notice.
pub fn write(name: &str, format: Format, image: &Image<'_>, notices: &mut Notices) -> Result<()> {
    if image.geometry.size.contains(&0) {
        return Err(Error::Itk(format!(
            "ITK ERROR: ImageFileWriter: Largest possible region does not fully contain requested \
             paste IO region: an image of size {:?}",
            image.geometry.size
        )));
    }
    let without = (image.personal_details == PersonalDetails::Remove)
        .then(|| gdcm::person::without(&image.meta.dictionary))
        .flatten()
        .map(|dictionary| ItkMeta {
            dictionary,
            ..image.meta.clone()
        });
    let image = &Image {
        meta: without.as_ref().unwrap_or(image.meta),
        ..*image
    };
    match format {
        Format::BioRad => biorad::write(name, image, notices),
        Format::Bmp => bmp::write(name, image),
        Format::Gipl => gipl::write(name, image, notices),
        Format::Hdf5 => hdf5::write(name, image),
        Format::Jpeg => jpeg::write(name, image, notices),
        Format::Jpeg2000 => jpeg2000::write(name, image, notices),
        Format::Png => png::write(name, image, notices),
        Format::Meta => {
            empty_lists(name, image, notices)?;
            meta::write(name, image)
        }
        Format::Mgh => mgh::write(name, image, notices),
        Format::Minc => minc::write(name, image),
        Format::Mrc => mrc::write(name, image),
        Format::Nrrd => nrrd::write(name, image),
        Format::Stimulate => stimulate::write(name, image, notices),
        Format::Lsm | Format::Tiff => tiff::write(name, format, image, notices),
        Format::Vtk => vtk::write(name, image),
        Format::Gdcm => gdcm::write::write(name, image, notices),
        _ => unsupported(format!("{name}: ITK's {} writes no files", format.class())),
    }?;
    if !format.holds_direction() && !axis_aligned(image.geometry) {
        notices.add(
            &defects::ITK_135,
            format!(
                "'{name}' does not hold the image's direction: {} files have no place for it",
                format.class().trim_end_matches("ImageIO")
            ),
        );
    }
    Ok(())
}

/// **ITK-158.** An empty list of numbers in the dictionary, as every image of Bruker's has one, ends ITK's writer of
/// MetaImage files: it reads the element before the first. Such an entry has nothing to write.
fn empty_lists(name: &str, image: &Image<'_>, notices: &mut Notices) -> Result<()> {
    let empty = |v: &Value| matches!(v, Value::Doubles(l) if l.is_empty());
    let Some((key, _)) = image.meta.dictionary.iter().find(|(_, v)| empty(v)) else {
        return Ok(());
    };
    let key = String::from_utf8_lossy(key);
    let what = format!("'{name}': the entry {key} is an empty list, at which ITK's writer crashes");
    notices.add(&defects::ITK_158, what);
    if notices.reproduce() {
        return failed(
            Format::Meta,
            format!("{name}: the entry {key} is an empty list"),
        );
    }
    Ok(())
}

/// Whether the direction is the identity, which every format's reader gives where the file holds
/// none.
fn axis_aligned(g: &ItkGeometry) -> bool {
    (0..g.ndim).all(|i| (0..g.ndim).all(|j| g.direction[i][j] == f64::from(u8::from(i == j))))
}

/// ITK-146: a writer that puts the first of `slices` slices into the file and says nothing.
/// Refused by default; with `reproduce` the writer goes on.
fn one_slice_only(name: &str, format: Format, slices: usize, notices: &mut Notices) -> Result<()> {
    if slices < 2 {
        return Ok(());
    }
    if notices.fix() {
        notices.add(
            &defects::ITK_146,
            format!("'{name}' cannot hold the {slices} slices of the image; ITK writes the first"),
        );
        let class = format.class().trim_end_matches("ImageIO");
        return failed(
            format,
            format!("such a {class} file holds one slice and the image has {slices}"),
        );
    }
    notices.add(
        &defects::ITK_146,
        format!("only the first of {slices} slices is written to '{name}', as ITK does"),
    );
    Ok(())
}

/// The first `count` bytes of a file, unpacked when they are gzip data (zlib's `gzopen`, which
/// reads other files as they are).
pub(crate) fn gz_head(path: &Path, count: usize) -> std::io::Result<Vec<u8>> {
    use std::io::{BufRead, BufReader, Read};
    let mut file = BufReader::new(std::fs::File::open(path)?);
    let mut head = Vec::with_capacity(count.min(1 << 16));
    if file.fill_buf()?.starts_with(&[0x1f, 0x8b]) {
        flate2::bufread::MultiGzDecoder::new(file)
            .take(count as u64)
            .read_to_end(&mut head)?;
    } else {
        file.take(count as u64).read_to_end(&mut head)?;
    }
    Ok(head)
}

/// A whole file, unpacked as [`gz_head`].
fn gz_bytes(path: &Path) -> std::io::Result<Vec<u8>> {
    gz_head(path, usize::MAX >> 1)
}

/// zlib data of `data` (`deflateInit(level)`, one stream).
fn deflate(data: &[u8], level: u32) -> Vec<u8> {
    let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::new(level));
    z.write_all(data).expect("writing into memory");
    z.finish().expect("writing into memory")
}

/// Writes gzip data of `data` with NrrdIO's plain header (no time, no name, the system Unix).
fn gzip_into(f: &mut impl std::io::Write, data: &[u8], level: u32) -> std::io::Result<()> {
    let mut z = flate2::GzBuilder::new()
        .operating_system(3)
        .write(f, flate2::Compression::new(level));
    z.write_all(data)?;
    z.finish().map(|_| ())
}

/// `SpatialOrientationAdapter::FromDirectionCosines` of a 3D image as three letters: for each
/// axis the side it starts from (`R`, `L`, `A`, `P`, `I`, `S`), the largest cosines first (of
/// equal ones the last in the order of rows, then columns).
fn orientation_acronym(image: &Image<'_>) -> String {
    let d = &image.geometry.direction;
    let mut left: Vec<(f64, usize, usize)> = (0..3)
        .flat_map(|c| (0..3).map(move |r| (c, r)))
        .map(|(c, r)| (d[c][r].abs(), c, r))
        .collect();
    let mut letters = ['?'; 3];
    for _ in 0..3 {
        let &(_, c, r) = left
            .iter()
            .reduce(|a, b| if b.0 >= a.0 { b } else { a })
            .expect("one row and column are left");
        let positive = d[c][r] > 0.0;
        letters[r] = match (c, positive) {
            (0, true) => 'R',
            (0, false) => 'L',
            (1, true) => 'A',
            (1, false) => 'P',
            (_, true) => 'I',
            (_, false) => 'S',
        };
        left.retain(|&(_, c2, r2)| c2 != c && r2 != r);
    }
    letters.iter().collect()
}

/// Reads the whole file, or ITK's words for one that cannot be opened (`OpenFileForReading`).
fn file_bytes(path: &Path, format: Format) -> Result<Vec<u8>> {
    std::fs::read(path).or_else(|e| {
        failed(
            format,
            format!(
                "Could not open file: {} for reading.\nReason: {}",
                path.display(),
                os_text(errno_of(&e))
            ),
        )
    })
}

/// The voxels `out` from the bytes `data` of the file.
///
/// **ITK-136.** The readers of VTK, GIPL, MRC and MGH files do not look whether the file holds the
/// whole image: a file cut short is read, its missing voxels what the memory holds. With `fix` an
/// error, with `reproduce` zeros in their place.
fn copy_voxels(
    out: &mut [u8],
    data: &[u8],
    path: &Path,
    format: Format,
    notices: &mut Notices,
) -> Result<()> {
    let n = data.len().min(out.len());
    if n < out.len() {
        let name = path.display();
        if notices.fix() {
            notices.add(
                &defects::ITK_136,
                format!("'{name}' is refused: it ends before its last voxel; ITK reads it"),
            );
            return failed(
                format,
                format!(
                    "'{name}' ends before its last voxel: {n} bytes of {}",
                    out.len()
                ),
            );
        }
        notices.add(
            &defects::ITK_136,
            format!("the voxels missing at the end of '{name}' are 0; ITK leaves memory there"),
        );
    }
    out[..n].copy_from_slice(&data[..n]);
    Ok(())
}

/// Writes a whole file (`OpenFileForWriting`).
fn write_file(path: &Path, format: Format, parts: &[&[u8]]) -> Result<()> {
    write_with(path, format, |f| {
        parts.iter().try_for_each(|p| f.write_all(p))
    })
}

/// Writes a file piece by piece, so that nothing as large as the image is held twice.
fn write_with(
    path: &Path,
    format: Format,
    write: impl FnOnce(&mut std::io::BufWriter<std::fs::File>) -> std::io::Result<()>,
) -> Result<()> {
    let run = || -> std::io::Result<()> {
        let mut f = std::io::BufWriter::new(std::fs::File::create(path)?);
        write(&mut f)?;
        f.flush()
    };
    run().or_else(|e| {
        failed(
            format,
            format!(
                "Could not open file: {} for writing.\nReason: {}",
                path.display(),
                os_text(errno_of(&e))
            ),
        )
    })
}

/// A file named in a header: beside the header unless its name is absolute.
fn beside(header: &Path, name: &str) -> PathBuf {
    let p = Path::new(name);
    if p.is_absolute() || name.starts_with('/') {
        return p.to_owned();
    }
    header.parent().unwrap_or(Path::new("")).join(p)
}
