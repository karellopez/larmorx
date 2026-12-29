// SPDX-License-Identifier: Apache-2.0
//! The surface programs as FreeSurfer's: `<program> <arguments>`, standard output and error as they come, the exit status; the
//! defects' mode from `LARMORX_UPSTREAM_DEFECTS` (`fix`, the default, or `reproduce`), the threads from `OMP_NUM_THREADS`. With `HELD` set
//! standard output is held back as the C library does with a pipe: with both streams in one the lines then stand in FreeSurfer's order.

use std::io::Write;
use std::os::unix::ffi::OsStringExt;

use larmorx_core::defects::UpstreamDefects;
use larmorx_fs_core::Environment;

/// What the C library holds of a pipe's text at most.
const BLOCK: usize = 4096;

/// Standard output, held until it is flushed or a block is full.
struct Held(Vec<u8>);

impl Held {
    fn pass(&mut self, n: usize) -> std::io::Result<()> {
        let mut out = std::io::stdout().lock();
        out.write_all(&self.0[..n])?;
        self.0.drain(..n);
        out.flush()
    }
}

impl Write for Held {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        self.0.extend_from_slice(b);
        if self.0.len() > BLOCK {
            self.pass(self.0.len() / BLOCK * BLOCK)?;
        }
        Ok(b.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.pass(self.0.len())
    }
}

fn main() {
    let mut words = std::env::args_os().skip(1).map(OsStringExt::into_vec);
    let name = words.next().unwrap_or_default();
    let args: Vec<Vec<u8>> = words.collect();
    let mode = match std::env::var("LARMORX_UPSTREAM_DEFECTS").as_deref() {
        Ok("reproduce") => UpstreamDefects::Reproduce,
        _ => UpstreamDefects::Fix,
    };
    let out: Box<dyn Write + Send> = match std::env::var_os("HELD") {
        Some(_) => Box::new(Held(Vec::new())),
        None => Box::new(std::io::stdout()),
    };
    let status = larmorx_fs_surfaces::run(
        &String::from_utf8_lossy(&name),
        &args,
        Environment::from_process(),
        mode,
        out,
        Box::new(std::io::stderr()),
    );
    let Some(status) = status else {
        eprintln!("no such program");
        std::process::exit(2);
    };
    std::process::exit(status);
}
