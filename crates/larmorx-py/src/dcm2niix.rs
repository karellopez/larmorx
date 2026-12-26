// SPDX-License-Identifier: Apache-2.0
//! Binding of dcm2niix's port (`larmorx_dcm2niix::series`): `lx.dcm2niix` and `lx.dicom`.
//!
//! The options cross as a dict of keyword names (`larmorx.dicom` checks them); every series comes back as a
//! dict: its image files, or its images in memory with their voxels as they were made (no copy), its
//! gradients, its sidecar and the DICOM files it is made of. The GIL is released while files are read.

use std::borrow::Cow;
use std::ffi::OsStr;
use std::io;
use std::path::{Path, PathBuf};

use larmorx_core::defects::Notices;
use larmorx_dcm2niix::nifti as nifti_types;
use larmorx_dcm2niix::series::{
    Conflict, Folder, Format, Gradients, Memory, Options, Output, Picture, Range16, Refused,
    Search, Series, Sidecar, Stack, Which, convert, convert_files,
};
use larmorx_dcm2niix::{Image, Messages, NiftiHeader, Prefs, Stream};
use larmorx_io::nifti;
use numpy::PyArray1;
use numpy::ndarray::Array2;
use numpy::{IntoPyArray, PyArray2};
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::types::{PyBytes, PyDict, PyList};

use crate::defects::{mode_from_py, notices_to_py};

/// An image that was made: its path without extension, and its file or itself.
struct Made {
    path: PathBuf,
    file: Option<PathBuf>,
    image: Option<Image>,
}

/// A series with its images.
struct Done {
    series: Series,
    images: Vec<Made>,
}

/// Takes what a conversion makes, into files or into memory, and keeps what each series told.
#[derive(Default)]
struct Collect {
    folder: Option<Folder>,
    /// Only for the names it has given.
    names: Memory,
    /// The images since the last series.
    images: Vec<Made>,
    sidecars: Vec<(PathBuf, Vec<u8>)>,
    done: Vec<Done>,
}

impl Output for Collect {
    fn ready(&mut self, input: &Path, log: &mut Messages) -> Result<(), Refused> {
        self.folder.as_mut().map_or(Ok(()), |f| f.ready(input, log))
    }

    fn ready_to_read(&mut self, input: &Path, log: &mut Messages) -> Result<(), Refused> {
        let folder = self.folder.as_mut();
        folder.map_or(Ok(()), |f| f.ready_to_read(input, log))
    }

    fn path(&self, name: &str) -> PathBuf {
        let folder = self.folder.as_ref();
        folder.map_or_else(|| name.into(), |folder| folder.path(name))
    }

    fn place(&mut self, name: &str, conflict: Conflict, log: &mut Messages) -> Option<PathBuf> {
        match &mut self.folder {
            Some(folder) => folder.place(name, conflict, log),
            None => self.names.place(name, conflict, log),
        }
    }

    fn reserve(
        &mut self,
        name: &str,
        conflict: Conflict,
        options: &Options,
        log: &mut Messages,
        notices: &mut Notices,
    ) -> Option<PathBuf> {
        match &mut self.folder {
            Some(folder) => folder.reserve(name, conflict, options, log, notices),
            None => self.names.place(name, conflict, log),
        }
    }

    fn image(
        &mut self,
        path: &Path,
        header: &NiftiHeader,
        voxels: Cow<'_, [u8]>,
    ) -> io::Result<()> {
        // The name is taken from now on.
        self.names
            .image(path, &NiftiHeader::default(), Cow::Borrowed(&[]))?;
        self.images.push(Made {
            path: path.into(),
            file: None,
            image: Some(Image {
                header: header.clone(),
                voxels: voxels.into_owned(),
            }),
        });
        Ok(())
    }

    fn picture(&mut self, path: &Path, picture: Picture<'_>) -> io::Result<()> {
        let Some(folder) = &mut self.folder else {
            return self.image(path, picture.header, picture.voxels);
        };
        folder.picture(path, picture)?;
        self.images.push(Made {
            path: path.into(),
            file: folder.written.last().cloned(),
            image: None,
        });
        Ok(())
    }

    fn gradients(&mut self, path: &Path, gradients: &Gradients, separator: char) -> io::Result<()> {
        let folder = self.folder.as_mut();
        folder.map_or(Ok(()), |f| f.gradients(path, gradients, separator))
    }

    fn sidecar(&mut self, path: &Path, text: &[u8]) -> io::Result<()> {
        self.sidecars.push((path.into(), text.to_vec()));
        let folder = self.folder.as_mut();
        folder.map_or(Ok(()), |f| f.sidecar(path, text))
    }

    fn text(&mut self, path: &Path, text: &[u8]) -> io::Result<()> {
        let folder = self.folder.as_mut();
        folder.map_or(Ok(()), |f| f.text(path, text))
    }

    fn dataset(&mut self, at: &Path, files: &[(&str, String)]) -> io::Result<()> {
        let folder = self.folder.as_mut();
        folder.map_or(Ok(()), |f| f.dataset(at, files))
    }

    fn series(&mut self, series: Series, _: Option<Image>) {
        let images = std::mem::take(&mut self.images);
        self.done.push(Done { series, images });
    }
}

fn wrong(key: &str, value: &str) -> PyErr {
    PyValueError::new_err(format!("{key} cannot be {value:?}"))
}

/// The options given, by the names of `larmorx.dicom`; the rest are the program's.
fn options(given: &Bound<'_, PyDict>) -> PyResult<Options> {
    let mut o = Options {
        sidecar: Sidecar::Beside,
        ..Options::default()
    };
    for (key, value) in given {
        let key: String = key.extract()?;
        let word = || value.extract::<String>();
        let yes = || value.extract::<bool>();
        match key.as_str() {
            "name" => o.name = word()?,
            "format" => {
                o.format = match word()?.as_str() {
                    "nifti" => Format::Nifti,
                    "nrrd" => Format::Nrrd,
                    "mgh" => Format::Mgh,
                    "jnifti" => Format::Jnifti,
                    "bjnifti" => Format::Bjnifti,
                    other => return Err(wrong(&key, other)),
                }
            }
            "level" => o.gzip = value.extract()?,
            "split_volumes" => o.volumes_apart = yes()?,
            "big_endian" => o.big_endian = yes()?,
            "sidecar" => {
                o.sidecar = match word()?.as_str() {
                    "none" => Sidecar::None,
                    "beside" => Sidecar::Beside,
                    "only" => Sidecar::Only,
                    other => return Err(wrong(&key, other)),
                }
            }
            "anonymous" => o.anonymous = yes()?,
            "subject" => o.bids_subject = word()?,
            "session" => o.bids_session = word()?,
            "comment" => o.comment = word()?,
            "person_text" => o.text = yes()?,
            "existing" => {
                o.conflict = match word()?.as_str() {
                    "skip" => Conflict::Skip,
                    "overwrite" => Conflict::Overwrite,
                    "letter" => Conflict::AddLetter,
                    other => return Err(wrong(&key, other)),
                }
            }
            "name_endings" => o.name_endings = yes()?,
            "depth" => o.depth = value.extract()?,
            "folder_is_series" => o.by_folder = yes()?,
            "single_file" => o.single_file = yes()?,
            "series" => o.which = Which::These(value.extract()?),
            "ignore_derived" => o.ignore_derived = yes()?,
            "stack" => {
                (o.stack, o.by_series_number) = match word()?.as_str() {
                    "auto" => (Stack::XRay, false),
                    "always" => (Stack::Always, false),
                    "never" => (Stack::Never, false),
                    "series-number" => (Stack::XRay, true),
                    other => return Err(wrong(&key, other)),
                }
            }
            "stack_varying" => o.stack_varying = yes()?,
            "philips_precise" => o.philips_precise = yes()?,
            "range16" => {
                o.range16 = match word()?.as_str() {
                    "kept" => Range16::Kept,
                    "stretched" => Range16::Stretched,
                    "signed" => Range16::Signed,
                    other => return Err(wrong(&key, other)),
                }
            }
            "turn_3d" => o.turn_3d = yes()?,
            "crop" => o.crop = yes()?,
            "turn_rows" => o.turn_rows = yes()?,
            "ignore_trigger_times" => o.prefs.ignore_trigger_times = yes()?,
            "compare_ge_times" => o.compare_ge_times = yes()?,
            "ge_gradient_cycling" => o.diffusion_cycling = value.extract()?,
            "verbose" => o.prefs.verbose = value.extract()?,
            "rename" => o.rename = yes()?,
            "find" => {
                if yes()? {
                    o.search = Search::List;
                }
            }
            _ => return Err(wrong("an option", &key)),
        }
    }
    Ok(o)
}

/// An image as `nifti_read` gives a file: `(voxels, affine, header, fixes, colour)`, the voxels as bytes in
/// the header's type and order. `colour`: three bytes a voxel, a type `Image` headers do not have; the
/// header tells one.
fn image_to_py<'py>(py: Python<'py>, image: Image) -> PyResult<Bound<'py, PyAny>> {
    let bad = |e: nifti::HeaderError| PyValueError::new_err(e.to_string());
    let mut own = image.header;
    let colour = own.datatype == nifti_types::RGB24;
    if colour {
        (own.datatype, own.bitpix) = (nifti_types::UINT8, 8);
    }
    let mut header = nifti::NiftiHeader::parse(&own.to_bytes()).map_err(bad)?;
    let fixes: Vec<&str> = header
        .apply_load_fixes()
        .map_err(bad)?
        .iter()
        .map(|f| f.0)
        .collect();
    let affine = crate::nifti::affine_to_py(py, &header.best_affine().map_err(bad)?);
    let voxels: Bound<'py, PyArray1<u8>> = image.voxels.into_pyarray(py);
    let header = crate::nifti::header_to_dict(py, &header)?;
    Ok((voxels, affine, header, fixes, colour)
        .into_pyobject(py)?
        .into_any())
}

fn done_to_py<'py>(
    py: Python<'py>,
    done: Done,
    files: &[PathBuf],
    sidecar: Option<Vec<u8>>,
) -> PyResult<Bound<'py, PyDict>> {
    let out = PyDict::new(py);
    let (series, header) = (&done.series, &done.series.header);
    out.set_item("path", series.path.as_os_str())?;
    out.set_item("key", header.series_uid_crc)?;
    out.set_item("number", header.series_num)?;
    out.set_item("uid", header.series_instance_uid.to_string())?;
    let its: Vec<&OsStr> = series.files.iter().map(|&i| files[i].as_os_str()).collect();
    out.set_item("files", its)?;
    out.set_item("sidecar", sidecar.map(|text| PyBytes::new(py, &text)))?;
    let gradients = series.gradients.as_ref().map(|g| {
        let n = g.volumes.len();
        let all = Array2::from_shape_fn((n, 4), |(v, k)| f64::from(g.volumes[v][k]));
        let all = PyArray2::from_owned_array(py, all);
        (all, g.assumed, g.isotropic, g.from_matrix)
    });
    out.set_item("gradients", gradients)?;
    let images = PyList::empty(py);
    for made in done.images {
        let image = made.image.map(|image| image_to_py(py, image)).transpose()?;
        let file = made.file.as_ref().map(|f| f.as_os_str());
        images.append((made.path.as_os_str(), file, image))?;
    }
    out.set_item("images", images)?;
    Ok(out)
}

/// Converts a folder (or one file's folder; `files`: these files) into images in `output`, or in memory:
/// a dict of the exit status, what the program prints (each part with whether it is an error's), the
/// files found, the series, the sidecars that belong to none, the notices.
#[pyfunction]
#[pyo3(signature = (dicom, files, output, given, n_threads = 1, upstream_defects = "fix"))]
fn dcm2niix_convert<'py>(
    py: Python<'py>,
    dicom: PathBuf,
    files: Option<Vec<PathBuf>>,
    output: Option<PathBuf>,
    given: &Bound<'py, PyDict>,
    n_threads: usize,
    upstream_defects: &str,
) -> PyResult<Bound<'py, PyDict>> {
    let mut options = options(given)?;
    options.n_threads = n_threads;
    options.prefs = Prefs {
        defects: mode_from_py(upstream_defects)?,
        ..options.prefs
    };
    let (done, mut made) = py.detach(|| {
        let mut made = Collect {
            folder: output.map(Folder::new),
            ..Collect::default()
        };
        let done = match &files {
            Some(files) => convert_files(files, OsStr::new("files"), &options, &mut made),
            None => convert(&dicom, &options, &mut made),
        };
        (done, made)
    });
    let out = PyDict::new(py);
    out.set_item("status", done.status)?;
    let messages: Vec<(bool, String)> = done
        .messages
        .iter()
        .map(|(stream, text)| {
            let text = String::from_utf8_lossy(text).into_owned();
            (stream == Stream::Err, text)
        })
        .collect();
    out.set_item("messages", messages)?;
    let all: Vec<&OsStr> = done.files.iter().map(|f| f.as_os_str()).collect();
    out.set_item("files", all)?;
    let series = PyList::empty(py);
    for one in std::mem::take(&mut made.done) {
        // (The last one of that name: an image that takes another's place takes its sidecar's too.)
        let at = made.sidecars.iter().rposition(|s| s.0 == one.series.path);
        let sidecar = at.map(|at| made.sidecars.remove(at).1);
        series.append(done_to_py(py, one, &done.files, sidecar)?)?;
    }
    out.set_item("series", series)?;
    let alone = made.sidecars.iter();
    let alone: Vec<_> = alone
        .map(|(path, text)| (path.as_os_str(), PyBytes::new(py, text)))
        .collect();
    out.set_item("sidecars", alone)?;
    out.set_item("notices", notices_to_py(done.notices))?;
    Ok(out)
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(dcm2niix_convert, m)?)?;
    Ok(())
}
