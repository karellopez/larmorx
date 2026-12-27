// SPDX-License-Identifier: Apache-2.0
//! Runs one of the crate's programs as `larmorx freesurfer <program> ...` does, without the rest of larmorx: the comparison tools'
//! candidate while a program is being written (`LARMORX_UPSTREAM_DEFECTS`, `OMP_NUM_THREADS` as there).

use larmorx_core::defects::{ENV, UpstreamDefects};
use larmorx_fs_core::Environment;
use larmorx_fs_core::env::os_bytes;

fn main() {
    let args: Vec<Vec<u8>> = std::env::args_os().skip(1).map(|a| os_bytes(&a)).collect();
    let env = Environment::from_process();
    let mode = UpstreamDefects::from_value(std::env::var_os(ENV).as_deref()).unwrap_or_default();
    let name = args
        .first()
        .map(|n| String::from_utf8_lossy(n).into_owned());
    let out = Box::new(std::io::BufWriter::new(std::io::stdout()));
    let err = Box::new(std::io::stderr());
    let rest = args.get(1..).unwrap_or_default();
    let status = larmorx_fs_scripts::run(&name.unwrap_or_default(), rest, env, mode, out, err);
    std::process::exit(status.unwrap_or(2));
}
