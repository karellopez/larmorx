// SPDX-License-Identifier: Apache-2.0
//! Bindings of the files fetched from outside (`larmorx_core::assets`) for `larmorx._assets` and
//! `larmorx._fetch`: the table, what is there, and the one service that finds or fetches them.

use std::path::{Path, PathBuf};

use larmorx_core::assets::{self, Failure, Service, Set, Source, State, TABLE, Talk};
use pyo3::exceptions::{PyKeyboardInterrupt, PyRuntimeError};
use pyo3::prelude::*;

/// The service's lines given to a Python function, and the keyboard's signal as Python takes it.
struct PyTalk {
    say: Option<Py<PyAny>>,
    /// The first exception of the function or of the signal: it ends the call.
    failed: Option<PyErr>,
}

impl PyTalk {
    fn keep(&mut self, done: PyResult<()>) {
        if let Err(e) = done
            && self.failed.is_none()
        {
            self.failed = Some(e);
        }
    }

    /// A call's result, or the exception that ended it.
    fn end<T>(self, done: Result<T, Failure>) -> PyResult<T> {
        match (self.failed, done) {
            (Some(e), _) => Err(e),
            (None, Err(e)) if e.stopped => Err(PyKeyboardInterrupt::new_err(())),
            (None, done) => done.map_err(|e| PyRuntimeError::new_err(e.message)),
        }
    }
}

impl Talk for PyTalk {
    fn say(&mut self, line: &str) {
        let Some(say) = &self.say else { return };
        let done = Python::attach(|py| say.call1(py, (line,)).map(drop));
        self.keep(done);
    }

    fn stop(&mut self) -> bool {
        let signal = Python::attach(|py| py.check_signals());
        self.keep(signal);
        self.failed.is_some()
    }
}

fn environment(name: &str) -> Option<std::ffi::OsString> {
    std::env::var_os(name)
}

/// Runs `call` with the service, without the GIL.
fn serve<T: Send>(
    py: Python<'_>,
    say: Option<Py<PyAny>>,
    call: impl FnOnce(&mut Service<'_>) -> Result<T, Failure> + Send,
) -> PyResult<T> {
    let mut talk = PyTalk { say, failed: None };
    let done = py.detach(|| call(&mut Service::new(&environment, &mut talk)));
    talk.end(done)
}

/// A set: name, family, what it is, owner, licences, folder in the cache, the variable that names an
/// installed original, and its files (path, bytes, SHA-256, address, the archive it is a member of with
/// its size and SHA-256).
type Row = (
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    Vec<&'static str>,
    &'static str,
    Option<&'static str>,
    Vec<FileRow>,
);
type FileRow = (
    &'static str,
    u64,
    &'static str,
    Option<String>,
    Option<(&'static str, u64, &'static str)>,
);

/// The table of the files that larmorx fetches.
#[pyfunction]
fn assets_table() -> Vec<Row> {
    let file = |f: &assets::File| {
        let archive = match f.source {
            Source::Archive(a, _) => Some((a.name, a.bytes, a.sha256)),
            _ => None,
        };
        let url = f.url().map(|u| u.into_owned());
        (f.path, f.bytes, f.sha256, url, archive)
    };
    let row = |s: &Set| {
        (
            s.name,
            s.family,
            s.what,
            s.owner,
            s.licences(),
            s.folder,
            s.installed.map(|i| i.env),
            s.files.iter().map(file).collect(),
        )
    };
    TABLE.iter().map(row).collect()
}

/// A set's state: name, size, bytes that travel for it, files, files in the cache, its folder there (if
/// there is a cache), and the folder of an installed original that has every file.
type Status = (
    &'static str,
    u64,
    u64,
    usize,
    usize,
    Option<PathBuf>,
    Option<PathBuf>,
);

/// What is there of each set.
#[pyfunction]
fn assets_status(py: Python<'_>) -> PyResult<Vec<Status>> {
    serve(py, None, |service| {
        let sets = TABLE.iter().map(|s| {
            let home = service.installed_whole(s);
            let folder = service.folder_of(s).ok();
            let (n, count) = (s.files.len(), service.count(s));
            (
                s.name,
                s.bytes(),
                s.download_bytes(),
                n,
                count,
                folder,
                home,
            )
        });
        Ok(sets.collect())
    })
}

/// Fetches the sets that `words` name (`all`, a family, a set), `copy` being a copy of FSL's package;
/// each line to `say`: the folders, by the sets' names.
#[pyfunction]
#[pyo3(signature = (words, copy = None, say = None))]
fn assets_fetch(
    py: Python<'_>,
    words: Vec<String>,
    copy: Option<String>,
    say: Option<Py<PyAny>>,
) -> PyResult<Vec<(&'static str, PathBuf)>> {
    serve(py, say, |service| {
        let sets = TABLE.iter().filter(|s| {
            let named = |w: &String| w == "all" || w == s.family || w == s.name;
            words.iter().any(named)
        });
        let sets: Vec<&Set> = sets.collect();
        if sets.len() > 1 {
            service.announce(&sets);
        }
        let done = sets.into_iter();
        done.map(|s| Ok((s.name, service.fetch_from(s, copy.as_deref())?)))
            .collect()
    })
}

/// Every file of the set `name` in the cache, its SHA-256 computed again: its path, and `None` when it
/// is right, else what is wrong (`""`: it is not there).
#[pyfunction]
fn assets_check(py: Python<'_>, name: &str) -> PyResult<Vec<(&'static str, Option<String>)>> {
    serve(py, None, |service| {
        let mut out = Vec::new();
        for s in TABLE.iter().filter(|s| s.name == name) {
            out.extend(service.check(s)?.into_iter().map(|(f, state)| {
                let wrong = match state {
                    State::Right => None,
                    State::Absent => Some(String::new()),
                    State::Damaged(why) => Some(why),
                };
                (f.path, wrong)
            }));
        }
        Ok(out)
    })
}

/// The path of the file `path` of `family`: an installed original's, the cache's, or fetched. `home`: the
/// installed original's folder, in the place of what its variable names.
#[pyfunction]
#[pyo3(signature = (family, path, say = None, home = None))]
fn assets_need(
    py: Python<'_>,
    family: &str,
    path: &str,
    say: Option<Py<PyAny>>,
    home: Option<PathBuf>,
) -> PyResult<PathBuf> {
    serve(py, say, |service| {
        service.set_home(home);
        let done = service.need(family, path);
        done.map_err(|e| e.why.clone().with_message(e.to_string()))
    })
}

/// Fetches `files` (each its name, address, size and SHA-256) into `folder`: `None`, or the number of the
/// first one that could not be had and why; the files before it stay.
#[pyfunction]
#[pyo3(signature = (what, folder, files, say = None))]
fn assets_files(
    py: Python<'_>,
    what: &str,
    folder: PathBuf,
    files: Vec<(String, String, u64, String)>,
    say: Option<Py<PyAny>>,
) -> PyResult<Option<(usize, String)>> {
    let files: Vec<(&str, &str, u64, &str)> = files
        .iter()
        .map(|(name, url, bytes, sum)| (name.as_str(), url.as_str(), *bytes, sum.as_str()))
        .collect();
    let folder: &Path = &folder;
    serve(py, say, |service| {
        match service.files(what, folder, &files) {
            Err((_, e)) if e.stopped => Err(e),
            Err((k, e)) => Ok(Some((k, e.message))),
            Ok(()) => Ok(None),
        }
    })
}

/// larmorx's data cache in this process's environment, or `None`.
#[pyfunction]
fn assets_cache() -> Option<PathBuf> {
    assets::cache_dir(&environment)
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(assets_table, m)?)?;
    m.add_function(wrap_pyfunction!(assets_status, m)?)?;
    m.add_function(wrap_pyfunction!(assets_fetch, m)?)?;
    m.add_function(wrap_pyfunction!(assets_check, m)?)?;
    m.add_function(wrap_pyfunction!(assets_need, m)?)?;
    m.add_function(wrap_pyfunction!(assets_files, m)?)?;
    m.add_function(wrap_pyfunction!(assets_cache, m)?)?;
    Ok(())
}
