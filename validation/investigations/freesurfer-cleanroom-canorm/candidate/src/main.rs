// SPDX-License-Identifier: Apache-2.0
//! The candidate program of `mri_ca_normalize`'s clean room (`specs/mri_ca_normalize.md`
//! §14): FreeSurfer's command line after larmorx's own options:
//!
//! `fs-canorm-candidate [--upstream-defects fix|reproduce] [--n-threads N] <mri_ca_normalize's arguments>`.

use std::os::unix::ffi::OsStrExt;

use larmorx_core::defects::UpstreamDefects;
use larmorx_fs_atlas::canorm::{Options, run};
use larmorx_fs_core::Environment;

fn main() {
    let mut args: Vec<Vec<u8>> = std::env::args_os().map(|a| a.as_bytes().to_vec()).collect();
    let mut options = Options {
        mode: UpstreamDefects::Fix,
        threads: None,
        place: Default::default(),
    };
    while args.len() > 2 && args[1].starts_with(b"--") {
        let v = String::from_utf8_lossy(&args[2]).into_owned();
        match args[1].as_slice() {
            b"--upstream-defects" => {
                options.mode = UpstreamDefects::parse(&v).unwrap_or(UpstreamDefects::Fix);
            }
            b"--n-threads" => options.threads = v.parse().ok(),
            _ => break,
        }
        args.drain(1..3);
    }
    args[0] = b"mri_ca_normalize".to_vec();
    let out = Box::new(std::io::BufWriter::with_capacity(
        1 << 16,
        std::io::stdout(),
    ));
    let err = Box::new(std::io::stderr());
    let status = run(&args, Environment::from_process(), &options, out, err);
    std::process::exit(status);
}
