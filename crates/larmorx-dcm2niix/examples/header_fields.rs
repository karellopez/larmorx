// SPDX-License-Identifier: Apache-2.0
//! Prints everything the reader found in the DICOM files named on standard input, in the form of
//! the harness built from dcm2niix's own source (`validation/investigations/dcm2niix/`).
//!
//! `header_fields [--verbose N] [--ignore-trigger-times 1] [--freesurfer 1] [--reproduce 1]
//! [--image 1 [--volumes 0] [--keep FOLDER]]`: with `--image` also each valid file's NIfTI header and
//! voxels, turned as a series is, their slices hashed; `--keep`: and as a NIfTI file.

#[path = "../tests/shared/show.rs"]
mod show;

use std::io::{self, BufRead, Write};
use std::path::{Path, PathBuf};

use larmorx_core::defects::UpstreamDefects;
use larmorx_dcm2niix::{
    DicomHeader, Image, Messages, Prefs, Stream, read_header, read_image_into, to_triplets,
};
use show::Shown;

struct Print<W: Write, E: Write> {
    out: W,
    err: E,
}

impl<W: Write, E: Write> Print<W, E> {
    fn messages(&mut self, messages: &Messages) -> io::Result<()> {
        for (stream, bytes) in messages.iter() {
            match stream {
                Stream::Out => self.out.write_all(bytes)?,
                Stream::Err => self.err.write_all(bytes)?,
            }
        }
        Ok(())
    }
}

fn keep(folder: &Path, path: &Path, image: Image) -> io::Result<()> {
    let Image {
        mut header,
        mut voxels,
    } = image;
    to_triplets(&header, &mut voxels);
    header.vox_offset = 352.0;
    let file = [&header.to_bytes()[..], &[0; 4], &voxels].concat();
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    std::fs::write(folder.join(format!("{name}.nii")), file)
}

fn main() -> io::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut prefs = Prefs {
        refuse_newer: true, // (as the harness of the original is built)
        ..Prefs::default()
    };
    let (mut images, mut with_volumes, mut only_read) = (false, true, false);
    let mut folder: Option<PathBuf> = None;
    for pair in args.chunks(2) {
        let n: i32 = pair.get(1).and_then(|v| v.parse().ok()).unwrap_or(0);
        match pair[0].as_str() {
            "--verbose" => prefs.verbose = n,
            "--ignore-trigger-times" => prefs.ignore_trigger_times = n != 0,
            "--freesurfer" => prefs.freesurfer = n != 0,
            "--compress" => prefs.refuse_newer = n == 0,
            "--image" => images = n != 0,
            "--volumes" => with_volumes = n != 0,
            "--keep" => folder = pair.get(1).map(Into::into),
            "--only-read" => only_read = n != 0, // for timings: no hashes, no turning
            "--reproduce" if n != 0 => prefs.defects = UpstreamDefects::Reproduce,
            _ => {}
        }
    }
    let mut print = Print {
        out: io::BufWriter::new(io::stdout().lock()),
        err: io::stderr().lock(),
    };
    let mut before = DicomHeader::default();
    let mut buffer = Vec::new();
    for name in io::stdin().lock().lines() {
        let name = name?;
        let path = Path::new(&name);
        let read = read_header(path, &prefs);
        if only_read {
            let size = larmorx_dcm2niix::image_bytes(&read.header, false, &prefs);
            if let Some(size) = size.filter(|_| read.header.is_valid) {
                buffer.resize(size, 0);
                let volumes = Some(&read.volumes);
                read_image_into(path, &read.header, volumes, false, &prefs, &mut buffer);
            }
            continue;
        }
        writeln!(print.out, "=== {name}")?;
        writeln!(print.err, "=== {name}")?;
        print.messages(&read.messages)?;
        for notice in &read.notices {
            writeln!(print.err, "larmorx: {}", notice.line())?;
        }
        writeln!(print.out, "--- fields")?;
        let (d, volumes) = (read.header, read.volumes);
        for (field, value) in d.fields().into_iter().chain(volumes.fields()) {
            writeln!(print.out, "{field} {value}")?;
        }
        if !images {
            continue;
        }
        writeln!(print.out, "--- image")?;
        if !d.is_valid {
            continue;
        }
        let mut image = None;
        let volumes = with_volumes.then_some(&volumes);
        for part in show::file(path, &d, &before, volumes, &prefs, &mut image) {
            match part {
                Shown::Line(line) => writeln!(print.out, "{line}")?,
                Shown::Messages(messages) => print.messages(&messages)?,
                Shown::Notices(notices) => {
                    for notice in &notices {
                        writeln!(print.err, "larmorx: {}", notice.line())?;
                    }
                }
            }
        }
        if let (Some(folder), Some(image)) = (&folder, image) {
            keep(folder, path, image)?;
        }
        before = d;
    }
    print.out.flush()
}
