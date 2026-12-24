// SPDX-License-Identifier: Apache-2.0
//! What FreeSurfer gets from dcm2niix for the series of one file, in the form of the harness
//! `validation/investigations/dcm2niix/series_dump.cpp`.
//!
//! `freesurfer_series [--fix] [--copy] [--threads N] <DICOM file> [<the wrapper's options: m=n,v=1>]`

#[path = "../tests/shared/show.rs"]
#[allow(dead_code)]
mod show;

// `--copy`: as FreeSurfer's own copy of the source, which also hands on the gradients of a diffusion image
// that tells none, all 0.

use std::borrow::Cow;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use larmorx_core::defects::UpstreamDefects;
use larmorx_dcm2niix::series::{
    Conflict, Gradients, Options, Output, Series, Stack, Which, convert,
};
use larmorx_dcm2niix::{Image, Messages, NiftiHeader, Prefs, Stream, read_header};

/// Keeps what FreeSurfer takes: each image as it is at the end.
#[derive(Default)]
struct Kept(Vec<(Series, Image)>);

impl Output for Kept {
    fn place(&mut self, name: &str, _: Conflict, _: &mut Messages) -> Option<PathBuf> {
        Some(name.into())
    }

    fn image(&mut self, _: &Path, _: &NiftiHeader, _: Cow<'_, [u8]>) -> io::Result<()> {
        Ok(())
    }

    fn gradients(&mut self, _: &Path, _: &Gradients, _: char) -> io::Result<()> {
        Ok(())
    }

    fn series(&mut self, series: Series, image: Option<Image>) {
        self.0.extend(image.map(|image| (series, image)));
    }
}

fn main() -> io::Result<()> {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let mut prefs = Prefs {
        freesurfer: true,
        defects: UpstreamDefects::Reproduce,
        ..Prefs::default()
    };
    if args[0] == "--fix" {
        prefs.defects = UpstreamDefects::Fix;
        args.remove(0);
    }
    let copy = args[0] == "--copy";
    if copy {
        args.remove(0);
    }
    let mut n_threads = 1;
    if args[0] == "--threads" {
        n_threads = args[1].parse().unwrap_or(1);
        args.drain(..2);
    }
    let file = Path::new(&args[0]);
    let read = read_header(file, &prefs);
    let mut o = Options {
        name: "%4s.%d".into(),
        turn_3d: false,
        turn_rows: false,
        by_series_number: true,
        stack: Stack::Always,
        stack_varying: false,
        which: Which::These(vec![read.header.series_num as f64]),
        prefs,
        n_threads,
        tell_gradients: std::env::var("DCM2NIIXFSWRAPPER_DEBUG").is_ok_and(|v| v == "yes"),
        ..Options::default()
    };
    for option in args.get(1).map_or("", String::as_str).split(',') {
        match option {
            "m=n" => o.stack = Stack::Never,
            "m=2" => o.stack = Stack::XRay,
            "v=1" => o.prefs.verbose = 1,
            "v=2" => o.prefs.verbose = 2,
            "i=y" => o.ignore_derived = true,
            "p=n" => o.philips_precise = false,
            _ => {}
        }
    }
    let mut out = Kept::default();
    let done = convert(file.parent().unwrap_or(file), &o, &mut out);
    let (mut stdout, mut stderr) = (io::stdout().lock(), io::stderr().lock());
    // The wrapper reads the file once before, with the reader's defaults.
    let alone = Prefs {
        verbose: 0,
        ..o.prefs
    };
    let before = read_header(file, &alone).messages;
    for messages in [before, done.messages] {
        for (stream, bytes) in messages.iter() {
            match stream {
                Stream::Out => stdout.write_all(bytes)?,
                Stream::Err => stderr.write_all(bytes)?,
            }
        }
    }
    for notice in &done.notices {
        writeln!(stderr, "larmorx: {}", notice.line())?;
    }
    writeln!(stdout, "@ status {}", done.status)?;
    // (An image of no volume has given nothing: a run that fails keeps those before it.)
    for (series, image) in &out.0 {
        writeln!(stdout, "@ file {}", done.files[series.begins].display())?;
        writeln!(stdout, "@ endings {}", series.endings)?;
        let header = image.header.to_bytes();
        let hex: String = header.iter().map(|b| format!("{b:02x}")).collect();
        writeln!(stdout, "@ header {hex}")?;
        writeln!(
            stdout,
            "@ voxels {} {:016x}",
            image.header.image_bytes(),
            show::mixed(&image.voxels)
        )?;
        for v in series
            .gradients
            .iter()
            .filter(|g| copy || !g.assumed)
            .flat_map(|g| &g.volumes)
        {
            let bits = v.map(|v| format!("{:08x}", v.to_bits()));
            writeln!(stdout, "@ direction {}", bits.join(" "))?;
        }
    }
    Ok(())
}
