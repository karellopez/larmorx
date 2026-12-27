// SPDX-License-Identifier: Apache-2.0
//! The clean room of `mri_nu_correct.mni` as a program, for `probe.py`: FreeSurfer's command line after larmorx's own
//! option (the thread count is `OMP_NUM_THREADS`'s, as the script's programs read it):
//!
//! `fs-nu-correct-candidate [--upstream-defects fix|reproduce] <mri_nu_correct.mni's arguments>`.

use std::os::unix::ffi::OsStrExt;

use larmorx_core::defects::UpstreamDefects;
use larmorx_fs_core::Environment;

fn main() {
    let mut args: Vec<Vec<u8>> = std::env::args_os()
        .skip(1)
        .map(|a| a.as_bytes().to_vec())
        .collect();
    let mut mode = UpstreamDefects::Fix;
    if args.len() > 1 && args[0] == b"--upstream-defects" {
        let v = String::from_utf8_lossy(&args[1]).into_owned();
        mode = UpstreamDefects::parse(&v).unwrap_or(mode);
        args.drain(..2);
    }
    let out = Box::new(std::io::stdout());
    let err = Box::new(std::io::stderr());
    let name = "mri_nu_correct.mni";
    let status = larmorx_fs_volumes::run(name, &args, Environment::from_process(), mode, out, err);
    std::process::exit(status.unwrap_or(1));
}
