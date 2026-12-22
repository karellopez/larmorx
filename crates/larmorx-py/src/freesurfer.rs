// SPDX-License-Identifier: Apache-2.0
//! The `freesurfer` family's clean rooms (`larmorx_cli::freesurfer`), for `larmorx/freesurfer/`: a
//! run in this process, and the data a run needs, which Python fetches.

use std::path::PathBuf;

use larmorx_cli::freesurfer::{self, Data, Run};
use pyo3::exceptions::PyKeyError;
use pyo3::prelude::*;
use pyo3::types::PyDict;

/// What a run lacks, as Python gets it: what it is, the folder, and each file's name, URL, size
/// and SHA-256.
type Needed = (
    &'static str,
    PathBuf,
    Vec<(String, String, u64, &'static str)>,
);

fn needed(d: Data) -> Needed {
    let files = d.files.into_iter();
    (
        d.what,
        d.folder,
        files.map(|f| (f.name, f.url, f.bytes, f.sha256)).collect(),
    )
}

fn environment(pairs: &[(String, String)]) -> larmorx_fs_core::Environment {
    larmorx_fs_core::Environment::from_pairs(pairs.iter().map(|(k, v)| (k, v)))
}

/// Runs the clean room of FreeSurfer's `tool` with FreeSurfer's arguments in this process, without
/// the GIL: `(exit code, standard output, standard error)`. `env` stands for the process
/// environment (never read or changed); relative names start in `cwd`;
/// `atlas_dir` is the folder of the tool's atlases. `KeyError` for another tool.
#[pyfunction]
#[pyo3(signature = (tool, args, env, cwd = None, atlas_dir = None))]
fn freesurfer_run(
    py: Python<'_>,
    tool: &str,
    args: Vec<String>,
    env: Vec<(String, String)>,
    cwd: Option<PathBuf>,
    atlas_dir: Option<PathBuf>,
) -> PyResult<(u8, String, String)> {
    let run = Run {
        args: &args,
        env: environment(&env),
        dir: cwd,
        atlases: atlas_dir,
    };
    let (code, out, err) = py.detach(|| {
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let code = freesurfer::run(tool, &run, &mut out, &mut err);
        (code, out, err)
    });
    let code = code.ok_or_else(|| PyKeyError::new_err(format!("no freesurfer tool {tool}")))?;
    Ok((
        code,
        String::from_utf8_lossy(&out).into_owned(),
        String::from_utf8_lossy(&err).into_owned(),
    ))
}

/// FreeSurfer's `mri_info` of a volume as numbers: `(header, exit status, standard output, standard
/// error)`, the header's facts by name (none for a volume that cannot be read), the output its
/// report.
#[pyfunction]
fn freesurfer_header(
    py: Python<'_>,
    name: &str,
    env: Vec<(String, String)>,
) -> PyResult<(Option<Py<PyDict>>, u8, String, String)> {
    let (h, code, out, err) = py.detach(|| {
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let (h, code) = freesurfer::header(name, &environment(&env), &mut out, &mut err);
        (h, code, out, err)
    });
    let text = |b: &[u8]| String::from_utf8_lossy(b).into_owned();
    let facts = h.map(|h| -> PyResult<Py<PyDict>> {
        let d = PyDict::new(py);
        d.set_item("shape", h.shape)?;
        d.set_item("data_type", h.data_type)?;
        d.set_item("voxel_size", h.voxel_size)?;
        d.set_item("tr", h.tr)?;
        d.set_item("te", h.te)?;
        d.set_item("ti", h.ti)?;
        d.set_item("flip_angle", h.flip_angle)?;
        d.set_item("fov", h.fov)?;
        d.set_item("dof", h.dof)?;
        d.set_item("field_strength", h.field_strength)?;
        d.set_item("phase_encoding", h.phase_encoding.as_deref().map(text))?;
        d.set_item("intent", h.intent)?;
        d.set_item("ras_good", h.ras_good)?;
        d.set_item("vox2ras", h.vox2ras)?;
        d.set_item("vox2ras_tkr", h.vox2ras_tkr)?;
        d.set_item("orientation", text(&h.orientation))?;
        d.set_item("slice_direction", h.slice_direction)?;
        d.set_item("conformed", h.conformed)?;
        d.set_item("talairach_xfm", text(&h.talairach))?;
        let lines: Vec<String> = h.command_lines.iter().map(|b| text(b)).collect();
        d.set_item("command_lines", lines)?;
        Ok(d.unbind())
    });
    Ok((facts.transpose()?, code, text(&out), text(&err)))
}

/// The data that the same run needs and does not find: `(what, folder, [(name, url, bytes,
/// sha256), ...])`, or `None`.
#[pyfunction]
#[pyo3(signature = (tool, args, env, cwd = None, atlas_dir = None))]
fn freesurfer_data(
    tool: &str,
    args: Vec<String>,
    env: Vec<(String, String)>,
    cwd: Option<PathBuf>,
    atlas_dir: Option<PathBuf>,
) -> Option<Needed> {
    let run = Run {
        args: &args,
        env: environment(&env),
        dir: cwd,
        atlases: atlas_dir,
    };
    freesurfer::data(tool, &run).map(needed)
}

/// [`freesurfer_data`] for a whole command line (program name first) in this process's environment.
#[pyfunction]
fn cli_data_needed(argv: Vec<String>) -> Option<Needed> {
    larmorx_cli::data_needed(&argv).map(needed)
}

/// Why FreeSurfer's `tool` has no replica to run; `None` when it has one.
#[pyfunction]
fn freesurfer_no_replica(tool: &str) -> Option<&'static str> {
    freesurfer::no_replica(tool)
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(freesurfer_run, m)?)?;
    m.add_function(wrap_pyfunction!(freesurfer_header, m)?)?;
    m.add_function(wrap_pyfunction!(freesurfer_data, m)?)?;
    m.add_function(wrap_pyfunction!(freesurfer_no_replica, m)?)?;
    m.add_function(wrap_pyfunction!(cli_data_needed, m)?)?;
    Ok(())
}
