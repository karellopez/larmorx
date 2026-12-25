// SPDX-License-Identifier: Apache-2.0
//! Workbench's clean room (`larmorx_workbench`): `lx.workbench`'s functions run `wb_command`'s commands
//! through this binding with `implementation="clean-room"`, and without `larmorx-gpl`.

use std::path::PathBuf;

use larmorx_core::defects::UpstreamDefects;
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;

/// The commands of `wb_command` that the clean room has (`-metric-mask`, ...).
#[pyfunction]
fn workbench_commands() -> Vec<&'static str> {
    larmorx_workbench::cli::commands::COMMANDS
        .iter()
        .map(|(c, _)| c.switch)
        .collect()
}

/// Runs the clean room's `wb_command` with these arguments in this process, without the GIL: `(exit
/// status, standard output, standard error)`. Relative names start in `cwd`; `n_threads` 0: every logical
/// CPU; `upstream_defects`: `fix` or `reproduce`.
#[pyfunction]
#[pyo3(signature = (args, cwd = None, n_threads = 0, upstream_defects = "fix"))]
fn workbench_run(
    py: Python<'_>,
    args: Vec<String>,
    cwd: Option<PathBuf>,
    n_threads: usize,
    upstream_defects: &str,
) -> PyResult<(u8, String, String)> {
    let settings = larmorx_workbench::cli::Settings {
        dir: cwd,
        n_threads,
        upstream_defects: UpstreamDefects::parse(upstream_defects).ok_or_else(|| {
            PyValueError::new_err("upstream_defects must be 'fix' or 'reproduce'")
        })?,
    };
    let (code, out, err) = py.detach(|| {
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let code = larmorx_workbench::cli::run(&args, &settings, &mut out, &mut err);
        (code, out, err)
    });
    Ok((
        code,
        String::from_utf8_lossy(&out).into_owned(),
        String::from_utf8_lossy(&err).into_owned(),
    ))
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(workbench_commands, m)?)?;
    m.add_function(wrap_pyfunction!(workbench_run, m)?)?;
    Ok(())
}
