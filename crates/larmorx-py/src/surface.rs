// SPDX-License-Identifier: Apache-2.0
//! Bindings for `larmorx_surface_registration` (`lx.surface`).
//!
//! A surface crosses as its positions, a float64 `(vertices, 3)` array, and its triangles, an int64
//! `(triangles, 3)` array; a map as one float64 number a vertex. The GIL is released while the
//! registration runs and while files are read and written.

use std::path::PathBuf;

use larmorx_surface_registration::energy::Price;
use larmorx_surface_registration::lesion::{self, Mask};
use larmorx_surface_registration::register::{Input, Options, register as run};
use larmorx_surface_registration::standard::{self, Hemisphere};
use larmorx_surface_registration::surface::{self, Surface};
use larmorx_surface_registration::{Error, cli};
use numpy::ndarray::{Array1, Array2};
use numpy::{PyArray1, PyArray2, PyReadonlyArray1, PyReadonlyArray2};
use pyo3::exceptions::{PyOSError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::PyDict;

fn to_err(e: Error) -> PyErr {
    match e {
        Error::File(..) => PyOSError::new_err(e.to_string()),
        _ => PyValueError::new_err(e.to_string()),
    }
}

fn surface_from(
    points: &PyReadonlyArray2<'_, f64>,
    faces: &PyReadonlyArray2<'_, i64>,
    structure: &str,
    name: &str,
) -> PyResult<Surface> {
    let bad = |m: String| PyValueError::new_err(format!("{name}: {m}"));
    let (p, f) = (points.as_array(), faces.as_array());
    if p.ncols() != 3 || f.ncols() != 3 {
        return Err(bad("positions and triangles have three columns".to_owned()));
    }
    let faces = f
        .rows()
        .into_iter()
        .map(|r| {
            let one = |k: usize| {
                u32::try_from(r[k]).map_err(|_| bad(format!("a triangle names vertex {}", r[k])))
            };
            Ok([one(0)?, one(1)?, one(2)?])
        })
        .collect::<PyResult<Vec<_>>>()?;
    Ok(Surface {
        points: p.rows().into_iter().map(|r| [r[0], r[1], r[2]]).collect(),
        faces,
        structure: structure.to_owned(),
    })
}

type Arrays<'py> = (Bound<'py, PyArray2<f64>>, Bound<'py, PyArray2<i64>>);

fn surface_to<'py>(py: Python<'py>, s: &Surface) -> Arrays<'py> {
    let points = Array2::from_shape_fn((s.points.len(), 3), |(i, k)| s.points[i][k]);
    let faces = Array2::from_shape_fn((s.faces.len(), 3), |(i, k)| i64::from(s.faces[i][k]));
    (
        PyArray2::from_owned_array(py, points),
        PyArray2::from_owned_array(py, faces),
    )
}

/// The surface of a GIFTI file or of FreeSurfer's: positions, triangles, the part of the brain it says it is.
#[pyfunction]
fn surface_read(py: Python<'_>, path: PathBuf) -> PyResult<(Arrays<'_>, String)> {
    let s = py.detach(|| Surface::read(&path)).map_err(to_err)?;
    Ok((surface_to(py, &s), s.structure))
}

/// [`surface_read`] with FreeSurfer's own files in the scanner's coordinates.
#[pyfunction]
fn surface_read_anatomy(py: Python<'_>, path: PathBuf) -> PyResult<(Arrays<'_>, String)> {
    let s = py.detach(|| Surface::read_anatomy(&path)).map_err(to_err)?;
    Ok((surface_to(py, &s), s.structure))
}

/// Each vertex's weight beside a lesion (`larmorx_surface_registration::lesion::weight`): the mask's voxels
/// with the first index fastest, its shape and its affine; the white and the pial surface.
#[pyfunction]
#[allow(clippy::too_many_arguments)]
fn surface_lesion_weight<'py>(
    py: Python<'py>,
    lesion: PyReadonlyArray1<'py, bool>,
    shape: [usize; 3],
    affine: PyReadonlyArray2<'py, f64>,
    white: (PyReadonlyArray2<'py, f64>, PyReadonlyArray2<'py, i64>),
    pial: (PyReadonlyArray2<'py, f64>, PyReadonlyArray2<'py, i64>),
    margin: f64,
    n_threads: usize,
) -> PyResult<Bound<'py, PyArray1<f64>>> {
    let affine = crate::nifti::affine_from_py(&affine)?;
    let lesion = lesion.as_array().to_vec();
    let white = surface_from(&white.0, &white.1, "", "the white surface")?;
    let pial = surface_from(&pial.0, &pial.1, "", "the pial surface")?;
    let weight = py
        .detach(|| {
            white.check("the white surface")?;
            pial.check("the pial surface")?;
            lesion::weight(
                &Mask::new(shape, lesion, &affine)?,
                &white,
                &pial,
                margin,
                n_threads,
            )
        })
        .map_err(to_err)?;
    Ok(PyArray1::from_owned_array(py, Array1::from(weight)))
}

/// Whether a map's file is FreeSurfer's own (its sulcal depth has the other sign than fsLR's).
#[pyfunction]
fn surface_is_freesurfer_map(path: PathBuf) -> bool {
    surface::is_freesurfer_map(&path)
}

/// The values of a map: GIFTI (its first array) or FreeSurfer's own.
#[pyfunction]
fn surface_read_map(py: Python<'_>, path: PathBuf) -> PyResult<Bound<'_, PyArray1<f64>>> {
    let v = py.detach(|| surface::read_map(&path)).map_err(to_err)?;
    Ok(PyArray1::from_owned_array(py, Array1::from(v)))
}

/// Writes a sphere as a GIFTI file, in single precision.
#[pyfunction]
fn surface_write_sphere(
    py: Python<'_>,
    path: PathBuf,
    points: PyReadonlyArray2<'_, f64>,
    faces: PyReadonlyArray2<'_, i64>,
    structure: &str,
) -> PyResult<()> {
    let s = surface_from(&points, &faces, structure, "the surface")?;
    py.detach(|| s.check("the surface").and_then(|()| s.write_sphere(&path)))
        .map_err(to_err)
}

/// A folder and the files to fetch into it: each one's name, URL, size and SHA-256.
type Missing = (PathBuf, Vec<(String, String, u64, &'static str)>);

/// What a named standard's files need: `(folder, [(name, url, bytes, sha256), ...] still missing)`.
#[pyfunction]
fn surface_standard_files(name: &str) -> PyResult<Missing> {
    if !standard::NAMES.contains(&name) {
        return Err(PyValueError::new_err(format!(
            "no standard is named {name:?}: {}",
            standard::NAMES.join(", ")
        )));
    }
    let folder = standard::folder(&|n| std::env::var_os(n)).ok_or_else(|| {
        PyOSError::new_err(format!(
            "no folder for larmorx's data cache: set {}",
            standard::CACHE_ENV
        ))
    })?;
    let files = standard::missing(&folder).into_iter();
    let files = files.map(|f| (f.name, f.url, f.bytes, f.sha256)).collect();
    Ok((folder, files))
}

/// A named standard's sphere and its map for a half of the brain: `hemisphere` as the user gives it
/// (or none), `structure` as the person's sphere says it.
#[pyfunction]
fn surface_standard<'py>(
    py: Python<'py>,
    name: &str,
    hemisphere: Option<&str>,
    structure: &str,
) -> PyResult<(Arrays<'py>, String, Bound<'py, PyArray1<f64>>)> {
    let given = hemisphere
        .map(|h| {
            Hemisphere::from_word(h).ok_or_else(|| {
                PyValueError::new_err(format!("hemisphere is \"L\" or \"R\", not {h:?}"))
            })
        })
        .transpose()?;
    let person = Surface {
        structure: structure.to_owned(),
        ..Surface::default()
    };
    let said = Hemisphere::of(&person);
    let (sphere, map) = py
        .detach(|| {
            let half = cli::half(given, said)?;
            let folder = standard::folder(&|n| std::env::var_os(n));
            standard::read(name, half, folder.as_deref())
        })
        .map_err(to_err)?;
    let map = PyArray1::from_owned_array(py, Array1::from(map));
    Ok((surface_to(py, &sphere), sphere.structure, map))
}

/// The registration (`larmorx_surface_registration::register`): a dict of its results.
#[pyfunction]
#[pyo3(signature = (person, maps, reference, reference_maps, weight, importance, distortion, prices, finest, rotation, n_threads))]
#[allow(clippy::too_many_arguments)]
fn surface_register<'py>(
    py: Python<'py>,
    person: (PyReadonlyArray2<'py, f64>, PyReadonlyArray2<'py, i64>),
    maps: Vec<PyReadonlyArray1<'py, f64>>,
    reference: (PyReadonlyArray2<'py, f64>, PyReadonlyArray2<'py, i64>),
    reference_maps: Vec<PyReadonlyArray1<'py, f64>>,
    weight: Option<PyReadonlyArray1<'py, f64>>,
    importance: Vec<f64>,
    distortion: &str,
    prices: Option<(f64, f64, f64)>,
    finest: usize,
    rotation: bool,
    n_threads: usize,
) -> PyResult<Bound<'py, PyDict>> {
    let sphere = surface_from(&person.0, &person.1, "", "the person's sphere")?;
    let target = surface_from(&reference.0, &reference.1, "", "the reference's sphere")?;
    let copy = |v: &PyReadonlyArray1<'py, f64>| v.as_array().to_vec();
    let own: Vec<Vec<f64>> = maps.iter().map(copy).collect();
    let theirs: Vec<Vec<f64>> = reference_maps.iter().map(copy).collect();
    let weight = weight.as_ref().map(copy);
    let mut options = match prices {
        Some((shape, area, steep)) => Options::with_price(Price { shape, area, steep }),
        None => cli::distortion(distortion)
            .ok_or_else(|| PyValueError::new_err(format!("no distortion named {distortion:?}")))?,
    };
    if !cli::FINEST.contains(&finest) {
        return Err(PyValueError::new_err(format!(
            "finest is a whole number from 3 to 7, not {finest}"
        )));
    }
    options.finest(finest);
    options.importance = importance;
    options.n_threads = n_threads;
    if !rotation {
        options.rotation = None;
    }
    let done = py
        .detach(|| {
            let done = run(
                &Input {
                    sphere: &sphere,
                    maps: own.iter().map(|m| &m[..]).collect(),
                    weight: weight.as_deref(),
                    measure: None,
                },
                &Input {
                    sphere: &target,
                    maps: theirs.iter().map(|m| &m[..]).collect(),
                    weight: None,
                    measure: None,
                },
                &options,
            )?;
            Ok(done)
        })
        .map_err(to_err)?;
    let d = PyDict::new(py);
    d.set_item("points", surface_to(py, &done.sphere).0)?;
    let turn = Array2::from_shape_fn((3, 3), |(i, j)| done.rotation[i][j]);
    d.set_item("rotation", PyArray2::from_owned_array(py, turn))?;
    d.set_item("rotated", done.rotated)?;
    d.set_item("ambiguity", done.ambiguity.unwrap_or(f64::NAN))?;
    let last = done.reports.last();
    d.set_item(
        "agreement",
        last.map_or_else(Vec::new, |r| r.after.correlations.clone()),
    )?;
    let change = done.change;
    for (name, value) in [
        ("area_mean", change.area_mean),
        ("area_95", change.area_95),
        ("shape_mean", change.shape_mean),
        ("shape_95", change.shape_95),
    ] {
        d.set_item(name, value)?;
    }
    for (name, value) in [
        ("turned_over_found", done.untangled.found),
        ("turned_over_left", done.untangled.left),
        ("laid_out_anew", done.untangled.moved),
    ] {
        d.set_item(name, value)?;
    }
    d.set_item("warnings", cli::warnings(&done))?;
    Ok(d)
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(surface_read, m)?)?;
    m.add_function(wrap_pyfunction!(surface_read_map, m)?)?;
    m.add_function(wrap_pyfunction!(surface_read_anatomy, m)?)?;
    m.add_function(wrap_pyfunction!(surface_lesion_weight, m)?)?;
    m.add_function(wrap_pyfunction!(surface_is_freesurfer_map, m)?)?;
    m.add_function(wrap_pyfunction!(surface_write_sphere, m)?)?;
    m.add_function(wrap_pyfunction!(surface_standard_files, m)?)?;
    m.add_function(wrap_pyfunction!(surface_standard, m)?)?;
    m.add_function(wrap_pyfunction!(surface_register, m)?)?;
    Ok(())
}
