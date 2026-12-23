// SPDX-License-Identifier: Apache-2.0
//! Prints everything the reader found in the DICOM files named on standard input, in the form of
//! the harness built from dcm2niix's own source (`validation/investigations/dcm2niix/`).
//!
//! `header_fields [--verbose N] [--ignore-trigger-times 1] [--freesurfer 1] [--reproduce 1]
//! [--image 1 [--volumes 0] [--keep FOLDER]]`: with `--image` also each valid file's NIfTI header and voxels, turned as a
//! series is, their slices hashed.

use std::io::{self, BufRead, Write};
use std::path::Path;

use larmorx_core::defects::{Notices, UpstreamDefects};
use larmorx_dcm2niix::{
    DicomHeader, Messages, NiftiHeader, Prefs, Stream, Volumes, complete_header, file_header,
    flip_rows, flip_slices, nifti, read_header, read_image, to_triplets,
};

/// The harness's hash.
fn mixed(bytes: &[u8]) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325 ^ bytes.len() as u64;
    for part in bytes.chunks(8) {
        let mut word = [0; 8];
        word[..part.len()].copy_from_slice(part);
        h = (h ^ u64::from_le_bytes(word)).wrapping_mul(0x9e37_79b9_7f4a_7c15);
        h ^= h >> 29;
    }
    h
}

struct Print<W: Write, E: Write> {
    out: W,
    err: E,
    /// Where each file's image is kept as a NIfTI file.
    keep: Option<std::path::PathBuf>,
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

    fn header(&mut self, name: &str, h: &NiftiHeader) -> io::Result<()> {
        let hex: String = h.to_bytes().iter().map(|b| format!("{b:02x}")).collect();
        writeln!(self.out, "@ {name} {hex}")
    }

    fn image(&mut self, name: &str, h: &NiftiHeader, voxels: &[u8]) -> io::Result<()> {
        self.header(name, h)?;
        for (i, slice) in voxels.chunks(h.slice_bytes().max(1)).enumerate() {
            writeln!(self.out, "@ {name}[{i}] {:016x}", mixed(slice))?;
        }
        Ok(())
    }

    fn file(
        &mut self,
        path: &Path,
        d: &DicomHeader,
        before: &DicomHeader,
        volumes: Option<&Volumes>,
        prefs: &Prefs,
    ) -> io::Result<()> {
        let mut log = Messages::default();
        let mut notices = Notices::new(prefs.defects);
        if let Some(mut h) = file_header(d, &mut log, &mut notices) {
            (h.dim[0], h.dim[3]) = (3, 8);
            let direction = complete_header(before, d, &mut h, true, prefs, &mut log);
            self.messages(&log)?;
            writeln!(self.out, "@ direction {direction}")?;
            self.header("stack", &h)?;
        } else {
            self.messages(&log)?;
        }
        for (varies, name) in [(false, "image"), (true, "varies")] {
            let read = read_image(path, d, volumes, varies, prefs);
            self.messages(&read.messages)?;
            for notice in &read.notices {
                writeln!(self.err, "larmorx: {}", notice.line())?;
            }
            let Some(mut image) = read.image else {
                writeln!(self.out, "@ {name} none")?;
                continue;
            };
            let (h, voxels) = (&mut image.header, &mut image.voxels);
            if let (Some(folder), false, Some(name)) = (&self.keep, varies, path.file_name()) {
                let (mut h, mut voxels) = (h.clone(), voxels.clone());
                to_triplets(&h, &mut voxels);
                h.vox_offset = 352.0;
                let file = [&h.to_bytes()[..], &[0; 4], &voxels].concat();
                let name = format!("{}.nii", name.to_string_lossy());
                std::fs::write(folder.join(name), file)?;
            }
            self.image(name, h, voxels)?;
            if !varies {
                let mut log = Messages::default();
                flip_slices(h, voxels, prefs, &mut log);
                self.messages(&log)?;
                self.image("flipZ", h, voxels)?;
                let mut log = Messages::default();
                flip_rows(h, voxels, prefs, &mut log);
                self.messages(&log)?;
                self.image("flipY", h, voxels)?;
                if h.datatype == nifti::RGB24 {
                    to_triplets(h, voxels);
                    self.image("triplets", h, voxels)?;
                }
            }
        }
        Ok(())
    }
}

fn main() -> io::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut prefs = Prefs::default();
    let (mut images, mut with_volumes) = (false, true);
    let mut before = DicomHeader::default();
    let mut keep = None;
    for pair in args.chunks(2) {
        let n: i32 = pair.get(1).and_then(|v| v.parse().ok()).unwrap_or(0);
        match pair[0].as_str() {
            "--verbose" => prefs.verbose = n,
            "--ignore-trigger-times" => prefs.ignore_trigger_times = n != 0,
            "--freesurfer" => prefs.freesurfer = n != 0,
            "--compress" => prefs.jpeg2000 = n != 0,
            "--keep" => keep = pair.get(1).map(Into::into),
            "--image" => images = n != 0,
            "--volumes" => with_volumes = n != 0,
            "--reproduce" if n != 0 => prefs.defects = UpstreamDefects::Reproduce,
            _ => {}
        }
    }
    let mut print = Print {
        out: io::BufWriter::new(io::stdout().lock()),
        err: io::stderr().lock(),
        keep,
    };
    for name in io::stdin().lock().lines() {
        let name = name?;
        let read = read_header(Path::new(&name), &prefs);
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
        if images {
            writeln!(print.out, "--- image")?;
            if d.is_valid {
                let volumes = with_volumes.then_some(&volumes);
                print.file(Path::new(&name), &d, &before, volumes, &prefs)?;
                before = d;
            }
        }
    }
    print.out.flush()
}
