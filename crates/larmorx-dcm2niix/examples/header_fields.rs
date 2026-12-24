// SPDX-License-Identifier: Apache-2.0
//! Prints everything the reader found in the DICOM files named on standard input, in the form of
//! the harness built from dcm2niix's own source (`validation/investigations/dcm2niix/`).
//!
//! `header_fields [--verbose N] [--ignore-trigger-times 1] [--freesurfer 1] [--reproduce 1]`

use std::io::{self, BufRead, Write};
use std::path::Path;

use larmorx_core::defects::UpstreamDefects;
use larmorx_dcm2niix::{Prefs, Stream, read_header};

fn main() -> io::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut prefs = Prefs::default();
    for pair in args.chunks(2) {
        let n: i32 = pair.get(1).and_then(|v| v.parse().ok()).unwrap_or(0);
        match pair[0].as_str() {
            "--verbose" => prefs.verbose = n,
            "--ignore-trigger-times" => prefs.ignore_trigger_times = n != 0,
            "--freesurfer" => prefs.freesurfer = n != 0,
            "--compress" => prefs.jpeg2000 = n != 0,
            "--reproduce" if n != 0 => prefs.defects = UpstreamDefects::Reproduce,
            _ => {}
        }
    }
    let (mut out, mut err) = (io::BufWriter::new(io::stdout().lock()), io::stderr().lock());
    for name in io::stdin().lock().lines() {
        let name = name?;
        let read = read_header(Path::new(&name), &prefs);
        writeln!(out, "=== {name}")?;
        writeln!(err, "=== {name}")?;
        for (stream, bytes) in read.messages.iter() {
            match stream {
                Stream::Out => out.write_all(bytes)?,
                Stream::Err => err.write_all(bytes)?,
            }
        }
        for notice in &read.notices {
            writeln!(err, "larmorx: {}", notice.line())?;
        }
        writeln!(out, "--- fields")?;
        for (field, value) in read
            .header
            .fields()
            .into_iter()
            .chain(read.volumes.fields())
        {
            writeln!(out, "{field} {value}")?;
        }
    }
    out.flush()
}
