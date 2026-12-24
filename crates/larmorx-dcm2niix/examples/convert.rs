// SPDX-License-Identifier: Apache-2.0
//! `larmorx dcm2niix` by itself, for comparisons with the program
//! (`validation/investigations/dcm2niix/compare_series.py`).
//!
//! `convert [--reproduce y] [--threads N] [dcm2niix's arguments]`

use std::io;
use std::process::ExitCode;

use larmorx_dcm2niix::cli::{Settings, run};

fn main() -> ExitCode {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let mut settings = Settings::from_process();
    settings.program = "dcm2niix".into();
    while let [name, value, ..] = args.as_slice() {
        let (name, value) = match name.as_str() {
            "--reproduce" => ("LARMORX_UPSTREAM_DEFECTS", "reproduce".to_owned()),
            "--threads" => ("OMP_NUM_THREADS", value.clone()),
            _ => break,
        };
        settings.vars.insert(name.into(), value);
        args.drain(..2);
    }
    let (mut out, mut err) = (io::stdout().lock(), io::stderr());
    ExitCode::from(run(&args, &settings, &mut out, &mut err))
}
