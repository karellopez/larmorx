// SPDX-License-Identifier: Apache-2.0
//! The candidate program of `mri_ca_register`'s clean room (spec §6.5): FreeSurfer's command line
//! after larmorx's own options:
//!
//! `fs-careg-candidate [--upstream-defects fix|reproduce] [--n-threads N] [--stage initial|reg1|reg2|reg3|full]
//! <mri_ca_register's arguments>`.

use std::os::unix::ffi::OsStrExt;

use larmorx_core::defects::UpstreamDefects;
use larmorx_fs_atlas::{RunOptions, Stage};
use larmorx_fs_core::Environment;

fn main() {
    let mut args: Vec<Vec<u8>> = std::env::args_os().map(|a| a.as_bytes().to_vec()).collect();
    let mut opts = RunOptions {
        mode: UpstreamDefects::Fix,
        threads: None,
        stage: Stage::Full,
        place: Default::default(),
    };
    while args.len() > 2 && args[1].starts_with(b"--") {
        let v = String::from_utf8_lossy(&args[2]).into_owned();
        match args[1].as_slice() {
            b"--upstream-defects" => {
                opts.mode = UpstreamDefects::parse(&v).unwrap_or(UpstreamDefects::Fix);
            }
            b"--n-threads" => opts.threads = v.parse().ok(),
            b"--stage" => {
                opts.stage = match v.as_str() {
                    "initial" => Stage::InitialMorph,
                    "reg1" => Stage::Registrations(1),
                    "reg2" => Stage::Registrations(2),
                    "reg3" => Stage::Registrations(3),
                    _ => Stage::Full,
                };
            }
            _ => break,
        }
        args.drain(1..3);
    }
    args[0] = b"mri_ca_register".to_vec();
    let out = Box::new(std::io::BufWriter::with_capacity(
        1 << 16,
        std::io::stdout(),
    ));
    let err = Box::new(std::io::stderr());
    let status = larmorx_fs_atlas::run(&args, Environment::from_process(), &opts, out, err);
    std::process::exit(status);
}
