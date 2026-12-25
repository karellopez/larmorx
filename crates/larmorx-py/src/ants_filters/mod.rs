// SPDX-License-Identifier: Apache-2.0
//! Bindings of the ANTs image programs (`larmorx_ants`: ImageMath, ThresholdImage,
//! MultiplyImages, ...), one module per filter group.
//!
//! Two kinds of entry points:
//! - typed functions per filter (`ants_threshold_image`, ...): numpy arrays in and out, the
//!   voxels in any shape (Fortran order is used without copying);
//! - [`ants_program`]: runs an ANTs program's command line on in-memory images. Inputs are
//!   registered under placeholder names, outputs written to placeholder names are returned
//!   instead of written. It runs exactly the command-line code, so the Python generic
//!   `lx.ants.image_math` behaves as `larmorx ants ImageMath`.
//!
//! **Adding a filter group:** write `ants_filters/<group>.rs` with `#[pyfunction]`s that call
//! the group's Rust API through [`slice_f32`] and [`array_like`] (GIL released with
//! `py.detach`, explicit `n_threads`), give it a `register(m)` function, and call it from
//! [`register`] below. Then add the stubs to `python/larmorx/_core.pyi` and the wrapper to
//! `python/larmorx/ants/`.

mod blobs;
mod components;
mod denoise;
mod gaussian;
mod image_math;
mod morphology;
mod n4;
mod resample;
mod threshold;

use std::collections::HashMap;
use std::path::PathBuf;

use larmorx_ants::image::{FileStore, ImageStore, OutputImage, ReadError, Writing};
use larmorx_core::Grid3;
use larmorx_core::defects::Notices;
use larmorx_io::itk_transform::ItkTransformParts;
use larmorx_io::nifti::itk::{
    GeometrySource, ItkComponents, ItkGeometry, ItkImage, ItkMeta, ItkVoxels, upper_to_lower_order,
};
use numpy::ndarray::{ArrayD, IxDyn, ShapeBuilder};
use numpy::{PyArray, PyArrayDyn, PyReadonlyArray2, PyReadonlyArrayDyn, PyUntypedArrayMethods};
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList, PyTuple};

use crate::nifti::{affine_from_py, affine_to_py};

pub(crate) fn value_err(e: impl std::fmt::Display) -> PyErr {
    PyValueError::new_err(e.to_string())
}

/// The voxels of a float32 array in Fortran order: borrowed when the array is
/// Fortran-contiguous (as arrays read from files are), else copied.
pub(crate) fn slice_f32<'a>(a: &'a PyReadonlyArrayDyn<'_, f32>) -> std::borrow::Cow<'a, [f32]> {
    let view = a.as_array();
    if view.t().is_standard_layout()
        && let Some(s) = view.to_slice_memory_order()
    {
        return std::borrow::Cow::Borrowed(s);
    }
    std::borrow::Cow::Owned(view.t().iter().copied().collect())
}

/// `values` as a Fortran-ordered array shaped like `like`.
pub(crate) fn array_like<'py, T: numpy::Element>(
    py: Python<'py>,
    values: Vec<T>,
    shape: &[usize],
) -> PyResult<Bound<'py, PyArrayDyn<T>>> {
    Ok(PyArray::from_owned_array(
        py,
        ArrayD::from_shape_vec(IxDyn(shape).f(), values).map_err(value_err)?,
    ))
}

// ------------------------------------------------------------------------------------------------
// In-memory images for the command-line code

/// Images held in memory under placeholder names, and placeholder names standing for files
/// (`aliases`, for programs that read numbered series such as Atropos' priors); other names
/// are files.
#[derive(Default)]
pub(crate) struct MemoryStore {
    inputs: HashMap<String, ItkImage>,
    aliases: HashMap<String, String>,
    outputs: HashMap<String, OutputImage>,
    /// For the outputs of several components per voxel: how many, and of what.
    components: HashMap<String, (usize, ItkComponents)>,
    texts: HashMap<String, String>,
    /// The names kept in memory; one that ends in `*` stands for every name it begins.
    capture: Vec<String>,
}

impl MemoryStore {
    fn captures(&self, name: &str) -> bool {
        self.capture.iter().any(|c| match c.strip_suffix('*') {
            Some(prefix) => name.starts_with(prefix),
            None => c == name,
        })
    }
}

impl ImageStore for MemoryStore {
    fn load(
        &mut self,
        name: &str,
        n_threads: usize,
        notices: &mut Notices,
    ) -> Result<ItkImage, ReadError> {
        match (self.inputs.get(name), self.aliases.get(name)) {
            (Some(image), _) => Ok(image.clone()),
            (None, Some(path)) => FileStore::default().load(path, n_threads, notices),
            (None, None) => FileStore::default().load(name, n_threads, notices),
        }
    }

    fn save(
        &mut self,
        name: &str,
        image: &OutputImage,
        how: Writing,
        notices: &mut Notices,
    ) -> Result<(), String> {
        if self.captures(name) {
            self.outputs.insert(name.to_owned(), image.clone());
            Ok(())
        } else {
            FileStore::default().save(name, image, how, notices)
        }
    }

    fn save_components(
        &mut self,
        name: &str,
        image: &OutputImage,
        components: usize,
        kind: ItkComponents,
        how: Writing,
        notices: &mut Notices,
    ) -> Result<(), String> {
        if self.captures(name) {
            self.outputs.insert(name.to_owned(), image.clone());
            if components > 1 {
                self.components.insert(name.to_owned(), (components, kind));
            }
            Ok(())
        } else {
            FileStore::default().save_components(name, image, components, kind, how, notices)
        }
    }

    /// A captured transform is kept as ITK's text file of it.
    fn save_transform(
        &mut self,
        name: &str,
        parts: &[ItkTransformParts],
        notices: &mut Notices,
    ) -> Result<(), String> {
        if self.captures(name) {
            let text = larmorx_io::itk_transform::write_itk_text_parts(parts)?;
            self.texts.insert(name.to_owned(), text);
            Ok(())
        } else {
            FileStore::default().save_transform(name, parts, notices)
        }
    }

    fn load_text(&mut self, name: &str) -> Result<String, String> {
        let file = self.aliases.get(name).map_or(name, String::as_str);
        FileStore::default().load_text(file)
    }

    fn save_text(&mut self, name: &str, text: &str) -> Result<(), String> {
        if self.captures(name) {
            self.texts.insert(name.to_owned(), text.to_owned());
            Ok(())
        } else {
            FileStore::default().save_text(name, text)
        }
    }
}

const INTENT_DISPVECT: i32 = 1006;

/// The vectors of a displacement field between RAS+ (a file's) and LPS+ (ITK's): x and y with the other sign. (What ITK
/// makes of a file of two or four dimensions, ITK-168, concerns files only.)
fn turned_vectors(voxels: ItkVoxels, components: usize) -> ItkVoxels {
    fn turn<T: Copy + std::ops::Neg<Output = T>>(mut v: Vec<T>, components: usize) -> Vec<T> {
        let n = v.len() / components.max(2) * 2;
        for x in &mut v[..n] {
            *x = -*x;
        }
        v
    }
    match voxels {
        ItkVoxels::F32(v) => ItkVoxels::F32(turn(v, components)),
        ItkVoxels::F64(v) => ItkVoxels::F64(turn(v, components)),
    }
}

/// The NIfTI intent of an output of several components per voxel.
fn intent_of(kind: ItkComponents) -> i32 {
    match kind {
        ItkComponents::Vector | ItkComponents::Channels => 1007,
        ItkComponents::SymmetricMatrix | ItkComponents::SecondRankTensor => 1005,
        ItkComponents::Displacement { .. } => INTENT_DISPVECT,
        // `NIFTI_INTENT_RGB_VECTOR`: a NIfTI file of RGB24 has no components.
        ItkComponents::Rgb => 2003,
    }
}

/// An in-memory image (`data`, RAS+ `affine`, `descrip`) as ITK's reader would give it: the
/// spatial geometry from the affine (LPS); further axes with the spacings in `extra` (default
/// 1, as for a time axis without a header) and origin 0. With an `intent` of vectors or symmetric
/// matrices the last axis of `data` holds the components, as in a NIfTI file (whose five
/// dimensions, `x, y, z, 1, components`, are taken too).
fn itk_image_from_py(
    data: &Bound<'_, PyAny>,
    affine: PyReadonlyArray2<'_, f64>,
    descrip: Option<Vec<u8>>,
    extra: Option<Vec<f64>>,
    intent: i32,
) -> PyResult<ItkImage> {
    let (mut shape, voxels) = if let Ok(a) = data.extract::<PyReadonlyArrayDyn<'_, f32>>() {
        (
            a.shape().to_vec(),
            ItkVoxels::F32(slice_f32(&a).into_owned()),
        )
    } else {
        let a: PyReadonlyArrayDyn<'_, f64> = data.extract()?;
        let view = a.as_array();
        (
            a.shape().to_vec(),
            ItkVoxels::F64(view.t().iter().copied().collect()),
        )
    };
    let voxels = if intent == INTENT_DISPVECT {
        turned_vectors(voxels, shape.last().copied().unwrap_or(1))
    } else {
        voxels
    };
    if intent != 0 {
        if shape.len() < 3 {
            return Err(PyValueError::new_err(
                "an image of vectors or tensors has its components along its last axis",
            ));
        }
        let in_file_form = shape.len() == 5;
        shape.pop();
        while in_file_form && shape.len() > 2 && shape.last() == Some(&1) {
            shape.pop();
        }
    }
    if !(2..=5).contains(&shape.len()) {
        return Err(PyValueError::new_err(format!(
            "in-memory images have 2 to 5 dimensions, not {}",
            shape.len()
        )));
    }
    let mut shape3 = [1usize; 3];
    for (i, s) in shape.iter().take(3).enumerate() {
        shape3[i] = *s;
    }
    let grid = Grid3::from_ras_affine(shape3, &affine_from_py(&affine)?)
        .ok_or_else(|| PyValueError::new_err("the affine is singular"))?;
    let mut geometry = ItkGeometry::from_grid3(&grid);
    if shape.len() == 2 {
        geometry = ItkGeometry {
            ndim: 2,
            size: shape.clone(),
            spacing: geometry.spacing[..2].to_vec(),
            origin: geometry.origin[..2].to_vec(),
            direction: geometry.direction[..2]
                .iter()
                .map(|r| r[..2].to_vec())
                .collect(),
            source: GeometrySource::Default,
            flipped: vec![false; 2],
        };
    }
    for (k, &n) in shape.iter().enumerate().skip(3) {
        let t = extra
            .as_ref()
            .and_then(|e| e.get(k - 3).copied())
            .unwrap_or(1.0);
        if !(t.is_finite() && t > 0.0) {
            return Err(PyValueError::new_err(format!(
                "the spacing of axis {} must be positive, not {t}",
                k + 1
            )));
        }
        geometry = geometry.with_axis(n, t, 0.0);
    }
    Ok(ItkImage {
        geometry: geometry.stored_in_new_image(),
        voxels,
        intent_code: intent,
        series: None,
        meta: ItkMeta {
            descrip: descrip.unwrap_or_default(),
            ..Default::default()
        },
    })
}

/// [`itk_image_from_py`] from a `(data, ras_affine, descrip)` or
/// `(data, ras_affine, descrip, extra_spacing[, intent_code])` tuple.
pub(crate) fn itk_image_from_tuple(value: &Bound<'_, PyAny>) -> PyResult<ItkImage> {
    let message = "an in-memory image is a (data, affine, descrip[, spacing[, intent]]) tuple";
    let tuple = value
        .cast::<PyTuple>()
        .map_err(|_| PyValueError::new_err(message))?;
    if !(3..=5).contains(&tuple.len()) {
        return Err(PyValueError::new_err(message));
    }
    let data = tuple.get_item(0)?;
    let affine: PyReadonlyArray2<'_, f64> = tuple.get_item(1)?.extract()?;
    let descrip: Option<Vec<u8>> = tuple.get_item(2)?.extract()?;
    let extra: Option<Vec<f64>> = if tuple.len() >= 4 {
        tuple.get_item(3)?.extract()?
    } else {
        None
    };
    let intent = if tuple.len() == 5 {
        tuple.get_item(4)?.extract()?
    } else {
        0
    };
    itk_image_from_py(&data, affine, descrip, extra, intent)
}

/// An output image as `(data, ras_affine, descrip)`.
pub(crate) fn output_to_py<'py>(
    py: Python<'py>,
    image: OutputImage,
) -> PyResult<Bound<'py, PyTuple>> {
    let g = image.geometry().clone();
    let affine = affine_to_py(py, &g.ras_affine());
    let shape = g.size.clone();
    let (data, descrip) = match image {
        OutputImage::F32(i) => (array_like(py, i.data, &shape)?.into_any(), i.meta.descrip),
        OutputImage::F64(i) => (array_like(py, i.data, &shape)?.into_any(), i.meta.descrip),
        OutputImage::I32(i) => (array_like(py, i.data, &shape)?.into_any(), i.meta.descrip),
        OutputImage::U8(i) => (array_like(py, i.data, &shape)?.into_any(), i.meta.descrip),
        OutputImage::I8(i) => (array_like(py, i.data, &shape)?.into_any(), i.meta.descrip),
        OutputImage::I16(i) => (array_like(py, i.data, &shape)?.into_any(), i.meta.descrip),
        OutputImage::U16(i) => (array_like(py, i.data, &shape)?.into_any(), i.meta.descrip),
        OutputImage::U32(i) => (array_like(py, i.data, &shape)?.into_any(), i.meta.descrip),
    };
    PyTuple::new(
        py,
        [
            data,
            affine.into_any(),
            pyo3::types::PyBytes::new(py, &descrip).into_any(),
        ],
    )
}

/// An output of several components per voxel as [`output_to_py`] gives a scalar one, its array as
/// a NIfTI file holds it: `x, y, z, t` (missing axes 1), then the components (a symmetric matrix's
/// as its lower triangle row by row).
fn components_to_py<'py>(
    py: Python<'py>,
    image: OutputImage,
    components: usize,
    kind: ItkComponents,
) -> PyResult<Bound<'py, PyTuple>> {
    let order: Vec<usize> = if kind.is_symmetric() {
        upper_to_lower_order(components)
            .ok_or_else(|| PyValueError::new_err("not a symmetric matrix"))?
    } else {
        (0..components).collect()
    };
    let image = match (image, kind) {
        (OutputImage::F32(mut i), ItkComponents::Displacement { .. }) => {
            let n = i.data.len() / components * 2;
            i.data[..n].iter_mut().for_each(|v| *v = -*v);
            OutputImage::F32(i)
        }
        (image, _) => image,
    };
    macro_rules! stored {
        ($i:expr) => {{
            let mut i = $i;
            let n = i.data.len() / components;
            i.data = order
                .iter()
                .flat_map(|&c| i.data[c * n..(c + 1) * n].iter().copied())
                .collect();
            while i.geometry.ndim < 4 {
                i.geometry = i.geometry.with_axis(1, 1.0, 0.0);
            }
            i.geometry = i.geometry.with_axis(components, 1.0, 0.0);
            i.into()
        }};
    }
    output_to_py(
        py,
        match image {
            OutputImage::F32(i) => stored!(i),
            OutputImage::F64(i) => stored!(i),
            OutputImage::I32(i) => stored!(i),
            OutputImage::U8(i) => stored!(i),
            OutputImage::I8(i) => stored!(i),
            OutputImage::I16(i) => stored!(i),
            OutputImage::U16(i) => stored!(i),
            OutputImage::U32(i) => stored!(i),
        },
    )
}

/// Runs ANTs program `program` (`ImageMath`, `ThresholdImage`, `MultiplyImages`,
/// `SmoothImage`, `ResampleImageBySpacing`, `ResampleImage`, `N4BiasFieldCorrection`,
/// `DenoiseImage`, `antsRegistration`) with `args` (after the program name). `inputs`
/// maps placeholder names to `(data, ras_affine, descrip)` or
/// `(data, ras_affine, descrip, extra_spacing)` (the spacing of the axes after the third,
/// such as the repetition time), or to a file path the name stands for; writes to the names in
/// `outputs` (one ending in `*` is every name it begins) are returned instead of written
/// (`antsApplyTransforms`', and any of several components per voxel, as
/// `(data, ras_affine, descrip, intent_code, spacing, origin)`, the spacing and the origin of every axis of its grid, LPS).
/// Returns `(exit_code, stdout, stderr, {name: (data, ras_affine, descrip)})`, the value of a
/// text file its text. The
/// program runs in the D13 mode `upstream_defects` (`"fix"` or `"reproduce"`); its notices
/// are lines of `stderr` (`larmorx._defects.parse_line`).
#[pyfunction]
#[pyo3(signature = (program, args, inputs, outputs, n_threads = 1, upstream_defects = "fix"))]
fn ants_program<'py>(
    py: Python<'py>,
    program: &str,
    args: Vec<String>,
    inputs: &Bound<'py, PyDict>,
    outputs: Vec<String>,
    n_threads: usize,
    upstream_defects: &str,
) -> PyResult<Bound<'py, PyTuple>> {
    let mode = crate::defects::mode_from_py(upstream_defects)?;
    let mut store = MemoryStore {
        capture: outputs,
        ..MemoryStore::default()
    };
    for (name, value) in inputs.iter() {
        let name: String = name.extract()?;
        if let Ok(path) = value.extract::<String>() {
            store.aliases.insert(name, path);
        } else {
            store.inputs.insert(name, itk_image_from_tuple(&value)?);
        }
    }
    type Run = fn(
        &[String],
        &mut dyn ImageStore,
        usize,
        larmorx_core::UpstreamDefects,
        &mut dyn std::io::Write,
        &mut dyn std::io::Write,
    ) -> u8;
    let run: Run = match program {
        "ImageMath" => larmorx_ants::cli::image_math::run,
        "ThresholdImage" => larmorx_ants::cli::threshold_image::run,
        "MultiplyImages" => larmorx_ants::cli::multiply_images::run,
        "SmoothImage" => larmorx_ants::cli::smooth_image::run,
        "N4BiasFieldCorrection" => larmorx_ants::cli::n4_bias_field_correction::run,
        "DenoiseImage" => larmorx_ants::cli::denoise_image::run,
        "ResampleImage" => larmorx_ants::cli::resample_image::run,
        "ResampleImageBySpacing" => larmorx_ants::cli::resample_image_by_spacing::run,
        "antsApplyTransforms" => larmorx_ants::cli::apply_transforms::run_store,
        "antsRegistration" => larmorx_ants::cli::registration::run_store,
        "antsAI" => larmorx_ants::cli::ai::run_store,
        "antsAffineInitializer" => larmorx_ants::cli::affine_initializer::run,
        "Atropos" => larmorx_ants::cli::atropos::run,
        other => {
            return Err(PyValueError::new_err(format!(
                "unknown ANTs image program {other:?}"
            )));
        }
    };
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = py.detach(|| run(&args, &mut store, n_threads, mode, &mut out, &mut err));
    let produced = PyDict::new(py);
    for (name, image) in store.outputs {
        // antsApplyTransforms' outputs, and those of several components per voxel, with what their
        // arrays do not say.
        let described = program == "antsApplyTransforms" || store.components.contains_key(&name);
        let extra = described.then(|| {
            let g = image.geometry();
            (g.spacing.clone(), g.origin.clone())
        });
        let value = match store.components.get(&name) {
            Some(&(n, kind)) => components_to_py(py, image, n, kind)?,
            None => output_to_py(py, image)?,
        };
        let Some((spacing, origin)) = extra else {
            produced.set_item(name, value)?;
            continue;
        };
        let intent = store
            .components
            .get(&name)
            .map_or(0, |(_, kind)| intent_of(*kind));
        let mut items: Vec<Bound<'py, PyAny>> = value.iter().collect();
        items.push(pyo3::types::PyInt::new(py, intent).into_any());
        items.push(PyList::new(py, spacing)?.into_any());
        items.push(PyList::new(py, origin)?.into_any());
        produced.set_item(name, PyTuple::new(py, items)?)?;
    }
    for (name, text) in store.texts {
        produced.set_item(name, text)?;
    }
    PyTuple::new(
        py,
        [
            code.into_pyobject(py)?.into_any(),
            String::from_utf8_lossy(&out).into_pyobject(py)?.into_any(),
            String::from_utf8_lossy(&err).into_pyobject(py)?.into_any(),
            produced.into_any(),
        ],
    )
}

/// Runs an ANTs program's command line on files, as the program runs it (`antsApplyTransforms`:
/// transform files read by the command line's loader), on `n_threads` threads, in the D13 mode
/// `upstream_defects`: `(exit code, stdout, stderr)`. nipype's ``ApplyTransforms`` runs through
/// it (`larmorx._nipype.run`).
#[pyfunction]
fn ants_file_program(
    py: Python<'_>,
    program: &str,
    args: Vec<String>,
    n_threads: usize,
    upstream_defects: &str,
) -> PyResult<(u8, String, String)> {
    let mode = crate::defects::mode_from_py(upstream_defects)?;
    if program != "antsApplyTransforms" {
        return Err(PyValueError::new_err(format!(
            "unknown ANTs file program {program:?} (antsApplyTransforms)"
        )));
    }
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = py.detach(|| {
        let code = larmorx_ants::cli::apply_transforms::main_with_threads(
            &args,
            &larmorx_ants::cli::FileLoader,
            mode,
            Some(n_threads.max(1)),
            &mut out,
            &mut err,
        );
        for w in larmorx_io::itk_output::take() {
            err.extend_from_slice(w.as_bytes());
        }
        code
    });
    Ok((
        code,
        String::from_utf8_lossy(&out).into_owned(),
        String::from_utf8_lossy(&err).into_owned(),
    ))
}

/// The ImageMath operations larmorx implements and their usage lines.
#[pyfunction]
fn ants_image_math_operations<'py>(py: Python<'py>) -> PyResult<Bound<'py, PyList>> {
    let items = larmorx_ants::cli::image_math::GROUPS
        .iter()
        .flat_map(|g| g.iter())
        .map(|o| PyTuple::new(py, [o.name, o.usage]))
        .collect::<PyResult<Vec<_>>>()?;
    PyList::new(py, items)
}

/// Reads a NIfTI image as an ANTs program reads it into `itk::Image<float, dim>`:
/// `(data float32, ras_affine, descrip)`.
#[pyfunction]
#[pyo3(signature = (path, dim = 3, n_threads = 1))]
fn ants_read_float<'py>(
    py: Python<'py>,
    path: PathBuf,
    dim: usize,
    n_threads: usize,
) -> PyResult<Bound<'py, PyTuple>> {
    let name = path.to_string_lossy().into_owned();
    let image = py
        .detach(|| {
            larmorx_ants::image::read_with::<f32, _>(
                &mut FileStore::default(),
                &name,
                dim,
                n_threads,
                &mut Notices::default(),
            )
        })
        .map_err(|e| match e {
            ReadError::Missing(n) => {
                pyo3::exceptions::PyFileNotFoundError::new_err(format!("{n}: no such file"))
            }
            other => value_err(other),
        })?;
    output_to_py(py, OutputImage::F32(image))
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(ants_program, m)?)?;
    m.add_function(wrap_pyfunction!(ants_file_program, m)?)?;
    m.add_function(wrap_pyfunction!(ants_image_math_operations, m)?)?;
    m.add_function(wrap_pyfunction!(ants_read_float, m)?)?;
    image_math::register(m)?;
    blobs::register(m)?;
    threshold::register(m)?;
    gaussian::register(m)?;
    resample::register(m)?;
    morphology::register(m)?;
    components::register(m)?;
    n4::register(m)?;
    denoise::register(m)?;
    Ok(())
}
