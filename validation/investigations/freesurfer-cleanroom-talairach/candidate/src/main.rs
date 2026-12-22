// SPDX-License-Identifier: Apache-2.0
//! The candidate program of `talairach_avi`'s clean room (spec §6.4): FreeSurfer's command line
//! after larmorx's own options:
//!
//! `fs-talairach-candidate [--upstream-defects fix|reproduce] [--n-threads N] [--atlases DIR]
//! <talairach_avi's arguments>`;
//!
//! and, for the first steps of spec §6.3 item 5, `fs-talairach-candidate --blurred OUT.f32 IN.mgz`:
//! the blurred image as little-endian single-precision numbers.

use larmorx_core::defects::UpstreamDefects;
use larmorx_fs_classic::talairach::{self, RunOptions};
use larmorx_fs_core::Environment;
use larmorx_fs_core::env::os_bytes;

fn main() {
    let mut args: Vec<Vec<u8>> = std::env::args_os().map(|a| os_bytes(&a)).collect();
    let mut opts = RunOptions {
        mode: UpstreamDefects::Fix,
        threads: None,
        atlases: None,
    };
    while args.len() > 2 {
        let v = String::from_utf8_lossy(&args[2]).into_owned();
        match args[1].as_slice() {
            b"--upstream-defects" => {
                opts.mode = UpstreamDefects::parse(&v).unwrap_or(UpstreamDefects::Fix);
            }
            b"--n-threads" => opts.threads = v.parse().ok(),
            b"--atlases" => opts.atlases = Some(v.into()),
            b"--blurred" => {
                let input = String::from_utf8_lossy(&args[3]).into_owned();
                let image = talairach::blurred(input.as_ref()).unwrap_or_else(|e| panic!("{e}"));
                let bytes: Vec<u8> = image.data.iter().flat_map(|v| v.to_le_bytes()).collect();
                std::fs::write(v, bytes).unwrap_or_else(|e| panic!("{e}"));
                return;
            }
            _ => break,
        }
        args.drain(1..3);
    }
    args[0] = b"talairach_avi".to_vec();
    let out = Box::new(std::io::BufWriter::new(std::io::stdout()));
    let err = Box::new(std::io::stderr());
    std::process::exit(talairach::run(
        &args,
        Environment::from_process(),
        &opts,
        out,
        err,
    ));
}
