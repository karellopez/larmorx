// SPDX-License-Identifier: Apache-2.0
//! The programs as FreeSurfer's: `<program> <arguments>`, standard output and error as they come, the exit status; the
//! defects' mode from `LARMORX_UPSTREAM_DEFECTS` (`fix`, the default, or `reproduce`), the threads from `OMP_NUM_THREADS`.

use std::os::unix::ffi::OsStringExt;

use larmorx_core::defects::UpstreamDefects;
use larmorx_fs_core::Environment;

fn main() {
    let mut words = std::env::args_os().skip(1).map(OsStringExt::into_vec);
    let name = words.next().unwrap_or_default();
    let args: Vec<Vec<u8>> = words.collect();
    let mode = match std::env::var("LARMORX_UPSTREAM_DEFECTS").as_deref() {
        Ok("reproduce") => UpstreamDefects::Reproduce,
        _ => UpstreamDefects::Fix,
    };
    let name = String::from_utf8_lossy(&name);
    // (a program of the crate of volume programs, or of the measures')
    let run = if larmorx_fs_volumes::PROGRAMS.iter().any(|(n, _)| *n == name) {
        larmorx_fs_volumes::run
    } else {
        larmorx_fs_measures::run
    };
    let status = run(
        &name,
        &args,
        Environment::from_process(),
        mode,
        Box::new(std::io::stdout()),
        Box::new(std::io::stderr()),
    );
    let Some(status) = status else {
        eprintln!("no such program");
        std::process::exit(2);
    };
    std::process::exit(status);
}
